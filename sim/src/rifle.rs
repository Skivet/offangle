//! How guns shoot: fire rate, ammo, recoil and spread.
//!
//! Recoil always climbs the same way, and drifts sideways at random the longer
//! a spray goes on. Spread is how far bullets stray from there. Both settle
//! quickly, so tapping and short bursts beat spraying, except up close.

use crate::Tuning;
use crate::gun::Gun;
use crate::movement::State;
use crate::random;
use glam::{Vec2, Vec3, vec2};
use serde::{Deserialize, Serialize};

/// Below this share of full speed, moving costs no accuracy.
pub const ACCURATE_SPEED: f32 = 0.34;
/// How fast the gun moves to the next point of the pattern, per second.
const KICK_RATE: f32 = 45.0;

/// How far each bullet of a full spray lands above the first, in degrees.
const CLIMB: [f32; 30] = [
    0.0, 0.5, 1.5, 2.9, 4.3, 5.6, 6.7, 7.5, 8.0, 8.3, 8.5, 8.6, 8.7, 8.8, 8.9, 9.0, 9.0, 9.0, 9.0,
    9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0, 9.0,
];
/// Shots until the gun drifts sideways as much as it can.
const FULL_DRIFT_AFTER: f32 = 8.0;
/// How much of the sideways drift each shot keeps, so it never runs away.
const DRIFT_KEPT: f32 = 0.85;
/// Shots until each further one stops adding more spread than the last.
const FULL_GROWTH_AFTER: f32 = 12.0;

/// The climb at a possibly fractional position.
pub fn climb(position: f32) -> f32 {
    let last = CLIMB.len() - 1;
    let i = (position.max(0.0) as usize).min(last);
    let next = CLIMB[(i + 1).min(last)];
    CLIMB[i] + (next - CLIMB[i]) * position.max(0.0).fract()
}

/// View angles in radians: yaw grows to the left, pitch grows upward.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    pub yaw: f32,
    pub pitch: f32,
}

impl Aim {
    /// Turned by an offset in degrees right and up.
    pub fn offset(self, degrees: Vec2) -> Self {
        Self {
            yaw: self.yaw - degrees.x.to_radians(),
            pitch: self.pitch + degrees.y.to_radians(),
        }
    }

    /// The aim that points along a direction.
    pub fn towards(dir: Vec3) -> Self {
        let dir = dir.normalize_or(Vec3::NEG_Z);
        Self {
            yaw: (-dir.x).atan2(-dir.z),
            pitch: dir.y.clamp(-1.0, 1.0).asin(),
        }
    }

    /// Degrees right and up to turn from here to `other`, the short way round.
    pub fn degrees_to(self, other: Self) -> Vec2 {
        use std::f32::consts::{PI, TAU};
        let right = (self.yaw - other.yaw + PI).rem_euclid(TAU) - PI;
        vec2(right.to_degrees(), (other.pitch - self.pitch).to_degrees())
    }

    /// Turned by what portals did to the view, in radians.
    pub fn turned(self, by: Aim) -> Self {
        let limit = 89f32.to_radians();
        Self {
            yaw: self.yaw + by.yaw,
            pitch: (self.pitch + by.pitch).clamp(-limit, limit),
        }
    }

