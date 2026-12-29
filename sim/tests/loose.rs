//! Dropping guns, giving them away and picking them up.

use sim::game::{Act, Input, Press, Slot, Trigger, step};
use sim::grenade::{Grenade, Kind};
use sim::gun::Gun;
use sim::loose::{Loose, Thing};
use sim::rifle::{Aim, Weapon};
use sim::rounds::{Bomb, Phase};
use sim::shop::Item;
use sim::{Game, Level, Map, State, TICK, Tuning, Vec3};

/// Fighters 0 and 1 are a team, 2 and 3 are their enemies.
struct Scene {
    level: Level,
    game: Game,
}

impl Scene {
    fn new(competitive: bool) -> Self {
        let level = Map::Depot.load();
        let game = Game::bomb_rounds(&level, 2, 4, competitive);
        Self { level, game }
    }

    fn tick(&mut self, inputs: &[Input]) {
        self.game = step(&self.level, &Tuning::default(), &self.game, inputs, TICK).0;
        self.game.end_tick(&self.level);
    }

    fn act_aiming(&mut self, who: usize, act: Act, aim: Aim) {
        let mut inputs = vec![Input::default(); 4];
        inputs[who].presses.push(Press { at: 0.0, aim, act });
        self.tick(&inputs);
    }

    fn act(&mut self, who: usize, act: Act) {
        self.act_aiming(who, act, self.game.fighters[who].aim);
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / TICK) as usize {
            self.tick(&vec![Input::default(); 4]);
        }
    }

    fn until(&mut self, phase: Phase) {
        while self.game.rounds.as_ref().unwrap().phase != phase {
            self.wait(TICK);
        }
    }

    fn towards(&self, who: usize, spot: Vec3) -> Aim {
        let way = spot - self.game.fighters[who].body.eye();
        Aim {
            yaw: (-way.x).atan2(-way.z),
            pitch: way.y.atan2(way.with_y(0.0).length()),
        }
    }

    fn main(&self, who: usize) -> Option<Gun> {
        self.game.fighters[who].main.as_ref().map(|w| w.gun)
    }

    fn only(&self) -> Loose {
        assert_eq!(self.game.loose.len(), 1);
        self.game.loose[0]
    }

    /// Kills someone by letting an enemy shoot them from up close.
    fn kill(&mut self, who: usize, by: usize) {
        let place = self.game.fighters[who].body.pos;
        self.game.fighters[by].body = State::at(place + Vec3::X * 50.0);
        self.game.fighters[by].slot = Slot::Pistol;
        self.game.fighters[who].health = 1.0;
        let aim = self.towards(by, place + Vec3::Y * 45.0);
        self.game.fighters[by].aim = aim;
        let mut inputs = vec![Input::default(); 4];
        inputs[by].trigger = Some(Trigger {
            from: 0.0,
            until: f32::INFINITY,
            click_aim: Some(aim),
        });
        inputs[by].movement.yaw = aim.yaw;
        inputs[by].movement.pitch = aim.pitch;
        for _ in 0..60 {
            self.tick(&inputs);
            inputs[by].trigger.as_mut().unwrap().click_aim = None;
        }
        assert!(!self.game.fighters[who].is_alive());
    }
}

const RIFLE: Item = Item::Gun(Gun::Rifle);

#[test]
fn a_rich_player_buys_a_rifle_for_a_poor_one() {
    let mut scene = Scene::new(true);
    scene.game.fighters[0].points = 6000;
    scene.act(0, Act::Shop(RIFLE));
    let mate = scene.game.fighters[1].body.pos;
    let aim = scene.towards(0, mate + Vec3::Y * 40.0);
    scene.act_aiming(0, Act::Drop, aim);
    assert_eq!(scene.main(0), None);
    assert_eq!(scene.game.fighters[0].slot, Slot::Pistol);
    scene.wait(1.5);
    assert_eq!(scene.main(1), Some(Gun::Rifle), "{:?}", scene.game.loose);
    assert_eq!(scene.game.fighters[1].slot, Slot::Main);
    assert!(scene.game.loose.is_empty());

    // Neither of them can turn it into points again.
    let points = |scene: &Scene| [0, 1].map(|i| scene.game.fighters[i].points);
    assert_eq!(points(&scene), [3300, 800]);
    scene.act(1, Act::Shop(RIFLE));
    assert_eq!(points(&scene), [3300, 800]);
    // There is room for another one.
    scene.act(0, Act::Shop(RIFLE));
    assert_eq!(points(&scene), [600, 800]);
    assert_eq!(scene.main(0), Some(Gun::Rifle));
    // It lasts into the next round, like any other.
    scene.until(Phase::Live);
    scene.kill(2, 0);
    scene.kill(3, 0);
    scene.until(Phase::Freeze);
    assert_eq!(scene.main(1), Some(Gun::Rifle));
    assert!(scene.game.loose.is_empty());
}

