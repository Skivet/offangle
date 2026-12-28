//! One tick of the whole game: everyone's movement, shots, portals, grenades,
//! hits and deaths.

use crate::arena::{Level, Spawn};
use crate::body::{self, HEALTH, Part, Pose};
use crate::grenade::{self, Cloud, Gap, Grenade, Kind, Smoke};
use crate::movement::{self, STAND_EYE, State};
use crate::portal::{self, Leg, Pair, Space};
use crate::random;
use crate::rifle::{Aim, Rifle, damage_at};
use crate::rounds::{Bomb, Phase, Rounds};
use crate::target::Target;
use crate::{Tuning, World};
use glam::Vec3;
use std::sync::Arc;

const MAX_RANGE: f32 = 8192.0;
pub const RESPAWN_SECONDS: f64 = 2.0;
/// New arrivals can't be hurt for this long, or until they fire.
const PROTECTED_SECONDS: f64 = 1.5;

/// The fighter controlled by the person at the keyboard.
pub const YOU: usize = 0;

/// Seconds before something just taken in hand can be used.
const DRAW_SECONDS: f64 = 0.3;
const PORTAL_SECONDS: f64 = 0.3;

/// What a fighter is holding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    #[default]
    Rifle,
    PortalGun,
    Grenade(Kind),
}

/// Something done at one instant, unlike holding the trigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Switch(Slot),
    /// Shoots the first or second portal of the pair.
    Portal(usize),
    /// Throws the grenade in hand; the strength is from 0 to 1.
    Throw(f32),
    DropBomb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    /// Seconds from the start of the tick.
    pub at: f32,
    pub aim: Aim,
    pub act: Act,
}

/// When the trigger was down during a tick, in seconds from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trigger {
    pub from: f32,
    /// Infinite while still held.
    pub until: f32,
    /// The aim at the instant of the click, if it was clicked this tick.
    pub click_aim: Option<Aim>,
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub movement: movement::Input,
    pub trigger: Option<Trigger>,
    pub reload: bool,
    /// Holding the key that plants and defuses.
    pub using: bool,
    /// Oldest first.
    pub presses: Vec<Press>,
    /// `(seconds from the start of the tick, aim)`, oldest first.
    pub aims: Vec<(f32, Aim)>,
}

