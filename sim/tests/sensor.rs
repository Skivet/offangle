use sim::arena::Level;
use sim::game::{Act, Input, Press, Slot, step};
use sim::grenade::Kind;
use sim::gun::Gun;
use sim::nav::Nav;
use sim::rifle::{Aim, Weapon};
use sim::rounds::Phase;
use sim::sensor::Sensor;
use sim::shop::Item;
use sim::tactics::Tactics;
use sim::{Client, Game, Keys, Map, State, TICK, Tuning, Vec3, movement};

const SENSOR: usize = Kind::Sensor as usize;

struct Scene {
    level: Level,
    game: Game,
    start: Vec3,
}

impl Scene {
    /// Two attackers, 0 and 1, at their base, and two defenders far away.
    fn new(competitive: bool) -> Self {
        let level = Map::Depot.load();
        let game = Game::bomb_rounds(&level, 2, 4, competitive);
        let start = level.objective.as_ref().unwrap().bases[0][2].pos;
        Self { level, game, start }
    }

    fn live(competitive: bool) -> Self {
        let mut scene = Self::new(competitive);
        while scene.game.rounds.as_ref().unwrap().phase != Phase::Live {
            scene.run(0.1, |_| Input::default());
        }
        assert!(scene.game.is_attacker(0) && !scene.game.is_attacker(2));
        scene.game.fighters[0].body = State::at(scene.start);
        scene
    }

    fn run(&mut self, seconds: f32, input: impl Fn(usize) -> Input) {
        for _ in 0..(seconds / TICK).ceil() as usize {
            let count = self.game.fighters.len();
            let inputs: Vec<Input> = (0..count).map(&input).collect();
            let tuning = Tuning::default();
            self.game = step(&self.level, &tuning, &self.game, &inputs, TICK).0;
            self.game.end_tick(&self.level);
        }
    }

    fn put_sensor(&mut self, owner: usize, pos: Vec3) {
        self.game.sensors.push(Sensor {
            id: 1000 + self.game.sensors.len() as u32,
            owner,
            pos,
            normal: Vec3::Y,
            placed_at: self.game.time,
            heard: None,
            broken: false,
        });
    }

    fn heard(&self) -> usize {
        self.game.sensors[0].count(self.game.time, 1.6)
    }
}

/// To the side for a moment and back, `runners` of them.
fn moving(scene: &mut Scene, seconds: f32, runners: usize, walk: bool) {
    let mut left = seconds;
    let mut way = 1.0;
    while left > 0.0 {
        scene.run(0.25, |who| {
            let mut input = Input::default();
            if who < runners {
                input.movement = movement::Input {
                    side: way,
                    walk,
                    ..movement::Input::default()
                };
            }
            input
        });
        way = -way;
        left -= 0.25;
    }
}

fn press(act: Act, aim: Aim) -> Input {
    Input {
        aims: vec![(0.0, aim)],
        presses: vec![Press { at: 0.0, aim, act }],
        ..Input::default()
    }
}

#[test]
fn it_hears_who_runs_and_not_who_walks() {
    let mut scene = Scene::live(false);
    let beside = scene.start + Vec3::X * 60.0;
    scene.game.fighters[1].body = State::at(beside);
    scene.put_sensor(2, (scene.start + Vec3::Z * -200.0).with_y(2.0));
    moving(&mut scene, 0.75, 2, false);
    assert_eq!(scene.heard(), 0, "still warming up");
    moving(&mut scene, 1.5, 2, false);
    assert_eq!(scene.heard(), 2);
    scene.run(2.0, |_| Input::default());
    moving(&mut scene, 2.0, 1, false);
    assert_eq!(scene.heard(), 1);

    // Walking and standing are silent, and so are its own people.
    scene.run(2.0, |_| Input::default());
    moving(&mut scene, 2.5, 2, true);
    assert_eq!(scene.heard(), 0);
    scene.game.sensors[0].owner = 1;
    moving(&mut scene, 2.0, 2, false);
    assert_eq!(scene.heard(), 0);

    // Too far away.
    scene.game.sensors[0].owner = 2;
    scene.game.fighters[0].body = State::at(scene.start);
    let far = scene.level.objective.as_ref().unwrap().bases[1][2].pos;
    scene.game.sensors[0].pos = far.with_y(2.0);
    moving(&mut scene, 2.0, 2, false);
    assert_eq!(scene.heard(), 0);
}

#[test]
fn a_thrown_one_sticks_and_a_third_replaces_the_first() {
    let mut scene = Scene::live(false);
    for (round, who) in [2, 3, 2].into_iter().enumerate() {
        let fighter = &mut scene.game.fighters[who];
        fighter.grenades[SENSOR] = 1;
        let aim = Aim {
            pitch: -0.1,
            ..fighter.aim
        };
        let slot = Slot::Grenade(Kind::Sensor);
        scene.run(TICK, |i| match i == who {
            true => press(Act::Switch(slot), aim),
            false => Input::default(),
        });
        scene.run(0.4, |_| Input::default());
        scene.run(TICK, |i| match i == who {
            true => press(Act::Throw(1.0), aim),
            false => Input::default(),
        });
        assert_eq!(scene.game.fighters[who].grenades[SENSOR], 0);
        scene.run(4.0, |_| Input::default());
        assert_eq!(scene.game.sensors.len(), (round + 1).min(2));
        let sensor = scene.game.sensors.last().unwrap();
        assert_eq!(sensor.owner, who);
        assert!((sensor.normal.length() - 1.0).abs() < 0.01);
    }
    let owners: Vec<usize> = scene.game.sensors.iter().map(|s| s.owner).collect();
    assert_eq!(owners, [3, 2]);
}

