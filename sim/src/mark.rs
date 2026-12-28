//! Marks: a teammate points at a spot or at an enemy, and the team sees it.

use crate::game::{Fighter, Game, MAX_RANGE};
use crate::rifle::Aim;
use crate::{Hull, World};
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const MARK_SECONDS: f64 = 6.0;
/// Seconds before the same person can mark something else.
const PAUSE: f64 = 0.4;
/// An enemy counts as pointed at within this many degrees.
const NEAR_AIM: f32 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub by: usize,
    pub pos: Vec3,
    pub at: f64,
    /// The enemy who was there at that moment. The mark doesn't follow them.
    pub enemy: Option<usize>,
}

impl Game {
    pub(crate) fn mark(&mut self, world: &World, who: usize, eye: Vec3, aim: Aim, time: f64) {
        let has_team = self.fighters[who].team.is_some();
        let too_soon = |m: &Mark| m.by == who && time - m.at < PAUSE;
        if !has_team || self.marks.iter().any(too_soon) {
            return;
        }
        let Some((pos, enemy)) = self.pointed_at(world, who, eye, aim) else {
            return;
        };
        self.marks.retain(|m| m.by != who);
        self.marks.push(Mark {
            by: who,
            pos,
            at: time,
            enemy,
        });
    }

    fn pointed_at(
        &self,
        world: &World,
        who: usize,
        eye: Vec3,
        aim: Aim,
    ) -> Option<(Vec3, Option<usize>)> {
        // Only enemies in plain sight, so this never sees through smoke.
        let off_by = |other: &Fighter| {
            let chest = other.body.pos + Vec3::Y * (other.body.eye_height - 14.0);
            let points = [other.body.eye(), chest].into_iter();
            let seen = points.filter_map(|p| self.sight(world, eye, p));
            let angles = seen.map(|image| aim.degrees_to(Aim::towards(image - eye)).length());
            angles.min_by(f32::total_cmp)
        };
        let enemies = self.fighters.iter().enumerate();
        let enemies = enemies.filter(|(i, f)| f.is_alive() && self.are_enemies(who, *i));
        let nearest = enemies
            .filter_map(|(i, f)| Some((off_by(f)?, i)))
            .filter(|(angle, _)| *angle < NEAR_AIM)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, enemy)) = nearest {
            return Some((self.fighters[enemy].body.pos, Some(enemy)));
        }
        let path = self.space(world).ray(eye, aim.dir(), MAX_RANGE);
        let end = path.legs.last()?.to;
        // Pointing at the sky means nothing.
        (path.normal != Vec3::ZERO).then_some((self.floor_below(world, end + path.normal), None))
    }

    /// Marks on a wall slide down to where people walk.
    fn floor_below(&self, world: &World, from: Vec3) -> Vec3 {
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let down = world.trace(from, from - Vec3::Y * 2000.0, point);
        if down.hit() { down.end } else { from }
    }
}
