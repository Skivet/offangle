//! The levels: a practice range and a small deathmatch map.

use crate::depot::Objective;
use crate::target::Target;
use crate::world::{Brush, Uphill, World};
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

pub const SPAWN: Vec3 = vec3(0.0, 1.0, 900.0);

#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub pos: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Map {
    Practice,
    Yard,
    Depot,
    Viaduct,
    Cistern,
}

impl Map {
    /// The maps for bomb rounds, in the order of menus and servers.
    pub const BOMB: [Map; 3] = [Map::Depot, Map::Viaduct, Map::Cistern];

    pub fn name(self) -> &'static str {
        match self {
            Map::Practice => "Range",
            Map::Yard => "Yard",
            Map::Depot => "Depot",
            Map::Viaduct => "Viaduct",
            Map::Cistern => "Cistern",
        }
    }

    pub fn load(self) -> Level {
        match self {
            Map::Practice => practice(),
            Map::Yard => yard(),
            Map::Depot => crate::depot::depot(),
            Map::Viaduct => crate::viaduct::viaduct(),
            Map::Cistern => crate::cistern::cistern(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Level {
    pub world: World,
    pub spawns: Vec<Spawn>,
    pub targets: Vec<Target>,
    /// Half the width of the playable square around the origin.
    pub half_size: f32,
    /// Only on maps made for bomb rounds.
    pub objective: Option<Objective>,
}

/// Each area of the range exercises one kind of movement or shooting.
pub fn practice() -> Level {
    let spawns = vec![Spawn {
        pos: SPAWN,
        yaw: 0.0,
    }];
    Level {
        world: gray_room(),
        spawns,
        targets: targets(),
        half_size: 1600.0,
        objective: None,
    }
}

/// A compact deathmatch map that looks the same from both ends: a walled
/// middle, two side lanes, and a raised corner on each side.
pub fn yard() -> Level {
    const EDGE: f32 = 1024.0;
    let cuboid = |a: [f32; 3], b: [f32; 3]| Brush::cuboid(a.into(), b.into());
    let ramp = |a: [f32; 3], b: [f32; 3], up| Brush::ramp(a.into(), b.into(), up);

    let mut half = vec![
        // Outer walls.
        cuboid([-1088.0, -64.0, -1088.0], [-EDGE, 320.0, 1088.0]),
        cuboid([-EDGE, -64.0, -1088.0], [EDGE, 320.0, -EDGE]),
        // The middle: a wall with a doorway, and wings that hide its sides.
        cuboid([-288.0, 0.0, -16.0], [-64.0, 144.0, 16.0]),
        cuboid([-288.0, 0.0, 16.0], [-256.0, 144.0, 176.0]),
        // Splits the side lane from the middle.
        cuboid([-624.0, 0.0, -360.0], [-592.0, 160.0, 240.0]),
        // Back wall that breaks up the long view across each end.
        cuboid([-176.0, 0.0, -704.0], [208.0, 144.0, -672.0]),
        cuboid([176.0, 0.0, -672.0], [208.0, 144.0, -560.0]),
        // Raised corner, its ramp, its stairs and a low railing.
        cuboid([-EDGE, 0.0, -EDGE], [-704.0, 112.0, -624.0]),
        ramp([-704.0, 0.0, -784.0], [-448.0, 112.0, -624.0], Uphill::NegX),
        cuboid([-720.0, 112.0, -EDGE], [-704.0, 152.0, -800.0]),
        cuboid([-880.0, 112.0, -640.0], [-704.0, 152.0, -624.0]),
        // Crates.
        cuboid([400.0, 0.0, -864.0], [464.0, 64.0, -800.0]).wooden(),
        cuboid([464.0, 0.0, -864.0], [528.0, 128.0, -800.0]),
        cuboid([-384.0, 0.0, -448.0], [-320.0, 64.0, -384.0]).wooden(),
        cuboid([32.0, 0.0, -352.0], [160.0, 56.0, -288.0]).wooden(),
        cuboid([400.0, 0.0, -320.0], [432.0, 144.0, -128.0]),
        cuboid([432.0, 0.0, -320.0], [528.0, 144.0, -288.0]),
        // A long container in the side lane.
        cuboid([-912.0, 0.0, -160.0], [-784.0, 120.0, 128.0]),
        cuboid([-784.0, 0.0, 64.0], [-720.0, 64.0, 128.0]),
    ];
    for i in 0..7 {
        let (top, z) = (16.0 * (7 - i) as f32, -624.0 + 32.0 * i as f32);
        half.push(cuboid([-EDGE, 0.0, z], [-880.0, top, z + 32.0]));
    }

    let mut brushes = vec![
        cuboid([-1088.0, -64.0, -1088.0], [1088.0, 0.0, 1088.0]),
        cuboid([-24.0, 0.0, -96.0], [24.0, 48.0, -48.0]),
        cuboid([-24.0, 0.0, 48.0], [24.0, 48.0, 96.0]),
    ];
    brushes.extend(half.iter().map(Brush::turned_around));
    brushes.extend(half);

    let half_spawns = [
        (vec3(-960.0, 113.0, -960.0), -135.0f32),
        (vec3(-560.0, 1.0, -960.0), -160.0),
        (vec3(0.0, 1.0, -920.0), 180.0),
        (vec3(680.0, 1.0, -940.0), 150.0),
        (vec3(-960.0, 1.0, 0.0), 180.0),
        (vec3(-420.0, 1.0, -120.0), -90.0),
    ];
    let spawns = half_spawns
        .iter()
        .flat_map(|&(pos, yaw)| {
            let across = vec3(-pos.x, pos.y, -pos.z);
            [(pos, yaw), (across, yaw + 180.0)]
        })
        .map(|(pos, yaw)| Spawn {
            pos,
            yaw: yaw.to_radians(),
        })
        .collect();
    Level {
        world: World::walled(brushes, vec3(EDGE, 320.0, EDGE)),
        spawns,
        targets: Vec::new(),
        half_size: EDGE,
        objective: None,
    }
}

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
        cuboid([-560.0, 0.0, 560.0], [-496.0, 48.0, 624.0]).wooden(),
        cuboid([-688.0, 0.0, 560.0], [-624.0, 64.0, 624.0]).wooden(),
        cuboid([-816.0, 0.0, 560.0], [-752.0, 48.0, 624.0]).wooden(),
        cuboid([-880.0, 0.0, 560.0], [-816.0, 96.0, 624.0]),
        // Two to shoot through, with a dummy behind each: one wooden, one steel.
        cuboid([420.0, 0.0, -300.0], [484.0, 64.0, -236.0]).wooden(),
        cuboid([560.0, 0.0, -300.0], [624.0, 64.0, -236.0]),
        // Crouch tunnel.
        cuboid([-900.0, 0.0, 900.0], [-868.0, 128.0, 1200.0]),
        cuboid([-772.0, 0.0, 900.0], [-740.0, 128.0, 1200.0]),
        cuboid([-868.0, 58.0, 900.0], [-772.0, 128.0, 1200.0]),
        // A step next to a dummy, to climb onto the platform from its head.
        cuboid([636.0, 0.0, 444.0], [700.0, 32.0, 500.0]).wooden(),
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
    World::walled(brushes, vec3(1600.0, 768.0, 1600.0))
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
        // Behind the crates that show what bullets go through.
        Target::standing(vec3(452.0, 0.0, -340.0)),
        Target::standing(vec3(592.0, 0.0, -340.0)),
        Target::strafing(vec3(0.0, 0.0, -350.0), 300.0, 215.0),
        Target::strafing(vec3(0.0, 0.0, -850.0), 450.0, 215.0),
        // To stand on, next to the platform.
        Target::standing(vec3(676.0, 0.0, 410.0)),
    ]
}
