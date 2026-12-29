//! Guns nobody holds: dropped on purpose for a teammate, or by the dead.

use crate::World;
use crate::game::{DRAW_SECONDS, Fighter, Game, Slot};
use crate::grenade::{HULL, glide};
use crate::gun::Gun;
use crate::movement::State;
use crate::portal::{Leg, Space};
use crate::rifle::{Aim, Weapon};
use crate::rounds::Phase;
use crate::shop::Item;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// More than everyone in a round can lose. The oldest disappear first.
const MOST: usize = 30;
pub(crate) const THROW_SPEED: f32 = 220.0;
/// Guns hardly bounce.
const BOUNCE: f32 = 0.3;
/// How close you have to walk to pick something up without doing anything.
const TOUCH: f32 = 40.0;
/// How far away you can take what you look at.
const ARM: f32 = 110.0;
/// How far you may look past it, in degrees.
const LOOK: f32 = 22.0;

/// A bullet this close to the middle of a gun hits it.
const SIZE: f32 = 10.0;
/// How fast a bullet knocks a gun away, per point of its damage, and at most.
const BULLET_PUSH: f32 = 2.2;
const MOST_PUSH: f32 = 200.0;
/// How fast a blast right next to a gun throws it, and how far blasts reach.
const BLAST_PUSH: f32 = 280.0;
const BLAST_REACH: f32 = 260.0;
/// However many hits it takes, nothing gets faster than this.
const FASTEST: f32 = 420.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Thing {
    /// With the bullets left in it.
    Gun(Gun, u32),
    /// With the moments its two ends are charged again.
    PortalGun([f64; 2]),
}

impl Thing {
    pub fn slot(self) -> Slot {
        match self {
            Thing::Gun(gun, _) if gun.is_sidearm() => Slot::Pistol,
            Thing::Gun(..) => Slot::Main,
            Thing::PortalGun(_) => Slot::PortalGun,
        }
    }