impl Input {
    fn aim_at(&self, time: f32) -> Option<Aim> {
        let sample = self
            .aims
            .iter()
            .find(|(t, _)| *t >= time)
            .or(self.aims.last());
        sample.map(|(_, aim)| *aim)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Victim {
    Target(usize),
    Fighter(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub victim: Victim,
    pub part: Part,
    pub damage: f32,
    pub killed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub shooter: usize,
    /// Counts up from zero for each shooter.
    pub number: u32,
    pub aim: Aim,
    /// The way the bullet went, with one piece more than portals passed.
    pub legs: Vec<Leg>,
    /// The wall that was hit; zero for a body or a miss.
    pub normal: Vec3,
    pub hit: Option<Hit>,
}

impl Shot {
    pub fn from(&self) -> Vec3 {
        self.legs[0].from
    }

    pub fn to(&self) -> Vec3 {
        self.legs[self.legs.len() - 1].to
    }
}

/// The last time someone was hurt, and by whom.
#[derive(Clone, Copy, Debug)]
pub struct Hurt {
    pub by: usize,
    pub at: f64,
    pub from: Vec3,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    /// Nobody is on your side without a team.
    pub team: Option<usize>,
    pub body: State,
    pub aim: Aim,
    pub rifle: Rifle,
    pub health: f32,
    pub kills: u32,
    pub deaths: u32,
    pub last_hurt: Option<Hurt>,
    pub last_shot_at: f64,
    pub respawn_at: f64,
    pub slot: Slot,
    /// How many of each kind of grenade are left.
    pub grenades: [u8; 3],
    pub portal_shots: u32,
    /// Where the last portal shot went, and whether a portal opened.
    pub portal_shot: Option<(usize, Vec3, bool)>,
    /// Sight comes back at this time; `blind_since` tells how bad it was.
    pub blind_until: f64,
    pub blind_since: f64,
    /// Seconds spent planting or defusing without a break.
    pub work: f32,
    pub(crate) protected_until: f64,
    ready_at: f64,
    portal_ready_at: f64,
}

impl Fighter {
    fn new(seed: u64) -> Self {
        Self {
            team: None,
            work: 0.0,
            body: State::at(Vec3::ZERO),
            aim: Aim::default(),
            rifle: Rifle::new(seed),
            health: HEALTH,
            kills: 0,
            deaths: 0,
            last_hurt: None,
            last_shot_at: f64::NEG_INFINITY,
            respawn_at: 0.0,
            slot: Slot::Rifle,
            grenades: [0; 3],
            portal_shots: 0,
            portal_shot: None,
            blind_until: 0.0,
            blind_since: 0.0,
            protected_until: 0.0,
            ready_at: 0.0,
            portal_ready_at: 0.0,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0.0
    }

    /// Too dazzled to make anything out.
    pub fn is_blind(&self, time: f64) -> bool {
        // The last moments are blurry rather than blind.
        time < self.blind_until - 0.7
    }

    pub fn is_protected(&self, time: f64) -> bool {
        time < self.protected_until
    }

    pub fn pose(&self) -> Pose {
        pose(&self.body, self.aim)
    }
}

fn pose(body: &State, aim: Aim) -> Pose {
    Pose {
        feet: body.pos,
        yaw: aim.yaw,
        drop: STAND_EYE - body.eye_height,
    }
}

#[derive(Clone, Debug)]
pub struct Game {
    pub time: f64,
    /// When the match is over; practice never ends.
    pub ends_at: Option<f64>,
    pub fighters: Vec<Fighter>,
    pub targets: Vec<Target>,
    /// Everyone's portals, in the order of the fighters.
    pub portals: Vec<Pair>,
    pub flying: Vec<Grenade>,
    pub smokes: Vec<Smoke>,
    pub gaps: Vec<Gap>,
    /// Flashes and blasts that went off in the last second.
    pub bangs: Vec<Bang>,
    /// Grenades given to each fighter per life.
    pub loadout: [u8; 3],
    /// Practice: grenades never run out.
    pub endless: bool,
    /// Only in bomb rounds.
    pub rounds: Option<Rounds>,
    next_id: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bang {
    pub id: u32,
    pub kind: Kind,
    pub pos: Vec3,
    pub at: f64,
}

impl Game {
    /// One person and the level's practice dummies.
    pub fn practice(level: &Level) -> Self {
        Self {
            endless: true,
            ..Self::new(level, 1, None)
        }
    }

    /// Everyone against everyone. Fighter 0 is the person playing.
    pub fn deathmatch(level: &Level, fighters: usize, seconds: f64) -> Self {
        Self::new(level, fighters, Some(seconds))
    }

    /// Two teams on a level with bomb sites. The first team is yours.
    pub fn bomb_rounds(level: &Level, team_size: usize, first_to: u32) -> Self {
        let mut game = Self::new(level, team_size * 2, None);
        for (i, fighter) in game.fighters.iter_mut().enumerate() {
            fighter.team = Some(i / team_size);
        }
        game.rounds = Some(Rounds::new(first_to));
        game.update_rounds(level);
        game
    }

    fn new(level: &Level, fighters: usize, ends_at: Option<f64>) -> Self {
        let mut game = Self {
            time: 0.0,
            ends_at,
            fighters: (0..fighters as u64).map(Fighter::new).collect(),
            targets: level.targets.clone(),
            portals: vec![[None; 2]; fighters],
            flying: Vec::new(),
            smokes: Vec::new(),
            gaps: Vec::new(),
            bangs: Vec::new(),
            loadout: [2, 1, 1],
            endless: false,
            rounds: None,
            next_id: 0,
        };
        // Place them one at a time, so each keeps away from the ones before.
        for fighter in &mut game.fighters {
            fighter.health = 0.0;
        }
        for i in 0..fighters {
            game.spawn(level, i);
        }
        game
    }

    pub fn space<'a>(&'a self, world: &'a World) -> Space<'a> {
        Space {
            world,
            portals: &self.portals,
        }
    }

    /// Where `eye` sees `point`, directly or through portals, unless walls or
    /// smoke are in the way.
    pub fn sight(&self, world: &World, eye: Vec3, point: Vec3) -> Option<Vec3> {
        let space = self.space(world);
        let hidden = |a, b| grenade::is_hidden(&self.smokes, &self.gaps, self.time, a, b);
        let image = space.sight(eye, point)?;
        if image == point {
            return (!hidden(eye, point)).then_some(image);
        }
        let away = image - eye;
        let path = space.ray(eye, away.normalize(), away.length());
        (!path.legs.iter().any(|leg| hidden(leg.from, leg.to))).then_some(image)
    }

    pub fn is_over(&self) -> bool {
        let decided = self.rounds.as_ref().is_some_and(|r| r.phase == Phase::Over);
        decided || self.ends_at.is_some_and(|end| self.time >= end)
    }

    /// Fighters from most to fewest kills, team by team.
    pub fn ranking(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.fighters.len()).collect();
        order.sort_by_key(|&i| {
            let f = &self.fighters[i];
            (f.team, std::cmp::Reverse(f.kills), f.deaths, i)
        });
        order
    }

    /// Work that belongs to finished ticks only, never to the early look at
    /// an unfinished one: explosions, and bringing back the dead.
    pub fn end_tick(&mut self, level: &Level) {
        let time = self.time;
        for fighter in &mut self.fighters {
            fighter.body.turn = Aim::default();
        }
        for done in self
            .flying
            .extract_if(.., |g| g.is_done())
            .collect::<Vec<_>>()
        {
            self.go_off(&level.world, done);
        }
        self.smokes.retain(|s| !s.is_over(time));
        self.gaps.retain(|g| time < g.until);
        self.bangs.retain(|b| time < b.at + 1.0);

        if self.rounds.is_some() {
            self.update_rounds(level);
            return;
        }
        for i in 0..self.fighters.len() {
            if !self.fighters[i].is_alive() && time >= self.fighters[i].respawn_at {
                self.spawn(level, i);
            }
        }
    }

    fn go_off(&mut self, world: &World, grenade: Grenade) {
        let Grenade {
            kind,
            owner,
            pos,
            id,
            ..
        } = grenade;
        // Off the floor, so the floor itself doesn't block it.
        let pos = pos + Vec3::Y * 4.0;
        if kind == Kind::Smoke {
            let cloud = Arc::new(Cloud::fill(self.space(world), pos));
            self.smokes.push(Smoke {
                id,
                started: self.time,
                pos,
                cloud,
            });
            return;
        }
        self.bangs.push(Bang {
            id,
            kind,
            pos,
            at: self.time,
        });
        for i in 0..self.fighters.len() {
            let fighter = &self.fighters[i];
            if !fighter.is_alive() {
                continue;
            }
            let eye = fighter.body.eye();
            if kind == Kind::Flash {
                let Some(image) = self.sight(world, eye, pos) else {
                    continue;
                };
                let blind = grenade::flash_seconds(eye, fighter.aim, image) as f64;
                let fighter = &mut self.fighters[i];
                if self.time + blind > fighter.blind_until {
                    fighter.blind_since = self.time;
                    fighter.blind_until = self.time + blind;
                }
            } else {
                // Smoke doesn't stop a blast, and portals don't either.
                let chest = fighter.body.pos + Vec3::Y * 40.0;
                let seen = [chest, eye].into_iter().find_map(|p| {
                    self.space(world)
                        .sight(p, pos)
                        .map(|image| image.distance(p))
                });
                if let Some(distance) = seen {
                    let damage = grenade::blast_damage(distance);
                    if damage > 0.0 {
                        hurt(self, owner, i, damage, pos, self.time);
                    }
                }
            }
        }
        if kind == Kind::Blast {
            let until = self.time + grenade::GAP_SECONDS;
            self.gaps.push(Gap { center: pos, until });
            for target in &mut self.targets {
                let distance = (target.pos(self.time) + Vec3::Y * 40.0).distance(pos);
                if target.is_up() && world.is_clear(target.pos(self.time) + Vec3::Y * 40.0, pos) {
                    target.hurt_by(grenade::blast_damage(distance), self.time);
                }
            }
        }
    }

    /// Puts a fighter where enemies are far away and can't see them.
    fn spawn(&mut self, level: &Level, who: usize) {
        let others: Vec<Vec3> = self
            .fighters
            .iter()
            .enumerate()
            .filter(|(i, f)| *i != who && f.is_alive())
            .map(|(_, f)| f.body.eye())
            .collect();
        let score = |index: usize| {
            let eye = level.spawns[index].pos + Vec3::Y * STAND_EYE;
            let nearest = others
                .iter()
                .map(|o| o.distance(eye))
                .fold(2000.0, f32::min);
            let seen = others.iter().any(|&o| level.world.is_clear(o, eye));
            let salt = (who as u64) << 40 | (self.fighters[who].deaths as u64) << 8 | index as u64;
            let shuffle = random::pair(salt)[0] * 300.0;
            nearest + shuffle - if seen { 1500.0 } else { 0.0 }
        };
        let best = (0..level.spawns.len())
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .expect("level has spawns");

        self.arrive(who, level.spawns[best]);
    }

    /// Puts a fighter somewhere, as good as new.
    pub(crate) fn arrive(&mut self, who: usize, spawn: Spawn) {
        let fighter = &mut self.fighters[who];
        fighter.body = State::at(spawn.pos);
        fighter.aim = Aim {
            yaw: spawn.yaw,
            pitch: 0.0,
        };
        fighter.work = 0.0;
        fighter.rifle.refill();
        fighter.health = HEALTH;
        fighter.last_hurt = None;
        fighter.slot = Slot::Rifle;
        fighter.grenades = self.loadout;
        fighter.blind_until = 0.0;
        fighter.protected_until = self.time + PROTECTED_SECONDS;
    }
}

/// What people may do right now: nobody moves before a round starts, or while
/// planting and defusing.
fn allowed(game: &Game, inputs: &[Input]) -> Vec<Input> {
    let frozen = game
        .rounds
        .as_ref()
        .is_some_and(|r| r.phase == Phase::Freeze);
    let mut inputs = inputs.to_vec();
    for (input, fighter) in inputs.iter_mut().zip(&game.fighters) {
        if frozen || fighter.work > 0.0 {
            input.movement = movement::Input {
                yaw: input.movement.yaw,
                pitch: input.movement.pitch,
                duck: input.movement.duck,
                ..Default::default()
            };
            input.trigger = None;
            input.presses.retain(|p| matches!(p.act, Act::Switch(_)));
        }
    }
    inputs
}

/// Advances everything by `dt` and returns the shots that were fired, in
/// order. `inputs` has one entry per fighter.
///
/// A shorter `dt` gives exactly the first part of what a longer one gives,
/// which is what lets a client show shots before their tick is complete.
pub fn step(
    level: &Level,
    tuning: &Tuning,
    game: &Game,
    inputs: &[Input],
    dt: f32,
) -> (Game, Vec<Shot>) {
    let world = &level.world;
    let inputs = &allowed(game, inputs)[..];
    let mut next = game.clone();
    let mut shots = Vec::new();
    let mut advanced = vec![0.0f32; game.fighters.len()];

    // Fire in the order the shots happen, so whoever shoots first wins.
    while let Some((at, who)) = next_shot(&next, inputs, &advanced, dt) {
        let rifle = &mut next.fighters[who].rifle;
        rifle.advance(tuning, at - advanced[who]);
        advanced[who] = at;
        if rifle.ammo == 0 {
            rifle.start_reload();
            continue;
        }
        shots.push(shoot(world, tuning, game, &mut next, inputs, who, at));
    }

    let space = game.space(world);
    for grenade in &mut next.flying {
        grenade.advance(space, dt);
    }
    for (i, fighter) in next.fighters.iter_mut().enumerate() {
        fighter.rifle.advance(tuning, dt - advanced[i]);
        // After the shots, so pressing reload can't cancel one already fired.
        if inputs[i].reload && fighter.is_alive() && fighter.slot == Slot::Rifle {
            fighter.rifle.start_reload();
        }
        fighter.body = body_at(world, tuning, game, inputs, i, dt);
        if game.fighters[i].is_alive()
            && let Some(aim) = inputs[i].aim_at(dt)
        {
            fighter.aim = aim.turned(fighter.body.turn);
        }
        let needed = game.work_needed(level.objective.as_ref(), i);
        fighter.work = if inputs[i].using && needed.is_some() {
            fighter.work + dt
        } else {
            0.0
        };
    }
    for who in 0..next.fighters.len() {
        for press in inputs[who].presses.iter().filter(|p| p.at < dt) {
            if next.fighters[who].is_alive() {
                act(world, tuning, game, &mut next, inputs, who, press, dt);
            }
        }
    }
    next.time += dt as f64;
    for target in &mut next.targets {
        target.update(next.time);
    }
    (next, shots)
}

fn next_shot(game: &Game, inputs: &[Input], advanced: &[f32], dt: f32) -> Option<(f32, usize)> {
    let ready = game
        .fighters
        .iter()
        .enumerate()
        .filter(|(_, f)| f.is_alive());
    ready
        .filter_map(|(i, fighter)| {
            let trigger = inputs[i].trigger?;
            let drawn = (fighter.ready_at - game.time) as f32;
            let at = trigger
                .from
                .max(advanced[i] + fighter.rifle.wait())
                .max(drawn);
            let switched = inputs[i]
                .presses
                .iter()
                .find(|p| matches!(p.act, Act::Switch(_)));
            let end = switched.map_or(dt, |p| p.at.min(dt));
            let ready = fighter.slot == Slot::Rifle && at < end && at <= trigger.until;
            ready.then_some((at, i))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Where a fighter is, some time into the tick that starts at `game`.
fn body_at(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    inputs: &[Input],
    who: usize,
    at: f32,
) -> State {
    let fighter = &game.fighters[who];
    // The dead still fall to the floor.
    let input = if fighter.is_alive() {
        inputs[who].movement
    } else {
        movement::Input::default()
    };
    movement::step(game.space(world), tuning, &fighter.body, &input, at)
}

/// Switches weapon, shoots a portal or throws a grenade.
#[allow(clippy::too_many_arguments)]
fn act(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    next: &mut Game,
    inputs: &[Input],
    who: usize,
    press: &Press,
    dt: f32,
) {
    let time = game.time + press.at as f64;
    let body = body_at(world, tuning, game, inputs, who, press.at);
    let aim = press.aim.turned(body.turn);
    match press.act {
        Act::DropBomb => {
            if let Some(rounds) = &mut next.rounds
                && rounds.bomb == Bomb::Carried(who)
            {
                rounds.bomb = Bomb::Dropped {
                    pos: body.pos,
                    by: who,
                    at: time,
                };
            }
        }
        Act::Switch(slot) => {
            let fighter = &mut next.fighters[who];
            let has = match slot {
                Slot::Grenade(kind) => fighter.grenades[kind as usize] > 0,
                _ => true,
            };
            if has && fighter.slot != slot {
                fighter.slot = slot;
                fighter.ready_at = time + DRAW_SECONDS;
                fighter.rifle.cancel_reload();
            }
        }
        Act::Portal(end) => {
            if time < next.fighters[who].portal_ready_at {
                return;
            }
            let opened = open_portal(world, next, who, end, &body, aim);
            let to = next.space(world).world.trace(
                body.eye(),
                body.eye() + aim.dir() * MAX_RANGE,
                crate::Hull {
                    mins: Vec3::ZERO,
                    maxs: Vec3::ZERO,
                },
            );
            let fighter = &mut next.fighters[who];
            fighter.portal_ready_at = time + PORTAL_SECONDS;
            fighter.portal_shots += 1;
            fighter.portal_shot = Some((end, to.end, opened));
            fighter.protected_until = 0.0;
        }
        Act::Throw(strength) => {
            let fighter = &mut next.fighters[who];
            let Slot::Grenade(kind) = fighter.slot else {
                return;
            };
            if time < fighter.ready_at || fighter.grenades[kind as usize] == 0 {
                return;
            }
            if !next.endless {
                fighter.grenades[kind as usize] -= 1;
            }
            if fighter.grenades[kind as usize] == 0 {
                fighter.slot = Slot::Rifle;
            }
            fighter.ready_at = time + DRAW_SECONDS * 1.5;
            fighter.protected_until = 0.0;
            next.next_id += 1;
            let space = game.space(world);
            let mut thrown = Grenade {
                owner: who,
                id: next.next_id,
                ..Grenade::throw(space, kind, &body, aim, strength)
            };
            thrown.advance(space, dt - press.at);
            next.flying.push(thrown);
        }
    }
}

fn open_portal(
    world: &World,
    game: &mut Game,
    who: usize,
    end: usize,
    body: &State,
    aim: Aim,
) -> bool {
    let others = game.portals.iter().enumerate().flat_map(|(owner, pair)| {
        let other = pair.iter().enumerate();
        other
            .filter(move |(i, _)| (owner, *i) != (who, end))
            .filter_map(|(_, p)| *p)
    });
    let Some(portal) = portal::place(world, body.eye(), aim.dir(), others) else {
        return false;
    };
    let before = game.portals[who][end].replace(portal);
    // Never close a hole with someone standing in it.
    let space = game.space(world);
    let safe = game
        .fighters
        .iter()
        .all(|f| !f.is_alive() || space.is_free(f.body.pos, f.body.hull()));
    if !safe {
        game.portals[who][end] = before;
    }
    safe
}

fn shoot(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    next: &mut Game,
    inputs: &[Input],
    who: usize,
    at: f32,
) -> Shot {
    let time = game.time + at as f64;
    let body = body_at(world, tuning, game, inputs, who, at);
    let aim = inputs[who]
        .trigger
        .filter(|t| t.from == at)
        .and_then(|t| t.click_aim)
        .or(inputs[who].aim_at(at))
        .map_or(next.fighters[who].aim, |aim| aim.turned(body.turn));

    let shooter = &mut next.fighters[who];
    let number = shooter.rifle.shots_fired;
    let from = body.eye();
    let dir = shooter.rifle.fire(tuning, &body, aim);
    shooter.last_shot_at = time;
    shooter.protected_until = 0.0;

    // Everyone the bullet could hit, where they are at this moment.
    let targets = next
        .targets
        .iter()
        .enumerate()
        .filter(|(_, t)| t.is_up())
        .map(|(i, t)| {
            let pose = Pose {
                feet: t.pos(time),
                yaw: 0.0,
                drop: 0.0,
            };
            (Victim::Target(i), pose)
        });
    let fighters = next
        .fighters
        .iter()
        .enumerate()
        // Bullets pass teammates.
        .filter(|(i, f)| f.is_alive() && (*i == who || next.are_enemies(who, *i)))
        .map(|(i, _)| {
            let body = body_at(world, tuning, game, inputs, i, at);
            let aim = inputs[i]
                .aim_at(at)
                .map_or(game.fighters[i].aim, |a| a.turned(body.turn));
            (Victim::Fighter(i), pose(&body, aim))
        });
    let bodies: Vec<(Victim, Pose)> = targets.chain(fighters).collect();

    let path = game.space(world).ray(from, dir, MAX_RANGE);
    let mut legs = Vec::new();
    let mut travelled = 0.0;
    for leg in path.legs {
        let length = leg.from.distance(leg.to);
        let dir = (leg.to - leg.from).normalize_or(dir);
        let nearest = bodies
            .iter()
            // A portal can lead a bullet back to its shooter.
            .filter(|(victim, _)| *victim != Victim::Fighter(who) || !legs.is_empty())
            .filter_map(|(v, pose)| body::hit(*pose, leg.from, dir).map(|(d, part)| (d, part, *v)))
            .filter(|(d, ..)| *d < length)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((distance, part, victim)) = nearest else {
            legs.push(leg);
            travelled += length;
            continue;
        };
        legs.push(Leg {
            from: leg.from,
            to: leg.from + dir * distance,
        });
        let base = damage_at(travelled + distance);
        let (damage, killed) = match victim {
            Victim::Target(i) => {
                let damage = next.targets[i].hurt(part, base, time);
                (damage, !next.targets[i].is_up())
            }
            Victim::Fighter(i) => hurt(next, who, i, base * part.damage_scale(), leg.from, time),
        };
        let hit = Some(Hit {
            victim,
            part,
            damage,
            killed,
        });
        return Shot {
            shooter: who,
            number,
            aim,
            legs,
            normal: Vec3::ZERO,
            hit,
        };
    }
    Shot {
        shooter: who,
        number,
        aim,
        legs,
        normal: path.normal,
        hit: None,
    }
}

/// Returns the damage that was dealt and whether it killed.
pub(crate) fn hurt(
    game: &mut Game,
    by: usize,
    who: usize,
    damage: f32,
    from: Vec3,
    time: f64,
) -> (f32, bool) {
    let harmless = by != who && !game.are_enemies(by, who);
    let no_respawn = game.fighters[who].team.is_some();
    let victim = &mut game.fighters[who];
    if harmless || victim.is_protected(time) {
        return (0.0, false);
    }
    victim.health = (victim.health - damage).max(0.0);
    victim.last_hurt = Some(Hurt { by, at: time, from });
    if victim.is_alive() {
        return (damage, false);
    }
    victim.deaths += 1;
    victim.respawn_at = if no_respawn {
        f64::INFINITY
    } else {
        time + RESPAWN_SECONDS
    };
    if by != who {
        game.fighters[by].kills += 1;
    }
    (damage, true)
}
