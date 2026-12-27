//! The gray test room. Each area exercises one kind of movement.

use crate::target::Target;
use crate::world::{Brush, Uphill, World};
use glam::{Vec3, vec3};

pub const SPAWN: Vec3 = vec3(0.0, 1.0, 900.0);

pub fn gray_room() -> World {
    let cuboid = |a: [f32; 3], b: [f32; 3]| Brush::cuboid(a.into(), b.into());
    let ramp = |a: [f32; 3], b: [f32; 3], up| Brush::ramp(a.into(), b.into(), up);

    let mut brushes = vec![
        // Floor and walls.
        cuboid([-1600.0, -64.0, -1600.0], [1600.0, 0.0, 1600.0]),
        cuboid([-1664.0, -64.0, -1600.0], [-1600.0, 768.0, 1600.0]),
        cuboid([1600.0, -64.0, -1600.0], [1664.0, 768.0, 1600.0]),
        cuboid([-1664.0, -64.0, -1664.0], [1664.0, 768.0, -1600.0]),
        cuboid([-1664.0, -64.0, 1600.0], [1664.0, 768.0, 1664.0]),
        // Peeking corners.
        cuboid([-352.0, 0.0, 300.0], [-96.0, 160.0, 332.0]),
        cuboid([96.0, 0.0, 300.0], [352.0, 160.0, 332.0]),
        // Crates: jump, crouch-jump, and a stack of both.
        cuboid([-560.0, 0.0, 560.0], [-496.0, 48.0, 624.0]),
        cuboid([-688.0, 0.0, 560.0], [-624.0, 64.0, 624.0]),
        cuboid([-816.0, 0.0, 560.0], [-752.0, 48.0, 624.0]),
        cuboid([-880.0, 0.0, 560.0], [-816.0, 96.0, 624.0]),
        // Crouch tunnel.
        cuboid([-900.0, 0.0, 900.0], [-868.0, 128.0, 1200.0]),
        cuboid([-772.0, 0.0, 900.0], [-740.0, 128.0, 1200.0]),
        cuboid([-868.0, 58.0, 900.0], [-772.0, 128.0, 1200.0]),
        // Platform reached by the stairs or the walkable ramp.
        cuboid([700.0, 0.0, 200.0], [1100.0, 128.0, 500.0]),
        ramp([444.0, 0.0, 200.0], [700.0, 128.0, 328.0], Uphill::PosX),
        // Surf: a drop-in ledge, its access ramp, and two steep-sided ridges.
        cuboid([-1500.0, 0.0, 900.0], [-1100.0, 384.0, 1100.0]),
        ramp(
            [-1500.0, 0.0, 1100.0],
            [-1372.0, 384.0, 1500.0],
            Uphill::NegZ,
        ),
        cuboid([-1372.0, 0.0, 1100.0], [-1100.0, 384.0, 1132.0]),
    ];
    for i in 0..8 {
        let (top, z) = (16.0 * (i + 1) as f32, 756.0 - 32.0 * i as f32);
        brushes.push(cuboid([800.0, 0.0, z - 32.0], [1000.0, top, z]));
    }
    for (x, z0, z1) in [(-1300.0, 100.0, 860.0), (-1300.0, -1300.0, -40.0)] {
        brushes.push(ramp([x - 160.0, 0.0, z0], [x, 320.0, z1], Uphill::PosX));
        brushes.push(ramp([x, 0.0, z0], [x + 160.0, 320.0, z1], Uphill::NegX));
    }
    // Bunny-hop blocks, spaced for a running jump.
    for i in 0..8 {
        let z = -200.0 - 170.0 * i as f32;
        brushes.push(cuboid([1200.0, 0.0, z - 64.0], [1328.0, 24.0, z]));
    }
    World { brushes }
}

/// Dummies on the open side of the room, past the peeking corners.
pub fn targets() -> Vec<Target> {
    vec![
        Target::standing(vec3(-40.0, 0.0, -100.0)),
        Target::standing(vec3(60.0, 0.0, -600.0)),
        Target::standing(vec3(-30.0, 0.0, -1100.0)),
        Target::standing(vec3(40.0, 0.0, -1500.0)),
        // Hidden from the spawn by the corners.
        Target::standing(vec3(-230.0, 0.0, 80.0)),
        Target::standing(vec3(260.0, 0.0, -20.0)),
        // On top of the platform.
        Target::standing(vec3(900.0, 128.0, 300.0)),
        Target::strafing(vec3(0.0, 0.0, -350.0), 300.0, 215.0),
        Target::strafing(vec3(0.0, 0.0, -850.0), 450.0, 215.0),
    ]
}
