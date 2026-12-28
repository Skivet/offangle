//! Turns raw input at any frame rate into fixed ticks, without adding delay.
//!
//! Every frame also simulates the unfinished tick, so movement and shots
//! appear at once. The full tick later repeats that work with the same
//! inputs and times, and therefore arrives at the same shots.

use crate::arena::{self, Level};
use crate::bot::Bot;
use crate::depot::depot;
use crate::game::{Act, Game, Input, Press, Shot, Slot, Trigger, YOU, step};
use crate::grenade::Grenade;
use crate::movement::{self, wish_dir};
use crate::nav::Nav;
use crate::rifle::{ACCURATE_SPEED, Aim};
use crate::tactics::Tactics;
use crate::tuning::BotSkill;
use crate::{TICK, Tuning};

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
    /// Plants and defuses.
    pub using: bool,
}

pub struct Client {
    pub level: Level,
    pub tuning: Tuning,
    pub bot_skill: BotSkill,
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
    presses: Vec<Press>,
    /// What you were holding in the last frame.
    slot: Slot,
    last_slot: Slot,
    /// The buttons holding back a grenade: throw and drop.
    pin: [bool; 2],
    pin_strength: f32,
    next_shot: Vec<u32>,
    nav: Option<Nav>,
    bots: Vec<Bot>,
    /// The fighter controlled by the first bot. 0 means everyone is a bot and
    /// you only watch.
    first_bot: usize,
    pub tactics: Option<Tactics>,
    /// What each bot decided to do for the whole current tick.
    bot_inputs: Vec<Input>,
    braking_ticks: Option<u32>,
    #[cfg(test)]
    confirmed: Vec<Shot>,
}

impl Client {
    pub fn practice() -> Self {
        let level = arena::practice();
        let game = Game::practice(&level);
        Self::new(level, game, None)
    }

    /// `seed` makes the bots behave differently every match.
    pub fn deathmatch(bots: usize, seconds: f64, seed: u64) -> Self {
        let level = arena::yard();
        let game = Game::deathmatch(&level, bots + 1, seconds);
        let nav = Nav::build(&level);
        let mut client = Self::new(level, game, Some(nav));
        client.bots = (1..=bots as u64)
            .map(|i| Bot::new(seed.wrapping_mul(1000) + i))
            .collect();
        client.think();
        client
    }

    /// Practice on the bomb map, to learn its throws.
    pub fn throw_practice() -> Self {
        let level = depot();
        let mut game = Game::practice(&level);
        game.arrive(YOU, level.spawns[0]);
        Self::new(level, game, None)
    }

    /// With `watch`, a bot plays for you as well.
    pub fn bomb_rounds(team_size: usize, first_to: u32, seed: u64, watch: bool) -> Self {
        let level = depot();
        let game = Game::bomb_rounds(&level, team_size, first_to);
        let nav = Nav::build(&level);
        let mut client = Self::new(level, game, Some(nav));
        client.first_bot = !watch as usize;
        client.bots = (client.first_bot as u64..team_size as u64 * 2)
            .map(|i| Bot::new(seed.wrapping_mul(1000) + i))
            .collect();
        client.tactics = Some(Tactics::new(seed, team_size * 2, client.first_bot));
        client.think();
        client
    }

    /// Tells the bots on your team which site to attack or defend.
    pub fn call_site(&mut self, site: usize) {
        if let Some(tactics) = &mut self.tactics {
            tactics.call(site, &self.level, &self.game);
        }
    }

    pub fn drop_bomb(&mut self) {
        self.act(Act::DropBomb);
    }

