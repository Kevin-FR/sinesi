//! Versioned local collaboration messages and authoritative editing.
mod session;
mod wire;

pub use session::{Decision, Host, Replica};
pub use wire::*;
