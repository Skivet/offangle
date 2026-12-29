//! Runs the real game and decides everything that matters.

use crate::ballot::{Ballot, YES};
use crate::clock::Clock;
use crate::delta;
use crate::protocol::*;
use sim::crew::Crew;
use sim::duel;
use sim::game::{Act, Hit, Input, Press, Trigger, step_with};
use sim::past::Past;
use sim::rounds::{Bomb, Phase};
use sim::sensor;
use sim::{BotSkill, Game, Level, Map, Shot, TICK, TICK_RATE, Tuning, Vec3};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::net::{IpAddr, SocketAddr};

/// Players who are silent for this long have left.
const TIMEOUT: u32 = 8 * TICK_RATE;
/// How long the final score stays up before the next match.
const PAUSE_AFTER_MATCH: u32 = 8 * TICK_RATE;
/// Snapshots kept to compute differences from.
const KEPT: usize = 128;
/// Inputs that may wait to be used.
const MAX_WAITING: usize = 64;
/// Tickets are valid for one to two of these.
const TICKET_TICKS: u32 = 10 * TICK_RATE;
/// Chat messages stay readable for this long, and so many at once.
const CHAT_TICKS: u32 = 10 * TICK_RATE;
const MAX_LINES: usize = 6;
/// Ticks between two messages of the same person. Faster ones wait.
const CHAT_PAUSE: u32 = TICK_RATE / 2;
/// Whoever asked for a vote can't ask again for this long.
const PROPOSE_PAUSE: u32 = 60 * TICK_RATE;
/// How many skins there are for the guns of bots.
const BOT_SKINS: usize = 3;
/// A real player sends one packet per tick; allow for bunching up.
const MAX_PACKETS_WAITING: u32 = 64;

const BOT_NAMES: [&str; 12] = [
    "Otis", "Moss", "Pixel", "Juno", "Brick", "Otter", "Vex", "Nacho", "Fern", "Turbo", "Echo",
    "Waffle",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Rounds {
        team_size: usize,
        first_to: u32,
        /// Everything but the pistol costs points.
        competitive: bool,
    },
    Deathmatch {
        fighters: usize,
        minutes: f64,
    },
}

#[derive(Clone)]
pub struct Settings {
    pub mode: Mode,
    /// Where to play bomb rounds, one after the other. At least one.
    pub maps: Vec<Map>,
    pub bots: BotSkill,
    /// Empty if everyone may join.
    pub password: String,
}

/// Wrong passwords before an address must wait, and for how long.
const MAX_FAILURES: u32 = 8;
const LOCK_TICKS: u32 = 60 * TICK_RATE;
/// Requests to join that are looked at per tick. A flood of them can keep
/// others from joining, but never disturbs the game.
const MAX_HELLOS: u32 = 32;
/// Ticks between looks at who could notice whom.
const LOOK_EVERY: u32 = 4;
/// Enemies stay known for this long after they were last in sight.
const KNOWN_TICKS: u32 = TICK_RATE / 2;
/// No click is believed to be older than this, in seconds.
const MAX_LEAD: f64 = 0.25;

struct Peer {
    address: SocketAddr,
    session: u64,
    seat: usize,
    /// Wants to be in the other team.
    moving: bool,
    /// Picked a team since they joined.
    settled: bool,
    /// How often they changed teams, and when they last did.
    moves: u32,
    moved_at: u32,
    name: String,
    /// Inputs to come, and when the player made them, by their clock.
    waiting: BTreeMap<u32, (Input, f64)>,
    clock: Clock,
    /// How long ago the inputs used now were made.
    lead: f32,
    /// When the oldest rescued click was made.
    rescued_at: Option<f64>,
    /// The number of the input for the next tick, once they started.
    next: Option<u32>,
    last: Input,
    /// Inputs that didn't arrive in time, and the clicks from those that came
    /// after all.
    missed: Vec<u32>,
    rescued: Input,
    early: i32,
    /// The latest snapshot they have.
    have: u32,
    sent: VecDeque<(u32, Vec<u8>)>,
    ping: f32,
    heard: u32,
    packets: u32,
    /// Until which tick each fighter is known to this player.
    known_until: Vec<u32>,
    /// The same for a bomb that someone dropped.
    bomb_until: u32,
    /// The dropped guns they have seen, which they may remember.
    seen_guns: Vec<u32>,
    /// Sensors of the other team this player saw or heard.
    seen_sensors: Vec<u32>,
    skin: u8,
    /// The number of their last chat message, and when it came.
    said: u32,
    said_at: u32,
    /// When they may ask for a vote again.
    may_propose: u32,
}

