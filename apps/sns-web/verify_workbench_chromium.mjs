import { spawn } from "node:child_process";
import { mkdtemp, writeFile, rm, readdir, readFile, mkdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";

const profile = await mkdtemp(path.join(tmpdir(), "sinesi-browser-cdp-"));
const output = process.env.SINESI_WEB_CAPTURE ?? "/tmp/sinesi-web-chromium.png";
const traceOutput = process.env.SINESI_WEB_TRACE_OUTPUT;
const base = process.env.SINESI_WEB_URL ?? "http://127.0.0.1:8768/?renderer=webgl";
const graphics = process.env.SINESI_WEB_GL_NATIVE
    ? ["--enable-gpu", "--use-angle=metal"]
    : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"];
const chrome = spawn(process.env.SINESI_CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", [
    "--headless", "--remote-debugging-port=0", "--no-first-run",
    "--disable-background-networking", "--disable-component-update",
    ...graphics, "--window-size=1440,900",
    "--user-data-dir=" + profile, "about:blank",
]);
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
let connection;
try {
    const debugging = await new Promise((resolve, reject) => {
        let buffer = "";
        const timer = setTimeout(() => reject(new Error("DevTools not reachable")), 15000);
        chrome.stderr.on("data", data => {
            buffer += data;
            const match = /DevTools listening on ws:\/\/(127\.0\.0\.1:\d+)\//.exec(buffer);
            if (match) { clearTimeout(timer); resolve(match[1]); }
        });
        chrome.once("error", reject);
    });
    const target = (await (await fetch("http://" + debugging + "/json/list")).json()).find(item => item.type === "page");
    connection = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise(resolve => connection.addEventListener("open", resolve, { once: true }));
    const calls = new Map();
    const events = [];
    let next = 1;
    connection.addEventListener("message", event => {
        const item = JSON.parse(event.data);
        if (item.id) {
            const { resolve, reject } = calls.get(item.id);
            calls.delete(item.id);
            if (item.error) reject(item.error); else resolve(item.result);
        } else {
            events.push(item);
        }
    });
    const send = (method, params = {}) => new Promise((resolve, reject) => {
        const id = next++;
        calls.set(id, { resolve,reject });
        connection.send(JSON.stringify({ method, params, id }));
    });
    const evaluate = async expression => (await send("Runtime.evaluate", {
        expression, returnByValue: true, awaitPromise: true,
    })).result.value;
    const shot = async file => {
        const image = await send("Page.captureScreenshot", { format: "png" });
        await writeFile(file, Buffer.from(image.data, "base64"));
    };
    await send("Emulation.setDeviceMetricsOverride", {width: 1440,height: 900,deviceScaleFactor: 1,mobile:false});
    await send("Page.enable");
    await send("Runtime.enable");
    await send("Network.enable");
    await send("Page.navigate", {url: base});
    const start = Date.now();
    let status;
    while (Date.now() - start < 45000) {
        await sleep(200);
        status = traceOutput
            ? await evaluate("document.getElementById('trace')?.dataset.status ?? null")
            : await evaluate("document.documentElement.dataset.workbench ?? null");
        if (status) break;
    }
    if (!traceOutput || status !== "ready") console.log(JSON.stringify({
        status, title: await evaluate("document.title"),
        message: await evaluate("document.getElementById('message')?.textContent"),
        size: await evaluate("[document.getElementById('workbench')?.width,document.getElementById('workbench')?.height]"),
        ms: Date.now() - start,
        exceptions: events.filter(item => item.method === "Runtime.exceptionThrown").map(item => item.params.exceptionDetails.text),
        requests: events.filter(item => item.method === "Network.requestWillBeSent").map(item => item.params.request.url),
    }, null, 2));
    if (traceOutput && status === "ready") {
        const encoded = await evaluate("document.getElementById('trace').textContent");
        await writeFile(traceOutput, Buffer.from(encoded,"base64"));
    } else if (status === "ready") {
        await sleep(250);
        await shot(output);
        if (process.env.SINESI_WEB_KEYBOARD) {
            const directory = process.env.SINESI_WEB_KEYBOARD;
            await mkdir(directory,{recursive:true});
            await evaluate("document.getElementById('workbench').focus()");
            await send("Input.dispatchKeyEvent",{type:"rawKeyDown",key:"F3",code:"F3",windowsVirtualKeyCode:114});
            await send("Input.dispatchKeyEvent",{type:"keyUp",key:"F3",code:"F3",windowsVirtualKeyCode:114});
            await sleep(250);
            await shot(path.join(directory,"chromium-keyboard.png"));
        }
        if (process.env.SINESI_WEB_MATRIX) {
            const directory = process.env.SINESI_WEB_MATRIX;
            await mkdir(directory,{recursive:true});
            const prefs = JSON.parse(await readFile("fixtures/valid/preferences-v2.json","utf8"));
            prefs.display.layout = "inspector_right";
            prefs.display.font = "default";
            await send("Page.addScriptToEvaluateOnNewDocument",{source:`(() => {
                const q = new URL(location.href).searchParams;
                if (!q.has("language")) return;
                const prefs = ${JSON.stringify(prefs)};
                prefs.language=q.get("language");
                prefs.display.representation=q.get("view");
                localStorage.setItem("sinesi-preferences-v2", JSON.stringify(prefs));
            })()`});
            for (const language of ["fr","en","es","it","pt","de"]) {
                for (const view of ["icons","diagram"]) {
                    const url=new URL(base);
                    url.searchParams.set("language",language);
                    url.searchParams.set("view",view);
                    await send("Page.navigate",{url:url.href});
                    let alive=false;
                    for(let attempt=0;attempt<80;attempt++) {
                        await sleep(100);
                        try {
                            alive=await evaluate(`location.href===${JSON.stringify(url.href)} && document.documentElement.dataset.workbench==="ready"`);
                        } catch {}
                        if (alive) break;
                    }
                    if (!alive) throw new Error("Failed matrix case "+language+" "+view);
                    await sleep(150);
                    await shot(path.join(directory,`chromium-${language}-${view}.png`));
                    console.log(JSON.stringify({browser:"chromium",language,view,scale:150,status:"ready"}));
                }
            }
        }
        if (process.env.SINESI_WEB_FLOW) {
            const directory = process.env.SINESI_WEB_FLOW;
            await mkdir(directory, { recursive: true });
            const click = async (x, y) => {
                const position = { button:"left", x, y, clickCount:1 };
                await send("Input.dispatchMouseEvent", {...position, type:"mouseMoved"});
                await send("Input.dispatchMouseEvent", {...position, type:"mousePressed"});
                await send("Input.dispatchMouseEvent", {...position, type:"mouseReleased"});
                await sleep(180);
            };
            const saved = () => evaluate(`new Promise((resolve,reject) => {
                const open = indexedDB.open("sinesi-workbench");
                open.onerror = () => reject(open.error);
                open.onsuccess = () => {
                    const db = open.result;
                    const tx = db.transaction("projects","readonly");
                    const record = tx.objectStore("projects").get("project-lan");
                    record.onsuccess = () => resolve(record.result ? new TextDecoder().decode(record.result) : null);
                    record.onerror = () => reject(record.error);
                    tx.oncomplete = () => db.close();
                };
            })`);
            await send("Browser.setDownloadBehavior", { behavior:"allow", downloadPath:directory });
            await click(49,217);
            await click(336,61);
            let project;
            for (let attempt=0; attempt<20; attempt++) {
                const entry = await saved();
                if (entry) { project=JSON.parse(entry); break; }
                await sleep(150);
            }
            if (project?.devices?.length !== 5) {
                await shot(path.join(directory,"save-failure.png"));
                throw new Error("Saved project must contain the newly added fifth device.");
            }
            await click(446,61);
            const files = await readdir(directory);
            const filename = files.find(name => name.endsWith(".sinesi"));
            if (!filename || !Buffer.from(await readFile(path.join(directory,filename))).equals(Buffer.from(await saved()))) {
                throw new Error("The downloaded project must have the same bytes as IndexedDB.");
            }
            if (process.env.SINESI_WEB_QUOTA) {
                const original = await saved();
                await evaluate(`(() => {
                    const original = IDBObjectStore.prototype.put;
                    window.restoreSinesiTestPut = () => { IDBObjectStore.prototype.put = original; };
                    IDBObjectStore.prototype.put = function(...args) {
                        if (this.name === "projects") throw new DOMException("Storage is full", "QuotaExceededError");
                        return original.apply(this,args);
                    };
                })()`);

                await click(49,217);
                await click(336,61);
                await sleep(400);
                if (await saved() !== original) throw new Error("A rejected local write changed the prior copy.");
                await shot(path.join(directory,"quota.png"));
                await evaluate("window.restoreSinesiTestPut()");
            }
            const coldOffline = process.env.SINESI_WEB_PWA;
            if (coldOffline) {
                let controlled = false;
                for (let attempt = 0; attempt < 100 && !controlled; attempt++) {
                    controlled = await evaluate(
                        'Boolean(navigator.serviceWorker.controller) && document.documentElement.dataset.offline === "ready"',
                    );
                    if (!controlled) await sleep(150);
                }
                if (!controlled) throw new Error("The offline worker did not take control.");
                const manifest = await evaluate('fetch("./manifest.webmanifest").then(response => response.json())');
                if (manifest.display !== "standalone" || manifest.start_url !== "./" ||
                    !["192x192", "512x512"].every(size => manifest.icons.some(icon => icon.sizes === size))) {
                    throw new Error("The workbench manifest is incomplete.");
                }
                const { installabilityErrors } = await send("Page.getInstallabilityErrors");
                if (installabilityErrors.length) throw new Error(JSON.stringify(installabilityErrors));
                await send("Network.emulateNetworkConditions", {
                    offline: true, latency: 0, downloadThroughput: 0, uploadThroughput: 0,
                });
            }
            const beforeReload = events.length;
            await send("Page.reload");
            let reopened = false;
            for (let attempt=0; attempt<60; attempt++) {
                await sleep(100);
                if (await evaluate("document.documentElement.dataset.workbench") === "ready") {
                    reopened = true;
                    break;
                }
            }
            if (!reopened) throw new Error("The workbench did not restart.");
            await sleep(400);
            await shot(path.join(directory,"reopened.png"));
            if ((await saved()) !== (await readFile(path.join(directory,filename),"utf8"))) {
                throw new Error("A reload changed the stored document.");
            }
            if (coldOffline) {
                const cached = events.slice(beforeReload)
                    .filter(event => event.method === "Network.responseReceived" && event.params.response.fromServiceWorker)
                    .map(event => new URL(event.params.response.url).pathname);
                if (!cached.some(path => path.endsWith("sns_web_bg.wasm"))) {
                    throw new Error("The workbench did not restart from the cached WebAssembly module.");
                }
                console.log(JSON.stringify({ installable: true, offlineReload: true, projectBytesPreserved: true, cached }));
                await send("Network.emulateNetworkConditions", {
                    offline: false, latency: 0, downloadThroughput: -1, uploadThroughput: -1,
                });
            }
            if (process.env.SINESI_WEB_RECOVERY) {
                const readDraft = () => evaluate(`new Promise((resolve,reject) => {
                    const open=indexedDB.open("sinesi-workbench");
                    open.onerror=()=>reject(open.error);
                    open.onsuccess=()=>{
                        const db=open.result;
                        const tx=db.transaction("session","readonly");
                        const request=tx.objectStore("session").get("draft");
                        request.onsuccess=()=>resolve(request.result ? JSON.parse(new TextDecoder().decode(request.result.bytes)).devices.length : null);
                        request.onerror=()=>reject(request.error);
                        tx.oncomplete=()=>db.close();
                    };
                })`);
                await click(48,217);
                let draft;
                for(let attempt=0;attempt<40;attempt++) {
                    await sleep(150);
                    draft=await readDraft();
                    if(draft===6)break;
                }
                if(draft!==6 || JSON.parse(await saved()).devices.length!==5) throw new Error("The draft must preserve the separate saved copy.");
                await send("Page.reload");
                for(let attempt=0;attempt<60;attempt++) {
                    await sleep(100);
                    if(await evaluate('document.documentElement.dataset.workbench==="ready"'))break;
                }
                await shot(path.join(directory,"draft-recovered.png"));
                const owned=await evaluate('navigator.locks.request("sinesi-project:project-lan",{ifAvailable:true},lock=>Boolean(lock))');
                if(owned!==false)throw new Error("The active document has no exclusive lock.");
                await click(337,61);
                await sleep(550);
                if(JSON.parse(await saved()).devices.length!==6 || await readDraft()!==null) {
                    throw new Error("Saving the recovered draft must replace the saved project and clear the draft atomically.");
                }
                console.log(JSON.stringify({draftDevices:draft,storedDevices:6,exclusiveLock:!owned}));
            }
            if (process.env.SINESI_WEB_OPEN) {
                await send("Page.setInterceptFileChooserDialog", { enabled: true });
                await click(254,60);
                await shot(path.join(directory,"file-picker.png"));
                let chooser = events.filter(item => item.method === "Page.fileChooserOpened").at(-1);
                if (!chooser) {
                    const trigger = await evaluate("Array.from(document.querySelectorAll('button')).map(button=>({text:button.textContent, x:button.getBoundingClientRect().x,y:button.getBoundingClientRect().y})).filter(entry=>entry.text)");
                    console.log(JSON.stringify({fileDialogButtons:trigger}));
                    const select = trigger.find(button=>/select|choose|ouvrir|file/i.test(button.text));
                    if (select) await click(select.x + 12,select.y + 12);
                    chooser = events.filter(item => item.method === "Page.fileChooserOpened").at(-1);
                }
                if (!chooser) throw new Error("The browser did not open a file chooser.");
                await send("DOM.setFileInputFiles", { files:[process.env.SINESI_WEB_OPEN],backendNodeId:chooser.params.backendNodeId });
                await sleep(600);
                await shot(path.join(directory,"native-source-opened.png"));
                await send("Page.setInterceptFileChooserDialog", { enabled:false });
            }
            if (process.env.SINESI_WEB_IMPORT) {
                await click(659,29);
                await send("Page.setInterceptFileChooserDialog",{enabled:true});
                await click(671,60);
                const chooser=events.filter(item=>item.method==="Page.fileChooserOpened").at(-1);
                if (!chooser) throw new Error("Filius file chooser unavailable.");
                await send("DOM.setFileInputFiles",{files:[process.env.SINESI_WEB_IMPORT],backendNodeId:chooser.params.backendNodeId});
                await sleep(500);
                await shot(path.join(directory,"filius.png"));
                await click(114,167);
                await sleep(500);
                const report = (await readdir(directory)).find(name=>name.endsWith(".json"));
                if (!report) throw new Error("Missing JSON import report download.");
                console.log(JSON.stringify({importReport:report}));
                await send("Page.setInterceptFileChooserDialog",{enabled:false});
            }
            const initialRequests = events.filter(item => item.method === "Network.requestWillBeSent").length;
            await send("Network.emulateNetworkConditions", {offline:true,latency:0,downloadThroughput:0,uploadThroughput:0});
            await click(458,26);
            await shot(path.join(directory,"mission-offline-menu.png"));
            await click(232,319);
            if (process.env.SINESI_WEB_OPEN) await click(691,471);
            await shot(path.join(directory,"mission-offline-started.png"));
            if (process.env.SINESI_WEB_COURSE) {
                const key = async (key, code, windowsVirtualKeyCode) => {
                    await send("Input.dispatchKeyEvent", { type:"rawKeyDown", key, code, windowsVirtualKeyCode });
                    await send("Input.dispatchKeyEvent", { type:"keyUp", key, code, windowsVirtualKeyCode });
                    await sleep(150);
                };
                await key("c","KeyC",67);
                await shot(path.join(directory,"mission-cable-tool.png"));
                if (process.env.SINESI_WEB_STAGE === "cable") {
                    await click(608,602);
                    await click(918,763);
                    await shot(path.join(directory,"mission-connected.png"));
                    await key("c","KeyC",67);
                    await click(432,420);
                    await key("F3","F3",114);
                    await send("Input.dispatchMouseEvent", { type:"mouseMoved",x:1320,y:818 });
                    await send("Input.dispatchMouseEvent", { type:"mouseWheel",x:1320,y:818,deltaX:0,deltaY:650 });
                    await sleep(300);
                    await shot(path.join(directory,"mission-ping-panel.png"));
                    if (process.env.SINESI_WEB_COMPLETE) {
                        await click(1242,462);
                        await send("Input.dispatchKeyEvent",{type:"rawKeyDown",key:"a",code:"KeyA",modifiers:4,windowsVirtualKeyCode:65});
                        await send("Input.dispatchKeyEvent",{type:"keyUp",key:"a",code:"KeyA",modifiers:4,windowsVirtualKeyCode:65});
                        await send("Input.insertText",{text:"192.168.1.4"});
                        await sleep(100);
                        await click(1211,510);
                        await click(45,245);
                        const delays = await evaluate(`new Promise(resolve=>{
                            const times=[];
                            function sample(time) {
                                times.push(time);
                                if (times.length<50) requestAnimationFrame(sample); else
                                    resolve(times.slice(1).map((time,i)=>time-times[i]).sort((a,b)=>a-b));
                            }
                            requestAnimationFrame(sample);
                        })`);
                        await click(44,245);
                        await shot(path.join(directory,"mission-offline-finished.png"));
                        console.log(JSON.stringify({animationFrameP95Ms:delays[Math.floor(delays.length*0.95)]}));
                        await click(658,28);
                        await shot(path.join(directory,"expert-export-location.png"));
                        if (process.env.SINESI_WEB_EXPORT) {
                            await click(758,61);
                            await shot(path.join(directory,"document-exports.png"));
                            await click(501,376);
                            await sleep(550);
                            await click(501,399);
                            await sleep(550);
                            await click(516,467);
                            await sleep(700);
                            const png=await readFile(path.join(directory,"network.png"));
                            const svg=await readFile(path.join(directory,"network.svg"),"utf8");
                            const pdf=await readFile(path.join(directory,"network-report.pdf"));
                            if (png.subarray(0,4).toString("hex") !== "89504e47" || pdf.subarray(0,5).toString()!=="%PDF-" ||
                                !svg.startsWith("<svg") || !svg.includes("<path") || !svg.endsWith("</svg>")) {
                                throw new Error("The PNG, SVG or PDF download has an invalid format.");
                            }
                            console.log(JSON.stringify({pngBytes:png.length,svgBytes:Buffer.byteLength(svg),pdfBytes:pdf.length}));
                        }
                    }
                }
            }
            console.log(JSON.stringify({ saved:filename, devices:project.devices.length,
                requestsSinceOffline:events.filter(item => item.method === "Network.requestWillBeSent").length - initialRequests }));
        }
    } else {
        process.exitCode = 1;
    }
} finally {
    connection?.close();
    if (chrome.exitCode === null && chrome.signalCode === null) {
        const exited = new Promise(resolve => chrome.once("exit", resolve));
        chrome.kill("SIGTERM");
        const deadline = setTimeout(() => chrome.kill("SIGKILL"), 3500);
        await exited;
        clearTimeout(deadline);
    }
    await rm(profile, {recursive: true, force: true});
}
