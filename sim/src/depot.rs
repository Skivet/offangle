//! The bomb map: three lanes, two sites. Attackers start in the south,
//! defenders in the north. Most of it is open to the sky, so grenades can be
//! thrown over the walls.

use crate::arena::{Level, Spawn};
use crate::grenade::{Grenade, Kind};
use crate::movement::State;
use crate::portal::Space;
use crate::rifle::Aim;
use crate::world::{Brush, Uphill, World};
use glam::{Vec2, Vec3, vec2, vec3};
use std::sync::OnceLock;

/// What bomb rounds need to know about a level.
#[derive(Clone, Debug)]
pub struct Objective {
    pub sites: Vec<Site>,
    /// Where the attackers and the defenders start.
    pub bases: [Vec<Spawn>; 2],
    pub mid_holds: Vec<Hold>,
    pub lineups: Vec<Lineup>,
    /// The two throws that make a pair of portals. For attackers it leads
    /// behind the defenders of a site; for defenders from one site to the
    /// other.
    pub links: Vec<[Lineup; 2]>,
    /// Everywhere one person alone can get. Worked out by whoever runs a match.
    pub reach: OnceLock<Vec<Vec3>>,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub name: &'static str,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub plant: Vec3,
    /// Where attackers wait, out of sight, before they go in.
    pub gather: Vec<Vec3>,
    /// Where defenders wait for them.
    pub holds: Vec<Hold>,
    /// Where attackers guard the planted bomb from.
    pub guards: Vec<Hold>,
}

impl Site {
    pub fn contains(&self, pos: Vec3) -> bool {
        pos.cmpge(self.mins).all() && pos.cmple(self.maxs).all()
    }

    pub fn center(&self) -> Vec3 {
        (self.mins + self.maxs) / 2.0
    }
}

/// A place to stand and what to watch from there.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub pos: Vec3,
    pub look: Vec3,
}

/// A throw that is known to land where it is needed.
#[derive(Clone, Copy, Debug)]
pub struct Lineup {
    pub name: &'static str,
    pub site: usize,
    /// Meant for attackers rather than defenders.
    pub attack: bool,
    pub kind: Kind,
    pub from: Vec3,
    pub aim: Aim,
    pub strength: f32,
    /// Where it goes off.
    pub lands: Vec3,
}

const HEIGHT: f32 = 224.0;

pub fn depot() -> Level {
    let bases = bases();
    let spawns = bases.concat();
    let world = world();
    // Finding the throws takes a moment, and they never change.
    static LINEUPS: OnceLock<Vec<Lineup>> = OnceLock::new();
    let mut lineups = LINEUPS
        .get_or_init(|| find_lineups(&world, throws()))
        .clone();
    let halves = lineups.split_off(lineups.len() - 6);
    let links = halves.chunks(2).map(|two| [two[0], two[1]]).collect();
    Level {
        world,
        spawns,
        targets: Vec::new(),
        half_size: 1536.0,
        objective: Some(Objective {
            sites: sites(),
            bases,
            mid_holds: holds(&[
                ([200.0, 1.0, -900.0], [-160.0, 60.0, 216.0]),
                ([280.0, 1.0, -560.0], [-160.0, 60.0, 216.0]),
            ]),
            lineups,
            links,
            reach: OnceLock::new(),
        }),
    }
}

fn bases() -> [Vec<Spawn>; 2] {
    let row = |z: f32, yaw: f32| {
        let spot = move |i: i32| Spawn {
            pos: vec3(-240.0 + 120.0 * i as f32, 1.0, z),
            yaw,
        };
        (0..5).map(spot).collect()
    };
    [row(1300.0, 0.0), row(-1300.0, std::f32::consts::PI)]
}

pub(crate) fn holds(all: &[([f32; 3], [f32; 3])]) -> Vec<Hold> {
    all.iter()
        .map(|&(pos, look)| Hold {
            pos: pos.into(),
            look: look.into(),
        })
        .collect()
}

