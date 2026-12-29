//! Nothing that moves may end up inside a wall.

use sim::random::Rng;
use sim::{Client, Map, State, Vec3};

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
