use sim::arena::{Level, Spawn};
use sim::body::Part;
use sim::game::{Act, Input, Press, Slot, Trigger, step};
use sim::gun::Gun;
use sim::movement;
use sim::rifle::{Aim, climb};
use sim::shop::Item;
use sim::target::Target;
use sim::{Brush, Game, Shot, TICK, Tuning, Vec3, World};

const MAGAZINE: u32 = 30;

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
        world: World {
            brushes,
            ..World::default()
        },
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
fn a_spray_climbs_the_same_way_and_drifts_sideways() {
    let w = world(vec![]);
    let t = no_spread();
    let (mut game, aim) = facing(&w, vec![], Vec3::new(0.0, 64.0, -100.0));
    let mut sprays = Vec::new();
    for _ in 0..8 {
        let spray = run(&w, &t, &mut game, &input(HELD, aim), 2.95);
        assert_eq!(spray.len(), MAGAZINE as usize);
        for (i, shot) in spray.iter().enumerate() {
            let (right, up) = deviation(shot);
            let expected = climb(i as f32);
            assert!(
                (up - expected).abs() < 0.15,
                "shot {i}: {up}, not {expected}"
            );
            let most = if i < 3 { 0.4 } else { 4.0 };
            assert!(right.abs() < most, "shot {i}: {right} to the side");
        }
        sprays.push(deviation(&spray[20]).0);
        run(&w, &t, &mut game, &input(None, aim), 3.0);
        assert!(game.fighters[0].punch().length() < 0.1);
        game.fighters[0].main.as_mut().unwrap().ammo = MAGAZINE;
    }
    let mean = sprays.iter().sum::<f32>() / 8.0;
    let varies = sprays.iter().map(|x| (x - mean).abs()).sum::<f32>() / 8.0;
    assert!(varies > 0.2, "not the same every time: {sprays:?}");
}

/// Shots per kill-sized circle: tapping has to beat spraying from afar.
#[test]
fn tapping_beats_spraying_at_a_distance() {
    let w = world(vec![]);
    let t = Tuning::default();
    // The largest typical miss of 12 bullets, in degrees, without any pulling
    // down, and with a player who pulls down perfectly.
    let measure = |pause: Option<f32>| {
        let (mut game, aim) = facing(&w, vec![], Vec3::new(0.0, 64.0, -100.0));
        let (mut raw, mut held, mut count) = (0.0, 0.0, 0.0);
        for _ in 0..40 {
            for i in 0..12 {
                let punch = game.fighters[0].punch();
                let shots = run(&w, &t, &mut game, &input(HELD, aim), TICK);
                let shots = if shots.is_empty() {
                    run(&w, &t, &mut game, &input(HELD, aim), TICK)
                } else {
                    shots
                };
                let (right, up) = deviation(&shots[0]);
                raw += right.hypot(up);
                let climbed = if pause.is_none() {
                    climb(i as f32)
                } else {
                    punch.y
                };
                held += right.hypot(up - climbed);
                count += 1.0;
                run(
                    &w,
                    &t,
                    &mut game,
                    &input(None, aim),
                    pause.unwrap_or(0.1) - TICK,
                );
            }
            run(&w, &t, &mut game, &input(None, aim), 3.0);
            game.fighters[0].main.as_mut().unwrap().ammo = MAGAZINE;
        }
        (raw / count, held / count)
    };
    let (spray, tap, slow) = (measure(None), measure(Some(0.25)), measure(Some(0.4)));
    println!(
        "average miss in degrees, as is and pulled down: spray {spray:.2?}, 4 taps a second {tap:.2?}, 2.5 taps {slow:.2?}"
    );
    assert!(tap.0 < 0.8 && tap.1 < spray.1 * 0.5);
    assert!(slow.0 < 0.25);
}

#[test]
fn sights_steady_the_gun_but_cost_speed() {
    let w = world(vec![]);
    let t = Tuning::default();
    let (mut game, _) = facing(&w, vec![], Vec3::NEG_Z);
    let go = |forward, aim, sprint| Input {
        movement: movement::Input {
            forward,
            aim,
            sprint,
            ..Default::default()
        },
        ..Input::default()
    };
    let state = |game: &Game| {
        let f = &game.fighters[0];
        (
            f.body.speed(),
            f.gun().unwrap().spread(&t, &f.body),
            f.body.sights,
        )
    };
    let hip = state(&game).1;
    run(&w, &t, &mut game, &go(0.0, true, false), 0.2);
    let (_, still, sights) = state(&game);
    assert_eq!(sights, 1.0);
    assert!(still < hip * 0.5, "{still}");

    run(&w, &t, &mut game, &go(1.0, true, true), 1.0);
    let (slow, creeping, _) = state(&game);
    assert!((slow - 107.5).abs() < 1.0, "{slow}");
    run(&w, &t, &mut game, &go(1.0, false, false), 1.0);
    let (normal, running, _) = state(&game);
    assert!((normal - 215.0).abs() < 1.0, "{normal}");
    run(&w, &t, &mut game, &go(1.0, false, true), 1.0);
    let (fast, ..) = state(&game);
    assert!((fast - 279.5).abs() < 1.0, "{fast}");
    println!(
        "spread: {hip:.2} still, {still:.2} with sights, {creeping:.2} moving with sights, {running:.2} running"
    );
    assert!(creeping < 1.5 && running > 8.0);

    // Raising the sights at full speed doesn't make running shots accurate.
    run(&w, &t, &mut game, &go(1.0, false, false), 1.0);
    run(&w, &t, &mut game, &go(1.0, true, false), 0.05);
    assert!(state(&game).1 > 5.0, "{}", state(&game).1);
    // Shooting ends a sprint; reloading and other things in hand lower the gun.
    run(&w, &t, &mut game, &go(1.0, false, true), 1.0);
    let shooting = Input {
        trigger: HELD,
        ..go(1.0, true, true)
    };
    run(&w, &t, &mut game, &shooting, 0.5);
    assert!(state(&game).0 < 110.0);
    run(
        &w,
        &t,
        &mut game,
        &Input {
            reload: true,
            ..go(0.0, true, false)
        },
        0.3,
    );
    assert_eq!(state(&game).2, 0.0);
}

