//! Whoever clicks first wins, even if the click arrives later.

use sim::game::{Act, Cut, Input, Press, Slot, Trigger, YOU, step};
use sim::rifle::{Aim, Weapon};
use sim::{Game, Level, Map, Shot, State, TICK, Tuning, Vec3};

const FRIEND: usize = 0;
const ENEMY: usize = 1;

struct Duel {
    level: Level,
    tuning: Tuning,
    game: Game,
    aims: [Aim; 2],
    leads: [f32; 2],
    shots: Vec<Shot>,
}

/// Two people with one hit left, who aim at each other over this distance.
fn duel(leads: [f32; 2], slot: Slot, distance: f32) -> Duel {
    let level = Map::Yard.load();
    let mut game = Game::deathmatch(&level, 2, 600.0);
    let at = Vec3::new(-560.0, 0.05, -900.0);
    let spots = [at, at + Vec3::X * distance];
    let mut aims = [Aim::default(); 2];
    for who in 0..2 {
        aims[who] = Aim::towards(spots[1 - who] - spots[who] - Vec3::Y * 18.0);
        let fighter = &mut game.fighters[who];
        fighter.body = State::at(spots[who]);
        fighter.main = Some(Weapon::new(sim::gun::Gun::Rifle));
        fighter.slot = slot;
        fighter.health = 1.0;
        fighter.aim = aims[who];
    }
    let mut duel = Duel {
        level,
        tuning: Tuning::default(),
        game,
        aims,
        leads,
        shots: Vec::new(),
    };
    // Until the protection after arriving is over.
    for _ in 0..250 {
        duel.tick([None; 2]);
    }
    duel
}

impl Duel {
    /// Runs a tick in which some of them click, at this part of it.
    fn tick(&mut self, clicks: [Option<f32>; 2]) {
        let inputs: Vec<Input> = (0..2)
            .map(|who| {
                let mut input = Input {
                    lead: self.leads[who],
                    aims: vec![(0.0, self.aims[who])],
                    ..Input::default()
                };
                input.movement.yaw = self.aims[who].yaw;
                let Some(at) = clicks[who].map(|part| part * TICK) else {
                    return input;
                };
                input.shown = true;
                if self.game.fighters[who].slot == Slot::Knife {
                    input.presses.push(Press {
                        at,
                        aim: self.aims[who],
                        act: Act::Swing(Cut::Slash),
                    });
                } else {
                    input.trigger = Some(Trigger {
                        from: at,
                        until: at,
                        click_aim: Some(self.aims[who]),
                    });
                }
                input
            })
            .collect();
        let (game, shots) = step(&self.level, &self.tuning, &self.game, &inputs, TICK);
        self.game = game;
        self.shots.extend(shots);
    }

    fn alive(&self) -> [bool; 2] {
        [FRIEND, ENEMY].map(|i| self.game.fighters[i].is_alive())
    }

    /// Runs until someone is dead and returns how many ticks that took.
    fn until_death(&mut self) -> usize {
        for ticks in 0..60 {
            if self.alive() != [true; 2] {
                return ticks;
            }
            self.tick([None; 2]);
        }
        panic!("nobody died");
    }
}

#[test]
fn without_a_server_nothing_waits() {
    let mut duel = duel([0.0; 2], Slot::Main, 260.0);
    duel.tick([Some(0.5), Some(0.6)]);
    assert_eq!(duel.alive(), [true, false]);
    assert!(duel.shots[0].hit.is_some_and(|h| h.killed));
    assert!(duel.game.landed.is_empty());
}

#[test]
fn an_earlier_click_wins_though_it_arrives_later() {
    // The enemy is 40 ms behind. They click 5 ms earlier.
    let mut duel = duel([0.01, 0.05], Slot::Main, 260.0);
    duel.tick([Some(0.0), None]);
    assert_eq!(duel.alive(), [true; 2], "the kill waits");
    assert!(duel.shots[0].hit.is_some_and(|h| !h.killed));
    for _ in 0..3 {
        duel.tick([None; 2]);
    }
    duel.tick([None, Some(0.48)]);
    assert_eq!(duel.alive(), [false, true]);
    for _ in 0..20 {
        duel.tick([None; 2]);
    }
    assert_eq!(duel.alive(), [false, true], "nobody trades");
    assert_eq!(duel.game.fighters[FRIEND].kills, 0);
}

#[test]
fn a_later_click_loses_but_is_heard() {
    let mut duel = duel([0.01, 0.05], Slot::Main, 260.0);
    duel.tick([Some(0.0), None]);
    for _ in 0..5 {
        duel.tick([None; 2]);
    }
    assert_eq!(duel.alive(), [true, false], "dies 40 ms after the shot");
    assert_eq!(duel.game.fighters[FRIEND].kills, 1);
    // They clicked 9 ms after losing, and couldn't know yet.
    duel.tick([None, Some(0.27)]);
    assert_eq!(duel.shots.len(), 2);
    assert!(duel.shots[1].hit.is_none());
    assert_eq!(duel.alive(), [true, false]);
    let late = duel.game.fighters[ENEMY].late_by.unwrap();
    assert!((late - 0.009).abs() < 0.001, "{late}");
    // Once they know, there is nothing left to hear.
    let sees = duel.game.seen_by(ENEMY).fighters[YOU].late_by;
    assert!(sees.is_some());
}

#[test]
fn the_kill_is_reported_once_it_is_certain() {
    let mut duel = duel([0.0, 0.02], Slot::Main, 260.0);
    duel.tick([Some(0.0), None]);
    let mut landed = Vec::new();
    for _ in 0..10 {
        duel.tick([None; 2]);
        landed.extend(duel.game.landed.clone());
    }
    assert_eq!(landed.len(), 1);
    let (by, hit) = landed[0];
    assert!(by == FRIEND && hit.killed && hit.damage > 0.0);
}

#[test]
fn a_bad_connection_holds_nothing_up_for_long() {
    let mut duel = duel([0.0, 0.25], Slot::Main, 260.0);
    duel.tick([Some(0.0), None]);
    let ticks = duel.until_death();
    assert!((ticks as f32 * TICK) < 0.055, "{ticks} ticks");
}

#[test]
fn someone_closer_never_makes_a_kill_wait() {
    let mut duel = duel([0.08, 0.01], Slot::Main, 260.0);
    duel.tick([Some(0.0), None]);
    assert_eq!(duel.alive(), [true, false]);
}

#[test]
fn knives_follow_the_same_rule() {
    let mut early = duel([0.01, 0.05], Slot::Knife, 50.0);
    early.tick([Some(0.0), None]);
    assert_eq!(early.alive(), [true; 2]);
    for _ in 0..4 {
        early.tick([None; 2]);
    }
    early.tick([None, Some(0.0)]);
    assert_eq!(early.alive(), [false, true]);

    // A knife against a gun, within one tick.
    let mut mixed = duel([0.0; 2], Slot::Knife, 50.0);
    mixed.game.fighters[ENEMY].slot = Slot::Main;
    mixed.tick([Some(0.2), Some(0.7)]);
    assert_eq!(mixed.alive(), [true, false]);
}
