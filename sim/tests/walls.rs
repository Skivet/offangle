//! Nothing that moves may end up inside a wall.

use sim::game::Game;
use sim::grenade::{Grenade, Kind};
use sim::portal::{Space, place};
use sim::random::Rng;
use sim::rifle::Aim;
use sim::{Client, Map, State, TICK, Tuning, Vec3, movement};

/// Small things and people slide along walls, slopes and their edges.
#[test]
fn no_move_ends_inside_a_wall() {
    let mut levels = vec![Client::practice().level];
    for map in Map::BOMB {
        levels.push(Client::bomb_rounds_on(map, 1, 1, true, 1, false).level);
    }
    let mut stuck = 0;
    for (number, level) in levels.iter().enumerate() {
        let world = &level.world;
        let hull = State::at(Vec3::ZERO).hull();
        let mut rng = Rng::new(number as u64);
        let mut any = |size: f32| (rng.unit() * 2.0 - 1.0) * size;
        // Where a slope ends is the hardest place.
        let slanted = |face: &Vec<Vec3>| {
            let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            normal.abs().max_element() < 0.999
        };
        let slopes = world.brushes.iter().filter(|b| b.faces.iter().any(slanted));
        let corners: Vec<Vec3> = slopes.flat_map(|b| b.faces.concat()).collect();
        for _ in 0..40_000 {
            let share = (any(0.5) + 0.5) * corners.len() as f32;
            let along = (any(0.5) + 0.5) * corners.len() as f32;
            let last = corners.len() - 1;
            let corner = corners[last.min(share as usize)]
                .lerp(corners[last.min(share as usize ^ 1)], along.fract());
            let beside = |v: f32| if v < 0.0 { hull.mins } else { hull.maxs };
            let mut pos = corner
                - beside(any(1.0)).with_y(0.0).with_z(0.0)
                - beside(any(1.0)).with_x(0.0).with_y(0.0)
                + Vec3::new(any(1.0), any(1.0), any(1.0));
            if !world.is_free(pos, hull) {
                continue;
            }
            let mut vel = Vec3::new(any(1.0), any(0.3), any(1.0));
            for _ in 0..30 {
                let trace = world.trace(pos, pos + vel, hull);
                pos = trace.end;
                if !world.is_free(pos, hull) {
                    stuck += 1;
                    break;
                }
                // Along what was in the way, then a little gravity and steering.
                vel -= trace.normal * vel.dot(trace.normal);
                vel += Vec3::new(any(0.1), -0.05, any(0.1));
            }
        }
    }
    assert_eq!(stuck, 0, "moves that ended in a wall");
}

/// Someone slid down the steep ramp of the practice hall. Where it meets the
/// floor, they ended up inside it and couldn't move.
#[test]
fn the_foot_of_a_ramp_is_solid() {
    let world = &Client::practice().level.world;
    let hull = State::at(Vec3::ZERO).hull();
    let from = Vec3::new(-1475.9706, 0.1283002, -527.89813);
    let to = Vec3::new(-1476.0044, -0.15147184, -526.47906);
    assert!(world.is_free(from, hull));
    let end = world.trace(from, to, hull).end;
    assert!(world.is_free(end, hull), "inside the ramp at {end}");
}

const ALL: [Map; 5] = [
    Map::Practice,
    Map::Yard,
    Map::Depot,
    Map::Viaduct,
    Map::Cistern,
];

/// The outer walls are just thick enough for a portal on top, which led out
/// of the map.
#[test]
fn no_portal_opens_on_top_of_the_outer_walls() {
    for map in ALL {
        let world = &map.load().world;
        let top = world.brushes.iter().map(|b| b.bounds().1.y);
        let top = top.fold(0.0, f32::max);
        let mut outer = 0;
        for brush in world.brushes.iter().filter(|b| b.bounds().1.y == top) {
            let (mins, maxs) = brush.bounds();
            let middle = (mins + maxs) / 2.0;
            for i in 0..=40 {
                // Along the wall, in the middle of its top.
                let along = mins.lerp(maxs, i as f32 / 40.0);
                let above = if maxs.x - mins.x > maxs.z - mins.z {
                    Vec3::new(along.x, top + 100.0, middle.z)
                } else {
                    Vec3::new(middle.x, top + 100.0, along.z)
                };
                let dir = Vec3::new(0.01, -1.0, 0.0).normalize();
                let portal = place(world, above, dir, std::iter::empty());
                assert!(portal.is_none(), "{} at {portal:?}", map.name());
                outer += 1;
            }
        }
        assert!(outer >= 4 * 41, "{} has no outer walls", map.name());
    }
}

/// A throw that ended on the wall of Viaduct still flies there, but doesn't
/// stick any more. Others go over the wall, as they always did.
#[test]
fn portal_grenades_find_no_way_out() {
    for map in Map::BOMB {
        let level = map.load();
        let game = Game::bomb_rounds(&level, 1, 7, false);
        let space = game.space(&level.world);
        let mut rng = Rng::new(3);
        let mut over = 0;
        for i in 0..6000 {
            let mut feet = Vec3::new(rng.range(-1500.0, 1500.0), 1.0, rng.range(-1380.0, 1380.0));
            let mut aim = Aim {
                yaw: rng.range(0.0, 6.28),
                pitch: rng.range(0.2, 1.5),
            };
            if i == 0 {
                feet = Vec3::new(1359.6953, 1.0, 1124.0715);
                (aim.yaw, aim.pitch) = (3.8751373, 1.4176533);
            }
            let body = State::at(feet);
            if !space.is_free(feet, body.hull()) {
                continue;
            }
            let mut thrown = Grenade::throw(space, Kind::Portal, &body, aim, 1.0);
            while !thrown.is_done() {
                thrown.advance(space, TICK);
            }
            let out = thrown.pos.x.abs() > 1536.0 || thrown.pos.z.abs() > 1408.0;
            over += out as u32;
            let stuck = thrown.stuck.is_some();
            assert!(!(stuck && out), "{} at {}", map.name(), thrown.pos);
        }
        assert!(
            over > 20,
            "only {over} flew over the walls of {}",
            map.name()
        );
    }
}

/// However fast portals throw someone, they come down inside.
#[test]
fn nobody_flies_over_the_outer_walls() {
    for map in ALL {
        let level = map.load();
        let space = Space::from(&level.world);
        let mut rng = Rng::new(11);
        let mut high = 0;
        for _ in 0..60 {
            let spawn = level.spawns[rng.index(level.spawns.len())].pos;
            let mut s = State::at(spawn.with_y(900.0));
            if !space.is_free(s.pos, s.hull()) {
                continue;
            }
            let yaw = rng.range(0.0, std::f32::consts::TAU);
            s.vel = Vec3::new(-yaw.sin(), rng.range(0.0, 1.0), -yaw.cos()) * 2400.0;
            let input = movement::Input {
                forward: 1.0,
                yaw,
                jump_held: true,
                ..Default::default()
            };
            for _ in 0..128 * 12 {
                s = movement::step(space, &Tuning::default(), &s, &input, TICK);
                assert!(space.is_free(s.pos, s.hull()), "stuck at {}", s.pos);
                high += (s.pos.y > 800.0) as u32;
            }
            let inside = s.pos.x.abs().max(s.pos.z.abs()) < level.half_size;
            let floor = level.world.bottom() - 1.0;
            assert!(
                inside && s.pos.y > floor,
                "{} left at {}",
                map.name(),
                s.pos
            );
        }
        assert!(high > 1000, "nobody flew in {}", map.name());
    }
}
