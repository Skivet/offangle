//! What players and servers say to each other.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sim::crew::Intel;
use sim::game::{Hit, Input};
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
pub const MAX_TEXT: usize = 100;
/// Inputs are repeated until confirmed, but no more than this many at once.
pub const MAX_REPEATS: usize = 8;

#[derive(Debug, Serialize, Deserialize)]
pub enum FromPlayer {
    /// Asks to join. The first time without a `ticket`; the server hands one
    /// out to prove that the sender's address is real.
    Hello {
        version: u64,
        ticket: u64,
        /// Shows that the player knows the password without telling it.
        proof: [u8; 32],
        name: String,
    },
    Play {
        session: u64,
        /// The latest snapshot received.
        have: u32,
        /// The number of the first input; the others follow it.
        first: u32,
        inputs: Vec<Input>,
        times: Times,
    },
    Bye {
        session: u64,
    },
    /// Repeated until a snapshot confirms the number.
    Say {
        session: u64,
        /// Counts up from 1.
        number: u32,
        team: bool,
        text: String,
    },
}

/// Tells the server when a player did something, all in seconds.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Times {
    /// What the player's clock shows.
    pub now: f64,
    /// How long they have had the latest snapshot.
    pub kept: f32,
    /// How long ago the last of the inputs ended. Slightly negative at low
    /// frame rates, where clicks are known less exactly.
    pub age: f32,
}

impl Times {
    pub fn is_sane(&self) -> bool {
        let kept = (0.0..1.0).contains(&self.kept);
        self.now.is_finite() && kept && (-0.1..1.0).contains(&self.age)
    }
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
    WrongPassword,
    /// Too many wrong passwords; try again in a minute.
    Locked,
    OtherVersion,
    /// The server closed or the player was gone for too long.
    Closed,
}

/// The game from a player's own point of view: they are fighter 0 of team 0.
/// Enemies they can't see or hear are left out.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    /// Which match this is; a new one may be on another map.
    pub match_number: u32,
    pub map: Map,
    /// How often the player changed teams. Everything looks different then.
    pub moves: u32,
    /// They get a place in the other team as soon as possible.
    pub moving: bool,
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
    /// The same for kills that were only certain some time after the shot.
    pub landed: Vec<(u32, (usize, Hit))>,
    /// The number of the last chat message received from this player.
    pub said: u32,
    /// What was said in the last seconds.
    pub chat: Vec<Line>,
    /// The maps of this server, in their order.
    pub maps: Vec<Map>,
    pub vote: Option<VoteInfo>,
}

/// What a vote is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum About {
    /// Where to play after this match. Each map is an option.
    NextMap,
    /// Whether to start again, or on another map: yes is option 0, no is 1.
    Restart,
    Map(Map),
}

/// A vote, as one player sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VoteInfo {
    pub about: About,
    /// Who asked for it. Nobody asks for the next map.
    pub by: String,
    pub maps: Vec<Map>,
    /// The votes for each option.
    pub votes: Vec<u8>,
    pub yours: Option<u8>,
    /// How many people are on the server.
    pub people: u8,
    pub seconds: u8,
    /// The option that won.
    pub result: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub name: String,
    pub bot: bool,
    /// Round trip in milliseconds.
    pub ping: u16,
    /// Of the guns; bots have one, too.
    pub skin: u8,
}

/// A chat message, as someone in the game may read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Counts up over the whole time of the server.
    pub id: u32,
    pub name: String,
    pub yours: bool,
    /// From your own team, or from yourself.
    pub friend: bool,
    /// The other team can't read it.
    pub team: bool,
    pub text: String,
}

/// Depends on the ticket, so an overheard proof is useless to others.
pub fn proof(password: &str, ticket: u64) -> [u8; 32] {
    let message = [
        &b"offangle"[..],
        &ticket.to_le_bytes(),
        &version().to_le_bytes(),
    ]
    .concat();
    hmac_sha256::HMAC::mac(message, password.as_bytes())
}

pub fn pack<T: Serialize>(message: &T) -> Vec<u8> {
    postcard::to_stdvec(message).expect("messages can always be written")
}

pub fn unpack<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}

/// Characters that look like nothing, or garble or reorder the text around them.
fn is_odd(c: char) -> bool {
    let invisible = matches!(c,
        '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
        | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{2800}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
        | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}' | '\u{E0000}'..='\u{E0FFF}');
    c.is_control() || invisible
}

/// Accents that are put on top of the letter before them.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{483}'..='\u{489}' | '\u{1AB0}'..='\u{1AFF}'
        | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// Keeps text short and printable.
pub fn clean_text(text: &str, length: usize) -> String {
    // Real languages need two accents at most. More would cover other lines.
    let mut accents = 0;
    let mut fits = |c: &char| {
        accents = if is_accent(*c) { accents + 1 } else { 0 };
        accents <= 2
    };
    let text: String = text.chars().filter(|c| !is_odd(*c)).collect();
    let text: String = text.trim().chars().filter(&mut fits).take(length).collect();
    text.trim_end().into()
}

pub fn clean_name(name: &str) -> String {
    let name = clean_text(name, MAX_NAME);
    if name.is_empty() {
        "Player".into()
    } else {
        name
    }
}
