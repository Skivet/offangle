//! Turns raw input at any frame rate into fixed ticks, without adding delay.
//!
//! Every frame also simulates the unfinished tick, so movement and shots
//! appear at once. The full tick later repeats that work with the same
//! inputs and times, and therefore arrives at the same shots.

use crate::game::{Game, Input, Shot, Trigger, step};
use crate::movement::{self, wish_dir};
use crate::rifle::{ACCURATE_SPEED, Aim};
use crate::{TICK, Tuning, World};

const MAX_PITCH: f32 = 89.0;
/// After a long hitch, slow down rather than simulate a burst of ticks.
const MAX_FRAME_TIME: f32 = 0.1;

/// Movement keys as they are right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keys {
    pub forward: f32,
    pub side: f32,
    pub jump: bool,
    pub duck: bool,
    pub walk: bool,
}

pub struct Client {
    pub world: World,
    pub tuning: Tuning,
    /// The last full tick.
    pub game: Game,
    pub aim: Aim,
    /// How long the last stop took to become accurate; zero before the first.
    pub last_stop_ms: f32,

    /// Time not yet covered by a full tick.
    leftover: f32,
    jump_pressed: bool,
    reload_pressed: bool,
    trigger: Option<Trigger>,
    aims: Vec<(f32, Aim)>,
    next_shot: u32,
    braking_ticks: Option<u32>,
    #[cfg(test)]
    confirmed: Vec<Shot>,
}

impl Client {
    pub fn new(world: World, game: Game) -> Self {
        Self {
            world,
            tuning: Tuning::default(),
            game,
            aim: Aim::default(),
            last_stop_ms: 0.0,
            leftover: 0.0,
            jump_pressed: false,
            reload_pressed: false,
            trigger: None,
            aims: Vec::new(),
            next_shot: 0,
            braking_ticks: None,
            #[cfg(test)]
            confirmed: Vec::new(),
        }
    }

    /// Turns the view, in degrees right and up.
    pub fn look(&mut self, right: f32, up: f32) {
        let limit = MAX_PITCH.to_radians();
        self.aim.yaw = (self.aim.yaw - right.to_radians()).rem_euclid(std::f32::consts::TAU);
        self.aim.pitch = (self.aim.pitch + up.to_radians()).clamp(-limit, limit);
    }

    pub fn press_jump(&mut self) {
        self.jump_pressed = true;
    }

    pub fn press_reload(&mut self) {
        self.reload_pressed = true;
    }

    pub fn press_trigger(&mut self) {
        match &mut self.trigger {
            Some(trigger) => trigger.until = f32::INFINITY,
            None => {
                self.trigger = Some(Trigger {
                    from: self.leftover,
                    until: f32::INFINITY,
                    click_aim: Some(self.aim),
                });
            }
        }
    }

    pub fn release_trigger(&mut self) {
        if let Some(trigger) = &mut self.trigger {
            trigger.until = trigger.until.min(self.leftover);
        }
    }

    /// Runs one frame. Returns the game as of this instant and any shots that
    /// haven't been returned before.
    pub fn advance(&mut self, delta: f32, keys: Keys) -> (Game, Vec<Shot>) {
        self.leftover += delta.min(MAX_FRAME_TIME);
        self.aims.push((self.leftover, self.aim));
        let mut new_shots = Vec::new();

        while self.leftover >= TICK {
            let input = self.input(keys);
            let (game, shots) = step(&self.world, &self.tuning, &self.game, &input, TICK);
            self.game = game;
            self.measure_stop(&input.movement);
            #[cfg(test)]
            self.confirmed.extend(&shots);
            self.keep_new(&shots, &mut new_shots);

            self.leftover -= TICK;
            self.jump_pressed = false;
            self.reload_pressed = false;
            self.trigger = self
                .trigger
                .filter(|t| t.until == f32::INFINITY)
                .map(|t| Trigger {
                    from: 0.0,
                    click_aim: None,
                    ..t
                });
            self.aims.retain(|(time, _)| *time >= TICK);
            self.aims.iter_mut().for_each(|(time, _)| *time -= TICK);
        }

        let input = self.input(keys);
        let (now, shots) = step(&self.world, &self.tuning, &self.game, &input, self.leftover);
        self.keep_new(&shots, &mut new_shots);
        (now, new_shots)
    }

