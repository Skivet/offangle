//! The third bomb map, with an underground floor. Site A is a yard at
//! street level, site B the bottom of a drained pool. A cistern under the plaza
//! joins them: whoever holds it threatens both. Attackers start in the south.

use crate::arena::{Level, Spawn};
use crate::depot::{Lineup, Objective, Site, Wanted, find_lineups, holds};
use crate::grenade::Kind;
use crate::world::{Brush, Uphill, World};
use glam::vec3;
use std::sync::OnceLock;

const HEIGHT: f32 = 224.0;
/// The bottom of the pool and the cistern.
const DEEP: f32 = -128.0;
/// The ceiling of the cistern. The plaza lies on top of it.
const CEILING: f32 = -16.0;

pub fn cistern() -> Level {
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
            // On the plaza, and in the cistern under it.
            mid_holds: holds(&[
                ([240.0, 1.0, -700.0], [0.0, 60.0, 700.0]),
                ([-420.0, DEEP + 1.0, -480.0], [0.0, DEEP + 60.0, 240.0]),
            ]),
            lineups,
            links: halves.chunks(2).map(|two| [two[0], two[1]]).collect(),
            reach: Default::default(),
        }),
    }
}

fn sites() -> Vec<Site> {
    let down = DEEP + 1.0;
    let gather = |all: [[f32; 2]; 5]| all.map(|p| vec3(p[0], 1.0, p[1])).to_vec();
    vec![
        Site {
            name: "A",
            mins: vec3(860.0, 0.0, -700.0),
            maxs: vec3(1220.0, 120.0, -380.0),
            plant: vec3(1040.0, 1.0, -540.0),
            gather: gather([
                [1200.0, 120.0],
                [1060.0, 160.0],
                [1420.0, 160.0],
                [1160.0, 280.0],
                [1320.0, 280.0],
            ]),
            holds: holds(&[
                ([1440.0, 97.0, -860.0], [1240.0, 60.0, -96.0]),
                ([900.0, 1.0, -900.0], [1240.0, 60.0, -96.0]),
                ([720.0, 1.0, -780.0], [700.0, 60.0, -290.0]),
            ]),
            guards: holds(&[
                ([1460.0, 1.0, -300.0], [760.0, 60.0, -984.0]),
                ([1240.0, 1.0, -200.0], [760.0, 60.0, -984.0]),
                ([1440.0, 97.0, -760.0], [760.0, 60.0, -984.0]),
                ([800.0, 1.0, -260.0], [390.0, 60.0, -690.0]),
            ]),
        },
        Site {
            name: "B",
            mins: vec3(-1240.0, DEEP, -620.0),
            maxs: vec3(-880.0, DEEP + 120.0, -300.0),
            plant: vec3(-1080.0, down, -470.0),
            gather: gather([
                [-1320.0, 300.0],
                [-1460.0, 320.0],
                [-1170.0, 300.0],
                [-1240.0, 420.0],
                [-1400.0, 440.0],
            ]),
            holds: holds(&[
                ([-1320.0, down, -700.0], [-1320.0, -20.0, 100.0]),
                ([-540.0, 1.0, -540.0], [-1180.0, 60.0, -20.0]),
                ([-820.0, down, -700.0], [-600.0, DEEP + 60.0, -400.0]),
            ]),
            guards: holds(&[
                ([-1340.0, down, -260.0], [-1000.0, -20.0, -920.0]),
                ([-1000.0, down, -240.0], [-1000.0, -20.0, -920.0]),
                ([-1340.0, down, -560.0], [-600.0, DEEP + 60.0, -400.0]),
                ([-560.0, 1.0, -300.0], [-580.0, 60.0, -984.0]),
            ]),
        },
    ]
}