struct Said {
    id: u32,
    at: u32,
    session: u64,
    name: String,
    /// The team they were in, and whether only that one may read it.
    side: Option<usize>,
    team: bool,
    text: String,
}

pub struct Server {
    settings: Settings,
    map: Map,
    level: Level,
    tuning: Tuning,
    pub game: Game,
    crew: Crew,
    past: Past,
    pub tick: u32,
    match_number: u32,
    over_since: Option<u32>,
    ballot: Option<Ballot>,
    seed: u64,
    peers: Vec<Peer>,
    /// Shots of the last moments, with their tick.
    shots: VecDeque<(u32, Shot)>,
    /// Kills that became certain after the shot, and when.
    landed: Vec<(u32, (usize, Hit))>,
    chat: VecDeque<Said>,
    lines: u32,
    secret: RandomState,
    sessions: u64,
    hellos: u32,
    /// Wrong passwords by address, and when they are forgotten.
    failures: HashMap<IpAddr, (u32, u32)>,
    pub outgoing: Vec<(SocketAddr, Vec<u8>)>,
    /// What happened, for the console.
    pub news: Vec<String>,
}

fn new_game(settings: &Settings, map: Map, seed: u64) -> (Level, Game, Crew) {
    let level = map.load();
    let game = match settings.mode {
        Mode::Rounds {
            team_size,
            first_to,
            competitive,
        } => Game::bomb_rounds(&level, team_size, first_to, competitive),
        Mode::Deathmatch { fighters, minutes } => {
            Game::deathmatch(&level, fighters, minutes * 60.0)
        }
    };
    let crew = Crew::new(&level, &game, seed);
    (level, game, crew)
}

impl Server {
    pub fn new(mut settings: Settings, seed: u64) -> Self {
        if let Mode::Deathmatch { .. } = settings.mode {
            settings.maps = vec![Map::Yard];
        }
        let map = settings.maps[0];
        let (level, game, crew) = new_game(&settings, map, seed);
        let mut server = Self {
            settings,
            map,
            level,
            tuning: Tuning::default(),
            game,
            crew,
            past: Past::new(),
            tick: 1,
            match_number: 1,
            over_since: None,
            ballot: None,
            seed,
            peers: Vec::new(),
            shots: VecDeque::new(),
            landed: Vec::new(),
            chat: VecDeque::new(),
            lines: 0,
            secret: RandomState::new(),
            sessions: 0,
            hellos: 0,
            failures: HashMap::new(),
            outgoing: Vec::new(),
            news: Vec::new(),
        };
        server.think();
        server
    }

    /// Which fighter someone plays.
    pub fn seat_of(&self, address: SocketAddr) -> Option<usize> {
        let peer = self.peers.iter().find(|p| p.address == address);
        peer.map(|p| p.seat)
    }

    pub fn players(&self) -> usize {
        self.peers.len()
    }

    fn send(&mut self, address: SocketAddr, message: &FromServer) {
        self.outgoing.push((address, pack(message)));
    }

    /// Takes a packet that came `since` seconds after the last tick.
    pub fn receive(&mut self, address: SocketAddr, bytes: &[u8], since: f64) {
        let Some(message) = unpack::<FromPlayer>(bytes) else {
            return;
        };
        match message {
            FromPlayer::Hello {
                version,
                ticket,
                proof,
                name,
            } => {
                self.hellos += 1;
                if bytes.len() >= HELLO_SIZE && self.hellos <= MAX_HELLOS {
                    self.greet(address, version, ticket, proof, &name);
                }
            }
            FromPlayer::Play {
                session,
                have,
                first,
                inputs,
                times,
            } => {
                let at = (self.tick as f64 - 1.0) * TICK as f64 + since;
                let known = |p: &&mut Peer| p.address == address && p.session == session;
                match self.peers.iter_mut().find(known) {
                    Some(peer) => peer.listen(self.tick, at, have, first, inputs, times),
                    None => self.send(address, &FromServer::Refused(Refusal::Closed)),
                }
            }
            FromPlayer::Say {
                session,
                number,
                team,
                text,
            } => {
                let known = |p: &Peer| p.address == address && p.session == session;
                if let Some(index) = self.peers.iter().position(known) {
                    self.hear(index, number, team, &text);
                }
            }
            FromPlayer::Bye { session } => {
                let known = |p: &Peer| p.address == address && p.session == session;
                if let Some(index) = self.peers.iter().position(known) {
                    self.drop_peer(index, "left");
                }
            }
        }
    }

