//! A player's connection to a server.

use crate::delta;
use crate::pace::Pace;
use crate::protocol::*;
use sim::game::{Hit, Input, Shot, Victim, YOU};
use sim::grenade::Smoke;
use sim::{Client, Game, Keys, Map, TICK, Vec3};
use std::collections::{BTreeMap, VecDeque};

const RETRY_SECONDS: f64 = 0.4;
/// Chat messages are repeated this often until the server has them, and no
/// more than this many wait.
const SAY_SECONDS: f64 = 0.15;
const MAX_SAYING: usize = 5;
/// Give up when nothing was heard for this long.
const TIMEOUT: f64 = 8.0;
/// Snapshots kept to understand differences.
const KEPT: usize = 128;
/// How often inputs are repeated that don't fit into one packet.
const BURST_REPEATS: u32 = 4;
/// Inputs the server should have in reserve, in seconds.
const INPUT_RESERVE: f64 = TICK as f64;
/// How far behind the newest snapshot the others are shown at least.
const VIEW_RESERVE: f64 = 0.4 * TICK as f64;
/// Corrections fade out at this rate per second, instead of jerking the view.
const FADE: f32 = 14.0;
/// Larger ones aren't hidden.
const MAX_FADE: f32 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Playing,
    Refused(Refusal),
    /// The server doesn't answer.
    Lost,
}

/// One frame of an online game.
pub struct Frame {
    pub now: Game,
    pub shots: Vec<Shot>,
    /// Hits the server confirmed: shooter and details.
    pub hits: Vec<(usize, Hit)>,
    /// A new match started, maybe on another map, or you changed teams.
    pub new_match: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// Round trip in milliseconds.
    pub ping: f32,
    /// How far in the past the others are shown, in milliseconds.
    pub view_delay: f32,
    /// How often the server moved you by more than an inch.
    pub corrections: u32,
    /// Bytes received and sent so far.
    pub received: u64,
    pub sent: u64,
    /// Snapshots received, and those that never arrived.
    pub snapshots: u32,
    pub lost: u32,
}

struct Pieces {
    base: u32,
    parts: Vec<Option<Vec<u8>>>,
}

pub struct Link {
    name: String,
    password: String,
    pub status: Status,
    ticket: u64,
    session: u64,
    /// Seconds since the start, by the player's clock.
    now: f64,
    heard: f64,
    retry_at: f64,

    /// Snapshots in pieces, and whole ones as bytes.
    pieces: BTreeMap<u32, Pieces>,
    raw: VecDeque<(u32, Vec<u8>)>,
    have: u32,
    have_since: f64,
    latest: Option<Snapshot>,
    is_new: bool,
    match_number: u32,
    moves: u32,
    /// Smokes don't change, so their shape is worked out only once.
    smokes: Vec<Smoke>,

    unconfirmed: VecDeque<(u32, Input)>,
    next_input: u32,
    /// The first of many inputs made at once, and how often to repeat them.
    burst: (u32, u32),
    input_pace: Pace,
    view_pace: Pace,
    /// Shots of others that will be shown when the view gets there.
    upcoming: VecDeque<(f64, Shot)>,
    shots_until: u32,
    hits: Vec<(usize, Hit)>,

    /// Chat messages the server doesn't have yet: whether only for the team,
    /// and the text. The first has the number after `said`.
    saying: VecDeque<(bool, String)>,
    said: u32,
    say_at: f64,
    read: u32,

    /// Where the view still is, compared to where you really are.
    pub correction: Vec3,
    pub stats: Stats,
    pub outgoing: Vec<Vec<u8>>,
}

impl Link {
    pub fn new(name: &str, password: &str) -> Self {
        Self {
            name: clean_name(name),
            password: password.into(),
            status: Status::Connecting,
            ticket: 0,
            session: 0,
            now: 0.0,
            heard: 0.0,
            retry_at: 0.0,
            pieces: BTreeMap::new(),
            raw: VecDeque::new(),
            have: 0,
            have_since: 0.0,
            latest: None,
            is_new: false,
            match_number: 0,
            moves: 0,
            smokes: Vec::new(),
            unconfirmed: VecDeque::new(),
            next_input: 1,
            burst: (0, 0),
            input_pace: Pace::new(INPUT_RESERVE, 0.03),
            view_pace: Pace::new(VIEW_RESERVE, 0.08),
            upcoming: VecDeque::new(),
            shots_until: 0,
            hits: Vec::new(),
            saying: VecDeque::new(),
            said: 0,
            say_at: 0.0,
            read: 0,
            correction: Vec3::ZERO,
            stats: Stats::default(),
            outgoing: Vec::new(),
        }
    }

