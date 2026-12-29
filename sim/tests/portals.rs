use sim::portal::{Portal, Space, place};
use sim::{Brush, Input, State, TICK, Tuning, Vec3, World, step};

fn cuboid(a: [f32; 3], b: [f32; 3]) -> Brush {
    Brush::cuboid(a.into(), b.into())
}

/// A closed room, 1000 wide and 600 high.
fn room() -> World {
    World {
        brushes: vec![
            cuboid([-600.0, -100.0, -600.0], [600.0, 0.0, 600.0]),
            cuboid([-600.0, 600.0, -600.0], [600.0, 700.0, 600.0]),
            cuboid([-600.0, 0.0, -600.0], [-500.0, 600.0, 600.0]),
            cuboid([500.0, 0.0, -600.0], [600.0, 600.0, 600.0]),
            cuboid([-500.0, 0.0, -600.0], [500.0, 600.0, -500.0]),
            cuboid([-500.0, 0.0, 500.0], [500.0, 600.0, 600.0]),
        ],
        ..World::default()
    }
}

fn shoot(world: &World, from: [f32; 3], dir: [f32; 3]) -> Portal {
    let dir = Vec3::from(dir).normalize();
    place(world, from.into(), dir, std::iter::empty()).expect("portal fits")
}

fn run(space: Space, mut s: State, input: Input, ticks: usize) -> State {
    for _ in 0..ticks {
        s = step(space, &Tuning::default(), &s, &input, TICK);
        assert!(space.is_free(s.pos, s.hull()), "stuck at {}", s.pos);
    }
    s
}

const FORWARD: Input = Input {
    forward: 1.0,
    side: 0.0,
    yaw: 0.0,
    pitch: 0.0,
    jump_pressed: false,
    jump_held: false,
    duck: false,
    walk: false,
    sprint: false,
    aim: false,
    pace: 1.0,
    raise: 1.0,
    sights_pace: 1.0,
};

#[test]
fn portals_stand_on_the_floor_and_stay_on_their_wall() {
    let w = room();
    let low = shoot(&w, [0.0, 30.0, 0.0], [0.0, 0.0, -1.0]);
    assert!(
        (low.center - Vec3::new(0.0, 56.0, -500.0)).length() < 0.2,
        "{low:?}"
    );
    // Aimed into the corner: pushed out until it fits.
    let corner = shoot(&w, [0.0, 100.0, 0.0], [499.0, 0.0, -500.0]);
    assert!(
        corner.center.x.abs() <= 468.6 || corner.center.z.abs() <= 468.6,
        "{corner:?}"
    );
}

#[test]
fn portals_need_a_flat_surface_that_is_big_enough() {
    let mut w = room();
    w.brushes
        .push(cuboid([-20.0, 0.0, -120.0], [20.0, 90.0, -100.0]));
    assert!(place(&w, Vec3::Y * 50.0, Vec3::NEG_Z, std::iter::empty()).is_none());
    let first = shoot(&room(), [0.0, 60.0, 0.0], [1.0, 0.0, 0.0]);
    let beside = place(&room(), Vec3::Y * 60.0, Vec3::X, std::iter::once(first)).unwrap();
    assert!(
        (beside.center - first.center).length() >= 63.9,
        "portals overlap"
    );
}

#[test]
fn walking_through_is_seamless() {
    let w = room();
    // In through the north wall, out of the east wall.
    let entry = shoot(&w, [0.0, 50.0, 0.0], [0.0, 0.0, -1.0]);
    let exit = shoot(&w, [0.0, 50.0, 100.0], [1.0, 0.0, 0.0]);
    let pairs = [[Some(entry), Some(exit)]];
    let space = Space {
        world: &w,
        portals: &pairs,
    };

    let mut s = run(
        space,
        State::at(Vec3::new(8.0, 1.0, -200.0)),
        Input::default(),
        32,
    );
    let mut travelled = 0.0;
    loop {
        let next = step(space, &Tuning::default(), &s, &FORWARD, TICK);
        if next.passages == 1 {
            // Undo the portal: the path must continue as if it weren't there.
            let unfolded = exit.carry_point(&entry, next.eye());
            let moved = unfolded - s.eye();
            assert!(
                (moved.length() - s.speed() * TICK).abs() < 0.05,
                "jumped by {moved}"
            );
            assert!(
                (next.speed() - s.speed()).abs() < 0.5,
                "speed {}",
                next.speed()
            );
            assert!((next.turn.yaw.to_degrees().rem_euclid(360.0) - 90.0).abs() < 0.01);
            assert_eq!(next.turn.pitch, 0.0);
            assert!(next.on_ground);
            s = next;
            break;
        }
        travelled += next.pos.distance(s.pos);
        assert!(travelled < 400.0, "never went through: {next:?}");
        s = next;
    }
    // Keep walking with the turned view: away from the east wall.
    let s = run(space, s, FORWARD, 128);
    assert!(
        s.pos.x < 350.0 && (s.pos.z - 100.0).abs() < 20.0,
        "{}",
        s.pos
    );
}