    /// Takes a chat message, unless it is a repeated one or comes too soon.
    fn hear(&mut self, index: usize, number: u32, team: bool, text: &str) {
        let peer = &mut self.peers[index];
        let soon = peer.said > 0 && self.tick - peer.said_at < CHAT_PAUSE;
        if number != peer.said + 1 || soon {
            return;
        }
        (peer.said, peer.said_at) = (number, self.tick);
        let text = clean_text(text, MAX_TEXT);
        if text.is_empty() {
            return;
        }
        let side = self.game.fighters[peer.seat].team;
        self.lines += 1;
        self.chat.push_back(Said {
            id: self.lines,
            at: self.tick,
            session: peer.session,
            name: peer.name.clone(),
            side,
            team: team && side.is_some(),
            text,
        });
    }

    /// What a player may read of the chat.
    fn chat_for(&self, peer: &Peer) -> Vec<Line> {
        let side = self.game.fighters[peer.seat].team;
        let lines = self.chat.iter().rev().filter_map(|said| {
            let yours = said.session == peer.session;
            let friend = yours || side.is_some() && said.side == side;
            (friend || !said.team).then(|| Line {
                id: said.id,
                name: said.name.clone(),
                yours,
                friend,
                team: said.team,
                text: said.text.clone(),
            })
        });
        let mut lines: Vec<Line> = lines.take(MAX_LINES).collect();
        lines.reverse();
        lines
    }

    fn ticket(&self, address: SocketAddr, period: u32) -> u64 {
        // Never zero, which stands for "no ticket yet".
        self.secret.hash_one((address, period)) | 1
    }

    fn greet(
        &mut self,
        address: SocketAddr,
        version: u64,
        ticket: u64,
        proof: [u8; 32],
        name: &str,
    ) {
        if version != crate::protocol::version() {
            return self.send(address, &FromServer::Refused(Refusal::OtherVersion));
        }
        let period = self.tick / TICKET_TICKS;
        let valid = [period, period.wrapping_sub(1)];
        if !valid.iter().any(|p| self.ticket(address, *p) == ticket) {
            let ticket = self.ticket(address, period);
            return self.send(address, &FromServer::Ticket(ticket));
        }
        // The answer may have been lost; give the same one again.
        if let Some(peer) = self.peers.iter().find(|p| p.address == address) {
            let session = peer.session;
            return self.send(address, &FromServer::Welcome { session });
        }
        if let Err(why) = self.check_password(address.ip(), ticket, proof) {
            return self.send(address, &FromServer::Refused(why));
        }
        let Some(seat) = self.free_seat() else {
            return self.send(address, &FromServer::Refused(Refusal::Full));
        };

        self.sessions += 1;
        let session = self.secret.hash_one((address, self.sessions, "session"));
        let name = self.unused_name(clean_name(name));
        self.news.push(format!("{name} joined from {address}"));
        self.crew.set_person(seat, true);
        self.peers.push(Peer {
            address,
            session,
            seat,
            moving: false,
            settled: false,
            moves: 0,
            moved_at: 0,
            name,
            waiting: BTreeMap::new(),
            clock: Clock::default(),
            lead: 0.0,
            rescued_at: None,
            next: None,
            last: Input::default(),
            missed: Vec::new(),
            rescued: Input::default(),
            early: 0,
            have: 0,
            sent: VecDeque::new(),
            ping: 0.0,
            heard: self.tick,
            packets: 0,
            known_until: vec![0; self.game.fighters.len()],
            bomb_until: 0,
            seen_guns: Vec::new(),
            seen_sensors: Vec::new(),
            skin: 0,
            said: 0,
            said_at: 0,
            may_propose: 0,
        });
        self.send(address, &FromServer::Welcome { session });
    }

    fn check_password(&mut self, ip: IpAddr, ticket: u64, proof: [u8; 32]) -> Result<(), Refusal> {
        if self.settings.password.is_empty() {
            return Ok(());
        }
        let tick = self.tick;
        self.failures.retain(|_, (_, until)| *until > tick);
        let failed = self.failures.get(&ip).map_or(0, |(count, _)| *count);
        if failed >= MAX_FAILURES {
            return Err(Refusal::Locked);
        }
        let right = crate::protocol::proof(&self.settings.password, ticket);
        // Takes equally long however much of it is right.
        let differences = right.iter().zip(&proof).fold(0, |d, (a, b)| d | (a ^ b));
        if differences == 0 {
            return Ok(());
        }
        self.failures.insert(ip, (failed + 1, tick + LOCK_TICKS));
        if failed + 1 == MAX_FAILURES {
            self.news.push(format!("{ip} is locked out for a minute"));
        }
        Err(Refusal::WrongPassword)
    }

