//! Connects Godot to the `sim` crate: input in, camera and visuals out.

use godot::classes::Engine;
use godot::init::InitStage;
use godot::prelude::*;

mod arena_mesh;
mod online;
mod player;

struct Offangle;

#[gdextension]
unsafe impl ExtensionLibrary for Offangle {
    fn on_stage_deinit(stage: InitStage) {
        if stage == InitStage::MainLoop && !Engine::singleton().is_editor_hint() {
            end_soon();
        }
    }
}

/// Godot 4.8 sometimes never finishes closing on Wayland: its thread for window
/// events may sleep through the message that should end it. By now everything is
/// saved, so the system ends the game if it is still there in a few seconds.
#[cfg(target_os = "linux")]
fn end_soon() {
    unsafe extern "C" {
        safe fn alarm(seconds: std::ffi::c_uint) -> std::ffi::c_uint;
    }
    alarm(4);
}

#[cfg(not(target_os = "linux"))]
fn end_soon() {}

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
