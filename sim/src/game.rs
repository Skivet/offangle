//! One tick of the whole game: everyone's movement, shots, portals, grenades,
//! hits and deaths.

use crate::arena::{Level, Map, Spawn};
use crate::body::{self, HEALTH, Part, Pose};
use crate::dealt::Dealt;
use crate::duel::{Blow, Fallen, Held, LAST_SHOTS_SECONDS};
use crate::grenade::{self, Gap, Grenade, Kind, Smoke};
use crate::gun::Gun;
use crate::loose::Loose;
use crate::mark::{MARK_SECONDS, Mark};
use crate::mates;
use crate::movement::{self, STAND_EYE, STAND_HEIGHT, State};
use crate::nav::Nav;
use crate::past::{MAX_REWIND, Past};
use crate::portal::{self, Leg, Pair, Space, Wood};
use crate::random;
use crate::rifle::{Aim, Weapon};
use crate::rounds::{Bomb, Phase, Rounds};
use crate::sensor::Sensor;
use crate::shop::{self, Item};
use crate::target::Target;
use crate::{TICK, Tuning, World};
use glam::{Vec2, Vec3, vec2};
use serde::{Deserialize, Serialize};

/// The most a single tick of input may contain.
pub const MAX_PRESSES: usize = 16;
pub const MAX_AIMS: usize = 48;
/// More than there are, so new ones don't change the rules.
const MAX_SKINS: u8 = 64;
/// Each end of the gun's pair recharges this long after it connected.
pub const PORTAL_RECHARGE: f64 = 10.0;
/// Points for a kill with a blast.
const BLAST_REWARD: u32 = 300;
/// Blasts destroy portals up to this far away.
const PORTAL_BLAST_RADIUS: f32 = 170.0;
/// Where fighters are who are hidden.
const NOWHERE: Vec3 = Vec3::new(0.0, -20_000.0, 0.0);
pub(crate) const MAX_RANGE: f32 = 8192.0;
pub const RESPAWN_SECONDS: f64 = 2.0;
/// New arrivals can't be hurt for this long, or until they fire.
const PROTECTED_SECONDS: f64 = 1.5;

/// The fighter controlled by the person at the keyboard.
pub const YOU: usize = 0;

/// Seconds before something just taken in hand can be used.
pub(crate) const DRAW_SECONDS: f64 = 0.3;
const PORTAL_SECONDS: f64 = 0.3;

/// What a fighter is holding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    /// The big gun, if there is one.
    #[default]
    Main,
    Pistol,
    PortalGun,
    Grenade(Kind),
    Knife,
    /// Only for whoever carries it.
    Bomb,
}

impl Slot {
    /// The order in which scrolling goes through them.
    pub const ORDER: [Self; 10] = [
        Self::Main,
        Self::Pistol,
        Self::Knife,
        Self::PortalGun,
        Self::Grenade(Kind::Smoke),
        Self::Grenade(Kind::Flash),
        Self::Grenade(Kind::Blast),
        Self::Grenade(Kind::Portal),
        Self::Grenade(Kind::Sensor),
        Self::Bomb,
    ];
}

/// The two ways to use a knife. Both hurt far more from behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cut {
    /// Quick, for 3 hits or 2 from behind.
    Slash,
    /// Slow, for 2 hits or 1 from behind.
    Stab,
}

impl Cut {
    /// Seconds until the next one, reach, damage, and damage from behind.
    fn stats(self) -> (f64, f32, f32, f32) {
        match self {
            Cut::Slash => (0.45, 66.0, 40.0, 90.0),
            Cut::Stab => (1.0, 58.0, 65.0, 180.0),
        }
    }
}

/// The last swing of someone's knife.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Swing {
    pub cut: Cut,
    pub hit: Option<Hit>,
    /// It scraped along a wall instead.
    pub wall: bool,
}