    /// A bot's place in the team with the fewest people.
    fn free_seat(&self) -> Option<usize> {
        let team = |seat: usize| self.game.fighters[seat].team;
        let people = |seat: usize| {
            let mates = self.peers.iter().filter(|p| team(p.seat) == team(seat));
            mates.count()
        };
        let bots = (0..self.game.fighters.len()).filter(|&i| self.crew.is_bot(i));
        bots.min_by_key(|&seat| (people(seat), seat))
    }

    /// Whether this is a moment for changing teams. During a round, someone
    /// could look at one team's plans and then play for the other.
    fn is_between_rounds(&self) -> bool {
        let phase = self.game.rounds.as_ref().map(|r| r.phase);
        matches!(phase, Some(Phase::Freeze | Phase::Over))
    }

    /// Gives those who want to change teams a bot's place in the other one, or
    /// lets two of them trade. The first pick after joining doesn't wait for
    /// the end of the round.
    fn change_teams(&mut self) {
        let may_move = self.is_between_rounds();
        for index in 0..self.peers.len() {
            let peer = &self.peers[index];
            if !peer.moving || peer.settled && !may_move {
                continue;
            }
            let (from, team) = (peer.seat, self.game.fighters[peer.seat].team);
            let other_team = |seat: usize| self.game.fighters[seat].team != team;
            let seats = 0..self.game.fighters.len();
            let mut bots = seats.filter(|&i| self.crew.is_bot(i) && other_team(i));
            if let Some(to) = bots.next() {
                self.crew.set_person(from, false);
                self.crew.set_person(to, true);
                self.peers[index].move_to(to, self.tick);
            } else if may_move
                && let Some(partner) = (0..self.peers.len())
                    .find(|&i| self.peers[i].moving && other_team(self.peers[i].seat))
            {
                let to = self.peers[partner].seat;
                self.peers[partner].move_to(from, self.tick);
                self.peers[index].move_to(to, self.tick);
                let name = &self.peers[partner].name;
                self.news.push(format!("{name} changed teams"));
            } else {
                continue;
            }
            let name = &self.peers[index].name;
            self.news.push(format!("{name} changed teams"));
        }
        for peer in &mut self.peers {
            // Without a free place, the first pick waits like any other.
            peer.settled |= peer.moving;
        }
    }

    /// Asks everyone for a restart or another map, one thing at a time.
    fn propose(&mut self, index: usize, map: Option<Map>) {
        let peer = &mut self.peers[index];
        let offered = map.is_none_or(|map| self.settings.maps.contains(&map));
        let busy = self.ballot.is_some() || self.game.is_over();
        if !offered || busy || self.tick < peer.may_propose {
            return;
        }
        peer.may_propose = self.tick + PROPOSE_PAUSE;
        let about = map.map_or(About::Restart, About::Map);
        let name = peer.name.clone();
        self.news.push(match map {
            Some(map) => format!("{name} asks for {}", map.name()),
            None => format!("{name} asks for a restart"),
        });
        self.ballot = Some(Ballot::propose(about, peer.session, name, self.tick));
    }

    /// The maps, beginning with the one that follows this one.
    fn maps_to_come(&self) -> Vec<Map> {
        let mut maps = self.settings.maps.clone();
        let now = maps.iter().position(|map| *map == self.map);
        let next = now.map_or(0, |at| at + 1) % maps.len();
        maps.rotate_left(next);
        maps
    }

    /// Once a match is over, people choose the next map, and then it starts.
    fn after_match(&mut self) {
        let begins = self.over_since.is_none();
        let over_since = *self.over_since.get_or_insert(self.tick);
        // What was already decided still happens.
        let decided = self.ballot.as_ref().is_some_and(|b| b.passed());
        if begins && !decided {
            let maps = self.maps_to_come();
            self.ballot = (maps.len() > 1).then(|| Ballot::next_map(maps, self.tick));
        }
        if self.ballot.is_none() && self.tick - over_since > PAUSE_AFTER_MATCH {
            self.start_match(self.map);
        }
    }

