//! How much damage people did, for those who are out of the fight.

use crate::game::Game;
use crate::rounds::Phase;
use serde::{Deserialize, Serialize};

/// What one fighter did to another since they arrived.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dealt {
    pub to: usize,
    /// Health that was really lost, so never more than there was.
    pub damage: f32,
    /// All pellets of a shot are one hit.
    pub hits: u32,
    pub killed: bool,
    at: f64,
}

impl Game {
    /// Whether you may see the damage you did: once you are dead. It tells how
    /// weak the enemies are, so in competitive rounds only when those are over.
    pub fn knows_damage(&self, who: usize) -> bool {
        let decided = |phase| matches!(phase, Phase::After | Phase::Over);
        let over = self.rounds.as_ref().is_some_and(|r| decided(r.phase));
        !self.fighters[who].is_alive() && (over || !self.is_competitive())
    }

    pub(crate) fn count_damage(&mut self, by: usize, to: usize, damage: f32, at: f64) {
        if by == to {
            return;
        }
        let killed = !self.fighters[to].is_alive();
        let dealt = &mut self.fighters[by].dealt;
        let known = dealt.iter().position(|d| d.to == to);
        let known = known.unwrap_or_else(|| {
            dealt.push(Dealt {
                to,
                damage: 0.0,
                hits: 0,
                killed: false,
                at: f64::NEG_INFINITY,
            });
            dealt.len() - 1
        });
        let dealt = &mut dealt[known];
        dealt.damage += damage;
        dealt.hits += u32::from(dealt.at != at);
        dealt.killed |= killed;
        dealt.at = at;
    }
}