#[test]
fn accuracy_depends_on_standing_still() {
    let (w, t) = (world(vec![]), Tuning::default());
    let (mut game, _) = facing(&w, vec![], Vec3::NEG_Z);
    let spread = |game: &Game| {
        game.fighters[0]
            .gun()
            .unwrap()
            .spread(&t, &game.fighters[0].body)
    };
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

fn press(act: Act) -> Input {
    Input {
        presses: vec![Press {
            at: 0.0,
            aim: Aim::default(),
            act,
        }],
        ..Input::default()
    }
}

/// Someone who just took this gun in hand.
fn armed_with(w: &Level, gun: Gun, targets: Vec<Target>, at: Vec3) -> (Game, Aim) {
    let (mut game, aim) = facing(w, targets, at);
    let act = match gun {
        Gun::Pistol => Act::Switch(Slot::Pistol),
        _ => Act::Shop(Item::Gun(gun)),
    };
    run(w, &Tuning::default(), &mut game, &press(act), TICK);
    if gun.is_sidearm() {
        run(
            w,
            &Tuning::default(),
            &mut game,
            &press(Act::Switch(Slot::Pistol)),
            TICK,
        );
    }
    run(w, &Tuning::default(), &mut game, &Input::default(), 0.5);
    assert_eq!(game.fighters[0].gun().unwrap().gun, gun);
    (game, aim)
}

/// One click that lasts a few ticks.
fn click(w: &Level, t: &Tuning, game: &mut Game, aim: Aim, seconds: f32) -> Vec<Shot> {
    let clicked = Some(Trigger {
        click_aim: Some(aim),
        ..HELD.unwrap()
    });
    let mut shots = run(w, t, game, &input(clicked, aim), TICK);
    shots.extend(run(w, t, game, &input(HELD, aim), seconds - TICK));
    run(w, t, game, &input(None, aim), TICK);
    shots
}

#[test]
fn some_guns_fire_once_per_click() {
    let w = world(vec![]);
    let t = Tuning::default();
    for (gun, held, clicks) in [
        (Gun::Rifle, 10, None),
        (Gun::Smg, 14, None),
        (Gun::Pistol, 1, Some(6)),
        (Gun::Marksman, 1, Some(3)),
        (Gun::Heavy, 1, Some(3)),
    ] {
        let (mut game, aim) = armed_with(&w, gun, vec![], Vec3::new(0.0, 64.0, -100.0));
        assert_eq!(click(&w, &t, &mut game, aim, 0.99).len(), held, "{gun:?}");
        run(&w, &t, &mut game, &input(None, aim), 0.5);
        if let Some(clicks) = clicks {
            // Holding on a little too early still counts, once.
            let shots: usize = (0..7)
                .map(|_| click(&w, &t, &mut game, aim, 0.15).len())
                .sum();
            assert!(shots.abs_diff(clicks) <= 1, "{gun:?}: {shots}");
        }
    }
}

#[test]
fn guns_differ_in_what_they_do_to_people() {
    let w = world(vec![]);
    let t = Tuning {
        recoil_scale: 0.0,
        ..no_spread()
    };
    for (gun, distance, height, needed) in [
        (Gun::Marksman, 3000.0, 52.0, 2),
        (Gun::Marksman, 3000.0, 65.0, 1),
        (Gun::Rifle, 3000.0, 52.0, 4),
        (Gun::Smg, 300.0, 52.0, 5),
        (Gun::Smg, 2000.0, 52.0, 8),
        (Gun::Pistol, 300.0, 52.0, 4),
        (Gun::Pistol, 300.0, 65.0, 1),
        (Gun::Heavy, 800.0, 52.0, 2),
        (Gun::Heavy, 3000.0, 65.0, 1),
        (Gun::Sniper, 3000.0, 52.0, 1),
        (Gun::Sniper, 300.0, 20.0, 2),
    ] {
        let target = Target::standing(Vec3::new(30.0, 0.0, -distance));
        let at = Vec3::new(30.0, height, -distance);
        let (mut game, aim) = armed_with(&w, gun, vec![target], at);
        let mut shots = 0;
        while game.targets[0].is_up() && shots < 20 {
            let new = click(&w, &t, &mut game, aim, TICK * 2.0);
            shots += new.iter().filter(|s| !s.goes_on()).count();
            run(&w, &t, &mut game, &input(None, aim), 0.03);
        }
        assert_eq!(shots, needed, "{gun:?} at {distance}");
    }
}

#[test]
fn the_marksman_rifle_needs_its_scope() {
    let w = world(vec![]);
    let t = Tuning::default();
    let (mut game, aim) = armed_with(&w, Gun::Marksman, vec![], Vec3::NEG_Z * 100.0);
    let spread = |game: &Game| {
        let you = &game.fighters[0];
        you.gun().unwrap().spread(&t, &you.body)
    };
    assert!(spread(&game) > 1.5, "{}", spread(&game));
    let mut scoped = input(None, aim);
    scoped.movement.aim = true;
    run(&w, &t, &mut game, &scoped, 0.4);
    assert!(spread(&game) < 0.1, "{}", spread(&game));
}

/// Damage of one shotgun shot at the middle of a body.
fn blast(w: &Level, distance: f32, turn: usize) -> f32 {
    let target = Target::standing(Vec3::new(30.0, 0.0, -distance));
    let at = Vec3::new(30.0, 48.0, -distance);
    let (mut game, aim) = armed_with(w, Gun::Shotgun, vec![target], at);
    // The pattern turns with every shot.
    for _ in 0..turn {
        let up = Aim { pitch: 1.2, ..aim };
        click(w, &Tuning::default(), &mut game, up, 0.1);
        run(w, &Tuning::default(), &mut game, &input(None, up), 1.5);
    }
    let ammo = game.fighters[0].gun().unwrap().ammo;
    let shots = click(w, &Tuning::default(), &mut game, aim, 0.1);
    assert_eq!(shots.len(), 8);
    assert!(shots.iter().all(|s| s.number == shots[0].number));
    assert_eq!(game.fighters[0].gun().unwrap().ammo, ammo - 1);
    shots.iter().filter_map(|s| s.hit).map(|h| h.damage).sum()
}

#[test]
fn the_shotgun_owns_a_room_but_not_a_street() {
    let w = world(vec![]);
    for (distance, least, most) in [
        (60.0, 100.0, 200.0),
        (180.0, 100.0, 160.0),
        (400.0, 50.0, 99.0),
        (900.0, 0.0, 35.0),
        (2000.0, 0.0, 12.0),
    ] {
        for turn in 0..5 {
            let damage = blast(&w, distance, turn);
            println!("{distance}: {damage:.0}");
            assert!((least..=most).contains(&damage), "{damage} at {distance}");
        }
    }
}

#[test]
fn one_blast_kills_only_once() {
    let w = world(vec![]);
    let target = Target::standing(Vec3::new(30.0, 0.0, -60.0));
    let at = Vec3::new(30.0, 48.0, -60.0);
    let (mut game, aim) = armed_with(&w, Gun::Shotgun, vec![target], at);
    let shots = click(&w, &Tuning::default(), &mut game, aim, 0.1);
    let kills = shots.iter().filter(|s| s.hit.is_some_and(|h| h.killed));
    assert_eq!(kills.count(), 1);
    // Those that came later fly on.
    assert!(shots.last().unwrap().hit.is_none());
}

#[test]
fn the_heavy_sniper_goes_through_people() {
    let w = world(vec![]);
    let t = Tuning {
        recoil_scale: 0.0,
        ..no_spread()
    };
    let line = || {
        let place = |i: i32| {
            let away = 1.0 + 0.3 * i as f32;
            Target::standing(Vec3::new(30.0 * away, 0.0, -200.0 * away))
        };
        (0..3).map(place).collect::<Vec<_>>()
    };
    let at = Vec3::new(30.0, 52.0, -200.0);
    let hits = |gun: Gun| {
        let (mut game, aim) = armed_with(&w, gun, line(), at);
        click(&w, &t, &mut game, aim, TICK * 2.0)
    };
    assert_eq!(hits(Gun::Marksman).len(), 1);
    let shots = hits(Gun::Sniper);
    let damage: Vec<f32> = shots
        .iter()
        .filter_map(|s| s.hit)
        .map(|h| h.damage)
        .collect();
    println!("through people: {damage:?}");
    assert_eq!((shots.len(), damage.len()), (4, 3));
    assert!(damage[0] >= 100.0 && damage[1] < 100.0 && damage[2] < damage[1]);
    // The pieces of its way follow each other, up to the wall.
    for pair in shots.windows(2) {
        assert_eq!(pair[0].to(), pair[1].from());
        assert_eq!(pair[0].number, pair[1].number);
        assert!(pair[1].goes_on() && !shots[0].goes_on());
    }
}