fn sites() -> Vec<Site> {
    let points = |all: &[[f32; 2]]| all.iter().map(|p| vec3(p[0], 1.0, p[1])).collect();
    vec![
        Site {
            name: "A",
            mins: vec3(840.0, 0.0, -780.0),
            maxs: vec3(1180.0, 120.0, -480.0),
            plant: vec3(920.0, 49.0, -600.0),
            gather: points(&[
                [1440.0, -100.0],
                [1060.0, -100.0],
                [1480.0, 20.0],
                [1060.0, 20.0],
                [1440.0, 140.0],
            ]),
            holds: holds(&[
                ([1370.0, 1.0, -920.0], [1250.0, 60.0, -200.0]),
                ([660.0, 1.0, -900.0], [610.0, 60.0, -350.0]),
                ([960.0, 49.0, -700.0], [1250.0, 60.0, -200.0]),
            ]),
            guards: holds(&[
                ([1250.0, 1.0, -260.0], [930.0, 60.0, -984.0]),
                ([700.0, 1.0, -300.0], [930.0, 60.0, -984.0]),
                ([1480.0, 1.0, -480.0], [930.0, 60.0, -984.0]),
                ([1020.0, 49.0, -520.0], [610.0, 60.0, -350.0]),
            ]),
        },
        Site {
            name: "B",
            mins: vec3(-1320.0, 0.0, -620.0),
            maxs: vec3(-960.0, 120.0, -360.0),
            plant: vec3(-1080.0, 1.0, -560.0),
            gather: points(&[
                [-1450.0, 60.0],
                [-1160.0, -100.0],
                [-1160.0, 20.0],
                [-1440.0, 180.0],
                [-1190.0, 100.0],
            ]),
            holds: holds(&[
                ([-1300.0, 1.0, -900.0], [-1320.0, 60.0, -200.0]),
                ([-760.0, 1.0, -640.0], [-1320.0, 60.0, -200.0]),
                ([-860.0, 1.0, -880.0], [-710.0, 60.0, -500.0]),
            ]),
            guards: holds(&[
                ([-1320.0, 1.0, -260.0], [-910.0, 60.0, -984.0]),
                ([-860.0, 1.0, -250.0], [-910.0, 60.0, -984.0]),
                ([-1230.0, 1.0, -740.0], [-910.0, 60.0, -984.0]),
                ([-1330.0, 1.0, -660.0], [-710.0, 60.0, -500.0]),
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

    let brushes = vec![
        cuboid([-1600.0, -64.0, -1472.0], [1600.0, 0.0, 1472.0]),
        // Outer walls.
        cuboid([-1600.0, -64.0, -1472.0], [-1536.0, 512.0, 1472.0]),
        cuboid([1536.0, -64.0, -1472.0], [1600.0, 512.0, 1472.0]),
        cuboid([-1536.0, -64.0, -1472.0], [1536.0, 512.0, -1408.0]),
        cuboid([-1536.0, -64.0, 1408.0], [1536.0, 512.0, 1472.0]),
        // Between the west lane and mid, with a connector.
        block([-1100.0, -320.0], [-200.0, 300.0]),
        block([-1100.0, -320.0], [440.0, 960.0]),
        // Between mid and the east lane.
        block([320.0, 1000.0], [-200.0, 960.0]),
        // Between B and mid, with doors.
        block([-700.0, -320.0], [-1000.0, -560.0]),
        block([-700.0, -320.0], [-432.0, -200.0]),
        // Between mid and A, with the short way in.
        block([320.0, 600.0], [-1000.0, -420.0]),
        block([320.0, 600.0], [-280.0, -200.0]),
        // The west lane's way into B, and its roof.
        block([-1536.0, -1400.0], [-216.0, -184.0]),
        block([-1240.0, -1100.0], [-216.0, -184.0]),
        cuboid([-1536.0, 160.0, 350.0], [-1100.0, 176.0, 900.0]),
        // The east lane's way into A.
        block([1000.0, 1140.0], [-216.0, -184.0]),
        block([1360.0, 1536.0], [-216.0, -184.0]),
        // The defenders' ways into B, mid and A.
        block([-1536.0, -1000.0], [-1000.0, -968.0]),
        block([-820.0, -700.0], [-1000.0, -968.0]),
        block([-320.0, 80.0], [-1000.0, -968.0]),
        block([272.0, 320.0], [-1000.0, -968.0]),
        block([600.0, 820.0], [-1000.0, -968.0]),
        block([1040.0, 1536.0], [-1000.0, -968.0]),
        // Mid doors.
        block([-320.0, -240.0], [200.0, 232.0]),
        block([-80.0, 240.0], [200.0, 232.0]),
        // Too high to climb alone: one stands below, the other sees all of mid.
        cuboid([240.0, 0.0, 200.0], [320.0, 150.0, 232.0]),
        // Break up the long views across both bases.
        block([-700.0, -668.0], [1150.0, 1408.0]),
        block([668.0, 700.0], [960.0, 1190.0]),
        block([-560.0, -528.0], [-1408.0, -1190.0]),
        block([528.0, 560.0], [-1220.0, -1000.0]),
        // Site A: a low platform with a ramp and steps.
        cuboid([840.0, 0.0, -780.0], [1180.0, 48.0, -480.0]),
        ramp([900.0, 0.0, -480.0], [1060.0, 48.0, -352.0], Uphill::NegZ),
        cuboid([776.0, 0.0, -700.0], [840.0, 16.0, -560.0]),
        cuboid([808.0, 0.0, -700.0], [840.0, 32.0, -560.0]),
        cuboid([1000.0, 48.0, -760.0], [1080.0, 112.0, -680.0]).wooden(),
        cuboid([1116.0, 48.0, -560.0], [1180.0, 160.0, -480.0]),
        cuboid([1440.0, 0.0, -640.0], [1536.0, 64.0, -560.0]),
        crate_(1250.0, -960.0, 80.0, 128.0),
        // Site B.
        low(-1180.0, -700.0, 80.0, 64.0),
        crate_(-1100.0, -700.0, 80.0, 128.0),
        cuboid([-1500.0, 0.0, -820.0], [-1372.0, 112.0, -560.0]),
        cuboid([-800.0, 0.0, -360.0], [-700.0, 64.0, -280.0]),
        // Mid.
        low(200.0, 60.0, 64.0, 64.0),
        low(-300.0, -360.0, 64.0, 64.0),
        crate_(-300.0, -424.0, 64.0, 112.0),
        cuboid([-40.0, 0.0, -440.0], [60.0, 72.0, -380.0]),
        // East lane.
        low(1400.0, 420.0, 64.0, 64.0),
        crate_(1464.0, 420.0, 72.0, 128.0),
        cuboid([1000.0, 0.0, 120.0], [1080.0, 96.0, 200.0]),
        cuboid([1000.0, 0.0, 640.0], [1140.0, 120.0, 720.0]),
        // West lane.
        cuboid([-1536.0, 0.0, -60.0], [-1472.0, 96.0, 4.0]),
        low(-1164.0, 500.0, 64.0, 64.0),
        // Bases.
        low(-420.0, 1060.0, 80.0, 80.0),
        low(360.0, -1140.0, 80.0, 80.0),
    ];
    World::walled(brushes, vec3(1536.0, 512.0, 1408.0))
}

/// Name, site, for attackers, kind, from (x, z), to.
pub(crate) type Wanted = (&'static str, usize, bool, Kind, [f32; 2], [f32; 3]);

fn throws() -> Vec<Wanted> {
    use Kind::{Flash, Portal, Smoke};
    vec![
        (
            "A: defenders' door",
            0,
            true,
            Smoke,
            [1440.0, 300.0],
            [930.0, 0.0, -1010.0],
        ),
        (
            "A: short",
            0,
            true,
            Smoke,
            [1040.0, 300.0],
            [625.0, 0.0, -350.0],
        ),
        (
            "A: over the wall",
            0,
            true,
            Flash,
            [1440.0, 60.0],
            [1100.0, 150.0, -620.0],
        ),
        (
            "B: defenders' door",
            1,
            true,
            Smoke,
            [-1450.0, 260.0],
            [-910.0, 0.0, -1010.0],
        ),
        (
            "B: doors",
            1,
            true,
            Smoke,
            [-1180.0, 260.0],
            [-680.0, 0.0, -496.0],
        ),
        (
            "B: over the wall",
            1,
            true,
            Flash,
            [-1160.0, 60.0],
            [-1100.0, 150.0, -620.0],
        ),
        (
            "Top of mid",
            0,
            true,
            Smoke,
            [100.0, 760.0],
            [176.0, 0.0, -940.0],
        ),
        (
            "Stop a push on A",
            0,
            false,
            Smoke,
            [930.0, -1100.0],
            [1250.0, 0.0, -170.0],
        ),
        (
            "Stop a push on B",
            1,
            false,
            Smoke,
            [-910.0, -1100.0],
            [-1320.0, 0.0, -170.0],
        ),
        // The two halves of each pair of portals come last.
        (
            "A: far end",
            0,
            true,
            Portal,
            [1300.0, 60.0],
            [1140.0, 60.0, -968.0],
        ),
        (
            "A: way in",
            0,
            true,
            Portal,
            [1440.0, -60.0],
            [1000.0, 60.0, -60.0],
        ),
        (
            "B: far end",
            1,
            true,
            Portal,
            [-1320.0, 60.0],
            [-1270.0, 60.0, -968.0],
        ),
        (
            "B: way in",
            1,
            true,
            Portal,
            [-1460.0, 60.0],
            [-1100.0, 60.0, 60.0],
        ),
        (
            "Between the sites: A",
            0,
            false,
            Portal,
            [1000.0, -880.0],
            [600.0, 60.0, -860.0],
        ),
        (
            "Between the sites: B",
            1,
            false,
            Portal,
            [-1080.0, -880.0],
            [-700.0, 60.0, -860.0],
        ),
    ]
}

/// Works out how to throw each of them.
pub(crate) fn find_lineups(world: &World, wanted: Vec<Wanted>) -> Vec<Lineup> {
    let start = |(name, site, attack, kind, from, to): Wanted| {
        // The highest place to stand on at that spot.
        let top = vec3(from[0], 220.0, from[1]);
        (name, site, attack, kind, top, to)
    };
    find_lineups_from(world, wanted.into_iter().map(start).collect())
}

/// Like `Wanted`, but from the ground below a point.
pub(crate) type WantedFrom = (&'static str, usize, bool, Kind, Vec3, [f32; 3]);

pub(crate) fn find_lineups_from(world: &World, wanted: Vec<WantedFrom>) -> Vec<Lineup> {
    std::thread::scope(|scope| {
        let searches: Vec<_> = wanted
            .into_iter()
            .map(|(name, site, attack, kind, from, to)| {
                scope.spawn(move || {
                    let from = on_ground(world, from);
                    let (aim, strength, lands) = find_throw(world, kind, from, to.into());
                    Lineup {
                        name,
                        site,
                        attack,
                        kind,
                        from,
                        aim,
                        strength,
                        lands,
                    }
                })
            })
            .collect();
        let found = searches
            .into_iter()
            .map(|s| s.join().expect("search finishes"));
        found.collect()
    })
}

/// The first place to stand on below a point.
fn on_ground(world: &World, top: Vec3) -> Vec3 {
    let point = crate::Hull {
        mins: vec3(-16.0, 0.0, -16.0),
        maxs: vec3(16.0, 1.0, 16.0),
    };
    let bottom = world.bottom();
    let down = world.trace(top, top.with_y(bottom - 1.0), point);
    down.end.with_y(down.end.y.max(bottom) + 0.05)
}

/// Tries throws until one goes off as close to `target` as possible.
fn find_throw(world: &World, kind: Kind, from: Vec3, target: Vec3) -> (Aim, f32, Vec3) {
    let body = State::at(from);
    let space = Space::from(world);
    let straight = Aim::towards((target - body.eye()).with_y(0.0));
    let throw = |turn: Vec2, strength: f32| {
        let aim = straight.offset(turn);
        let path = Grenade::throw(space, kind, &body, aim, strength).preview(space);
        (aim, strength, path[path.len() - 1])
    };
    let miss = |t: &(Aim, f32, Vec3)| t.2.distance(target);
    let closest = |tries: Vec<(Vec2, f32)>| {
        let results = tries.into_iter().map(|(turn, s)| (turn, throw(turn, s)));
        results
            .min_by(|a, b| miss(&a.1).total_cmp(&miss(&b.1)))
            .expect("tried something")
    };

    let pitches = (0..34).map(|i| vec2(0.0, 2.5 * i as f32 - 5.0));
    let rough = closest(
        pitches
            .flat_map(|turn| [(turn, 1.0), (turn, 0.6)])
            .collect(),
    );
    let (mut turn, mut best) = rough;
    for size in [1.0, 0.4] {
        let around = (-2..=2).flat_map(|x| (-2..=2).map(move |y| vec2(x as f32, y as f32)));
        let refined = closest(around.map(|v| (turn + v * size, best.1)).collect());
        if miss(&refined.1) < miss(&best) {
            (turn, best) = refined;
        }
    }
    best
}
