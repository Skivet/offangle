//! What players and servers say to each other.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sim::crew::Intel;
use sim::game::Input;
use sim::{Game, Map, Shot};

/// Different builds don't understand each other.
pub fn version() -> u64 {
    env!("RULES_VERSION").parse().expect("set by build.rs")
}

/// Packets up to this size pass every common network in one piece.
pub const MAX_PACKET: usize = 1200;
/// A server never answers strangers with more than they sent, so it can't be
/// abused to flood someone else.
pub const HELLO_SIZE: usize = 256;
pub const MAX_NAME: usize = 16;
/// Inputs are repeated until confirmed, but no more than this many at once.
pub const MAX_REPEATS: usize = 8;

#[derive(Debug, Serialize, Deserialize)]
pub enum FromPlayer {
    /// Asks to join. The first time without a `ticket`; the server hands one
    /// out to prove that the sender's address is real.
    Hello {
        version: u64,
        ticket: u64,
        name: String,
    },
    Play {
        session: u64,
        /// The latest snapshot received.
        have: u32,
        /// The number of the first input; the others follow it.
        first: u32,
        inputs: Vec<Input>,
    },
    Bye {
        session: u64,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum FromServer {
    Ticket(u64),
    Welcome {
        session: u64,
    },
    Refused(Refusal),
    /// A piece of a snapshot, as its difference from snapshot `base`.
    Part {
        session: u64,
        tick: u32,
        base: u32,
        part: u8,
        parts: u8,
        bytes: Vec<u8>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    Full,
    OtherVersion,
    /// The server closed or the player was gone for too long.
    Closed,
}

/// The game from a player's own point of view: they are fighter 0 of team 0.
/// It includes enemies they can't see, so a modified game could show those.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    /// Which match this is; a new one may be on another map.
    pub match_number: u32,
    pub map: Map,
    /// The last input that went into this.
    pub confirmed: u32,
    /// How many ticks before it was needed the latest input arrived. Negative
    /// if it was late.
    pub early: i32,
    pub players: Vec<PlayerInfo>,
    pub intel: Intel,
    pub game: Game,
    /// Shots since the last snapshot the player confirmed, with their tick.
    pub shots: Vec<(u32, Shot)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub name: String,
    pub bot: bool,
    /// Round trip in milliseconds.
    pub ping: u16,
}

pub fn pack<T: Serialize>(message: &T) -> Vec<u8> {
    postcard::to_stdvec(message).expect("messages can always be written")
}

pub fn unpack<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}

/// Keeps names short and printable.
pub fn clean_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    if name.is_empty() {
        "Player".into()
    } else {
        name
    }
}
