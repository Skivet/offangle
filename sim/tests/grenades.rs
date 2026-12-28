use sim::game::{Act, Input, Press, Slot, step};
use sim::grenade::{Cloud, Grenade, Kind, SMOKE_SECONDS, cell_at, cell_center};
use sim::portal::{Space, place};
use sim::rifle::Aim;
use sim::{Brush, Game, State, TICK, Tuning, Vec3, World, arena};

fn cuboid(a: [f32; 3], b: [f32; 3]) -> Brush {
    Brush::cuboid(a.into(), b.into())
}

/// Two big rooms with a solid wall between them.
fn two_rooms() -> World {
    World {
        brushes: vec![
            cuboid([-800.0, -64.0, -800.0], [800.0, 0.0, 800.0]),
            cuboid([-800.0, 0.0, -16.0], [800.0, 400.0, 16.0]),
            cuboid([-832.0, -64.0, -800.0], [-800.0, 400.0, 800.0]),
            cuboid([800.0, -64.0, -800.0], [832.0, 400.0, 800.0]),
        ],
    }
}

#[test]
fn smoke_fills_a_room_but_not_the_next_one() {
    let w = two_rooms();
    let cloud = Cloud::fill(Space::from(&w), Vec3::new(0.0, 2.0, 60.0));
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for &cell in cloud.cells.keys() {
        let at = cell_center(cell);
        low = low.min(at);
        high = high.max(at);
        assert!(at.z > 0.0, "leaked through the wall at {at}");
        assert!(at.y > 0.0, "leaked through the floor at {at}");
    }
    println!("{} cubes, from {low} to {high}", cloud.cells.len());
    assert!(cloud.cells.len() > 450);
    // Tall and wide enough to hide a person, and to block a doorway.
    assert!(high.y > 110.0 && high.x - low.x > 240.0);
}

#[test]
fn smoke_pours_through_portals() {
    let w = two_rooms();
    let near = Vec3::new(0.0, 60.0, 100.0);
    let far = Vec3::new(300.0, 60.0, -100.0);
    let a = place(&w, near, Vec3::NEG_Z, std::iter::empty()).unwrap();
    let b = place(&w, far, Vec3::Z, std::iter::empty()).unwrap();
    let portals = [[Some(a), Some(b)]];
    let cloud = Cloud::fill(
        Space {
            world: &w,
            portals: &portals,
        },
        Vec3::new(0.0, 2.0, 60.0),
    );
    let beyond = cloud
        .cells
        .keys()
        .filter(|c| cell_center(**c).z < 0.0)
        .count();
    println!(
        "{beyond} of {} cubes came out of the other portal",
        cloud.cells.len()
    );
    assert!(beyond > 80);
    assert!(cloud.cells.keys().all(|c| cell_center(*c).y > 0.0));
}

#[test]
fn smoke_blocks_sight_until_a_blast_or_time_clears_it() {
    let level = arena::practice();
    let mut game = Game::practice(&level);
    let (a, b) = (Vec3::new(0.0, 64.0, 200.0), Vec3::new(0.0, 64.0, -400.0));
    assert!(game.sight(&level.world, a, b).is_some());

    let grenade = |kind, id| Grenade {
        kind,
        owner: 0,
        id,
        pos: Vec3::new(0.0, 2.1, -100.0),
        vel: Vec3::ZERO,
        age: 5.0,
        resting: true,
        stuck: None,
    };
    let wait = |game: &mut Game, seconds: f32| {
        for _ in 0..(seconds / TICK) as usize {
            *game = step(&level, &Tuning::default(), game, &[Input::default()], TICK).0;
            game.end_tick(&level);
        }
    };
    game.flying.push(grenade(Kind::Smoke, 1));
    wait(&mut game, 1.0);
    assert!(
        game.sight(&level.world, a, b).is_none(),
        "smoke should block the view"
    );
    game.flying.push(grenade(Kind::Blast, 2));
    wait(&mut game, 0.5);
    assert!(
        game.sight(&level.world, a, b).is_some(),
        "the blast opens a gap"
    );
    wait(&mut game, 3.0);
    assert!(game.sight(&level.world, a, b).is_none(), "the gap closes");
    wait(&mut game, SMOKE_SECONDS);
    assert!(game.sight(&level.world, a, b).is_some(), "smoke is gone");
    assert!(game.smokes.is_empty());
}

