use crate::arena_mesh::ArenaMesh;
use crate::online::{Host, Online};
use crate::{METERS_PER_UNIT, from_meters, to_godot, to_meters};
use godot::classes::image::Format;
use godot::classes::input::MouseMode;
use godot::classes::notify::Node3DNotification;
use godot::classes::{
    Camera3D, INode3D, Image, InputEvent, InputEventMouseButton, InputEventMouseMotion,
};
use godot::global::MouseButton;
use godot::prelude::*;
use net::protocol::{About, Refusal};
use net::{DEFAULT_PORT, Mode, Settings, Status};
use sim::awareness::{HEAR_STEPS, RELOAD_LOUDNESS};
use sim::game::{Cut, Fighter, Hit, Slot, Victim, YOU};
use sim::grenade::{CELL, Kind, SMOKE_SECONDS, Smoke, cell_center};
use sim::gun::Gun;
use sim::loose::Thing;
use sim::mark::MARK_SECONDS;
use sim::portal::Portal;
use sim::rounds::{BOMB_SECONDS, Bomb, PLANT_SECONDS, Phase, Reason};
use sim::shop::Item;
use sim::{BotSkill, Client, Game, Keys, Map, Shot, State, Tuning, body, bot};
use std::time::{Duration, Instant};

/// The least time between two weapons while scrolling.
const FASTEST_CYCLE: Duration = Duration::from_millis(50);
/// After this long without moving, the wheel lies in a notch again.
const WHEEL_RESTS: Duration = Duration::from_millis(300);
/// Degrees turned per mouse count at sensitivity 1, as in Counter-Strike.
const DEGREES_PER_COUNT: f32 = 0.022;
/// How quickly the camera catches up after a stair, per second.
const STAIR_SMOOTHING: f32 = 18.0;
/// How quickly the view levels out after a portal turned it, per second.
const LEVEL_OUT: f32 = 9.0;
const SLOTS: [Slot; 10] = [
    Slot::Main,
    Slot::PortalGun,
    Slot::Grenade(Kind::Smoke),
    Slot::Grenade(Kind::Flash),
    Slot::Grenade(Kind::Blast),
    Slot::Grenade(Kind::Portal),
    Slot::Knife,
    Slot::Pistol,
    Slot::Grenade(Kind::Sensor),
    Slot::Bomb,
];
const NAMES: [&str; 12] = [
    "You", "Moss", "Pixel", "Juno", "Brick", "Otter", "Vex", "Nacho", "Fern", "Turbo", "Echo",
    "Waffle",
];

/// Feeds input to the simulation and shows the result.
#[derive(GodotClass)]
#[class(init, base = Node3D)]
struct Player {
    /// The same scale as Counter-Strike's `sensitivity`.
    #[export]
    #[init(val = 1.5)]
    sensitivity: f32,
    /// Share of the sensitivity left with the sights fully up.
    #[var]
    #[init(val = 1.0)]
    sights_sensitivity: f32,
    /// Whether walking over a gun picks it up, and also takes it in hand.
    #[var]
    #[init(val = true)]
    auto_pickup: bool,
    #[var]
    #[init(val = true)]
    auto_equip: bool,
    /// Where a controller's left stick points, right and forward, and whether
    /// it is tilted so little that you walk silently.
    #[var]
    pad_move: Vector2,
    #[var]
    pad_walk: bool,
    /// How fast its right stick turns the view, right and up, in degrees per
    /// second, and the share of that left with the sights fully up.
    #[var]
    pad_turn: Vector2,
    #[var]
    #[init(val = 1.0)]
    pad_sights: f32,
    /// While paused, input is ignored, and time stands still unless others are
    /// playing too.
    #[var]
    paused: bool,

    #[init(val = Client::practice())]
    client: Client,
    /// The game at the instant of the current frame.
    #[init(val = Client::practice().game)]
    now: Game,
    /// Whose last knife hit was already reported.
    knife_hits: u32,
    skin: u8,
    /// Which of `Map::BOMB` bomb rounds with bots happen on.
    map: usize,

    /// Which network an own server listens on: all, unless a test says otherwise.
    #[var]
    #[init(val = GString::from("0.0.0.0"))]
    host_address: GString,
    online: Option<Online>,
    host: Option<Host>,
    /// Why the last connection ended.
    trouble: String,
    /// The tuning to go back to after an online game, which always uses the
    /// normal one.
    own_tuning: Option<(Tuning, BotSkill)>,