/// Something done at one instant, unlike holding the trigger.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Act {
    Switch(Slot),
    /// Shoots the first or second portal of the pair.
    Portal(usize),
    /// Throws the grenade or bomb in hand; the strength is from 0 to 1.
    Throw(f32),
    /// Throws the gun in hand to a teammate, or drops the bomb when there is no
    /// gun in hand.
    Drop,
    /// Throws the bomb, whatever is in hand.
    ThrowBomb,
    /// Takes the gun on the ground that they look at.
    Take,
    /// Uses the knife in hand.
    Swing(Cut),
    /// Tells the bots of the team which site to go to.
    Call(usize),
    /// Asks a server for a place in the other team, or to stay in this one.
    ChangeTeam(bool),
    /// Points out a spot or an enemy to the team.
    Mark,
    /// Tells a server which skin the others should see on this person's guns.
    Skin(u8),
    /// Buys something, or gives it back. Where nothing costs points, picks the
    /// main gun.
    Shop(Item),
    /// Asks everyone on a server for another map, or to start this one again.
    Propose(Option<Map>),
    /// Votes for one of the options on a server.
    Vote(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Press {
    /// Seconds from the start of the tick.
    pub at: f32,
    pub aim: Aim,
    pub act: Act,
}

/// When the trigger was down during a tick, in seconds from its start.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trigger {
    pub from: f32,
    /// Infinite while still held.
    pub until: f32,
    /// The aim at the instant of the click, if it was clicked this tick.
    pub click_aim: Option<Aim>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Input {
    pub movement: movement::Input,
    pub trigger: Option<Trigger>,
    pub reload: bool,
    /// Holding the key that plants and defuses.
    pub using: bool,
    /// Leaves guns on the ground that you walk over.
    pub no_pickup: bool,
    /// Doesn't take a gun in hand that you walked over.
    pub no_equip: bool,
    /// Oldest first.
    pub presses: Vec<Press>,
    /// `(seconds from the start of the tick, aim)`, oldest first.
    pub aims: Vec<(f32, Aim)>,
    /// The moment of the game, at the start of the tick, in which this player
    /// sees everyone else. `None` is the present.
    pub sees: Option<f64>,
    /// Shots of this tick were on the player's screen. If they turn out to be
    /// dead already, everyone hears them all the same.
    pub shown: bool,
    /// How long ago the player really did all this, in seconds. Only the
    /// server knows.
    #[serde(skip)]
    pub lead: f32,
}

impl Input {
    /// Makes input from strangers safe to use, without changing honest input.
    pub fn is_sane(&self) -> bool {
        let m = &self.movement;
        let time = |t: f32| (0.0..=TICK * 1.01).contains(&t);
        let aim = |a: &Aim| a.yaw.abs() < 1e4 && a.pitch.abs() <= 1.6;
        let press = |p: &Press| {
            let act = match p.act {
                Act::Portal(end) | Act::Call(end) => end < 2,
                Act::Throw(strength) => (0.0..=1.0).contains(&strength),
                Act::Skin(skin) => skin < MAX_SKINS,
                Act::Switch(_)
                | Act::Drop
                | Act::ThrowBomb
                | Act::Take
                | Act::Swing(_)
                | Act::ChangeTeam(_)
                | Act::Mark
                | Act::Shop(_)
                | Act::Propose(_)
                | Act::Vote(_) => true,
            };
            time(p.at) && aim(&p.aim) && act
        };
        let trigger =
            |t: &Trigger| time(t.from) && t.until >= t.from && t.click_aim.as_ref().is_none_or(aim);
        m.forward.abs() <= 1.0
            && m.side.abs() <= 1.0
            && m.yaw.abs() < 1e4
            && m.pitch.abs() <= 1.6
            && self.trigger.as_ref().is_none_or(trigger)
            && self.presses.len() <= MAX_PRESSES
            && self.presses.iter().all(press)
            && self.aims.len() <= MAX_AIMS
            && self
                .aims
                .iter()
                .all(|(t, a)| *t >= 0.0 && *t < 1.0 && aim(a))
            && self.sees.is_none_or(f64::is_finite)
    }

    fn aim_at(&self, time: f32) -> Option<Aim> {
        let sample = self
            .aims
            .iter()
            .find(|(t, _)| *t >= time)
            .or(self.aims.last());
        sample.map(|(_, aim)| *aim)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Victim {
    Target(usize),
    Fighter(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub victim: Victim,
    pub part: Part,
    pub damage: f32,
    pub killed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub shooter: usize,
    /// Counts up from zero for each shooter.
    pub number: u32,
    pub gun: Gun,
    /// Which bullet of the shot this is; most guns fire only one. A bullet that
    /// goes through someone counts as another one from there on.
    pub pellet: u8,
    pub aim: Aim,
    /// The way the bullet went, with one piece more than portals passed.
    pub legs: Vec<Leg>,
    /// The wall that was hit; zero for a body or a miss.
    pub normal: Vec3,
    pub hit: Option<Hit>,
}

/// Where fighter `i` ends up when fighters `YOU` and `who` trade places.
pub fn swapped(i: usize, who: usize) -> usize {
    match i {
        _ if i == who => YOU,
        YOU => who,
        _ => i,
    }
}

impl Shot {
    /// Whether this is the rest of a bullet, behind someone it went through.
    pub fn goes_on(&self) -> bool {
        self.pellet > 0 && self.gun.stats().pellets == 1
    }

    pub fn seen_by(&self, who: usize) -> Self {
        let mut shot = self.clone();
        shot.shooter = swapped(shot.shooter, who);
        if let Some(Hit {
            victim: Victim::Fighter(i),
            ..
        }) = &mut shot.hit
        {
            *i = swapped(*i, who);
        }
        shot
    }

    pub fn from(&self) -> Vec3 {
        self.legs[0].from
    }

    pub fn to(&self) -> Vec3 {
        self.legs[self.legs.len() - 1].to
    }
}

/// The last time someone was hurt, and by whom.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Hurt {
    pub by: usize,
    pub at: f64,
    pub from: Vec3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fighter {
    /// Nobody is on your side without a team.
    pub team: Option<usize>,
    pub body: State,
    pub aim: Aim,
    pub main: Option<Weapon>,
    pub pistol: Weapon,
    pub portal_gun: bool,
    /// The guns wanted where they are free.
    pub pick: Gun,
    pub pick_sidearm: Gun,
    pub points: u32,
    /// Bought before this round, and the gun that was there before.
    pub bought: Vec<Item>,
    pub kept: Option<Gun>,
    /// Shots since the game started.
    pub shots_fired: u32,
    seed: u64,
    pub health: f32,
    pub kills: u32,
    pub deaths: u32,
    pub last_hurt: Option<Hurt>,
    pub last_shot_at: f64,
    pub respawn_at: f64,
    /// How often this fighter was placed somewhere new.
    pub arrivals: u32,
    pub(crate) arrived_at: f64,
    pub slot: Slot,
    /// How many of each kind of grenade are left.
    pub grenades: [u8; 5],
    /// When the portal gun can open its first and second portal again.
    pub portal_charged_at: [f64; 2],
    pub portal_shots: u32,
    /// Where the last portal shot went, and whether a portal opened.
    pub portal_shot: Option<(usize, Vec3, bool)>,
    pub swings: u32,
    pub swing: Option<Swing>,
    /// Sight comes back at this time; `blind_since` tells how bad it was.
    pub blind_until: f64,
    pub blind_since: f64,
    /// Seconds spent planting or defusing without a break.
    pub work: f32,
    /// Online: out of sight, so the server doesn't say where they are.
    pub hidden: bool,
    pub(crate) protected_until: f64,
    pub(crate) ready_at: f64,
    portal_ready_at: f64,
    knife_ready_at: f64,
    /// Your last shot would have hit, but you had lost this many seconds
    /// before it. Negative if it was in time but took too long to arrive.
    pub late_by: Option<f32>,
    /// Damage done to others in this life. See `Game::knows_damage`.
    pub dealt: Vec<Dealt>,
    /// See `Input`.
    pub no_pickup: bool,
    pub no_equip: bool,
    #[serde(skip)]
    pub(crate) fallen: Option<Fallen>,
}

impl Fighter {
    fn new(seed: u64) -> Self {
        Self {
            team: None,
            work: 0.0,
            body: State::at(Vec3::ZERO),
            aim: Aim::default(),
            main: None,
            pistol: Weapon::new(Gun::Pistol),
            portal_gun: false,
            pick: Gun::default(),
            pick_sidearm: Gun::Pistol,
            points: 0,
            bought: Vec::new(),
            kept: None,
            shots_fired: 0,
            seed,
            health: HEALTH,
            kills: 0,
            deaths: 0,
            last_hurt: None,
            last_shot_at: f64::NEG_INFINITY,
            respawn_at: 0.0,
            arrivals: 0,
            arrived_at: 0.0,
            slot: Slot::Main,
            grenades: [0; 5],
            portal_charged_at: [0.0; 2],
            portal_shots: 0,
            portal_shot: None,
            swings: 0,
            swing: None,
            blind_until: 0.0,
            blind_since: 0.0,
            hidden: false,
            protected_until: 0.0,
            ready_at: 0.0,
            portal_ready_at: 0.0,
            knife_ready_at: 0.0,
            late_by: None,
            dealt: Vec::new(),
            no_pickup: false,
            no_equip: false,
            fallen: None,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.health > 0.0
    }

    /// The gun in hand.
    pub fn gun(&self) -> Option<&Weapon> {
        match self.slot {
            Slot::Main => self.main.as_ref(),
            Slot::Pistol => Some(&self.pistol),
            _ => None,
        }
    }

    pub(crate) fn gun_mut(&mut self) -> Option<&mut Weapon> {
        match self.slot {
            Slot::Main => self.main.as_mut(),
            Slot::Pistol => Some(&mut self.pistol),
            _ => None,
        }
    }

    /// The gun that can still fire: the one in hand, or what the dead held for
    /// shots that were on their screen.
    fn firing(&self, input: &Input) -> Option<&Weapon> {
        match &self.fallen {
            _ if self.is_alive() => self.gun(),
            Some(fallen) if input.shown => fallen.gun.as_ref(),
            _ => None,
        }
    }

    fn firing_mut(&mut self) -> Option<&mut Weapon> {
        if self.is_alive() {
            return self.gun_mut();
        }
        self.fallen.as_mut()?.gun.as_mut()
    }

    /// How far bullets currently land from the aim, in degrees right and up.
    pub fn punch(&self) -> Vec2 {
        self.gun().map_or(Vec2::ZERO, |gun| gun.punch)
    }

    /// Whether there is anything in this slot.
    pub(crate) fn carries(&self, slot: Slot) -> bool {
        match slot {
            Slot::Main => self.main.is_some(),
            Slot::Pistol | Slot::Knife => true,
            Slot::PortalGun => self.portal_gun,
            Slot::Grenade(kind) => self.grenades[kind as usize] > 0,
            Slot::Bomb => false,
        }
    }

    /// Takes something else in hand once the bomb is gone.
    pub(crate) fn let_go_of_bomb(&mut self) {
        if self.slot == Slot::Bomb {
            // The dead have an empty hand.
            self.slot = if self.is_alive() {
                self.best_slot()
            } else {
                Slot::Main
            };
        }
    }

    /// Running speed with what is in hand, as a share of the speed with the
    /// rifle. Like in Counter-Strike: 250 with a knife, 215 with a rifle.
    fn pace(&self) -> f32 {
        match self.slot {
            Slot::Main | Slot::Pistol => self.gun().map_or(1.0, |w| w.gun.stats().pace),
            Slot::PortalGun => 220.0 / 215.0,
            Slot::Grenade(_) => 245.0 / 215.0,
            Slot::Knife | Slot::Bomb => 250.0 / 215.0,
        }
    }

    /// Removes what an enemy may not know: health, ammo and grenades, and with
    /// `hidden` everything but the score and whether they live.
    pub fn conceal(&mut self, hidden: bool) {
        let health = if self.is_alive() { HEALTH } else { 0.0 };
        let last_hurt = self.last_hurt.map(|hurt| Hurt {
            from: Vec3::ZERO,
            ..hurt
        });
        let known = self.clone();
        *self = Self {
            team: known.team,
            health,
            last_hurt,
            kills: known.kills,
            deaths: known.deaths,
            respawn_at: known.respawn_at,
            arrivals: known.arrivals,
            hidden,
            ..Self::new(0)
        };
        if hidden {
            self.body.pos = NOWHERE;
        } else {
            self.body = known.body;
            self.aim = known.aim;
            self.slot = known.slot;
            // Reloading can be heard.
            let unloaded = |known: Weapon| {
                let mut gun = Weapon::new(known.gun);
                gun.reload_left = known.reload_left;
                gun
            };
            self.main = known.main.map(unloaded);
            self.pistol = unloaded(known.pistol);
            self.portal_gun = known.portal_gun && known.slot == Slot::PortalGun;
            self.last_shot_at = known.last_shot_at;
            self.portal_shots = known.portal_shots;
            self.portal_shot = known.portal_shot;
            self.swings = known.swings;
            self.swing = known.swing.map(|swing| Swing { hit: None, ..swing });
            self.work = known.work;
            self.protected_until = known.protected_until;
        }
    }

    /// Seconds until the portal gun can open this end again.
    pub fn portal_wait(&self, end: usize, time: f64) -> f64 {
        (self.portal_charged_at[end] - time).max(0.0)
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub time: f64,
    /// When the match is over; practice never ends.
    pub ends_at: Option<f64>,
    pub fighters: Vec<Fighter>,
    pub targets: Vec<Target>,
    /// Everyone's portals in the order of the fighters: first the pairs of all
    /// portal guns, then those of all grenades.
    pub portals: Vec<Pair>,
    /// Portals hit by a blast, as owner and end. They close as soon as nobody
    /// stands in them.
    pub doomed: Vec<(usize, usize)>,
    /// How long portal guns recharge, in seconds.
    pub portal_recharge: f64,
    pub flying: Vec<Grenade>,
    pub smokes: Vec<Smoke>,
    pub gaps: Vec<Gap>,
    /// Sensors in place, the oldest first.
    pub sensors: Vec<Sensor>,
    /// Flashes and blasts that went off in the last second.
    pub bangs: Vec<Bang>,
    /// Grenades given to each fighter per life.
    pub loadout: [u8; 5],
    /// Practice: grenades never run out.
    pub endless: bool,
    /// Only in bomb rounds.
    pub rounds: Option<Rounds>,
    pub(crate) next_id: u32,
    /// Guns on the ground, the oldest first.
    pub loose: Vec<Loose>,
    /// The latest of each person; only their team knows about them.
    pub marks: Vec<Mark>,
    /// Kills that wait for an earlier shot of the victim. Players never hear
    /// of them.
    #[serde(skip)]
    pub(crate) held: Vec<Held>,
    /// Those that became certain in this tick, with who shot.
    #[serde(skip)]
    pub landed: Vec<(usize, Hit)>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Bang {
    pub id: u32,
    pub kind: Kind,
    pub pos: Vec3,
    pub at: f64,
    /// False if a portal didn't fit after all.
    pub worked: bool,
}

impl Game {
    /// One person and the level's practice dummies.
    pub fn practice(level: &Level) -> Self {
        Self {
            endless: true,
            portal_recharge: 0.0,
            ..Self::new(level, 1, None, true)
        }
    }

    /// Everyone against everyone. Fighter 0 is the person playing.
    pub fn deathmatch(level: &Level, fighters: usize, seconds: f64) -> Self {
        Self::new(level, fighters, Some(seconds), false)
    }

    /// Two teams on a level with bomb sites. The first team is yours.
    /// In a `competitive` match, everything but the pistol costs points.
    pub fn bomb_rounds(level: &Level, team_size: usize, first_to: u32, competitive: bool) -> Self {
        let mut game = Self::new(level, team_size * 2, None, true);
        for (i, fighter) in game.fighters.iter_mut().enumerate() {
            fighter.team = Some(i / team_size);
        }
        game.rounds = Some(Rounds::new(first_to, competitive));
        if let Some(objective) = &level.objective {
            let start = objective.sites[0].plant;
            let reach = || Nav::build(level).reachable(start);
            objective.reach.get_or_init(reach);
        }
        game.update_rounds(level);
        game
    }

    fn new(level: &Level, fighters: usize, ends_at: Option<f64>, rounds: bool) -> Self {
        let mut game = Self {
            time: 0.0,
            ends_at,
            fighters: (0..fighters as u64).map(Fighter::new).collect(),
            targets: level.targets.clone(),
            portals: vec![[None; 2]; fighters * 2],
            doomed: Vec::new(),
            portal_recharge: PORTAL_RECHARGE,
            flying: Vec::new(),
            smokes: Vec::new(),
            gaps: Vec::new(),
            sensors: Vec::new(),
            bangs: Vec::new(),
            // Sensors are for defenders, who get theirs when a round starts.
            loadout: [2, 1, 1, grenade::PORTAL_THROWS, rounds as u8],
            endless: false,
            rounds: None,
            next_id: 0,
            loose: Vec::new(),
            marks: Vec::new(),
            held: Vec::new(),
            landed: Vec::new(),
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

    /// The heads `who` can stand on: those of teammates who keep still, and of
    /// practice dummies that do.
    pub fn heads_for(&self, who: usize) -> Vec<Vec3> {
        let team = self.fighters[who].team;
        let mates = self.fighters.iter().enumerate();
        let mates = mates.filter(|(i, f)| *i != who && team.is_some() && f.team == team);
        let mates = mates.filter(|(_, f)| f.is_alive() && !f.hidden);
        let dummies = self.targets.iter().filter(|t| t.is_up() && t.is_still());
        mates
            .filter_map(|(_, f)| f.body.shoulders())
            .chain(dummies.map(|t| t.pos(self.time) + Vec3::Y * STAND_HEIGHT))
            .collect()
    }

    /// Whether a teammate stands on `who`.
    pub fn carries_someone(&self, who: usize) -> bool {
        let Some(head) = self.fighters[who].body.shoulders() else {
            return false;
        };
        self.fighters.iter().enumerate().any(|(i, f)| {
            let away = f.body.pos - head;
            let over = away.x.abs().max(away.z.abs()) < 32.0 && away.y.abs() < 8.0;
            i != who && f.is_alive() && f.body.on_head && over && !self.are_enemies(who, i)
        })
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

    /// What a player's own machine does instead of `end_tick`: whatever
    /// depends on others waits for the server.
    pub fn settle(&mut self) {
        for fighter in &mut self.fighters {
            fighter.body.turn = Aim::default();
        }
        self.flying.retain(|g| {
            !g.is_done() || matches!(g.kind, Kind::Smoke | Kind::Portal | Kind::Sensor)
        });
    }

    /// The same game with `who` as fighter 0 and in team 0, as every player
    /// sees it on their own screen.
    pub fn seen_by(&self, who: usize) -> Self {
        let mut game = self.clone();
        let swap = |i: &mut usize| *i = swapped(*i, who);
        game.fighters.swap(YOU, who);
        let count = game.fighters.len();
        game.portals.swap(YOU, who);
        game.portals.swap(count + YOU, count + who);
        for (pair, _) in &mut game.doomed {
            *pair = *pair / count * count + swapped(*pair % count, who);
        }
        game.flying.iter_mut().for_each(|g| swap(&mut g.owner));
        game.loose.iter_mut().for_each(|l| swap(&mut l.by));
        game.sensors.iter_mut().for_each(|s| swap(&mut s.owner));
        for mark in &mut game.marks {
            swap(&mut mark.by);
            mark.enemy.iter_mut().for_each(swap);
        }
        for fighter in &mut game.fighters {
            if let Some(hurt) = &mut fighter.last_hurt {
                swap(&mut hurt.by);
            }
            fighter.dealt.iter_mut().for_each(|d| swap(&mut d.to));
            if let Some(Swing {
                hit:
                    Some(Hit {
                        victim: Victim::Fighter(i),
                        ..
                    }),
                ..
            }) = &mut fighter.swing
            {
                swap(i);
            }
        }
        let other_team = self.fighters[who].team == Some(1);
        if other_team {
            for team in game.fighters.iter_mut().filter_map(|f| f.team.as_mut()) {
                *team = 1 - *team;
            }
        }
        if let Some(rounds) = &mut game.rounds {
            match &mut rounds.bomb {
                Bomb::Carried(by) | Bomb::Dropped { by, .. } => swap(by),
                _ => {}
            }
            if other_team {
                rounds.wins.reverse();
                rounds.attackers = 1 - rounds.attackers;
                if let Some((winner, _)) = &mut rounds.result {
                    *winner = 1 - *winner;
                }
            }
        }
        game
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
        self.close_doomed(&level.world);
        self.update_sensors(&level.world);
        self.smokes.retain(|s| !s.is_over(time));
        self.gaps.retain(|g| time < g.until);
        self.bangs.retain(|b| time < b.at + 1.0);
        self.marks.retain(|m| time < m.at + MARK_SECONDS);

        self.pick_up(&level.world);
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

    /// Marks every portal a blast reaches, whoever it belongs to.
    fn doom_portals(&mut self, world: &World, blast: Vec3) {
        for (owner, pair) in self.portals.iter().enumerate() {
            for (end, portal) in pair.iter().enumerate() {
                let Some(portal) = portal else { continue };
                let (x, y) = (portal::HALF_WIDTH * 0.8, portal::HALF_HEIGHT * 0.8);
                let spots = [(0.0, 0.0), (x, 0.0), (-x, 0.0), (0.0, y), (0.0, -y)];
                let reached = spots
                    .iter()
                    .any(|(x, y)| world.is_clear(blast, portal.unfold(Vec3::new(*x, *y, 4.0))));
                let near = portal.center.distance(blast) < PORTAL_BLAST_RADIUS;
                if near && reached && !self.doomed.contains(&(owner, end)) {
                    self.doomed.push((owner, end));
                }
            }
        }
    }

    fn close_doomed(&mut self, world: &World) {
        for (owner, end) in std::mem::take(&mut self.doomed) {
            let Some(portal) = self.portals[owner][end].take() else {
                continue;
            };
            if !self.nobody_is_stuck(world) {
                self.portals[owner][end] = Some(portal);
                self.doomed.push((owner, end));
                continue;
            }
            self.next_id += 1;
            self.bangs.push(Bang {
                id: self.next_id,
                kind: Kind::Portal,
                pos: portal.center,
                at: self.time,
                worked: false,
            });
        }
    }

    /// Whether everyone fits where they are, given the open portals.
    fn nobody_is_stuck(&self, world: &World) -> bool {
        let space = self.space(world);
        let mut living = self.fighters.iter().filter(|f| f.is_alive());
        living.all(|f| space.is_free(f.body.pos, f.body.hull()))
    }

    fn go_off(&mut self, world: &World, grenade: Grenade) {
        let Grenade {
            kind,
            owner,
            pos,
            id,
            ..
        } = grenade;
        if kind == Kind::Sensor {
            self.place_sensor(grenade);
            return;
        }
        if kind == Kind::Portal {
            let pair = grenade::portal_pair(&self.portals, owner);
            let end = grenade::portal_end(&self.portals, pair);
            let worked = grenade
                .stuck
                .is_some_and(|into| open_portal(world, self, pair, end, pos, into));
            let thrower = &mut self.fighters[owner];
            if !worked && thrower.is_alive() {
                // Half a pair is no use, so it can be thrown again.
                let left = &mut thrower.grenades[Kind::Portal as usize];
                *left = if self.endless && *left == grenade::PORTAL_THROWS {
                    1
                } else {
                    (*left + 1).min(grenade::PORTAL_THROWS)
                };
            }
            self.bangs.push(Bang {
                id,
                kind,
                pos,
                at: self.time,
                worked,
            });
            return;
        }
        // Off the floor, so the floor itself doesn't block it.
        let pos = pos + Vec3::Y * 4.0;
        if kind == Kind::Smoke {
            let smoke = Smoke::new(world, &self.portals, id, self.time, pos);
            self.smokes.push(smoke);
            return;
        }
        self.bangs.push(Bang {
            id,
            kind,
            pos,
            at: self.time,
            worked: true,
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
                    let share = if self.are_mates(owner, i) {
                        mates::BLAST_SHARE
                    } else {
                        1.0
                    };
                    let damage = grenade::blast_damage(distance) * share;
                    if damage > 0.0 {
                        hurt(self, owner, i, damage, pos, self.time, BLAST_REWARD);
                    }
                }
            }
        }
        if kind == Kind::Blast {
            let until = self.time + grenade::GAP_SECONDS;
            self.gaps.push(Gap { center: pos, until });
            self.doom_portals(world, pos);
            self.blast_sensors(world, pos, PORTAL_BLAST_RADIUS);
            self.blast_loose(world, pos);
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
        self.held.retain(|h| h.blow.by != who && h.blow.who != who);
        let fighter = &mut self.fighters[who];
        fighter.body = State::at(spawn.pos);
        fighter.aim = Aim {
            yaw: spawn.yaw,
            pitch: 0.0,
        };
        fighter.arrivals = fighter.arrivals.wrapping_add(1);
        fighter.work = 0.0;
        fighter.main = Some(Weapon::new(fighter.pick));
        fighter.pistol = Weapon::new(fighter.pick_sidearm);
        fighter.portal_gun = true;
        fighter.bought.clear();
        fighter.kept = None;
        fighter.health = HEALTH;
        fighter.last_hurt = None;
        fighter.late_by = None;
        fighter.dealt.clear();
        fighter.fallen = None;
        fighter.slot = Slot::Main;
        fighter.grenades = self.loadout;
        fighter.portal_charged_at = [0.0; 2];
        fighter.arrived_at = self.time;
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
        .is_some_and(|r| r.phase == Phase::Freeze && game.time < r.phase_ends);
    let mut inputs = inputs.to_vec();
    for (who, (input, fighter)) in inputs.iter_mut().zip(&game.fighters).enumerate() {
        // Both hands are on the bomb, not on a gun.
        let planting = game.is_planting(who);
        if planting {
            input.reload = false;
            input
                .presses
                .retain(|p| !matches!(p.act, Act::Drop | Act::ThrowBomb | Act::Take));
        }
        if frozen || fighter.work > 0.0 {
            input.movement = movement::Input {
                yaw: input.movement.yaw,
                pitch: input.movement.pitch,
                duck: input.movement.duck,
                aim: input.movement.aim,
                ..Default::default()
            };
            input.trigger = None;
            input.presses.retain(|p| {
                matches!(
                    p.act,
                    Act::Switch(_)
                        | Act::Call(_)
                        | Act::ChangeTeam(_)
                        | Act::Mark
                        | Act::Shop(_)
                        | Act::Drop
                        | Act::ThrowBomb
                        | Act::Take
                )
            });
        }
        let gun = fighter.gun();
        input.movement.aim &= gun.is_some_and(|w| w.reload_left == 0.0) && !planting;
        // Shooting comes first, without any delay.
        input.movement.sprint &= input.trigger.is_none();
        input.movement.pace = fighter.pace();
        let stats = gun.unwrap_or(&fighter.pistol).gun.stats();
        (input.movement.raise, input.movement.sights_pace) = (stats.raise, stats.sights_pace);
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
    step_with(level, tuning, game, inputs, &Past::default(), dt)
}

/// Like `step`, for players who see each other in the past.
pub fn step_with(
    level: &Level,
    tuning: &Tuning,
    game: &Game,
    inputs: &[Input],
    past: &Past,
    dt: f32,
) -> (Game, Vec<Shot>) {
    let world = &level.world;
    let inputs = &allowed(game, inputs)[..];
    let mut next = game.clone();
    let mut shots = Vec::new();
    let mut advanced = vec![0.0f32; game.fighters.len()];
    let mut swung = vec![0; game.fighters.len()];
    next.landed.clear();

    for (fighter, input) in next.fighters.iter_mut().zip(inputs) {
        let clicked = input.trigger.is_none_or(|t| t.click_aim.is_some());
        if let Some(gun) = fighter.firing_mut().filter(|_| clicked) {
            gun.spent = false;
        }
        (fighter.no_pickup, fighter.no_equip) = (input.no_pickup, input.no_equip);
    }

    // Fire in the order the shots happen, so whoever shoots first wins. Knives
    // are as fast as guns, and kills that waited come in between.
    loop {
        let shot = next_shot(&next, inputs, &advanced, dt);
        let swing = next_swing(&next, inputs, &swung, dt);
        let first = [shot.map(|s| s.0), swing.map(|s| s.0)];
        let first = first.into_iter().flatten().fold(dt, f32::min);
        if next
            .next_due()
            .is_some_and(|due| due <= game.time + first as f64)
        {
            next.settle_next();
            continue;
        }
        if let Some((at, who, index)) = swing.filter(|s| shot.is_none_or(|shot| s.0 <= shot.0)) {
            swung[who] = index + 1;
            let press = &inputs[who].presses[index];
            debug_assert_eq!(press.at, at);
            act(world, tuning, game, &mut next, inputs, past, who, press, dt);
            continue;
        }
        let Some((at, who)) = shot else { break };
        let sights = game.fighters[who].body.sights;
        let gun = next.fighters[who].firing_mut().expect("only guns shoot");
        gun.advance(tuning, sights, at - advanced[who]);
        advanced[who] = at;
        if gun.ammo == 0 {
            gun.start_reload();
            continue;
        }
        shots.extend(shoot(world, tuning, game, &mut next, inputs, past, who, at));
    }

    let space = game.space(world);
    for grenade in &mut next.flying {
        grenade.advance(space, dt);
    }
    for (i, fighter) in next.fighters.iter_mut().enumerate() {
        let sights = game.fighters[i].body.sights;
        let gone = |f: &Fallen| {
            let other = inputs[i].presses.iter();
            game.time > f.until || other.clone().any(|p| matches!(p.act, Act::Switch(_)))
        };
        if fighter.fallen.as_ref().is_some_and(gone) {
            fighter.fallen = None;
        }
        if let Some(gun) = fighter.fallen.as_mut().and_then(|f| f.gun.as_mut()) {
            gun.advance(tuning, sights, dt - advanced[i]);
        }
        let (slot, done) = (fighter.slot, advanced[i]);
        let elapsed = |held| if slot == held { dt - done } else { dt };
        if let Some(main) = &mut fighter.main {
            main.advance(tuning, sights, elapsed(Slot::Main));
        }
        let left = elapsed(Slot::Pistol);
        fighter.pistol.advance(tuning, sights, left);
        // After the shots, so pressing reload can't cancel one already fired.
        let alive = fighter.is_alive();
        if let Some(gun) = fighter.gun_mut().filter(|_| inputs[i].reload && alive) {
            gun.start_reload();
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
        if fighter.work > 0.0 && game.is_attacker(i) {
            // Whatever was in hand is put away, and has to be drawn again.
            if let Some(gun) = fighter.gun_mut() {
                gun.cancel_reload();
            }
            fighter.ready_at = game.time + dt as f64 + DRAW_SECONDS;
            fighter.portal_ready_at = fighter.portal_ready_at.max(fighter.ready_at);
        }
    }
    for who in 0..next.fighters.len() {
        let presses = inputs[who].presses.iter().skip(swung[who]);
        for press in presses.filter(|p| p.at < dt) {
            if next.fighters[who].is_alive() {
                act(world, tuning, game, &mut next, inputs, past, who, press, dt);
            }
        }
    }
    next.time += dt as f64;
    for loose in &mut next.loose {
        loose.advance(space, next.time, dt);
    }
    if let Some(rounds) = &mut next.rounds {
        rounds.bomb.advance(space, next.time, dt);
    }
    for target in &mut next.targets {
        target.update(next.time);
    }
    (next, shots)
}

fn next_shot(game: &Game, inputs: &[Input], advanced: &[f32], dt: f32) -> Option<(f32, usize)> {
    let ready = game.fighters.iter().enumerate();
    ready
        .filter_map(|(i, fighter)| {
            let trigger = inputs[i].trigger?;
            let gun = fighter.firing(&inputs[i])?;
            if gun.spent && !gun.gun.stats().automatic {
                return None;
            }
            let drawn = (fighter.ready_at - game.time) as f32;
            let at = trigger.from.max(advanced[i] + gun.wait()).max(drawn);
            let switched = inputs[i]
                .presses
                .iter()
                .find(|p| matches!(p.act, Act::Switch(_)));
            let end = switched.map_or(dt, |p| p.at.min(dt));
            let ready = at < end && at <= trigger.until;
            ready.then_some((at, i))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The next cut with a knife, and which press it is. Only those that come
/// before anything else a player does, such as taking the knife in hand.
fn next_swing(
    game: &Game,
    inputs: &[Input],
    swung: &[usize],
    dt: f32,
) -> Option<(f32, usize, usize)> {
    let alive = game.fighters.iter().enumerate();
    alive
        .filter(|(_, f)| f.is_alive() && f.slot == Slot::Knife)
        .filter_map(|(i, _)| {
            let press = inputs[i].presses.get(swung[i])?;
            let cuts = matches!(press.act, Act::Swing(_)) && press.at < dt;
            cuts.then_some((press.at, i, swung[i]))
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
    let heads = game.heads_for(who);
    movement::step_over(game.space(world), &heads, tuning, &fighter.body, &input, at)
}

/// Switches weapon, shoots a portal or throws a grenade.
#[allow(clippy::too_many_arguments)]
fn act(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    next: &mut Game,
    inputs: &[Input],
    past: &Past,
    who: usize,
    press: &Press,
    dt: f32,
) {
    let time = game.time + press.at as f64;
    let body = body_at(world, tuning, game, inputs, who, press.at);
    let aim = press.aim.turned(body.turn);
    match press.act {
        // Handled by whoever runs the bots, and by servers.
        Act::Call(_) | Act::ChangeTeam(_) | Act::Skin(_) | Act::Propose(_) | Act::Vote(_) => {}
        Act::Mark => next.mark(world, who, body.eye(), aim, time),
        Act::Shop(item) => next.shop(who, item),
        Act::Drop => {
            if !next.drop_held(world, who, &body, aim, time) {
                next.throw_bomb(world, who, &body, aim, 1.0, time);
            }
        }
        Act::ThrowBomb => next.throw_bomb(world, who, &body, aim, 1.0, time),
        Act::Take => {
            if let Some(index) = next.takeable(world, who, body.eye(), aim) {
                next.take(index, who, body.pos, time, true);
            }
        }
        Act::Switch(slot) => {
            let carried = next.carries(who, slot);
            let fighter = &mut next.fighters[who];
            if carried && fighter.slot != slot {
                if let Some(gun) = fighter.gun_mut() {
                    gun.cancel_reload();
                }
                fighter.slot = slot;
                fighter.ready_at = time + DRAW_SECONDS;
            }
        }
        Act::Swing(cut) => {
            let (pause, reach, front, back) = cut.stats();
            let fighter = &mut next.fighters[who];
            let ready = fighter.ready_at.max(fighter.knife_ready_at);
            if fighter.slot != Slot::Knife || time < ready {
                return;
            }
            fighter.knife_ready_at = time + pause;
            fighter.protected_until = 0.0;
            let mut bodies = everyone(world, tuning, game, next, inputs, past, who, press.at);
            bodies.retain(
                |(victim, _)| !matches!(victim, Victim::Fighter(i) if next.are_mates(who, *i)),
            );
            let space = game.space(world);
            // The blade is wide: straight ahead first, then to the sides.
            let cuts = [0.0, 8.0, -8.0, 16.0, -16.0].into_iter();
            let cuts = cuts.flat_map(|x| [0.0, -12.0, 12.0].map(|y| aim.offset(vec2(x, y))));
            let found = cuts.into_iter().find_map(|aim| {
                let mut reached = 0.0;
                for (n, leg) in space
                    .ray(body.eye(), aim.dir(), reach)
                    .legs
                    .iter()
                    .enumerate()
                {
                    let dir = (leg.to - leg.from).normalize_or(aim.dir());
                    let length = leg.from.distance(leg.to);
                    let near = bodies
                        .iter()
                        .filter(|(victim, _)| *victim != Victim::Fighter(who) || n > 0)
                        .filter_map(|(v, pose)| {
                            body::hit(*pose, leg.from, dir).map(|(d, part)| (d, part, *v, *pose))
                        })
                        .filter(|(d, ..)| *d < length && reached + *d < reach)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, part, victim, pose)) = near {
                        return Some((part, victim, pose, dir, leg.from));
                    }
                    reached += length;
                }
                None
            });
            let ahead = space.ray(body.eye(), aim.dir(), reach);
            let hit = found.map(|(part, victim, pose, dir, from)| {
                let facing = Aim {
                    yaw: pose.yaw,
                    pitch: 0.0,
                };
                let behind = facing.dir().dot(dir.with_y(0.0).normalize_or_zero()) > 0.5;
                let damage = if behind { back } else { front };
                let (damage, killed) = match victim {
                    _ if past.harmless => (0.0, false),
                    Victim::Target(i) => {
                        next.targets[i].hurt_by(damage, time);
                        (damage, !next.targets[i].is_up())
                    }
                    Victim::Fighter(i) => {
                        let blow = Blow {
                            by: who,
                            who: i,
                            hit: Hit {
                                victim,
                                part,
                                damage: 0.0,
                                killed: false,
                            },
                            damage,
                            from,
                            reward: shop::reward(Slot::Knife, None),
                            slot: Slot::Knife,
                            click: time - inputs[who].lead as f64,
                            at: time,
                        };
                        next.land(blow, inputs[i].lead)
                    }
                };
                Hit {
                    victim,
                    part,
                    damage,
                    killed,
                }
            });
            let fighter = &mut next.fighters[who];
            fighter.swings += 1;
            fighter.swing = Some(Swing {
                cut,
                hit,
                wall: ahead.normal != Vec3::ZERO,
            });
        }
        Act::Portal(end) => {
            if time < next.fighters[who].portal_ready_at || !next.fighters[who].portal_gun {
                return;
            }
            // Like everything else, the shot goes through portals on its way.
            let path = next.space(world).ray(body.eye(), aim.dir(), MAX_RANGE);
            let last = path.legs[path.legs.len() - 1];
            let before = next.portals[who];
            let opened = next.fighters[who].portal_wait(end, time) == 0.0
                && open_portal(world, next, who, end, last.from, path.dir);
            let charged_at = time + next.portal_recharge;
            let fighter = &mut next.fighters[who];
            // One end alone leads nowhere and can be moved freely. A new pair
            // costs both ends, moving one of them only that one.
            if opened && before[1 - end].is_some() {
                fighter.portal_charged_at[end] = charged_at;
                if before[end].is_none() {
                    fighter.portal_charged_at[1 - end] = charged_at;
                }
            }
            fighter.portal_ready_at = time + PORTAL_SECONDS;
            fighter.portal_shots += 1;
            fighter.portal_shot = Some((end, last.to, opened));
            fighter.protected_until = 0.0;
        }
        Act::Throw(strength) if next.fighters[who].slot == Slot::Bomb => {
            if time >= next.fighters[who].ready_at {
                next.throw_bomb(world, who, &body, aim, strength, time);
            }
        }
        Act::Throw(strength) => {
            let fighter = &mut next.fighters[who];
            let Slot::Grenade(kind) = fighter.slot else {
                return;
            };
            if time < fighter.ready_at || fighter.grenades[kind as usize] == 0 {
                return;
            }
            let left = &mut fighter.grenades[kind as usize];
            // The two halves belong together, so a new first one ends the old
            // pair, as soon as nobody stands in it.
            let new_pair = kind == Kind::Portal && left.is_multiple_of(grenade::PORTAL_THROWS);
            if !next.endless {
                *left -= 1;
            } else if kind == Kind::Portal {
                *left = if new_pair { 1 } else { grenade::PORTAL_THROWS };
            }
            if fighter.grenades[kind as usize] == 0 {
                fighter.slot = fighter.best_slot();
            }
            fighter.ready_at = time + DRAW_SECONDS * 1.5;
            fighter.protected_until = 0.0;
            if new_pair {
                let pair = grenade::portal_pair(&next.portals, who);
                for end in 0..2 {
                    if next.portals[pair][end].is_some() && !next.doomed.contains(&(pair, end)) {
                        next.doomed.push((pair, end));
                    }
                }
            }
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
    from: Vec3,
    dir: Vec3,
) -> bool {
    let others = game.portals.iter().enumerate().flat_map(|(owner, pair)| {
        let other = pair.iter().enumerate();
        other
            .filter(move |(i, _)| (owner, *i) != (who, end))
            .filter_map(|(_, p)| *p)
    });
    let Some(portal) = portal::place(world, from, dir, others) else {
        return false;
    };
    let before = game.portals[who][end].replace(portal);
    // Never close a hole with someone standing in it.
    let safe = game.nobody_is_stuck(world);
    if safe {
        // A new portal has nothing to do with a blast that hit the old one.
        game.doomed.retain(|doomed| *doomed != (who, end));
        // Guns lying there fall in.
        for loose in &mut game.loose {
            loose.resting &= loose.pos.distance(portal.center) > portal::HALF_HEIGHT * 1.5;
        }
        let now = game.time;
        if let Some(rounds) = &mut game.rounds {
            let radius = portal::HALF_HEIGHT * 1.5;
            rounds.bomb.wake(portal.center, radius, now);
        }
    } else {
        game.portals[who][end] = before;
    }
    safe
}

/// Everyone `who` could hit, where they are at this moment of the tick:
/// enemies, themselves, and sometimes teammates.
#[allow(clippy::too_many_arguments)]
fn everyone(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    next: &Game,
    inputs: &[Input],
    past: &Past,
    who: usize,
    at: f32,
) -> Vec<(Victim, Pose)> {
    let time = game.time + at as f64;
    let here = body_at(world, tuning, game, inputs, who, at).pos;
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
        .filter(|(i, f)| f.is_alive() && next.can_hurt(who, *i))
        .map(|(i, _)| {
            let sees = inputs[who].sees.filter(|_| i != who);
            let seen = sees.and_then(|sees| {
                let oldest = game.time - MAX_REWIND;
                past.at(i, sees.clamp(oldest, game.time) + at as f64)
            });
            if let Some(seen) = seen {
                return (Victim::Fighter(i), seen.pose());
            }
            let body = body_at(world, tuning, game, inputs, i, at);
            let aim = inputs[i]
                .aim_at(at)
                .map_or(game.fighters[i].aim, |a| a.turned(body.turn));
            (Victim::Fighter(i), pose(&body, aim))
        })
        // Whoever stands inside a teammate shoots past them.
        .filter(|(victim, pose)| {
            let mate = matches!(victim, Victim::Fighter(i) if next.are_mates(who, *i));
            !(mate && mates::touching(here, pose.feet))
        });
    targets.chain(fighters).collect()
}

#[allow(clippy::too_many_arguments)]
fn shoot(
    world: &World,
    tuning: &Tuning,
    game: &Game,
    next: &mut Game,
    inputs: &[Input],
    past: &Past,
    who: usize,
    at: f32,
) -> Vec<Shot> {
    let time = game.time + at as f64;
    let body = body_at(world, tuning, game, inputs, who, at);
    let aim = inputs[who]
        .trigger
        .filter(|t| t.from == at)
        .and_then(|t| t.click_aim)
        .or(inputs[who].aim_at(at))
        .map_or(next.fighters[who].aim, |aim| aim.turned(body.turn));

    let click = time - inputs[who].lead as f64;
    let late = !next.fighters[who].is_alive() || next.lost_before(who, click).is_some();
    let shooter = &mut next.fighters[who];
    let number = shooter.shots_fired;
    let seed = shooter.seed;
    shooter.shots_fired += 1;
    let from = body.eye();
    let slot = shooter.slot;
    let weapon = shooter.firing_mut().expect("only guns shoot");
    let gun = weapon.gun;
    let dir = weapon.fire(tuning, &body, aim, seed, number);
    let fan = weapon.fan(dir, seed, number);
    shooter.last_shot_at = time;
    shooter.protected_until = 0.0;

    let bodies = everyone(world, tuning, game, next, inputs, past, who, at);
    let mut shots = Vec::with_capacity(fan.len());
    let push = gun.stats().damage;
    for dir in fan {
        let pierce = gun.stats().pierce;
        let (path, wood) = game.space(world).bullet(from, dir, MAX_RANGE, pierce);
        let path_end = path.legs.last().map(|l| l.to);
        let blow = Blow {
            by: who,
            who,
            hit: Hit {
                victim: Victim::Fighter(who),
                part: Part::Chest,
                damage: 0.0,
                killed: false,
            },
            damage: 0.0,
            from,
            reward: shop::reward(slot, Some(gun)),
            slot,
            click,
            at: time,
        };
        let harmless = past.harmless || late;
        let pieces = strike(
            next, inputs, &bodies, blow, harmless, gun, path.legs, &wood, dir,
        );
        for (legs, mut hit) in pieces {
            // Everyone hears it and sees where it went, but it hurts nobody.
            if late && hit.take().is_some() {
                next.note_late(who, click);
            }
            if !harmless {
                next.shoot_sensors(who, &legs);
                next.shoot_loose(&legs, push, time);
            }
            let stopped = legs.last().map(|l| l.to) != path_end;
            shots.push(Shot {
                shooter: who,
                number,
                gun,
                pellet: shots.len() as u8,
                aim,
                legs,
                normal: if stopped { Vec3::ZERO } else { path.normal },
                hit,
            });
        }
    }
    shots
}

/// Follows one bullet and hurts whoever is in its way: the first body, or all of
/// them if the gun is strong enough. Each piece of the way ends at a body or at
/// the end of the path.
#[allow(clippy::too_many_arguments)]
fn strike(
    next: &mut Game,
    inputs: &[Input],
    bodies: &[(Victim, Pose)],
    blow: Blow,
    harmless: bool,
    gun: Gun,
    path: Vec<Leg>,
    wood: &Wood,
    dir: Vec3,
) -> Vec<(Vec<Leg>, Option<Hit>)> {
    let (who, time) = (blow.by, blow.at);
    // Another bullet of the same shot may have been faster.
    let stands = |next: &Game, victim: Victim| match victim {
        Victim::Target(i) => next.targets[i].is_up(),
        Victim::Fighter(i) => next.fighters[i].is_alive(),
    };
    let mut pieces = Vec::new();
    let mut struck: Vec<Victim> = Vec::new();
    let mut kept = 1.0;
    let mut legs = Vec::new();
    let mut travelled = 0.0;
    let mut path = path.into_iter().enumerate();
    let mut next_leg = path.next();
    while let Some((passed, leg)) = next_leg {
        let length = leg.from.distance(leg.to);
        let dir = (leg.to - leg.from).normalize_or(dir);
        let nearest = bodies
            .iter()
            // A portal can lead a bullet back to its shooter.
            .filter(|(victim, _)| *victim != Victim::Fighter(who) || passed > 0)
            .filter(|(victim, _)| !struck.contains(victim) && stands(next, *victim))
            .filter_map(|(v, pose)| body::hit(*pose, leg.from, dir).map(|(d, part)| (d, part, *v)))
            .filter(|(d, ..)| *d < length)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((distance, part, victim)) = nearest else {
            legs.push(leg);
            travelled += length;
            next_leg = path.next();
            continue;
        };
        legs.push(Leg {
            from: leg.from,
            to: leg.from + dir * distance,
        });
        let head = if part == Part::Head {
            gun.stats().head
        } else {
            1.0
        };
        travelled += distance;
        let base = gun.damage_at(travelled) * wood.left_at(travelled) * head * kept;
        let (damage, killed) = match victim {
            _ if harmless => (0.0, false),
            Victim::Target(i) => {
                let damage = next.targets[i].hurt(part, base, time);
                (damage, !next.targets[i].is_up())
            }
            Victim::Fighter(i) => {
                let share = if next.are_mates(who, i) {
                    mates::BULLET_SHARE
                } else {
                    1.0
                };
                let blow = Blow {
                    who: i,
                    hit: Hit {
                        victim,
                        part,
                        ..blow.hit
                    },
                    damage: base * part.damage_scale() * share,
                    from: leg.from,
                    ..blow
                };
                next.land(blow, inputs[i].lead)
            }
        };
        let hit = Hit {
            victim,
            part,
            damage,
            killed,
        };
        pieces.push((std::mem::take(&mut legs), Some(hit)));
        kept *= gun.stats().through;
        if kept == 0.0 {
            return pieces;
        }
        struck.push(victim);
        let from = leg.from + dir * distance;
        next_leg = Some((passed, Leg { from, to: leg.to }));
    }
    pieces.push((legs, None));
    pieces
}

/// Returns the damage that was dealt and whether it killed.
pub(crate) fn hurt(
    game: &mut Game,
    by: usize,
    who: usize,
    damage: f32,
    from: Vec3,
    time: f64,
    reward: u32,
) -> (f32, bool) {
    let harmless = !game.can_hurt(by, who);
    let mate = game.are_mates(by, who);
    let no_respawn = game.fighters[who].team.is_some();
    let victim = &mut game.fighters[who];
    if harmless || victim.is_protected(time) {
        return (0.0, false);
    }
    let before = victim.health;
    victim.health = (victim.health - damage).max(0.0);
    victim.last_hurt = Some(Hurt { by, at: time, from });
    let lost = before - victim.health;
    game.count_damage(by, who, lost, time);
    let victim = &mut game.fighters[who];
    if victim.is_alive() {
        return (damage, false);
    }
    victim.deaths += 1;
    victim.fallen = Some(Fallen {
        gun: victim.gun().cloned(),
        click: None,
        until: time + LAST_SHOTS_SECONDS,
    });
    victim.respawn_at = if no_respawn {
        f64::INFINITY
    } else {
        time + RESPAWN_SECONDS
    };
    if mate {
        let killer = &mut game.fighters[by];
        killer.points = killer.points.saturating_sub(mates::KILL_COST);
    } else if by != who {
        game.fighters[by].kills += 1;
        if game.is_competitive() {
            game.fighters[by].earn(reward);
        }
    }
    game.drop_all(who, time);
    (damage, true)
}
