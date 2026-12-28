//! The bots of a game, whether it runs on a player's machine or a server.

use crate::arena::Level;
use crate::bot::{Bot, Ways};
use crate::game::{Game, Input, YOU};
use crate::nav::{Door, Nav};
use crate::portal::Pair;
use crate::tactics::Tactics;
use crate::{BotSkill, Tuning};
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub struct Crew {
    nav: Nav,
    /// The open portals, and where they lead on foot.
    portals: Vec<Pair>,
    doors: Vec<Door>,
    seed: u64,
    /// `None` where a person plays.
    bots: Vec<Option<Bot>>,
    tactics: Option<Tactics>,
    /// What each bot decided to do for the whole current tick.
    inputs: Vec<Input>,
}

/// What a team knows and plans.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Intel {
    /// Where each enemy was last seen, and when.
    pub sightings: Vec<Option<(Vec3, f64)>>,
    pub plan: String,
}

impl Intel {
    /// See `Game::seen_by`.
    pub fn seen_by(mut self, who: usize) -> Self {
        if !self.sightings.is_empty() {
            self.sightings.swap(YOU, who);
        }
        self
    }
}

impl Crew {
    /// Bots for every fighter. `seed` makes them behave differently.
    pub fn new(level: &Level, game: &Game, seed: u64) -> Self {
        let count = game.fighters.len();
        let nav = Nav::build(level);
        let tactics = game
            .rounds
            .as_ref()
            .map(|_| Tactics::new(seed, count, level, &nav));
        let mut crew = Self {
            nav,
            portals: Vec::new(),
            doors: Vec::new(),
            seed: seed.wrapping_mul(1000),
            bots: Vec::new(),
            tactics,
            inputs: vec![Input::default(); count],
        };
        crew.bots = (0..count).map(|i| Some(crew.hire(i))).collect();
        crew
    }

    fn hire(&self, who: usize) -> Bot {
        Bot::new(self.seed.wrapping_add(who as u64))
    }

    pub fn is_bot(&self, who: usize) -> bool {
        self.bots[who].is_some()
    }

    /// Hands a fighter to a person, or back to a bot.
    pub fn set_person(&mut self, who: usize, person: bool) {
        self.bots[who] = (!person).then(|| self.hire(who));
        self.inputs[who] = Input::default();
        if let Some(tactics) = &mut self.tactics {
            tactics.set_person(who, person);
        }
    }

    /// Everyone's input for this tick; `person` gives that of the people.
    pub fn inputs(&self, mut person: impl FnMut(usize) -> Input) -> Vec<Input> {
        let bots = self.bots.iter().zip(&self.inputs).enumerate();
        bots.map(|(who, (bot, input))| match bot {
            Some(_) => input.clone(),
            None => person(who),
        })
        .collect()
    }

    /// Lets the bots decide about the next tick.
    pub fn think(&mut self, level: &Level, tuning: &Tuning, skill: &BotSkill, game: &Game) {
        if let Some(tactics) = &mut self.tactics {
            tactics.update(level, game);
        }
        if self.portals != game.portals {
            self.portals.clone_from(&game.portals);
            self.doors = self.nav.doors(&level.world, &game.portals);
        }
        for (who, bot) in self.bots.iter_mut().enumerate() {
            let Some(bot) = bot else { continue };
            let order = self.tactics.as_ref().map(|t| t.order(who, level, game));
            // They only know the portals of their own team.
            let count = game.fighters.len();
            let known = |door: &&Door| !game.are_enemies(who, door.pair % count);
            let ways = Ways {
                nav: &self.nav,
                doors: self.doors.iter().filter(known).collect(),
            };
            self.inputs[who] = bot.think(who, level, &ways, tuning, skill, game, order.as_ref());
        }
    }

    pub fn call(&mut self, who: usize, site: usize, level: &Level, game: &Game) {
        if let Some(tactics) = &mut self.tactics {
            tactics.call(who, site, level, game);
        }
    }

    /// What the team of `who` may know, never what the other team does.
    pub fn intel(&self, who: usize, level: &Level, game: &Game) -> Intel {
        let (Some(tactics), Some(objective)) = (&self.tactics, &level.objective) else {
            return Intel::default();
        };
        let sightings = tactics.sightings.iter().enumerate();
        Intel {
            sightings: sightings
                .map(|(i, seen)| seen.filter(|_| game.are_enemies(who, i)))
                .collect(),
            plan: tactics.describe(game.is_attacker(who), objective),
        }
    }

    pub fn style(&self) -> Option<crate::tactics::Style> {
        self.tactics.as_ref().map(|t| t.style)
    }
}
