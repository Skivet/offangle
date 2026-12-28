//! Grenades: throwing, bouncing, and what they do when they go off.

use crate::movement::State;
use crate::portal::Space;
use crate::rifle::Aim;
use crate::{Hull, TICK};
use glam::{IVec3, Vec3, vec3};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

const THROW_SPEED: f32 = 675.0;
const GRAVITY: f32 = 320.0;
/// Share of speed kept in a bounce.
const BOUNCE: f32 = 0.45;
const FUSE_SECONDS: f32 = 1.5;
const RADIUS: f32 = 2.0;
const HULL: Hull = Hull {
    mins: vec3(-RADIUS, -RADIUS, -RADIUS),
    maxs: vec3(RADIUS, RADIUS, RADIUS),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Smoke,
    Flash,
    Blast,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Smoke, Kind::Flash, Kind::Blast];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grenade {
    pub kind: Kind,
    pub owner: usize,
    pub id: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub resting: bool,
}

impl Grenade {
    /// `strength` runs from 0, a soft drop, to 1, a full throw. Moving and
    /// jumping carry into the throw, as in Counter-Strike.
    pub fn throw(space: Space, kind: Kind, body: &State, aim: Aim, strength: f32) -> Self {
        // Throws go slightly above the crosshair, less so near straight up
        // or down.
        let lift = 10.0 * (1.0 - aim.pitch.to_degrees().abs() / 90.0);
        let dir = aim.offset(glam::vec2(0.0, lift)).dir();
        let eye = body.eye();
        Self {
            kind,
            owner: 0,
            id: 0,
            pos: space.world.trace(eye, eye + dir * 16.0, HULL).end,
            vel: dir * THROW_SPEED * (0.3 + 0.7 * strength) + body.vel * 1.25,
            age: 0.0,
            resting: false,
        }
    }

    pub fn advance(&mut self, space: Space, dt: f32) {
        self.age += dt;
        let mut left = dt;
        for _ in 0..4 {
            if self.resting || left <= 0.0 {
                return;
            }
            let motion = self.vel * left - Vec3::Y * 0.5 * GRAVITY * left * left;
            let hit = space.trace(self.pos, self.pos + motion, HULL);
            let spent = left * hit.fraction;
            let before = self.pos;
            self.pos = hit.end;
            self.vel.y -= GRAVITY * spent;
            left -= spent;
            if let Some((entry, exit)) = space.crossed(before, self.pos) {
                self.pos = entry.carry_point(exit, self.pos);
                self.vel = entry.carry_dir(exit, self.vel);
                continue;
            }
            if !hit.hit() {
                return;
            }
            self.vel = (self.vel - hit.normal * 2.0 * self.vel.dot(hit.normal)) * BOUNCE;
            self.resting = hit.normal.y > 0.7 && self.vel.length() < 25.0;
        }
    }

    pub fn is_done(&self) -> bool {
        match self.kind {
            Kind::Smoke => (self.resting && self.age > 0.5) || self.age > 6.0,
            Kind::Flash | Kind::Blast => self.age >= FUSE_SECONDS,
        }
    }

    /// The path of a throw until it goes off, for practice.
    pub fn preview(mut self, space: Space) -> Vec<Vec3> {
        let mut path = vec![self.pos];
        while !self.is_done() {
            self.advance(space, TICK);
            path.push(self.pos);
        }
        path
    }
}

/// Smoke is made of cubes this large.
pub const CELL: f32 = 24.0;
const CELLS: usize = 560;
const MAX_REACH: f32 = 300.0;
pub const SMOKE_SECONDS: f32 = 18.0;
const FADE_SECONDS: f32 = 2.0;
/// Seeing through more smoke than this is impossible.
const OPAQUE: f32 = 60.0;

/// The space a smoke fills. It spreads like a gas from where it went off:
/// around corners and through portals, but never through walls.
#[derive(Debug)]
pub struct Cloud {
    /// How far the smoke travelled to reach each cube.
    pub cells: HashMap<IVec3, f32>,
}

