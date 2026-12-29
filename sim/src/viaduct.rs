//! The second bomb map. Site A is up on a terrace, site B down in a
//! yard, and a bridge over the plaza joins them. Whoever holds the bridge sees
//! most, and is seen by most. Attackers start in the south.

use crate::arena::{Level, Spawn};
use crate::depot::{Lineup, Objective, Site, Wanted, find_lineups, holds};
use crate::grenade::Kind;
use crate::world::{Brush, Uphill, World};
use glam::vec3;
use std::sync::OnceLock;

const HEIGHT: f32 = 224.0;
/// How high the terrace and the bridge are.
const DECK: f32 = 128.0;

pub fn viaduct() -> Level {
    let row = |z: f32, yaw: f32| -> Vec<Spawn> {
        let spot = |i: i32| Spawn {
            pos: vec3(-240.0 + 120.0 * i as f32, 1.0, z),
            yaw,
        };
        (0..5).map(spot).collect()
    };
    let bases = [row(1300.0, 0.0), row(-1340.0, std::f32::consts::PI)];
    let world = world();
    static LINEUPS: OnceLock<Vec<Lineup>> = OnceLock::new();
    let mut lineups = LINEUPS
        .get_or_init(|| find_lineups(&world, throws()))
        .clone();
    let halves = lineups.split_off(lineups.len() - 6);
    Level {
        world,
        spawns: bases.concat(),
        targets: Vec::new(),
        half_size: 1536.0,
        objective: Some(Objective {
            sites: sites(),
            bases,
            // On the bridge, and in the yard behind it.
            mid_holds: holds(&[
                ([200.0, DECK + 1.0, -560.0], [0.0, 60.0, 500.0]),
                ([-200.0, 1.0, -800.0], [-200.0, 60.0, 0.0]),
            ]),
            lineups,
            links: halves.chunks(2).map(|two| [two[0], two[1]]).collect(),
            reach: Default::default(),
        }),
    }
}

fn sites() -> Vec<Site> {
    let up = DECK + 1.0;
    let gather = |all: [[f32; 2]; 5]| all.map(|p| vec3(p[0], 1.0, p[1])).to_vec();
    vec![
        Site {
            name: "A",
            mins: vec3(900.0, DECK, -820.0),
            maxs: vec3(1260.0, DECK + 120.0, -520.0),
            plant: vec3(1060.0, up, -640.0),
            gather: gather([
                [1250.0, 160.0],
                [1100.0, 200.0],
                [1400.0, 200.0],
                [1180.0, 320.0],
                [1340.0, 320.0],
            ]),
            holds: holds(&[
                ([1440.0, up, -880.0], [1250.0, DECK + 40.0, -300.0]),
                ([740.0, up, -820.0], [1250.0, DECK + 40.0, -300.0]),
                ([960.0, up, -900.0], [600.0, DECK + 50.0, -540.0]),
            ]),
            guards: holds(&[
                ([1440.0, up, -460.0], [840.0, DECK + 60.0, -968.0]),
                ([1240.0, up, -440.0], [840.0, DECK + 60.0, -968.0]),
                ([760.0, up, -470.0], [840.0, DECK + 60.0, -968.0]),
                ([1330.0, up, -700.0], [600.0, DECK + 50.0, -540.0]),
            ]),
        },
        Site {
            name: "B",
            mins: vec3(-1320.0, 0.0, -740.0),
            maxs: vec3(-960.0, 120.0, -420.0),
            plant: vec3(-1130.0, 1.0, -560.0),
            gather: gather([
                [-1280.0, 120.0],
                [-1440.0, 160.0],
                [-1120.0, 160.0],
                [-1200.0, 280.0],
                [-1400.0, 300.0],
            ]),
            holds: holds(&[
                ([-1440.0, 1.0, -880.0], [-1280.0, 60.0, -100.0]),
                ([-760.0, 1.0, -860.0], [-1280.0, 60.0, -100.0]),
                ([-960.0, 1.0, -900.0], [-580.0, 60.0, -240.0]),
            ]),
            guards: holds(&[
                ([-1440.0, 1.0, -300.0], [-1075.0, 60.0, -984.0]),
                ([-900.0, 1.0, -200.0], [-1075.0, 60.0, -984.0]),
                ([-1160.0, 1.0, -300.0], [-1075.0, 60.0, -984.0]),
                ([-1440.0, 1.0, -480.0], [-620.0, 180.0, -540.0]),
            ]),
        },
    ]
}