    /// Counts the votes and does what they decided.
    fn count_votes(&mut self) {
        let Some(ballot) = &mut self.ballot else {
            return;
        };
        let people: Vec<u64> = self.peers.iter().map(|p| p.session).collect();
        if let Some(option) = ballot.decide(&people, self.tick) {
            self.news.push(match ballot.about {
                About::NextMap => format!("next map: {}", ballot.maps[option as usize].name()),
                _ if option == YES => "the vote passed".into(),
                _ => "the vote failed".into(),
            });
        }
        let Some((option, mut at)) = ballot.result else {
            return;
        };
        if let (About::NextMap, Some(over)) = (ballot.about, self.over_since) {
            // The final score stays up for a while, however fast they vote.
            at = at.max(over + PAUSE_AFTER_MATCH);
        }
        if self.tick < at {
            return;
        }
        let map = match ballot.about {
            About::NextMap => Some(ballot.maps[option as usize]),
            About::Restart => Some(self.map),
            About::Map(map) => Some(map),
        };
        let happens = ballot.about == About::NextMap || option == YES;
        self.ballot = None;
        if let Some(map) = map.filter(|_| happens) {
            self.start_match(map);
        }
    }

    fn unused_name(&self, wanted: String) -> String {
        let taken = |name: &str| self.peers.iter().any(|p| p.name == name);
        let numbered = (2..).map(|n| format!("{wanted} {n}"));
        std::iter::once(wanted.clone())
            .chain(numbered)
            .find(|name| !taken(name))
            .expect("endless names")
    }

    fn drop_peer(&mut self, index: usize, why: &str) {
        let peer = self.peers.remove(index);
        self.crew.set_person(peer.seat, false);
        self.news.push(format!("{} {why}", peer.name));
        self.send(peer.address, &FromServer::Refused(Refusal::Closed));
    }

    /// Tells everyone that the server is closing.
    pub fn close(&mut self) {
        while !self.peers.is_empty() {
            self.drop_peer(0, "was disconnected");
        }
    }

    /// Advances the game by one tick. Call `TICK_RATE` times per second.
    pub fn advance(&mut self) {
        while let Some(index) = self
            .peers
            .iter()
            .position(|p| self.tick.wrapping_sub(p.heard) > TIMEOUT)
        {
            self.drop_peer(index, "timed out");
        }

        self.hellos = 0;
        let mut people = vec![Input::default(); self.game.fighters.len()];
        let mut wishes = Vec::new();
        for (index, peer) in self.peers.iter_mut().enumerate() {
            people[peer.seat] = peer.next_input(&self.game, self.tick);
            for press in &people[peer.seat].presses {
                match press.act {
                    Act::Call(site) => {
                        self.crew.call(peer.seat, site, &self.level, &self.game);
                    }
                    Act::ChangeTeam(change) if self.game.rounds.is_some() => {
                        peer.moving = change;
                        peer.settled |= !change;
                    }
                    Act::Skin(skin) => peer.skin = skin,
                    Act::Propose(map) => wishes.push((index, map)),
                    Act::Vote(option) => {
                        if let Some(ballot) = &mut self.ballot {
                            ballot.vote(peer.session, option);
                        }
                    }
                    _ => {}
                }
            }
        }
        for (index, map) in wishes {
            self.propose(index, map);
        }
        if !self.game.is_over() {
            let inputs = self.crew.inputs(|who| std::mem::take(&mut people[who]));
            let (level, tuning, past) = (&self.level, &self.tuning, &self.past);
            let (game, shots) = step_with(level, tuning, &self.game, &inputs, past, TICK);
            self.game = game;
            self.game.end_tick(&self.level);
            self.shots.extend(shots.into_iter().map(|s| (self.tick, s)));
            let landed = self.game.landed.iter();
            self.landed.extend(landed.map(|hit| (self.tick, *hit)));
            self.think();
        } else {
            self.after_match();
        }
        self.count_votes();
        self.change_teams();
        let oldest = self.tick.saturating_sub(KEPT as u32);
        self.shots.retain(|(tick, _)| *tick >= oldest);
        self.landed.retain(|(tick, _)| *tick >= oldest);
        let now = self.tick;
        self.chat.retain(|said| now - said.at < CHAT_TICKS);

        for index in 0..self.peers.len() {
            if (self.tick + index as u32).is_multiple_of(LOOK_EVERY) {
                self.look_around(index);
                self.look_for_guns(index);
                self.look_for_sensors(index);
            }
            self.send_snapshot(index);
        }
        self.tick += 1;
    }

    fn think(&mut self) {
        self.past.record(&self.game);
        let (level, tuning, bots) = (&self.level, &self.tuning, &self.settings.bots);
        self.crew.think(level, tuning, bots, &self.game);
    }