impl Cloud {
    pub fn fill(space: Space, origin: Vec3) -> Self {
        let start = cell_at(origin + Vec3::Y * CELL * 0.5);
        let mut cells = HashMap::new();
        let mut open = BinaryHeap::from([(Reverse(0u32), start.to_array())]);
        while let Some((Reverse(distance), cell)) = open.pop() {
            let cell = IVec3::from(cell);
            if cells.len() >= CELLS || cells.contains_key(&cell) {
                continue;
            }
            cells.insert(cell, distance as f32);
            let from = cell_center(cell);
            for side in neighbors() {
                let to = cell_center(cell + side);
                // Smoke is a little flatter than it is wide.
                let offset = (to - from) * vec3(1.0, 1.3, 1.0);
                let reach = distance + offset.length() as u32;
                if reach as f32 > MAX_REACH {
                    continue;
                }
                let next = match space.ray(from, (to - from).normalize(), (to - from).length()) {
                    path if path.normal != Vec3::ZERO => continue,
                    path if path.legs.len() > 1 => {
                        // One cube further in, clear of the wall.
                        let leg = path.legs[1];
                        let out = (leg.to - leg.from).normalize_or_zero();
                        cell_at(leg.from + out * CELL * 0.6)
                    }
                    _ => cell + side,
                };
                if !cells.contains_key(&next) {
                    open.push((Reverse(reach), next.to_array()));
                }
            }
        }
        Self { cells }
    }
}

/// The 26 cubes around one.
pub fn neighbors() -> impl Iterator<Item = IVec3> {
    let near = -1..=1;
    near.clone()
        .flat_map(move |x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z))))
        .filter(|v| (1..=3).contains(&(v.x.abs() + v.y.abs() + v.z.abs())))
}

pub fn cell(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

pub fn cell_center(cell: IVec3) -> Vec3 {
    (cell.as_vec3() + 0.5) * CELL
}

pub fn cell_at(pos: Vec3) -> IVec3 {
    (pos / CELL).floor().as_ivec3()
}

#[derive(Clone, Debug)]
pub struct Smoke {
    pub id: u32,
    pub started: f64,
    /// Where it went off.
    pub pos: Vec3,
    pub cloud: Arc<Cloud>,
}

impl Smoke {
    pub fn age(&self, time: f64) -> f32 {
        (time - self.started) as f32
    }

    /// How far from the middle the smoke has spread, blooming quickly.
    pub fn front(age: f32) -> f32 {
        MAX_REACH * (1.0 - (-3.5 * age.max(0.0)).exp()) + 20.0
    }

    pub fn is_over(&self, time: f64) -> bool {
        self.age(time) > SMOKE_SECONDS
    }

    fn covers(&self, point: Vec3, age: f32) -> bool {
        age < SMOKE_SECONDS - FADE_SECONDS * 0.5
            && self
                .cloud
                .cells
                .get(&cell_at(point))
                .is_some_and(|&d| d <= Self::front(age))
    }
}

/// A blast pushes smoke aside for a moment.
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub center: Vec3,
    pub until: f64,
}

pub const GAP_RADIUS: f32 = 170.0;
pub const GAP_SECONDS: f64 = 2.5;

/// Whether smoke hides `b` from `a`, looking in a straight line.
pub fn is_hidden(smokes: &[Smoke], gaps: &[Gap], time: f64, a: Vec3, b: Vec3) -> bool {
    if smokes.is_empty() {
        return false;
    }
    const STEP: f32 = 10.0;
    let steps = (a.distance(b) / STEP).ceil().max(1.0);
    let mut thickness = 0.0;
    for i in 0..steps as usize {
        let point = a.lerp(b, (i as f32 + 0.5) / steps);
        let open = gaps
            .iter()
            .any(|g| time < g.until && g.center.distance(point) < GAP_RADIUS);
        if !open && smokes.iter().any(|s| s.covers(point, s.age(time))) {
            thickness += STEP;
            if thickness > OPAQUE {
                return true;
            }
        }
    }
    false
}

/// Damage of a blast at some distance, for someone in the open.
pub fn blast_damage(distance: f32) -> f32 {
    let damage = 98.0 * (-(distance / 165.0).powi(2)).exp();
    if damage < 1.0 { 0.0 } else { damage }
}

/// Seconds of blindness from a flash at `image`, as it appears from `eye`.
pub fn flash_seconds(eye: Vec3, aim: Aim, image: Vec3) -> f32 {
    let away = image - eye;
    let facing = aim.dir().dot(away.normalize_or_zero());
    let share = match facing {
        f if f > 0.6 => 1.0,
        f if f > 0.0 => 0.55,
        _ => 0.2,
    };
    4.2 * share * (1.0 - away.length() / 2400.0).clamp(0.0, 1.0)
}
