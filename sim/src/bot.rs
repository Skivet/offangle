//! Bots. They see through their own eyes and act through the same input as a
//! person, so they obey the same movement, recoil and spread.

use crate::arena::Level;
use crate::game::{Act, Fighter, Game, Input, Press, Slot, Trigger};
use crate::grenade::Kind;
use crate::gun::Gun;
use crate::movement::{self, STAND_EYE};
use crate::nav::{Door, Nav, Stop, can_walk, should_jump};
use crate::random::Rng;
use crate::rifle::{ACCURATE_SPEED, Aim, Weapon};
use crate::rounds::Phase as RoundPhase;
use crate::shop::Item;
use crate::tactics::{Order, Task};
use crate::tuning::BotSkill;
use crate::{TICK, Tuning};
use glam::{Vec2, Vec3, vec2};

/// Half the angle bots can see, in degrees.
const VIEW_ANGLE: f32 = 60.0;
/// They sense someone this close even from behind.
const SENSE_DISTANCE: f32 = 90.0;
const HEAR_SHOTS: f32 = 1800.0;
/// Running can be heard from here; walking and ducking are silent.
const HEAR_STEPS: f32 = 500.0;
pub const LOUD_SPEED: f32 = 0.65;
const SPRINT_SPEED: f32 = 1.2;
const SPRINT_LOUDNESS: f32 = 1.6;
/// From here on they use their sights.
const SIGHTS_DISTANCE: f32 = 700.0;
/// They sprint if there is at least this much way left.
const SPRINT_DISTANCE: f32 = 500.0;
/// A slide needs this much free floor ahead.
const SLIDE_ROOM: f32 = 280.0;
/// How long to hunt someone who went out of sight.
const MEMORY_SECONDS: f32 = 4.0;
/// Aim trails a target that changes direction by this long.
const TRACKING_LAG: f32 = 0.12;
/// Someone with orders doesn't fight over a long distance for longer than this
/// without a break, and then goes on for so many of so many seconds.
const DUEL_SECONDS: f32 = 5.0;
const MOVE_ON: [f32; 2] = [2.5, 4.0];
/// They hold a teammate on their shoulders for this long.
const CARRY_SECONDS: f32 = 20.0;
/// They fire at wood for this long after someone went behind it.
const SPAM_SECONDS: f32 = 1.4;
/// But only if at least this share of the damage gets through.
const SPAM_DAMAGE: f32 = 0.3;
/// With a shotgun they walk up to this close, and beyond the other distance
/// the pistol does more.
const SHOTGUN_CLOSE: f32 = 260.0;
const SHOTGUN_FAR: f32 = 620.0;

#[derive(Clone, Debug)]
struct Contact {
    who: usize,
    reaction: f32,
    seen_for: f32,
    unseen_for: f32,
    /// Where the enemy's feet seem to be; through a portal that is not where
    /// they really are.
    pos: Vec3,
    /// Where to go to find them.
    place: Vec3,
    vel: Vec3,
    eye_height: f32,
    /// Fires through the wood they hide behind.
    spam: bool,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    /// Sidestep to be hard to hit.
    Strafe { side: f32, until: f64 },
    /// Stand still and fire until the rifle's shot count reaches `last_shot`.
    Burst {
        last_shot: u32,
        until: f64,
        duck: bool,
    },
}

/// How a bot can get around.
pub struct Ways<'a> {
    pub nav: &'a Nav,
    pub doors: Vec<&'a Door>,
}