    fn new(level: Level, game: Game, nav: Option<Nav>) -> Self {
        Self {
            level,
            tuning: Tuning::default(),
            bot_skill: BotSkill::default(),
            aim: game.fighters[YOU].aim,
            last_stop_ms: 0.0,
            leftover: 0.0,
            jump_pressed: false,
            reload_pressed: false,
            trigger: None,
            aims: Vec::new(),
            presses: Vec::new(),
            slot: Slot::Rifle,
            last_slot: Slot::Rifle,
            pin: [false; 2],
            pin_strength: 1.0,
            next_shot: vec![0; game.fighters.len()],
            nav,
            bots: Vec::new(),
            first_bot: 1,
            tactics: None,
            bot_inputs: Vec::new(),
            braking_ticks: None,
            game,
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

    /// The main button: fires, or uses whatever is in hand.
    pub fn press_trigger(&mut self) {
        match self.slot {
            Slot::PortalGun => return self.act(Act::Portal(0)),
            Slot::Grenade(_) => return self.pull_pin(0),
            Slot::Rifle => {}
        }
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
        self.let_go(0);
    }

    /// The other button: the second portal, or a soft throw.
    pub fn press_alternate(&mut self) {
        match self.slot {
            Slot::PortalGun => self.act(Act::Portal(1)),
            Slot::Grenade(_) => self.pull_pin(1),
            Slot::Rifle => {}
        }
    }

    pub fn release_alternate(&mut self) {
        self.let_go(1);
    }

    /// Shoots a portal without switching to the portal gun.
    pub fn quick_portal(&mut self, end: usize) {
        self.act(Act::Portal(end));
    }

    pub fn switch_to(&mut self, slot: Slot) {
        self.pin = [false; 2];
        if slot != self.slot {
            self.act(Act::Switch(slot));
        }
    }

    pub fn switch_back(&mut self) {
        self.switch_to(self.last_slot);
    }

    fn act(&mut self, act: Act) {
        self.presses.push(Press {
            at: self.leftover,
            aim: self.aim,
            act,
        });
    }

    fn pull_pin(&mut self, button: usize) {
        self.pin[button] = true;
        self.pin_strength = match self.pin {
            [true, true] => 0.6,
            [true, false] => 1.0,
            _ => 0.25,
        };
    }

    /// The grenade leaves the hand when the last button is released.
    fn let_go(&mut self, button: usize) {
        if self.pin[button] {
            self.pin[button] = false;
            if self.pin == [false; 2] {
                self.act(Act::Throw(self.pin_strength));
            }
        }
    }

    pub fn is_pin_pulled(&self) -> bool {
        self.pin != [false; 2]
    }

    /// Where the grenade in hand would fly if released now.
    pub fn preview_throw(&self, now: &Game) -> Vec<glam::Vec3> {
        let Slot::Grenade(kind) = self.slot else {
            return Vec::new();
        };
        let you = &now.fighters[YOU];
        let space = now.space(&self.level.world);
        Grenade::throw(space, kind, &you.body, you.aim, self.pin_strength).preview(space)
    }

    /// Runs one frame. Returns the game as of this instant and any shots that
    /// haven't been returned before.
    pub fn advance(&mut self, delta: f32, keys: Keys) -> (Game, Vec<Shot>) {
        if self.game.is_over() {
            return (self.game.clone(), Vec::new());
        }
        self.leftover += delta.min(MAX_FRAME_TIME);
        self.aims.push((self.leftover, self.aim));
        let mut new_shots = Vec::new();

        while self.leftover >= TICK {
            let inputs = self.inputs(keys);
            let (game, shots) = step(&self.level, &self.tuning, &self.game, &inputs, TICK);
            self.game = game;
            self.measure_stop(&inputs[YOU].movement);
            #[cfg(test)]
            self.confirmed.extend(shots.iter().cloned());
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
            self.presses.clear();
            self.finish_tick();
        }

        let inputs = self.inputs(keys);
        let (now, shots) = step(
            &self.level,
            &self.tuning,
            &self.game,
            &inputs,
            self.leftover,
        );
        self.keep_new(&shots, &mut new_shots);
        let slot = now.fighters[YOU].slot;
        if slot != self.slot {
            self.last_slot = self.slot;
            self.slot = slot;
            self.pin = [false; 2];
        }
        (now, new_shots)
    }

    fn finish_tick(&mut self) {
        let was_alive = self.game.fighters[YOU].is_alive();
        let round = self.game.rounds.as_ref().map(|r| r.number);
        // A portal turned the view; carry on from there.
        let turn = self.game.fighters[YOU].body.turn;
        if turn != Aim::default() {
            self.aim = self.aim.turned(turn);
            self.aims
                .iter_mut()
                .for_each(|(_, aim)| *aim = aim.turned(turn));
        }
        self.game.end_tick(&self.level);
        let you = &self.game.fighters[YOU];
        let new_round = self.game.rounds.as_ref().map(|r| r.number) != round;
        if new_round || !was_alive && you.is_alive() {
            // Face the way the spawn point does, and forget held triggers.
            self.aim = you.aim;
            self.aims = vec![(self.leftover, self.aim)];
            self.trigger = None;
            self.pin = [false; 2];
        }
        if self.first_bot == 0 {
            self.aim = self.game.fighters[YOU].aim;
        }
        self.think();
    }

    fn think(&mut self) {
        let Some(nav) = &self.nav else { return };
        let (level, tuning, skill, game) = (&self.level, &self.tuning, &self.bot_skill, &self.game);
        if let Some(tactics) = &mut self.tactics {
            tactics.update(level, game);
        }
        let (tactics, first) = (&self.tactics, self.first_bot);
        let bots = self.bots.iter_mut().enumerate();
        self.bot_inputs = bots
            .map(|(i, bot)| {
                let order = tactics.as_ref().map(|t| t.order(first + i, level, game));
                bot.think(first + i, level, nav, tuning, skill, game, order.as_ref())
            })
            .collect();
    }

    fn keep_new(&mut self, shots: &[Shot], new_shots: &mut Vec<Shot>) {
        for shot in shots {
            let next = &mut self.next_shot[shot.shooter];
            if shot.number >= *next {
                *next = shot.number + 1;
                new_shots.push(shot.clone());
            }
        }
    }

    fn inputs(&self, keys: Keys) -> Vec<Input> {
        let yours = (self.first_bot == 1).then(|| self.input(keys));
        yours
            .into_iter()
            .chain(self.bot_inputs.iter().cloned())
            .collect()
    }

    fn input(&self, keys: Keys) -> Input {
        Input {
            movement: movement::Input {
                forward: keys.forward,
                side: keys.side,
                yaw: self.aim.yaw,
                pitch: self.aim.pitch,
                jump_pressed: self.jump_pressed,
                jump_held: keys.jump,
                duck: keys.duck,
                walk: keys.walk,
            },
            trigger: self.trigger,
            reload: self.reload_pressed,
            using: keys.using,
            presses: self.presses.clone(),
            aims: self.aims.clone(),
        }
    }

    /// Times how long it takes to become accurate after releasing or
    /// reversing the movement keys.
    fn measure_stop(&mut self, input: &movement::Input) {
        let player = &self.game.fighters[YOU].body;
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
                let mut client = Client::practice();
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
        let mut client = Client::practice();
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

    /// The same promise while running through portals and spraying, which
    /// turns the view in the middle of ticks.
    #[test]
    fn shots_through_portals_shown_early_match_the_confirmed_ones() {
        let mut client = Client::practice();
        let mut random = crate::random::Rng::new(9);
        // A loop: in through the south wall, out of the east wall, and so on.
        for (end, yaw) in [(0, 180.0f32), (1, 90.0)] {
            client.aim = Aim {
                yaw: yaw.to_radians(),
                pitch: 0.0,
            };
            client.game.fighters[YOU].body.pos = glam::vec3(0.0, 1.0, 1300.0);
            client.quick_portal(end);
            for _ in 0..60 {
                client.advance(TICK, Keys::default());
            }
        }
        let open = client.game.portals[YOU];
        assert!(open[0].is_some() && open[1].is_some());

        let forward = Keys {
            forward: 1.0,
            ..Keys::default()
        };
        let (mut shown, mut passages) = (Vec::new(), 0);
        for round in 0..30 {
            let entry = open[round % 2].expect("open");
            let start = entry.center + entry.normal * 120.0;
            client.game.fighters[YOU].body = crate::State::at(start.with_y(0.05));
            client.aim = Aim::towards(-entry.normal);
            client.press_trigger();
            for _ in 0..300 {
                client.look(random.range(-0.2, 0.2), random.range(-0.1, 0.1));
                shown.extend(client.advance(random.range(0.001, 0.006), forward).1);
            }
            client.release_trigger();
            shown.extend(client.advance(TICK, Keys::default()).1);
            passages += client.game.fighters[YOU].body.passages;
        }
        assert!(
            passages >= 25 && shown.len() > 100,
            "{passages} passages, {} shots",
            shown.len()
        );
        assert_eq!(shown.len(), client.confirmed.len());
        for (early, late) in shown.iter().zip(&client.confirmed) {
            assert_eq!(early.number, late.number);
            let off = early.aim.degrees_to(late.aim).length();
            assert!(off < 0.01, "shot {} moved by {off} degrees", early.number);
            assert_eq!(early.legs.len(), late.legs.len());
        }
    }

    /// The same promise with bots shooting back at each other and at you.
    #[test]
    fn bot_shots_shown_early_match_the_confirmed_ones() {
        let mut client = Client::deathmatch(5, 1e9, 7);
        let mut random = crate::random::Rng::new(3);
        let mut shown = Vec::new();
        for _ in 0..15_000 {
            shown.extend(
                client
                    .advance(random.range(0.001, 0.005), Keys::default())
                    .1,
            );
        }
        shown.extend(client.advance(TICK, Keys::default()).1);
        assert!(shown.len() > 100, "{}", shown.len());
        assert!(client.confirmed.len() >= shown.len() - 6);
        for (early, late) in shown.iter().zip(&client.confirmed) {
            assert_eq!(early, late);
        }
    }
}
