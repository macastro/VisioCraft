//! VisioCraft live collaboration (L6): the only network besides the assistant.
//!
//! - [`Hub`]: rooms, roles and invite tokens, the ordering server per room, presence and
//!   revision history — network-free, so it is tested directly.
//! - [`serve`]: a WebSocket server around the hub (`visiocraft-server`), persisting rooms as
//!   `.vcraft` files.
//! - [`Connection`]: a client connection on a background thread.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod hub;
#[cfg(not(target_arch = "wasm32"))]
mod net;

pub use hub::{Hub, Out};
#[cfg(not(target_arch = "wasm32"))]
pub use net::{Connection, serve};
pub use visiocraft_collab::{Presence, Revision, Role, Wire};
