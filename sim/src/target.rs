//! Practice dummies, some of which strafe.

use crate::body::{HEALTH, Part};
use glam::Vec3;
use serde::{Deserialize, Serialize};

const DOWN_SECONDS: f64 = 1.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    home: Vec3,
    /// Distance strafed to either side; zero stands still.
    sweep: f32,
    speed: f32,
    pub health: f32,
    up_again_at: f64,
}

impl Target {
    pub fn standing(home: Vec3) -> Self {
        Self::strafing(home, 0.0, 0.0)
    }

    pub fn strafing(home: Vec3, sweep: f32, speed: f32) -> Self {
        Self {
            home,
            sweep,
            speed,
            health: HEALTH,
            up_again_at: 0.0,
        }
    }

    pub fn is_up(&self) -> bool {
        self.health > 0.0
    }

    pub fn is_still(&self) -> bool {
        self.sweep == 0.0
    }

    /// Position of the feet. Depends only on time, so it is exact at any
    /// moment within a tick.
    pub fn pos(&self, time: f64) -> Vec3 {
        if self.sweep == 0.0 {
            return self.home;
        }
        let lap = (time * self.speed as f64 / (4.0 * self.sweep as f64)).fract() as f32;
        let side = 1.0 - (lap * 4.0 - 2.0).abs();
        self.home + Vec3::X * self.sweep * side
    }

    pub(crate) fn update(&mut self, time: f64) {
        if !self.is_up() && time >= self.up_again_at {
            self.health = HEALTH;
        }
    }

    /// Applies a hit and returns the damage dealt.
    pub(crate) fn hurt(&mut self, part: Part, base: f32, time: f64) -> f32 {
        let damage = base * part.damage_scale();
        self.hurt_by(damage, time);
        damage
    }

    pub(crate) fn hurt_by(&mut self, damage: f32, time: f64) {
        self.health = (self.health - damage).max(0.0);
        if !self.is_up() {
            self.up_again_at = time + DOWN_SECONDS;
        }
    }
}
