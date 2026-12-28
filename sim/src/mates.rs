//! Hurting teammates. Only in the live part of competitive rounds, and less
//! than enemies: enough that it matters where everyone stands.
//!
//! Bullets stop at teammates then. Teammates don't push each other away, so
//! those who stand inside each other shoot past each other. Knives never touch
//! a teammate.

use crate::game::{Fighter, Game};
use crate::rounds::Phase;
use glam::Vec3;

pub const BULLET_SHARE: f32 = 1.0 / 3.0;
pub const BLAST_SHARE: f32 = 0.5;
/// Points lost by whoever kills a teammate.
pub const KILL_COST: u32 = 300;
/// Bodies closer than this are inside each other: they are 32 wide.
const TOUCHING: f32 = 36.0;
/// How far around a teammate bots don't shoot, near and per unit further away.
const BOT_MARGIN: f32 = 22.0;
const BOT_MARGIN_FAR: f32 = 0.025;

/// Whether two people stand in the same place, or one on the other's head.
pub(crate) fn touching(a: Vec3, b: Vec3) -> bool {
    (a - b).with_y(0.0).length() < TOUCHING
}

impl Game {
    pub fn are_mates(&self, a: usize, b: usize) -> bool {
        a != b && !self.are_enemies(a, b)
    }

    /// Whether bullets and blasts hurt teammates right now.
    pub fn mates_get_hurt(&self) -> bool {
        self.is_competitive() && self.rounds.as_ref().is_some_and(|r| r.phase == Phase::Live)
    }

    /// Whether `by` can hurt `who` at all, themselves included.
    pub(crate) fn can_hurt(&self, by: usize, who: usize) -> bool {
        !self.are_mates(by, who) || self.mates_get_hurt()
    }

    /// The nearest living teammate between a bot and what it shoots at. Returns
    /// the side to step to: 1 is to the right as seen along `dir`.
    pub(crate) fn mate_in_the_way(&self, who: usize, dir: Vec3, range: f32) -> Option<f32> {
        if !self.mates_get_hurt() {
            return None;
        }
        let eye = self.fighters[who].body.eye();
        let flat = dir.with_y(0.0);
        let (level, steep) = (flat.normalize_or_zero(), dir.y / flat.length().max(0.01));
        let right = level.cross(Vec3::Y);
        let mates = self.fighters.iter().enumerate();
        let in_the_way = |(i, mate): (usize, &Fighter)| {
            let feet = mate.body.pos;
            if !self.are_mates(who, i) || !mate.is_alive() || touching(eye, feet) {
                return None;
            }
            let along = (feet - eye).dot(level);
            let aside = (feet - eye).dot(right);
            let height = eye.y + steep * along - feet.y;
            let top = mate.body.eye_height + 8.0;
            let margin = BOT_MARGIN + along * BOT_MARGIN_FAR;
            let near = along > 0.0 && along < range && aside.abs() < margin;
            let side = if aside > 0.0 { -1.0 } else { 1.0 };
            (near && (-6.0..top + 6.0).contains(&height)).then_some((along, side))
        };
        let nearest = mates.filter_map(in_the_way);
        nearest.min_by(|a, b| a.0.total_cmp(&b.0)).map(|m| m.1)
    }
}
