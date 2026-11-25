import { spawn } from "node:child_process";
import { mkdtemp, rm, writeFile, readFile, mkdir } from "node:fs/promises";
import path from "node:path";
import { tmpdir } from "node:os";

const profile = await mkdtemp(path.join(tmpdir(), "sinesi-web-firefox-"));
const firefox = spawn(process.env.SINESI_FIREFOX ?? "/Applications/Firefox.app/Contents/MacOS/firefox", [
    "--headless", "--no-remote", "--profile", profile, "--remote-debugging-port", "0", "about:blank",
], {env: {...process.env, MOZ_WEBRENDER: "1"}});
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
let wire;
try {
    const endpoint = await new Promise((resolve, reject) => {
        let buffer = "";
        const timer = setTimeout(() => reject(new Error(buffer.slice(-2000))), 15000);
        const data = chunk => {
            buffer += chunk;
            const found = /WebDriver BiDi listening on (ws:\/\/127\.0\.0\.1:\d+)/.exec(buffer);
            if (found) { clearTimeout(timer); resolve(found[1] + "/session"); }
        };
        firefox.stdout.on("data", data);
        firefox.stderr.on("data", data);
        firefox.on("error", reject);
    });
    wire = new WebSocket(endpoint);
    await new Promise((resolve,reject) => {
        wire.addEventListener("open", resolve, { once:true });
        wire.addEventListener("error", reject, { once:true });
    });
    const pending = new Map(), events = [];
    let next = 1;
    wire.addEventListener("message", event => {
        const reply = JSON.parse(event.data);
        if (reply.id) {
            const item = pending.get(reply.id);
            pending.delete(reply.id);
            if (reply.type === "success") item.resolve(reply.result);
            else item.reject(new Error(JSON.stringify(reply)));
        } else {
            events.push(reply);
        }
    });
    const send = (method, params={}) => new Promise((resolve,reject) => {
        const id = next++;
        pending.set(id,{resolve,reject});
        wire.send(JSON.stringify({ id, method, params }));
    });
    const {capabilities} = await send("session.new",{capabilities:{alwaysMatch:{}}});
    const { contexts } = await send("browsingContext.getTree");
    const context = contexts[0].context;
    await send("browsingContext.setViewport",{context, viewport:{width:1440,height:900}, devicePixelRatio:1});
    await send("session.subscribe",{events:["log.entryAdded","network.beforeRequestSent"],contexts:[context]});
    const url = process.env.SINESI_WEB_URL ?? "http://127.0.0.1:8768/?renderer=webgl";
    const start = Date.now();
    await send("browsingContext.navigate",{context,url,wait:"complete"});
    const evaluate = async expression => (await send("script.evaluate", {
        target:{context},expression,awaitPromise:true,
    })).result?.value;
    let status;
    while (Date.now() - start < 40000) {
        status = await evaluate("document.documentElement.dataset.workbench ?? null");
        if (status) break;
        await sleep(200);
    }
    console.log(JSON.stringify({ version:capabilities.browserVersion,status,
        message:await evaluate("document.getElementById('message')?.textContent"),
        ms:Date.now()-start,
        logs:events.filter(e=>e.method==="log.entryAdded" && e.params.level!=="debug").map(e=>e.params.text),
        requests:events.filter(e=>e.method==="network.beforeRequestSent").map(e=>e.params.request.url),
    },null,2));
    if (status === "ready") {
        await sleep(500);
        const image=await send("browsingContext.captureScreenshot",{context});
        await writeFile("/tmp/sinesi-web-firefox.png",Buffer.from(image.data,"base64"));
        if (process.env.SINESI_WEB_KEYBOARD) {
            const directory = process.env.SINESI_WEB_KEYBOARD;
            await mkdir(directory,{recursive:true});
            await evaluate("document.getElementById('workbench').focus()");
            await send("input.performActions",{context,actions:[{
                type:"key",id:"keyboard",actions:[{type:"keyDown",value:"\uE033"},{type:"keyUp",value:"\uE033"}],
            }]});
            await sleep(250);
            const shot = await send("browsingContext.captureScreenshot",{context});
            await writeFile(path.join(directory,"firefox-keyboard.png"),Buffer.from(shot.data,"base64"));
        }
        if (process.env.SINESI_WEB_MATRIX) {
            const directory=process.env.SINESI_WEB_MATRIX;
            await mkdir(directory,{recursive:true});
            const prefs = JSON.parse(await readFile("fixtures/valid/preferences-v2.json","utf8"));
            prefs.display.layout = "inspector_right";
            prefs.display.font = "default";
            await send("script.addPreloadScript",{functionDeclaration:`() => {
                const q = new URL(location.href).searchParams;
                if (!q.has("language")) return;
                const prefs = ${JSON.stringify(prefs)};
                prefs.language=q.get("language");
                prefs.display.representation=q.get("view");
                localStorage.setItem("sinesi-preferences-v2", JSON.stringify(prefs));
            }`});
            for (const language of ["fr","en","es","it","pt","de"]) {
                for (const view of ["icons","diagram"]) {
                    const target = new URL(url);
                    target.searchParams.set("language",language);
                    target.searchParams.set("view",view);
                    await send("browsingContext.navigate",{context,url:target.href,wait:"complete"});
                    let alive=false;
                    for(let attempt=0;attempt<120;attempt++) {
                        await sleep(100);
                        if (await evaluate('document.documentElement.dataset.workbench==="ready"')) { alive=true;break; }
                    }
                    if (!alive) throw new Error("Failed matrix case "+language+" "+view);
                    await sleep(200);
                    const shot=await send("browsingContext.captureScreenshot",{context});
                    await writeFile(path.join(directory,`firefox-${language}-${view}.png`),Buffer.from(shot.data,"base64"));
                    console.log(JSON.stringify({browser:"firefox",language,view,scale:150,status:"ready"}));
                }
            }
        }
    } else {
        process.exitCode=1;
    }
} finally {
    wire?.close();
    if (firefox.exitCode === null && firefox.signalCode === null) {
        firefox.kill("SIGTERM");
        await new Promise(resolve=>firefox.once("exit",resolve));
    }
    await rm(profile,{recursive:true,force:true});
}