    pub fn dir(self) -> Vec3 {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch.sin_cos();
        Vec3::new(-sin_yaw * cos_pitch, sin_pitch, -cos_yaw * cos_pitch)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Weapon {
    pub gun: Gun,
    pub ammo: u32,
    /// Seconds until the reload finishes; zero when not reloading.
    pub reload_left: f32,
    /// How far bullets currently land from the aim, in degrees right and up.
    pub punch: Vec2,
    /// Fired since the trigger was pressed; only matters for guns that fire
    /// once per click.
    pub(crate) spent: bool,
    cooldown: f32,
    since_shot: f32,
    /// Position in the climb: shots fired lately.
    heat: f32,
    /// How far the spray has drifted to the right, in degrees.
    drift: f32,
    /// Extra spread from recent shots, in degrees.
    bloom: f32,
}

impl Weapon {
    pub fn new(gun: Gun) -> Self {
        Self {
            gun,
            ammo: gun.stats().magazine,
            reload_left: 0.0,
            punch: Vec2::ZERO,
            spent: false,
            cooldown: 0.0,
            since_shot: 1e9,
            heat: 0.0,
            drift: 0.0,
            bloom: 0.0,
        }
    }

    /// One that lay on the ground. Its last shot may have been a moment ago, so
    /// dropping it doesn't make it ready any sooner.
    pub(crate) fn found(gun: Gun, ammo: u32) -> Self {
        Self {
            ammo,
            cooldown: shot_interval(&Tuning::default()) * gun.stats().interval,
            ..Self::new(gun)
        }
    }

    /// Seconds until another shot is possible.
    pub(crate) fn wait(&self) -> f32 {
        self.cooldown.max(self.reload_left)
    }

    pub(crate) fn start_reload(&mut self) {
        if self.reload_left == 0.0 && self.ammo < self.gun.stats().magazine {
            self.reload_left = self.gun.stats().reload_seconds;
        }
    }

    pub(crate) fn cancel_reload(&mut self) {
        self.reload_left = 0.0;
    }

    /// Lets time pass. Splitting `dt` into smaller parts gives the same
    /// result, which is what lets shots happen at any moment within a tick.
    /// `sights` is how far they are up.
    pub(crate) fn advance(&mut self, tuning: &Tuning, sights: f32, dt: f32) {
        self.cooldown = (self.cooldown - dt).max(0.0);
        if self.reload_left > 0.0 {
            self.reload_left = (self.reload_left - dt).max(0.0);
            if self.reload_left == 0.0 {
                self.ammo = self.gun.stats().magazine;
            }
        }
        self.bloom *= (-tuning.spread_recovery * dt).exp();

        // Keep climbing while firing continues, then settle back.
        // Slow guns settle between shots, or tapping would never steady them.
        let hold = shot_interval(tuning) * self.gun.stats().interval.min(1.2) * 1.15;
        let kicking = (hold - self.since_shot).clamp(0.0, dt);
        let steady = 1.0 + (tuning.sights_recoil - 1.0) * sights;
        let target = vec2(self.drift, climb(self.heat))
            * tuning.recoil_scale
            * self.gun.stats().recoil
            * steady;
        self.punch = target + (self.punch - target) * (-KICK_RATE * kicking).exp();
        let settle = (-tuning.recoil_recovery * (dt - kicking)).exp();
        self.punch *= settle;
        self.heat *= settle;
        self.drift *= settle;
        self.since_shot += dt;
    }

    /// Fires one bullet and returns its direction.
    /// `seed` tells apart the bullets of different players, and `number` those
    /// of one player.
    pub(crate) fn fire(
        &mut self,
        tuning: &Tuning,
        body: &State,
        aim: Aim,
        seed: u64,
        number: u32,
    ) -> Vec3 {
        // Depends only on who fired and which shot it is, so a client and a
        // server agree on every bullet.
        let [distance, angle] = random::pair((seed << 32) | number as u64);
        let spread = self.spread(tuning, body) * distance;
        let (sin, cos) = (angle * std::f32::consts::TAU).sin_cos();

        let dir = aim.offset(self.punch).dir();
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let sideways = right * cos + right.cross(dir) * sin;

        self.ammo -= 1;
        self.spent = true;
        self.cooldown = shot_interval(tuning) * self.gun.stats().interval;
        self.since_shot = 0.0;
        let growth = tuning.spread_growth * self.heat.min(FULL_GROWTH_AFTER);
        self.bloom += tuning.spread_per_shot * self.gun.stats().bloom * (1.0 + growth);
        let [push, _] = random::pair(!((seed << 32) | number as u64));
        let push = (push * 2.0 - 1.0) * tuning.recoil_drift;
        let share = (self.heat / FULL_DRIFT_AFTER).min(1.0);
        self.drift = self.drift * DRIFT_KEPT + push * share;
        self.heat = (self.heat + 1.0).min((CLIMB.len() - 1) as f32);
        (dir + sideways * spread.to_radians().tan()).normalize()
    }

    /// Where the bullets of one shot go: half of them close to the middle and
    /// the rest around those. Only how the pattern is turned is left to chance, so that
    /// the same shot at the same distance always does about the same.
    pub(crate) fn fan(&self, dir: Vec3, seed: u64, number: u32) -> Vec<Vec3> {
        let gun = self.gun.stats();
        if gun.pellets == 1 {
            return vec![dir];
        }
        let [_, turn] = random::pair(!((seed << 32) | number as u64));
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let above = right.cross(dir);
        let inner = gun.pellets / 2;
        let pellet = |i: u8| {
            let (share, place) = if i < inner {
                (0.25, i as f32 / inner as f32)
            } else {
                (1.0, (i - inner) as f32 / (gun.pellets - inner) as f32)
            };
            let (sin, cos) = ((turn + place) * std::f32::consts::TAU).sin_cos();
            let out = (gun.fan * share).to_radians().tan();
            (dir + (right * cos + above * sin) * out).normalize()
        };
        (0..gun.pellets).map(pellet).collect()
    }

    /// The largest angle, in degrees, a bullet can stray from the recoil.
    pub fn spread(&self, tuning: &Tuning, body: &State) -> f32 {
        let gun = self.gun.stats();
        let still = tuning.spread_still * gun.still * if body.ducked { 0.75 } else { 1.0 };
        let share = body.speed() / (tuning.max_speed * gun.pace).max(1.0);
        let moving = ((share - ACCURATE_SPEED) / (0.95 - ACCURATE_SPEED)).clamp(0.0, 1.0);
        // The low power makes accuracy fall off sharply just past the limit.
        let moving = tuning.spread_moving * gun.moving * moving.powf(0.25);
        // Sights help at the speed they allow, but not while still running.
        let slow = (tuning.sights_speed * gun.sights_pace).min(0.9);
        let steady = body.sights * (1.0 - ((share - slow - 0.02) / (1.0 - slow)).clamp(0.0, 1.0));
        let moving = moving * (1.0 + (tuning.sights_moving - 1.0) * steady);
        let air = if body.on_ground {
            0.0
        } else {
            tuning.spread_air
        };
        let tight = 1.0 + (tuning.sights_spread - 1.0) * body.sights;
        let still = still * (1.0 + (gun.sights_still - 1.0) * body.sights);
        (still + self.bloom) * tight + moving + air
    }
}

pub fn shot_interval(tuning: &Tuning) -> f32 {
    60.0 / tuning.fire_rate
}
