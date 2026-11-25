import init, { start_workbench } from "./pkg/sns_web.js";

const message = document.getElementById("message");
const canvas = document.getElementById("workbench");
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
