//! Versioned local collaboration messages and authoritative editing.
mod classroom;
mod session;
mod wire;

pub use classroom::*;
pub use session::{Decision, Host, Replica};
pub use wire::*;