/// A lineup must work every time, whatever the frame timing.
#[test]
fn the_same_throw_always_lands_in_the_same_place() {
    let level = arena::yard();
    let aim = Aim {
        yaw: 0.7,
        pitch: 0.6,
    };
    let land = |at: f32, early: usize| {
        let mut game = Game::practice(&level);
        game.fighters[0].body = State::at(Vec3::new(500.0, 0.05, 300.0));
        let mut t = Input {
            aims: vec![(0.0, aim)],
            ..Input::default()
        };
        let press = |act| Press { at, aim, act };
        t.presses = vec![press(Act::Switch(Slot::Grenade(Kind::Smoke)))];
        for tick in 0..2000 {
            if tick == 100 + early {
                t.presses = vec![press(Act::Throw(1.0))];
            }
            game = step(&level, &Tuning::default(), &game, &[t.clone()], TICK).0;
            game.end_tick(&level);
            t.presses.clear();
            if let Some(smoke) = game.smokes.first() {
                let middle = smoke
                    .cloud
                    .cells
                    .iter()
                    .min_by(|a, b| a.1.total_cmp(b.1))
                    .unwrap();
                return (*middle.0, tick);
            }
        }
        panic!("the smoke never went off");
    };
    let (first, tick) = land(0.0, 0);
    println!(
        "landed at {} after {:.1} s",
        cell_center(first),
        (tick - 100) as f32 * TICK
    );
    for (at, early) in [(0.001, 0), (0.0035, 3), (0.0077, 11)] {
        assert_eq!(land(at, early).0, first);
    }
    // And the preview tells the truth.
    let mut game = Game::practice(&level);
    game.fighters[0].body = State::at(Vec3::new(500.0, 0.05, 300.0));
    let space = game.space(&level.world);
    let body = game.fighters[0].body;
    let path = Grenade::throw(space, Kind::Smoke, &body, aim, 1.0).preview(space);
    let end = *path.last().unwrap();
    assert!(cell_center(cell_at(end + Vec3::Y * 12.0)).distance(cell_center(first)) < 25.0);
}

#[test]
fn harder_throws_go_further() {
    let level = arena::practice();
    let body = State::at(Vec3::new(0.0, 0.05, 280.0));
    let space = Space::from(&level.world);
    let distance = |strength| {
        let aim = Aim {
            yaw: 0.0,
            pitch: 0.4,
        };
        let path = Grenade::throw(space, Kind::Smoke, &body, aim, strength).preview(space);
        path.last().unwrap().distance(body.pos)
    };
    let (soft, medium, full) = (distance(0.25), distance(0.6), distance(1.0));
    println!("soft {soft:.0}, medium {medium:.0}, full {full:.0} units");
    assert!(soft < 550.0 && soft < medium * 0.8 && medium < full * 0.8 && full > 1000.0);
}

#[test]
fn flashes_blind_those_who_look_and_blasts_hurt_those_nearby() {
    let level = arena::yard();
    let mut game = Game::deathmatch(&level, 3, 100.0);
    let floor = 0.05;
    // One looks at the bang, one looks away, one is behind a wall.
    game.fighters[0].body = State::at(Vec3::new(-500.0, floor, -160.0));
    game.fighters[0].aim = Aim {
        yaw: 0.0,
        pitch: 0.0,
    };
    game.fighters[1].body = State::at(Vec3::new(-440.0, floor, -160.0));
    game.fighters[1].aim = Aim {
        yaw: std::f32::consts::PI,
        pitch: 0.0,
    };
    game.fighters[2].body = State::at(Vec3::new(-700.0, floor, -260.0));
    let inputs = vec![Input::default(); 3];
    for (id, kind) in [(1, Kind::Flash), (2, Kind::Blast)] {
        game.flying.push(Grenade {
            kind,
            owner: 2,
            id,
            pos: Vec3::new(-480.0, 40.0, -260.0),
            vel: Vec3::ZERO,
            age: 9.0,
            resting: false,
            stuck: None,
        });
    }
    // Let spawn protection run out first.
    game.time = 5.0;
    game = step(&level, &Tuning::default(), &game, &inputs, TICK).0;
    game.end_tick(&level);
    let blind = |i: usize| (game.fighters[i].blind_until - game.time).max(0.0);
    println!(
        "blind for {:.1}, {:.1} and {:.1} s",
        blind(0),
        blind(1),
        blind(2)
    );
    assert!(blind(0) > 3.0 && blind(1) < 1.5 && blind(2) == 0.0);
    assert!(game.fighters[0].health < 70.0 && game.fighters[2].health == 100.0);
}