fn world() -> World {
    let cuboid = |a: [f32; 3], b: [f32; 3]| Brush::cuboid(a.into(), b.into());
    let ramp = |a: [f32; 3], b: [f32; 3], up| Brush::ramp(a.into(), b.into(), up);
    let layer = |low: f32, high: f32, x: [f32; 2], z: [f32; 2]| {
        cuboid([x[0], low, z[0]], [x[1], high, z[1]])
    };
    let block = |x: [f32; 2], z: [f32; 2]| layer(0.0, HEIGHT, x, z);
    // The street, as thick as the pool is deep, and what is dug out of it.
    let ground = |x: [f32; 2], z: [f32; 2]| layer(DEEP, 0.0, x, z);
    let roof = |x: [f32; 2], z: [f32; 2]| layer(CEILING, 0.0, x, z);
    let bottom = |x: [f32; 2], z: [f32; 2]| layer(DEEP - 64.0, DEEP, x, z);
    let on = |y: f32, x: f32, z: f32, size: f32, high: f32| {
        cuboid([x, y, z], [x + size, y + high, z + size])
    };

    let brushes = vec![
        bottom([-1400.0, -640.0], [-760.0, -120.0]),
        bottom([-1100.0, -900.0], [-1000.0, -760.0]),
        bottom([-1400.0, -1240.0], [-120.0, 100.0]),
        bottom([-640.0, 440.0], [-560.0, 240.0]),
        bottom([-80.0, 80.0], [240.0, 520.0]),
        bottom([440.0, 720.0], [-360.0, -220.0]),
        ground([-1600.0, 1600.0], [-1472.0, -1000.0]),
        ground([-1600.0, -1100.0], [-1000.0, -760.0]),
        ground([-900.0, 1600.0], [-1000.0, -760.0]),
        ground([-1600.0, -1400.0], [-760.0, 100.0]),
        ground([-640.0, 1600.0], [-760.0, -560.0]),
        ground([-1240.0, -640.0], [-120.0, 240.0]),
        ground([440.0, 1600.0], [-560.0, -360.0]),
        ground([720.0, 1600.0], [-360.0, -220.0]),
        ground([440.0, 1600.0], [-220.0, 240.0]),
        ground([-1600.0, -1240.0], [100.0, 520.0]),
        ground([-1240.0, -80.0], [240.0, 520.0]),
        ground([80.0, 1600.0], [240.0, 520.0]),
        ground([-1600.0, 1600.0], [520.0, 1472.0]),
        // The plaza over the cistern, with a shaft in the middle.
        roof([-640.0, 440.0], [-560.0, -300.0]),
        roof([-640.0, -120.0], [-300.0, -120.0]),
        roof([120.0, 440.0], [-300.0, -120.0]),
        roof([-640.0, 440.0], [-120.0, 240.0]),
        // Ways down: into the pool for each team, and into the cistern from the
        // plaza and from A.
        ramp([-1400.0, DEEP, -120.0], [-1240.0, 0.0, 100.0], Uphill::PosZ),
        ramp(
            [-1100.0, DEEP, -1000.0],
            [-900.0, 0.0, -760.0],
            Uphill::NegZ,
        ),
        ramp([-80.0, DEEP, 240.0], [80.0, 0.0, 520.0], Uphill::PosZ),
        ramp([440.0, DEEP, -360.0], [720.0, 0.0, -220.0], Uphill::PosX),
        // Outer walls.
        layer(-64.0, 512.0, [-1600.0, -1536.0], [-1472.0, 1472.0]),
        layer(-64.0, 512.0, [1536.0, 1600.0], [-1472.0, 1472.0]),
        layer(-64.0, 512.0, [-1536.0, 1536.0], [-1472.0, -1408.0]),
        layer(-64.0, 512.0, [-1536.0, 1536.0], [1408.0, 1472.0]),
        // Between the west lane and the plaza.
        block([-1100.0, -360.0], [60.0, 960.0]),
        // Between the plaza and the east lane, with a connector.
        block([360.0, 1000.0], [-80.0, 420.0]),
        block([360.0, 1000.0], [560.0, 960.0]),
        // Between the plaza and A, with a door.
        block([360.0, 420.0], [-968.0, -760.0]),
        block([360.0, 420.0], [-620.0, -80.0]),
        // Between the pool's rim and the plaza, with a door.
        block([-400.0, -360.0], [-968.0, -420.0]),
        block([-400.0, -360.0], [-280.0, 60.0]),
        // The plaza's gate towards the attackers.
        block([-360.0, -160.0], [760.0, 792.0]),
        block([160.0, 360.0], [760.0, 792.0]),
        // The lanes' gates towards A and B.
        block([1000.0, 1130.0], [-112.0, -80.0]),
        block([1350.0, 1536.0], [-112.0, -80.0]),
        block([-1536.0, -1430.0], [180.0, 212.0]),
        block([-1210.0, -1100.0], [180.0, 212.0]),
        // The defenders' doors: to the pool, its rim, the plaza and A.
        block([-1536.0, -1100.0], [-1000.0, -968.0]),
        block([-900.0, -640.0], [-1000.0, -968.0]),
        block([-520.0, -100.0], [-1000.0, -968.0]),
        block([100.0, 680.0], [-1000.0, -968.0]),
        block([840.0, 1536.0], [-1000.0, -968.0]),
        // Site A: a ledge above the yard, rails around the way down, cover.
        layer(0.0, 96.0, [1290.0, 1536.0], [-968.0, -660.0]),
        ramp([1390.0, 0.0, -660.0], [1536.0, 96.0, -460.0], Uphill::NegZ),
        layer(0.0, 40.0, [440.0, 690.0], [-376.0, -360.0]),
        layer(0.0, 40.0, [440.0, 690.0], [-220.0, -204.0]),
        on(0.0, 1120.0, -680.0, 80.0, 64.0).wooden(),
        on(0.0, 1200.0, -680.0, 80.0, 128.0),
        on(0.0, 880.0, -460.0, 80.0, 104.0),
        on(0.0, 1300.0, -360.0, 80.0, 64.0).wooden(),
        on(0.0, 560.0, -640.0, 80.0, 104.0),
        // Site B: cover at the bottom, and a low rail on the rim.
        on(DEEP, -1160.0, -400.0, 80.0, 64.0).wooden(),
        on(DEEP, -1240.0, -400.0, 80.0, 104.0),
        on(DEEP, -940.0, -620.0, 80.0, 104.0),
        on(DEEP, -780.0, -300.0, 80.0, 64.0).wooden(),
        layer(0.0, 40.0, [-656.0, -640.0], [-560.0, -240.0]),
        // Rails along both ramps, so nobody has to balance on the edge.
        layer(0.0, 40.0, [-1416.0, -1400.0], [-120.0, 80.0]),
        layer(0.0, 40.0, [-1240.0, -1224.0], [-120.0, 80.0]),
        layer(0.0, 40.0, [-1116.0, -1100.0], [-968.0, -760.0]),
        layer(0.0, 40.0, [-900.0, -884.0], [-968.0, -760.0]),
        // The gate from the pool into the cistern.
        layer(DEEP, CEILING, [-664.0, -640.0], [-560.0, -480.0]),
        layer(DEEP, CEILING, [-664.0, -640.0], [-320.0, -120.0]),
        // Pillars.
        layer(DEEP, CEILING, [-300.0, -140.0], [-420.0, -360.0]),
        layer(DEEP, CEILING, [140.0, 200.0], [-480.0, -320.0]),
        layer(DEEP, CEILING, [-360.0, -300.0], [-120.0, 60.0]),
        layer(DEEP, CEILING, [130.0, 290.0], [-60.0, 0.0]),
        on(DEEP, -40.0, 20.0, 64.0, 64.0).wooden(),
        // Keeps the bases from seeing each other through the plaza.
        block([-150.0, 150.0], [-640.0, -608.0]),
        // Cover on the plaza, around the shaft.
        layer(0.0, 40.0, [-136.0, 136.0], [-120.0, -104.0]),
        on(0.0, -360.0, -80.0, 80.0, 104.0),
        on(0.0, 220.0, -480.0, 80.0, 104.0),
        on(0.0, 200.0, 100.0, 64.0, 64.0).wooden(),
        layer(0.0, 40.0, [-96.0, -80.0], [240.0, 500.0]),
        layer(0.0, 40.0, [80.0, 96.0], [240.0, 500.0]),
        // The lanes.
        on(0.0, -1536.0, 560.0, 80.0, 104.0),
        on(0.0, -1180.0, 620.0, 80.0, 64.0).wooden(),
        on(0.0, 1456.0, 440.0, 80.0, 104.0),
        on(0.0, 1020.0, 640.0, 80.0, 64.0).wooden(),
        // Break up the long views across both bases.
        block([-760.0, -728.0], [1130.0, 1408.0]),
        block([728.0, 760.0], [1130.0, 1408.0]),
        block([-440.0, -408.0], [-1408.0, -1200.0]),
        block([440.0, 472.0], [-1220.0, -1000.0]),
        on(0.0, -420.0, 1060.0, 80.0, 80.0).wooden(),
        on(0.0, 240.0, -1160.0, 80.0, 80.0).wooden(),
    ];
    World::walled(brushes, vec3(1536.0, 512.0, 1408.0))
}

