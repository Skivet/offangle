//! What the people on a server decide together: the next map after a match, or
//! a restart or another map in the middle of one.

use crate::protocol::{About, VoteInfo};
use sim::{Map, TICK_RATE};

/// How long people have to answer.
const ANSWER_TICKS: u32 = 20 * TICK_RATE;
const NEXT_MAP_TICKS: u32 = 15 * TICK_RATE;
/// How long the result is shown before it happens.
const RESULT_TICKS: u32 = 3 * TICK_RATE;

pub const YES: u8 = 0;
const NO: u8 = 1;

pub struct Ballot {
    pub about: About,
    /// Who asked for it.
    by: String,
    /// The maps to choose from, if this is about the next one.
    pub maps: Vec<Map>,
    /// Who voted for what, by session.
    votes: Vec<(u64, u8)>,
    ends: u32,
    /// What was decided, and when that happens.
    pub result: Option<(u8, u32)>,
}

impl Ballot {
    /// Whoever asks for something wants it.
    pub fn propose(about: About, session: u64, by: String, now: u32) -> Self {
        Self {
            about,
            by,
            maps: Vec::new(),
            votes: vec![(session, YES)],
            ends: now + ANSWER_TICKS,
            result: None,
        }
    }

    /// Without votes, or with equally many, the first of the maps wins.
    pub fn next_map(maps: Vec<Map>, now: u32) -> Self {
        Self {
            about: About::NextMap,
            by: String::new(),
            maps,
            votes: Vec::new(),
            ends: now + NEXT_MAP_TICKS,
            result: None,
        }
    }

    fn options(&self) -> usize {
        match self.about {
            About::NextMap => self.maps.len(),
            About::Restart | About::Map(_) => 2,
        }
    }

    /// Takes a vote, or changes it.
    pub fn vote(&mut self, session: u64, option: u8) {
        if self.result.is_none() && (option as usize) < self.options() {
            self.votes.retain(|(who, _)| *who != session);
            self.votes.push((session, option));
        }
    }

    fn count(&self) -> Vec<u8> {
        let of = |option| self.votes.iter().filter(|(_, o)| *o == option).count() as u8;
        (0..self.options() as u8).map(of).collect()
    }

    /// Finds out whether it is decided, with these `people` on the server.
    /// Returns the option once.
    pub fn decide(&mut self, people: &[u64], now: u32) -> Option<u8> {
        if self.result.is_some() {
            return None;
        }
        // Those who left don't count any more.
        self.votes.retain(|(who, _)| people.contains(who));
        let counts = self.count();
        let late = now >= self.ends;
        let option = match self.about {
            About::NextMap => {
                let most = *counts.iter().max()?;
                let first = counts.iter().position(|c| *c == most)? as u8;
                (late || self.votes.len() == people.len()).then_some(first)?
            }
            About::Restart | About::Map(_) => {
                // It takes more than half of everyone, not only of the votes.
                let enough = |votes: usize| votes * 2 > people.len();
                if enough(counts[YES as usize] as usize) {
                    YES
                } else if late || !enough(people.len() - counts[NO as usize] as usize) {
                    NO
                } else {
                    return None;
                }
            }
        };
        self.result = Some((option, now + RESULT_TICKS));
        Some(option)
    }

    /// Whether something was decided that hasn't happened yet.
    pub fn passed(&self) -> bool {
        self.result.is_some_and(|(option, _)| option == YES)
    }

    pub fn info(&self, session: u64, people: usize, now: u32) -> VoteInfo {
        let yours = self.votes.iter().find(|(who, _)| *who == session);
        VoteInfo {
            about: self.about,
            by: self.by.clone(),
            maps: self.maps.clone(),
            votes: self.count(),
            yours: yours.map(|(_, option)| *option),
            people: people as u8,
            seconds: self.ends.saturating_sub(now).div_ceil(TICK_RATE) as u8,
            result: self.result.map(|(option, _)| option),
        }
    }
}
