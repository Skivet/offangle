//! Whoever clicks first wins, however far away their computer is.
//!
//! A click takes a while to reach the server: the player's lead. Two people
//! who shoot each other have different ones, so the shot that arrives first
//! isn't always the one that was fired first. A hit that kills therefore waits
//! until an earlier click of its victim would have arrived. Nobody dies from a
//! shot that was fired after its shooter lost, so nobody trades.
//!
//! The wait is the difference between the two leads, and there is none if the
//! victim's is the shorter one. Without a server there are no leads at all.

use crate::game::{Game, Hit, Slot, Victim};
use crate::rifle::Weapon;
use glam::Vec3;

/// No kill waits longer than this. Whoever is further behind loses close
/// calls, instead of making everyone else wait.
pub const MAX_HOLD: f64 = 0.05;
/// Shots fired before the news of one's death are heard for this long.
pub(crate) const LAST_SHOTS_SECONDS: f64 = 0.5;

/// A shot or a cut that met somebody.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blow {
    pub by: usize,
    pub who: usize,
    /// `victim` and `part`; the rest is filled in when it counts.
    pub hit: Hit,
    pub damage: f32,
    pub from: Vec3,
    pub reward: u32,
    pub slot: Slot,
    /// When the shooter clicked, and when it reached the server.
    pub click: f64,
    pub at: f64,
}

/// A hit that kills as soon as no earlier click can arrive any more.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub blow: Blow,
    pub due: f64,
}

/// What a fighter had in hand when they died, for the shots they fired before
/// they could know.
#[derive(Clone, Debug)]
pub(crate) struct Fallen {
    pub gun: Option<Weapon>,
    /// When whoever killed them clicked. Blasts have no such moment.
    pub click: Option<f64>,
    pub until: f64,
}

impl Game {
    /// Whether `who` had already lost at this moment, though they may still be
    /// on their feet. Returns by how much, in seconds.
    pub(crate) fn lost_before(&self, who: usize, click: f64) -> Option<f64> {
        let kills = self.held.iter().filter(|h| h.blow.who == who);
        let first = kills.map(|h| h.blow.click).min_by(f64::total_cmp)?;
        (first < click).then_some(click - first)
    }

    /// Hurts someone, now or as soon as it is certain. `lead` is that of the
    /// victim. Returns the damage dealt so far, and whether it killed.
    pub(crate) fn land(&mut self, blow: Blow, lead: f32) -> (f32, bool) {
        let Blow { by, who, at, .. } = blow;
        let victim = &self.fighters[who];
        let harmless = by != who && !self.are_enemies(by, who);
        if harmless || victim.is_protected(at) || self.lost_before(by, blow.click).is_some() {
            return (0.0, false);
        }
        let due = (blow.click + lead as f64).min(at + MAX_HOLD);
        if by != who && due > at && victim.health <= blow.damage {
            self.held.push(Held { blow, due });
            return (0.0, false);
        }
        self.strike_down(blow, at)
    }

    /// The moment of the next kill that is waiting.
    pub(crate) fn next_due(&self) -> Option<f64> {
        self.held.iter().map(|h| h.due).min_by(f64::total_cmp)
    }

    /// Carries out the waiting kill with the earliest moment.
    pub(crate) fn settle_next(&mut self) {
        let order = |a: &Held, b: &Held| {
            let time = a.due.total_cmp(&b.due);
            time.then(a.blow.click.total_cmp(&b.blow.click))
        };
        let Some(index) = (0..self.held.len()).min_by(|&a, &b| order(&self.held[a], &self.held[b]))
        else {
            return;
        };
        let Held { blow, due } = self.held.remove(index);
        if self.lost_before(blow.by, blow.click).is_some() || !self.fighters[blow.who].is_alive() {
            return;
        }
        let (damage, killed) = self.strike_down(blow, due);
        let hit = Hit {
            damage,
            killed,
            ..blow.hit
        };
        if blow.slot == Slot::Knife {
            if let Some(swing) = &mut self.fighters[blow.by].swing {
                swing.hit = Some(hit);
            }
        } else {
            self.landed.push((blow.by, hit));
        }
    }

    fn strike_down(&mut self, blow: Blow, time: f64) -> (f32, bool) {
        let Blow { by, who, .. } = blow;
        let (damage, killed) =
            crate::game::hurt(self, by, who, blow.damage, blow.from, time, blow.reward);
        if killed {
            // What they did after that never happened.
            self.held
                .retain(|h| h.blow.by != who || h.blow.click < blow.click);
            if let Some(fallen) = &mut self.fighters[who].fallen {
                fallen.click = Some(blow.click);
            }
        }
        (damage, killed)
    }

    /// Notes a shot that came after its shooter had lost.
    pub(crate) fn note_late(&mut self, who: usize, click: f64) {
        let fighter = &self.fighters[who];
        let after = |fallen: f64| click - fallen;
        let known = fighter.fallen.as_ref().and_then(|f| f.click).map(after);
        if let Some(late) = known.or(self.lost_before(who, click)) {
            let fighter = &mut self.fighters[who];
            fighter.late_by.get_or_insert(late as f32);
        }
    }
}

/// Swaps who is hit, for how a player sees it.
pub fn seen_by(landed: &(usize, Hit), who: usize) -> (usize, Hit) {
    let (by, mut hit) = *landed;
    if let Victim::Fighter(i) = &mut hit.victim {
        *i = crate::game::swapped(*i, who);
    }
    (crate::game::swapped(by, who), hit)
}