fn throws() -> Vec<Wanted> {
    use Kind::{Flash, Portal, Smoke};
    let attack = |name, site, kind, from, to| (name, site, true, kind, from, to);
    let defend = |name, site, kind, from, to| (name, site, false, kind, from, to);
    vec![
        attack(
            "A: defenders' door",
            0,
            Smoke,
            [1420.0, 260.0],
            [760.0, 0.0, -950.0],
        ),
        attack(
            "A: ledge",
            0,
            Smoke,
            [1060.0, 240.0],
            [1400.0, 96.0, -800.0],
        ),
        attack(
            "A: over the wall",
            0,
            Flash,
            [1240.0, 60.0],
            [1040.0, 100.0, -600.0],
        ),
        attack(
            "B: defenders' ramp",
            1,
            Smoke,
            [-1450.0, 340.0],
            [-1000.0, -60.0, -880.0],
        ),
        attack(
            "B: cistern gate",
            1,
            Smoke,
            [-1160.0, 0.0],
            [-700.0, DEEP, -400.0],
        ),
        attack(
            "B: into the pool",
            1,
            Flash,
            [-1320.0, 260.0],
            [-1100.0, 20.0, -500.0],
        ),
        attack("Top of mid", 0, Smoke, [0.0, 700.0], [230.0, 0.0, -660.0]),
        defend(
            "Stop a push on A",
            0,
            Smoke,
            [760.0, -900.0],
            [1240.0, 0.0, -60.0],
        ),
        defend(
            "Stop a push on B",
            1,
            Smoke,
            [-580.0, -900.0],
            [-1320.0, -20.0, 120.0],
        ),
        // The two halves of each pair of portals come last.
        attack(
            "A: far end",
            0,
            Portal,
            [1240.0, 100.0],
            [1100.0, 60.0, -968.0],
        ),
        attack(
            "A: way in",
            0,
            Portal,
            [1240.0, 200.0],
            [1000.0, 60.0, 80.0],
        ),
        attack(
            "B: far end",
            1,
            Portal,
            [-1320.0, 200.0],
            [-1250.0, DEEP + 60.0, -760.0],
        ),
        attack(
            "B: way in",
            1,
            Portal,
            [-1340.0, 420.0],
            [-1100.0, 60.0, 300.0],
        ),
        defend(
            "Between the sites: A",
            0,
            Portal,
            [1000.0, -640.0],
            [940.0, 60.0, -968.0],
        ),
        defend(
            "Between the sites: B",
            1,
            Portal,
            [-580.0, -880.0],
            [-780.0, 60.0, -968.0],
        ),
    ]
}
