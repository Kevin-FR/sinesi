#!/usr/bin/env python3
"""Compare canonical JSONL from the native CLI, Node wasm and Chromium wasm."""
import argparse
from functools import partial
from hashlib import sha256
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import shutil
import subprocess
from threading import Thread

SCENARIOS = ("network-scenario.json", "extension-scenario.json")
NODE = """import { readFile, writeFile } from 'node:fs/promises';
import init, { run_scenario, run_scenario_through } from './sns_web.js';
await init({module_or_path: await readFile('./sns_web_bg.wasm')});
const input = await readFile('./scenario.json');
const horizon = process.argv[2];
await writeFile('./node.jsonl', horizon === undefined
    ? run_scenario(input) : run_scenario_through(input, BigInt(horizon)));
"""
HTML = """<!doctype html><meta charset="utf-8"><output id="trace"></output>
<script type="module">
import init, { run_scenario, run_scenario_through } from './sns_web.js';
await init();
const response = await fetch('./scenario.json');
if (!response.ok) throw Error('scenario HTTP ' + response.status);
const input = new Uint8Array(await response.arrayBuffer());
const horizon = __SINESI_HORIZON__;
const trace = horizon === null ? run_scenario(input) : run_scenario_through(input, horizon);
const chunkSize = 16384;
let binary = '';
for (let offset = 0; offset < trace.length; offset += chunkSize) {
  binary += String.fromCharCode(...trace.subarray(offset, offset + chunkSize));
}
const output = document.getElementById('trace');
output.textContent = btoa(binary);
output.dataset.status = 'ready';
</script>
"""


def run(args, **kwargs):
    return subprocess.run(args, check=True, timeout=120, **kwargs)


def qualify(scenario, web, native, output, chrome, until_us):
    root = output / scenario.stem
    root.mkdir()
    shutil.copyfile(web / "sns_web.js", root / "sns_web.js")
    shutil.copyfile(web / "sns_web_bg.wasm", root / "sns_web_bg.wasm")
    if (web / "snippets").is_dir():
        shutil.copytree(web / "snippets", root / "snippets")
    shutil.copyfile(scenario, root / "scenario.json")
    (root / "trace.mjs").write_text(NODE, encoding="utf-8")
    html = HTML.replace("__SINESI_HORIZON__", "null" if until_us is None else f"{until_us}n")
    (root / "trace.html").write_text(html, encoding="utf-8")

    horizon = [] if until_us is None else [str(until_us)]
    stop = ["--until-us", *horizon] if horizon else []
    with (root / "native-summary.json").open("wb") as log:
        run([native, "run", scenario, "--trace", root / "native.jsonl", *stop], stdout=log)
    run(["node", "trace.mjs", *horizon], cwd=root)

    handler = partial(SimpleHTTPRequestHandler, directory=root)
    with ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        thread = Thread(target=server.serve_forever)
        thread.start()
        try:
            run(["node", Path(__file__).with_name("verify_workbench_chromium.mjs")], env={
                **os.environ,
                "SINESI_CHROME": str(chrome),
                "SINESI_WEB_URL": f"http://127.0.0.1:{server.server_port}/trace.html",
                "SINESI_WEB_TRACE_OUTPUT": str(root / "chromium.jsonl"),
            })
        finally:
            server.shutdown()
            thread.join()

    browser_trace = (root / "chromium.jsonl").read_bytes()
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
    parser.add_argument("--scenario", type=Path, action="append", help="scenario to compare, repeat for several")
    parser.add_argument("--until-us", type=int, help="shared virtual time limit for recurring timers")
    args = parser.parse_args()
    if args.until_us is not None and not 0 <= args.until_us <= 2**64 - 1:
        parser.error("--until-us must fit into an unsigned 64-bit integer")

    root = Path(__file__).resolve().parents[2]
    output = args.output.resolve()
    output.mkdir()
    print(run(["node", "--version"], capture_output=True, text=True).stdout.strip())
    print(run([args.chrome.resolve(), "--version"], capture_output=True, text=True).stdout.strip())
    scenarios = args.scenario or [root / "fixtures" / "valid" / name for name in SCENARIOS]
    for scenario in scenarios:
        qualify(scenario.resolve(), args.web.resolve(), args.native.resolve(),
                output, args.chrome.resolve(), args.until_us)


if __name__ == "__main__":
    main()
