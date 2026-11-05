//! VisioCraft's BYOK assistant (L6, plan §4): 13 providers with your own key (or local models
//! where nothing leaves the machine), three wire formats, and an agent that **thinks in graphs**:
//! it describes nodes and edges (`propose_graph`) or diagram code and lets the engine choose
//! shapes, lay out and route; changes are previewed on a branch the user applies or discards.
//! No telemetry; keys stay on this machine.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod agent;
pub mod eval;
pub mod keys;
pub mod providers;
pub mod tools;
pub mod transport;
pub mod wire;

pub use agent::{Agent, Event, Outcome, Settings, run};
pub use tools::Mode;

#[cfg(test)]
mod tests;
