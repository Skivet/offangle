use sim::arena::{Level, Spawn};
use sim::body::Part;
use sim::game::{Input, Trigger, step};
use sim::movement;
use sim::rifle::{Aim, MAGAZINE, pattern};
use sim::target::Target;
use sim::{Brush, Game, Shot, TICK, Tuning, Vec3, World};

const HELD: Option<Trigger> = Some(Trigger {
    from: 0.0,
    until: f32::INFINITY,
    click_aim: None,
});

fn world(extra: Vec<Brush>) -> Level {
    let mut brushes = vec![Brush::cuboid(
        [-9e3, -64.0, -9e3].into(),
        [9e3, 0.0, 9e3].into(),
    )];
    brushes.extend(extra);
    Level {
        world: World { brushes },
        spawns: vec![Spawn {
            pos: Vec3::Y,
            yaw: 0.0,
        }],
        targets: Vec::new(),
        half_size: 1000.0,
        objective: None,
    }
}

fn input(trigger: Option<Trigger>, aim: Aim) -> Input {
    Input {
        trigger,
        aims: vec![(0.0, aim)],
        ..Input::default()
    }
}

/// Runs for some seconds and returns the shots with the tick they fell in.
fn run(w: &Level, t: &Tuning, game: &mut Game, input: &Input, seconds: f32) -> Vec<Shot> {
    let mut all = Vec::new();
    for _ in 0..(seconds / TICK).round() as usize {
        let (next, shots) = step(w, t, game, std::slice::from_ref(input), TICK);
        *game = next;
        all.extend(shots);
    }
    all
}

/// A settled player at the origin facing -Z, and the aim that hits `at`.
fn facing(w: &Level, targets: Vec<Target>, at: Vec3) -> (Game, Aim) {
    let level = Level {
        targets,
        ..w.clone()
    };
    let mut game = Game::practice(&level);
    run(w, &Tuning::default(), &mut game, &Input::default(), 0.25);
    let to = (at - game.fighters[0].body.eye()).normalize();
    (
        game,
        Aim {
            yaw: (-to.x).atan2(-to.z),
            pitch: to.y.asin(),
        },
    )
}

fn no_spread() -> Tuning {
    Tuning {
        spread_still: 0.0,
        spread_moving: 0.0,
        spread_air: 0.0,
        spread_per_shot: 0.0,
        ..Tuning::default()
    }
}

/// Degrees right and up between the aim and where a bullet went.
fn deviation(shot: &Shot) -> (f32, f32) {
    let dir = (shot.to() - shot.from()).normalize();
    let yaw = (-dir.x).atan2(-dir.z);
    (
        (shot.aim.yaw - yaw).to_degrees(),
        (dir.y.asin() - shot.aim.pitch).to_degrees(),
    )
}

#[test]
fn a_magazine_lasts_three_seconds_and_then_reloads() {
    let w = world(vec![]);
    let (mut game, aim) = facing(&w, vec![], Vec3::new(0.0, 64.0, -100.0));
    let t = Tuning::default();
    // Shots at 0.0, 0.1, ... 2.9 s.
    assert_eq!(
        run(&w, &t, &mut game, &input(HELD, aim), 2.85).len(),
        MAGAZINE as usize - 1
    );
    assert_eq!(run(&w, &t, &mut game, &input(HELD, aim), 0.2).len(), 1);
    assert_eq!(run(&w, &t, &mut game, &input(HELD, aim), 2.2).len(), 0);
    assert!(!run(&w, &t, &mut game, &input(HELD, aim), 0.5).is_empty());
}

#[test]
fn a_spray_follows_the_pattern_and_then_settles() {
    let w = world(vec![]);
    let t = no_spread();
    let (mut game, aim) = facing(&w, vec![], Vec3::new(0.0, 64.0, -100.0));
    let spray = run(&w, &t, &mut game, &input(HELD, aim), 2.95);
    for (i, shot) in spray.iter().enumerate() {
        let (right, up) = deviation(shot);
        let expected = pattern(i as f32);
        assert!(
            (right - expected.x).abs() < 0.12,
            "shot {i}: right {right}, not {}",
            expected.x
        );
        assert!(
            (up - expected.y).abs() < 0.12,
            "shot {i}: up {up}, not {}",
            expected.y
        );
    }
    run(&w, &t, &mut game, &input(None, aim), 0.6);
    assert!(
        game.fighters[0].rifle.punch.length() < 0.3,
        "{}",
        game.fighters[0].rifle.punch
    );
}

#[test]
fn accuracy_depends_on_standing_still() {
    let (w, t) = (world(vec![]), Tuning::default());
    let (mut game, _) = facing(&w, vec![], Vec3::NEG_Z);
    let spread = |game: &Game| game.fighters[0].rifle.spread(&t, &game.fighters[0].body);
    assert!(spread(&game) <= 0.15);

    let go = |forward| Input {
        movement: movement::Input {
            forward,
            ..Default::default()
        },
        ..Input::default()
    };
    run(&w, &t, &mut game, &go(1.0), 1.0);
    let running = spread(&game);
    assert!(running > 5.0, "{running}");

    let mut ms = 0.0;
    while spread(&game) > 0.2 {
        run(&w, &t, &mut game, &go(-1.0), TICK);
        ms += TICK * 1000.0;
        assert!(ms < 200.0);
    }
    println!("rifle accurate {ms:.0} ms after counter-strafing; running spread {running:.1} deg");
}

#[test]
fn one_headshot_or_three_chest_shots_kill() {
    let (w, t) = (
        world(vec![]),
        Tuning {
            recoil_scale: 0.0,
            ..no_spread()
        },
    );
    for (height, part, needed) in [(65.0, Part::Head, 1), (52.0, Part::Chest, 3)] {
        let target = Target::standing(Vec3::new(30.0, 0.0, -800.0));
        let (mut game, aim) = facing(&w, vec![target], Vec3::new(30.0, height, -800.0));
        let shots = run(
            &w,
            &t,
            &mut game,
            &input(HELD, aim),
            0.05 + 0.1 * (needed - 1) as f32,
        );
        assert_eq!(shots.len(), needed);
        for (i, shot) in shots.iter().enumerate() {
            let hit = shot.hit.expect("shot lands");
            assert_eq!(hit.part, part);
            assert_eq!(hit.killed, i + 1 == needed);
        }
        assert!(!game.targets[0].is_up());
        run(&w, &t, &mut game, &input(None, aim), 2.0);
        assert!(game.targets[0].is_up(), "gets back up");
    }
}

#[test]
fn walls_stop_bullets() {
    let wall = Brush::cuboid([-99.0, 0.0, -420.0].into(), [99.0, 200.0, -400.0].into());
    let (w, t) = (world(vec![wall]), no_spread());
    let target = Target::standing(Vec3::new(0.0, 0.0, -800.0));
    let (mut game, aim) = facing(&w, vec![target], Vec3::new(0.0, 65.0, -800.0));
    let shots = run(&w, &t, &mut game, &input(HELD, aim), 0.05);
    assert!(shots[0].hit.is_none());
    assert_eq!(shots[0].normal, Vec3::Z);
    assert!((shots[0].to().z + 400.0).abs() < 0.1);
}

#[test]
fn strafing_targets_stay_on_their_track() {
    let target = Target::strafing(Vec3::ZERO, 300.0, 215.0);
    let mut last = target.pos(0.0).x;
    for i in 1..5000 {
        let x = target.pos(i as f64 * 0.01).x;
        assert!(x.abs() <= 300.0 && (x - last).abs() <= 2.16);
        last = x;
    }
}