#[test]
fn enemies_can_break_it() {
    for (who, breaks) in [(0, true), (3, false)] {
        let mut scene = Scene::live(false);
        let spot = (scene.start + Vec3::new(0.0, 0.0, -150.0)).with_y(2.0);
        scene.put_sensor(2, spot);
        let fighter = &mut scene.game.fighters[who];
        fighter.body = State::at(scene.start);
        fighter.main = Some(Weapon::new(Gun::Rifle));
        fighter.slot = Slot::Main;
        if who != 0 {
            scene.game.fighters[0].body = State::at(scene.start + Vec3::X * 90.0);
        }
        scene.run(1.0, |_| Input::default());
        let aim = Aim::towards(spot - scene.game.fighters[who].body.eye());
        scene.run(TICK, |i| {
            let mut input = Input::default();
            if i == who {
                input.aims = vec![(0.0, aim)];
                input.trigger = Some(sim::game::Trigger {
                    from: 0.0,
                    until: 0.001,
                    click_aim: Some(aim),
                });
            }
            input
        });
        assert_eq!(scene.game.fighters[who].shots_fired, 1);
        assert_eq!(scene.game.sensors.is_empty(), breaks, "shot by {who}");
        let told = scene.game.bangs.iter().any(|b| b.kind == Kind::Sensor);
        assert_eq!(told, breaks);
    }
}

#[test]
fn only_defenders_have_them() {
    let mut scene = Scene::new(false);
    scene.run(0.1, |_| Input::default());
    let left = |scene: &Scene| -> Vec<u8> {
        let fighters = scene.game.fighters.iter();
        fighters.map(|f| f.grenades[SENSOR]).collect()
    };
    assert_eq!(left(&scene), [0, 0, 1, 1]);
    let practice = Game::practice(&scene.level);
    assert_eq!(practice.fighters[0].grenades[SENSOR], 1);
    let duel = Game::deathmatch(&scene.level, 4, 60.0);
    assert!(duel.fighters.iter().all(|f| f.grenades[SENSOR] == 0));

    // In competitive rounds they cost points.
    let mut scene = Scene::new(true);
    scene.run(0.1, |_| Input::default());
    assert_eq!(left(&scene), [0; 4]);
    let buy = Act::Shop(Item::Grenade(Kind::Sensor));
    scene.run(TICK, |_| press(buy, Aim::default()));
    assert_eq!(left(&scene), [0, 0, 1, 1]);
    let points: Vec<u32> = scene.game.fighters.iter().map(|f| f.points).collect();
    assert_eq!(points, [800, 800, 400, 400]);
}

#[test]
fn bots_use_them() {
    // How many rounds a match had, how many sensors were placed, and in how
    // many rounds one of them heard someone.
    let play = |seed: u64| {
        let (mut rounds, mut placed, mut heard) = (0, 0, 0);
        let mut client = Client::bomb_rounds_on(Map::Viaduct, 5, 4, true, seed, true);
        let (mut most, mut warned) = (0, false);
        let mut number = 1;
        for _ in 0..(400.0 / TICK) as usize {
            client.advance(TICK, Keys::default());
            let now = client.game.rounds.as_ref().unwrap();
            if now.number != number || now.phase == Phase::Over {
                rounds += 1;
                placed += most;
                heard += warned as usize;
                (most, warned, number) = (0, false, now.number);
                if now.phase == Phase::Over {
                    break;
                }
            }
            most = most.max(client.game.sensors.len());
            warned |= client.game.sensors.iter().any(|s| s.heard.is_some());
        }
        [rounds, placed, heard]
    };
    // One match alone says little.
    let mut sum = [0; 3];
    std::thread::scope(|scope| {
        let matches: Vec<_> = (77..83)
            .map(|seed| scope.spawn(move || play(seed)))
            .collect();
        for one in matches {
            let one = one.join().unwrap();
            sum = std::array::from_fn(|i| sum[i] + one[i]);
        }
    });
    let [rounds, placed, heard] = sum;
    println!("LAB {rounds} rounds, {placed} sensors, warned in {heard}");
    assert!(rounds >= 24 && placed * 2 >= rounds && heard * 5 >= rounds);
}

#[test]
fn defenders_can_reach_those_who_wait_outside() {
    for map in [Map::Depot, Map::Viaduct, Map::Cistern] {
        let level = map.load();
        let nav = Nav::build(&level);
        let start = std::time::Instant::now();
        let tactics = Tactics::new(1, 10, &level, &nav);
        println!("LAB {map:?} planned in {:?}", start.elapsed());
        let sites = &level.objective.as_ref().unwrap().sites;
        assert_eq!(tactics.answers.len(), 2 * 6);
        for throw in &tactics.answers {
            let gather = sites[throw.site].gather.iter();
            let hurt =
                gather.filter(|g| sim::grenade::blast_damage(g.distance(throw.lands)) > 25.0);
            let hurt = hurt.count();
            println!(
                "LAB {map:?} {:?} from {} reaches {hurt}",
                throw.kind, throw.from
            );
            assert!(hurt >= 1, "{throw:?}");
        }
    }
}

#[test]
fn defending_bots_throw_at_a_crowd() {
    let mut thrown = 0;
    let mut client = Client::bomb_rounds_on(Map::Depot, 5, 4, false, 31, true);
    let mut seen = Vec::new();
    for _ in 0..(400.0 / TICK) as usize {
        client.advance(TICK, Keys::default());
        let game = &client.game;
        for grenade in &game.flying {
            let defends = !game.is_attacker(grenade.owner);
            if grenade.kind == Kind::Blast && defends && !seen.contains(&grenade.id) {
                seen.push(grenade.id);
                thrown += 1;
            }
        }
        if game.is_over() {
            break;
        }
    }
    println!("LAB {thrown} blasts from defenders");
    assert!(thrown >= 3);
}
