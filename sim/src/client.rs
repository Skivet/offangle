//! One player's side of the game: turns raw input at any frame rate into fixed
//! ticks, without adding delay.
//!
//! Every frame also simulates the unfinished tick, so movement and shots
//! appear at once. The full tick later repeats that work with the same
//! inputs and times, and therefore arrives at the same shots.
//!
//! Alone, this is the whole game. On a server the same code runs ahead of it:
//! your own actions happen at once, and `reconcile` corrects them afterwards
//! where the server disagrees.

use crate::arena::{Level, Map};
use crate::crew::{Crew, Intel};
use crate::game::{
    Act, Cut, Game, Input, MAX_AIMS, MAX_PRESSES, Press, Shot, Slot, Trigger, YOU, step_with,
};
use crate::grenade::Grenade;
use crate::movement::{self, wish_dir};
use crate::past::Past;
use crate::rifle::{ACCURATE_SPEED, Aim};
use crate::shop::Item;
use crate::tuning::BotSkill;
use crate::{TICK, Tuning};

const MAX_PITCH: f32 = 89.0;
/// After a long hitch, slow down rather than simulate a burst of ticks.
const MAX_FRAME_TIME: f32 = 0.1;

/// Holding the drop key this long throws the bomb instead of the gun.
const HOLD_SECONDS: f32 = 0.25;

/// Movement keys as they are right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keys {
    pub forward: f32,
    pub side: f32,
    pub jump: bool,
    pub duck: bool,
    pub walk: bool,
    pub sprint: bool,
    /// Looks down the sights of the gun in hand.
    pub aim: bool,
    /// Plants and defuses.
    pub using: bool,
    /// Settings rather than keys: see `Input`.
    pub no_pickup: bool,
    pub no_equip: bool,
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
    /// How long the drop key is down, while that could still mean two things.
    dropping: Option<f32>,
    /// Your shots in the unfinished tick, as of the last frame.
    shots_ahead: u32,
    /// Shots of this tick are on screen.
    shown: bool,
    next_shot: Vec<u32>,
    /// The bots, unless a server runs them or there are none.
    crew: Option<Crew>,
    /// A bot plays for you too, and you only watch.
    watching: bool,
    pub intel: Intel,

    /// Set while a server is in charge: what was seen of the others, the
    /// moment they are shown at, and finished ticks to send.
    pub online: Option<Online>,
    braking_ticks: Option<u32>,
    #[cfg(test)]
    confirmed: Vec<Shot>,
}

#[derive(Default)]
pub struct Online {
    pub past: Past,
    /// The time of the game at which the others are shown on screen.
    pub view: f64,
    pub finished: Vec<Input>,
}

impl Client {
    pub fn practice() -> Self {
        let level = Map::Practice.load();
        let game = Game::practice(&level);
        Self::new(level, game, None)
    }

    /// `seed` makes the bots behave differently every match.
    pub fn deathmatch(bots: usize, seconds: f64, seed: u64) -> Self {
        let level = Map::Yard.load();
        let game = Game::deathmatch(&level, bots + 1, seconds);
        Self::with_bots(level, game, seed, false)
    }

    /// Practice on the bomb map, to learn its throws.
    pub fn throw_practice() -> Self {
        let level = Map::Depot.load();
        let mut game = Game::practice(&level);
        game.arrive(YOU, level.spawns[0]);
        Self::new(level, game, None)
    }

    /// With `watch`, a bot plays for you as well.
    pub fn bomb_rounds(
        team_size: usize,
        first_to: u32,
        competitive: bool,
        seed: u64,
        watch: bool,
    ) -> Self {
        Self::bomb_rounds_on(Map::Depot, team_size, first_to, competitive, seed, watch)
    }

    pub fn bomb_rounds_on(
        map: Map,
        team_size: usize,
        first_to: u32,
        competitive: bool,
        seed: u64,
        watch: bool,
    ) -> Self {
        let level = map.load();
        let game = Game::bomb_rounds(&level, team_size, first_to, competitive);
        Self::with_bots(level, game, seed, watch)
    }

    /// A game that a server is in charge of.
    pub fn online(level: Level, game: Game) -> Self {
        let mut client = Self::new(level, game, None);
        let mut online = Online::default();
        online.past.harmless = true;
        client.online = Some(online);
        client
    }

