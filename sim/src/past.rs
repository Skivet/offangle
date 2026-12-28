//! Where everyone was a moment ago.
//!
//! Over a network you see others slightly in the past. Bullets are checked
//! against what the shooter saw, so nobody has to aim ahead for their ping.

use crate::body::Pose;
use crate::game::{Fighter, Game};
use crate::rifle::Aim;
use glam::Vec3;
use std::collections::VecDeque;

/// Nobody sees further back than this, whatever they claim.
pub const MAX_REWIND: f64 = 0.3;
/// Someone who moves further than this in a tick was teleported.
const JUMP: f32 = 64.0;

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub pos: Vec3,
    pub vel: Vec3,
    pub aim: Aim,
    pub eye_height: f32,
    pub on_ground: bool,
    pub passages: u32,
    pub hidden: bool,
    arrivals: u32,
}

impl Sample {
    fn of(fighter: &Fighter) -> Self {
        let body = &fighter.body;
        Self {
            pos: body.pos,
            vel: body.vel,
            aim: fighter.aim,
            eye_height: body.eye_height,
            on_ground: body.on_ground,
            passages: body.passages,
            hidden: fighter.hidden,
            arrivals: fighter.arrivals,
        }
    }

    fn towards(&self, next: &Self, share: f32) -> Self {
        let jumped = self.hidden != next.hidden
            || self.passages != next.passages
            || self.arrivals != next.arrivals
            || self.pos.distance(next.pos) > JUMP;
        if jumped {
            return if share < 0.5 { *self } else { *next };
        }
        let turn = self.aim.degrees_to(next.aim);
        Self {
            pos: self.pos.lerp(next.pos, share),
            aim: self.aim.offset(turn * share),
            eye_height: self.eye_height + (next.eye_height - self.eye_height) * share,
            ..*next
        }
    }

    pub fn pose(&self) -> Pose {
        Pose {
            feet: self.pos,
            yaw: self.aim.yaw,
            drop: crate::movement::STAND_EYE - self.eye_height,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Past {
    moments: VecDeque<(f64, Vec<Sample>)>,
    /// On a player's own machine shots hit without doing damage; only the
    /// server decides that.
    pub harmless: bool,
}

impl Past {
    pub const fn new() -> Self {
        Self {
            moments: VecDeque::new(),
            harmless: false,
        }
    }

    pub fn record(&mut self, game: &Game) {
        if self.newest().is_some_and(|newest| newest >= game.time) {
            return;
        }
        let samples = game.fighters.iter().map(Sample::of).collect();
        self.moments.push_back((game.time, samples));
        while self.moments.len() > 2 && self.moments[1].0 < game.time - MAX_REWIND * 2.0 {
            self.moments.pop_front();
        }
    }

    pub fn newest(&self) -> Option<f64> {
        self.moments.back().map(|(time, _)| *time)
    }

    /// A fighter at some time, between the recorded moments around it.
    pub fn at(&self, who: usize, time: f64) -> Option<Sample> {
        let after = self.moments.partition_point(|(t, _)| *t <= time);
        let get = |index: usize| self.moments.get(index)?.1.get(who);
        match (after.checked_sub(1).and_then(get), get(after)) {
            (Some(a), Some(b)) => {
                let (from, to) = (self.moments[after - 1].0, self.moments[after].0);
                Some(a.towards(b, ((time - from) / (to - from)) as f32))
            }
            (a, b) => a.or(b).copied(),
        }
    }
}