#[test]
fn falling_speed_turns_into_a_launch() {
    let w = room();
    let floor = shoot(&w, [0.0, 100.0, 0.0], [0.01, -1.0, 0.0]);
    let wall = shoot(&w, [0.0, 300.0, 200.0], [-1.0, 0.0, 0.0]);
    let pairs = [[Some(floor), Some(wall)]];
    let space = Space {
        world: &w,
        portals: &pairs,
    };
    let mut s = State::at(Vec3::new(floor.center.x, 500.0, floor.center.z));
    while s.passages == 0 {
        s = run(space, s, Input::default(), 1);
        assert!(!s.on_ground, "landed on the portal");
    }
    println!("flung out at {:.0} u/s", s.speed());
    assert!(s.speed() > 850.0 && s.vel.x > 850.0, "{:?}", s.vel);
}

#[test]
fn coming_out_of_the_floor_clears_the_rim() {
    let w = room();
    let wall = shoot(&w, [0.0, 50.0, 0.0], [0.0, 0.0, -1.0]);
    let floor = shoot(&w, [200.0, 100.0, 200.0], [0.0, -1.0, 0.01]);
    let pairs = [[Some(wall), Some(floor)]];
    let space = Space {
        world: &w,
        portals: &pairs,
    };
    let mut s = State::at(Vec3::new(0.0, 1.0, -300.0));
    for _ in 0..512 {
        if s.passages == 0 {
            s = run(space, s, FORWARD, 1);
        }
    }
    assert_eq!(s.passages, 1);
    let up = run(space, s, Input::default(), 30);
    assert!(up.pos.y > 0.0, "fell back: {}", up.pos);
}

#[test]
fn bullets_and_sight_go_through() {
    let mut w = room();
    // A wall across the middle, so nothing is visible directly.
    w.brushes
        .push(cuboid([-500.0, 0.0, -10.0], [500.0, 600.0, 10.0]));
    let here = shoot(&w, [0.0, 60.0, 300.0], [1.0, 0.0, 0.0]);
    let there = shoot(&w, [0.0, 60.0, -300.0], [1.0, 0.0, 0.0]);
    let pairs = [[Some(here), Some(there)]];
    let space = Space {
        world: &w,
        portals: &pairs,
    };

    let eye = Vec3::new(100.0, 60.0, 300.0);
    let enemy = Vec3::new(0.0, 60.0, -300.0);
    assert!(Space::from(&w).sight(eye, enemy).is_none());
    let image = space.sight(eye, enemy).expect("visible through the portal");
    let path = space.ray(eye, (image - eye).normalize(), 2000.0);
    assert_eq!(path.legs.len(), 2);
    let last = path.legs[1];
    let dir = (last.to - last.from).normalize();
    let nearest = last.from + dir * (enemy - last.from).dot(dir);
    assert!(nearest.distance(enemy) < 0.5);
}