#[test]
fn a_gun_bought_for_someone_else_leaves_you_your_own() {
    let mut scene = Scene::new(true);
    scene.game.fighters[0].points = 6000;
    scene.game.fighters[0].main = Some(Weapon::new(Gun::Marksman));
    scene.game.fighters[0].kept = Some(Gun::Marksman);
    scene.act(0, Act::Shop(RIFLE));
    scene.act(0, Act::Drop);
    assert!(matches!(scene.only().thing, Thing::Gun(Gun::Rifle, _)));
    assert_eq!(scene.main(0), Some(Gun::Marksman));
    // Your own only once.
    scene.act(0, Act::Drop);
    assert_eq!(scene.main(0), None);
    assert_eq!(scene.game.loose.len(), 2);
}

#[test]
fn the_dead_leave_what_cost_points() {
    let mut scene = Scene::new(true);
    scene.until(Phase::Live);
    let victim = &mut scene.game.fighters[2];
    victim.main = Some(Weapon::new(Gun::Marksman));
    victim.main.as_mut().unwrap().ammo = 4;
    victim.pistol = Weapon::new(Gun::Heavy);
    victim.portal_gun = true;
    victim.portal_charged_at = [50.0, 60.0];
    victim.slot = Slot::Main;
    scene.kill(2, 0);
    // The killer has no gun and stands close, so they may already have some.
    let mut things: Vec<Thing> = scene.game.loose.iter().map(|l| l.thing).collect();
    let killer = &scene.game.fighters[0];
    if let Some(main) = &killer.main {
        things.push(Thing::Gun(main.gun, main.ammo));
        assert_eq!(killer.slot, Slot::Pistol, "switched during a fight");
    }
    if killer.portal_gun {
        things.push(Thing::PortalGun(killer.portal_charged_at));
    }
    assert_eq!(things.len(), 3);
    for thing in [
        Thing::Gun(Gun::Marksman, 4),
        Thing::PortalGun([50.0, 60.0]),
        Thing::Gun(Gun::Heavy, 7),
    ] {
        assert!(things.contains(&thing), "{thing:?} is missing: {things:?}");
    }
    scene.wait(2.0);
    for loose in &scene.game.loose {
        let feet = scene.game.fighters[2].body.pos;
        assert!(loose.resting && (loose.pos.y - feet.y).abs() < 4.0);
        assert!(loose.pos.distance(feet) < 80.0, "it rolled away");
    }
}

#[test]
fn taking_a_gun_leaves_the_old_one() {
    let mut scene = Scene::new(true);
    scene.until(Phase::Live);
    let give = |scene: &mut Scene, who: usize, gun: Gun, ammo: u32| {
        let mut weapon = Weapon::new(gun);
        weapon.ammo = ammo;
        scene.game.fighters[who].main = Some(weapon);
        scene.game.fighters[who].slot = Slot::Main;
    };
    give(&mut scene, 1, Gun::Rifle, 11);
    scene.act(1, Act::Drop);
    scene.wait(2.0);
    give(&mut scene, 0, Gun::Smg, 20);
    let spot = scene.only().pos;
    scene.game.fighters[0].body = State::at(spot.with_y(scene.game.fighters[0].body.pos.y));
    scene.game.fighters[0].body.pos += Vec3::Z * 45.0;
    // Walking over it doesn't swap anything.
    scene.wait(0.2);
    assert_eq!(scene.main(0), Some(Gun::Smg));
    // Neither does looking away.
    let away = scene.towards(0, spot + Vec3::Z * 500.0);
    scene.act_aiming(0, Act::Take, away);
    assert_eq!(scene.main(0), Some(Gun::Smg));
    let aim = scene.towards(0, spot);
    scene.game.fighters[0].aim = aim;
    assert_eq!(scene.game.within_reach(&scene.level.world, 0), Some(0));
    scene.act_aiming(0, Act::Take, aim);
    assert_eq!(scene.main(0), Some(Gun::Rifle));
    assert_eq!(scene.game.fighters[0].main.as_ref().unwrap().ammo, 11);
    assert_eq!(scene.only().thing, Thing::Gun(Gun::Smg, 20));
    // The one you put down doesn't jump back into your hands.
    scene.act(0, Act::Drop);
    scene.wait(2.0);
    assert_eq!(scene.main(0), None);
}

