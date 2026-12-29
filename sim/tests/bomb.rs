//! Throwing the bomb, catching it, and getting it back from anywhere.

use sim::game::{Act, Input, Press, Slot, YOU, step};
use sim::nav::Nav;
use sim::portal::place;
use sim::rifle::Aim;
use sim::rounds::{Bomb, Phase};
use sim::{Client, Game, Keys, Level, Map, State, TICK, Tuning, Vec3};

const POINT: sim::world::Hull = sim::world::Hull {
    mins: Vec3::ZERO,
    maxs: Vec3::ZERO,
};

/// Fighters 0 and 1 attack, 2 and 3 defend.
struct Scene {
    level: Level,
    game: Game,
}

impl Scene {
    fn new(map: Map) -> Self {
        let level = map.load();
        let game = Game::bomb_rounds(&level, 2, 4, false);
        let mut scene = Self { level, game };
        while scene.game.rounds.as_ref().unwrap().phase != Phase::Live {
            scene.wait(TICK);
        }
        scene.set(Bomb::Carried(0));
        // Out of the way, on the other side of the map.
        for who in 1..4 {
            scene.put(
                who,
                scene.level.objective.as_ref().unwrap().bases[1][who].pos,
            );
        }
        scene
    }

    fn plant(&self) -> Vec3 {
        self.level.objective.as_ref().unwrap().sites[0].plant
    }

    fn put(&mut self, who: usize, pos: Vec3) {
        self.game.fighters[who].body = State::at(pos);
    }

    fn set(&mut self, bomb: Bomb) {
        self.game.rounds.as_mut().unwrap().bomb = bomb;
    }

    fn bomb(&self) -> Bomb {
        self.game.rounds.as_ref().unwrap().bomb
    }

    fn pos(&self) -> Vec3 {
        match self.bomb() {
            Bomb::Dropped { pos, .. } => pos,
            other => panic!("{other:?}"),
        }
    }

    fn rests(&self) -> bool {
        matches!(
            self.bomb(),
            Bomb::Dropped {
                rested_at: Some(_),
                ..
            }
        )
    }

    fn tick(&mut self, inputs: &[Input]) {
        self.game = step(&self.level, &Tuning::default(), &self.game, inputs, TICK).0;
        self.game.end_tick(&self.level);
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / TICK).ceil() as usize {
            self.tick(&vec![Input::default(); 4]);
        }
    }

    fn act(&mut self, act: Act, aim: Aim) {
        let mut inputs = vec![Input::default(); 4];
        inputs[0].presses.push(Press { at: 0.0, aim, act });
        self.tick(&inputs);
    }

    fn in_reach(&self) -> bool {
        let objective = self.level.objective.as_ref().unwrap();
        objective.is_in_reach(&self.level.world, self.pos())
    }

    /// A way from the site that is free for a while.
    fn free_way(&self) -> Vec3 {
        let eye = self.plant() + Vec3::Y * 50.0;
        let ways = (0..16).map(|i| {
            let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
            Vec3::new(cos, 0.0, sin)
        });
        let mut ways = ways.filter(|way| self.level.world.is_clear(eye, eye + *way * 300.0));
        ways.next().expect("a free way")
    }
}

#[test]
fn a_teammate_catches_it_and_the_gun_stays_in_hand() {
    let mut scene = Scene::new(Map::Depot);
    let (from, way) = (scene.plant(), scene.free_way());
    scene.put(0, from);
    scene.put(1, from + way * 150.0);
    // An enemy in between doesn't stop it.
    scene.put(2, from + way * 75.0);
    let gun = scene.game.fighters[0].main.clone().unwrap().gun;
    scene.act(Act::ThrowBomb, Aim::towards(way));
    assert!(matches!(scene.bomb(), Bomb::Dropped { by: 0, .. }));
    assert_eq!(scene.game.fighters[0].main.as_ref().unwrap().gun, gun);
    assert_eq!(scene.game.fighters[0].slot, Slot::Main);
    scene.wait(1.2);
    assert_eq!(scene.bomb(), Bomb::Carried(1));

    // Nobody there: it lies further away than one could drop it, on the
    // ground, and whoever threw it can fetch it.
    let mut scene = Scene::new(Map::Depot);
    scene.put(0, from);
    scene.act(Act::ThrowBomb, Aim::towards(way));
    scene.wait(3.0);
    let away = (scene.pos() - from).with_y(0.0).length();
    println!("LAB thrown {away} far, lies at {}", scene.pos());
    assert!(scene.rests() && away > 120.0, "{away}");
    let pos = scene.pos();
    scene.put(0, pos + Vec3::Y);
    scene.wait(0.1);
    assert_eq!(scene.bomb(), Bomb::Carried(0));
}

