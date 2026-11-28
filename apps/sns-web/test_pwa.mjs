import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import vm from "node:vm";
import { createHash, webcrypto } from "node:crypto";

const source = await readFile(new URL("./static/service-worker.js", import.meta.url), "utf8");
const url = "https://example.test/atelier/";

function cacheStorage() {
    const entries = new Map();
    return {
        keys: async () => Array.from(entries.keys()),
        delete: async name => entries.delete(name),
        open: async name => {
            if (!entries.has(name)) entries.set(name, new Map());
            const cache = entries.get(name);
            return {
                match: async url => cache.get(url)?.clone(),
                put: async (url, response) => cache.set(url, response),
            };
        },
    };
}

function load(caches, release, html, network) {
    const listeners = {};
    const requests = [];
    const files = {
        "index.html": createHash("sha256").update(html).digest("hex"),
    };
    vm.runInNewContext(source
        .replace("__SINESI_FILES__", JSON.stringify(files))
        .replace("__SINESI_RELEASE__", release), {
        URL, Uint8Array, crypto: webcrypto, caches,
        fetch: async url => {
            requests.push(url);
            return new Response(network());
        },
        self: {
            registration: { scope: url },
            clients: { claim: async () => {} },
            addEventListener: (name, handler) => { listeners[name] = handler; },
        },
    });
    return {
        requests,
        event(name, options = {}) {
            let answer;
            const take = promise => { answer = promise; };
            listeners[name]({ ...options, waitUntil: take, respondWith: take });
            return answer;
        },
    };
}

test("offline launches use a consistent revision until all old clients close", async () => {
    const storage = cacheStorage();
    await storage.open("sinesi-static:/cours:unrelated");
    let network = "first";
    const first = load(storage, "first", "first", () => network);
    const second = load(storage, "second", "second", () => network);
    const nav = { request: { method: "GET", mode: "navigate", url: url + "?renderer=webgl" } };
    await first.event("install");
    await first.event("activate");
    network = "second";
    await second.event("install");
    assert.equal(await (await first.event("fetch", nav)).text(), "first");
    assert.equal(first.requests.length, 1);
    await second.event("activate");
    assert.equal(await (await second.event("fetch", nav)).text(), "second");
    assert.equal(second.requests.length, 1);
    assert.deepEqual((await storage.keys()).sort(), ["sinesi-static:/atelier/:second", "sinesi-static:/cours:unrelated"]);
    assert.equal(second.event("fetch", { request: { method: "GET", url: "https://example.test/other.js" } }), undefined);
    assert.equal(second.event("fetch", { request: { method: "GET", url: "https://other.test/atelier/" } }), undefined);
});

test("an inconsistent deployment discards the candidate cache", async () => {
    const storage = cacheStorage();
    const active = load(storage, "active", "active", () => "active");
    await active.event("install");
    await active.event("activate");
    const incomplete = load(storage, "candidate", "expected", () => "corrupted");
    await assert.rejects(incomplete.event("install"), /Static asset version mismatch/);
    assert.deepEqual(await storage.keys(), ["sinesi-static:/atelier/:active"]);
});

test("cache eviction restores only resources with the active release hash", async () => {
    const storage = cacheStorage();
    let network = "active";
    const active = load(storage, "active", "active", () => network);
    const nav = { request: { method: "GET", mode: "navigate", url } };
    await active.event("install");
    await active.event("activate");
    await storage.delete("sinesi-static:/atelier/:active");
    network = "next";
    await assert.rejects(active.event("fetch", nav), /Static asset version mismatch/);
    network = "active";
    assert.equal(await (await active.event("fetch", nav)).text(), "active");
    network = "next";
    assert.equal(await (await active.event("fetch", nav)).text(), "active");
});