#[test]
fn sound_comes_out_of_portals() {
    let mut w = room();
    w.brushes
        .push(cuboid([-500.0, 0.0, -10.0], [500.0, 600.0, 10.0]));
    let here = shoot(&w, [0.0, 60.0, 300.0], [1.0, 0.0, 0.0]);
    let there = shoot(&w, [0.0, 60.0, -300.0], [1.0, 0.0, 0.0]);
    let pairs = [[Some(here), Some(there)]];
    let space = Space {
        world: &w,
        portals: &pairs,
    };

    let ear = Vec3::new(440.0, 60.0, 300.0);
    let steps = Vec3::new(440.0, 40.0, -300.0);
    let (at, clear) = Space::from(&w).hear(ear, steps);
    assert!(at == steps && !clear, "a wall muffles");
    let (at, clear) = space.hear(ear, steps);
    let from_portal = (at - ear).normalize().dot((here.center - ear).normalize());
    assert!(
        clear && from_portal > 0.99,
        "{at} should be behind {here:?}"
    );
    let far = here.center.distance(ear) + there.center.distance(steps);
    assert!((at.distance(ear) - far).abs() < 4.0);
    // Not from a portal behind a wall.
    let elsewhere = Vec3::new(-400.0, 60.0, 300.0);
    w.brushes
        .push(cuboid([200.0, 0.0, 10.0], [220.0, 600.0, 500.0]));
    let space = Space {
        world: &w,
        portals: &pairs,
    };
    assert_eq!(space.hear(elsewhere, steps), (steps, false));
    // In the same room the portal is a detour.
    let near = Vec3::new(400.0, 40.0, 250.0);
    assert_eq!(space.hear(ear, near), (near, true));
}

/// Running, jumping and falling at random through random portals.
#[test]
fn random_portal_play_never_gets_stuck_or_escapes() {
    let level = sim::arena::yard();
    let w = &level.world;
    let mut rng = sim::random::Rng::new(5);
    let (mut passages, mut relayed) = (0, 0);
    let tuning = Tuning {
        auto_bhop: true,
        ..Tuning::default()
    };
    for _ in 0..400 {
        let mut pairs = [[None, None]];
        let mut s = State::at(level.spawns[rng.index(level.spawns.len())].pos);
        let mut input = Input::default();
        for tick in 0..128 * 20 {
            if tick % 40 == 0 {
                input = Input {
                    forward: 1.0,
                    side: (rng.unit() * 3.0).floor() - 1.0,
                    yaw: input.yaw + rng.range(-1.5, 1.5),
                    pitch: rng.range(-1.5, 1.5),
                    jump_held: rng.chance(0.4),
                    duck: rng.chance(0.2),
                    ..Input::default()
                };
            }
            if tick % 64 == 0 {
                let aim = sim::rifle::Aim {
                    yaw: rng.range(0.0, std::f32::consts::TAU),
                    pitch: rng.range(-1.5, 1.0),
                };
                let slot = rng.index(2);
                let other = pairs[0][1 - slot];
                let mut changed = pairs;
                let path = Space {
                    world: w,
                    portals: &pairs,
                }
                .ray(s.eye(), aim.dir(), 8192.0);
                let from = path.legs[path.legs.len() - 1].from;
                relayed += (path.legs.len() > 1) as u32;
                changed[0][slot] = place(w, from, path.dir, other.into_iter()).or(pairs[0][slot]);
                // The game never closes a hole around someone.
                if (Space {
                    world: w,
                    portals: &changed,
                })
                .is_free(s.pos, s.hull())
                {
                    pairs = changed;
                }
            }
            let space = Space {
                world: w,
                portals: &pairs,
            };
            s = step(space, &tuning, &s, &input, TICK);
            input.yaw += s.turn.yaw;
            s.turn = Default::default();
            assert!(space.is_free(s.pos, s.hull()), "stuck: {s:?}");
            let inside = s.pos.x.abs() < 1041.0 && s.pos.z.abs() < 1041.0 && s.pos.y > -40.0;
            assert!(inside, "escaped: {s:?}");
        }
        passages += s.passages;
    }
    println!("{passages} passages, {relayed} portals shot through portals");
    assert!(passages > 20 && relayed > 20);
}

/// Wherever a shot lands low on a wall, people can walk out of the portal.
#[test]
fn portals_near_the_floor_can_be_walked_through() {
    let w = room();
    let entry = shoot(&w, [0.0, 50.0, 0.0], [0.0, 0.0, -1.0]);
    let mut rng = sim::random::Rng::new(3);
    let (mut blocked, mut sunk) = (0, 0);
    for _ in 0..2000 {
        let from = [
            rng.range(-300.0, 300.0),
            rng.range(40.0, 70.0),
            rng.range(-300.0, 300.0),
        ];
        let to = [500.0, rng.range(1.0, 75.0), rng.range(-460.0, 460.0)];
        let dir = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let exit = shoot(&w, from, dir);
        assert_eq!(exit.normal, Vec3::NEG_X);
        sunk += (exit.center.y < 56.0) as u32;
        let pairs = [[Some(entry), Some(exit)]];
        let space = Space {
            world: &w,
            portals: &pairs,
        };
        let start = State::at(Vec3::new(rng.range(-14.0, 14.0), 0.1, -400.0));
        let out = run(space, start, FORWARD, 96);
        blocked += (out.passages != 1) as u32;
    }
    assert_eq!((blocked, sunk), (0, 0), "blocked and sunk into the floor");
}

