use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn portable_extensions_execute_in_the_headless_runner_and_replay() {
    let project = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/valid/extension-scenario.json"
    );
    let temp = tempfile::tempdir().unwrap();
    let run_trace = temp.path().join("run.jsonl");
    let replay_trace = temp.path().join("replay.jsonl");
    let recording = temp.path().join("recording.json");

    let output = Command::new(env!("CARGO_BIN_EXE_sinesi"))
        .args(["run", project, "--until-us", "900000", "--trace"])
        .arg(&run_trace)
        .arg("--recording")
        .arg(&recording)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let replay = Command::new(env!("CARGO_BIN_EXE_sinesi"))
        .arg("replay")
        .arg(&recording)
        .arg("--trace")
        .arg(&replay_trace)
        .output()
        .unwrap();
    assert!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    let trace = fs::read_to_string(run_trace).unwrap();
    assert_eq!(trace, fs::read_to_string(replay_trace).unwrap());
    let facts: Vec<Value> = trace
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        facts
            .iter()
            .any(|fact| fact["type"] == "extension.event" && fact["device_id"] == "host-b")
    );
    assert!(facts.iter().any(|fact| {
        fact["type"] == "application.data.received"
            && fact["payload"]["application"] == "custom-client"
            && fact["payload"]["data_base64"] == STANDARD.encode(b"Bonjour? !")
    }));
    assert!(
        facts
            .iter()
            .filter(|fact| fact["type"] == "http.response.sent")
            .any(|fact| {
                let wire = STANDARD
                    .decode(fact["payload"]["response_base64"].as_str().unwrap())
                    .unwrap();
                let wire = String::from_utf8(wire).unwrap();
                wire.starts_with("HTTP/1.1 200")
                    && wire.contains("<h1>Salle de classe</h1><p>Page dynamique</p>")
            })
    );
}
