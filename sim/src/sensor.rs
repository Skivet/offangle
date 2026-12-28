//! Sensors: defenders stick them to a surface, and they hear enemies run by.
//! They tell how many and which sensor it was, never where exactly.

use crate::bot::loudness;
use crate::game::{Bang, Game};
use crate::grenade::{Grenade, Kind};
use crate::portal::Leg;
use crate::{Hull, World};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Running is heard from this far, and sprinting from further. Walking and
/// ducking are silent, as they are for people.
pub const RANGE: f32 = 600.0;
/// A team can have this many at once. One more replaces the oldest.
pub const MOST: usize = 2;
/// Seconds before a new one listens.
const WARM_UP: f64 = 1.0;
/// Seconds between two warnings, unless there are more enemies than before.
const PAUSE: f64 = 1.5;
/// How far from its middle a bullet still hits it.
const SIZE: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sensor {
    pub id: u32,
    pub owner: usize,
    pub pos: Vec3,
    /// Away from the surface it sticks to.
    pub normal: Vec3,
    pub placed_at: f64,
    /// When it last heard someone, and how many they were.
    pub heard: Option<(f64, u8)>,
    /// Shot, and gone at the end of the tick.
    pub broken: bool,
}

impl Sensor {
    /// How many it heard in the last `seconds`.
    pub fn count(&self, time: f64, seconds: f64) -> usize {
        let fresh = self.heard.filter(|(at, _)| time - at < seconds);
        fresh.map_or(0, |(_, count)| count as usize)
    }
}

impl Game {
    /// Whether someone's side has sensors at all: only defenders do. In
    /// practice they are there to try, and listen to whoever placed them.
    pub fn has_sensors(&self, who: usize) -> bool {
        self.endless || self.rounds.is_some() && !self.is_attacker(who)
    }

    pub(crate) fn place_sensor(&mut self, grenade: Grenade) {
        let Grenade { id, owner, pos, .. } = grenade;
        let Some(into) = grenade.stuck else {
            // It fell out of the map.
            let thrower = &mut self.fighters[owner];
            if thrower.is_alive() && !self.endless {
                thrower.grenades[Kind::Sensor as usize] += 1;
            }
            return;
        };
        let own = |s: &Sensor| !self.are_enemies(owner, s.owner);
        if self.sensors.iter().filter(|s| own(s)).count() >= MOST {
            let oldest = self.sensors.iter().position(own);
            self.sensors.remove(oldest.expect("there are some"));
        }
        self.sensors.push(Sensor {
            id,
            owner,
            pos,
            normal: -into,
            placed_at: self.time,
            heard: None,
            broken: false,
        });
        self.bangs.push(Bang {
            id,
            kind: Kind::Sensor,
            pos,
            at: self.time,
            worked: true,
        });
    }

    /// Breaks sensors of the other side along a bullet's way.
    pub(crate) fn shoot_sensors(&mut self, who: usize, legs: &[Leg]) {
        for i in 0..self.sensors.len() {
            let sensor = self.sensors[i];
            let hit = legs.iter().any(|leg| {
                let way = leg.to - leg.from;
                let share = (sensor.pos - leg.from).dot(way) / way.length_squared().max(1e-6);
                let nearest = leg.from + way * share.clamp(0.0, 1.0);
                nearest.distance(sensor.pos) < SIZE
            });
            if hit && (self.endless || self.are_enemies(who, sensor.owner)) {
                self.sensors[i].broken = true;
            }
        }
    }

    pub(crate) fn blast_sensors(&mut self, world: &World, blast: Vec3, reach: f32) {
        for sensor in &mut self.sensors {
            let near = sensor.pos.distance(blast) < reach;
            sensor.broken |= near && world.is_clear(blast, sensor.pos + sensor.normal * 2.0);
        }
    }

    /// Listens, and takes away the broken ones.
    pub(crate) fn update_sensors(&mut self, world: &World) {
        let time = self.time;
        let mut sensors = std::mem::take(&mut self.sensors);
        for sensor in &mut sensors {
            // A portal can open where it sticks.
            sensor.broken |= !self.has_hold(world, sensor);
            if sensor.broken || time < sensor.placed_at + WARM_UP {
                continue;
            }
            let ear = sensor.pos + sensor.normal * 2.0;
            let mut heard = 0;
            for (i, fighter) in self.fighters.iter().enumerate() {
                let listens = self.are_enemies(sensor.owner, i) || self.endless;
                let reach = RANGE * loudness(fighter);
                if !listens || !fighter.is_alive() || reach == 0.0 {
                    continue;
                }
                let feet = fighter.body.pos + Vec3::Y * 20.0;
                heard += (self.space(world).hear(ear, feet).0.distance(ear) < reach) as u8;
            }
            let more = heard as usize > sensor.count(time, PAUSE);
            if heard > 0 && more {
                sensor.heard = Some((time, heard));
            }
        }
        for sensor in sensors.extract_if(.., |s| s.broken).collect::<Vec<_>>() {
            self.next_id += 1;
            self.bangs.push(Bang {
                id: self.next_id,
                kind: Kind::Sensor,
                pos: sensor.pos,
                at: time,
                worked: false,
            });
        }
        self.sensors = sensors;
    }

    fn has_hold(&self, world: &World, sensor: &Sensor) -> bool {
        let point = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let behind = sensor.pos - sensor.normal * 6.0;
        self.space(world).trace(sensor.pos, behind, point).hit()
    }
}