    /// Whose eyes you look through.
    watched: usize,
    last_drawn: Option<State>,
    stair_offset: f32,
    /// What is left of the difference between how the view came out of a
    /// portal and standing upright.
    tilt: Quaternion,
    slide: sim::Vec3,
    last_eye: sim::Vec3,
    last_basis: Basis,
    wheel: Wheel,

    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for Player {
    fn ready(&mut self) {
        // Deliver every mouse report instead of one merged event per frame.
        godot::classes::Input::singleton().set_use_accumulated_input(false);
    }

    fn on_notification(&mut self, what: Node3DNotification) {
        if what == Node3DNotification::WM_WINDOW_FOCUS_OUT {
            self.client.release_trigger();
            self.client.release_alternate();
            self.client.cancel_drop();
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        // Letting go always counts, or the trigger could stick.
        if event.is_action_released("fire") {
            self.client.release_trigger();
        }
        if event.is_action_released("alt_fire") {
            self.client.release_alternate();
        }
        let captured = godot::classes::Input::singleton().get_mouse_mode() == MouseMode::CAPTURED;
        if self.paused || !captured {
            self.client.cancel_drop();
            return;
        }
        if event.is_action_released("drop_bomb") {
            self.client.release_drop();
        }
        let notches = self.wheel.notches(&event);
        if notches == 0 {
            return;
        }
        let watching = self.now.rounds.is_some() && !self.now.fighters[YOU].is_alive();
        if watching && event.is_action_pressed("fire") {
            self.watch_next();
            return;
        }
        if let Ok(motion) = event.clone().try_cast::<InputEventMouseMotion>() {
            // The same hand movement covers the same part of the screen.
            let zoom = self.turning_share(self.sights_sensitivity);
            let turn = motion.get_screen_relative() * self.sensitivity * zoom * DEGREES_PER_COUNT;
            self.client.look(turn.x, -turn.y);
        } else if event.is_action_pressed("fire") {
            self.client.press_trigger();
        } else if event.is_action_pressed("alt_fire") {
            self.client.press_alternate();
        } else if event.is_action_pressed("portal_a") {
            self.client.quick_portal(0);
        } else if event.is_action_pressed("portal_b") {
            self.client.quick_portal(1);
        } else if event.is_action_pressed("next_weapon") {
            self.cycle(true, notches);
        } else if event.is_action_pressed("previous_weapon") {
            self.cycle(false, notches);
        } else if event.is_action_pressed("last_weapon") {
            self.client.switch_back();
        } else if let Some(i) =
            (0..SLOTS.len()).find(|i| event.is_action_pressed(&format!("slot_{}", i + 1)))
        {
            self.client.switch_to(SLOTS[i]);
        } else if event.is_action_pressed("drop_bomb") {
            self.client.press_drop();
        } else if event.is_action_pressed("use") {
            self.client.take();
        } else if event.is_action_pressed("mark") {
            self.client.mark();
        } else if event.is_action_pressed("call_a") {
            self.client.call_site(0);
        } else if event.is_action_pressed("call_b") {
            self.client.call_site(1);
        } else if event.is_action_pressed("jump") {
            self.client.press_jump();
        } else if event.is_action_pressed("reload") {
            self.client.press_reload();
        }
    }

    fn exit_tree(&mut self) {
        // Say goodbye before closing an own server.
        self.online = None;
        self.host = None;
    }

    fn process(&mut self, delta: f64) {
        self.turn_by_stick(delta as f32);
        let (now, shots, hits) = if self.online.is_some() {
            let Some(frame) = self.advance_online(delta as f32) else {
                return;
            };
            frame
        } else if self.paused {
            return;
        } else {
            let (now, shots) = self.client.advance(delta as f32, self.read_keys());
            let hits = shots.iter().filter_map(|s| Some((s.shooter, s.hit?)));
            let hits = hits.collect();
            (now, shots, hits)
        };
        let respawned = !self.now.fighters[YOU].is_alive() && now.fighters[YOU].is_alive();
        if respawned {
            self.last_drawn = None;
        }
        let swings = self.new_swings(&now);
        self.now = now;
        self.choose_watched();
        self.place_camera(delta as f32);
        for shot in &shots {
            let info = describe(shot, &self.client.level.world);
            self.signals().shot().emit(&info);
        }
        for (shooter, hit) in hits {
            let mut info = vdict! { "shooter" => shooter as i64 };
            add_hit(&mut info, Some(hit));
            self.signals().hit().emit(&info);
        }
        for info in &swings {
            self.signals().swung().emit(info);
        }
        // Online the damage is known only once the server confirmed it.
        let you = &self.now.fighters[YOU];
        let hit = you.swing.and_then(|s| s.hit).filter(|h| h.damage > 0.0);
        if let Some(hit) = hit.filter(|_| you.swings != self.knife_hits) {
            self.knife_hits = you.swings;
            let mut info = vdict! { "shooter" => YOU as i64 };
            add_hit(&mut info, Some(hit));
            self.signals().hit().emit(&info);
        }
    }
}

#[godot_api]
impl Player {
    /// A bullet was fired. Positions are in meters.
    #[signal]
    fn shot(info: VarDictionary);

    /// A bullet did damage. Online this comes a moment after the shot, once the
    /// server confirmed it.
    #[signal]
    fn hit(info: VarDictionary);

    /// Someone swung a knife.
    #[signal]
    fn swung(info: VarDictionary);

    /// A new game began, possibly on another level.
    #[signal]
    fn game_started();

    #[func]
    fn start_practice(&mut self) {
        self.start(Client::practice());
    }

    /// Everyone against everyone.
    #[func]
    fn start_deathmatch(&mut self, bots: u32, seconds: f64) {
        let seed = godot::classes::Time::singleton().get_ticks_usec();
        self.start(Client::deathmatch(
            bots.clamp(1, 11) as usize,
            seconds,
            seed,
        ));
    }

    /// Bomb rounds in teams, on the bomb map. With `watch`, a bot plays for you.
    #[func]
    fn start_rounds(&mut self, team_size: u32, first_to: u32, competitive: bool, watch: bool) {
        let seed = godot::classes::Time::singleton().get_ticks_usec();
        let size = team_size.clamp(1, 5) as usize;
        let first_to = first_to.max(1);
        self.start(Client::bomb_rounds_on(
            Map::BOMB[self.map],
            size,
            first_to,
            competitive,
            seed,
            watch,
        ));
    }

    /// The map for bomb rounds with bots, by its number in the menu.
    #[func]
    fn choose_map(&mut self, number: u32) {
        self.map = (number as usize).min(Map::BOMB.len() - 1);
    }

    /// The names of all maps for bomb rounds. Their places are their numbers.
    #[func]
    fn get_map_names() -> PackedStringArray {
        Map::BOMB.iter().map(|m| GString::from(m.name())).collect()
    }

    /// The bomb map without enemies, to learn throws.
    #[func]
    fn start_throw_practice(&mut self) {
        self.start(Client::throw_practice());
    }

    /// How far someone is with planting, from 0 to 1.
    fn arming(&self, who: usize) -> f32 {
        if self.now.is_planting(who) {
            (self.now.fighters[who].work / PLANT_SECONDS).min(1.0)
        } else {
            0.0
        }
    }

    fn start(&mut self, mut client: Client) {
        self.leave();
        (client.tuning, client.bot_skill) = self
            .own_tuning
            .take()
            .unwrap_or((self.client.tuning.clone(), self.client.bot_skill.clone()));
        self.now = client.game.clone();
        self.client = client;
        self.show_game();
    }

    /// Shows a game that just began.
    fn show_game(&mut self) {
        self.watched = YOU;
        // Whoever had this place before may have used the knife.
        self.knife_hits = self.now.fighters[YOU].swings;
        self.last_drawn = None;
        self.stair_offset = 0.0;
        self.tilt = Quaternion::IDENTITY;
        self.slide = sim::Vec3::ZERO;
        let mut arena = self.base().get_node_as::<ArenaMesh>("../Arena");
        arena.bind_mut().show_world(&self.client.level.world);
        self.place_camera(0.0);
        self.signals().game_started().emit();
    }

    /// Starts connecting; `get_connection` tells how it goes.
    #[func]
    fn join(&mut self, address: GString, name: GString, password: GString) {
        self.online = None;
        self.trouble.clear();
        if self.own_tuning.is_none() {
            self.own_tuning = Some((self.client.tuning.clone(), self.client.bot_skill.clone()));
        }
        self.online = Some(Online::join(
            &address.to_string(),
            &name.to_string(),
            &password.to_string(),
        ));
    }

    /// Opens a server on this computer. Returns what went wrong, or nothing.
    /// Join it at `127.0.0.1`. A `size` is the players per team in rounds and
    /// all fighters in a deathmatch; a `goal` is rounds or minutes. Bomb rounds
    /// begin on the map with this number and go on with the others.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn host(
        &mut self,
        rounds: bool,
        competitive: bool,
        size: u32,
        goal: u32,
        difficulty: u32,
        map: u32,
        password: GString,
    ) -> GString {
        self.leave();
        let mode = if rounds {
            Mode::Rounds {
                team_size: size.clamp(1, 5) as usize,
                first_to: goal.max(1),
                competitive,
            }
        } else {
            Mode::Deathmatch {
                fighters: size.clamp(2, 12) as usize,
                minutes: goal.max(1) as f64,
            }
        };
        let mut maps = Map::BOMB.to_vec();
        maps.rotate_left(map as usize % Map::BOMB.len());
        let settings = Settings {
            mode,
            maps,
            bots: skill(difficulty),
            password: password.to_string(),
        };
        let seed = godot::classes::Time::singleton().get_ticks_usec();
        let address = format!("{}:{DEFAULT_PORT}", self.host_address);
        match Host::start(settings, &address, seed) {
            Ok(host) => {
                self.host = Some(host);
                GString::new()
            }
            Err(error) => GString::from(&format!("Can't open a server: {error}")),
        }
    }

    /// Leaves the server, and closes it if it is yours.
    #[func]
    fn leave(&mut self) {
        self.online = None;
        self.host = None;
    }

    /// How the connection is doing. `state` is `offline`, `connecting` or
    /// `playing`; `trouble` says why the last one ended.
    #[func]
    fn get_connection(&self) -> VarDictionary {
        let Some(online) = &self.online else {
            return vdict! {
                "state" => "offline",
                "trouble" => &GString::from(&self.trouble),
                "hosting" => false,
            };
        };
        let stats = &online.link.stats;
        let expected = (stats.lost + stats.snapshots).max(1);
        let joined = online.link.status == Status::Playing && !online.link.players().is_empty();
        vdict! {
            "state" => if joined { "playing" } else { "connecting" },
            "trouble" => "",
            "hosting" => self.host.is_some(),
            "changing_team" => online.link.is_moving(),
            "ping" => stats.ping,
            "view_delay" => stats.view_delay,
            "lost" => stats.lost as f32 / expected as f32,
            "corrections" => stats.corrections,
            "received" => stats.received as i64,
        }
    }

    /// How much turning is left with the sights as far up as they are now.
    fn turning_share(&self, with_sights: f32) -> f32 {
        let raised = with_sights / self.get_sights_zoom();
        1.0 + (raised - 1.0) * self.get_sights()
    }

    fn turn_by_stick(&mut self, delta: f32) {
        let captured = godot::classes::Input::singleton().get_mouse_mode() == MouseMode::CAPTURED;
        if self.paused || !captured || self.pad_turn == Vector2::ZERO {
            return;
        }
        // After a hiccup the view must not have spun around.
        let turn = self.pad_turn * self.turning_share(self.pad_sights) * delta.min(0.05);
        self.client.look(turn.x, turn.y);
    }

    /// What counts even while you are in a menu.
    fn no_keys(&self) -> Keys {
        Keys {
            no_pickup: !self.auto_pickup,
            no_equip: !self.auto_equip,
            ..Keys::default()
        }
    }

    fn read_keys(&self) -> Keys {
        let input = godot::classes::Input::singleton();
        let down = |action: &str| input.is_action_pressed(action);
        let axis = |minus, plus| down(plus) as i8 as f32 - down(minus) as i8 as f32;
        let stick = self.pad_move != Vector2::ZERO;
        let (side, forward) = if stick {
            let way = self.pad_move.clamp(-Vector2::ONE, Vector2::ONE);
            (way.x, way.y)
        } else {
            (axis("left", "right"), axis("back", "forward"))
        };
        Keys {
            forward,
            side,
            jump: down("jump"),
            duck: down("duck"),
            walk: down("walk") || stick && self.pad_walk,
            sprint: down("sprint"),
            aim: down("alt_fire"),
            using: down("use"),
            ..self.no_keys()
        }
    }

    #[allow(clippy::type_complexity)]
    fn advance_online(&mut self, delta: f32) -> Option<(Game, Vec<Shot>, Vec<(usize, Hit)>)> {
        let mut online = self.online.take()?;
        let keys = if self.paused {
            self.client.cancel_drop();
            self.no_keys()
        } else {
            self.read_keys()
        };
        let opened = online.receive();
        // Asking makes no sense before there is an address to ask.
        let frame = online.link.advance(&mut self.client, delta, keys);
        online.send();
        self.trouble = match (opened, online.link.status) {
            (Err(error), _) => format!("Can't reach the server: {error}"),
            (_, Status::Lost) if online.is_open() => "The server doesn't answer".into(),
            (_, Status::Lost) => "Can't find the server".into(),
            (_, Status::Refused(Refusal::WrongPassword)) => "Wrong password".into(),
            (_, Status::Refused(Refusal::Locked)) => {
                "Too many wrong passwords. Try again in a minute".into()
            }
            (_, Status::Refused(Refusal::Full)) => "The server is full".into(),
            (_, Status::Refused(Refusal::OtherVersion)) => {
                "The server runs another version of the game".into()
            }
            (_, Status::Refused(Refusal::Closed)) => "The server closed the connection".into(),
            (_, Status::Connecting | Status::Playing) => {
                self.online = Some(online);
                let frame = frame?;
                if frame.new_match {
                    self.client.wear(self.skin);
                    self.now = frame.now.clone();
                    self.show_game();
                }
                return Some((frame.now, frame.shots, frame.hits));
            }
        };
        self.host = None;
        None
    }

    /// Places the player, in Source units and degrees. For tests.
    #[func]
    fn teleport(&mut self, pos: Vector3, yaw: f32, pitch: f32) {
        self.client.game.fighters[YOU].body = State::at(sim::Vec3::new(pos.x, pos.y, pos.z));
        self.client.aim.yaw = yaw.to_radians();
        self.client.aim.pitch = pitch.to_radians();
        self.last_drawn = None;
        self.stair_offset = 0.0;
    }

    /// Back to the start of the practice range.
    #[func]
    fn return_to_spawn(&mut self) {
        let spawn = self.client.level.spawns[0];
        self.teleport(to_godot(spawn.pos), spawn.yaw.to_degrees(), 0.0);
    }

    #[func]
    fn get_speed(&self) -> f32 {
        self.shown().body.speed()
    }

    /// How far the sights are up, from 0 to 1, for whoever is on screen.
    #[func]
    fn get_sights(&self) -> f32 {
        self.shown().body.sights
    }

    /// How much closer everything looks with these sights.
    #[func]
    fn get_sights_zoom(&self) -> f32 {
        let gun = self.shown().gun();
        gun.map_or(1.0, |w| w.gun.stats().zoom)
    }

    /// The gun in hand: 0 rifle, 1 SMG, 2 marksman rifle, 3 pistol, 4 heavy
    /// pistol, 5 shotgun, -1 none.
    #[func]
    fn get_gun(&self) -> i64 {
        gun_number(self.shown().gun().map(|w| w.gun))
    }

    #[func]
    fn get_main_gun(&self) -> i64 {
        gun_number(self.now.fighters[YOU].main.as_ref().map(|w| w.gun))
    }

    /// Which pistol you carry, in the same numbers.
    #[func]
    fn get_sidearm(&self) -> i64 {
        gun_number(Some(self.now.fighters[YOU].pistol.gun))
    }

    /// Whether there is anything in a slot.
    #[func]
    fn carries(&self, slot: i64) -> bool {
        let slot = SLOTS.get(slot as usize);
        slot.is_some_and(|slot| self.now.carries(YOU, *slot))
    }

    #[func]
    fn get_magazine(&self) -> u32 {
        let gun = self.shown().gun();
        gun.map_or(0, |w| w.gun.stats().magazine)
    }

    #[func]
    fn get_points(&self) -> u32 {
        self.now.fighters[YOU].points
    }

    /// Whether guns cost points.
    #[func]
    fn is_competitive(&self) -> bool {
        self.now.is_competitive()
    }

    #[func]
    fn can_shop(&self) -> bool {
        self.now.can_shop(YOU)
    }

    /// Everything on offer, in the order of the number keys. `owned` counts.
    #[func]
    fn get_shop(&self) -> Array<VarDictionary> {
        let you = &self.now.fighters[YOU];
        Item::ALL
            .iter()
            .map(|item| {
                let returned = you.bought.iter().find(|b| b.takes_place_of(*item));
                let back = returned.map_or(0, |gun| gun.price());
                let owned = match item {
                    Item::Gun(gun) if gun.is_sidearm() => (you.pistol.gun == *gun) as i64,
                    Item::Gun(gun) => you.main.as_ref().is_some_and(|w| w.gun == *gun) as i64,
                    Item::PortalGun => you.portal_gun as i64,
                    // Two throws are one portal grenade.
                    Item::Grenade(Kind::Portal) => (you.grenades[3] as i64 + 1) / 2,
                    Item::Grenade(kind) => you.grenades[*kind as usize] as i64,
                };
                vdict! {
                    "price" => item.price(),
                    "owned" => owned,
                    "offered" => self.now.is_for(YOU, *item),
                    // Points missing, if you return the gun you bought.
                    "short" => item.price().saturating_sub(you.points + back),
                }
            })
            .collect()
    }

    /// Asks the server for a place in the other team, or to stay in this one.
    #[func]
    fn change_team(&mut self, change: bool) {
        self.client.change_team(change);
    }

    /// The numbers of the maps the server plays, in its order. Empty offline and
    /// in deathmatch.
    #[func]
    fn get_server_maps(&self) -> PackedInt32Array {
        let maps = self.online.as_ref().map_or(&[][..], |o| o.link.maps());
        maps.iter().filter_map(|m| map_number(*m)).collect()
    }

    /// The number of the map of this online match, or -1.
    #[func]
    fn get_map_number(&self) -> i64 {
        let map = self.online.as_ref().and_then(|o| o.link.map());
        map.and_then(map_number).map_or(-1, |m| m as i64)
    }

    /// Asks everyone on the server for the map with this number, or with -1 for
    /// starting this one again.
    #[func]
    fn propose(&mut self, map: i64) {
        if self.online.is_some() && map < Map::BOMB.len() as i64 {
            let map = usize::try_from(map).ok().map(|m| Map::BOMB[m]);
            self.client.propose(map);
        }
    }

    /// Votes for an option of `get_vote`.
    #[func]
    fn vote(&mut self, option: i64) {
        if let (true, Ok(option)) = (self.online.is_some(), u8::try_from(option)) {
            self.client.vote(option);
        }
    }

    /// What people on the server vote about, or nothing. `about` is `next_map`,
    /// with a map for each option, or `restart` or `map`, where option 0 is yes
    /// and 1 is no. `yours` and `result` are options, or -1.
    #[func]
    fn get_vote(&self) -> VarDictionary {
        let Some(vote) = self.online.as_ref().and_then(|o| o.link.vote()) else {
            return VarDictionary::new();
        };
        let number = |map: Map| map_number(map).unwrap_or(0);
        let (about, map) = match vote.about {
            About::NextMap => ("next_map", -1),
            About::Restart => ("restart", -1),
            About::Map(map) => ("map", number(map)),
        };
        let maps: PackedInt32Array = vote.maps.iter().map(|m| number(*m)).collect();
        let votes: PackedInt32Array = vote.votes.iter().map(|v| *v as i32).collect();
        let option = |option: Option<u8>| option.map_or(-1, |o| o as i64);
        vdict! {
            "about" => about,
            "by" => &GString::from(&vote.by),
            "map" => map,
            "maps" => &maps,
            "votes" => &votes,
            "yours" => option(vote.yours),
            "people" => vote.people as i64,
            "seconds" => vote.seconds as i64,
            "result" => option(vote.result),
        }
    }

    /// Whether walls leave the view from `eye` to at least one of the spots
    /// free.
    #[func]
    fn is_any_in_sight(&self, eye: Vector3, spots: PackedVector3Array) -> bool {
        let world = &self.client.level.world;
        let eye = from_meters(eye);
        let mut spots = spots.as_slice().iter();
        spots.any(|spot| world.is_clear(eye, from_meters(*spot)))
    }

    /// From where a sound reaches `ear`, by way of a portal if that is easier,
    /// and whether nothing muffles it: `[position, clear]`.
    #[func]
    fn hear(&self, ear: Vector3, source: Vector3) -> VarArray {
        let space = self.now.space(&self.client.level.world);
        let (at, clear) = space.hear(from_meters(ear), from_meters(source));
        varray![to_meters(at), clear]
    }

    /// Where something small comes to lie that flies off towards `toward`:
    /// walls stop it, and then it drops to the ground.
    #[func]
    fn land(&self, from: Vector3, toward: Vector3) -> Vector3 {
        let world = &self.client.level.world;
        let half = sim::Vec3::splat(0.5);
        let hull = sim::Hull {
            mins: -half,
            maxs: half,
        };
        let ahead = world
            .trace(from_meters(from), from_meters(toward), hull)
            .end;
        let below = ahead - sim::Vec3::Y * 2000.0;
        to_meters(world.trace(ahead, below, hull).end)
    }

    /// How far the surface at a point goes on to the right, left, up and down,
    /// as shares of `right` and `up`. 9 where it goes on beyond them.
    #[func]
    fn get_surface_room(
        &self,
        at: Vector3,
        normal: Vector3,
        right: Vector3,
        up: Vector3,
    ) -> Vector4 {
        let world = &self.client.level.world;
        let inside = at - normal * 0.01;
        let room = |way: Vector3| {
            let goes_on = |share: f32| !world.is_open(from_meters(inside + way * share));
            if goes_on(1.0) {
                return 9.0;
            }
            let (mut on, mut off) = (0.0, 1.0);
            for _ in 0..7 {
                let half = (on + off) / 2.0;
                *(if goes_on(half) { &mut on } else { &mut off }) = half;
            }
            on
        };
        Vector4::new(room(right), room(-right), room(up), room(-up))
    }

    /// Points out what you look at to your team.
    #[func]
    fn mark(&mut self) {
        self.client.mark();
    }

    /// What teammates pointed out, as `position`, `by`, whether it is an
    /// `enemy`, and the share of time `left`.
    #[func]
    fn get_marks(&self) -> Array<VarDictionary> {
        let marks = self.now.marks.iter();
        let marks = marks.filter(|m| !self.now.are_enemies(YOU, m.by));
        marks
            .map(|m| {
                let age = (self.now.time - m.at) / MARK_SECONDS;
                vdict! {
                    "position" => to_meters(m.pos),
                    "by" => m.by as i64,
                    "enemy" => m.enemy.is_some(),
                    "at" => m.at,
                    "left" => (1.0 - age).clamp(0.0, 1.0),
                }
            })
            .collect()
    }

    /// The skin of your guns, as the others see it.
    #[func]
    fn wear(&mut self, skin: u8) {
        let changed = std::mem::replace(&mut self.skin, skin) != skin;
        if changed && self.online.is_some() {
            self.client.wear(skin);
        }
    }

    /// Sends a chat message, to everyone or only to your team.
    #[func]
    fn say(&mut self, team: bool, text: GString) {
        if let Some(online) = &mut self.online {
            online.link.say(team, &text.to_string());
        }
    }

    /// Chat messages that weren't returned before.
    #[func]
    fn get_new_lines(&mut self) -> Array<VarDictionary> {
        let lines = self.online.as_mut().map(|o| o.link.new_lines());
        let lines = lines.unwrap_or_default().into_iter();
        lines
            .map(|l| {
                vdict! {
                    "name" => &GString::from(&l.name),
                    "yours" => l.yours,
                    "friend" => l.friend,
                    "team" => l.team,
                    "text" => &GString::from(&l.text),
                }
            })
            .collect()
    }

    /// Buys or returns something, by its place in `get_shop`.
    #[func]
    fn shop(&mut self, index: i64) {
        if let Some(item) = Item::ALL.get(index as usize) {
            self.client.shop(*item);
        }
    }

    /// Whether your hands are on the bomb instead of a gun.
    #[func]
    fn is_planting(&self) -> bool {
        self.now.is_planting(self.watched)
    }

    /// How far you are with planting, from 0 to 1.
    #[func]
    fn get_arming(&self) -> f32 {
        self.arming(self.watched)
    }

    #[func]
    fn is_sliding(&self) -> bool {
        self.shown().body.sliding
    }

    #[func]
    fn is_vaulting(&self) -> bool {
        self.shown().body.vault.is_some()
    }

    #[func]
    fn is_sprinting(&self) -> bool {
        bot::loudness(self.shown()) > 1.0
    }

    #[func]
    fn is_on_ground(&self) -> bool {
        self.shown().body.on_ground
    }

    /// Time the last stop took to become accurate; zero before the first.
    #[func]
    fn get_last_stop_ms(&self) -> f32 {
        self.client.last_stop_ms
    }

    #[func]
    fn get_ammo(&self) -> u32 {
        self.shown().gun().map_or(0, |w| w.ammo)
    }

    /// From 0 to 1 while reloading, otherwise -1.
    #[func]
    fn get_reload_progress(&self) -> f32 {
        match self.shown().gun() {
            Some(w) if w.reload_left > 0.0 => 1.0 - w.reload_left / w.gun.stats().reload_seconds,
            _ => -1.0,
        }
    }

    /// The largest random angle, in degrees, of a shot fired now.
    #[func]
    fn get_spread(&self) -> f32 {
        let you = &self.now.fighters[YOU];
        let gun = you.gun();
        gun.map_or(0.0, |w| w.spread(&self.client.tuning, &you.body))
    }

    /// Everything needed to draw and list the fighters; you are the first.
    #[func]
    fn get_fighters(&self) -> Array<VarDictionary> {
        let time = self.now.time;
        let players = self.online.as_ref().map_or(&[][..], |o| o.link.players());
        let fighters = self.now.fighters.iter().enumerate();
        fighters
            .map(|(i, f)| {
                let pose = f.pose();
                let friend = i != YOU && !self.now.are_enemies(YOU, i);
                let sighting = self.client.intel.sightings.get(i).copied().flatten();
                let player = players.get(i);
                let name = player.map_or(NAMES[i % NAMES.len()], |p| &p.name);
                vdict! {
                    "name" => name,
                    "bot" => player.map_or(i != YOU, |p| p.bot),
                    "ping" => player.map_or(0, |p| p.ping as i64),
                    "skin" => match player {
                        _ if i == YOU => self.skin as i64,
                        Some(player) => player.skin as i64,
                        None => i as i64,
                    },
                    "alive" => f.is_alive(),
                    "hidden" => f.hidden,
                    "friend" => friend,
                    "killer" => f.last_hurt.map_or(-1, |h| h.by as i64),
                    // Not known of enemies.
                    "hurt_from" => match f.last_hurt.map(|h| h.from) {
                        Some(from) if from != sim::Vec3::ZERO => to_meters(from),
                        _ => Vector3::ZERO,
                    },
                    "seen_ago" => sighting.map_or(-1.0, |(_, at)| time - at),
                    "seen_at" => sighting.map_or(Vector3::ZERO, |(pos, _)| to_meters(pos)),
                    "health" => f.health,
                    "kills" => f.kills,
                    "deaths" => f.deaths,
                    "protected" => f.is_protected(time),
                    "respawn_in" => f.respawn_at - time,
                    // Milliseconds, or 0 if there was no such shot.
                    "late_by" => f.late_by.map_or(0.0, |late| late * 1000.0),
                    "position" => to_meters(pose.feet),
                    // Dead, and what they held lies on the ground.
                    "empty" => !f.is_alive() && match f.slot {
                        Slot::Main => f.main.is_none(),
                        Slot::PortalGun => !f.portal_gun,
                        _ => false,
                    },
                    "yaw" => pose.yaw,
                    "pitch" => f.aim.pitch,
                    "drop" => pose.drop * METERS_PER_UNIT,
                    "speed" => f.body.speed(),
                    "on_ground" => f.body.on_ground,
                    "loudness" => bot::loudness(f),
                    // From 0 to 1, or -1 when not reloading.
                    "reload" => f.gun().filter(|w| w.reload_left > 0.0).map_or(-1.0, |w| {
                        1.0 - w.reload_left / w.gun.stats().reload_seconds
                    }),
                    "sliding" => f.body.sliding,
                    "vaulting" => f.body.vault.is_some(),
                    "planting" => self.now.is_planting(i),
                    "arming" => self.arming(i),
                    "passages" => f.body.passages,
                    "gun" => gun_number(f.main.as_ref().map(|w| w.gun)),
                    "sidearm" => gun_number(Some(f.pistol.gun)),
                    "points" => if friend || i == YOU { f.points as i64 } else { -1 },
                    "holding" => SLOTS.iter().position(|s| *s == f.slot).unwrap_or(0) as i64,
                }
            })
            .collect()
    }

    /// Whether you may see the damage you did.
    #[func]
    fn knows_damage(&self) -> bool {
        self.now.knows_damage(YOU)
    }

    /// The damage you did in this life, as `[fighter, damage, hits, killed]`.
    #[func]
    fn get_damage(&self) -> Array<VarArray> {
        if !self.knows_damage() {
            return Array::new();
        }
        let dealt = self.now.fighters[YOU].dealt.iter();
        dealt
            .map(|d| varray![d.to as i64, d.damage, d.hits as i64, d.killed])
            .collect()
    }

    /// Everything about the current bomb round, or an empty dictionary.
    #[func]
    fn get_round(&self) -> VarDictionary {
        let Some(rounds) = &self.now.rounds else {
            return VarDictionary::new();
        };
        let time = self.now.time;
        let (bomb, pos, carrier, left) = match rounds.bomb {
            Bomb::Carried(who) => ("carried", self.now.fighters[who].body.pos, who as i64, -1.0),
            // The bottom of it, like when it is planted.
            Bomb::Dropped { pos, .. } => ("dropped", pos - sim::Vec3::Y * 2.0, -1, -1.0),
            Bomb::Planted { pos, at, .. } => ("planted", pos, -1, at + BOMB_SECONDS - time),
            Bomb::Defused { pos } => ("defused", pos, -1, -1.0),
            Bomb::Exploded { pos } => ("exploded", pos, -1, -1.0),
            Bomb::Hidden => ("hidden", sim::Vec3::ZERO, -1, -1.0),
        };
        let phase = match rounds.phase {
            Phase::Freeze => "freeze",
            Phase::Live => "live",
            Phase::After => "after",
            Phase::Over => "over",
        };
        let reason = match rounds.result.map(|(_, reason)| reason) {
            Some(Reason::Eliminated) => "eliminated",
            Some(Reason::Exploded) => "exploded",
            Some(Reason::Defused) => "defused",
            Some(Reason::OutOfTime) => "time",
            None => "",
        };
        let attacking = self.now.is_attacker(YOU);
        vdict! {
            "number" => rounds.number,
            "first_to" => rounds.first_to,
            "wins" => rounds.wins[0],
            "losses" => rounds.wins[1],
            "attacking" => attacking,
            "phase" => phase,
            "time_left" => (rounds.phase_ends - time).max(0.0),
            "won" => rounds.result.is_some_and(|(winner, _)| winner == 0),
            "reason" => reason,
            "bomb" => bomb,
            "bomb_at" => to_meters(pos),
            "bomb_carrier" => carrier,
            "bomb_left" => left,
            "bomb_flies" => matches!(rounds.bomb, Bomb::Dropped { rested_at: None, .. }),
            "plan" => &GString::from(&self.client.intel.plan),
        }
    }

    /// `[seconds done, seconds needed]` of planting or defusing. The second is
    /// zero if there is nothing to do here.
    #[func]
    fn get_work(&self) -> Vector2 {
        let objective = self.client.level.objective.as_ref();
        let needed = self.now.work_needed(objective, YOU).unwrap_or(0.0);
        Vector2::new(self.now.fighters[YOU].work, needed)
    }

    /// Whose eyes you look through: your own, or a teammate's after death.
    #[func]
    fn get_watched(&self) -> i64 {
        self.watched as i64
    }

    /// The bomb sites as `[name, lowest corner, highest corner]`.
    #[func]
    fn get_sites(&self) -> Array<VarArray> {
        let sites = self.client.level.objective.iter().flat_map(|o| &o.sites);
        sites
            .map(|s| varray![s.name, to_meters(s.mins), to_meters(s.maxs)])
            .collect()
    }

    /// Throws worth knowing on this map.
    #[func]
    fn get_lineups(&self) -> Array<VarDictionary> {
        let lineups = self.client.level.objective.iter().flat_map(|o| &o.lineups);
        lineups
            .map(|l| {
                vdict! {
                    "name" => l.name,
                    "slot" => SLOTS.iter().position(|s| *s == Slot::Grenade(l.kind)).unwrap_or(0) as i64,
                    "from" => to_meters(l.from),
                    "eye" => to_meters(State::at(l.from).eye()),
                    "direction" => to_godot(l.aim.dir()),
                    "strength" => l.strength,
                    "lands" => to_meters(l.lands),
                }
            })
            .collect()
    }

    /// Everything too tall to jump on, seen from above, for the radar.
    #[func]
    fn get_map_shapes(&self) -> Array<Rect2> {
        let brushes = self.client.level.world.brushes.iter().map(|b| b.bounds());
        brushes
            .filter(|(low, high)| high.y > 40.0 && low.y < 60.0)
            .map(|(low, high)| {
                let (low, high) = (to_meters(low), to_meters(high));
                Rect2::new(
                    Vector2::new(low.x, low.z),
                    Vector2::new(high.x - low.x, high.z - low.z),
                )
            })
            .collect()
    }

    /// What lies below the street, seen from above.
    #[func]
    fn get_map_depths(&self) -> Array<Rect2> {
        let world = &self.client.level.world;
        let bottom = world.bottom();
        let floors = world.brushes.iter().map(|b| b.bounds());
        floors
            .filter(|(_, high)| bottom < 0.0 && high.y <= bottom)
            .map(|(low, high)| {
                let (low, high) = (to_meters(low), to_meters(high));
                Rect2::new(
                    Vector2::new(low.x, low.z),
                    Vector2::new(high.x - low.x, high.z - low.z),
                )
            })
            .collect()
    }

    /// Everything solid as boxes, a ramp as the box around it.
    #[func]
    fn get_solid_boxes(&self) -> Array<Aabb> {
        let brushes = self.client.level.world.brushes.iter();
        brushes
            .map(|b| {
                let (low, high) = b.bounds();
                Aabb::new(to_meters(low), to_meters(high - low))
            })
            .collect()
    }

    /// What each of those boxes is made of, as the map's shader gets it. Blue
    /// marks the ones with a slope.
    #[func]
    fn get_box_looks(&self) -> PackedColorArray {
        let brushes = self.client.level.world.brushes.iter();
        brushes
            .enumerate()
            .map(|(i, b)| crate::arena_mesh::look(i, b))
            .collect()
    }

    /// For the ramps among those boxes, the plane that cuts them: which way it
    /// faces, and how far it is from the center of the map. Zero for the others.
    #[func]
    fn get_box_slopes(&self) -> PackedVector4Array {
        let brushes = self.client.level.world.brushes.iter();
        brushes
            .map(|b| crate::arena_mesh::slope(b).unwrap_or(Vector4::ZERO))
            .collect()
    }

    #[func]
    fn get_map_half_size(&self) -> f32 {
        self.client.level.half_size * METERS_PER_UNIT
    }

    /// Fighter indices from first to last place.
    #[func]
    fn get_ranking(&self) -> Array<i64> {
        self.now.ranking().iter().map(|&i| i as i64).collect()
    }

    /// Seconds left in the match, or -1 if it has no end.
    #[func]
    fn get_time_left(&self) -> f64 {
        self.now
            .ends_at
            .map_or(-1.0, |end| (end - self.now.time).max(0.0))
    }

    #[func]
    fn is_match_over(&self) -> bool {
        self.now.is_over()
    }

    /// Who hurt you last and from where, or an empty dictionary.
    #[func]
    fn get_last_hurt(&self) -> VarDictionary {
        match self.now.fighters[YOU].last_hurt {
            Some(hurt) => vdict! {
                "by" => hurt.by as i64,
                "at" => hurt.at,
                "from" => to_meters(hurt.from),
            },
            None => VarDictionary::new(),
        }
    }

    /// Which slot is in hand: rifle, portal gun, smoke, flash, blast, portal
    /// grenade, knife, pistol, sensor, bomb.
    #[func]
    fn get_slot(&self) -> i64 {
        let slot = self.shown().slot;
        SLOTS.iter().position(|s| *s == slot).unwrap_or(0) as i64
    }

    /// Grenades left: smoke, flash, blast, portal. -1 is endless.
    #[func]
    fn get_grenades(&self) -> Array<i64> {
        let left = self.shown().grenades;
        left.iter()
            .map(|&n| if self.now.endless { -1 } else { n as i64 })
            .collect()
    }

    /// Seconds until each end of the portal gun's pair is charged again.
    #[func]
    fn get_portal_waits(&self) -> Vector2 {
        let wait = |end| self.shown().portal_wait(end, self.now.time) as f32;
        Vector2::new(wait(0), wait(1))
    }

    #[func]
    fn get_portal_recharge() -> f32 {
        sim::game::PORTAL_RECHARGE as f32
    }

    /// Every portal, with the place and direction of its other end if open.
    #[func]
    fn get_portals(&self) -> Array<VarDictionary> {
        let mut all = Array::new();
        for (owner, pair) in self.now.portals.iter().enumerate() {
            for end in 0..2 {
                let Some(portal) = &pair[end] else { continue };
                all.push(&vdict! {
                    "key" => (owner * 2 + end) as i64,
                    "owner" => owner as i64,
                    "end" => end as i64,
                    "thrown" => owner >= self.now.fighters.len(),
                    "open" => pair[1 - end].is_some(),
                    "place" => portal_transform(portal),
                    "exit" => pair[1 - end].as_ref().map_or(Transform3D::IDENTITY, portal_transform),
                });
            }
        }
        all
    }

    /// Your last portal shot as `[count, end, position, opened]`.
    #[func]
    fn get_portal_shot(&self) -> VarArray {
        let you = self.shown();
        match you.portal_shot {
            Some((end, to, opened)) => {
                varray![you.portal_shots as i64, end as i64, to_meters(to), opened]
            }
            None => varray![0, 0, Vector3::ZERO, false],
        }
    }

    /// How many portals you have gone through.
    #[func]
    fn get_passages(&self) -> u32 {
        self.now.fighters[YOU].body.passages
    }

    /// Grenades in the air as `[id, kind, position, speed]`.
    #[func]
    fn get_flying(&self) -> Array<VarArray> {
        let flying = self.now.flying.iter();
        flying
            .map(|g| varray![g.id as i64, g.kind as i64, to_meters(g.pos), g.vel.length()])
            .collect()
    }

    /// Dropped guns as `[id, model, position, speed, fighter who dropped it,
    /// whether it lies still]`.
    #[func]
    fn get_loose(&self) -> Array<VarArray> {
        let loose = self.now.loose.iter();
        loose
            .map(|l| {
                let model = thing_number(l.thing);
                let place = to_meters(l.pos);
                varray![
                    l.id as i64,
                    model,
                    place,
                    l.vel.length(),
                    l.by as i64,
                    l.resting
                ]
            })
            .collect()
    }

    /// The model of the dropped gun you could take now, or -1.
    #[func]
    fn get_takeable(&self) -> i64 {
        let found = self.now.within_reach(&self.client.level.world, YOU);
        found.map_or(-1, |i| thing_number(self.now.loose[i].thing))
    }

    /// How far sensors hear someone run, in meters.
    #[func]
    fn get_sensor_range() -> f32 {
        sim::sensor::RANGE * METERS_PER_UNIT
    }

    /// Sensors as `[id, position, normal, whether it is your team's, seconds
    /// since it heard someone, how many]`. The time is -1 if it never did.
    #[func]
    fn get_sensors(&self) -> Array<VarArray> {
        let sensors = self.now.sensors.iter();
        sensors
            .map(|s| {
                let (at, count) = s.heard.unwrap_or((self.now.time + 1.0, 0));
                varray![
                    s.id as i64,
                    to_meters(s.pos),
                    to_godot(s.normal),
                    !self.now.are_enemies(YOU, s.owner),
                    self.now.time - at,
                    count as i64
                ]
            })
            .collect()
    }

    /// Flashes, blasts and portal grenades that just went off, as
    /// `[id, kind, position, worked]`.
    #[func]
    fn get_bangs(&self) -> Array<VarArray> {
        let bangs = self.now.bangs.iter();
        bangs
            .map(|b| varray![b.id as i64, b.kind as i64, to_meters(b.pos), b.worked])
            .collect()
    }

    /// Smokes as `[id, spread in meters, share still there]`.
    #[func]
    fn get_smokes(&self) -> Array<VarArray> {
        let smokes = self.now.smokes.iter();
        smokes
            .map(|s| {
                let age = s.age(self.now.time);
                let left = ((SMOKE_SECONDS - age) / 2.0).clamp(0.0, 1.0);
                varray![s.id as i64, Smoke::front(age) * METERS_PER_UNIT, left]
            })
            .collect()
    }

    /// Where the current smokes went off.
    #[func]
    fn get_smoke_spots(&self) -> PackedVector3Array {
        self.now.smokes.iter().map(|s| to_meters(s.pos)).collect()
    }

    /// The space a smoke fills, as slices of a 3D texture. Red says whether
    /// there is smoke, green how far it had to travel, up to `reach` meters.
    #[func]
    fn get_smoke_volume(&self, id: i64) -> VarDictionary {
        let Some(smoke) = self.now.smokes.iter().find(|s| s.id as i64 == id) else {
            return VarDictionary::new();
        };
        let cells = &smoke.cloud.cells;
        let low = cells
            .keys()
            .copied()
            .reduce(|a, b| a.min(b))
            .unwrap_or_default()
            - 1;
        let high = cells
            .keys()
            .copied()
            .reduce(|a, b| a.max(b))
            .unwrap_or_default()
            + 1;
        let size = high - low + 1;
        let reach = cells.values().copied().fold(1.0f32, f32::max);
        let mut slices = Array::<Gd<Image>>::new();
        for z in 0..size.z {
            let mut bytes = PackedByteArray::new();
            for y in 0..size.y {
                for x in 0..size.x {
                    let cell = low + sim::grenade::cell(x, y, z);
                    let far = cells.get(&cell).map(|d| (d / reach * 255.0) as u8);
                    // Smoke reaches into walls and floors, which hide it, so it
                    // doesn't thin out in front of them.
                    let inside_wall = || {
                        let touches =
                            sim::grenade::neighbors().any(|n| cells.contains_key(&(cell + n)));
                        touches && !self.client.level.world.is_open(cell_center(cell))
                    };
                    let full = far.is_some() || inside_wall();
                    bytes.push(if full { 255 } else { 0 });
                    // Empty cubes borrow a neighbor's distance, so blending
                    // between cubes doesn't tear the edge of the smoke.
                    let near = || {
                        let around =
                            sim::grenade::neighbors().filter_map(|n| cells.get(&(cell + n)));
                        around.copied().fold(reach, f32::min) / reach * 255.0
                    };
                    bytes.push(far.unwrap_or_else(|| near() as u8));
                }
            }
            let image = Image::create_from_data(size.x, size.y, false, Format::RG8, &bytes);
            slices.push(&image.expect("valid smoke image"));
        }
        let corner = cell_center(low) - sim::Vec3::splat(CELL / 2.0);
        vdict! {
            "corner" => to_meters(corner),
            "size" => to_meters(size.as_vec3() * CELL),
            "cells" => Vector3i::new(size.x, size.y, size.z),
            "reach" => reach * METERS_PER_UNIT,
            "slices" => &slices,
        }
    }

    /// Where blasts have pushed smoke aside, as `[position, share left]`.
    #[func]
    fn get_smoke_gaps(&self) -> Array<VarArray> {
        let gaps = self.now.gaps.iter();
        gaps.map(|g| {
            let left = ((g.until - self.now.time) as f32 / 0.8).clamp(0.0, 1.0);
            varray![to_meters(g.center), left]
        })
        .collect()
    }

    /// From 0, seeing normally, to 1, all white.
    #[func]
    fn get_blindness(&self) -> f32 {
        let you = &self.now.fighters[YOU];
        let left = (you.blind_until - self.now.time) as f32;
        (left / 1.6).clamp(0.0, 1.0).powf(0.7)
    }

    /// The path the grenade in hand would take while its pin is pulled.
    /// Jumps in it are portals.
    #[func]
    fn get_throw_preview(&self) -> PackedVector3Array {
        if !self.client.is_pin_pulled() {
            return PackedVector3Array::new();
        }
        self.client
            .preview_throw(&self.now)
            .into_iter()
            .map(to_meters)
            .collect()
    }

    #[func]
    fn is_pin_pulled(&self) -> bool {
        self.watched == YOU && self.client.is_pin_pulled()
    }

    /// Whether this is practice, where grenades are endless.
    #[func]
    fn is_practice(&self) -> bool {
        self.now.endless
    }

    #[func]
    fn get_target_count(&self) -> u32 {
        self.now.targets.len() as u32
    }

    #[func]
    fn is_target_up(&self, index: u32) -> bool {
        self.now.targets[index as usize].is_up()
    }

    #[func]
    fn get_target_position(&self, index: u32) -> Vector3 {
        to_meters(self.now.targets[index as usize].pos(self.now.time))
    }

    /// How far running can be heard, in meters.
    #[func]
    fn get_step_range() -> f32 {
        HEAR_STEPS * METERS_PER_UNIT
    }

    /// How far reloading can be heard, in meters.
    #[func]
    fn get_reload_range() -> f32 {
        HEAR_STEPS * RELOAD_LOUDNESS * METERS_PER_UNIT
    }

    /// The hittable body boxes, as `[center, size]` in meters from the feet.
    #[func]
    fn get_body_boxes() -> Array<VarArray> {
        let boxes = body::BOXES.iter();
        boxes
            .map(|(_, a, b)| varray![to_meters((*a + *b) / 2.0), to_meters(*b - *a)])
            .collect()
    }

    #[func]
    fn get_head_center() -> Vector3 {
        to_meters(body::HEAD_CENTER)
    }

    #[func]
    fn get_head_radius() -> f32 {
        body::HEAD_RADIUS * METERS_PER_UNIT
    }

    /// One `[name, min, max]` array per adjustable value.
    #[func]
    fn get_tuning_fields(&self) -> Array<VarArray> {
        let fields = Tuning::FIELDS.iter().chain(BotSkill::FIELDS);
        fields
            .map(|&(name, min, max)| varray![name, min, max])
            .collect()
    }

    #[func]
    fn get_tuning(&self, name: GString) -> f32 {
        let name = name.to_string();
        let value = self
            .client
            .tuning
            .get(&name)
            .or(self.client.bot_skill.get(&name));
        value.unwrap_or(f32::NAN)
    }

    #[func]
    fn set_tuning(&mut self, name: GString, value: f32) {
        if self.online.is_some() {
            return;
        }
        let field = name.to_string();
        if !self.client.tuning.set(&field, value) && !self.client.bot_skill.set(&field, value) {
            godot_warn!("unknown tuning value: {name}");
        }
    }

    /// 0 is easy, 1 normal, 2 hard.
    #[func]
    fn set_difficulty(&mut self, level: u32) {
        let own = self.own_tuning.as_mut().map(|(_, bots)| bots);
        *own.unwrap_or(&mut self.client.bot_skill) = skill(level);
    }

    #[func]
    fn set_auto_bhop(&mut self, enabled: bool) {
        if self.online.is_none() {
            self.client.tuning.auto_bhop = enabled;
        }
    }

    #[func]
    fn reset_tuning(&mut self) {
        self.client.tuning = Tuning::default();
        self.client.bot_skill = BotSkill::default();
    }

    /// After death in a round, look on through a living teammate.
    /// Swings between the last frame and `now`, of everyone in sight.
    fn new_swings(&self, now: &Game) -> Vec<VarDictionary> {
        let pairs = self.now.fighters.iter().zip(&now.fighters).enumerate();
        pairs
            .filter(|(_, (old, new))| !old.hidden && !new.hidden && new.swings > old.swings)
            .filter_map(|(i, (_, new))| Some((i, new.swing?)))
            .map(|(i, swing)| {
                vdict! {
                    "shooter" => i as i64,
                    "stab" => swing.cut == Cut::Stab,
                    "body" => swing.hit.is_some(),
                    "wall" => swing.wall,
                }
            })
            .collect()
    }

    /// Takes the next or previous weapon. A wheel that spins freely would
    /// otherwise rush through all of them.
    fn cycle(&mut self, forward: bool, notches: usize) {
        let rushed = |at: Instant| at.elapsed() < FASTEST_CYCLE;
        if self.wheel.cycled.is_some_and(rushed) {
            return;
        }
        self.wheel.cycled = Some(Instant::now());
        for _ in 0..notches {
            self.client.cycle(forward);
        }
    }

    /// Whoever's eyes you look through. What the hands on screen do is theirs.
    fn shown(&self) -> &Fighter {
        &self.now.fighters[self.watched]
    }

    fn choose_watched(&mut self) {
        let you = &self.now.fighters[YOU];
        let just_died = you.last_hurt.is_some_and(|h| self.now.time - h.at < 1.5);
        if you.is_alive() || you.team.is_none() || self.now.is_over() {
            self.watched = YOU;
        } else if !self.now.fighters[self.watched].is_alive() && !just_died {
            self.watch_next();
        }
    }

    fn watch_next(&mut self) {
        let count = self.now.fighters.len();
        let others = (1..=count).map(|i| (self.watched + i) % count);
        let mut mates =
            others.filter(|&i| self.now.fighters[i].is_alive() && !self.now.are_enemies(YOU, i));
        if let Some(next) = mates.next() {
            self.watched = next;
            self.last_drawn = None;
        }
    }

    fn place_camera(&mut self, delta: f32) {
        let you = &self.now.fighters[self.watched];
        let body = you.body;
        let passed = self
            .last_drawn
            .is_some_and(|last| last.passages != body.passages);
        // Stairs move the feet instantly; let the camera glide instead.
        if let Some(last) = self.last_drawn
            && last.on_ground
            && body.on_ground
            && !passed
        {
            let rise = body.pos.y - last.pos.y;
            let walkable_rise = body.speed().max(last.speed()) * delta * 1.1 + 0.5;
            if rise.abs() > walkable_rise {
                self.stair_offset = (self.stair_offset - rise).clamp(-24.0, 24.0);
            }
        }
        self.stair_offset *= (-STAIR_SMOOTHING * delta).exp();
        self.last_drawn = Some(body);

        let mut eye = body.eye() + sim::Vec3::Y * self.stair_offset;
        let aim = if self.watched == YOU {
            // Let corrections by the server glide as well.
            eye += self
                .online
                .as_ref()
                .map_or(sim::Vec3::ZERO, |o| o.link.correction);
            self.client.aim.turned(body.turn)
        } else {
            you.aim
        };
        // With the sights up, bullets go where the view points.
        let shown = self.client.tuning.camera_recoil;
        let shown = shown + (1.0 - shown) * body.sights;
        let view = aim.offset(you.punch() * shown);
        let mut roll = 0.0;
        if !you.is_alive() {
            // Slump to the floor.
            let since = (self.now.time - you.last_hurt.map_or(0.0, |h| h.at)) as f32;
            let fallen = 1.0 - (-7.0 * since.max(0.0)).exp();
            eye.y -= (body.eye_height - 12.0) * fallen;
            roll = 0.5 * fallen;
        }
        let basis = Basis::from_euler(EulerOrder::YXZ, Vector3::new(view.pitch, view.yaw, roll));

        // Between walls the view carries over exactly. Through floors and
        // ceilings it arrives tilted, and then swings upright.
        self.tilt = self
            .tilt
            .slerp(Quaternion::IDENTITY, 1.0 - (-LEVEL_OUT * delta).exp());
        self.slide *= (-LEVEL_OUT * delta).exp();
        if let Some((entry, exit)) = body.last_door.filter(|_| passed)
            && (entry.normal.y != 0.0 || exit.normal.y != 0.0)
        {
            let old = self.last_basis;
            let carry =
                |v: Vector3| to_godot(entry.carry_dir(&exit, sim::Vec3::new(v.x, v.y, v.z)));
            let arrived =
                Basis::from_cols(carry(old.col_a()), carry(old.col_b()), carry(old.col_c()));
            self.tilt = (basis.transposed() * arrived).get_quaternion().normalized();
            let slide = entry.carry_point(&exit, self.last_eye) - eye;
            self.slide = slide.clamp_length_max(60.0);
        }
        let basis = basis * Basis::from_quaternion(self.tilt);
        let eye = eye + self.slide;
        self.last_eye = eye;
        self.last_basis = basis;

        let mut camera = self.base().get_node_as::<Camera3D>("Camera");
        camera.set_transform(Transform3D::new(basis, to_meters(eye)));
    }
}

/// 0 is easy, 1 normal, 2 hard.
fn map_number(map: Map) -> Option<i32> {
    Map::BOMB.iter().position(|m| *m == map).map(|m| m as i32)
}

fn skill(level: u32) -> BotSkill {
    match level {
        0 => BotSkill::easy(),
        1 => BotSkill::default(),
        _ => BotSkill::hard(),
    }
}

/// Right, up and out of the wall, in meters.
fn portal_transform(portal: &Portal) -> Transform3D {
    let basis = Basis::from_cols(
        to_godot(portal.right()),
        to_godot(portal.up),
        to_godot(portal.normal),
    );
    Transform3D::new(basis, to_meters(portal.center))
}

/// Where a bullet went into wood and out again, each followed by the direction
/// that side faces.
fn wood_holes(shot: &Shot, world: &sim::World) -> PackedVector3Array {
    let mut holes = PackedVector3Array::new();
    for leg in &shot.legs {
        let length = leg.from.distance(leg.to);
        let dir = (leg.to - leg.from).normalize_or_zero();
        for part in world.wood_between(leg.from, leg.to) {
            let sides = [(part.enter, part.front), (part.leave, part.back)];
            for (at, normal) in sides {
                // Not where it started or ended inside.
                if normal != sim::Vec3::ZERO && at < length - 0.1 {
                    holes.push(to_meters(leg.from + dir * at));
                    holes.push(to_godot(normal));
                }
            }
        }
    }
    holes
}

/// The portal gun's model comes after all others.
fn thing_number(thing: Thing) -> i64 {
    match thing {
        Thing::Gun(gun, _) => gun_number(Some(gun)),
        Thing::PortalGun(_) => Gun::ALL.len() as i64,
    }
}

fn gun_number(gun: Option<Gun>) -> i64 {
    let place = |gun| Gun::ALL.iter().position(|g| *g == gun);
    gun.and_then(place).map_or(-1, |i| i as i64)
}

fn describe(shot: &Shot, world: &sim::World) -> VarDictionary {
    // Start and end of each straight piece; portals join them.
    let ends = shot.legs.iter().flat_map(|leg| [leg.from, leg.to]);
    let legs: PackedVector3Array = ends.map(to_meters).collect();
    let mut info = vdict! {
        "shooter" => shot.shooter as i64,
        "gun" => gun_number(Some(shot.gun)),
        // Bullets of the same shot count up from zero.
        "pellet" => shot.pellet as i64,
        // The rest of a bullet, behind someone it went through.
        "goes_on" => shot.goes_on(),
        "from" => to_meters(shot.from()),
        "to" => to_meters(shot.to()),
        "legs" => &legs,
        "holes" => &wood_holes(shot, world),
        "normal" => to_godot(shot.normal),
    };
    add_hit(&mut info, shot.hit);
    info
}

fn add_hit(info: &mut VarDictionary, hit: Option<Hit>) {
    let (mut target, mut fighter) = (-1, -1);
    match hit.map(|h| h.victim) {
        Some(Victim::Target(i)) => target = i as i64,
        Some(Victim::Fighter(i)) => fighter = i as i64,
        None => {}
    }
    info.set("target", target);
    info.set("fighter", fighter);
    info.set("part", hit.map_or("", |h| h.part.name()));
    info.set("damage", hit.map_or(0.0, |h| h.damage));
    info.set("killed", hit.is_some_and(|h| h.killed));
}

/// Adds up the movement of the mouse wheel. Many wheels report every notch you
/// feel as several small steps.
#[derive(Default)]
struct Wheel {
    /// In notches, and down is positive.
    turned: f32,
    moved: Option<Instant>,
    cycled: Option<Instant>,
}

impl Wheel {
    /// How many times something on the wheel is pressed by this event. For
    /// everything but the wheel that is always once.
    fn notches(&mut self, event: &Gd<InputEvent>) -> usize {
        let Ok(event) = event.clone().try_cast::<InputEventMouseButton>() else {
            return 1;
        };
        let way = match event.get_button_index() {
            MouseButton::WHEEL_DOWN => 1.0,
            MouseButton::WHEEL_UP => -1.0,
            _ => return 1,
        };
        // macOS reports how fast it turns instead.
        if !event.is_pressed() || cfg!(target_os = "macos") {
            return 1;
        }
        if self.moved.is_none_or(|at| at.elapsed() > WHEEL_RESTS) {
            self.turned = 0.0;
        }
        self.moved = Some(Instant::now());
        // Halfway through a notch it counts, so touching the wheel does nothing.
        self.turned += way * event.get_factor();
        let whole = (self.turned * way + 0.5).floor().max(0.0);
        self.turned -= whole * way;
        whole as usize
    }
}
