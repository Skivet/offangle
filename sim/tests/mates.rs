//! Hurting teammates: only in competitive rounds, and less than enemies.

use sim::game::{Input, Slot, Trigger, step};
use sim::grenade::{Grenade, Kind};
use sim::gun::Gun;
use sim::mates::{BLAST_SHARE, BULLET_SHARE, KILL_COST};
use sim::rifle::{Aim, Weapon};
use sim::rounds::Phase;
use sim::{Client, Game, Keys, Level, Map, State, TICK, Tuning, Vec3};

/// Fighters 0 and 1 are a team, 2 and 3 are their enemies.
struct Scene {
    level: Level,
    game: Game,
    /// An open spot, and a way that is free for a while.
    spot: Vec3,
    way: Vec3,
}

impl Scene {
    fn new(competitive: bool) -> Self {
        let level = Map::Depot.load();
        let game = Game::bomb_rounds(&level, 2, 4, competitive);
        let spot = level.objective.as_ref().unwrap().sites[0].plant;
        let free = |way: &Vec3| {
            [4.0, 40.0, 70.0].into_iter().all(|height| {
                let from = spot + Vec3::Y * height;
                level.world.is_clear(from, from + *way * 260.0)
            })
        };
        let ways = (0..16).map(|i| turned(i as f32 / 16.0));
        let way = ways.into_iter().find(free).expect("a free way");
        let mut scene = Self {
            level,
            game,
            spot,
            way,
        };
        while scene.phase() != Phase::Live {
            scene.tick(&vec![Input::default(); 4]);
        }
        scene
    }

    fn phase(&self) -> Phase {
        self.game.rounds.as_ref().unwrap().phase
    }

    fn tick(&mut self, inputs: &[Input]) {
        self.game = step(&self.level, &Tuning::default(), &self.game, inputs, TICK).0;
        self.game.end_tick(&self.level);
    }

    /// Puts people in a line, at these distances from the spot.
    fn line_up(&mut self, places: &[(usize, f32)]) {
        for &(who, distance) in places {
            self.game.fighters[who].body = State::at(self.spot + self.way * distance);
            self.game.fighters[who].slot = Slot::Pistol;
        }
    }

    /// One click with the pistol at chest height along the line.
    fn shoot(&mut self, who: usize) {
        let aim = Aim::towards(self.way * 100.0 - Vec3::Y * 18.0);
        self.game.fighters[who].aim = aim;
        let mut inputs = vec![Input::default(); 4];
        inputs[who].trigger = Some(Trigger {
            from: 0.0,
            until: f32::INFINITY,
            click_aim: Some(aim),
        });
        let before = self.game.fighters[who].shots_fired;
        while self.game.fighters[who].shots_fired == before {
            self.tick(&inputs);
        }
        for _ in 0..20 {
            self.tick(&vec![Input::default(); 4]);
        }
    }

    fn lost(&self, who: usize) -> f32 {
        100.0 - self.game.fighters[who].health
    }

    fn blast(&mut self, owner: usize) {
        let body = State::at(self.spot + self.way * 80.0);
        let space = self.game.space(&self.level.world);
        let mut grenade = Grenade::throw(
            space,
            Kind::Blast,
            &body,
            Aim {
                yaw: 0.0,
                pitch: -1.5,
            },
            0.0,
        );
        grenade.owner = owner;
        self.game.flying.push(grenade);
        for _ in 0..(4.0 / TICK) as usize {
            self.tick(&vec![Input::default(); 4]);
        }
    }
}

fn turned(share: f32) -> Vec3 {
    let (sin, cos) = (share * std::f32::consts::TAU).sin_cos();
    Vec3::new(cos, 0.0, sin)
}

#[test]
fn bullets_stop_at_teammates_only_in_competitive_rounds() {
    let places = [(0, 0.0), (1, 60.0), (2, 120.0)];
    let mut casual = Scene::new(false);
    casual.line_up(&places);
    casual.shoot(0);
    assert_eq!(casual.lost(1), 0.0);
    let full = casual.lost(2);
    assert!(full > 10.0, "{full}");

    let mut scene = Scene::new(true);
    scene.line_up(&places);
    scene.shoot(0);
    assert_eq!(scene.lost(2), 0.0, "went through a teammate");
    let share = scene.lost(1) / full;
    assert!((share - BULLET_SHARE).abs() < 0.05, "{share}");

    // The same from the other side is an enemy, who gets all of it.
    let mut scene = Scene::new(true);
    scene.line_up(&[(3, 0.0), (1, 60.0), (2, 120.0)]);
    scene.shoot(3);
    assert!(scene.lost(1) / full > 0.9);
}

#[test]
fn people_inside_each_other_shoot_past_each_other() {
    for apart in [0.0, 10.0, 30.0] {
        let mut scene = Scene::new(true);
        scene.line_up(&[(0, 0.0), (1, apart), (2, 120.0)]);
        scene.shoot(0);
        assert_eq!(scene.lost(1), 0.0, "{apart} apart");
        assert!(scene.lost(2) > 10.0, "{apart} apart");
    }
}

#[test]
fn killing_a_teammate_costs_points_and_counts_for_nothing() {
    let mut scene = Scene::new(true);
    scene.line_up(&[(0, 0.0), (1, 60.0)]);
    scene.game.fighters[0].points = 1000;
    scene.game.fighters[1].health = 1.0;
    scene.shoot(0);
    let killer = &scene.game.fighters[0];
    assert!(!scene.game.fighters[1].is_alive());
    assert_eq!((killer.kills, killer.points), (0, 1000 - KILL_COST));
    // Nobody owes anything.
    let mut scene = Scene::new(true);
    scene.line_up(&[(0, 0.0), (1, 60.0)]);
    scene.game.fighters[0].points = 100;
    scene.game.fighters[1].health = 1.0;
    scene.shoot(0);
    assert_eq!(scene.game.fighters[0].points, 0);
}

