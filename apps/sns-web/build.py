#!/usr/bin/env python3
"""Build the static workbench into an explicit output directory."""
import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess

APP = Path(__file__).resolve().parent
ROOT = APP.parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--wasm-bindgen", default="wasm-bindgen")
    parser.add_argument("--debug", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    target = (ROOT / Path(os.environ.get("CARGO_TARGET_DIR", "target"))).resolve()
    lockfile = (ROOT / "Cargo.lock").read_text()
    expected = re.search(r'name = "wasm-bindgen"\nversion = "([^"]+)"', lockfile)[1]
    actual = subprocess.check_output([args.wasm_bindgen, "--version"], text=True).split()[-1]
    if actual != expected:
        raise SystemExit(f"wasm-bindgen {expected} required by Cargo.lock. Found {actual}.")
    command = ["cargo", "build", "-p", "sns-web", "--target", "wasm32-unknown-unknown",
               "--locked", "--offline"]
    if not args.debug:
        command.append("--release")
    subprocess.run(command, cwd=ROOT, check=True)
    package = output / "pkg"
    package.mkdir(parents=True, exist_ok=True)
    binary = target / "wasm32-unknown-unknown" / ("debug" if args.debug else "release") / "sns_web.wasm"
    subprocess.run([args.wasm_bindgen, "--target", "web", "--no-typescript",
                    "--out-dir", str(package), str(binary)], check=True)
    for source in (APP / "static").iterdir():
        shutil.copyfile(source, output / source.name)
    print(output)


if __name__ == "__main__":
    main()