#[derive(Clone, Debug)]
pub struct Bot {
    rng: Rng,
    was_dead: bool,
    aim: Aim,
    contact: Option<Contact>,
    hurt_at: f64,
    phase: Phase,
    aim_high: bool,
    mistake: Vec2,
    next_mistake: Vec2,
    new_mistake_at: f64,
    route: Vec<Stop>,
    next_point: usize,
    /// The portals known when the route was made, and how many were passed.
    doors: Vec<Vec3>,
    passages: u32,
    slide_until: f64,
    slide_again_at: f64,
    glance: Option<(Vec3, f64)>,
    listen_again_at: f64,
    check_progress_at: f64,
    progress_from: Vec3,
    ticks: u32,
    /// Where the current orders lead, and through which pair of portals.
    ordered: Option<(Vec3, Option<usize>)>,
    /// The arrival they last shopped for.
    shopped: u32,
    carried: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            was_dead: true,
            aim: Aim::default(),
            contact: None,
            hurt_at: 0.0,
            phase: Phase::Strafe {
                side: 1.0,
                until: 0.0,
            },
            aim_high: false,
            mistake: Vec2::ZERO,
            next_mistake: Vec2::ZERO,
            new_mistake_at: 0.0,
            route: Vec::new(),
            next_point: 0,
            doors: Vec::new(),
            passages: 0,
            slide_until: 0.0,
            slide_again_at: 0.0,
            glance: None,
            listen_again_at: 0.0,
            check_progress_at: 0.0,
            progress_from: Vec3::ZERO,
            // Spread the occasional work of different bots over the ticks.
            ticks: seed as u32,
            ordered: None,
            shopped: u32::MAX,
            carried: 0.0,
        }
    }

    /// Decides what to do for the next tick.
    #[allow(clippy::too_many_arguments)]
    pub fn think(
        &mut self,
        me: usize,
        level: &Level,
        ways: &Ways,
        tuning: &Tuning,
        skill: &BotSkill,
        game: &Game,
        order: Option<&Order>,
    ) -> Input {
        let my = &game.fighters[me];
        if !my.is_alive() {
            self.was_dead = true;
            return Input::default();
        }
        if self.was_dead {
            let rng = self.rng.clone();
            *self = Self {
                rng,
                ticks: self.ticks,
                was_dead: false,
                aim: my.aim,
                ..Self::new(0)
            };
            self.hurt_at = game.time;
        }
        self.ticks = self.ticks.wrapping_add(1);
        // Portals may have turned us around.
        self.aim = my.aim;

        self.mind_portals(my, ways);
        self.look_for_enemies(me, level, skill, game);
        self.listen(me, level, ways, game, order.is_some());

        let through = self.hidden_behind_wood(my, level, game);
        let noticed =
            |c: &Contact| c.seen_for >= c.reaction && (c.unseen_for < 0.25 || through.is_some());
        let mut input = Input::default();
        let press = |act| Press {
            at: 0.0,
            aim: my.aim,
            act,
        };
        let throwing = matches!(order, Some(o) if matches!(o.task, Task::Throw(_)));
        let fighting = self.contact.as_ref().is_some_and(noticed);
        // The bomb doesn't wait until one of two bad shots hits.
        let expected = order.is_some_and(|o| o.goal.distance(my.body.pos) > 200.0);
        let drags_on = |c: &Contact| {
            let [go, lap] = MOVE_ON;
            let over = c.seen_for - DUEL_SECONDS;
            over > 0.0 && over % lap < go && c.pos.distance(my.body.pos) > SIGHTS_DISTANCE
        };
        let fighting = fighting && !(expected && self.contact.as_ref().is_some_and(drags_on));
        // An empty gun up close is what the pistol is for.
        let empty = |w: &Weapon| w.ammo == 0 || w.reload_left > 0.4;
        // Neither is a shotgun of any use from far away.
        let reach = if my.slot == Slot::Pistol { 0.75 } else { 1.0 } * SHOTGUN_FAR;
        let away = self.contact.as_ref().map(|c| c.pos.distance(my.body.pos));
        let too_far = |w: &Weapon| w.gun == Gun::Shotgun && away.is_some_and(|d| d > reach);
        let gun = match &my.main {
            Some(main) if !(fighting && (empty(main) || too_far(main)) && my.pistol.ammo > 0) => {
                Slot::Main
            }
            _ => Slot::Pistol,
        };
        if my.slot != gun && (fighting || !throwing) {
            input.presses.push(press(Act::Switch(gun)));
        }
        let (wish, duck, fire) = if fighting {
            let mut moves = self.fight(my, level, tuning, skill, game.time, through);
            // With a teammate in front, step aside instead of shooting.
            let range = self
                .contact
                .as_ref()
                .map_or(0.0, |c| c.pos.distance(my.body.pos));
            let dir = self.aim.offset(my.punch()).dir();
            if moves.2
                && let Some(side) = game.mate_in_the_way(me, dir, range)
            {
                moves.2 = false;
                // `fight` counts sides the other way round.
                self.phase = Phase::Strafe {
                    side: -side,
                    until: game.time + 0.3,
                };
            }
            let far = |c: &Contact| c.pos.distance(my.body.pos) > SIGHTS_DISTANCE;
            input.movement.aim =
                matches!(self.phase, Phase::Burst { .. }) && self.contact.as_ref().is_some_and(far);
            moves
        } else if let Some(order) = order {
            let wish = self.obey(my, order, level, ways, skill, game.time, &mut input);
            (wish, input.using, false)
        } else {
            let wish = self.travel(my, level, ways, skill, game.time, &mut input);
            (wish, false, false)
        };

        // Whoever stands on them wants them to stay, but not forever.
        self.carried = if game.carries_someone(me) {
            self.carried + TICK
        } else {
            (self.carried - TICK).max(0.0)
        };
        let carrying = game.carries_someone(me) && self.carried < CARRY_SECONDS;
        let (wish, duck) = if carrying {
            self.progress_from = Vec3::INFINITY;
            input.movement.jump_pressed = false;
            input.movement.jump_held = false;
            (Vec3::ZERO, false)
        } else {
            (wish, duck)
        };

        let (sin, cos) = self.aim.yaw.sin_cos();
        input.movement = movement::Input {
            forward: wish.dot(Vec3::new(-sin, 0.0, -cos)),
            side: wish.dot(Vec3::new(cos, 0.0, -sin)),
            yaw: self.aim.yaw,
            pitch: self.aim.pitch,
            duck: duck || input.movement.duck && !carrying,
            ..input.movement
        };
        input.aims = vec![(0.0, self.aim)];
        if fire {
            input.trigger = Some(Trigger {
                from: 0.0,
                until: f32::INFINITY,
                // Clicking anew every time is what guns without automatic fire
                // need.
                click_aim: Some(self.aim),
            });
        }
        let pair = order.is_some_and(|o| o.buys_portals);
        let sensor = order.is_some_and(|o| o.buys_sensor);
        for item in self.shop(me, game, pair, sensor) {
            input.presses.push(press(Act::Shop(item)));
        }
        input
    }

    /// Decides once per round or life what to buy or pick.
    fn shop(&mut self, me: usize, game: &Game, portals: bool, sensors: bool) -> Vec<Item> {
        let my = &game.fighters[me];
        if self.shopped == my.arrivals || !game.can_shop(me) {
            return Vec::new();
        }
        if game
            .rounds
            .as_ref()
            .is_some_and(|r| r.phase != RoundPhase::Freeze)
        {
            return Vec::new();
        }
        self.shopped = my.arrivals;
        let luck = self.rng.unit();
        let favorite = match luck {
            l if l < 0.5 => Gun::Rifle,
            l if l < 0.7 => Gun::Smg,
            l if l < 0.82 => Gun::Shotgun,
            l if l < 0.95 => Gun::Marksman,
            _ => Gun::Sniper,
        };
        if !game.is_competitive() {
            return vec![Item::Gun(favorite)];
        }
        let mut left = my.points;
        let mut list = Vec::new();
        let mut buy = |item: Item, keep: u32| {
            let affordable = left >= item.price() + keep;
            if affordable {
                left -= item.price();
                list.push(item);
            }
            affordable
        };
        // Either enough for a proper gun, or a cheap one, or save up.
        let armed =
            my.main.is_some() || buy(Item::Gun(favorite), 300) || buy(Item::Gun(Gun::Rifle), 0);
        if !armed && self.rng.chance(0.5) {
            let close = self.rng.chance(0.4) && buy(Item::Gun(Gun::Shotgun), 0);
            if !close && !buy(Item::Gun(Gun::Smg), 0) {
                buy(Item::Gun(Gun::Heavy), 0);
            }
        }
        let keep = if armed { 0 } else { 1000 };
        let has_portals = my.portal_gun || my.grenades[Kind::Portal as usize] > 0;
        if portals && armed && !has_portals && !buy(Item::PortalGun, 0) {
            buy(Item::Grenade(Kind::Portal), 0);
        }
        let sensor = Kind::Sensor as usize;
        if sensors && my.grenades[sensor] == 0 {
            buy(Item::Grenade(Kind::Sensor), 0);
        }
        for kind in [Kind::Smoke, Kind::Flash, Kind::Blast] {
            if my.grenades[kind as usize] == 0 {
                buy(Item::Grenade(kind), keep);
            }
        }
        list
    }

    fn look_for_enemies(&mut self, me: usize, level: &Level, skill: &BotSkill, game: &Game) {
        let my = &game.fighters[me];
        let eye = my.body.eye();

        // Being shot tells you roughly where from.
        if let Some(hurt) = my.last_hurt.filter(|h| h.at > self.hurt_at) {
            self.hurt_at = hurt.at;
            if self.contact.as_ref().is_none_or(|c| c.unseen_for > 0.0) {
                self.glance = Some((hurt.from, game.time + 1.0));
            }
        }

        let current = self.contact.as_ref().map(|c| c.who);
        let mut nearest: Option<(f32, usize, Vec3)> = None;
        for (i, other) in game.fighters.iter().enumerate() {
            if !game.are_enemies(me, i) || !other.is_alive() || other.is_protected(game.time) {
                continue;
            }
            let distance = other.body.eye().distance(eye);
            // Stick with the current enemy unless another is much closer.
            let weight = if current == Some(i) {
                distance * 0.5
            } else {
                distance
            };
            if nearest.is_none_or(|(best, ..)| weight < best)
                && let Some(offset) = self.sees(my, other, level, game)
            {
                nearest = Some((weight, i, offset));
            }
        }

        if let Some((_, who, offset)) = nearest {
            let body = &game.fighters[who].body;
            let seen_at = body.pos + offset;
            if current != Some(who) {
                let distance = body.pos.distance(my.body.pos);
                self.contact = Some(Contact {
                    who,
                    reaction: skill.bot_reaction * self.rng.range(0.8, 1.3),
                    seen_for: 0.0,
                    unseen_for: 0.0,
                    pos: seen_at,
                    place: body.pos,
                    vel: body.vel,
                    eye_height: body.eye_height,
                    spam: self.rng.chance(skill.bot_recoil_control),
                });
                self.aim_high = self.rng.chance(skill.bot_headshots);
                // A first glance is off by more than a settled aim.
                self.mistake = self.random_mistake(skill) * 2.5;
                self.new_mistake_at = 0.0;
                if distance > 350.0 {
                    self.start_burst(my, distance, game.time);
                }
            }
            let contact = self.contact.as_mut().expect("just set");
            if contact.unseen_for > 0.4 {
                // Expecting them makes the second reaction quicker.
                contact.seen_for = contact.reaction * 0.5;
            }
            contact.unseen_for = 0.0;
            contact.seen_for += TICK;
            contact.vel += (body.vel - contact.vel) * (TICK / TRACKING_LAG).min(1.0);
            contact.pos = seen_at + (contact.vel - body.vel) * TRACKING_LAG;
            contact.place = body.pos;
            contact.eye_height = body.eye_height;
        } else if let Some(contact) = &mut self.contact {
            contact.unseen_for += TICK;
            let gone = !game.fighters[contact.who].is_alive();
            if gone || contact.unseen_for > MEMORY_SECONDS {
                self.contact = None;
                self.route.clear();
            }
        }
    }

    /// How far from their real place someone appears, if visible: zero except
    /// through portals.
    fn sees(&self, my: &Fighter, other: &Fighter, level: &Level, game: &Game) -> Option<Vec3> {
        if my.is_blind(game.time) {
            return None;
        }
        let eye = my.body.eye();
        let head = other.body.eye();
        let chest = other.body.pos + Vec3::Y * (other.body.eye_height - 14.0);
        [head, chest].into_iter().find_map(|point| {
            let image = game.sight(&level.world, eye, point)?;
            let facing = (image - eye).normalize_or_zero().dot(self.aim.dir());
            let in_view = facing > VIEW_ANGLE.to_radians().cos();
            (in_view || image.distance(eye) < SENSE_DISTANCE).then_some(image - point)
        })
    }

    /// Turns towards noises, and goes to have a look. Noise from a portal draws
    /// eyes to the portal.
    fn listen(&mut self, me: usize, level: &Level, ways: &Ways, game: &Game, has_orders: bool) {
        // Shots stay loud for longer than eight ticks.
        let busy = self.contact.is_some() || game.time < self.listen_again_at;
        if busy || !self.ticks.is_multiple_of(8) {
            return;
        }
        let my_pos = game.fighters[me].body.pos;
        let ear = game.fighters[me].body.eye();
        let space = game.space(&level.world);
        let heard = game
            .fighters
            .iter()
            .enumerate()
            .filter(|(i, f)| game.are_enemies(me, *i) && f.is_alive());
        let heard = heard.filter_map(|(_, f)| {
            let just_shot = game.time - f.last_shot_at < 0.1;
            let reach = if just_shot {
                HEAR_SHOTS
            } else {
                HEAR_STEPS * loudness(f)
            };
            if reach == 0.0 {
                return None;
            }
            let (at, _) = space.hear(ear, f.body.pos + Vec3::Y * STAND_EYE);
            let distance = at.distance(ear);
            (distance < reach).then_some((distance, f.body.pos, at))
        });
        let Some((distance, pos, at)) = heard.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            return;
        };

        self.listen_again_at = game.time + self.rng.range(1.0, 2.5) as f64;
        if distance < HEAR_STEPS {
            self.glance = Some((at, game.time + 0.8));
        }
        if !has_orders && self.rng.chance(0.6) {
            self.go_to(my_pos, pos, ways);
        }
    }

    /// Returns the direction to move in, and whether to duck and fire.
    fn fight(
        &mut self,
        my: &Fighter,
        level: &Level,
        tuning: &Tuning,
        skill: &BotSkill,
        time: f64,
        through: Option<Vec3>,
    ) -> (Vec3, bool, bool) {
        let contact = self.contact.clone().expect("fighting someone");
        let visible = contact.unseen_for == 0.0 || through.is_some();
        let eye = my.body.eye();
        let height = if self.aim_high { 1.0 } else { -13.0 };
        let point = contact.pos + Vec3::Y * (contact.eye_height + height);
        let point = through.unwrap_or(point);
        let shotgun = my.gun().is_some_and(|w| w.gun == Gun::Shotgun);
        let distance = point.distance(eye);
        let perfect = Aim::towards(point - eye);

        if time >= self.new_mistake_at {
            self.next_mistake = self.random_mistake(skill);
            self.new_mistake_at = time + self.rng.range(0.15, 0.4) as f64;
        }
        self.mistake += (self.next_mistake - self.mistake) * (6.0 * TICK);
        let wanted = perfect
            .offset(self.mistake)
            .offset(-my.punch() * skill.bot_recoil_control);
        self.turn_towards(wanted, skill.bot_turn_speed);

        // A shotgun spreads as much either way.
        let too_fast = my.body.speed() > tuning.max_speed * ACCURATE_SPEED && !shotgun;
        let sideways = Vec3::Y.cross(point - eye).with_y(0.0).normalize_or_zero();
        match self.phase {
            Phase::Strafe { side, until } => {
                if time >= until {
                    self.start_burst(my, distance, time);
                }
                let ahead = my.body.pos + sideways * side * 40.0;
                if !can_walk(&level.world, my.body.pos, ahead) {
                    self.phase = Phase::Strafe { side: -side, until };
                }
                let wish = sideways * side + self.approach(my, level, point, shotgun);
                (wish.normalize_or_zero(), false, false)
            }
            Phase::Burst {
                last_shot,
                until,
                duck,
            } => {
                let empty = my.gun().is_none_or(|w| w.reload_left > 0.0);
                if my.shots_fired >= last_shot || time >= until || empty {
                    let side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                    let pause = self.rng.range(0.25, 0.6) as f64;
                    self.phase = Phase::Strafe {
                        side,
                        until: time + pause,
                    };
                }
                // Counter-strafe: push against the current movement to stop.
                let brake = if too_fast {
                    -my.body.vel.with_y(0.0).normalize()
                } else {
                    self.approach(my, level, point, shotgun)
                };
                let bullets_go = self.aim.offset(my.punch());
                // Judged by where they think the enemy is, mistakes included.
                let off_by = bullets_go.degrees_to(perfect.offset(self.mistake)).length();
                // Roughly the size of a chest, plus some optimism.
                let fan = my.gun().map_or(0.0, |w| w.gun.stats().fan);
                let close_enough = (12.0 / distance).atan().to_degrees() + 0.8 + fan * 0.4;
                let fire = visible && !too_fast && off_by < close_enough;
                (brake, duck, fire && my.shots_fired < last_shot)
            }
        }
    }

    fn start_burst(&mut self, my: &Fighter, distance: f32, time: f64) {
        let (few, many) = match distance {
            d if d < 400.0 => (7.0, 14.0),
            d if d < 900.0 => (3.0, 7.0),
            _ => (1.0, 4.0),
        };
        let (mut bullets, mut pause) = (self.rng.range(few, many) as u32, 0.1);
        if my.gun().is_some_and(|w| w.gun == Gun::Shotgun) {
            (bullets, pause) = (bullets.min(2), 0.9);
        }
        if my.gun().is_some_and(|w| w.gun == Gun::Sniper) {
            (bullets, pause) = (1, 1.5);
        }
        self.phase = Phase::Burst {
            last_shot: my.shots_fired + bullets,
            until: time + 0.7 + bullets as f64 * pause,
            duck: distance > 300.0 && self.rng.chance(0.15),
        };
    }

    /// The way towards an enemy who is too far away for a shotgun.
    fn approach(&self, my: &Fighter, level: &Level, point: Vec3, shotgun: bool) -> Vec3 {
        let way = (point - my.body.pos).with_y(0.0);
        let dir = way.normalize_or_zero();
        let free = || can_walk(&level.world, my.body.pos, my.body.pos + dir * 40.0);
        if shotgun && way.length() > SHOTGUN_CLOSE && free() {
            dir
        } else {
            Vec3::ZERO
        }
    }

    /// Where to fire at someone who just went behind wood: at the spot where
    /// they seem to be, which is only a guess.
    fn hidden_behind_wood(&self, my: &Fighter, level: &Level, game: &Game) -> Option<Vec3> {
        let contact = self.contact.as_ref()?;
        let recent = contact.unseen_for > 0.0 && contact.unseen_for < SPAM_SECONDS;
        let main = my.main.as_ref().filter(|_| my.slot == Slot::Main)?;
        if !recent || !contact.spam || my.is_blind(game.time) {
            return None;
        }
        // They run on for a moment, but not through the crate.
        let ran = contact.vel.with_y(0.0) * contact.unseen_for.min(0.35);
        let guess = contact.pos + ran + Vec3::Y * (contact.eye_height - 13.0).min(40.0);
        let eye = my.body.eye();
        let way = guess - eye;
        let pierce = main.gun.stats().pierce;
        let range = way.length();
        let (path, wood) =
            game.space(&level.world)
                .bullet(eye, way.normalize_or_zero(), range, pierce);
        let reaches = path.legs.len() == 1 && path.legs[0].to.distance(guess) < 4.0;
        let left = wood.left_at(range);
        (reaches && (SPAM_DAMAGE..0.999).contains(&left)).then_some(guess)
    }

    /// Goes where the team needs this bot, and does what is needed there.
    #[allow(clippy::too_many_arguments)]
    fn obey(
        &mut self,
        my: &Fighter,
        order: &Order,
        level: &Level,
        ways: &Ways,
        skill: &BotSkill,
        time: f64,
        input: &mut Input,
    ) -> Vec3 {
        let pos = my.body.pos;
        if self
            .ordered
            .is_none_or(|(goal, via)| goal.distance(order.goal) > 8.0 || via != order.via)
        {
            self.ordered = Some((order.goal, order.via));
            self.go_to(pos, order.goal, ways);
        }
        let left = (order.goal - pos).with_y(0.0);
        let close = left.length() < 60.0 && (order.goal.y - pos.y).abs() < 40.0;
        if !close {
            if self.next_point >= self.route.len() {
                self.go_to(pos, order.goal, ways);
            }
            return self.travel(my, level, ways, skill, time, input);
        }

        self.progress_from = Vec3::INFINITY;
        // The last steps are slow, to stop on the spot.
        let precise = matches!(order.task, Task::Throw(_) | Task::Open(_));
        let near_enough = if precise { 5.0 } else { 24.0 };
        let wish = if left.length() > near_enough {
            input.movement.walk = precise || left.length() < 30.0;
            left.normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        let arrived = wish == Vec3::ZERO && my.body.speed() < 8.0;

        let eye = my.body.eye();
        let alert = self.contact.clone().filter(|c| c.unseen_for < 3.0);
        let wanted = match order.task {
            Task::Throw(lineup) => {
                let slot = Slot::Grenade(lineup.kind);
                let mut act = |act| {
                    input.presses.push(Press {
                        at: 0.0,
                        aim: lineup.aim,
                        act,
                    });
                };
                if my.slot != slot {
                    act(Act::Switch(slot));
                } else if arrived && self.aim.degrees_to(lineup.aim).length() < 0.5 {
                    act(Act::Throw(lineup.strength));
                }
                lineup.aim
            }
            // The gun can be fired without taking it in hand, as people can.
            Task::Open(shot) => {
                let aim = Aim::towards(shot.at - eye);
                if arrived && self.aim.degrees_to(aim).length() < 0.5 {
                    input.presses.push(Press {
                        at: 0.0,
                        aim,
                        act: Act::Portal(shot.end),
                    });
                }
                aim
            }
            _ if alert.is_some() => {
                let contact = alert.as_ref().expect("checked above");
                Aim::towards(contact.pos + Vec3::Y * STAND_EYE - eye)
            }
            _ => {
                let look = self.glance.filter(|(_, until)| time < *until);
                let look = look.map_or(order.look, |(at, _)| at);
                // Eyes wander a little around the angle being held.
                let sway = (time * 0.7 + order.goal.x as f64).sin() as f32;
                Aim::towards(look - eye).offset(vec2(sway * 5.0, 0.0))
            }
        };
        self.turn_towards(wanted, skill.bot_turn_speed * 0.6);
        input.using = arrived && matches!(order.task, Task::Plant | Task::Defuse);
        input.reload = low(my) && alert.is_none() && !input.using;
        wish
    }

    /// Heads for the last enemy, a noise, or somewhere new.
    fn travel(
        &mut self,
        my: &Fighter,
        level: &Level,
        ways: &Ways,
        skill: &BotSkill,
        time: f64,
        input: &mut Input,
    ) -> Vec3 {
        let pos = my.body.pos;
        // A safe moment is the time to reload.
        let safe = self.contact.as_ref().is_none_or(|c| c.unseen_for > 1.0);
        input.reload = safe && low(my);

        if self.next_point >= self.route.len() && self.ordered.is_none() {
            let goal = match &self.contact {
                Some(contact) if contact.place.distance(pos) > 60.0 => contact.place,
                _ => ways.nav.nodes[self.rng.index(ways.nav.nodes.len())],
            };
            self.go_to(pos, goal, ways);
        }

        if time >= self.check_progress_at {
            let stuck = pos.distance(self.progress_from) < 24.0 && self.check_progress_at > 0.0;
            if stuck {
                input.movement.jump_pressed = true;
                let anywhere = ways.nav.nodes[self.rng.index(ways.nav.nodes.len())];
                self.go_to(pos, self.ordered.map_or(anywhere, |o| o.0), ways);
            }
            self.progress_from = pos;
            self.check_progress_at = time + 0.7;
        }

        // Cut corners the grid would force us around, but don't miss a portal.
        let mut door = self.route.iter().skip(self.next_point);
        let door = door.position(|stop| stop.door.is_some());
        let door = door.map(|ahead| self.next_point + ahead);
        if self.ticks.is_multiple_of(8) {
            let last = (self.next_point + 4).min(door.unwrap_or(self.route.len()));
            let shortcut = (self.next_point + 1..last)
                .rev()
                .find(|&i| can_walk(&level.world, pos, self.route[i].pos));
            self.next_point = shortcut.unwrap_or(self.next_point);
        }
        let Some(&Stop {
            pos: point, leap, ..
        }) = self.route.get(self.next_point)
        else {
            return Vec3::ZERO;
        };
        let to_point = (point - pos).with_y(0.0);
        let reached = match door {
            // Lined up with the opening, which is not much wider than a person.
            Some(next) if next == self.next_point + 1 => {
                let into = self.route[next].door.expect("is a door");
                to_point.reject_from(into).length() < 8.0 && to_point.length() < 60.0
            }
            // The other side is a new route.
            Some(next) if next == self.next_point => false,
            _ if leap => {
                let landed = my.body.on_ground && (point.y - pos.y).abs() < 20.0;
                landed && to_point.length() < 24.0
            }
            _ => to_point.length() < 20.0,
        };
        if reached {
            self.next_point += 1;
        }

        self.glance = self.glance.filter(|(_, until)| time < *until);
        let look_at = if leap {
            // Hands and eyes on the ledge.
            pos + to_point.normalize_or_zero() * 100.0 + Vec3::Y * STAND_EYE
        } else if let Some((at, _)) = self.glance {
            at
        } else if let Some(contact) = self.contact.as_ref().filter(|c| c.unseen_for < 2.0) {
            contact.pos + Vec3::Y * STAND_EYE
        } else {
            let end = door.map_or(self.route.len(), |i| i + 1);
            let ahead = &self.route[self.next_point.min(end - 1)..end];
            let far = ahead.iter().find(|p| p.pos.distance(pos) > 150.0);
            far.or(ahead.last()).map_or(point, |p| p.pos) + Vec3::Y * STAND_EYE
        };
        if look_at.distance(my.body.eye()) > 40.0 {
            let calm = if self.glance.is_some() || self.contact.is_some() {
                1.0
            } else {
                0.5
            };
            let wanted = Aim::towards(look_at - my.body.eye());
            self.turn_towards(wanted, skill.bot_turn_speed * calm);
        }
        let calm = self.contact.is_none() && self.glance.is_none();
        let goal = self.route.last().map_or(pos, |stop| stop.pos);
        // Slowly around the corner of a portal.
        let at_door = door.is_some_and(|i| i <= self.next_point + 1) && to_point.length() < 120.0;
        let sprint = calm && goal.distance(pos) > SPRINT_DISTANCE && !at_door && !leap;
        input.movement.sprint = sprint;
        let wish = to_point.normalize_or_zero();
        if leap {
            input.movement.jump_held = true;
            input.movement.jump_pressed |= should_jump(&level.world, &my.body, wish);
        }
        if sprint {
            self.maybe_slide(my, level, wish, time, input);
        }
        wish
    }

    /// Slides where there is enough room straight ahead, and sometimes jumps
    /// out of it.
    fn maybe_slide(
        &mut self,
        my: &Fighter,
        level: &Level,
        wish: Vec3,
        time: f64,
        input: &mut Input,
    ) {
        let body = &my.body;
        let ready = body.on_ground && !body.sliding && body.slide_wait == 0.0;
        if ready && time >= self.slide_again_at {
            // Look again soon, but don't take every chance.
            self.slide_again_at = time + 0.25;
            let ahead = body.vel.with_y(0.0).normalize_or_zero();
            let straight = ahead.dot(wish) > 0.97;
            let end = body.pos + ahead * SLIDE_ROOM;
            if straight && self.rng.chance(0.3) && can_walk(&level.world, body.pos, end) {
                self.slide_until = time + self.rng.range(0.5, 0.9) as f64;
                self.slide_again_at = time + self.rng.range(2.5, 7.0) as f64;
            }
        }
        input.movement.duck = time < self.slide_until;
        if body.sliding && !input.movement.duck {
            input.movement.jump_pressed |= self.rng.chance(0.5);
        }
    }

    /// Portals that open, close or were just passed call for a new route.
    fn mind_portals(&mut self, my: &Fighter, ways: &Ways) {
        let passed = std::mem::replace(&mut self.passages, my.body.passages) != my.body.passages;
        let same = self.doors.iter().eq(ways.doors.iter().map(|d| &d.front));
        if same && !passed {
            return;
        }
        self.doors = ways.doors.iter().map(|d| d.front).collect();
        if let Some(goal) = self.route.last().map(|stop| stop.pos) {
            self.progress_from = Vec3::INFINITY;
            if passed && let Some((_, via)) = &mut self.ordered {
                *via = None;
            }
            self.go_to(my.body.pos, goal, ways);
        }
    }

    fn go_to(&mut self, from: Vec3, to: Vec3, ways: &Ways) {
        let taste = (self.rng.unit() * 1e6) as u64;
        let via = self.ordered.and_then(|(_, via)| via);
        let own = ways.doors.iter().copied().filter(|d| Some(d.pair) == via);
        let distance = |d: &Door| d.front.distance_squared(from);
        let via = own.min_by(|a, b| distance(a).total_cmp(&distance(b)));
        self.route = ways.nav.route_through(from, to, taste, &ways.doors, via);
        // The first point is where we already are.
        self.next_point = 1.min(self.route.len().saturating_sub(1));
    }

    fn turn_towards(&mut self, wanted: Aim, speed: f32) {
        let left = self.aim.degrees_to(wanted);
        let turn = left * (1.0 - (-speed * TICK).exp());
        // Even a fast flick takes a moment.
        self.aim = self.aim.offset(turn.clamp_length_max(speed * 60.0 * TICK));
        self.aim.pitch = self.aim.pitch.clamp(-1.55, 1.55);
    }

    /// Mostly small, sometimes large, wider than tall.
    fn random_mistake(&mut self, skill: &BotSkill) -> Vec2 {
        let mut wobble = || self.rng.range(-1.0, 1.0) + self.rng.range(-1.0, 1.0);
        vec2(wobble(), wobble() * 0.6) * skill.bot_aim_error
    }
}

/// How far someone's footsteps carry, as a share of normal running.
pub fn loudness(fighter: &Fighter) -> f32 {
    let speed = fighter.body.speed() / crate::Tuning::default().max_speed;
    match speed {
        // Boots on the wall are as loud as running.
        _ if fighter.body.vault.is_some() => 1.0,
        _ if !fighter.body.on_ground || speed <= LOUD_SPEED => 0.0,
        _ if fighter.body.sliding || speed > SPRINT_SPEED => SPRINT_LOUDNESS,
        _ => 1.0,
    }
}

/// Less than half a magazine left.
fn low(my: &Fighter) -> bool {
    my.gun()
        .is_some_and(|w| w.ammo < w.gun.stats().magazine / 2)
}