    fn with_bots(level: Level, game: Game, seed: u64, watch: bool) -> Self {
        let mut crew = Crew::new(&level, &game, seed);
        crew.set_person(YOU, !watch);
        let mut client = Self::new(level, game, Some(crew));
        client.watching = watch;
        client.think();
        client
    }

    /// Tells the bots on your team which site to attack or defend.
    pub fn call_site(&mut self, site: usize) {
        self.act(Act::Call(site));
    }

    /// Asks the server for a place in the other team, or to stay in this one.
    pub fn change_team(&mut self, change: bool) {
        self.act(Act::ChangeTeam(change));
    }

    /// Asks everyone on the server for another map, or to start this one again.
    pub fn propose(&mut self, map: Option<Map>) {
        self.act(Act::Propose(map));
    }

    /// Votes for one of the options on the server.
    pub fn vote(&mut self, option: u8) {
        self.act(Act::Vote(option));
    }

    pub fn style(&self) -> Option<crate::tactics::Style> {
        self.crew.as_ref().and_then(|crew| crew.style())
    }

    pub fn shop(&mut self, item: Item) {
        self.act(Act::Shop(item));
    }

    /// Points out what you look at to your team.
    pub fn mark(&mut self) {
        self.act(Act::Mark);
    }

    /// Tells the server which skin the others should see on your guns.
    pub fn wear(&mut self, skin: u8) {
        self.act(Act::Skin(skin));
    }

    /// Throws away the gun in hand, or the bomb if there is none.
    pub fn drop_held(&mut self) {
        self.act(Act::Drop);
    }

    /// With a gun in hand and the bomb on your back, a short press throws the
    /// gun and a long one the bomb. Otherwise there is nothing to wait for.
    pub fn press_drop(&mut self) {
        let you = &self.game.fighters[YOU];
        if self.game.carries_bomb(YOU) && you.droppable(you.slot).is_some() {
            self.dropping = Some(0.0);
        } else {
            self.drop_held();
        }
    }

    pub fn release_drop(&mut self) {
        if self.dropping.take().is_some() {
            self.drop_held();
        }
    }

    /// Forgets about a key that is down, because a menu opened.
    pub fn cancel_drop(&mut self) {
        self.dropping = None;
    }

    /// Takes the gun you look at, unless there is a bomb to plant or defuse.
    pub fn take(&mut self) {
        let objective = self.level.objective.as_ref();
        if self.game.work_needed(objective, YOU).is_none() {
            self.act(Act::Take);
        }
    }