    fn start_match(&mut self, map: Map) {
        self.seed = self.seed.wrapping_add(1);
        self.match_number += 1;
        self.over_since = None;
        self.shots.clear();
        self.landed.clear();
        self.past = Past::new();
        self.map = map;
        (self.level, self.game, self.crew) = new_game(&self.settings, map, self.seed);
        for peer in &self.peers {
            self.crew.set_person(peer.seat, true);
        }
        for peer in &mut self.peers {
            peer.known_until.fill(0);
            peer.bomb_until = 0;
            peer.seen_guns.clear();
            peer.seen_sensors.clear();
        }
        self.think();
        let name = map.name();
        self.news
            .push(format!("match {} started on {name}", self.match_number));
    }

    /// Finds out which enemies a player could notice.
    fn look_around(&mut self, index: usize) {
        let (game, world) = (&self.game, &self.level.world);
        let seat = self.peers[index].seat;
        let eyes = self.eyes_of(seat);
        // Working these out for each enemy again would be slow.
        let spots: Vec<_> = eyes.iter().map(|&who| game.eyes(world, who)).collect();
        let watchers = || eyes.iter().zip(&spots);
        for other in 0..game.fighters.len() {
            if game.are_enemies(seat, other)
                && watchers().any(|(&who, eyes)| game.could_notice(world, who, eyes, other))
            {
                self.peers[index].known_until[other] = self.tick + KNOWN_TICKS;
            }
        }
        if let Some(Bomb::Dropped { pos, .. }) = game.rounds.as_ref().map(|r| r.bomb) {
            let points = [pos + Vec3::Y * 2.0, pos + Vec3::Y * 10.0];
            if eyes.iter().any(|&eye| game.could_see(world, eye, &points)) {
                self.peers[index].bomb_until = self.tick + KNOWN_TICKS;
            }
        }
    }

    /// Finds out which dropped guns a player has seen. Only new ones need
    /// looking for.
    fn look_for_guns(&mut self, index: usize) {
        let (game, world) = (&self.game, &self.level.world);
        let eyes = self.eyes_of(self.peers[index].seat);
        let mut seen = std::mem::take(&mut self.peers[index].seen_guns);
        seen.retain(|id| game.loose.iter().any(|l| l.id == *id));
        for loose in &game.loose {
            let points = [loose.pos + Vec3::Y * 2.0, loose.pos + Vec3::Y * 10.0];
            let sees = |eye: &usize| game.could_see(world, *eye, &points);
            if !seen.contains(&loose.id) && eyes.iter().any(sees) {
                seen.push(loose.id);
            }
        }
        self.peers[index].seen_guns = seen;
    }

    /// The same for sensors, which can also be heard when they beep.
    fn look_for_sensors(&mut self, index: usize) {
        let (game, world) = (&self.game, &self.level.world);
        let eyes = self.eyes_of(self.peers[index].seat);
        let mut seen = std::mem::take(&mut self.peers[index].seen_sensors);
        seen.retain(|id| game.sensors.iter().any(|s| s.id == *id));
        for sensor in &game.sensors {
            let points = [sensor.pos + sensor.normal * 2.0];
            let beeps = sensor.count(game.time, 0.5) > 0;
            let notices = |eye: &usize| {
                let away = game.fighters[*eye].body.eye().distance(sensor.pos);
                beeps && away < sensor::RANGE || game.could_see(world, *eye, &points)
            };
            if !seen.contains(&sensor.id) && eyes.iter().any(notices) {
                seen.push(sensor.id);
            }
        }
        self.peers[index].seen_sensors = seen;
    }

    /// The dead look through the eyes of their teammates.
    fn eyes_of(&self, seat: usize) -> Vec<usize> {
        let game = &self.game;
        let you = &game.fighters[seat];
        (0..game.fighters.len())
            .filter(|&i| i == seat || !you.is_alive() && !game.are_enemies(seat, i))
            .filter(|&i| i == seat || game.fighters[i].is_alive())
            .collect()
    }

    /// The game as a player may know it.
    fn view_of(&self, peer: &Peer) -> Game {
        let mut game = self.game.clone();
        for other in 0..game.fighters.len() {
            if self.game.are_enemies(peer.seat, other) {
                let hidden = peer.known_until[other] <= self.tick;
                game.fighters[other].conceal(hidden);
            }
        }
        let knows = self.game.knows_damage(peer.seat);
        for (who, fighter) in game.fighters.iter_mut().enumerate() {
            if who != peer.seat || !knows {
                fighter.dealt.clear();
            }
        }
        // Your own is there at once, or it would vanish for a moment.
        game.loose
            .retain(|l| l.by == peer.seat || peer.seen_guns.contains(&l.id));
        game.sensors.retain(|s| {
            !self.game.are_enemies(peer.seat, s.owner) || peer.seen_sensors.contains(&s.id)
        });
        game.marks
            .retain(|m| !self.game.are_enemies(peer.seat, m.by));
        let attacks = self.game.is_attacker(peer.seat);
        if let Some(rounds) = game.rounds.as_mut().filter(|_| !attacks) {
            let hidden = match rounds.bomb {
                Bomb::Carried(_) => true,
                Bomb::Dropped { .. } => peer.bomb_until <= self.tick,
                _ => false,
            };
            if hidden {
                rounds.bomb = Bomb::Hidden;
            }
        }
        game.seen_by(peer.seat)
    }