    fn item(self) -> Item {
        match self {
            Thing::Gun(gun, _) => Item::Gun(gun),
            Thing::PortalGun(_) => Item::PortalGun,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loose {
    pub id: u32,
    pub thing: Thing,
    pub by: usize,
    pub at: f64,
    pub pos: Vec3,
    pub vel: Vec3,
    pub resting: bool,
}

impl Loose {
    /// Moves on to `now`, by no more than `dt`.
    pub(crate) fn advance(&mut self, space: Space, now: f64, dt: f32) {
        let left = dt.min((now - self.at) as f32);
        self.resting = self.resting || fall(space, &mut self.pos, &mut self.vel, left);
    }

    /// Knocks it that way, and always a little up, or the ground would stop it.
    fn push(&mut self, way: Vec3, speed: f32, at: f64) {
        let flat = way.with_y(0.0).normalize_or_zero();
        // What lay still has no speed left that counts.
        let before = if self.resting { Vec3::ZERO } else { self.vel };
        let up = (way.y * speed).max(speed * 0.6);
        self.vel = (before + flat * speed + Vec3::Y * up).clamp_length_max(FASTEST);
        self.at = at;
        self.resting = false;
    }
}

/// Lets something heavy fly, bounce a little and come to rest. Returns whether
/// it has.
pub(crate) fn fall(space: Space, pos: &mut Vec3, vel: &mut Vec3, mut left: f32) -> bool {
    for _ in 0..4 {
        if left <= 0.0 {
            return false;
        }
        let Some(normal) = glide(space, pos, vel, &mut left) else {
            continue;
        };
        *vel = (*vel - normal * 2.0 * vel.dot(normal)) * BOUNCE;
        if normal.y > 0.7 && vel.length() < 45.0 {
            return true;
        }
    }
    false
}

/// Where something leaves the hand.
pub(crate) fn hand(world: &World, eye: Vec3, aim: Aim) -> Vec3 {
    let hand = eye + aim.dir() * 16.0 - Vec3::Y * 10.0;
    world.trace(eye, hand, HULL).end
}

impl Fighter {
    /// What is in this slot, if it can be dropped. The small pistol always
    /// stays with you.
    pub(crate) fn droppable(&self, slot: Slot) -> Option<Thing> {
        match slot {
            Slot::Main => self.main.as_ref().map(|w| Thing::Gun(w.gun, w.ammo)),
            Slot::Pistol if self.pistol.gun != Gun::Pistol => {
                Some(Thing::Gun(self.pistol.gun, self.pistol.ammo))
            }
            Slot::PortalGun if self.portal_gun => Some(Thing::PortalGun(self.portal_charged_at)),
            _ => None,
        }
    }

    /// Without it, there is nothing to give back in the shop either.
    fn lose(&mut self, thing: Thing) {
        self.bought.retain(|item| *item != thing.item());
        match thing.slot() {
            Slot::Main => {
                self.main = None;
                self.kept = None;
            }
            Slot::PortalGun => {
                self.portal_gun = false;
                self.portal_charged_at = [0.0; 2];
            }
            _ => self.pistol = Weapon::new(Gun::Pistol),
        }
    }

    fn receive(&mut self, thing: Thing) {
        match thing {
            Thing::Gun(gun, ammo) if gun.is_sidearm() => self.pistol = Weapon::found(gun, ammo),
            Thing::Gun(gun, ammo) => {
                self.main = Some(Weapon::found(gun, ammo));
                self.kept = Some(gun);
            }
            Thing::PortalGun(charged_at) => {
                self.portal_gun = true;
                self.portal_charged_at = charged_at;
            }
        }
    }

    /// Whether taking it is any use: not the same gun with fewer bullets.
    fn wants(&self, thing: Thing) -> bool {
        match (self.droppable(thing.slot()), thing) {
            (Some(Thing::Gun(own, ammo)), Thing::Gun(gun, more)) => own != gun || more > ammo,
            (Some(Thing::PortalGun(_)), Thing::PortalGun(_)) => false,
            _ => true,
        }
    }
}

impl Game {
    /// Guns are only passed around where they matter, and in practice.
    fn has_loose_guns(&self) -> bool {
        self.rounds.is_some() || self.endless
    }

    fn put_down(&mut self, thing: Thing, by: usize, at: f64, pos: Vec3, vel: Vec3) {
        if self.loose.len() >= MOST {
            self.loose.remove(0);
        }
        self.next_id += 1;
        self.loose.push(Loose {
            id: self.next_id,
            thing,
            by,
            at,
            pos,
            vel,
            resting: false,
        });
    }

    /// Throws the gun in hand to where `who` looks. Returns false if what they
    /// hold can't be dropped.
    pub(crate) fn drop_held(
        &mut self,
        world: &World,
        who: usize,
        body: &State,
        aim: Aim,
        time: f64,
    ) -> bool {
        let fighter = &mut self.fighters[who];
        let Some(thing) = fighter.droppable(fighter.slot) else {
            return false;
        };
        if !self.has_loose_guns() {
            return true;
        }
        let shopping = self
            .rounds
            .as_ref()
            .is_some_and(|r| r.phase == Phase::Freeze);
        let fighter = &mut self.fighters[who];
        // A gun bought for someone else: your own is still there.
        let spare =
            shopping && thing.slot() == Slot::Main && fighter.bought.contains(&thing.item());
        let own = fighter.kept.filter(|_| spare);
        fighter.lose(thing);
        if own.is_some() {
            fighter.main = own.map(Weapon::new);
            fighter.kept = own;
        }
        fighter.slot = fighter.best_slot();
        fighter.ready_at = time + DRAW_SECONDS;
        let from = hand(world, body.eye(), aim);
        let vel = aim.dir() * THROW_SPEED + Vec3::Y * 60.0 + body.vel;
        self.put_down(thing, who, time, from, vel);
        true
    }

    /// Everything worth points falls where someone died.
    pub(crate) fn drop_all(&mut self, who: usize, time: f64) {
        if self.rounds.is_none() {
            return;
        }
        let ways = [
            (Slot::Main, 0.5f32),
            (Slot::PortalGun, -1.6),
            (Slot::Pistol, 2.4),
        ];
        for (slot, turn) in ways {
            let fighter = &mut self.fighters[who];
            let Some(thing) = fighter.droppable(slot) else {
                continue;
            };
            fighter.lose(thing);
            if fighter.slot == slot {
                // An empty hand.
                fighter.slot = Slot::Main;
            }
            let way = Aim {
                yaw: fighter.aim.yaw + turn,
                pitch: 0.0,
            };
            let vel = fighter.body.vel * 0.5 + way.dir() * 60.0 + Vec3::Y * 60.0;
            let from = fighter.body.pos + Vec3::Y * 36.0;
            self.put_down(thing, who, time, from, vel);
        }
    }

    /// Bullets knock away the guns in their way, and fly on.
    pub(crate) fn shoot_loose(&mut self, legs: &[Leg], damage: f32, at: f64) {
        for loose in &mut self.loose {
            let hit = legs.iter().find(|leg| {
                let way = leg.to - leg.from;
                let share = (loose.pos - leg.from).dot(way) / way.length_squared().max(1e-6);
                let nearest = leg.from + way * share.clamp(0.0, 1.0);
                nearest.distance(loose.pos) < SIZE
            });
            if let Some(leg) = hit {
                let way = (leg.to - leg.from).normalize_or_zero();
                loose.push(way, (damage * BULLET_PUSH).min(MOST_PUSH), at);
            }
        }
    }

    /// A blast throws guns away from it, also through portals.
    pub(crate) fn blast_loose(&mut self, world: &World, blast: Vec3) {
        for i in 0..self.loose.len() {
            let pos = self.loose[i].pos + Vec3::Y * 4.0;
            let Some(image) = self.space(world).sight(pos, blast) else {
                continue;
            };
            let near = 1.0 - image.distance(pos) / BLAST_REACH;
            if near > 0.0 {
                let way = (pos - image).normalize_or(Vec3::Y);
                let time = self.time;
                self.loose[i].push(way, BLAST_PUSH * near.sqrt(), time);
            }
        }
    }

    /// The gun on the ground that `who` would take from here, by its place in
    /// `loose`: the one closest to where they look.
    pub fn within_reach(&self, world: &World, who: usize) -> Option<usize> {
        let fighter = &self.fighters[who];
        self.takeable(world, who, fighter.body.eye(), fighter.aim)
    }

    pub(crate) fn takeable(&self, world: &World, who: usize, eye: Vec3, aim: Aim) -> Option<usize> {
        let fighter = &self.fighters[who];
        if !fighter.is_alive() {
            return None;
        }
        let near = self.loose.iter().enumerate().filter_map(|(i, loose)| {
            let away = loose.pos - eye;
            let off = away.angle_between(aim.dir()).to_degrees();
            let ok = away.length() < ARM && off < LOOK && fighter.wants(loose.thing);
            ok.then_some((i, off))
        });
        near.filter(|(i, _)| world.is_clear(eye, self.loose[*i].pos))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Takes a gun off the ground, and leaves the one it replaces there.
    pub(crate) fn take(&mut self, index: usize, who: usize, feet: Vec3, time: f64, hold: bool) {
        let thing = self.loose.remove(index).thing;
        let fighter = &mut self.fighters[who];
        let old = fighter.droppable(thing.slot());
        if let Some(old) = old {
            fighter.lose(old);
        }
        fighter.receive(thing);
        if hold {
            if let Some(gun) = fighter.gun_mut() {
                gun.cancel_reload();
            }
            fighter.slot = thing.slot();
            fighter.ready_at = time + DRAW_SECONDS;
        }
        if let Some(old) = old {
            self.put_down(old, who, time, feet + Vec3::Y * 30.0, Vec3::ZERO);
        }
    }

    /// Whoever has no main gun or portal gun gets one by walking over it.
    /// Never the one they dropped themselves, or it would come right back.
    /// People can turn this off.
    pub(crate) fn pick_up(&mut self, world: &World) {
        for who in 0..self.fighters.len() {
            let fighter = &self.fighters[who];
            if !fighter.is_alive() || fighter.no_pickup {
                continue;
            }
            let feet = fighter.body.pos;
            let touched = self.loose.iter().position(|loose| {
                let slot = loose.thing.slot();
                let height = (loose.pos.y - feet.y).clamp(0.0, 60.0);
                loose.by != who
                    && matches!(slot, Slot::Main | Slot::PortalGun)
                    && !fighter.carries(slot)
                    && loose.pos.distance(feet + Vec3::Y * height) < TOUCH
                    && world.is_clear(feet + Vec3::Y * 36.0, loose.pos)
            });
            if let Some(index) = touched {
                let main = self.loose[index].thing.slot() == Slot::Main;
                // Not in the middle of a fight with the pistol.
                let busy = self.time < fighter.last_shot_at + 1.5
                    || matches!(
                        fighter.slot,
                        Slot::Grenade(_) | Slot::PortalGun | Slot::Bomb
                    );
                let hold = main && !busy && !fighter.no_equip;
                self.take(index, who, feet, self.time, hold);
            }
        }
    }
}
