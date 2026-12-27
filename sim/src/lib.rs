//! The rules of the game, with no engine, rendering or I/O.
//!
//! Distances are in Source units (1 unit = 1 inch) so that values such as
//! 250 u/s mean the same thing they do in Counter-Strike. Axes match Godot:
//! Y is up and a yaw of zero faces -Z.

pub mod arena;
pub mod client;
pub mod game;
pub mod movement;
pub mod rifle;
pub mod target;
pub mod tuning;
pub mod world;

pub use client::{Client, Keys};
pub use game::{Game, Shot};
pub use glam::Vec3;
pub use movement::{Input, State, step};
pub use tuning::Tuning;
pub use world::{Brush, Hull, Trace, World};

pub const TICK_RATE: u32 = 128;
pub const TICK: f32 = 1.0 / TICK_RATE as f32;