fn world() -> World {
    let cuboid = |a: [f32; 3], b: [f32; 3]| Brush::cuboid(a.into(), b.into());
    let ramp = |a: [f32; 3], b: [f32; 3], up| Brush::ramp(a.into(), b.into(), up);
    let block = |x: [f32; 2], z: [f32; 2]| cuboid([x[0], 0.0, z[0]], [x[1], HEIGHT, z[1]]);
    let crate_ =
        |x: f32, z: f32, size: f32, top: f32| cuboid([x, 0.0, z], [x + size, top, z + size]);
    // Bullets go through the low ones. The tall ones are steel.
    let low = |x: f32, z: f32, size: f32, top: f32| crate_(x, z, size, top).wooden();
    // On the terrace or the bridge.
    let above =
        |x: [f32; 2], z: [f32; 2], high: f32| cuboid([x[0], DECK, z[0]], [x[1], DECK + high, z[1]]);

    let brushes = vec![
        cuboid([-1600.0, -64.0, -1472.0], [1600.0, 0.0, 1472.0]),
        // Outer walls.
        cuboid([-1600.0, -64.0, -1472.0], [-1536.0, 512.0, 1472.0]),
        cuboid([1536.0, -64.0, -1472.0], [1600.0, 512.0, 1472.0]),
        cuboid([-1536.0, -64.0, -1472.0], [1536.0, 512.0, -1408.0]),
        cuboid([-1536.0, -64.0, 1408.0], [1536.0, 512.0, 1472.0]),
        // Between the west lane and the plaza, with a connector.
        block([-1000.0, -560.0], [-60.0, 300.0]),
        block([-1000.0, -560.0], [440.0, 960.0]),
        // Between the plaza and the east lane; an alley runs north of it.
        block([600.0, 1000.0], [-40.0, 420.0]),
        block([600.0, 1000.0], [560.0, 960.0]),
        // The plaza's gate towards the attackers.
        block([-560.0, -180.0], [760.0, 792.0]),
        block([140.0, 600.0], [760.0, 792.0]),
        // Site A: the terrace, and the way up from the east lane.
        cuboid([640.0, 0.0, -968.0], [1536.0, DECK, -360.0]),
        ramp([1150.0, 0.0, -360.0], [1350.0, DECK, -40.0], Uphill::NegZ),
        block([1350.0, 1536.0], [-72.0, -40.0]),
        above([640.0, 1130.0], [-376.0, -360.0], 40.0),
        above([1370.0, 1536.0], [-376.0, -360.0], 40.0),
        above([860.0, 940.0], [-520.0, -440.0], 64.0).wooden(),
        above([1280.0, 1360.0], [-620.0, -540.0], 104.0),
        above([1020.0, 1100.0], [-800.0, -720.0], 64.0).wooden(),
        above([700.0, 764.0], [-700.0, -636.0], 104.0),
        // The defenders' way up to A.
        ramp([760.0, 0.0, -1320.0], [920.0, DECK, -1000.0], Uphill::PosZ),
        cuboid([760.0, 0.0, -1000.0], [920.0, DECK, -968.0]),
        // The bridge, its rails and its way up from the plaza.
        cuboid([-560.0, 112.0, -620.0], [640.0, DECK, -460.0]),
        above([-560.0, -80.0], [-476.0, -460.0], 40.0),
        above([80.0, 640.0], [-476.0, -460.0], 40.0),
        above([-560.0, 640.0], [-620.0, -604.0], 40.0),
        ramp([-80.0, 0.0, -460.0], [80.0, DECK, -140.0], Uphill::NegZ),
        cuboid([-320.0, 0.0, -560.0], [-280.0, 112.0, -520.0]),
        cuboid([320.0, 0.0, -560.0], [360.0, 112.0, -520.0]),
        // Down from the bridge to B.
        ramp([-880.0, 0.0, -620.0], [-560.0, DECK, -460.0], Uphill::PosX),
        // Site B: a yard with a gate, and a door to the plaza.
        block([-1536.0, -1360.0], [-60.0, -28.0]),
        block([-1200.0, -1000.0], [-60.0, -28.0]),
        block([-600.0, -560.0], [-460.0, -320.0]),
        block([-600.0, -560.0], [-180.0, -60.0]),
        block([-600.0, -560.0], [-968.0, -620.0]),
        crate_(-1240.0, -740.0, 80.0, 128.0),
        low(-1160.0, -740.0, 80.0, 64.0),
        cuboid([-1536.0, 0.0, -640.0], [-1420.0, 112.0, -560.0]),
        crate_(-1000.0, -360.0, 80.0, 104.0),
        cuboid([-780.0, 0.0, -300.0], [-716.0, 64.0, -200.0]),
        // The defenders' doors into B and under the bridge.
        block([-1536.0, -1150.0], [-1000.0, -968.0]),
        block([-1000.0, -100.0], [-1000.0, -968.0]),
        block([100.0, 760.0], [-1000.0, -968.0]),
        // High enough above the terrace for portals.
        cuboid([920.0, 0.0, -1000.0], [1536.0, 320.0, -968.0]),
        // Cover on the plaza and behind the bridge.
        block([-300.0, -180.0], [120.0, 240.0]),
        low(260.0, 220.0, 80.0, 64.0),
        crate_(340.0, 220.0, 80.0, 128.0),
        cuboid([240.0, 0.0, -180.0], [360.0, 72.0, -120.0]),
        crate_(-480.0, -200.0, 64.0, 104.0),
        crate_(340.0, -860.0, 80.0, 104.0),
        low(-420.0, -740.0, 64.0, 64.0),
        // The lanes.
        cuboid([-1536.0, 0.0, 480.0], [-1440.0, 104.0, 560.0]),
        low(-1100.0, 620.0, 80.0, 64.0),
        cuboid([1440.0, 0.0, 420.0], [1536.0, 104.0, 500.0]),
        low(1020.0, 640.0, 80.0, 64.0),
        // Break up the long views across both bases.
        block([-760.0, -728.0], [1130.0, 1408.0]),
        block([728.0, 760.0], [1130.0, 1408.0]),
        block([-560.0, -528.0], [-1408.0, -1200.0]),
        low(-420.0, 1060.0, 80.0, 80.0),
        low(300.0, -1160.0, 80.0, 80.0),
    ];
    World::walled(brushes, vec3(1536.0, 512.0, 1408.0))
}