    fn keep_new(&mut self, shots: &[Shot], new_shots: &mut Vec<Shot>) {
        for shot in shots.iter().filter(|s| s.number >= self.next_shot) {
            new_shots.push(*shot);
        }
        if let Some(last) = shots.last() {
            self.next_shot = self.next_shot.max(last.number + 1);
        }
    }

    fn input(&self, keys: Keys) -> Input {
        Input {
            movement: movement::Input {
                forward: keys.forward,
                side: keys.side,
                yaw: self.aim.yaw,
                jump_pressed: self.jump_pressed,
                jump_held: keys.jump,
                duck: keys.duck,
                walk: keys.walk,
            },
            trigger: self.trigger,
            reload: self.reload_pressed,
            aims: self.aims.clone(),
        }
    }

    /// Times how long it takes to become accurate after releasing or
    /// reversing the movement keys.
    fn measure_stop(&mut self, input: &movement::Input) {
        let player = &self.game.player;
        let accurate = player.speed() <= self.tuning.max_speed * ACCURATE_SPEED;
        let braking = player.on_ground && wish_dir(input).dot(player.vel) <= 0.0;
        self.braking_ticks = match (self.braking_ticks, accurate) {
            (Some(ticks), true) => {
                self.last_stop_ms = (ticks + 1) as f32 * TICK * 1000.0;
                None
            }
            (ticks, false) if braking => Some(ticks.unwrap_or(0) + 1),
            _ => None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena;

    /// Shots shown early must be exactly the shots that later count: same
    /// aim, same bullet, none missing and none invented.
    #[test]
    fn shots_shown_early_match_the_confirmed_ones() {
        let mut seed = 0x1234_5678_9ABC_DEF1u64;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        for moving in [false, true] {
            for max_frame in [0.0025, 0.007, 0.03] {
                let game = Game::new(arena::SPAWN, arena::targets());
                let mut client = Client::new(arena::gray_room(), game);
                let (mut shown, mut held) = (Vec::new(), false);
                let mut keys = Keys::default();
                for _ in 0..12_000 {
                    client.look((random() - 0.5) * 3.0, (random() - 0.5) * 0.5);
                    if random() < 0.06 {
                        held = !held;
                        if held {
                            client.press_trigger()
                        } else {
                            client.release_trigger()
                        }
                        client.look((random() - 0.5) * 3.0, 0.0);
                    }
                    if random() < 0.002 {
                        client.press_reload();
                    }
                    if moving && random() < 0.1 {
                        keys.forward = (random() * 3.0).floor() - 1.0;
                        keys.side = (random() * 3.0).floor() - 1.0;
                        keys.jump = random() < 0.3;
                    }
                    shown.extend(client.advance(0.0005 + random() * max_frame, keys).1);
                }
                client.release_trigger();
                shown.extend(client.advance(TICK, keys).1);

                assert!(shown.len() > 40, "{}", shown.len());
                assert_eq!(shown.len(), client.confirmed.len());
                for (i, (early, late)) in shown.iter().zip(&client.confirmed).enumerate() {
                    assert_eq!((early.number, late.number), (i as u32, i as u32));
                    assert_eq!(early.aim, late.aim, "shot {i}");
                    if !moving {
                        assert_eq!(early, late);
                    }
                }
            }
        }
    }

    #[test]
    fn a_click_fires_on_the_same_frame_with_the_aim_it_had() {
        let mut client = Client::new(arena::gray_room(), Game::new(arena::SPAWN, vec![]));
        client.advance(0.0011, Keys::default());
        client.look(5.0, 0.0);
        let clicked = client.aim;
        client.press_trigger();
        client.release_trigger();
        client.look(40.0, 0.0);
        let (_, shots) = client.advance(0.0011, Keys::default());
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].aim, clicked);
    }
}
