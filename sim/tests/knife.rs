use sim::arena::{Level, Spawn};
use sim::game::{Act, Cut, Input, Press, Slot, Trigger, step};
use sim::movement;
use sim::rifle::Aim;
use sim::{Brush, Game, State, TICK, Tuning, Vec3, World};

fn level() -> Level {
    let floor = Brush::cuboid([-9e3, -64.0, -9e3].into(), [9e3, 0.0, 9e3].into());
    let spawn = |x| Spawn {
        pos: Vec3::new(x, 0.1, 0.0),
        yaw: 0.0,
    };
    Level {
        world: World {
            brushes: vec![floor],
            ..World::default()
        },
        spawns: vec![spawn(0.0), spawn(3000.0)],
        targets: Vec::new(),
        half_size: 1000.0,
        objective: None,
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

fn run(level: &Level, game: &mut Game, first: &Input, then: &Input, seconds: f32) {
    let wait = Input::default();
    for i in 0..(seconds / TICK).round() as usize {
        let mine = if i == 0 { first } else { then };
        let inputs = [mine.clone(), wait.clone()];
        *game = step(level, &Tuning::default(), game, &inputs, TICK).0;
        game.end_tick(level);
    }
}

/// You at the origin facing -Z, knife out, and someone `distance` ahead who
/// looks away from you by `yaw` degrees plus a half turn.
fn meet(level: &Level, distance: f32, yaw: f32) -> Game {
    let mut game = Game::deathmatch(level, 2, 1e9);
    let wait = Input::default();
    run(
        level,
        &mut game,
        &press(Act::Switch(Slot::Knife)),
        &wait,
        2.0,
    );
    game.fighters[0].body = State::at(Vec3::new(0.0, 0.1, 0.0));
    game.fighters[1].body = State::at(Vec3::new(0.0, 0.1, -distance));
    for fighter in &mut game.fighters {
        fighter.aim = Aim::default();
    }
    game.fighters[1].aim.yaw = yaw.to_radians();
    game
}

fn health_after(distance: f32, yaw: f32, cut: Cut, times: usize) -> f32 {
    let level = level();
    let mut game = meet(&level, distance, yaw);
    for _ in 0..times {
        run(
            &level,
            &mut game,
            &press(Act::Swing(cut)),
            &Input::default(),
            0.1,
        );
    }
    game.fighters[1].health
}

#[test]
fn a_knife_kills_from_behind_and_hurts_from_the_front() {
    for (yaw, cut, health) in [
        (180.0, Cut::Slash, 60.0),
        (180.0, Cut::Stab, 35.0),
        (90.0, Cut::Stab, 35.0),
        (0.0, Cut::Slash, 10.0),
        (0.0, Cut::Stab, 0.0),
        (40.0, Cut::Stab, 0.0),
    ] {
        assert_eq!(health_after(50.0, yaw, cut, 1), health, "{yaw} {cut:?}");
    }
    assert_eq!(
        health_after(100.0, 0.0, Cut::Stab, 1),
        100.0,
        "out of reach"
    );
    assert_eq!(
        health_after(50.0, 180.0, Cut::Slash, 4),
        60.0,
        "not that fast"
    );
}

#[test]
fn a_knife_needs_to_be_in_hand() {
    let level = level();
    let mut game = meet(&level, 50.0, 0.0);
    run(
        &level,
        &mut game,
        &press(Act::Switch(Slot::Main)),
        &Input::default(),
        1.0,
    );
    run(
        &level,
        &mut game,
        &press(Act::Swing(Cut::Stab)),
        &Input::default(),
        0.1,
    );
    assert_eq!(game.fighters[1].health, 100.0);
    // And a knife doesn't shoot.
    let mut game = meet(&level, 50.0, 0.0);
    let held = Input {
        trigger: Some(Trigger {
            from: 0.0,
            until: f32::INFINITY,
            click_aim: None,
        }),
        ..Input::default()
    };
    run(&level, &mut game, &held, &held, 1.0);
    assert_eq!(game.fighters[0].shots_fired, 0);
}

#[test]
fn what_you_carry_decides_how_fast_you_are() {
    let level = level();
    for (slot, speed) in [
        (Slot::Main, 215.0),
        (Slot::Knife, 250.0),
        (Slot::Pistol, 240.0),
        (Slot::PortalGun, 220.0),
    ] {
        let mut game = meet(&level, 3000.0, 0.0);
        let forward = Input {
            movement: movement::Input {
                forward: 1.0,
                // Whatever a player claims, the game decides.
                pace: 9.0,
                ..Default::default()
            },
            ..Input::default()
        };
        let switch = Input {
            presses: press(Act::Switch(slot)).presses,
            ..forward.clone()
        };
        run(&level, &mut game, &switch, &forward, 1.0);
        let reached = game.fighters[0].body.speed();
        assert!((reached - speed).abs() < 1.0, "{slot:?}: {reached}");
    }
}
