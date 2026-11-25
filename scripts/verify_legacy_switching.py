#!/usr/bin/env python3
"""Compare the historical corpus with two Sinesi CLIs for R-COMPAT-01."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[1]
SCENARIO_LIMITS = {
    "scenario.json": 3_000_000,
    "network-scenario.json": 8_000_000,
    "extension-scenario.json": 3_000_000,
    "response-wait-scenario.json": 10_000_000,
    "link-conditions-scenario.json": 48_001_000,
}
RUNTIME_EXPORTS = {
    "trace": "trace.jsonl",
    "checkpoint": "checkpoint.json",
    "recording": "recording.json",
}


def read_json(path):
    return json.loads(path.read_bytes())


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def run(cli, *args, expected=0):
    result = subprocess.run([cli, *map(str, args)], capture_output=True, timeout=30)
    if result.returncode != expected:
        raise RuntimeError(f"{cli.name} {args}: exit {result.returncode} "
                           f"(expected {expected}): {result.stderr.decode(errors='replace')}")
    return result.stdout


def compare(results, label, older, current):
    results.append({"case": label, "identical": older == current,
                    "reference_sha256": sha256(older), "current_sha256": sha256(current)})


def compare_runtime(results, label, command, inputs, clis, work, until_us):
    outputs = []
    for index, (cli, source) in enumerate(zip(clis, inputs, strict=True)):
        exports = {name: work / f"{index}-{filename}" for name, filename in RUNTIME_EXPORTS.items()}
        flags = [item for name, output in exports.items() for item in (f"--{name}", output)]
        summary = run(cli, command, source, "--until-us", until_us, "--max-events", 20_000, *flags)
        outputs.append({"summary": summary, **{name: p.read_bytes() for name, p in exports.items()}})
    for name in outputs[0]:
        compare(results, f"{label}/{name}", outputs[0][name], outputs[1][name])


def write_start_scenario(path, project):
    scenario = {"scenario_schema_version": 2, "project": project, "seed": "42",
                "actions": [], "prototype_servers": [], "network_actions": []}
    path.write_text(json.dumps(scenario, ensure_ascii=False), encoding="utf-8")
    return path


def verify(clis, work):
    results = []
    fixtures = ROOT / "fixtures/valid"
    for source in sorted(fixtures.glob("*.json")):
        project = read_json(source)
        if "project_id" not in project or not 1 <= project.get("schema_version", 0) <= 9:
            continue
        label = f"projet/{source.name}"
        compare(results, f"{label}/validation", *(run(cli, "validate", source) for cli in clis))
        scenario = write_start_scenario(work / "project-scenario.json", project)
        compare_runtime(results, label, "run", (scenario, scenario), clis, work, 1_000_000)

    for name, until_us in SCENARIO_LIMITS.items():
        source = fixtures / name
        compare_runtime(results, f"scénario/{name}", "run", (source, source), clis, work, until_us)
    checkpoint = fixtures / "checkpoint-v1-unconfigured.json"
    compare_runtime(results, f"reprise/{checkpoint.name}", "resume", (checkpoint, checkpoint),
                    clis, work, 3_000_000)

    for source in sorted((ROOT / "crates/sns-missions/missions").glob("*.json")):
        mission = read_json(source)
        if mission["project"]["schema_version"] > 9:
            continue
        label = f"mission/{source.name}"
        compare(results, f"{label}/correction-initiale",
                *(run(cli, "mission-check", source, expected=2) for cli in clis))
        scenario = write_start_scenario(work / "mission-scenario.json", mission["project"])
        compare_runtime(results, label, "run", (scenario, scenario), clis, work, 1_000_000)

    corpus = read_json(ROOT / "docs/audit/exemples.json")["examples"]
    for entry in corpus:
        source = ROOT / entry["path"]
        before = sha256(source.read_bytes())
        label = f"import/{source.name}"
        projects = [work / f"import-{index}.json" for index in range(2)]
        reports = [work / f"report-{index}.json" for index in range(2)]
        for cli, project, report in zip(clis, projects, reports, strict=True):
            run(cli, "import-filius", source, "--output", project, "--report", report)
        compare(results, f"{label}/projet", *(p.read_bytes() for p in projects))
        compare(results, f"{label}/rapport", *(p.read_bytes() for p in reports))
        scenarios = [write_start_scenario(work / f"import-scenario-{i}.json", read_json(project))
                     for i, project in enumerate(projects)]
        compare_runtime(results, label, "run", scenarios, clis, work, 1_000_000)
        if sha256(source.read_bytes()) != before:
            raise RuntimeError(f"Archive changed: {source}")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("current", type=Path)
    args = parser.parse_args()
    clis = (args.reference.resolve(strict=True), args.current.resolve(strict=True))
    with TemporaryDirectory(prefix="sinesi-r-compat-01-") as folder:
        results = verify(clis, Path(folder))
    differences = sum(not result["identical"] for result in results)
    print(json.dumps({"reference_cli_sha256": sha256(clis[0].read_bytes()),
                      "current_cli_sha256": sha256(clis[1].read_bytes()),
                      "comparisons": len(results), "differences": differences,
                      "results": results}, ensure_ascii=False, indent=2))
    return 1 if differences else 0


if __name__ == "__main__":
    raise SystemExit(main())
