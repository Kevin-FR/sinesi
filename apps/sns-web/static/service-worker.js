const FILES = __SINESI_FILES__;
const RELEASE = "__SINESI_RELEASE__";
const scope = new URL(self.registration.scope);
const prefix = "sinesi-static:" + scope.pathname + ":";
const cacheName = prefix + RELEASE;
const entry = new URL("./index.html", scope).href;
const assets = new Map(Object.entries(FILES).map(([name, hash]) => [new URL(name, scope).href, hash]));

function hex(buffer) {
    return Array.from(new Uint8Array(buffer), byte => byte.toString(16).padStart(2, "0")).join("");
}

async function fetchAsset(url, expected) {
    const response = await fetch(url, { cache: "reload", redirect: "error" });
    if (!response.ok) throw new Error("Static asset unavailable: " + url);
    const actual = hex(await crypto.subtle.digest("SHA-256", await response.clone().arrayBuffer()));
    if (actual !== expected) throw new Error("Static asset version mismatch: " + url);
    return response;
}

async function install() {
    const cache = await caches.open(cacheName);
    try {
        for (const [url, expected] of assets) {
            await cache.put(url, await fetchAsset(url, expected));
        }
    } catch (error) {
        await caches.delete(cacheName);
        throw error;
    }
}

self.addEventListener("install", request => request.waitUntil(install()));

self.addEventListener("activate", request => request.waitUntil((async () => {
    for (const name of await caches.keys()) {
        if (name.startsWith(prefix) && name !== cacheName) await caches.delete(name);
    }
    // Updates wait for the previous version's clients to close.
    await self.clients.claim();
})()));

self.addEventListener("fetch", event => {
    const { request } = event;
    if (request.method !== "GET") return;
    const url = new URL(request.url);
    if (url.origin !== scope.origin) return;
    const navigation = request.mode === "navigate" &&
        (url.pathname === scope.pathname || url.pathname === new URL(entry).pathname);
    const key = navigation ? entry : url.href;
    const expected = assets.get(key);
    if (!expected) return;
    event.respondWith((async () => {
        const cache = await caches.open(cacheName);
        const saved = await cache.match(key);
        if (saved) return saved;
        const response = await fetchAsset(key, expected);
        await cache.put(key, response.clone());
        return response;
    })());
});