#[test]
fn blasts_hurt_teammates_half_as_much() {
    let hurt = |competitive: bool, owner: usize| {
        let mut scene = Scene::new(competitive);
        scene.line_up(&[(1, 200.0)]);
        scene.blast(owner);
        scene.lost(1)
    };
    let full = hurt(true, 2);
    assert!(full > 5.0, "{full}");
    assert!((hurt(true, 0) / full - BLAST_SHARE).abs() < 0.02);
    assert_eq!(hurt(false, 0), 0.0);
}

#[test]
fn nobody_gets_hurt_once_the_round_is_decided() {
    let mut scene = Scene::new(true);
    scene.line_up(&[(0, 0.0), (1, 60.0)]);
    for enemy in [2, 3] {
        scene.game.fighters[enemy].health = 0.0;
    }
    scene.tick(&vec![Input::default(); 4]);
    assert_eq!(scene.phase(), Phase::After);
    scene.shoot(0);
    assert_eq!(scene.lost(1), 0.0);
}

/// Bots watch where their teammates are.
#[test]
fn bots_rarely_hurt_each_other() {
    let matches: Vec<_> = (0..4u64)
        .map(|seed| {
            std::thread::spawn(move || {
                let map = [Map::Depot, Map::Viaduct][seed as usize % 2];
                let mut client = Client::bomb_rounds_on(map, 5, 8, true, seed, true);
                let mut before = client.game.clone();
                let mut lost = [0.0f32; 3];
                let mut kills = [0u32; 2];
                for _ in 0..(300.0 / TICK) as usize {
                    client.advance(TICK, Keys::default());
                    let game = &client.game;
                    for (i, (was, is)) in before.fighters.iter().zip(&game.fighters).enumerate() {
                        let Some(hurt) = is.last_hurt.filter(|_| is.health < was.health) else {
                            continue;
                        };
                        let mate = game.are_mates(hurt.by, i);
                        let shot = game.time - game.fighters[hurt.by].last_shot_at < 0.02;
                        let kind = if !mate {
                            0
                        } else if shot {
                            1
                        } else {
                            2
                        };
                        lost[kind] += was.health - is.health;
                        kills[mate as usize] += !is.is_alive() as u32;
                    }
                    before = game.clone();
                }
                (lost, kills)
            })
        })
        .collect();
    let (mut lost, mut kills) = ([0.0f32; 3], [0u32; 2]);
    for one in matches {
        let (l, k) = one.join().unwrap();
        (0..3).for_each(|i| lost[i] += l[i]);
        (0..2).for_each(|i| kills[i] += k[i]);
    }
    println!(
        "LAB enemies lost {:.0}, teammates by bullets {:.0}, by blasts {:.0}; kills {kills:?}",
        lost[0], lost[1], lost[2]
    );
    // Without looking out for each other it is 3 %.
    assert!(lost[1] + lost[2] < lost[0] * 0.01, "{lost:?}");
    assert!(kills[1] * 40 <= kills[0], "{kills:?}");
}

/// Two pistol shots, then a blast, and what the shooter may know of it when.
#[test]
fn the_dead_learn_how_much_damage_they_did() {
    for competitive in [false, true] {
        let mut scene = Scene::new(competitive);
        scene.line_up(&[(0, 0.0), (2, 60.0)]);
        scene.shoot(0);
        scene.line_up(&[(0, 0.0), (2, 60.0)]);
        scene.shoot(0);
        let dealt = scene.game.fighters[0].dealt.clone();
        let before = dealt[0].damage;
        assert_eq!(dealt.len(), 1);
        assert_eq!((dealt[0].to, dealt[0].hits, dealt[0].killed), (2, 2, false));
        assert!((dealt[0].damage - scene.lost(2)).abs() < 0.01);
        assert!(!scene.game.knows_damage(0), "still alive");

        scene.game.fighters[2].health = 3.0;
        scene.line_up(&[(2, 110.0), (0, 900.0)]);
        scene.blast(0);
        let dealt = &scene.game.fighters[0].dealt;
        // Only what there was left to lose.
        let total = dealt.iter().find(|d| d.to == 2).unwrap();
        assert!(total.killed && total.hits == 3, "{total:?}");
        assert!((total.damage - before - 3.0).abs() < 0.01, "{total:?}");

        scene.game.fighters[0].health = 0.0;
        assert_eq!(scene.phase(), Phase::Live);
        assert_eq!(scene.game.knows_damage(0), !competitive);
        scene.game.fighters[3].health = 0.0;
        scene.tick(&vec![Input::default(); 4]);
        assert_eq!(scene.phase(), Phase::After);
        assert!(scene.game.knows_damage(0));
        while scene.phase() != Phase::Freeze {
            scene.tick(&vec![Input::default(); 4]);
        }
        assert!(scene.game.fighters[0].dealt.is_empty());
    }
}

#[test]
fn the_heavy_sniper_goes_through_a_teammate_into_an_enemy() {
    let mut scene = Scene::new(true);
    scene.line_up(&[(0, 0.0), (1, 60.0), (2, 120.0)]);
    let shooter = &mut scene.game.fighters[0];
    (shooter.main, shooter.slot) = (Some(Weapon::new(Gun::Sniper)), Slot::Main);
    // Up, or the shot would go wide.
    shooter.body.sights = 1.0;
    scene.shoot(0);
    let (mate, enemy) = (scene.lost(1), scene.lost(2));
    println!("teammate lost {mate}, the enemy behind {enemy}");
    assert!(mate > 20.0 && mate < 60.0, "{mate}");
    assert!(enemy > 60.0, "{enemy}");
}