    fn send_snapshot(&mut self, index: usize) {
        let peer = &self.peers[index];
        let seat = peer.seat;
        // They have everything up to and including `have`.
        let missed = self.shots.iter().filter(|(tick, _)| *tick > peer.have);
        let landed = self.landed.iter().filter(|(tick, _)| *tick > peer.have);
        let snapshot = Snapshot {
            match_number: self.match_number,
            map: self.map,
            moves: peer.moves,
            moving: peer.moving,
            confirmed: peer.next.map_or(0, |next| next.wrapping_sub(1)),
            early: peer.early,
            players: self.player_list(seat),
            intel: self.crew.intel(seat, &self.level, &self.game).seen_by(seat),
            game: self.view_of(peer),
            shots: missed.map(|(tick, s)| (*tick, s.seen_by(seat))).collect(),
            landed: landed
                .map(|(tick, hit)| (*tick, duel::seen_by(hit, seat)))
                .collect(),
            said: peer.said,
            chat: self.chat_for(peer),
            maps: self.settings.maps.clone(),
            vote: self
                .ballot
                .as_ref()
                .map(|b| b.info(peer.session, self.peers.len(), self.tick)),
        };
        let bytes = pack(&snapshot);

        let base = peer.sent.iter().find(|(tick, _)| *tick == peer.have);
        let (base, old) = base.map_or((0, &[][..]), |(tick, old)| (*tick, &old[..]));
        let change = delta::encode(old, &bytes);
        let pieces = change.chunks(MAX_PACKET - 48);
        let (session, tick, parts) = (peer.session, self.tick, pieces.len());
        let messages: Vec<_> = pieces
            .enumerate()
            .map(|(part, bytes)| FromServer::Part {
                session,
                tick,
                base,
                part: part as u8,
                parts: parts as u8,
                bytes: bytes.to_vec(),
            })
            .collect();
        let address = peer.address;
        // Without a common base the whole game is sent. If even that doesn't
        // fit, something is badly wrong with it.
        if parts <= u8::MAX as usize {
            for message in &messages {
                self.send(address, message);
            }
        }
        let peer = &mut self.peers[index];
        peer.sent.push_back((tick, bytes));
        if peer.sent.len() > KEPT {
            peer.sent.pop_front();
        }
    }

    /// Everyone's name, as seen by the player in this seat.
    fn player_list(&self, seat: usize) -> Vec<PlayerInfo> {
        let mut players: Vec<PlayerInfo> = (0..self.game.fighters.len())
            .map(|i| match self.peers.iter().find(|p| p.seat == i) {
                Some(peer) => PlayerInfo {
                    name: peer.name.clone(),
                    bot: false,
                    ping: peer.ping as u16,
                    skin: peer.skin,
                },
                None => PlayerInfo {
                    name: BOT_NAMES[i % BOT_NAMES.len()].into(),
                    bot: true,
                    ping: 0,
                    skin: (i % BOT_SKINS) as u8,
                },
            })
            .collect();
        players.swap(0, seat);
        players
    }
}

impl Peer {
    /// Takes another seat. Inputs made for the old one don't count any more.
    fn move_to(&mut self, seat: usize, now: u32) {
        self.seat = seat;
        self.moving = false;
        self.settled = true;
        self.moves += 1;
        self.moved_at = now;
        self.waiting.clear();
        self.next = None;
        self.last = Input::default();
        self.missed.clear();
        self.rescued = Input::default();
        self.rescued_at = None;
        self.known_until.fill(0);
        self.bomb_until = 0;
        self.seen_guns.clear();
        self.seen_sensors.clear();
    }