/// Throws a portal grenade and returns the game after it went off.
fn throw_portal(level: &sim::Level, from: Vec3, aim: Aim, strength: f32) -> Game {
    let tuning = Tuning::default();
    let mut game = Game::practice(level);
    game.fighters[0].body = State::at(from);
    game.fighters[0].slot = Slot::Grenade(Kind::Portal);
    let mut input = Input {
        aims: vec![(0.0, aim)],
        ..Input::default()
    };
    for tick in 0..128 * 8 {
        input.presses.clear();
        if tick == 64 {
            let act = Act::Throw(strength);
            input.presses.push(Press {
                at: 0.001,
                aim,
                act,
            });
        }
        game = step(level, &tuning, &game, &[input.clone()], TICK).0;
        game.end_tick(level);
        if tick > 64 && game.flying.is_empty() {
            return game;
        }
    }
    panic!("never went off");
}

fn level_of(world: World) -> sim::Level {
    sim::Level {
        world,
        ..arena::practice()
    }
}

fn looking(yaw: f32, pitch: f32) -> Aim {
    Aim {
        yaw: yaw.to_radians(),
        pitch: pitch.to_radians(),
    }
}

#[test]
fn portal_grenades_open_portals_out_of_sight() {
    // A wall 200 high, thrown over from behind it.
    let mut world = two_rooms();
    world.brushes[1] = cuboid([-800.0, 0.0, -16.0], [800.0, 200.0, 16.0]);
    let level = level_of(world);
    let from = Vec3::new(0.0, 0.1, 300.0);
    let game = throw_portal(&level, from, looking(0.0, 50.0), 0.55);
    let portal = game.portals[0][1].expect("orange is open");
    assert!(
        game.bangs
            .iter()
            .any(|b| b.kind == Kind::Portal && b.worked)
    );
    assert!(portal.center.z < -16.0, "landed at {}", portal.center);
    let eye = from + Vec3::Y * 64.0;
    let seen = Space::from(&level.world).sight(eye, portal.center + portal.normal * 4.0);
    assert!(seen.is_none(), "could have used the gun");
    assert!(game.portals[0][0].is_none());
}

#[test]
fn portal_grenades_bounce_before_they_stick() {
    // Point blank at the wall: too early to stick to it.
    let level = level_of(two_rooms());
    let game = throw_portal(&level, Vec3::new(0.0, 0.1, 100.0), looking(0.0, 0.0), 1.0);
    let portal = game.portals[0][1].expect("opened after the bounce");
    assert_eq!(portal.normal, Vec3::Y, "on the floor instead");
}

#[test]
fn portal_grenades_fizzle_where_nothing_fits() {
    // Only a pillar to stand on, too small for a portal, over nothing.
    let level = level_of(World {
        brushes: vec![cuboid([-24.0, -64.0, -24.0], [24.0, 0.0, 24.0])],
    });
    let game = throw_portal(&level, Vec3::new(0.0, 0.1, 0.0), looking(0.0, 89.0), 0.0);
    assert!(game.portals[0][1].is_none());
    assert!(
        game.bangs
            .iter()
            .any(|b| b.kind == Kind::Portal && !b.worked)
    );
}
