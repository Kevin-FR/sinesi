#!/usr/bin/env python3
"""Compare canonical JSONL from the native CLI, Node wasm and Chromium wasm."""
import argparse
import base64
from functools import partial
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import shutil
import subprocess
from threading import Thread

SCENARIOS = ("network-scenario.json", "extension-scenario.json")
NODE = """import { readFile, writeFile } from 'node:fs/promises';
import init, { run_scenario } from './sns_web.js';
await init({module_or_path: await readFile('./sns_web_bg.wasm')});
const input = await readFile('./scenario.json');
await writeFile('./node.jsonl', run_scenario(input));
"""
HTML = """<!doctype html><meta charset="utf-8"><output id="trace"></output>
<script type="module">
import init, { run_scenario } from './sns_web.js';
await init();
const response = await fetch('./scenario.json');
if (!response.ok) throw Error('scenario HTTP ' + response.status);
const trace = run_scenario(new Uint8Array(await response.arrayBuffer()));
const chunkSize = 16384;
let binary = '';
for (let offset = 0; offset < trace.length; offset += chunkSize) {
  binary += String.fromCharCode(...trace.subarray(offset, offset + chunkSize));
}
document.getElementById('trace').textContent = btoa(binary);
</script>
"""


def run(args, **kwargs):
    return subprocess.run(args, check=True, timeout=120, **kwargs)


def qualify(scenario, web, native, output, chrome):
    root = output / scenario.stem
    root.mkdir()
    shutil.copyfile(web / "sns_web.js", root / "sns_web.js")
    shutil.copyfile(web / "sns_web_bg.wasm", root / "sns_web_bg.wasm")
    if (web / "snippets").is_dir():
        shutil.copytree(web / "snippets", root / "snippets")
    shutil.copyfile(scenario, root / "scenario.json")
    (root / "trace.mjs").write_text(NODE, encoding="utf-8")
    (root / "trace.html").write_text(HTML, encoding="utf-8")

    with (root / "native-summary.json").open("wb") as log:
        run([native, "run", scenario, "--trace", root / "native.jsonl"], stdout=log)
    run(["node", "trace.mjs"], cwd=root)

    handler = partial(SimpleHTTPRequestHandler, directory=root)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            completed = run([
                chrome, "--headless", "--no-first-run", "--disable-background-networking",
                f"--user-data-dir={root / 'chromium-profile'}", "--dump-dom",
                "--virtual-time-budget=10000",
                f"http://127.0.0.1:{server.server_port}/trace.html",
            ], capture_output=True)
        finally:
            server.shutdown()
            thread.join()

    match = re.search(rb'<output id="trace">([+/0-9A-Za-z=]+)</output>', completed.stdout)
    if not match:
        raise ValueError(f"{scenario.name}: Chromium did not return a trace. {completed.stderr.decode(errors='replace')}")
    browser_trace = base64.b64decode(match.group(1), validate=True)
    (root / "chromium.jsonl").write_bytes(browser_trace)

    cli_trace = (root / "native.jsonl").read_bytes()
    node_trace = (root / "node.jsonl").read_bytes()
    if cli_trace != node_trace or cli_trace != browser_trace:
        raise ValueError(f"{scenario.name}: at least one trace differs from the native CLI")
    print(f"{scenario.name}: native = Node = Chromium, {cli_trace.count(bytes([10]))} events, sha256 {sha256(cli_trace).hexdigest()}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web", type=Path, required=True, help="wasm-bindgen --target web output")
    parser.add_argument("--native", type=Path, required=True, help="native sinesi executable")
    parser.add_argument("--chrome", type=Path, required=True, help="Chromium executable")
    parser.add_argument("--output", type=Path, required=True, help="new directory for evidence")
    args = parser.parse_args()

    root = Path(__file__).resolve().parents[2]
    output = args.output.resolve()
    output.mkdir()
    print(run(["node", "--version"], capture_output=True, text=True).stdout.strip())
    print(run([args.chrome.resolve(), "--version"], capture_output=True, text=True).stdout.strip())
    for name in SCENARIOS:
        qualify(root / "fixtures" / "valid" / name, args.web.resolve(), args.native.resolve(),
                output, args.chrome.resolve())


if __name__ == "__main__":
    main()