    /// Takes inputs that arrived `at`, in seconds since the server started.
    fn listen(
        &mut self,
        now: u32,
        at: f64,
        have: u32,
        first: u32,
        inputs: Vec<Input>,
        times: Times,
    ) {
        self.packets += 1;
        let too_many = self.packets > MAX_PACKETS_WAITING || inputs.len() > MAX_REPEATS;
        if too_many || !times.is_sane() || !inputs.iter().all(Input::is_sane) {
            return;
        }
        self.heard = now;
        if have > self.have && have < now {
            self.have = have;
            let round_trip = (now - have) as f32 * TICK * 1000.0;
            self.ping += (round_trip - self.ping) * 0.05;
        }
        if have > 0 && have < now {
            let sent = have as f64 * TICK as f64;
            self.clock.measure(at, times.now, sent, times.kept as f64);
        }
        if self.have < self.moved_at {
            return;
        }
        let count = inputs.len() as u32;
        for (number, input) in (first..first.saturating_add(count)).zip(inputs) {
            // When this input began.
            let later = (count - (number - first)) as f64 * TICK as f64;
            let made = times.now - times.age as f64 - later;
            match self.next {
                // Too late, but a click must not get lost.
                Some(next) if number < next => {
                    // Inputs arrive several times; count each click once.
                    if let Some(index) = self.missed.iter().position(|m| *m == number) {
                        self.missed.remove(index);
                        self.rescue(input, made);
                    }
                }
                _ => {
                    self.waiting.entry(number).or_insert((input, made));
                }
            }
        }
        while self.waiting.len() > MAX_WAITING {
            self.waiting.pop_last();
        }
    }

    fn rescue(&mut self, late: Input, made: f64) {
        if let Some(click) = late.trigger.filter(|t| t.click_aim.is_some()) {
            self.rescued_at.get_or_insert(made + click.from as f64);
        }
        self.rescued.shown |= late.shown;
        let presses = late.presses.iter().map(|p| Press { at: 0.0, ..*p });
        self.rescued.presses.extend(presses);
        let clicked = late.trigger.filter(|t| t.click_aim.is_some());
        self.rescued.trigger = self.rescued.trigger.or(clicked);
        self.rescued.reload |= late.reload;
        self.rescued.movement.jump_pressed |= late.movement.jump_pressed;
    }

    /// Adds rescued clicks to the input that is about to be used.
    fn with_rescued(&mut self, mut input: Input, tick: u32) -> Input {
        if let Some(made) = self.rescued_at.take() {
            self.lead_at(tick, made);
        }
        input.lead = self.lead;
        let rescued = std::mem::take(&mut self.rescued);
        input.presses.splice(0..0, rescued.presses);
        input.reload |= rescued.reload;
        input.shown |= rescued.shown;
        input.movement.jump_pressed |= rescued.movement.jump_pressed;
        if let Some(click) = rescued.trigger {
            let until = input.trigger.map_or(0.0, |t| t.until);
            input.trigger = Some(Trigger {
                from: 0.0,
                until,
                ..click
            });
        }
        input
    }

    /// Works out how long before this tick something was done.
    fn lead_at(&mut self, tick: u32, made: f64) {
        if let Some(made) = self.clock.here(made) {
            let lead = tick as f64 * TICK as f64 - made;
            self.lead = lead.clamp(0.0, MAX_LEAD) as f32;
        }
    }

    /// The input for this tick. If it hasn't arrived, the last one goes on.
    fn next_input(&mut self, game: &Game, tick: u32) -> Input {
        self.packets = self.packets.saturating_sub(2);
        let Some(next) = self.next else {
            // Begin with a small reserve.
            if self.waiting.len() >= 3 {
                self.next = self.waiting.keys().next().copied();
                return self.next_input(game, tick);
            }
            return Input {
                aims: vec![(0.0, game.fighters[self.seat].aim)],
                ..Input::default()
            };
        };
        self.next = Some(next.wrapping_add(1));
        let newest = self.waiting.keys().last();
        self.early = newest.map_or(self.early.min(0) - 1, |n| (*n).saturating_sub(next) as i32);
        if let Some((input, made)) = self.waiting.remove(&next) {
            self.lead_at(tick, made);
            self.last = Input {
                presses: Vec::new(),
                reload: false,
                trigger: input.trigger.filter(|t| t.until == f32::INFINITY),
                ..input.clone()
            };
            if let Some(trigger) = &mut self.last.trigger {
                (trigger.from, trigger.click_aim) = (0.0, None);
            }
            self.last.movement.jump_pressed = false;
            return self.with_rescued(input, tick);
        }
        self.missed.push(next);
        if self.missed.len() > 32 {
            self.missed.remove(0);
        }
        let input = self.last.clone();
        // Someone who is gone shouldn't keep running or firing.
        if self.early < -16 {
            self.last.trigger = None;
            self.last.movement.forward = 0.0;
            self.last.movement.side = 0.0;
        }
        self.last.sees = self.last.sees.map(|t| t + TICK as f64);
        self.with_rescued(input, tick)
    }
}
