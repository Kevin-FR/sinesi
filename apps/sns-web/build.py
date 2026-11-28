#!/usr/bin/env python3
"""Build the static workbench into an explicit output directory."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

APP = Path(__file__).resolve().parent
ROOT = APP.parent.parent


def stage_static_files(directory):
    worker = APP / "static/service-worker.js"
    for source in sorted((APP / "static").iterdir()):
        if source != worker:
            shutil.copyfile(source, directory / source.name)
    catalog = json.loads((ROOT / "crates/sns-i18n/locales/messages.json").read_text(encoding="utf-8"))
    (directory / "offline-messages.js").write_text(
        "export default " + json.dumps(catalog["web_offline_unavailable"], ensure_ascii=False) + ";\n",
        encoding="utf-8",
    )
    return worker.read_text(encoding="utf-8")


def write_worker(directory, template):
    files = sorted(entry for entry in directory.rglob("*") if entry.is_file())
    digests = {entry.relative_to(directory).as_posix(): hashlib.sha256(entry.read_bytes()).hexdigest()
               for entry in files}
    manifest = json.dumps(digests, separators=(",", ":"), sort_keys=True)
    release = hashlib.sha256((template + manifest).encode("utf-8")).hexdigest()
    worker = template.replace("__SINESI_FILES__", manifest).replace("__SINESI_RELEASE__", release)
    (directory / "service-worker.js").write_text(worker, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--wasm-bindgen", default="wasm-bindgen")
    parser.add_argument("--debug", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    target = (ROOT / Path(os.environ.get("CARGO_TARGET_DIR", "target"))).resolve()
    lockfile = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    expected = re.search(r'name = "wasm-bindgen"\nversion = "([^"]+)"', lockfile)[1]
    actual = subprocess.check_output([args.wasm_bindgen, "--version"], text=True).split()[-1]
    if actual != expected:
        raise SystemExit(f"wasm-bindgen {expected} required by Cargo.lock. Found {actual}.")
    command = ["cargo", "build", "-p", "sns-web", "--target", "wasm32-unknown-unknown",
               "--locked", "--offline"]
    if not args.debug:
        command.append("--release")
    subprocess.run(command, cwd=ROOT, check=True)
    binary = target / "wasm32-unknown-unknown" / ("debug" if args.debug else "release") / "sns_web.wasm"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".sinesi-build-", dir=output.parent) as work:
        staged = Path(work)
        subprocess.run([args.wasm_bindgen, "--target", "web", "--no-typescript",
                        "--out-dir", str(staged / "pkg"), str(binary)], check=True)
        write_worker(staged, stage_static_files(staged))
        files = [entry for entry in staged.rglob("*") if entry.is_file()]
        # Publish the worker last. Older workers keep their complete snapshots.
        for file in sorted(files, key=lambda entry: (entry == staged / "service-worker.js", entry)):
            target_file = output / file.relative_to(staged)
            target_file.parent.mkdir(parents=True, exist_ok=True)
            file.replace(target_file)
    print(output)


if __name__ == "__main__":
    main()
