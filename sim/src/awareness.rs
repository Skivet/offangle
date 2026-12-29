//! What a player could see or hear, so a server can keep the rest to itself.
//!
//! This is generous on purpose: news takes time to arrive, and nobody should
//! pop up out of thin air. Smoke doesn't count as cover here.

use crate::bot::loudness;
use crate::game::Game;
use crate::{Hull, World};
use glam::{Vec3, vec3};

/// Running can be heard from this far, and sprinting from further. The game
/// fades the sound out there.
pub const HEAR_STEPS: f32 = 1100.0;
/// How far reloading can be heard, as a share of that.
pub const RELOAD_LOUDNESS: f32 = 0.45;
/// Allows for both sides moving on for this many seconds.
const AHEAD: f32 = 0.25;
/// And for stepping this far out of cover.
const ASIDE: f32 = 40.0;
const AROUND: [Vec3; 4] = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];

/// Where someone could soon be, without passing through walls.
fn moved(world: &World, from: Vec3, by: Vec3) -> Vec3 {
    let point = Hull {
        mins: Vec3::ZERO,
        maxs: Vec3::ZERO,
    };
    world.trace(from, from + by, point).end
}

impl Game {
    /// Whether `who` could see or hear `other`, now or in a moment. `eyes` are
    /// theirs, which are the same for every `other`.
    pub fn could_notice(&self, world: &World, who: usize, eyes: &[Vec3], other: usize) -> bool {
        let (you, them) = (&self.fighters[who].body, &self.fighters[other]);
        let reloading = them.gun().is_some_and(|gun| gun.reload_left > 0.0);
        let noise = loudness(them).max(if reloading { RELOAD_LOUDNESS } else { 0.0 });
        if them.is_alive() && noise > 0.0 {
            let ear = you.eye();
            let (at, _) = self.space(world).hear(ear, them.body.pos + Vec3::Y * 20.0);
            if at.distance(ear) < HEAR_STEPS * noise {
                return true;
            }
        }
        let chest = them.body.pos + Vec3::Y * 40.0;
        let head = them.body.eye() + Vec3::Y * 6.0;
        let ahead = them.body.vel * AHEAD;
        let mut points = vec![
            chest,
            head,
            them.body.pos + vec3(0.0, 6.0, 0.0),
            moved(world, chest, ahead),
            moved(world, head, ahead),
        ];
        points.extend(AROUND.map(|side| moved(world, chest, side * ASIDE)));
        points.extend(AROUND.map(|side| moved(world, head, side * ASIDE)));
        self.can_see_any(world, eyes, &points)
    }

    /// Where the eyes of `who` are, and where they could be in a moment.
    pub fn eyes(&self, world: &World, who: usize) -> Vec<Vec3> {
        let you = &self.fighters[who].body;
        let eye = you.eye();
        let mut eyes = vec![eye, moved(world, eye, you.vel * AHEAD)];
        eyes.extend(AROUND.map(|side| moved(world, eye, side * ASIDE)));
        eyes
    }

    /// Whether `who` could see one of these points, now or in a moment.
    pub fn could_see(&self, world: &World, who: usize, points: &[Vec3]) -> bool {
        self.can_see_any(world, &self.eyes(world, who), points)
    }

    fn can_see_any(&self, world: &World, eyes: &[Vec3], points: &[Vec3]) -> bool {
        let space = self.space(world);
        eyes.iter()
            .any(|eye| points.iter().any(|p| space.sight(*eye, *p).is_some()))
    }
}
