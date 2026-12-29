//! The bomb when nobody carries it: thrown to a teammate, or dropped by the
//! dead. It flies like a gun does, through portals too, and one that ends up
//! where nobody gets comes back.

use crate::World;
use crate::depot::Objective;
use crate::game::{DRAW_SECONDS, Game, Slot};
use crate::loose::{THROW_SPEED, fall, hand};
use crate::movement::State;
use crate::portal::Space;
use crate::rifle::Aim;
use crate::rounds::{Bomb, Phase};
use glam::Vec3;

/// How close you have to be to catch it or pick it up.
const TOUCH: f32 = 48.0;
/// How far from a place you can stand it may lie: such places are known only
/// every 48 units.
const NEAR: f32 = 64.0;
/// Whoever threw it can't take it back at once.
const LET_GO_SECONDS: f64 = 1.5;
/// Out of reach, it stays this long, for someone who stands on a teammate.
const STRANDED_SECONDS: f64 = 3.0;
/// Whatever flies for longer has left the map.
const LOST_SECONDS: f64 = 6.0;

impl Bomb {
    /// Lets go of it at `pos`, coming from someone whose feet are at `from`.
    pub fn let_go(by: usize, from: Vec3, pos: Vec3, vel: Vec3, at: f64) -> Self {
        Self::Dropped {
            pos,
            vel,
            from,
            by,
            at,
            rested_at: None,
        }
    }

    /// Moves on to `now`, by no more than `dt`.
    pub(crate) fn advance(&mut self, space: Space, now: f64, dt: f32) {
        if let Self::Dropped {
            pos,
            vel,
            at,
            rested_at: rested_at @ None,
            ..
        } = self
            && fall(space, pos, vel, dt.min((now - *at) as f32))
        {
            *rested_at = Some(now);
        }
    }

    /// Falls into a portal that opened where it lies.
    pub(crate) fn wake(&mut self, center: Vec3, radius: f32, now: f64) {
        if let Self::Dropped {
            pos, at, rested_at, ..
        } = self
            && rested_at.is_some()
            && pos.distance(center) < radius
        {
            (*rested_at, *at) = (None, now);
        }
    }
}

/// Whether someone standing at `feet` touches something at `pos`.
fn touches(world: &World, feet: Vec3, pos: Vec3, reach: f32) -> bool {
    let height = (pos.y - feet.y).clamp(0.0, 60.0);
    pos.distance(feet + Vec3::Y * height) < reach && world.is_clear(feet + Vec3::Y * 36.0, pos)
}

impl Objective {
    /// Whether anyone could walk up to something at `pos` alone.
    pub fn is_in_reach(&self, world: &World, pos: Vec3) -> bool {
        let reach = self.reach.get().into_iter().flatten();
        reach.clone().any(|spot| touches(world, *spot, pos, NEAR))
    }

    /// The place closest to `pos` that everyone can get to.
    fn closest(&self, pos: Vec3) -> Vec3 {
        let reach = self.reach.get().into_iter().flatten().copied();
        let away = |spot: &Vec3| spot.distance_squared(pos);
        reach
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .unwrap_or(pos)
    }
}

impl Game {
    /// Whether someone has anything in this slot.
    pub fn carries(&self, who: usize, slot: Slot) -> bool {
        match slot {
            Slot::Bomb => self.carries_bomb(who),
            _ => self.fighters[who].carries(slot),
        }
    }

    pub fn carries_bomb(&self, who: usize) -> bool {
        let bomb = self.rounds.as_ref().map(|r| r.bomb);
        bomb == Some(Bomb::Carried(who))
    }

    /// Throws the bomb to where `who` looks, with a strength from 0 to 1.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn throw_bomb(
        &mut self,
        world: &World,
        who: usize,
        body: &State,
        aim: Aim,
        strength: f32,
        time: f64,
    ) {
        if !self.carries_bomb(who) || self.fighters[who].work > 0.0 {
            return;
        }
        let Some(rounds) = self.rounds.as_mut().filter(|r| r.phase != Phase::Freeze) else {
            return;
        };
        let vel = aim.dir() * THROW_SPEED * (0.3 + 0.7 * strength) + Vec3::Y * 60.0 + body.vel;
        let from = hand(world, body.eye(), aim);
        rounds.bomb = Bomb::let_go(who, body.pos, from, vel, time);
        let fighter = &mut self.fighters[who];
        if fighter.slot == Slot::Bomb {
            fighter.let_go_of_bomb();
            fighter.ready_at = time + DRAW_SECONDS * 1.5;
        }
    }

    /// Who catches it or picks it up now.
    pub(crate) fn bomb_taker(&self, world: &World, attackers: usize, bomb: Bomb) -> Option<usize> {
        let Bomb::Dropped { pos, by, at, .. } = bomb else {
            return None;
        };
        let mut people = self.fighters.iter().enumerate();
        let taker = people.find(|(i, f)| {
            let let_go = *i == by && self.time < at + LET_GO_SECONDS;
            let may = f.is_alive() && f.team == Some(attackers) && !let_go;
            may && touches(world, f.body.pos, pos, TOUCH)
        });
        taker.map(|(i, _)| i)
    }

    /// Brings it back from where nobody gets to who let go of it.
    pub(crate) fn bring_back(&self, world: &World, objective: &Objective, bomb: &mut Bomb) {
        let time = self.time;
        let Bomb::Dropped {
            pos,
            from,
            by,
            at,
            rested_at,
            ..
        } = *bomb
        else {
            return;
        };
        let gone = match rested_at {
            Some(rested) => time > rested + STRANDED_SECONDS && !objective.is_in_reach(world, pos),
            None => time > at + LOST_SECONDS,
        };
        if gone {
            let spot = objective.closest(from) + Vec3::Y * 3.0;
            *bomb = Bomb::let_go(by, from, spot, Vec3::ZERO, time);
        }
    }
}
