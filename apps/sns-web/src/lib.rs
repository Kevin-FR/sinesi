//! Browser adapter of the portable scenario runner.
#[cfg(target_arch = "wasm32")]
mod workbench;

use sns_engine::{Engine, Limits, Termination};

const EVENT_BUDGET: usize = 100_000;

/// Execute a portable scenario with the same seed and bounds as the default CLI run.
/// The caller owns loading and storing these bytes.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn run_scenario(input: &[u8]) -> Result<Vec<u8>, String> {
    run(input, None)
}

/// Execute through a virtual-time horizon, including scenarios with recurring timers.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn run_scenario_through(input: &[u8], until_us: u64) -> Result<Vec<u8>, String> {
    run(input, Some(until_us))
}

fn run(input: &[u8], until_us: Option<u64>) -> Result<Vec<u8>, String> {
    let scenario = sns_project::parse_scenario(input).map_err(|error| error.to_string())?;
    let mut engine =
        Engine::new(scenario, None, Limits::default()).map_err(|error| error.to_string())?;
    let report = engine
        .run(EVENT_BUDGET, until_us)
        .map_err(|error| error.to_string())?;
    if report.termination == Termination::EventBudget {
        return Err("resource.limit_exceeded: event_budget".into());
    }
    Ok(engine.canonical_trace())
}