#[test]
fn in_hand_it_is_thrown_like_a_grenade() {
    let ahead = |scene: &Scene| Aim::towards(scene.free_way());
    let throw = |strength: f32| {
        let mut scene = Scene::new(Map::Depot);
        let from = scene.plant();
        scene.put(0, from);
        let aim = ahead(&scene);
        scene.act(Act::Switch(Slot::Bomb), aim);
        assert_eq!(scene.game.fighters[0].slot, Slot::Bomb);
        // It has to be up first.
        scene.act(Act::Throw(strength), aim);
        assert_eq!(scene.bomb(), Bomb::Carried(0));
        scene.wait(0.4);
        scene.act(Act::Throw(strength), aim);
        assert!(matches!(scene.bomb(), Bomb::Dropped { by: 0, .. }));
        assert_eq!(scene.game.fighters[0].slot, Slot::Main);
        scene.wait(3.0);
        (scene.pos() - from).with_y(0.0).length()
    };
    let far = [0.25, 0.6, 1.0].map(throw);
    println!("LAB soft, medium and full: {far:?}");
    assert!(far[0] + 30.0 < far[1] && far[1] + 30.0 < far[2], "{far:?}");
}

#[test]
fn only_whoever_carries_it_has_it_in_hand() {
    let ahead = Aim::default();
    let mut scene = Scene::new(Map::Depot);
    scene.set(Bomb::Carried(1));
    scene.act(Act::Switch(Slot::Bomb), ahead);
    assert_eq!(scene.game.fighters[0].slot, Slot::Main);

    // Planted, it leaves the hand.
    scene.set(Bomb::Carried(0));
    scene.put(0, scene.plant());
    scene.act(Act::Switch(Slot::Bomb), ahead);
    let mut inputs = vec![Input::default(); 4];
    inputs[0].using = true;
    for _ in 0..(3.1 / TICK) as usize {
        scene.tick(&inputs);
    }
    assert!(matches!(scene.bomb(), Bomb::Planted { .. }));
    assert_eq!(scene.game.fighters[0].slot, Slot::Main);

    // And so it does when its carrier dies.
    let mut scene = Scene::new(Map::Depot);
    scene.put(0, scene.plant());
    scene.act(Act::Switch(Slot::Bomb), ahead);
    scene.game.fighters[0].health = 0.0;
    scene.wait(0.1);
    assert!(matches!(scene.bomb(), Bomb::Dropped { .. }));
    assert_eq!(scene.game.fighters[0].slot, Slot::Main);
}

#[test]
fn scrolling_reaches_it_and_letting_go_of_the_button_throws_it() {
    let mut client = Client::bomb_rounds(1, 4, false, 1, false);
    while client.game.rounds.as_ref().unwrap().phase != Phase::Live {
        client.advance(TICK, Keys::default());
    }
    let wait = |client: &mut Client, seconds: f32| {
        for _ in 0..(seconds / 0.004) as usize {
            client.advance(0.004, Keys::default());
        }
    };
    client.cycle(false);
    wait(&mut client, 0.4);
    assert_eq!(client.game.fighters[YOU].slot, Slot::Bomb);
    client.press_trigger();
    wait(&mut client, 0.1);
    assert!(client.is_pin_pulled() && client.game.carries_bomb(YOU));
    client.release_trigger();
    wait(&mut client, 0.05);
    assert!(!client.game.carries_bomb(YOU));
    assert_eq!(client.game.fighters[YOU].slot, Slot::Main);
    // Without it, scrolling goes past.
    client.cycle(false);
    wait(&mut client, 0.05);
    assert_ne!(client.game.fighters[YOU].slot, Slot::Bomb);
}

#[test]
fn it_falls_when_let_go_in_the_air() {
    for dies in [false, true] {
        let mut scene = Scene::new(Map::Depot);
        let ground = scene.plant();
        scene.put(0, ground + Vec3::Y * 60.0);
        if dies {
            scene.game.fighters[0].health = 0.0;
        } else {
            scene.game.fighters[0].slot = Slot::Knife;
            let down = Aim {
                yaw: 0.0,
                pitch: -1.5,
            };
            scene.act(Act::Drop, down);
        }
        // Before whoever threw it can take it back.
        scene.wait(1.3);
        let height = scene.pos().y - ground.y;
        assert!(scene.rests() && height < 4.0, "dies {dies}: {height} up");
    }
}

#[test]
fn it_goes_through_portals() {
    let mut scene = Scene::new(Map::Depot);
    let (from, way) = (scene.plant() + Vec3::Y * 50.0, scene.free_way());
    let world = &scene.level.world;
    let near = world.trace(from, from + way * 3000.0, POINT).end;
    let other = scene.level.objective.as_ref().unwrap().sites[1].plant + Vec3::Y * 50.0;
    let ways = (0..16).map(|i| {
        let (sin, cos) = (i as f32 / 16.0 * std::f32::consts::TAU).sin_cos();
        Vec3::new(cos, 0.0, sin)
    });
    let one = place(world, from, way, std::iter::empty()).expect("fits");
    let mut two = ways.filter_map(|way| place(world, other, way, std::iter::empty()));
    let two = two.next().expect("fits");
    scene.game.portals[0] = [Some(one), Some(two)];
    scene.put(0, near - way * 80.0 - Vec3::Y * 50.0);
    scene.act(Act::ThrowBomb, Aim::towards(way));
    scene.wait(3.0);
    let away = scene.pos().distance(two.center);
    assert!(away < 300.0, "{away} from the other end");
}

