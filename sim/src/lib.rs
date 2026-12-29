//! The rules of the game, with no engine, rendering or I/O.
//!
//! Distances are in Source units (1 unit = 1 inch) so that values such as
//! 250 u/s mean the same thing they do in Counter-Strike. Axes match Godot:
//! Y is up and a yaw of zero faces -Z.

pub mod arena;
pub mod awareness;
pub mod body;
pub mod bomb;
pub mod bot;
pub mod cistern;
pub mod client;
pub mod crew;
pub mod dealt;
pub mod depot;
pub mod duel;
pub mod game;
pub mod grenade;
pub mod gun;
pub mod loose;
pub mod mark;
pub mod mates;
pub mod movement;
pub mod nav;
pub mod past;
pub mod portal;
pub mod random;
pub mod rifle;
pub mod rounds;
pub mod sensor;
pub mod shop;
pub mod tactics;
pub mod target;
pub mod tuning;
pub mod viaduct;
pub mod world;

pub use arena::{Level, Map};
pub use client::{Client, Keys};
pub use game::{Game, Shot};
pub use glam::Vec3;
pub use movement::{Input, State, step};
pub use portal::Space;
pub use tuning::{BotSkill, Tuning};
pub use world::{Brush, Hull, Trace, World};

pub const TICK_RATE: u32 = 128;
pub const TICK: f32 = 1.0 / TICK_RATE as f32;
