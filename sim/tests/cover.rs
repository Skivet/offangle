//! Shooting through wood.

use sim::game::{Input, Trigger, step};
use sim::gun::Gun;
use sim::rifle::{Aim, Weapon};
use sim::target::Target;
use sim::{Brush, Game, Hull, Level, Map, Shot, State, TICK, Tuning, Vec3, World};

const FLOOR: [f32; 6] = [-4000.0, -64.0, -4000.0, 4000.0, 0.0, 4000.0];

fn cuboid(b: [f32; 6]) -> Brush {
    Brush::cuboid(Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5]))
}

/// One bullet along the middle of a street at a dummy 400 units away, with
/// something in between.
fn fire(gun: Gun, height: f32, cover: Vec<Brush>) -> Shot {
    let mut brushes = vec![cuboid(FLOOR)];
    brushes.extend(cover);
    let level = Level {
        world: World {
            brushes,
            ..World::default()
        },
        ..Map::Practice.load()
    };
    let mut game = Game::practice(&level);
    game.targets = vec![Target::standing(Vec3::new(0.0, 0.0, -400.0))];
    let you = &mut game.fighters[0];
    you.body = State::at(Vec3::new(0.0, 0.05, 0.0));
    (you.main, you.pistol) = (Some(Weapon::new(gun)), Weapon::new(gun));
    let aim = Aim::towards(Vec3::new(0.0, height, -400.0) - you.body.eye());
    you.aim = aim;
    let tuning = Tuning {
        spread_still: 0.0,
        recoil_scale: 0.0,
        ..Tuning::default()
    };
    let mut input = Input::default();
    (input.movement.yaw, input.movement.pitch) = (aim.yaw, aim.pitch);
    for _ in 0..60 {
        game = step(&level, &tuning, &game, &[input.clone()], TICK).0;
    }
    input.trigger = Some(Trigger {
        from: 0.0,
        until: f32::INFINITY,
        click_aim: Some(aim),
    });
    let (_, mut shots) = step(&level, &tuning, &game, &[input], TICK);
    shots.remove(0)
}

fn plank(from: f32, thick: f32) -> Brush {
    cuboid([-50.0, 0.0, -from - thick, 50.0, 200.0, -from])
}

fn damage(shot: &Shot) -> f32 {
    shot.hit.map_or(0.0, |hit| hit.damage)
}

#[test]
fn wood_takes_a_share_of_the_damage() {
    for (gun, least, most) in [
        (Gun::Rifle, 0.55, 0.65),
        (Gun::Smg, 0.30, 0.42),
        (Gun::Marksman, 0.70, 0.80),
        (Gun::Pistol, 0.20, 0.35),
        (Gun::Heavy, 0.55, 0.65),
    ] {
        let open = damage(&fire(gun, 46.0, vec![]));
        let through = damage(&fire(gun, 46.0, vec![plank(200.0, 64.0).wooden()]));
        println!("{gun:?}: {open:.0}, through a crate {through:.0}");
        let share = through / open;
        assert!((least..most).contains(&share), "{gun:?}: {share}");
        // Two thin ones are as good as a thick one.
        let halves = vec![plank(100.0, 32.0).wooden(), plank(300.0, 32.0).wooden()];
        let split = damage(&fire(gun, 46.0, halves));
        assert!((split - through).abs() < 0.2, "{gun:?}: {split}");
        // What is behind someone doesn't protect them.
        let behind = damage(&fire(gun, 46.0, vec![plank(440.0, 64.0).wooden()]));
        assert_eq!(behind, open);
    }
}

#[test]
fn only_wood_lets_bullets_through() {
    for gun in Gun::ALL {
        let shot = fire(gun, 46.0, vec![plank(200.0, 4.0)]);
        assert!(shot.hit.is_none(), "{gun:?} went through steel");
        assert!((shot.to().z + 200.0).abs() < 0.2);
        // Too much wood stops it at the front.
        let shot = fire(gun, 46.0, vec![plank(100.0, 290.0).wooden()]);
        assert!(shot.hit.is_none(), "{gun:?}");
        assert!((shot.to().z + 100.0).abs() < 0.2, "{}", shot.to());
        assert_eq!(shot.normal, Vec3::Z);
    }
    let shot = fire(Gun::Shotgun, 46.0, vec![plank(200.0, 8.0).wooden()]);
    assert!(shot.hit.is_none(), "small pellets stay in the wood");
}

#[test]
fn a_rifle_shot_to_the_head_through_a_crate_does_not_kill() {
    let head = |cover| fire(Gun::Rifle, 65.0, cover);
    let kills = |shot: &Shot| shot.hit.is_some_and(|hit| hit.killed);
    assert!(kills(&head(vec![])));
    assert!(!kills(&head(vec![plank(200.0, 64.0).wooden()])));
}

#[test]
fn wood_is_solid_for_everything_else() {
    let world = World {
        brushes: vec![plank(100.0, 32.0).wooden()],
        ..World::default()
    };
    let (a, b) = (Vec3::Y * 40.0, Vec3::new(0.0, 40.0, -300.0));
    assert!(!world.is_clear(a, b));
    let hull = Hull {
        mins: Vec3::splat(-2.0),
        maxs: Vec3::splat(2.0),
    };
    assert!(world.trace(a, b, hull).hit());
    let [part] = world.wood_between(a, b)[..] else {
        panic!()
    };
    assert!((part.enter - 100.0).abs() < 0.01 && (part.leave - 132.0).abs() < 0.01);
    assert_eq!((part.front, part.back), (Vec3::Z, Vec3::NEG_Z));
}

/// The rule people can rely on: only what you can look over is wooden.
#[test]
fn only_low_crates_are_wooden() {
    for map in [Map::Yard, Map::Depot, Map::Viaduct, Map::Cistern] {
        let level = map.load();
        let wooden = level.world.brushes.iter().filter(|b| b.wooden);
        let mut count = 0;
        for brush in wooden {
            let (low, high) = brush.bounds();
            assert!(high.y - low.y <= 80.0, "{map:?}: {low} to {high}");
            count += 1;
        }
        println!("{map:?}: {count} wooden crates");
        assert!(count >= 5, "{map:?}");
    }
}