/// Fires the portal gun once and gives back the game after it.
fn fire(
    level: &sim::Level,
    game: &sim::game::Game,
    aim: sim::rifle::Aim,
    end: usize,
) -> sim::game::Game {
    let mut inputs = vec![sim::game::Input::default(); game.fighters.len()];
    inputs[0].aims = vec![(0.0, aim)];
    inputs[0].presses.push(sim::game::Press {
        at: 0.0,
        aim,
        act: sim::game::Act::Portal(end),
    });
    let mut next = sim::game::step(level, &Tuning::default(), game, &inputs, TICK).0;
    next.end_tick(level);
    next
}

#[test]
fn the_portal_gun_shoots_through_portals() {
    let mut level = sim::arena::yard();
    level.world = room();
    let mut game = sim::game::Game::bomb_rounds(&level, 1, 4, false);
    // Portals never change around someone who is stuck, so both stand free.
    game.fighters[0].body = State::at(Vec3::new(0.0, 0.05, 200.0));
    game.fighters[1].body = State::at(Vec3::new(300.0, 0.05, 300.0));
    let eye = game.fighters[0].body.eye();
    // In through the north wall, out of the east wall, looking west from there.
    let entry = shoot(&level.world, [0.0, 50.0, 0.0], [0.0, 0.0, -1.0]);
    let exit = shoot(&level.world, [0.0, 50.0, 100.0], [1.0, 0.0, 0.0]);
    let aim = sim::rifle::Aim::towards(entry.center + Vec3::Y * 20.0 - eye);

    for owner in [1, 0] {
        for closed in [false, true] {
            let mut before = game.clone();
            before.portals[owner] = [Some(entry), (!closed).then_some(exit)];
            if owner == 0 && closed {
                continue;
            }
            // Orange replaces your own exit, after the shot has left it.
            let after = fire(&level, &before, aim, 1);
            let (end, to, opened) = after.fighters[0].portal_shot.expect("shot");
            let new = after.portals[0][1].expect("opened");
            assert!(opened && end == 1, "{owner} {closed}");
            if closed {
                // Half a pair is only a picture on the wall.
                assert!(new.normal == Vec3::Z && to.z < -499.0, "{new:?}");
                assert!((new.center - entry.center).length() > 63.0, "{new:?}");
            } else {
                assert!(new.normal == Vec3::X && to.x < -499.0, "{new:?} {to}");
                assert!((new.center.z - exit.center.z).abs() < 5.0, "{new:?}");
            }
        }
    }

    // Two that face each other: it ends somewhere, and nothing breaks.
    let mut facing = game.clone();
    let behind = shoot(&level.world, [0.0, 50.0, 0.0], [0.0, 0.0, 1.0]);
    facing.portals[1] = [Some(entry), Some(behind)];
    let straight = sim::rifle::Aim::towards(Vec3::NEG_Z);
    let after = fire(&level, &facing, straight, 0);
    let new = after.portals[0][0].expect("opened");
    for other in [entry, behind] {
        assert!((new.center - other.center).length() > 63.0, "{new:?}");
    }
}

/// With a portal in the ceiling right above one in the floor.
#[test]
fn falling_forever_stays_in_the_room() {
    let w = room();
    let floor = shoot(&w, [0.0, 100.0, 0.0], [0.01, -1.0, 0.0]);
    let ceiling = shoot(&w, [0.0, 500.0, 0.0], [0.01, 1.0, 0.0]);
    let pairs = [[Some(floor), Some(ceiling)]];
    let space = Space {
        world: &w,
        portals: &pairs,
    };
    let middle = Vec3::new(floor.center.x, 300.0, floor.center.z);
    let s = run(space, State::at(middle), Input::default(), 128 * 120);
    println!("{} times around, at {:.0} u/s", s.passages, -s.vel.y);
    assert!(s.passages > 100);
    assert!((-80.0..680.0).contains(&s.pos.y), "escaped to {}", s.pos);
}