    fn new(level: Level, game: Game, crew: Option<Crew>) -> Self {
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
            slot: Slot::Main,
            last_slot: Slot::Main,
            pin: [false; 2],
            pin_strength: 1.0,
            dropping: None,
            shots_ahead: 0,
            shown: false,
            next_shot: vec![0; game.fighters.len()],
            crew,
            watching: false,
            intel: Intel::default(),
            online: None,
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
            Slot::Knife => return self.act(Act::Swing(Cut::Slash)),
            Slot::Grenade(_) | Slot::Bomb => return self.pull_pin(0),
            Slot::Main | Slot::Pistol => {}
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

    /// The other button: the second portal, a stab, or a soft throw.
    pub fn press_alternate(&mut self) {
        match self.slot {
            Slot::PortalGun => self.act(Act::Portal(1)),
            Slot::Knife => self.act(Act::Swing(Cut::Stab)),
            Slot::Grenade(_) | Slot::Bomb => self.pull_pin(1),
            Slot::Main | Slot::Pistol => {}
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

    /// Takes the next or previous thing in hand, skipping used up grenades.
    /// Several steps within one frame add up.
    pub fn cycle(&mut self, forward: bool) {
        let pending = self.presses.iter().rev().find_map(|press| match press.act {
            Act::Switch(slot) => Some(slot),
            _ => None,
        });
        let held = pending.unwrap_or(self.slot);
        let has = |slot: &Slot| self.game.carries(YOU, *slot);
        let at = Slot::ORDER.iter().position(|s| *s == held).unwrap_or(0);
        let count = Slot::ORDER.len();
        let step = if forward { 1 } else { count - 1 };
        let next = (1..count).map(|i| Slot::ORDER[(at + i * step) % count]);
        if let Some(slot) = next.into_iter().find(has) {
            self.pin = [false; 2];
            self.act(Act::Switch(slot));
        }
    }

    pub fn switch_back(&mut self) {
        self.switch_to(self.last_slot);
    }

    fn act(&mut self, act: Act) {
        if self.presses.len() >= MAX_PRESSES {
            return;
        }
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

    /// The grenade or bomb leaves the hand when the last button is released.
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
        if self.game.is_over() && self.online.is_none() {
            return (self.game.clone(), Vec::new());
        }
        if let Some(held) = &mut self.dropping {
            *held += delta;
            if *held >= HOLD_SECONDS {
                self.dropping = None;
                self.act(Act::ThrowBomb);
            }
        }
        self.leftover += delta.min(MAX_FRAME_TIME);
        if self.aims.len() >= MAX_AIMS {
            self.aims.pop();
        }
        self.aims.push((self.leftover, self.aim));
        let mut new_shots = Vec::new();

        while self.leftover >= TICK {
            let inputs = self.inputs(keys);
            let (game, shots) = self.run(&inputs, TICK);
            self.game = game;
            self.obey_calls();
            self.measure_stop(&inputs[YOU].movement);
            #[cfg(test)]
            self.confirmed.extend(shots.iter().cloned());
            self.show(&shots, &mut new_shots);
            let shown = std::mem::take(&mut self.shown);
            if let Some(online) = &mut self.online {
                let input = inputs[YOU].clone();
                online.finished.push(Input { shown, ..input });
            }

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
        let (now, shots) = self.run(&inputs, self.leftover);
        self.show(&shots, &mut new_shots);
        let fired = |game: &Game| game.fighters[YOU].shots_fired;
        self.shots_ahead = fired(&now) - fired(&self.game);
        let slot = now.fighters[YOU].slot;
        if slot != self.slot {
            self.last_slot = self.slot;
            self.slot = slot;
            self.pin = [false; 2];
        }
        (now, new_shots)
    }

    fn run(&self, inputs: &[Input], dt: f32) -> (Game, Vec<Shot>) {
        // A server stops when the match is over. Going on alone would take back
        // and repeat the same shot with every message from it.
        if self.game.is_over() {
            return (self.game.clone(), Vec::new());
        }
        static NOTHING: Past = Past::new();
        let past = self.online.as_ref().map_or(&NOTHING, |o| &o.past);
        step_with(&self.level, &self.tuning, &self.game, inputs, past, dt)
    }

    fn obey_calls(&mut self) {
        let Some(crew) = &mut self.crew else { return };
        for press in &self.presses {
            if let Act::Call(site) = press.act {
                crew.call(YOU, site, &self.level, &self.game);
            }
        }
    }

    fn finish_tick(&mut self) {
        // A portal turned the view; carry on from there.
        let turn = self.game.fighters[YOU].body.turn;
        if turn != Aim::default() {
            self.aim = self.aim.turned(turn);
            self.aims
                .iter_mut()
                .for_each(|(_, aim)| *aim = aim.turned(turn));
        }
        if self.online.is_some() {
            self.game.settle();
            return;
        }
        let arrivals = self.game.fighters[YOU].arrivals;
        self.game.end_tick(&self.level);
        if self.game.fighters[YOU].arrivals != arrivals {
            self.arrive();
        }
        if self.watching {
            self.aim = self.game.fighters[YOU].aim;
        }
        self.think();
    }

    /// Faces the way the spawn point does, and forgets held triggers.
    fn arrive(&mut self) {
        self.aim = self.game.fighters[YOU].aim;
        self.aims = vec![(self.leftover, self.aim)];
        self.trigger = None;
        self.pin = [false; 2];
    }

    fn think(&mut self) {
        let Some(crew) = &mut self.crew else { return };
        crew.think(&self.level, &self.tuning, &self.bot_skill, &self.game);
        self.intel = crew.intel(YOU, &self.level, &self.game);
    }

    /// Takes over the server's version of the game and redoes the ticks it
    /// doesn't know about yet. Returns how far that moved you.
    pub fn reconcile<'a>(
        &mut self,
        game: Game,
        unconfirmed: impl Iterator<Item = &'a Input>,
    ) -> glam::Vec3 {
        let before = self.game.fighters[YOU].clone();
        self.game = game;
        for input in unconfirmed {
            let mut inputs = self.guess_others();
            inputs[YOU] = input.clone();
            self.game = self.run(&inputs, TICK).0;
            self.game.settle();
        }

        let after = &self.game.fighters[YOU];
        // Only shots of the unfinished tick can be on screen already. Others
        // that the server didn't accept are void, and so are their numbers.
        let fired = after.shots_fired;
        let ahead = if after.is_alive() {
            self.shots_ahead
        } else {
            0
        };
        self.next_shot.resize(self.game.fighters.len(), 0);
        self.next_shot[YOU] = self.next_shot[YOU].clamp(fired, fired + ahead);
        if after.arrivals != before.arrivals {
            self.arrive();
            return glam::Vec3::ZERO;
        }
        after.body.pos - before.body.pos
    }

    fn show(&mut self, shots: &[Shot], new_shots: &mut Vec<Shot>) {
        let before = new_shots.len();
        self.keep_new(shots, new_shots);
        self.shown |= new_shots[before..].iter().any(|s| s.shooter == YOU);
    }

    /// Time that isn't part of a finished tick yet.
    pub fn leftover(&self) -> f32 {
        self.leftover
    }

    fn keep_new(&mut self, shots: &[Shot], new_shots: &mut Vec<Shot>) {
        for shot in shots {
            let next = &mut self.next_shot[shot.shooter];
            // All bullets of a shot have the same number, and come together.
            let last = new_shots.last();
            let same = last.is_some_and(|l| (l.shooter, l.number) == (shot.shooter, shot.number));
            if shot.number >= *next || (shot.pellet > 0 && same) {
                *next = shot.number + 1;
                new_shots.push(shot.clone());
            }
        }
    }

    /// What the others may be doing until the server tells. Someone who ducks
    /// probably stays down, which matters to whoever stands on them.
    fn guess_others(&self) -> Vec<Input> {
        let fighters = self.game.fighters.iter();
        fighters
            .map(|fighter| {
                let mut input = Input::default();
                input.movement.duck = fighter.body.ducked;
                input
            })
            .collect()
    }

    fn inputs(&self, keys: Keys) -> Vec<Input> {
        match &self.crew {
            Some(crew) => crew.inputs(|_| self.input(keys)),
            None => {
                let mut inputs = self.guess_others();
                inputs[YOU] = self.input(keys);
                inputs
            }
        }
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
                sprint: keys.sprint,
                aim: keys.aim,
                ..Default::default()
            },
            trigger: self.trigger,
            reload: self.reload_pressed,
            using: keys.using,
            no_pickup: keys.no_pickup,
            no_equip: keys.no_equip,
            presses: self.presses.clone(),
            aims: self.aims.clone(),
            sees: self.online.as_ref().map(|o| o.view - self.leftover as f64),
            ..Input::default()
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
    use crate::grenade::Kind;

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
    fn scrolling_goes_through_everything_you_have() {
        let mut client = Client::deathmatch(1, 1e9, 1);
        client.game.fighters[YOU].grenades = [1, 0, 0, 1, 0];
        let mut seen = Vec::new();
        for _ in 0..5 {
            client.cycle(true);
            client.advance(TICK * 1.5, Keys::default());
            seen.push(client.game.fighters[YOU].slot);
        }
        let expected = [
            Slot::Pistol,
            Slot::Knife,
            Slot::PortalGun,
            Slot::Grenade(Kind::Smoke),
            Slot::Grenade(Kind::Portal),
        ];
        assert_eq!(seen, expected);
        // Two notches in one frame, then back again.
        client.cycle(true);
        client.cycle(true);
        client.advance(TICK * 1.5, Keys::default());
        assert_eq!(client.game.fighters[YOU].slot, Slot::Pistol);
        client.cycle(false);
        client.cycle(false);
        client.cycle(false);
        client.advance(TICK * 1.5, Keys::default());
        assert_eq!(client.game.fighters[YOU].slot, Slot::Grenade(Kind::Smoke));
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
