import init, { start_workbench } from "./pkg/sns_web.js";
import offlineText from "./offline-messages.js";

const message = document.getElementById("message");
const canvas = document.getElementById("workbench");

function offlineUnavailable() {
    const status = document.getElementById("offline-status");
    let language = navigator.language.split("-")[0];
    try {
        language = JSON.parse(localStorage.getItem("sinesi-preferences-v2"))?.language ?? language;
    } catch {}
    status.textContent = offlineText[language] ?? offlineText.fr;
    status.hidden = false;
    document.documentElement.dataset.offline = "unavailable";
}

async function enableOffline() {
    if (!("serviceWorker" in navigator)) return offlineUnavailable();
    const registration = await navigator.serviceWorker.register(
        new URL("./service-worker.js", import.meta.url), { updateViaCache: "none" },
    );
    const watch = () => {
        const worker = registration.installing;
        worker?.addEventListener("statechange", () => {
            if (worker.state === "redundant" && !registration.active) offlineUnavailable();
        });
    };
    registration.addEventListener("updatefound", watch);
    watch();
    await navigator.serviceWorker.ready;
    document.getElementById("offline-status").hidden = true;
    document.documentElement.dataset.offline = "ready";
}

enableOffline().catch(offlineUnavailable);
try {
    await init();
    canvas.hidden = false;
    message.hidden = true;
    await start_workbench(canvas, new URLSearchParams(location.search).get("renderer") === "webgl");
    document.documentElement.dataset.workbench = "ready";
} catch (error) {
    canvas.hidden = true;
    message.hidden = false;
    message.textContent = "L’atelier ne peut pas démarrer. " + String(error);
    document.documentElement.dataset.workbench = "failed";
}