    pub fn players(&self) -> &[PlayerInfo] {
        self.latest.as_ref().map_or(&[], |s| &s.players)
    }

    /// Whether you will change teams as soon as possible.
    pub fn is_moving(&self) -> bool {
        self.latest.as_ref().is_some_and(|s| s.moving)
    }

    /// Where the match is.
    pub fn map(&self) -> Option<Map> {
        self.latest.as_ref().map(|s| s.map)
    }

    /// The maps of the server, in their order.
    pub fn maps(&self) -> &[Map] {
        self.latest.as_ref().map_or(&[], |s| &s.maps)
    }

    /// What people vote about at the moment.
    pub fn vote(&self) -> Option<&VoteInfo> {
        self.latest.as_ref().and_then(|s| s.vote.as_ref())
    }

    /// Sends a chat message, to everyone or only to the team.
    pub fn say(&mut self, team: bool, text: &str) {
        let text = clean_text(text, MAX_TEXT);
        if !text.is_empty() && self.saying.len() < MAX_SAYING {
            self.saying.push_back((team, text));
        }
    }

    /// Chat messages that weren't returned before.
    pub fn new_lines(&mut self) -> Vec<Line> {
        let chat = self.latest.as_ref().map_or(&[][..], |s| &s.chat);
        let new: Vec<Line> = chat.iter().filter(|l| l.id > self.read).cloned().collect();
        self.read = new.last().map_or(self.read, |l| l.id);
        new
    }

    fn send_chat(&mut self) {
        if let Some(latest) = &self.latest {
            while self.said < latest.said && !self.saying.is_empty() {
                self.said += 1;
                self.saying.pop_front();
            }
        }
        if self.now < self.say_at {
            return;
        }
        if let Some((team, text)) = self.saying.front().cloned() {
            self.say_at = self.now + SAY_SECONDS;
            self.send(&FromPlayer::Say {
                session: self.session,
                number: self.said + 1,
                team,
                text,
            });
        }
    }

    fn send(&mut self, message: &FromPlayer) {
        let mut bytes = pack(message);
        if matches!(message, FromPlayer::Hello { .. }) {
            bytes.resize(HELLO_SIZE, 0);
        }
        self.stats.sent += bytes.len() as u64;
        self.outgoing.push(bytes);
    }

    fn greet(&mut self) {
        self.retry_at = self.now + RETRY_SECONDS;
        self.send(&FromPlayer::Hello {
            version: version(),
            ticket: self.ticket,
            proof: proof(&self.password, self.ticket),
            name: self.name.clone(),
        });
    }

    pub fn leave(&mut self) {
        let session = self.session;
        // Several times, as nobody confirms it.
        for _ in 0..3 {
            self.send(&FromPlayer::Bye { session });
        }
    }

    pub fn receive(&mut self, bytes: &[u8]) {
        let Some(message) = unpack::<FromServer>(bytes) else {
            return;
        };
        self.stats.received += bytes.len() as u64;
        let connecting = self.status == Status::Connecting;
        match message {
            FromServer::Ticket(ticket) if connecting && self.ticket != ticket => {
                self.ticket = ticket;
                self.greet();
            }
            FromServer::Welcome { session } if connecting => {
                self.session = session;
                self.status = Status::Playing;
                self.heard = self.now;
            }
            FromServer::Refused(why) if connecting || self.status == Status::Playing => {
                self.status = Status::Refused(why);
            }
            FromServer::Part {
                session,
                tick,
                base,
                part,
                parts,
                bytes,
            } if session == self.session && self.status == Status::Playing => {
                self.heard = self.now;
                self.take_part(tick, base, part as usize, parts as usize, bytes);
            }
            _ => {}
        }
    }

