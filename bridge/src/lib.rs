//! Connects Godot to the `sim` crate: input in, camera and visuals out.

use godot::prelude::*;

mod arena_mesh;
mod online;
mod player;

struct Offangle;

#[gdextension]
unsafe impl ExtensionLibrary for Offangle {}

/// Source units to Godot meters.
const METERS_PER_UNIT: f32 = 0.0254;

fn to_meters(v: sim::Vec3) -> Vector3 {
    to_godot(v) * METERS_PER_UNIT
}

fn from_meters(v: Vector3) -> sim::Vec3 {
    sim::Vec3::new(v.x, v.y, v.z) / METERS_PER_UNIT
}

/// For directions, which have no length to convert.
fn to_godot(v: sim::Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}