/// A bomb out of everyone's reach would decide the round.
#[test]
fn it_comes_back_from_where_nobody_gets() {
    let mut scene = Scene::new(Map::Depot);
    let from = scene.plant();
    scene.put(0, from + Vec3::X * 500.0);
    // On the outer wall, and out in the city.
    for spot in [Vec3::new(0.0, 900.0, 1550.0), Vec3::new(4000.0, 300.0, 0.0)] {
        let time = scene.game.time;
        scene.set(Bomb::let_go(0, from, spot, Vec3::ZERO, time));
        scene.wait(1.0);
        assert!(!scene.in_reach());
        scene.wait(9.0);
        assert!(scene.in_reach() && scene.rests());
        assert!(scene.pos().distance(from) < 90.0, "{}", scene.pos());
    }
    // Someone boosted has a moment to take it before that.
    let ledge = Vec3::new(280.0, 151.0, 216.0);
    scene.set(Bomb::let_go(
        0,
        from,
        ledge + Vec3::Y * 4.0,
        Vec3::ZERO,
        scene.game.time,
    ));
    scene.wait(2.0);
    assert!(scene.rests() && scene.pos().distance(ledge) < 10.0);
    scene.put(1, ledge);
    scene.wait(0.1);
    assert_eq!(scene.bomb(), Bomb::Carried(1));
}

/// From anywhere to anywhere, running and jumping.
#[test]
fn no_throw_gets_it_stuck() {
    let maps = [Map::Depot, Map::Viaduct, Map::Cistern].map(|map| {
        std::thread::spawn(move || {
            let mut scene = Scene::new(map);
            let spots = Nav::build(&scene.level).reachable(scene.plant());
            let (mut back, mut seed) = (0, 7u64);
            let mut random = move || {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (seed >> 33) as f32 / (1u64 << 31) as f32
            };
            const THROWS: usize = 400;
            for _ in 0..THROWS {
                let spot = spots[(random() * spots.len() as f32) as usize];
                let yaw = random() * std::f32::consts::TAU;
                let aim = Aim { yaw, pitch: random() * 1.8 - 0.4 };
                scene.set(Bomb::Carried(0));
                scene.put(0, spot + Vec3::Y);
                let up = Vec3::Y * 300.0 * random();
                scene.game.fighters[0].body.vel = aim.dir().with_y(0.0) * 300.0 + up;
                scene.act(Act::ThrowBomb, aim);
                scene.put(0, scene.level.objective.as_ref().unwrap().bases[1][0].pos);
                scene.game.rounds.as_mut().unwrap().phase_ends = scene.game.time + 100.0;
                let far = |scene: &Scene| match scene.bomb() {
                    Bomb::Dropped { from, .. } => (scene.pos() - from).length(),
                    _ => 0.0,
                };
                for _ in 0..40 {
                    scene.wait(0.3);
                    if !matches!(scene.bomb(), Bomb::Dropped { .. }) || scene.rests() && scene.in_reach() {
                        break;
                    }
                }
                if let Bomb::Dropped { .. } = scene.bomb() {
                    assert!(scene.rests() && scene.in_reach(), "{map:?} {spot} {aim:?}: {:?}", scene.bomb());
                    back += (far(&scene) < 60.0) as u32;
                }
            }
            println!("LAB {map:?}: {THROWS} throws, all within reach, {back} of them ended near where they started");
        })
    });
    maps.into_iter().for_each(|map| map.join().unwrap());
}

#[test]
fn a_long_press_throws_the_bomb_and_a_short_one_the_gun() {
    let ready = |slot: Slot| {
        let mut client = Client::bomb_rounds(1, 4, false, 1, false);
        while client.game.rounds.as_ref().unwrap().phase != Phase::Live {
            client.advance(TICK, Keys::default());
        }
        assert!(client.game.carries_bomb(YOU));
        client.game.fighters[YOU].slot = slot;
        client
    };
    let wait = |client: &mut Client, seconds: f32| {
        for _ in 0..(seconds / 0.004) as usize {
            client.advance(0.004, Keys::default());
        }
    };
    let has_gun = |client: &Client| client.game.fighters[YOU].main.is_some();

    let mut client = ready(Slot::Main);
    client.press_drop();
    wait(&mut client, 0.1);
    assert!(has_gun(&client));
    client.release_drop();
    wait(&mut client, 0.05);
    assert!(!has_gun(&client) && client.game.carries_bomb(YOU));

    let mut client = ready(Slot::Main);
    client.press_drop();
    wait(&mut client, 0.3);
    assert!(has_gun(&client) && !client.game.carries_bomb(YOU));
    client.release_drop();
    wait(&mut client, 0.1);
    assert!(has_gun(&client), "letting go threw the gun as well");

    // Nothing else to throw, so nothing to wait for.
    let mut client = ready(Slot::Knife);
    client.press_drop();
    wait(&mut client, 0.02);
    assert!(!client.game.carries_bomb(YOU));
    // And without the bomb, the gun goes at once too.
    client.game.fighters[YOU].slot = Slot::Main;
    client.press_drop();
    wait(&mut client, 0.02);
    assert!(!has_gun(&client));
}