    fn take_part(&mut self, tick: u32, base: u32, part: usize, parts: usize, bytes: Vec<u8>) {
        if tick <= self.have {
            return;
        }
        let pieces = self.pieces.entry(tick).or_insert_with(|| Pieces {
            base,
            parts: vec![None; parts],
        });
        if let Some(place) = pieces.parts.get_mut(part) {
            *place = Some(bytes);
        }
        if pieces.base != base || pieces.parts.iter().any(Option::is_none) {
            // Waiting for the rest. Forget what will never be completed.
            while self.pieces.len() > 8 {
                self.pieces.pop_first();
            }
            return;
        }

        let pieces = self.pieces.remove(&tick).expect("just completed");
        let change = pieces
            .parts
            .into_iter()
            .flatten()
            .flatten()
            .collect::<Vec<u8>>();
        let old = match pieces.base {
            0 => &[][..],
            base => match self.raw.iter().find(|(tick, _)| *tick == base) {
                Some((_, old)) => old,
                None => return,
            },
        };
        let Some(raw) = delta::decode(old, &change) else {
            return;
        };
        let Some(snapshot) = unpack::<Snapshot>(&raw) else {
            return;
        };
        if self.have > 0 {
            self.stats.lost += tick - self.have - 1;
        }
        self.stats.snapshots += 1;
        self.have = tick;
        self.pieces.retain(|t, _| *t > tick);
        self.raw.push_back((tick, raw));
        if self.raw.len() > KEPT {
            self.raw.pop_front();
        }

        // Clicks shown as hits must never be missed, so look at every
        // snapshot, even if another one replaces it before the next frame.
        for (at, shot) in &snapshot.shots {
            if *at <= self.shots_until {
                continue;
            }
            if let Some(
                hit @ Hit {
                    victim: Victim::Fighter(_),
                    ..
                },
            ) = shot.hit
            {
                self.hits.push((shot.shooter, hit));
            }
            if shot.shooter != YOU {
                let time = snapshot.game.time - (tick - at) as f64 * TICK as f64;
                self.upcoming.push_back((time, shot.clone()));
            }
        }
        let landed = snapshot.landed.iter();
        let new = landed.filter(|(at, _)| *at > self.shots_until);
        self.hits.extend(new.map(|(_, hit)| *hit));
        self.shots_until = tick;
        self.input_pace.measure(snapshot.early as f64 * TICK as f64);
        self.latest = Some(snapshot);
        self.is_new = true;
    }

    /// Runs one frame of the game. `client` is replaced when a match starts.
    /// Before the first snapshot there is nothing to show.
    pub fn advance(&mut self, client: &mut Client, delta: f32, keys: Keys) -> Option<Frame> {
        self.now += delta as f64;
        if self.status == Status::Connecting && self.now >= self.retry_at {
            self.greet();
        }
        let waiting = matches!(self.status, Status::Connecting | Status::Playing);
        if waiting && self.now - self.heard > TIMEOUT {
            self.status = Status::Lost;
        }
        if self.status != Status::Playing {
            return None;
        }
        self.latest.as_ref()?;

        let mut new_match = false;
        if std::mem::take(&mut self.is_new) {
            self.have_since = self.now;
            new_match = self.apply_snapshot(client);
        }
        let online = client.online.as_mut()?;
        let newest = online.past.newest()?;
        let margin = newest - online.view;
        if margin.abs() > 0.25 {
            // Far off, such as at the start or after a break.
            online.view = newest - 2.0 * TICK as f64;
        } else {
            self.view_pace.measure(margin);
        }
        self.view_pace.pass(delta as f64);
        self.input_pace.pass(delta as f64);
        // A falling margin means the view must slow down.
        online.view += delta as f64 * (2.0 - self.view_pace.rate);
        self.stats.view_delay = ((newest - online.view) * 1000.0) as f32;
        let view = online.view;

        let speed = self.input_pace.rate as f32;
        let (mut now, mut shots) = client.advance(delta * speed, keys);
        self.send_inputs(client, delta);
        self.send_chat();
        self.show_others(client, &mut now, view);
        self.correction *= (-FADE * delta).exp();

        while self
            .upcoming
            .front()
            .is_some_and(|(time, _)| *time <= view + TICK as f64)
        {
            let (_, mut shot) = self.upcoming.pop_front().expect("just seen");
            // Reported separately, so it isn't counted twice.
            if let Some(hit) = &mut shot.hit {
                (hit.damage, hit.killed) = (0.0, false);
            }
            shots.push(shot);
        }
        Some(Frame {
            now,
            shots,
            hits: std::mem::take(&mut self.hits),
            new_match,
        })
    }

