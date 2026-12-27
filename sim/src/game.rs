//! One tick of the whole game: the player, the rifle and the targets.

use crate::movement::{self, State};
use crate::rifle::{Aim, Rifle, damage_at};
use crate::target::{Part, Target};
use crate::{Hull, Tuning, World};
use glam::Vec3;

const MAX_RANGE: f32 = 8192.0;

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
    /// `(seconds from the start of the tick, aim)`, oldest first.
    pub aims: Vec<(f32, Aim)>,
}

impl Input {
    fn aim_at(&self, time: f32) -> Aim {
        let sample = self
            .aims
            .iter()
            .find(|(t, _)| *t >= time)
            .or(self.aims.last());
        sample.map(|(_, aim)| *aim).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub target: usize,
    pub part: Part,
    pub damage: f32,
    pub killed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Counts up from zero and identifies the shot.
    pub number: u32,
    pub aim: Aim,
    pub from: Vec3,
    pub to: Vec3,
    /// The wall that was hit; zero for a target or a miss.
    pub normal: Vec3,
    pub hit: Option<Hit>,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub time: f64,
    pub player: State,
    pub rifle: Rifle,
    pub targets: Vec<Target>,
}

impl Game {
    pub fn new(spawn: Vec3, targets: Vec<Target>) -> Self {
        Self {
            time: 0.0,
            player: State::at(spawn),
            rifle: Rifle::default(),
            targets,
        }
    }
}

/// Advances everything by `dt` and returns the shots that were fired.
pub fn step(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    input: &Input,
    dt: f32,
) -> (Game, Vec<Shot>) {
    let mut next = game.clone();
    let mut shots = Vec::new();
    let mut now = 0.0;

    if let Some(trigger) = input.trigger {
        loop {
            let at = trigger.from.max(now + next.rifle.wait());
            if at >= dt || at > trigger.until {
                break;
            }
            next.rifle.advance(tuning, at - now);
            now = at;
            if next.rifle.ammo == 0 {
                next.rifle.start_reload();
                continue;
            }
            let aim = trigger.click_aim.filter(|_| at == trigger.from);
            let aim = aim.unwrap_or_else(|| input.aim_at(at));
            let body = movement::step(world, tuning, &game.player, &input.movement, at);
            shots.push(shoot(
                world,
                tuning,
                &mut next,
                &body,
                aim,
                game.time + at as f64,
            ));
        }
    }
    next.rifle.advance(tuning, dt - now);
    // After the shots, so pressing reload can't cancel one already fired.
    if input.reload {
        next.rifle.start_reload();
    }

    next.player = movement::step(world, tuning, &game.player, &input.movement, dt);
    next.time += dt as f64;
    for target in &mut next.targets {
        target.update(next.time);
    }
    (next, shots)
}

fn shoot(
    world: &World,
    tuning: &Tuning,
    game: &mut Game,
    body: &State,
    aim: Aim,
    time: f64,
) -> Shot {
    let number = game.rifle.shots_fired;
    let from = body.eye();
    let dir = game.rifle.fire(tuning, body, aim);

    let point = Hull {
        mins: Vec3::ZERO,
        maxs: Vec3::ZERO,
    };
    let wall = world.trace(from, from + dir * MAX_RANGE, point);
    let wall_distance = wall.fraction * MAX_RANGE;
    let nearest = game
        .targets
        .iter()
        .enumerate()
        .filter(|(_, target)| target.is_up())
        .filter_map(|(i, target)| target.hit_by(time, from, dir).map(|(d, part)| (d, part, i)))
        .filter(|(d, ..)| *d < wall_distance)
        .min_by(|a, b| a.0.total_cmp(&b.0));

    match nearest {
        Some((distance, part, i)) => {
            let target = &mut game.targets[i];
            let damage = target.hurt(part, damage_at(distance), time);
            let hit = Hit {
                target: i,
                part,
                damage,
                killed: !target.is_up(),
            };
            let to = from + dir * distance;
            Shot {
                number,
                aim,
                from,
                to,
                normal: Vec3::ZERO,
                hit: Some(hit),
            }
        }
        None => Shot {
            number,
            aim,
            from,
            to: wall.end,
            normal: wall.normal,
            hit: None,
        },
    }
}