fn throws() -> Vec<Wanted> {
    use Kind::{Flash, Portal, Smoke};
    let deck = DECK;
    vec![
        (
            "A: defenders' door",
            0,
            true,
            Smoke,
            [1440.0, 260.0],
            [840.0, deck, -940.0],
        ),
        (
            "A: bridge end",
            0,
            true,
            Smoke,
            [1060.0, 240.0],
            [660.0, deck, -540.0],
        ),
        (
            "A: over the wall",
            0,
            true,
            Flash,
            [1250.0, 60.0],
            [1080.0, deck + 100.0, -640.0],
        ),
        (
            "B: defenders' door",
            1,
            true,
            Smoke,
            [-1450.0, 260.0],
            [-1075.0, 0.0, -1010.0],
        ),
        (
            "B: foot of the bridge",
            1,
            true,
            Smoke,
            [-1080.0, 260.0],
            [-840.0, 0.0, -540.0],
        ),
        (
            "B: over the wall",
            1,
            true,
            Flash,
            [-1280.0, 60.0],
            [-1130.0, 150.0, -560.0],
        ),
        (
            "Middle of the bridge",
            0,
            true,
            Smoke,
            [0.0, 700.0],
            [0.0, deck, -540.0],
        ),
        (
            "Stop a push on A",
            0,
            false,
            Smoke,
            [1250.0, -880.0],
            [1250.0, 0.0, 0.0],
        ),
        (
            "Stop a push on B",
            1,
            false,
            Smoke,
            [-1075.0, -1100.0],
            [-1280.0, 0.0, 0.0],
        ),
        // The two halves of each pair of portals come last.
        (
            "A: far end",
            0,
            true,
            Portal,
            [1380.0, 100.0],
            [1240.0, deck + 60.0, -968.0],
        ),
        (
            "A: way in",
            0,
            true,
            Portal,
            [1250.0, 200.0],
            [1000.0, 60.0, 120.0],
        ),
        (
            "B: far end",
            1,
            true,
            Portal,
            [-1280.0, 100.0],
            [-1340.0, 60.0, -968.0],
        ),
        (
            "B: way in",
            1,
            true,
            Portal,
            [-1280.0, 200.0],
            [-1000.0, 60.0, 120.0],
        ),
        (
            "Between the sites: A",
            0,
            false,
            Portal,
            [840.0, -700.0],
            [1100.0, deck + 60.0, -968.0],
        ),
        (
            "Between the sites: B",
            1,
            false,
            Portal,
            [-1075.0, -880.0],
            [-860.0, 60.0, -968.0],
        ),
    ]
}
