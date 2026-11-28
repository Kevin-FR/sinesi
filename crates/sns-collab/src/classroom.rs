use serde::{Deserialize, Serialize};
use sns_model::{Decimal, Id};
use std::collections::BTreeMap;

pub const MAX_CLASSROOM_PARTICIPANTS: usize = 30;
pub const MAX_CLASSROOM_REPORTS: usize = 64;
pub const MAX_OBSERVED_EVENTS: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub revision: Decimal,
    pub generation: Decimal,
    pub sequence: Decimal,
    pub simulation: Option<SimulationObservation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationObservation {
    pub time_us: Decimal,
    pub running: bool,
    pub events: Vec<ObservedEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservedEvent {
    pub sequence: Decimal,
    pub time_us: Decimal,
    pub kind: String,
    pub device: Id,
}

impl Projection {
    pub fn follows(&self, previous: Option<&Self>, revision: u64) -> bool {
        self.revision.0 == revision
            && self.generation.0 > 0
            && self.sequence.0 > 0
            && previous.is_none_or(|old| {
                self.generation.0 > old.generation.0
                    || self.generation == old.generation
                        && self.revision == old.revision
                        && self.sequence.0 > old.sequence.0
                        && old.simulation.is_some()
                        && match (&self.simulation, &old.simulation) {
                            (Some(new), Some(old)) => new.time_us.0 >= old.time_us.0,
                            _ => true,
                        }
            })
            && self.simulation.as_ref().is_none_or(|state| {
                state.events.len() <= MAX_OBSERVED_EVENTS
                    && state.events.windows(2).all(|events| {
                        events[0].sequence.0 < events[1].sequence.0
                            && events[0].time_us.0 <= events[1].time_us.0
                    })
                    && state.events.iter().all(|event| {
                        event.sequence.0 > 0
                            && event.time_us.0 <= state.time_us.0
                            && !event.kind.is_empty()
                            && event.kind.len() <= 96
                            && event.kind.bytes().all(|b| {
                                b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)
                            })
                    })
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MissionSubmission {
    pub id: Id,
    pub mission: String,
    pub hints_used: u8,
    pub stars: Option<u8>,
    pub objectives: BTreeMap<String, bool>,
}

impl MissionSubmission {
    pub(crate) fn valid(&self) -> bool {
        let mission_id = |id: &str| {
            (1..=64).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        };
        mission_id(&self.mission)
            && (1..=12).contains(&self.objectives.len())
            && self.objectives.keys().all(|id| mission_id(id))
            && self.hints_used <= 5
            && self.stars
                == self
                    .objectives
                    .values()
                    .all(|done| *done)
                    .then(|| 3_u8.saturating_sub(self.hints_used).max(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmissionReceipt {
    pub id: Id,
    pub error: Option<String>,
}