#[test]
fn a_portal_gun_is_no_faster_in_other_hands() {
    let mut scene = Scene::new(true);
    scene.game.fighters[0].points = 12_000;
    scene.act(0, Act::Shop(Item::PortalGun));
    scene.act(0, Act::Switch(Slot::PortalGun));
    scene.game.fighters[0].portal_charged_at = [50.0, 60.0];
    let mate = scene.game.fighters[1].body.pos;
    let aim = scene.towards(0, mate + Vec3::Y * 40.0);
    scene.act_aiming(0, Act::Drop, aim);
    assert!(!scene.game.fighters[0].portal_gun);
    scene.wait(1.5);
    assert!(scene.game.fighters[1].portal_gun);
    assert_eq!(scene.game.fighters[1].portal_charged_at, [50.0, 60.0]);
    // A new one is charged.
    scene.act(0, Act::Shop(Item::PortalGun));
    assert_eq!(scene.game.fighters[0].portal_charged_at, [0.0; 2]);
}

#[test]
fn the_bomb_goes_only_without_a_gun_in_hand() {
    let mut scene = Scene::new(false);
    scene.until(Phase::Live);
    let bomb = |scene: &Scene| scene.game.rounds.as_ref().unwrap().bomb;
    let Bomb::Carried(who) = bomb(&scene) else {
        panic!()
    };
    scene.game.fighters[who].pistol = Weapon::new(Gun::Heavy);
    for slot in [Slot::Main, Slot::Pistol] {
        assert_eq!(scene.game.fighters[who].slot, slot);
        scene.act(who, Act::Drop);
        assert_eq!(bomb(&scene), Bomb::Carried(who));
    }
    assert_eq!(scene.game.loose.len(), 2);
    // Only the small pistol is left, and that stays.
    assert_eq!(scene.game.fighters[who].pistol.gun, Gun::Pistol);
    scene.act(who, Act::Drop);
    assert_eq!(scene.game.loose.len(), 2);
    assert!(matches!(bomb(&scene), Bomb::Dropped { .. }));
}

#[test]
fn dropping_a_gun_is_no_way_to_shoot_faster() {
    let mut scene = Scene::new(false);
    scene.until(Phase::Live);
    let down = Aim {
        yaw: 0.0,
        pitch: -1.4,
    };
    scene.game.fighters[0].main = Some(Weapon::new(Gun::Marksman));
    scene.act_aiming(0, Act::Drop, down);
    scene.wait(1.0);
    scene.game.fighters[0].aim = scene.towards(0, scene.only().pos);
    scene.act(0, Act::Take);
    let aim = scene.game.fighters[0].aim;
    let mut inputs = vec![Input::default(); 4];
    inputs[0].trigger = Some(Trigger {
        from: 0.0,
        until: f32::INFINITY,
        click_aim: Some(aim),
    });
    let mut waited = 0.0;
    while scene.game.fighters[0].shots_fired == 0 {
        scene.tick(&inputs);
        waited += TICK;
        assert!(waited < 3.0);
    }
    let pause = 0.1 * Gun::Marksman.stats().interval;
    assert!(waited > pause * 0.95, "{waited} s instead of {pause} s");
}

#[test]
fn nothing_can_be_dropped_in_deathmatch() {
    let level = Map::Yard.load();
    let mut game = Game::deathmatch(&level, 2, 100.0);
    let mut inputs = vec![Input::default(); 2];
    inputs[0].presses.push(Press {
        at: 0.0,
        aim: Aim::default(),
        act: Act::Drop,
    });
    game = step(&level, &Tuning::default(), &game, &inputs, TICK).0;
    assert!(game.loose.is_empty() && game.fighters[0].main.is_some());
}

