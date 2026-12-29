//! Standing on a teammate to get where nobody gets alone.

use sim::game::{Input as Play, step};
use sim::movement::step_over;
use sim::{Brush, Game, Input, Level, Map, State, TICK, Tuning, Vec3, World};

const IDLE: Input = Input {
    forward: 0.0,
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

fn floor() -> World {
    let brush = Brush::cuboid(
        Vec3::new(-900.0, -64.0, -900.0),
        Vec3::new(900.0, 0.0, 900.0),
    );
    World {
        brushes: vec![brush],
        ..World::default()
    }
}

fn settle(world: &World, heads: &[Vec3], mut s: State, input: Input, ticks: usize) -> State {
    for _ in 0..ticks {
        s = step_over(world, heads, &Tuning::default(), &s, &input, TICK);
    }
    s
}

/// Runs and climbs towards something, starting on this spot. Returns the
/// highest place where they had ground under their feet.
fn climb(world: &World, heads: &[Vec3], from: Vec3, to: Vec3) -> f32 {
    let mut s = settle(world, heads, State::at(from), IDLE, 40);
    let mut highest = s.pos.y;
    for tick in 0..200 {
        let way = (to - s.pos).with_y(0.0).normalize_or_zero();
        let input = Input {
            forward: 1.0,
            yaw: (-way.x).atan2(-way.z),
            jump_pressed: tick == 0,
            jump_held: true,
            ..IDLE
        };
        s = step_over(world, heads, &Tuning::default(), &s, &input, TICK);
        if s.on_ground {
            highest = highest.max(s.pos.y);
        }
    }
    highest
}

#[test]
fn heads_hold_from_above_only() {
    let world = floor();
    let head = [Vec3::new(0.0, 72.0, 0.0)];
    let above = settle(
        &world,
        &head,
        State::at(Vec3::new(10.0, 90.0, 0.0)),
        IDLE,
        60,
    );
    assert!(above.on_ground && above.on_head);
    assert!((above.pos.y - 72.0).abs() < 0.1, "{above:?}");
    // Walking through them is still possible, and so is jumping.
    let start = State::at(Vec3::new(0.0, 0.05, 80.0));
    let ahead = Input {
        forward: 1.0,
        ..IDLE
    };
    let walked = settle(&world, &head, start, ahead, 128);
    assert!(walked.pos.z < -60.0 && walked.pos.y < 1.0, "{walked:?}");
    let hop = Input {
        jump_pressed: true,
        ..IDLE
    };
    let under = settle(&world, &head, State::at(Vec3::Y * 0.05), hop, 100);
    assert!(under.pos.y < 60.0 && !under.on_head, "{under:?}");
}

/// Two teammates in a real game, one above the other.
fn pair() -> (Level, Game) {
    let level = Map::Depot.load();
    let mut game = Game::bomb_rounds(&level, 2, 7, false);
    let spot = Vec3::new(100.0, 0.05, 500.0);
    let mates: Vec<usize> = (0..4)
        .filter(|&i| game.fighters[i].team == Some(0))
        .collect();
    assert_eq!(mates, [0, 1]);
    for _ in 0..(20.0 / TICK) as usize {
        game = step(
            &level,
            &Tuning::default(),
            &game,
            &vec![Play::default(); 4],
            TICK,
        )
        .0;
        game.end_tick(&level);
        if game.rounds.as_ref().unwrap().phase == sim::rounds::Phase::Live {
            break;
        }
    }
    game.fighters[0].body = State::at(spot);
    game.fighters[1].body = State::at(spot + Vec3::Y * 80.0);
    (level, game)
}

fn play(level: &Level, game: &mut Game, below: Input, ticks: usize) {
    let mut inputs = vec![Play::default(); 4];
    inputs[0].movement = below;
    for _ in 0..ticks {
        *game = step(level, &Tuning::default(), game, &inputs, TICK).0;
    }
}

#[test]
fn ducking_and_getting_up_carries_the_one_above() {
    let (level, mut game) = pair();
    play(&level, &mut game, IDLE, 60);
    let height = |game: &Game| game.fighters[1].body.pos.y;
    assert!((height(&game) - 72.0).abs() < 0.2, "{}", height(&game));
    assert!(game.carries_someone(0) && !game.carries_someone(1));
    let duck = Input { duck: true, ..IDLE };
    play(&level, &mut game, duck, 60);
    assert!((height(&game) - 54.0).abs() < 0.2, "{}", height(&game));
    assert!(game.fighters[1].body.on_head);
    play(&level, &mut game, IDLE, 60);
    assert!((height(&game) - 72.0).abs() < 0.2, "{}", height(&game));
}

#[test]
fn whoever_runs_or_dies_drops_the_one_above() {
    let run = Input {
        forward: 1.0,
        ..IDLE
    };
    let (level, mut game) = pair();
    play(&level, &mut game, IDLE, 60);
    play(&level, &mut game, run, 80);
    assert!(game.fighters[1].body.pos.y < 1.0);

    let (level, mut game) = pair();
    play(&level, &mut game, IDLE, 60);
    game.fighters[0].health = 0.0;
    play(&level, &mut game, IDLE, 80);
    assert!(game.fighters[1].body.pos.y < 1.0);
}

#[test]
fn enemies_and_towers_do_not_hold() {
    let (level, mut game) = pair();
    game.fighters[1].team = Some(1);
    play(&level, &mut game, IDLE, 80);
    assert!(game.fighters[1].body.pos.y < 1.0);

    let (level, mut game) = pair();
    play(&level, &mut game, IDLE, 60);
    let on_top = game.fighters[1].body;
    assert!(on_top.on_head && on_top.shoulders().is_none());
}

#[test]
fn boost_spots_need_two() {
    let spots = [
        // Mid, from the attackers' side and from the other.
        (Map::Depot, [280.0, 0.0, 256.0], [280.0, 150.0, 216.0]),
        (Map::Depot, [292.0, 0.0, 180.0], [292.0, 150.0, 216.0]),
        // Defenders' side of A, and the block at B.
        (Map::Depot, [1290.0, 0.0, -850.0], [1290.0, 128.0, -920.0]),
        (Map::Depot, [-1350.0, 0.0, -700.0], [-1430.0, 112.0, -700.0]),
        // From the plaza straight onto the terrace of A, and two crates.
        (Map::Viaduct, [616.0, 0.0, -420.0], [700.0, 128.0, -420.0]),
        (Map::Viaduct, [-448.0, 0.0, -110.0], [-448.0, 104.0, -168.0]),
        (Map::Viaduct, [380.0, 0.0, -750.0], [380.0, 104.0, -820.0]),
        // Onto the platform in the range.
        (Map::Practice, [676.0, 0.0, 410.0], [760.0, 128.0, 410.0]),
    ];
    for (map, below, to) in spots {
        let world = map.load().world;
        let (below, to) = (Vec3::from(below), Vec3::from(to));
        let head = [below + Vec3::Y * 72.0];
        let alone = climb(&world, &[], below + Vec3::Y * 0.05, to);
        let boosted = climb(&world, &head, head[0] + Vec3::Y * 0.1, to);
        println!("win {map:?} {to}: alone {alone:.0}, boosted {boosted:.0}");
        assert!(alone < to.y - 1.0, "{map:?} {to} works alone: {alone}");
        assert!(boosted > to.y - 1.0, "{map:?} {to}: only {boosted}");
    }
}

#[test]
fn nobody_gets_over_the_outer_walls() {
    // A boost adds 156 to whatever they stand on.
    for (map, edge) in [
        (Map::Yard, 1024.0f32),
        (Map::Depot, 1536.0),
        (Map::Viaduct, 1536.0),
        (Map::Cistern, 1536.0),
    ] {
        let world = map.load().world;
        let (mut inside, mut outside) = (0.0f32, f32::INFINITY);
        for (a, b) in world.brushes.iter().map(|b| b.bounds()) {
            let end = if edge > 1100.0 { 1408.0 } else { edge };
            if a.x < -edge || b.x > edge || a.z < -end || b.z > end {
                // The ground reaches out there, too.
                outside = outside.min(if b.y > 1.0 { b.y } else { f32::INFINITY });
            } else {
                inside = inside.max(b.y);
            }
        }
        println!("win {map:?}: inside {inside}, outside {outside}");
        assert!(inside + 156.0 < outside, "{map:?}: {inside} and {outside}");
    }
}
