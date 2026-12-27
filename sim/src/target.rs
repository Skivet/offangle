//! Practice dummies, some of which strafe.

use glam::{Vec3, vec3};

pub const HEALTH: f32 = 100.0;
const DOWN_SECONDS: f64 = 1.5;

pub const HEAD_CENTER: Vec3 = vec3(0.0, 65.0, 0.0);
pub const HEAD_RADIUS: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Head,
    Chest,
    Stomach,
    Legs,
}

impl Part {
    fn damage_scale(self) -> f32 {
        match self {
            Part::Head => 4.0,
            Part::Chest => 1.0,
            Part::Stomach => 1.25,
            Part::Legs => 0.75,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Part::Head => "head",
            Part::Chest => "chest",
            Part::Stomach => "stomach",
            Part::Legs => "legs",
        }
    }
}

/// Body boxes relative to the feet; drawn exactly as they are hit.
pub const BOXES: [(Part, Vec3, Vec3); 3] = [
    (Part::Chest, vec3(-10.0, 44.0, -6.0), vec3(10.0, 60.0, 6.0)),
    (Part::Stomach, vec3(-8.5, 34.0, -5.5), vec3(8.5, 44.0, 5.5)),
    (Part::Legs, vec3(-8.0, 0.0, -5.0), vec3(8.0, 34.0, 5.0)),
];

#[derive(Clone, Debug, PartialEq)]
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
        self.health = (self.health - damage).max(0.0);
        if !self.is_up() {
            self.up_again_at = time + DOWN_SECONDS;
        }
        damage
    }

    /// Distance along the ray to the nearest body part, if it hits any.
    pub(crate) fn hit_by(&self, time: f64, from: Vec3, dir: Vec3) -> Option<(f32, Part)> {
        let from = from - self.pos(time);
        let head = ray_sphere(from, dir, HEAD_CENTER, HEAD_RADIUS).map(|d| (d, Part::Head));
        let body = BOXES
            .iter()
            .filter_map(|&(part, mins, maxs)| ray_box(from, dir, mins, maxs).map(|d| (d, part)));
        head.into_iter()
            .chain(body)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

fn ray_sphere(from: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let to_center = center - from;
    let along = to_center.dot(dir);
    let miss = (to_center - dir * along).length_squared();
    let inside = radius * radius - miss;
    (inside >= 0.0)
        .then(|| along - inside.sqrt())
        .filter(|&d| d >= 0.0)
}

fn ray_box(from: Vec3, dir: Vec3, mins: Vec3, maxs: Vec3) -> Option<f32> {
    let (mut enter, mut leave) = (0.0f32, f32::INFINITY);
    for axis in 0..3 {
        if dir[axis].abs() < 1e-8 {
            if from[axis] < mins[axis] || from[axis] > maxs[axis] {
                return None;
            }
            continue;
        }
        let a = (mins[axis] - from[axis]) / dir[axis];
        let b = (maxs[axis] - from[axis]) / dir[axis];
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (enter <= leave).then_some(enter)
}