#[test]
fn picking_up_and_switching_to_guns_can_be_turned_off() {
    let choices = [(false, false), (false, true), (true, false), (true, true)];
    for (no_pickup, no_equip) in choices {
        let mut scene = Scene::new(true);
        scene.until(Phase::Live);
        let feet = scene.game.fighters[0].body.pos;
        assert_eq!(scene.main(0), None);
        scene.game.loose.push(Loose {
            id: 1,
            thing: Thing::Gun(Gun::Rifle, 12),
            by: 2,
            at: scene.game.time,
            pos: feet + Vec3::Y * 2.0,
            vel: Vec3::ZERO,
            resting: true,
        });
        let mut inputs = vec![Input::default(); 4];
        (inputs[0].no_pickup, inputs[0].no_equip) = (no_pickup, no_equip);
        for _ in 0..20 {
            scene.tick(&inputs);
        }
        let expected = (!no_pickup).then_some(Gun::Rifle);
        assert_eq!(scene.main(0), expected);
        let held = scene.game.fighters[0].slot == Slot::Main;
        assert_eq!(held, !no_pickup && !no_equip);
        if no_pickup {
            // Asking for it still works.
            let aim = scene.towards(0, feet + Vec3::Y * 2.0);
            inputs[0].presses.push(Press {
                at: 0.0,
                aim,
                act: Act::Take,
            });
            scene.tick(&inputs);
            assert_eq!(scene.main(0), Some(Gun::Rifle));
            assert_eq!(scene.game.fighters[0].slot, Slot::Main);
        }
    }
}

/// A rifle that lies `ahead` of fighter 0 on open ground, everyone else far off.
fn with_a_rifle(ahead: Vec3) -> (Scene, Vec3) {
    let mut scene = Scene::new(true);
    scene.until(Phase::Live);
    let feet = Vec3::new(0.0, 1.0, 900.0);
    scene.game.fighters[0].body = State::at(feet);
    let spot = feet + ahead;
    assert!(
        scene
            .level
            .world
            .is_clear(feet + Vec3::Y * 40.0, spot + Vec3::Y * 4.0)
    );
    scene.game.loose.push(Loose {
        id: 1,
        thing: Thing::Gun(Gun::Rifle, 12),
        by: 2,
        at: scene.game.time,
        pos: spot,
        vel: Vec3::ZERO,
        resting: false,
    });
    scene.wait(1.0);
    let lies = scene.only();
    assert!(lies.resting);
    (scene, lies.pos)
}

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

#[test]
fn a_bullet_knocks_a_gun_away() {
    let (mut scene, spot) = with_a_rifle(Vec3::new(0.0, 8.0, -200.0));
    let aim = scene.towards(0, spot);
    // Next to it, nothing happens.
    for (aside, moves) in [(4.0f32, false), (0.0, true)] {
        let mut inputs = vec![Input::default(); 4];
        let aim = Aim {
            yaw: aim.yaw + aside.to_radians(),
            ..aim
        };
        inputs[0].trigger = Some(Trigger {
            from: 0.0,
            until: f32::INFINITY,
            click_aim: Some(aim),
        });
        let shots = scene.game.fighters[0].shots_fired;
        scene.tick(&inputs);
        assert_eq!(scene.game.fighters[0].shots_fired, shots + 1);
        assert_eq!(scene.only().resting, !moves);
        scene.wait(3.0);
        let now = scene.only();
        assert!(now.resting && now.thing == Thing::Gun(Gun::Rifle, 12));
        let way = flat(now.pos - spot);
        println!("aside {aside}: moved {:.0}", way.length());
        if moves {
            assert!(way.z < -15.0 && way.length() < 150.0, "{way}");
        } else {
            assert_eq!(now.pos, spot);
        }
    }
}

#[test]
fn a_blast_throws_guns_away_from_it() {
    let mut before = f32::INFINITY;
    for away in [20.0, 120.0, 220.0, 320.0] {
        let (mut scene, spot) = with_a_rifle(Vec3::new(0.0, 8.0, -200.0));
        scene.game.flying.push(Grenade {
            kind: Kind::Blast,
            owner: 2,
            id: 9,
            pos: spot + Vec3::Z * away,
            vel: Vec3::ZERO,
            age: 60.0,
            resting: true,
            stuck: None,
        });
        scene.wait(4.0);
        let now = scene.only();
        let way = flat(now.pos - spot);
        println!("blast at {away}: moved {:.0}", way.length());
        assert!(now.resting && way.length() <= before);
        assert_eq!(way.length() > 40.0, away < 260.0);
        assert!(away >= 260.0 || way.z < 0.0, "{way}");
        before = way.length();
    }
}
