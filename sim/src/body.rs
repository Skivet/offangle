//! The shape of a person, for bullets: a head and three boxes.

use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

pub const HEALTH: f32 = 100.0;
pub const HEAD_CENTER: Vec3 = vec3(0.0, 65.0, 0.0);
pub const HEAD_RADIUS: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Head,
    Chest,
    Stomach,
    Legs,
}

impl Part {
    pub fn damage_scale(self) -> f32 {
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

/// Body boxes relative to the feet, facing -Z; people are drawn to fill them.
pub const BOXES: [(Part, Vec3, Vec3); 3] = [
    (Part::Chest, vec3(-10.0, 44.0, -6.0), vec3(10.0, 60.0, 6.0)),
    (Part::Stomach, vec3(-8.5, 34.0, -5.5), vec3(8.5, 44.0, 5.5)),
    (Part::Legs, vec3(-8.0, 0.0, -5.0), vec3(8.0, 34.0, 5.0)),
];

/// How far the knees of someone ducking stick out, as a share of the drop.
const KNEES_FORWARD: f32 = 0.45;

/// Where a body is and how it stands.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub feet: Vec3,
    pub yaw: f32,
    /// How far ducking lowers the upper body; the legs fold to make room.
    pub drop: f32,
}

/// Distance along the ray to the nearest body part, if it hits any.
pub fn hit(pose: Pose, from: Vec3, dir: Vec3) -> Option<(f32, Part)> {
    let into_body = glam::Quat::from_rotation_y(-pose.yaw);
    let (from, dir) = (into_body * (from - pose.feet), into_body * dir);
    let lower = Vec3::Y * pose.drop;

    let head = ray_sphere(from, dir, HEAD_CENTER - lower, HEAD_RADIUS).map(|d| (d, Part::Head));
    let boxes = BOXES.iter().filter_map(|&(part, mins, maxs)| {
        let mins = if part == Part::Legs {
            mins - Vec3::Z * pose.drop * KNEES_FORWARD
        } else {
            mins - lower
        };
        ray_box(from, dir, mins, maxs - lower).map(|d| (d, part))
    });
    head.into_iter()
        .chain(boxes)
        .min_by(|a, b| a.0.total_cmp(&b.0))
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