    /// Returns whether this is a new match.
    fn apply_snapshot(&mut self, client: &mut Client) -> bool {
        let snapshot = self.latest.as_ref().expect("called with a snapshot");
        let mut game = snapshot.game.clone();
        let confirmed = snapshot.confirmed;

        let moved_seat = snapshot.moves != self.moves;
        let new_match = snapshot.match_number != self.match_number || moved_seat;
        if moved_seat {
            // The server only wants inputs made for the new place.
            self.moves = snapshot.moves;
            self.unconfirmed.clear();
        }
        if new_match {
            self.match_number = snapshot.match_number;
            self.smokes.clear();
            self.upcoming.clear();
            self.correction = Vec3::ZERO;
            *client = Client::online(snapshot.map.load(), game.clone());
        }
        for smoke in &mut game.smokes {
            match self.smokes.iter().find(|s| s.id == smoke.id) {
                Some(known) => smoke.cloud = known.cloud.clone(),
                None => {
                    smoke.refill(&client.level.world);
                    self.smokes.push(smoke.clone());
                }
            }
        }
        self.smokes
            .retain(|s| game.smokes.iter().any(|g| g.id == s.id));
        client.intel = snapshot.intel.clone();
        if let Some(you) = snapshot.players.first() {
            self.stats.ping = you.ping as f32;
        }

        if let Some(online) = &mut client.online {
            online.past.record(&game);
        }
        while self
            .unconfirmed
            .front()
            .is_some_and(|(n, _)| *n <= confirmed)
        {
            self.unconfirmed.pop_front();
        }
        // After a long break the server is ahead; catch up at once.
        if confirmed >= self.next_input {
            self.next_input = confirmed + 3;
        }
        let moved = client.reconcile(game, self.unconfirmed.iter().map(|(_, input)| input));
        if moved.length() > 1.0 {
            self.stats.corrections += 1;
        }
        self.correction -= moved;
        if self.correction.length() > MAX_FADE {
            self.correction = Vec3::ZERO;
        }
        new_match
    }

    fn send_inputs(&mut self, client: &mut Client, delta: f32) {
        let leftover = client.leftover();
        let Some(online) = &mut client.online else {
            return;
        };
        if online.finished.is_empty() {
            return;
        }
        let mut oldest = self.next_input;
        for input in online.finished.drain(..) {
            self.unconfirmed.push_back((self.next_input, input));
            self.next_input += 1;
        }
        while self.unconfirmed.len() > KEPT {
            self.unconfirmed.pop_front();
        }

        // Repeat what isn't confirmed, as long as it fits and is in a row.
        // After a stutter there is more than one packet of new inputs, and the
        // click that started it is in the first.
        if self.next_input - oldest > MAX_REPEATS as u32 {
            self.burst = (oldest, BURST_REPEATS);
        } else if self.burst.1 > 0 {
            self.burst.1 -= 1;
            oldest = oldest.min(self.burst.0);
        }
        let mut packets = Vec::new();
        let mut end = self.next_input;
        while end > oldest {
            let mut inputs: VecDeque<Input> = VecDeque::new();
            let mut first = end;
            let mut size = 32;
            let older = self.unconfirmed.iter().rev().skip_while(|(n, _)| *n >= end);
            for (number, input) in older.take(MAX_REPEATS) {
                size += pack(input).len();
                if number + 1 != first || size > MAX_PACKET && !inputs.is_empty() {
                    break;
                }
                first = *number;
                inputs.push_front(input.clone());
            }
            if inputs.is_empty() {
                break;
            }
            // A click gets the time of the frame before it. On average it
            // happened half a frame later, which must not favor slow machines.
            let newer = (self.next_input - end) as f32 * TICK;
            let age = (leftover + newer - delta / 2.0).clamp(-0.09, 0.99);
            packets.push(FromPlayer::Play {
                session: self.session,
                have: self.have,
                first,
                inputs: inputs.into(),
                times: Times {
                    now: self.now,
                    kept: (self.now - self.have_since).min(0.99) as f32,
                    age,
                },
            });
            end = first;
        }
        for message in packets.iter().rev() {
            self.send(message);
        }
    }

    /// Puts everyone else where they were at `view`.
    fn show_others(&self, client: &Client, now: &mut Game, view: f64) {
        let (Some(online), Some(latest)) = (&client.online, &self.latest) else {
            return;
        };
        for (who, fighter) in now.fighters.iter_mut().enumerate().skip(1) {
            *fighter = latest.game.fighters[who].clone();
            if let Some(seen) = online.past.at(who, view) {
                fighter.body.pos = seen.pos;
                fighter.body.vel = seen.vel;
                fighter.body.eye_height = seen.eye_height;
                fighter.body.on_ground = seen.on_ground;
                fighter.body.passages = seen.passages;
                fighter.aim = seen.aim;
                fighter.hidden = seen.hidden;
            }
        }
    }
}
