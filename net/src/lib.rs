//! Playing together over UDP.
//!
//! The server runs the real game. Every player's machine runs its own actions
//! ahead of the server, so nothing waits for the network, and shows the others
//! slightly in the past, between two known positions.
//!
//! `Server` and `Link` do no I/O themselves; packets go in and out as bytes.
//! That lets tests put them on a simulated bad connection.

mod ballot;
mod clock;
pub mod delta;
pub mod link;
pub mod pace;
pub mod protocol;
pub mod server;
pub mod socket;

pub use link::{Link, Status};
pub use server::{Mode, Server, Settings};

pub const DEFAULT_PORT: u16 = 27128;
