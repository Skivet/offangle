//! Plays over simulated connections, from perfect to awful.

use net::protocol::{About, Refusal};
use net::{Link, Mode, Server, Settings, Status};
use sim::game::{Slot, YOU};
use sim::gun::Gun;
use sim::random::Rng;
use sim::rifle::{Aim, Weapon};
use sim::rounds::{Bomb, Phase};
use sim::{BotSkill, Client, Game, Keys, Map, Shot, State, TICK, Vec3};
use std::net::SocketAddr;

#[derive(Clone, Copy)]
struct Weather {
    /// Round trip in seconds, and how much each packet varies.
    ping: f64,
    jitter: f64,
    loss: f32,
}

const LAN: Weather = Weather {
    ping: 0.001,
    jitter: 0.0002,
    loss: 0.0,
};
const GOOD: Weather = Weather {
    ping: 0.030,
    jitter: 0.002,
    loss: 0.002,
};
const FAR: Weather = Weather {
    ping: 0.100,
    jitter: 0.008,
    loss: 0.01,
};
const AWFUL: Weather = Weather {
    ping: 0.160,
    jitter: 0.040,
    loss: 0.08,
};

struct Person {
    link: Link,
    client: Client,
    address: SocketAddr,
    /// The latest frame, as shown on screen.
    screen: Option<Game>,
    shots: Vec<Shot>,
    hits: usize,
    matches: usize,
    fps: f64,
    next_frame: f64,
    weather: Weather,
}

struct Net {
    server: Server,
    people: Vec<Person>,
    time: f64,
    next_tick: f64,
    /// When it arrives, for whom (`None` is the server), from whom, bytes.
    flying: Vec<(f64, Option<usize>, usize, Vec<u8>)>,
    rng: Rng,
}

fn person(index: usize, weather: Weather, fps: f64) -> Person {
    Person {
        link: Link::new(&format!("P{index}"), ""),
        client: Client::practice(),
        address: SocketAddr::from(([10, 0, 0, index as u8 + 1], 5000)),
        screen: None,
        shots: Vec::new(),
        hits: 0,
        matches: 0,
        fps,
        next_frame: index as f64 * 0.0013,
        weather,
    }
}

impl Net {
    fn new(mode: Mode, people: Vec<Person>) -> Self {
        let bots = BotSkill::default();
        Self {
            server: Server::new(open_to_all(mode, bots), 5),
            people,
            time: 0.0,
            next_tick: 0.0,
            flying: Vec::new(),
            rng: Rng::new(77),
        }
    }

    fn post(&mut self, to: Option<usize>, who: usize, bytes: Vec<u8>) {
        assert!(bytes.len() <= 1250, "packet of {} bytes", bytes.len());
        let w = self.people[who].weather;
        if !self.rng.chance(w.loss) {
            let delay = w.ping / 2.0 + self.rng.unit() as f64 * w.jitter;
            self.flying.push((self.time + delay, to, who, bytes));
        }
    }

    /// Runs until the next frame of someone and returns who it was. `act` may
    /// touch the controls right before that frame.
    fn frame(&mut self, mut act: impl FnMut(usize, &mut Person) -> Keys) -> usize {
        loop {
            let who = (0..self.people.len())
                .min_by(|a, b| {
                    self.people[*a]
                        .next_frame
                        .total_cmp(&self.people[*b].next_frame)
                })
                .unwrap();
            let frame_at = self.people[who].next_frame;
            let arrives = self
                .flying
                .iter()
                .map(|p| p.0)
                .fold(f64::INFINITY, f64::min);
            self.time = frame_at.min(self.next_tick).min(arrives);
            if arrives <= self.time {
                let index = self.flying.iter().position(|p| p.0 == arrives).unwrap();
                let (_, to, from, bytes) = self.flying.swap_remove(index);
                match to {
                    Some(who) => self.people[who].link.receive(&bytes),
                    None => {
                        let since = self.time - (self.next_tick - TICK as f64);
                        self.server
                            .receive(self.people[from].address, &bytes, since);
                    }
                }
            } else if self.next_tick <= self.time {
                self.server.advance();
                self.next_tick += TICK as f64;
            }
            let answers = std::mem::take(&mut self.server.outgoing);
            for (address, bytes) in answers {
                if let Some(who) = self.people.iter().position(|p| p.address == address) {
                    self.post(Some(who), who, bytes);
                }
            }
            if frame_at > self.time {
                continue;
            }

            let person = &mut self.people[who];
            let keys = act(who, person);
            let delta = (1.0 / person.fps) as f32;
            person.next_frame += delta as f64;
            if let Some(frame) = person.link.advance(&mut person.client, delta, keys) {
                person.shots.extend(frame.shots);
                person.hits += frame.hits.iter().filter(|(by, _)| *by == YOU).count();
                person.matches += frame.new_match as usize;
                person.screen = Some(frame.now);
            }
            for bytes in std::mem::take(&mut person.link.outgoing) {
                self.post(None, who, bytes);
            }
            return who;
        }
    }

    fn wait(&mut self, seconds: f64) {
        let end = self.time + seconds;
        while self.time < end {
            self.frame(|_, _| Keys::default());
        }
    }

    /// Which fighter a person is on the server; it depends on who got through
    /// first.
    fn seat_of(&self, who: usize) -> usize {
        let address = self.people[who].address;
        self.server.seat_of(address).expect("is playing")
    }

    fn seat(&self, name: &str) -> usize {
        // Seats are private; the name list of the first player tells them.
        let list = self.people[0].link.players();
        list.iter()
            .position(|p| p.name == name)
            .expect("is playing")
    }
}

fn open_to_all(mode: Mode, bots: BotSkill) -> Settings {
    let password = String::new();
    Settings {
        mode,
        maps: vec![Map::Depot],
        bots,
        password,
    }
}

const DUEL: Mode = Mode::Deathmatch {
    fighters: 2,
    minutes: 60.0,
};

#[test]
fn a_click_fires_on_the_next_frame_whatever_the_ping() {
    for weather in [LAN, FAR, AWFUL] {
        let mut net = Net::new(DUEL, vec![person(0, weather, 300.0)]);
        net.wait(3.0);
        let me = &mut net.people[0];
        assert_eq!(me.link.status, Status::Playing);
        me.shots.clear();
        me.client.press_trigger();
        me.client.release_trigger();
        net.frame(|_, _| Keys::default());
        let yours = net.people[0]
            .shots
            .iter()
            .filter(|s| s.shooter == YOU)
            .count();
        assert_eq!(yours, 1, "ping {}", weather.ping);
    }
}

#[test]
fn every_click_counts_on_the_server() {
    for (name, weather) in [("lan", LAN), ("good", GOOD), ("far", FAR), ("awful", AWFUL)] {
        let mut net = Net::new(
            DUEL,
            vec![person(0, weather, 240.0), person(1, weather, 144.0)],
        );
        net.wait(4.0);
        let seat = net.seat_of(0);
        let fired = |net: &Net| net.server.game.fighters[seat].shots_fired;
        let (before, clicks) = (fired(&net), 60);
        for i in 0..clicks {
            net.people[0].client.press_trigger();
            if i % 2 == 0 {
                // Even a click shorter than a frame.
                net.people[0].client.release_trigger();
            }
            net.wait(0.05);
            net.people[0].client.release_trigger();
            net.wait(0.25);
            // Reloading would swallow clicks.
            net.server.game.fighters[seat].main.as_mut().unwrap().ammo = 30;
        }
        net.wait(0.5);
        let arrived = fired(&net) - before;
        println!("{name}: {arrived} of {clicks} clicks arrived");
        assert!(arrived + 1 >= clicks, "{name}: lost {}", clicks - arrived);
    }
}

/// Two people; one strafes, the other shoots exactly where they see them.
#[test]
fn what_you_hit_on_your_screen_is_hit_on_the_server() {
    for (name, weather, goal) in [
        ("lan", LAN, 0.97),
        ("good", GOOD, 0.97),
        ("far", FAR, 0.95),
        ("awful", AWFUL, 0.8),
    ] {
        let mut net = Net::new(DUEL, vec![person(0, weather, 300.0), person(1, FAR, 200.0)]);
        net.wait(4.0);
        let (shooter, runner) = (net.seat_of(0), net.seat_of(1));
        let floor = 0.05;
        net.server.game.fighters[shooter].body = State::at(Vec3::new(-560.0, floor, -900.0));
        net.server.game.fighters[runner].body = State::at(Vec3::new(-300.0, floor, -900.0));
        net.wait(1.0);
        net.people[0].hits = 0;
        let (mut shots, mut next_shot, mut on_body, mut lead) = (0, net.time + 0.3, 0, 0.0f32);
        let end = net.time + 25.0;
        while net.time < end {
            let time = net.time;
            for fighter in &mut net.server.game.fighters {
                fighter.health = 100.0;
                fighter.main.as_mut().unwrap().ammo = 30;
            }
            let there = net.server.game.fighters[runner].body.pos;
            net.frame(|who, me| {
                let mut keys = Keys::default();
                if who == 1 {
                    // Left and right in front of the shooter.
                    me.client.aim = Aim {
                        yaw: std::f32::consts::FRAC_PI_2,
                        pitch: 0.0,
                    };
                    keys.side = if (time * 1.4) as i64 % 2 == 0 {
                        1.0
                    } else {
                        -1.0
                    };
                } else if let Some(screen) = &me.screen {
                    let enemy = &screen.fighters[1];
                    let chest = enemy.body.pos + Vec3::Y * 46.0;
                    me.client.aim = Aim::towards(chest - screen.fighters[YOU].body.eye());
                    if time > next_shot {
                        next_shot = time + 0.45;
                        lead = lead.max(enemy.body.pos.distance(there));
                        shots += 1;
                        me.client.press_trigger();
                        me.client.release_trigger();
                    }
                }
                keys
            });
        }
        net.wait(0.6);
        let me = &net.people[0];
        on_body += me
            .shots
            .iter()
            .filter(|s| s.shooter == YOU && s.hit.is_some())
            .count();
        let share = me.hits as f32 / on_body as f32;
        println!(
            "{name}: {shots} shots, {on_body} hit on screen, {} confirmed ({:.0}%). They were up to {lead:.0} units from where the server had them. Shown {:.0} ms late, ping {:.0} ms",
            me.hits,
            share * 100.0,
            me.link.stats.view_delay,
            me.link.stats.ping
        );
        assert!(
            on_body as f32 > shots as f32 * 0.9 && share >= goal,
            "{name}"
        );
    }
}

/// Everything at once, at random: the server must rarely disagree.
#[test]
fn running_around_is_smooth() {
    for (name, weather, allowed) in [
        ("lan", LAN, 0.02),
        ("good", GOOD, 0.1),
        ("far", FAR, 0.5),
        ("awful", AWFUL, 6.0),
    ] {
        let mut net = Net::new(
            Mode::Deathmatch {
                fighters: 2,
                minutes: 60.0,
            },
            vec![person(0, weather, 300.0), person(1, weather, 165.0)],
        );
        net.wait(3.0);
        let mut rng = Rng::new(3);
        let mut keys = [Keys::default(); 2];
        let mut turn = [0.0; 2];
        let before = net.people[0].link.stats;
        let (start, seconds) = (net.time, 40.0);
        let (mut jump, mut walked, mut last) = (0.0f32, 0.0, None::<(Vec3, _)>);
        while net.time < start + seconds {
            for fighter in &mut net.server.game.fighters {
                fighter.health = 100.0;
            }
            let who = net.frame(|who, me| {
                if rng.chance(0.02) {
                    keys[who] = Keys {
                        forward: rng.index(2) as f32,
                        side: (rng.unit() * 3.0).floor() - 1.0,
                        jump: rng.chance(0.3),
                        duck: rng.chance(0.15),
                        ..Keys::default()
                    };
                    turn[who] = rng.range(-1.0, 1.0);
                    if rng.chance(0.3) {
                        me.client.press_jump();
                    }
                    match rng.index(12) {
                        0 => me.client.quick_portal(0),
                        1 => me.client.quick_portal(1),
                        2 => me.client.press_trigger(),
                        3 => me.client.release_trigger(),
                        _ => {}
                    }
                }
                me.client.look(turn[who], 0.0);
                keys[who]
            });
            if who == 0 {
                // What the eye sees, corrections included, must not jump.
                let me = &net.people[0];
                let body = &me.screen.as_ref().unwrap().fighters[YOU].body;
                let eye = body.pos + me.link.correction;
                let same_place = (body.passages, me.client.game.fighters[YOU].arrivals);
                if let Some((last, place)) = last
                    && place == same_place
                {
                    walked += (eye - last).length();
                    jump = jump.max((eye - last).length() - body.vel.length() / 300.0);
                }
                last = Some((eye, same_place));
            }
        }
        let stats = net.people[0].link.stats;
        let corrections = (stats.corrections - before.corrections) as f64 / seconds;
        let kilobytes = |a: u64, b: u64| (a - b) as f64 / seconds / 1024.0;
        println!(
            "{name}: walked {walked:.0}, largest jump {jump:.1}, {corrections:.2} corrections/s, {:.1} KB/s down, {:.1} KB/s up, {} of {} snapshots lost, shown {:.0} ms late",
            kilobytes(stats.received, before.received),
            kilobytes(stats.sent, before.sent),
            stats.lost,
            stats.snapshots,
            stats.view_delay
        );
        assert!(corrections <= allowed, "{name}");
        assert!(walked > 2000.0, "{name}: hardly moved");
        // A step up a stair is 18.
        assert!(jump < 19.0, "{name}: the view jumped by {jump}");
    }
}

#[test]
fn a_full_match_with_people_and_bots() {
    let people = vec![
        person(0, GOOD, 300.0),
        person(1, FAR, 144.0),
        person(2, AWFUL, 60.0),
    ];
    let mut net = Net::new(
        Mode::Rounds {
            team_size: 5,
            first_to: 1,
            competitive: true,
        },
        people,
    );
    net.wait(3.0);
    for me in &net.people {
        assert_eq!(me.link.status, Status::Playing);
        let list = me.link.players();
        assert_eq!(list.iter().filter(|p| !p.bot).count(), 3);
        assert_eq!(
            list[YOU].name,
            format!(
                "P{}",
                net.people.iter().position(|p| std::ptr::eq(p, me)).unwrap()
            )
        );
        // Everyone sees themselves in team 0.
        assert_eq!(me.screen.as_ref().unwrap().fighters[YOU].team, Some(0));
    }
    // The second one joined the other team.
    let screen = net.people[0].screen.as_ref().unwrap();
    assert!(screen.are_enemies(YOU, net.seat("P1")));
    assert!(!screen.are_enemies(YOU, net.seat("P2")));
    // Neither team hears the other's plan.
    let plans: Vec<_> = net
        .people
        .iter()
        .map(|p| p.client.intel.plan.clone())
        .collect();
    println!("plans: {plans:?}");
    assert!(!plans[0].is_empty() && plans[0] == plans[2] && plans[0] != plans[1]);

    let start = net.people[0].link.stats;
    net.wait(60.0);
    let stats = net.people[0].link.stats;
    println!(
        "{:.1} KB/s down with 10 fighters",
        (stats.received - start.received) as f64 / 60.0 / 1024.0
    );
    // First to one round ends quickly, and the next match begins by itself.
    net.wait(90.0);
    for me in &net.people {
        assert!(me.matches >= 2, "saw {} matches", me.matches);
        assert_eq!(me.link.status, Status::Playing);
    }
}

#[test]
fn joining_leaving_and_being_full() {
    let people = (0..3).map(|i| person(i, GOOD, 100.0)).collect();
    let mut net = Net::new(DUEL, people);
    net.wait(2.0);
    let status = |net: &Net, s: Status| net.people.iter().filter(|p| p.link.status == s).count();
    assert_eq!(status(&net, Status::Playing), 2);
    assert_eq!(status(&net, Status::Refused(Refusal::Full)), 1);
    assert_eq!(net.server.players(), 2);

    let playing = net
        .people
        .iter()
        .position(|p| p.link.status == Status::Playing)
        .unwrap();
    net.people[playing].link.leave();
    net.wait(0.5);
    assert_eq!(net.server.players(), 1);
    // The other one's cable breaks.
    for me in &mut net.people {
        me.weather.loss = 1.0;
    }
    net.wait(9.0);
    assert_eq!(net.server.players(), 0);
    assert_eq!(status(&net, Status::Lost), 1);
}

/// A short break must not end the game or leave anyone stuck.
#[test]
fn recovers_from_a_two_second_break() {
    let mut net = Net::new(DUEL, vec![person(0, GOOD, 200.0)]);
    net.wait(3.0);
    net.people[0].weather.loss = 1.0;
    net.wait(2.0);
    net.people[0].weather.loss = 0.0;
    net.wait(2.0);
    let me = &net.people[0];
    assert_eq!(me.link.status, Status::Playing);
    println!(
        "shown {:.0} ms late, ping {:.0} ms afterwards",
        me.link.stats.view_delay, me.link.stats.ping
    );
    assert!(me.link.stats.view_delay < 60.0);
    let there = net.server.game.fighters[0].body.pos;
    let here = me.screen.as_ref().unwrap().fighters[YOU].body.pos;
    assert!(here.distance(there) < 2.0);
    // And clicks still arrive.
    let before = net.server.game.fighters[0].shots_fired;
    net.people[0].client.press_trigger();
    net.people[0].client.release_trigger();
    net.wait(0.3);
    assert_eq!(net.server.game.fighters[0].shots_fired, before + 1);
}

#[test]
fn grenades_and_smoke_look_the_same_to_everyone() {
    let mut net = Net::new(DUEL, vec![person(0, GOOD, 200.0), person(1, FAR, 200.0)]);
    net.wait(3.0);
    net.people[0]
        .client
        .switch_to(Slot::Grenade(sim::grenade::Kind::Smoke));
    net.wait(0.6);
    net.people[0].client.press_trigger();
    net.wait(0.1);
    net.people[0].client.release_trigger();
    net.wait(6.0);
    let server = &net.server.game.smokes;
    assert_eq!(server.len(), 1);
    for me in &net.people {
        let smokes = &me.screen.as_ref().unwrap().smokes;
        assert_eq!(smokes.len(), 1);
        assert_eq!(smokes[0].cloud.cells, server[0].cloud.cells);
    }
}

/// Strangers can send anything. Nothing may crash or be answered with more
/// than was sent.
#[test]
fn garbage_is_ignored() {
    let mut net = Net::new(DUEL, vec![person(0, LAN, 200.0)]);
    let mut rng = Rng::new(1);
    let mut real: Vec<Vec<u8>> = Vec::new();
    for _ in 0..400 {
        net.frame(|_, _| Keys {
            forward: 1.0,
            ..Keys::default()
        });
        real.extend(
            net.flying
                .iter()
                .filter(|p| p.1.is_none())
                .map(|p| p.3.clone()),
        );
    }
    let friend = net.people[0].address;
    let stranger = SocketAddr::from(([9, 9, 9, 9], 9));
    for i in 0..200_000 {
        let bytes: Vec<u8> = if i % 2 == 0 {
            (0..rng.index(300)).map(|_| rng.index(256) as u8).collect()
        } else {
            let mut bytes = real[rng.index(real.len())].clone();
            for _ in 0..1 + rng.index(4) {
                let at = rng.index(bytes.len());
                bytes[at] = rng.index(256) as u8;
            }
            bytes
        };
        for from in [friend, stranger] {
            net.server.receive(from, &bytes, 0.0);
            for (to, answer) in net.server.outgoing.drain(..) {
                assert!(to != stranger || answer.len() <= bytes.len(), "amplified");
            }
        }
        net.people[0].link.receive(&bytes);
        if i % 200 == 0 {
            net.server.advance();
            net.server.outgoing.clear();
            let body = net.server.game.fighters[0].body;
            assert!(body.pos.is_finite() && body.vel.is_finite());
        }
    }
}

/// Inputs are counted, and the count can come to its end.
#[test]
fn the_last_numbers_of_all_are_fine() {
    use net::protocol::{FromPlayer, pack, unpack};
    let mut net = Net::new(DUEL, vec![person(0, LAN, 60.0)]);
    net.wait(1.0);
    let packets = |net: &Net| {
        let sent = net.flying.iter().filter(|p| p.1.is_none());
        sent.map(|p| p.3.clone()).collect::<Vec<_>>()
    };
    let mut tried = 0;
    for _ in 0..60 {
        net.frame(|_, _| Keys::default());
        for bytes in packets(&net) {
            let Some(FromPlayer::Play {
                session,
                have,
                inputs,
                times,
                ..
            }) = unpack(&bytes)
            else {
                continue;
            };
            tried += (inputs.len() > 1) as u32;
            let first = u32::MAX - inputs.len() as u32 / 2;
            let message = FromPlayer::Play {
                session,
                have,
                first,
                inputs,
                times,
            };
            let from = net.people[0].address;
            net.server.receive(from, &pack(&message), 0.0);
        }
    }
    assert!(tried > 0, "no packet had several inputs");
}

/// You fire, but the server says you were dead by then. The shot is taken
/// back, and the first one after coming back must appear at once.
#[test]
fn the_first_shot_after_dying_is_shown() {
    let mut net = Net::new(DUEL, vec![person(0, FAR, 300.0)]);
    net.wait(3.0);
    let seat = net.seat_of(0);
    for round in 0..8 {
        let time = net.server.game.time;
        let you = &mut net.server.game.fighters[seat];
        (you.health, you.respawn_at) = (0.0, time + 0.8);
        // The news is still on its way.
        net.people[0].client.press_trigger();
        net.people[0].client.release_trigger();
        net.wait(1.3 + round as f64 * 0.013);
        assert!(net.people[0].screen.as_ref().unwrap().fighters[YOU].is_alive());
        net.people[0].shots.clear();
        net.people[0].client.press_trigger();
        net.people[0].client.release_trigger();
        net.frame(|_, _| Keys::default());
        let yours = net.people[0]
            .shots
            .iter()
            .filter(|s| s.shooter == YOU)
            .count();
        assert_eq!(yours, 1, "round {round}");
        net.wait(0.4);
        let yours = net.people[0]
            .shots
            .iter()
            .filter(|s| s.shooter == YOU)
            .count();
        assert_eq!(yours, 1, "shown twice, round {round}");
    }
}

#[test]
fn other_versions_are_turned_away() {
    use net::protocol::{FromPlayer, FromServer, HELLO_SIZE, pack, unpack, version};
    let mode = DUEL;
    let bots = BotSkill::default();
    let mut server = Server::new(open_to_all(mode, bots), 1);
    let mut hello = pack(&FromPlayer::Hello {
        version: version() ^ 1,
        ticket: 0,
        proof: [0; 32],
        name: "Old".into(),
    });
    hello.resize(HELLO_SIZE, 0);
    server.receive(SocketAddr::from(([1, 2, 3, 4], 5)), &hello, 0.0);
    let answer = unpack::<FromServer>(&server.outgoing[0].1);
    let refused = matches!(answer, Some(FromServer::Refused(Refusal::OtherVersion)));
    assert!(refused && server.players() == 0);
}

/// Both halves of a portal pair, thrown at different times over a bad line.
#[test]
fn portal_grenades_work_online() {
    let mut net = Net::new(DUEL, vec![person(0, FAR, 240.0), person(1, FAR, 144.0)]);
    net.wait(3.0);
    let me = &mut net.people[0];
    me.client
        .switch_to(Slot::Grenade(sim::grenade::Kind::Portal));
    net.wait(0.7);
    let seat = net.seat_of(0);
    // The pairs of all grenades follow those of all portal guns.
    let count = net.server.game.fighters.len();
    for half in 0..2 {
        net.people[0].client.press_trigger();
        net.wait(0.1);
        net.people[0].client.release_trigger();
        net.wait(4.0);
        let there = net.server.game.portals[count + seat][half].expect("open on the server");
        let my_screen = net.people[0].screen.as_ref().unwrap();
        let mine = my_screen.portals[count + YOU][half].expect("seen by me");
        assert_eq!(there.center, mine.center);
        assert!(my_screen.flying.is_empty());
        let left = net.server.game.fighters[seat].grenades[3];
        assert_eq!(left as usize, 1 - half);
        let theirs = &net.people[1].screen.as_ref().unwrap().portals[count..];
        assert!(
            theirs
                .iter()
                .any(|pair| pair[half].is_some_and(|p| p.center == there.center))
        );
        // The other half goes somewhere else.
        net.people[0].client.aim.yaw += 0.6;
    }
}

#[test]
fn only_the_right_password_opens_the_door() {
    let mut people: Vec<Person> = (0..3).map(|i| person(i, GOOD, 100.0)).collect();
    people[0].link = Link::new("Friend", "correct horse");
    people[1].link = Link::new("Guesser", "wrong");
    let mut net = Net::new(DUEL, people);
    net.server = Server::new(
        Settings {
            password: "correct horse".into(),
            ..open_to_all(DUEL, BotSkill::default())
        },
        1,
    );
    net.wait(1.0);
    let status = |net: &Net, who: usize| net.people[who].link.status;
    assert_eq!(status(&net, 0), Status::Playing);
    assert_eq!(status(&net, 1), Status::Refused(Refusal::WrongPassword));
    assert_eq!(status(&net, 2), Status::Refused(Refusal::WrongPassword));

    // Guessing on locks this address out, even with the right one.
    for i in 0..12 {
        net.people[1].link = Link::new("Guesser", &format!("guess {i}"));
        net.wait(0.2);
    }
    assert_eq!(status(&net, 1), Status::Refused(Refusal::Locked));
    net.people[1].link = Link::new("Guesser", "correct horse");
    net.wait(0.3);
    assert_eq!(status(&net, 1), Status::Refused(Refusal::Locked));
    // Nobody else suffers, and it passes.
    net.people[2].link = Link::new("Other", "correct horse");
    net.wait(0.5);
    assert_eq!(status(&net, 2), Status::Playing);
    net.people[2].link.leave();
    net.wait(61.0);
    net.people[1].link = Link::new("Guesser", "correct horse");
    net.wait(0.5);
    assert_eq!(status(&net, 1), Status::Playing);
}

/// The server keeps quiet about enemies out of sight, but nobody may pop up
/// late when they come around a corner or a portal opens.
#[test]
fn unseen_enemies_stay_secret_but_never_pop_up() {
    let rounds = Mode::Rounds {
        team_size: 5,
        first_to: 4,
        competitive: true,
    };
    let yard = Mode::Deathmatch {
        fighters: 8,
        minutes: 60.0,
    };
    for (name, mode, map, weather) in [
        ("depot, good", rounds, sim::Map::Depot, GOOD),
        ("depot, far", rounds, sim::Map::Depot, FAR),
        ("yard, far", yard, sim::Map::Yard, FAR),
    ] {
        let world = map.load().world;
        let mut net = Net::new(mode, vec![person(0, weather, 100.0)]);
        net.wait(2.0);
        let seat = net.seat_of(0);
        let mut truth = sim::past::Past::new();
        let mut rng = Rng::new(9);
        let (mut keys, mut turn) = (Keys::default(), 0.0);
        let (mut visible, mut late, mut hidden, mut total) = (0, 0, 0, 0);
        let (mut portals, mut portals_at, mut placed) = (Vec::new(), 0.0, [(0, 0.0); 12]);
        let mut causes = [0; 3];
        let mut next_visit = net.time + 6.0;
        let (mut streak, mut longest) = ([0u32; 12], 0);
        let end = net.time + 60.0;
        while net.time < end {
            net.frame(|_, me| {
                // Walk straight on, and somewhere else when blocked.
                keys.forward = 1.0;
                let speed = me
                    .screen
                    .as_ref()
                    .map_or(0.0, |s| s.fighters[YOU].body.speed());
                turn = if speed < 60.0 && rng.chance(0.2) || rng.chance(0.005) {
                    rng.range(-180.0, 180.0)
                } else {
                    0.0
                };
                if rng.chance(0.002) {
                    me.client.quick_portal(rng.index(2));
                }
                me.client.look(turn, 0.0);
                keys
            });
            // Join someone every now and then, to be where things happen.
            if net.time > next_visit {
                next_visit = net.time + 3.0;
                let living = net.server.game.fighters.iter().filter(|f| f.is_alive());
                let places: Vec<Vec3> = living.map(|f| f.body.pos).collect();
                let place = places[rng.index(places.len())];
                net.server.game.fighters[seat].body = State::at(place);
                placed[seat].1 = net.time;
            }
            // Survive, to see more.
            net.server.game.fighters[seat].health = 100.0;
            truth.record(&net.server.game);
            let pairs = &net.people[0].screen.as_ref().unwrap().portals;
            if *pairs != portals {
                portals = pairs.clone();
                portals_at = net.time;
            }
            for (who, fighter) in net.server.game.fighters.iter().enumerate() {
                if placed[who].0 != fighter.arrivals {
                    placed[who] = (fighter.arrivals, net.time);
                }
            }
            let me = &net.people[0];
            let screen = me.screen.as_ref().unwrap();
            if !screen.fighters[YOU].is_alive() {
                continue;
            }
            let eye = screen.fighters[YOU].body.eye();
            let view = me.client.online.as_ref().unwrap().view;
            for who in 0..screen.fighters.len() {
                let real = sim::game::swapped(who, seat);
                if !screen.are_enemies(YOU, who) || !net.server.game.fighters[real].is_alive() {
                    continue;
                }
                let shown = &screen.fighters[who];
                assert!(!shown.hidden || shown.body.pos.y < -10_000.0, "leaked");
                assert!(shown.health == 100.0 || !shown.is_alive(), "leaked health");
                let Some(there) = truth.at(real, view) else {
                    continue;
                };
                let space = screen.space(&world);
                // Ducking lowers the head, and sliding too.
                let seen = [40.0, there.eye_height + 2.0]
                    .iter()
                    .any(|h| space.sight(eye, there.pos + Vec3::Y * *h).is_some());
                total += 1;
                hidden += shown.hidden as u32;
                visible += seen as u32;
                let missing = seen && shown.hidden;
                if missing {
                    let fresh = net.time - portals_at < 0.4;
                    let placed = net.time - placed[real].1.max(placed[seat].1) < 0.4;
                    causes[if fresh {
                        0
                    } else if placed {
                        1
                    } else {
                        2
                    }] += 1;
                }
                late += missing as u32;
                streak[who] = if missing { streak[who] + 1 } else { 0 };
                longest = longest.max(streak[who]);
            }
        }
        println!(
            "{name}: {:.0}% of the time an enemy is hidden; in sight {visible} frames, {late} of them shown late, {} ms at most; causes: new portal {}, just placed {}, other {}",
            hidden as f32 / total as f32 * 100.0,
            longest * 10,
            causes[0],
            causes[1],
            causes[2]
        );
        assert!(
            hidden as f32 > total as f32 * 0.2,
            "{name}: hides too little"
        );
        assert!(visible > 1000, "{name}: hardly saw anyone");
        // Opening a portal, or being put somewhere new, shows more at once than
        // anyone could know beforehand. Walking must not.
        assert!(
            causes[2] as f32 <= visible as f32 * 0.002,
            "{name}: shown late"
        );
    }
}

fn rounds(team_size: usize, first_to: u32) -> Mode {
    Mode::Rounds {
        team_size,
        first_to,
        competitive: true,
    }
}

impl Net {
    fn team_of(&self, who: usize) -> usize {
        self.server.game.fighters[self.seat_of(who)].team.unwrap()
    }

    fn phase(&self) -> Phase {
        self.server.game.rounds.as_ref().unwrap().phase
    }

    fn wait_for(&mut self, phase: Phase) {
        let end = self.time + 200.0;
        while self.phase() != phase {
            assert!(self.time < end, "never got to {phase:?}");
            self.wait(0.05);
        }
    }

    /// Everyone sees themselves where the server has them, in team 0, and can
    /// play from there.
    fn check_places(&mut self) {
        self.wait(1.0);
        for who in 0..self.people.len() {
            let seat = self.seat_of(who);
            let me = &self.people[who];
            assert_eq!(me.link.status, Status::Playing);
            assert_eq!(me.link.players()[YOU].name, format!("P{who}"));
            let screen = me.screen.as_ref().unwrap();
            assert_eq!(screen.fighters[YOU].team, Some(0));
            for other in (0..self.people.len()).filter(|&o| o != who) {
                let name = format!("P{other}");
                let place = me.link.players().iter().position(|p| p.name == name);
                assert_eq!(
                    screen.are_enemies(YOU, place.unwrap()),
                    self.team_of(who) != self.team_of(other)
                );
            }
            let there = &self.server.game.fighters[seat];
            let apart = screen.fighters[YOU].body.pos.distance(there.body.pos);
            assert!(apart < 2.0, "P{who} is {apart} units off");
        }
    }
}

#[test]
fn friends_can_play_in_the_same_team() {
    for weather in [LAN, FAR, AWFUL] {
        let people = (0..2).map(|i| person(i, weather, 144.0)).collect();
        let mut net = Net::new(rounds(5, 7), people);
        net.wait_for(Phase::Live);
        net.wait(2.0);
        assert_ne!(net.team_of(0), net.team_of(1));

        // The first pick counts at once, even during a round.
        net.people[1].client.change_team(true);
        net.wait(1.0);
        assert_eq!(net.phase(), Phase::Live);
        assert_eq!(net.team_of(0), net.team_of(1));
        assert_ne!(net.seat_of(0), net.seat_of(1));
        assert_eq!(net.people[1].matches, 2);
        net.check_places();
        // Their controls work in the new place.
        let seat = net.seat_of(1);
        let before = net.server.game.fighters[seat].body.pos;
        let yaw = net.people[1].client.aim.yaw;
        let end = net.time + 0.6;
        while net.time < end {
            net.frame(|who, _| Keys {
                forward: if who == 1 { 1.0 } else { 0.0 },
                ..Keys::default()
            });
        }
        let you = &net.server.game.fighters[seat];
        assert!(!you.is_alive() || you.body.pos.distance(before) > 40.0);
        assert!(!you.is_alive() || (you.aim.yaw - yaw).abs() < 0.01);

        // From then on it waits for the end of the round.
        net.people[1].client.change_team(true);
        net.wait(1.0);
        assert!(net.people[1].link.is_moving());
        assert_eq!(net.team_of(0), net.team_of(1));
        net.wait_for(Phase::Freeze);
        net.wait(1.0);
        assert!(!net.people[1].link.is_moving());
        assert_ne!(net.team_of(0), net.team_of(1));
        net.check_places();
        // Bots have all the other places.
        assert_eq!(net.server.players(), 2);
        let bots = net.people[0].link.players().iter().filter(|p| p.bot);
        assert_eq!(bots.count(), 8);
    }
}

#[test]
fn a_change_of_mind_keeps_the_team() {
    let mut net = Net::new(rounds(3, 7), vec![person(0, GOOD, 144.0)]);
    net.wait_for(Phase::Live);
    let team = net.team_of(0);
    // Staying is a first pick, too.
    net.people[0].client.change_team(false);
    net.wait(0.5);
    net.people[0].client.change_team(true);
    net.wait(0.5);
    assert!(net.people[0].link.is_moving());
    assert_eq!(net.team_of(0), team);
    net.people[0].client.change_team(false);
    net.wait(0.5);
    assert!(!net.people[0].link.is_moving());
    net.wait_for(Phase::Freeze);
    net.wait(1.0);
    assert_eq!(net.team_of(0), team);
    assert_eq!(net.people[0].matches, 1);
}

#[test]
fn full_teams_trade_places() {
    let people = (0..2).map(|i| person(i, GOOD, 144.0)).collect();
    let mut net = Net::new(rounds(1, 1), people);
    net.wait(1.0);
    let teams = [net.team_of(0), net.team_of(1)];
    assert_ne!(teams[0], teams[1]);
    net.people[0].client.change_team(true);
    net.wait(1.0);
    assert_eq!(net.team_of(0), teams[0], "there is no free place");
    // Also between two matches, when nothing moves any more.
    net.wait_for(Phase::Over);
    net.people[1].client.change_team(true);
    net.wait(1.0);
    assert_eq!([net.team_of(0), net.team_of(1)], [teams[1], teams[0]]);
    net.wait_for(Phase::Freeze);
    assert_eq!([net.team_of(0), net.team_of(1)], [teams[1], teams[0]]);
    net.check_places();
}

#[test]
fn there_are_no_teams_to_change_in_deathmatch() {
    let mut net = Net::new(DUEL, vec![person(0, GOOD, 144.0)]);
    net.wait(1.0);
    let seat = net.seat_of(0);
    net.people[0].client.change_team(true);
    net.wait(1.0);
    assert_eq!(net.seat_of(0), seat);
    assert!(!net.people[0].link.is_moving());
}

/// Saving something or loading a texture can hold up a frame.
#[test]
fn clicks_right_after_a_stutter_count() {
    for stutter in [0.03, 0.1, 0.2, 0.4] {
        for weather in [LAN, FAR, AWFUL] {
            let mut net = Net::new(DUEL, vec![person(0, weather, 200.0)]);
            net.wait(3.0);
            let shots = |net: &Net| net.server.game.fighters[0].shots_fired;
            for click in 0..8 {
                // The bot has nothing against you.
                net.server.game.fighters[1].respawn_at = f64::INFINITY;
                net.server.game.fighters[1].health = 0.0;
                let before = shots(&net);
                // The time passes first, then comes the frame that makes up
                // for it.
                net.people[0].next_frame += stutter;
                net.people[0].fps = 1.0 / stutter;
                let end = net.people[0].next_frame;
                net.frame(|_, me| {
                    me.client.press_trigger();
                    me.client.release_trigger();
                    Keys::default()
                });
                net.people[0].next_frame = end + 0.005;
                net.people[0].fps = 200.0;
                net.wait(0.8);
                assert_eq!(
                    shots(&net),
                    before + 1,
                    "click {click} after a stutter of {stutter} s, ping {}",
                    weather.ping
                );
            }
        }
    }
}

#[test]
fn defenders_must_find_the_bomb() {
    let people = (0..2).map(|i| person(i, GOOD, 100.0)).collect();
    let mut net = Net::new(rounds(5, 13), people);
    net.wait_for(Phase::Live);
    net.wait(0.5);
    let attacks = |net: &Net, who: usize| net.server.game.is_attacker(net.seat_of(who));
    let attacker = (0..2).find(|&i| attacks(&net, i)).unwrap();
    let defender = 1 - attacker;
    let shown = |net: &Net, who: usize| {
        let screen = net.people[who].screen.as_ref().unwrap();
        screen.rounds.as_ref().unwrap().bomb
    };
    // Carried by someone.
    assert!(matches!(shown(&net, attacker), Bomb::Carried(_)));
    assert_eq!(shown(&net, defender), Bomb::Hidden);

    // Dropped at one end of the map, with the defender at the other.
    let far = net.server.game.fighters[net.seat_of(defender)].body.pos;
    let pos = net.server.game.fighters[net.seat_of(attacker)].body.pos;
    let seat = net.seat_of(defender);
    let drop = |net: &mut Net| {
        let game = &mut net.server.game;
        for (i, fighter) in game.fighters.iter_mut().enumerate() {
            // Nobody picks it up or ends the round.
            fighter.health = 100.0;
            if i != seat {
                fighter.body.pos = far + Vec3::X * 60.0;
            }
        }
        game.rounds.as_mut().unwrap().bomb = Bomb::let_go(0, pos, pos, Vec3::ZERO, game.time);
    };
    for _ in 0..100 {
        drop(&mut net);
        net.wait(0.01);
    }
    assert!(matches!(shown(&net, attacker), Bomb::Dropped { .. }));
    assert_eq!(shown(&net, defender), Bomb::Hidden);
    // Standing next to it.
    for _ in 0..100 {
        drop(&mut net);
        net.server.game.fighters[seat].body = State::at(pos + Vec3::X * 90.0);
        net.wait(0.01);
    }
    assert!(matches!(shown(&net, defender), Bomb::Dropped { .. }));
    // Everyone hears a planted one.
    net.server.game.fighters[seat].body = State::at(far);
    let game = &mut net.server.game;
    let at = game.time;
    game.rounds.as_mut().unwrap().bomb = Bomb::Planted { pos, site: 0, at };
    net.wait(0.5);
    for who in 0..2 {
        assert!(matches!(shown(&net, who), Bomb::Planted { .. }));
    }
}

#[test]
fn everyone_sees_the_skins_of_the_others() {
    for weather in [LAN, AWFUL] {
        let people = (0..2).map(|i| person(i, weather, 144.0)).collect();
        let mut net = Net::new(rounds(3, 7), people);
        net.wait(3.0);
        net.people[1].client.wear(2);
        net.wait(1.5);
        let skin = |net: &Net| net.people[0].link.players()[net.seat("P1")].skin;
        assert_eq!(skin(&net), 2);
        // It stays on in another team.
        net.wait_for(Phase::Live);
        net.people[1].client.change_team(true);
        net.wait(1.5);
        assert_eq!(skin(&net), 2);
    }
}

#[test]
fn only_the_team_sees_marks() {
    let people = (0..3).map(|i| person(i, GOOD, 144.0)).collect();
    let mut net = Net::new(rounds(3, 7), people);
    net.wait_for(Phase::Live);
    let team = net.team_of(0);
    net.people[0].client.aim.pitch = -0.5;
    net.wait(0.2);
    net.people[0].client.mark();
    net.wait(0.5);
    for who in 0..3 {
        let marks = &net.people[who].screen.as_ref().unwrap().marks;
        let theirs = marks
            .iter()
            .any(|m| net.people[who].link.players()[m.by].name == "P0");
        assert_eq!(theirs, net.team_of(who) == team, "P{who}");
    }
}

/// What someone has read so far, as `name: text`.
fn read(net: &mut Net, who: usize) -> Vec<String> {
    let lines = net.people[who].link.new_lines();
    let lines = lines.iter().map(|l| format!("{}: {}", l.name, l.text));
    lines.collect()
}

#[test]
fn chat_arrives_once_and_in_order() {
    for weather in [LAN, FAR, AWFUL] {
        let people = (0..3).map(|i| person(i, weather, 144.0)).collect();
        let mut net = Net::new(rounds(3, 7), people);
        net.wait_for(Phase::Live);
        for text in ["one", "two", "three"] {
            net.people[0].link.say(false, text);
        }
        net.wait(4.0);
        for who in 0..3 {
            assert_eq!(read(&mut net, who), ["P0: one", "P0: two", "P0: three"]);
        }
        net.people[0].link.say(true, "secret");
        net.wait(2.0);
        for who in 0..3 {
            let friend = net.team_of(who) == net.team_of(0);
            assert_eq!(read(&mut net, who).len(), friend as usize, "P{who}");
        }
        // Someone who joins later only sees what is recent.
        net.wait(11.0);
        net.people.push(person(3, weather, 144.0));
        net.people[3].next_frame = net.time;
        net.wait(3.0);
        assert!(read(&mut net, 3).is_empty());
    }
}

#[test]
fn chat_is_short_clean_and_not_too_fast() {
    let people = (0..2).map(|i| person(i, GOOD, 144.0)).collect();
    let mut net = Net::new(rounds(5, 7), people);
    net.wait_for(Phase::Live);
    net.people[0].link.say(false, " a\nb\u{202E}c\u{200B} ");
    net.people[0].link.say(false, " \u{200B} ");
    net.wait(1.0);
    assert_eq!(read(&mut net, 1), ["P0: abc"]);
    // The longest messages with the largest letters still fit into packets.
    for _ in 0..20 {
        net.people[0].link.say(false, &"\u{1F600}".repeat(300));
        net.people[1].link.say(true, &"\u{1F600}".repeat(300));
    }
    net.wait(1.8);
    let lines = net.people[1].link.new_lines();
    assert!((2..=4).contains(&lines.iter().filter(|l| !l.yours).count()));
    assert!(lines.iter().all(|l| l.text.chars().count() == 100));
    net.wait(4.0);
    assert_eq!(net.people[0].link.status, Status::Playing);
}

#[test]
fn vaulting_never_waits_for_the_server() {
    for (name, weather, allowed) in [("good", GOOD, 0), ("far", FAR, 1), ("awful", AWFUL, 8)] {
        let mut net = Net::new(rounds(1, 4), vec![person(0, weather, 300.0)]);
        net.wait_for(Phase::Live);
        let (mut vaults, mut corrected, tries) = (0, 0, 8);
        for _ in 0..tries {
            // In front of a crate in a base, 80 units high.
            let seat = net.seat_of(0);
            let fighter = &mut net.server.game.fighters[seat];
            fighter.health = 100.0;
            fighter.body = State::at(Vec3::new(-380.0, 0.1, 1240.0));
            net.people[0].client.aim = Aim::default();
            net.wait(1.0);
            let before = net.people[0].link.stats.corrections;
            let (end, mut seen) = (net.time + 0.8, false);
            while net.time < end {
                net.frame(|_, me| {
                    let body = me.client.game.fighters[YOU].body;
                    seen |= body.vault.is_some();
                    if body.on_ground && body.pos.y < 1.0 && body.pos.z < 1200.0 {
                        me.client.press_jump();
                    }
                    Keys {
                        forward: 1.0,
                        jump: true,
                        ..Keys::default()
                    }
                });
            }
            net.wait(0.5);
            corrected += net.people[0].link.stats.corrections - before;
            let up = net.server.game.fighters[seat].body.pos.y;
            vaults += (seen && up > 79.0) as u32;
        }
        println!("{name}: {vaults} of {tries} vaults, {corrected} corrections");
        assert!(vaults >= tries - 1, "{name}: only {vaults} vaults");
        assert!(corrected <= allowed, "{name}: {corrected} corrections");
    }
}

/// Eight bullets at once: all of them count, and the others see all of them.
#[test]
fn a_shotgun_works_online() {
    for (name, weather) in [("lan", LAN), ("far", FAR)] {
        let mode = Mode::Deathmatch {
            fighters: 2,
            minutes: 60.0,
        };
        let mut net = Net::new(
            mode,
            vec![person(0, weather, 300.0), person(1, weather, 200.0)],
        );
        net.wait(2.0);
        let seat = net.seat_of(0);
        net.server.game.fighters[seat].pick = sim::gun::Gun::Shotgun;
        net.server.game.fighters[seat].main = Some(sim::rifle::Weapon::new(sim::gun::Gun::Shotgun));
        net.wait(1.0);
        for person in &mut net.people {
            person.shots.clear();
        }
        net.people[0].client.press_trigger();
        net.wait(0.1);
        net.people[0].client.release_trigger();
        net.wait(1.0);
        for (who, person) in net.people.iter().enumerate() {
            let pellets: Vec<u8> = person.shots.iter().map(|s| s.pellet).collect();
            assert_eq!(
                pellets,
                (0..8).collect::<Vec<u8>>(),
                "{name}, seen by {who}"
            );
        }
    }
}

#[test]
fn dropped_guns_reach_a_teammate_and_stay_secret_until_seen() {
    use sim::game::Slot;
    for (name, weather) in [("lan", LAN), ("far", FAR)] {
        let people = (0..2).map(|i| person(i, weather, 100.0)).collect();
        let mut net = Net::new(rounds(5, 13), people);
        net.wait_for(Phase::Live);
        net.wait(1.0);
        let seats = [net.seat_of(0), net.seat_of(1)];
        let loose = |net: &Net, who: usize| {
            let screen = net.people[who].screen.as_ref().unwrap();
            screen.loose.len()
        };
        // Bots may leave guns too, so everyone else stays alive and far away.
        let home = net.server.game.fighters[seats[0]].body.pos;
        let far = net.server.game.fighters[seats[1]].body.pos;
        let calm = |net: &mut Net, seconds: f64| {
            for _ in 0..(seconds * 100.0) as usize {
                for (i, fighter) in net.server.game.fighters.iter_mut().enumerate() {
                    fighter.health = 100.0;
                    if !seats.contains(&i) {
                        fighter.body = State::at(far + Vec3::X * 60.0);
                    }
                }
                net.wait(0.01);
            }
        };
        let you = &mut net.server.game.fighters[seats[0]];
        you.main = Some(sim::rifle::Weapon::new(sim::gun::Gun::Rifle));
        you.slot = Slot::Main;
        calm(&mut net, 0.5);
        assert_ne!(seats[0] / 5, seats[1] / 5, "{name}: they are enemies");
        assert_eq!(loose(&net, 0), 0);

        // It leaves the hand on the next frame, whatever the ping.
        net.people[0].client.drop_held();
        net.wait(0.012);
        assert_eq!(loose(&net, 0), 1, "{name}: waited for the server");
        for _ in 0..80 {
            calm(&mut net, 0.01);
            assert_eq!(loose(&net, 0), 1, "{name}: it flickers");
        }
        calm(&mut net, 0.5);
        assert_eq!(net.server.game.loose.len(), 1, "{name}");
        assert_eq!(loose(&net, 1), 0, "{name}: an enemy knows about it");

        // The enemy finds it and takes it.
        let gun = net.server.game.loose[0];
        let enemy = &mut net.server.game.fighters[seats[1]];
        enemy.main = None;
        enemy.slot = Slot::Knife;
        enemy.body = State::at(home + Vec3::Y * 1.0);
        enemy.body.pos.x = gun.pos.x;
        enemy.body.pos.z = gun.pos.z;
        calm(&mut net, 1.0);
        assert!(net.server.game.loose.is_empty(), "{name}");
        for who in 0..2 {
            assert_eq!(loose(&net, who), 0, "{name}");
        }
        let screen = net.people[1].screen.as_ref().unwrap();
        assert_eq!(screen.fighters[0].slot, Slot::Main, "{name}");
    }
}

#[test]
fn names_and_chat_cannot_hide_or_smear() {
    use net::protocol::{clean_name, clean_text};
    for blank in [
        "",
        "  ",
        "\u{3164}",
        "\u{2800}\u{2800}",
        "\u{200B}\n",
        "\u{E0041}",
    ] {
        assert_eq!(clean_name(blank), "Player", "{blank:?}");
    }
    assert_eq!(clean_name("\u{1B}[31mred\u{7}"), "[31mred");
    assert_eq!(clean_text("a\u{61C}\u{2066}b\u{AD}c", 100), "abc");
    let smeared = format!("Z{}o", "\u{301}".repeat(60));
    assert_eq!(clean_text(&smeared, 100), "Z\u{301}\u{301}o");
    // What people really write stays as it is.
    for text in [
        "Zoë",
        "Đặng Ngọc",
        "e\u{302}\u{301}",
        "Ünal",
        "Дима",
        "小明",
        "🎯 gg",
        "<b>|@x|%s",
    ] {
        assert_eq!(clean_text(text, 100), text);
    }
}

/// Two people click at almost the same time, over and over. Whoever does it
/// first must win, both shots must be heard, and never do both die.
fn close_calls(pings: [f64; 2]) {
    let far = |ping: f64| Weather {
        ping: ping / 1000.0,
        jitter: 0.003,
        loss: 0.0,
    };
    let people = vec![
        person(0, far(pings[0]), 300.0),
        person(1, far(pings[1]), 290.0),
    ];
    let mut net = Net::new(DUEL, people);
    net.wait(4.0);
    let seats = [0, 1].map(|who| net.seat_of(who));
    let spots = [-560.0, -300.0].map(|x| Vec3::new(x, 0.05, -900.0));
    for turn in 0..24 {
        for who in 0..2 {
            let fighter = &mut net.server.game.fighters[seats[who]];
            fighter.body = State::at(spots[who]);
            fighter.main = Some(sim::rifle::Weapon::new(sim::gun::Gun::Rifle));
            fighter.slot = Slot::Main;
            fighter.health = 100.0;
            let way = spots[1 - who] - spots[who] - Vec3::Y * 18.0;
            net.people[who].client.aim = Aim::towards(way);
        }
        net.wait(0.45 + turn as f64 * 0.0013);
        for who in 0..2 {
            net.server.game.fighters[seats[who]].health = 1.0;
            net.people[who].shots.clear();
        }
        // By how much the first is later: more than a frame, either way.
        let late = [6.0, 9.0, 14.0, 25.0][turn / 2 % 4] / 1000.0 * [1.0, -1.0][turn % 2];
        let start = net.time + 0.15;
        let at = [start + late, start];
        let mut clicked = [false; 2];
        while net.time < start + 0.35 {
            net.frame(|who, me| {
                if !clicked[who] && me.next_frame >= at[who] {
                    clicked[who] = true;
                    if me.screen.as_ref().unwrap().fighters[YOU].is_alive() {
                        me.client.press_trigger();
                        me.client.release_trigger();
                    }
                }
                Keys::default()
            });
        }
        let alive = seats.map(|seat| net.server.game.fighters[seat].is_alive());
        assert_eq!(
            alive,
            [late < 0.0, late > 0.0],
            "{pings:?} ms, {late} s later"
        );
        for who in 0..2 {
            let shots = |who: usize, own: bool| {
                let shots = net.people[who].shots.iter();
                shots.filter(|s| (s.shooter == YOU) == own).count()
            };
            assert_eq!(shots(who, true), shots(1 - who, false), "{pings:?} {late}");
        }
    }
}

#[test]
fn the_first_click_wins_when_the_other_is_closer() {
    close_calls([90.0, 20.0]);
}

#[test]
fn the_first_click_wins_when_the_other_is_further() {
    close_calls([20.0, 90.0]);
}

#[test]
fn standing_on_a_teammate_is_steady_online() {
    let people = (0..4).map(|i| person(i, FAR, 144.0)).collect();
    let mut net = Net::new(rounds(2, 13), people);
    net.wait_for(Phase::Live);
    let mate = (1..4).find(|&i| net.team_of(i) == net.team_of(0)).unwrap();
    let seats = [net.seat_of(0), net.seat_of(mate)];
    let spot = net.server.game.fighters[seats[1]].body.pos;
    net.server.game.fighters[seats[1]].body = State::at(spot);
    net.server.game.fighters[seats[0]].body = State::at(spot + Vec3::Y * 74.0);
    net.wait(1.0);
    let before = net.people[0].link.stats.corrections;
    let mut lowest = f32::INFINITY;
    for frame in 0..144 * 4 * 3 {
        let duck = frame / 144 % 2 == 0;
        net.frame(|who, _| Keys {
            duck: who == mate && duck,
            ..Keys::default()
        });
        let up = net.people[0].screen.as_ref().unwrap().fighters[YOU].body;
        lowest = lowest.min(up.pos.y - spot.y);
        assert!(up.on_head, "fell off at frame {frame}: {up:?}");
    }
    let corrections = net.people[0].link.stats.corrections - before;
    // Down and up again with the one below, without being pulled around.
    println!("LAB boost: {corrections} corrections, lowest {lowest}");
    assert!((53.5..54.5).contains(&lowest), "{lowest}");
    assert!(corrections < 20, "{corrections} corrections");
}

#[test]
fn enemies_learn_of_a_sensor_when_it_beeps() {
    use sim::sensor::Sensor;
    let people = (0..2).map(|i| person(i, FAR, 100.0)).collect();
    let mut net = Net::new(rounds(5, 13), people);
    net.wait_for(Phase::Live);
    let seats = [net.seat_of(0), net.seat_of(1)];
    let attacks = net.server.game.is_attacker(seats[0]);
    let (attacker, defender) = if attacks { (0, 1) } else { (1, 0) };
    let home = net.server.game.fighters[seats[attacker]].body.pos;
    let far = net.server.game.fighters[seats[defender]].body.pos;
    // Through a wall, close enough to be heard running. Never seen.
    let world = net.people[0].client.level.world.clone();
    let hidden = |p: &Vec3| {
        let eye = home + Vec3::Y * 64.0;
        let around = [Vec3::ZERO, Vec3::X * 60.0, Vec3::NEG_X * 60.0];
        let around = around
            .into_iter()
            .chain([Vec3::Z * 60.0, Vec3::NEG_Z * 60.0]);
        let mut around = around.map(|side| eye + side);
        let point = sim::Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        world.trace(*p, *p - Vec3::Y * 6.0, point).hit()
            && !world.trace(*p, *p + Vec3::Y * 6.0, point).hit()
            && around.all(|eye| !world.is_clear(eye, *p + Vec3::Y * 2.0))
    };
    let spots =
        (0..60 * 60).map(|i| Vec3::new((i % 60) as f32 * 14.0, 2.0, (i / 60) as f32 * 14.0));
    let mut spots = spots.map(|p| home + Vec3::new(p.x - 420.0, 0.0, p.z - 420.0));
    let spot = spots
        .find_map(|p| Some(p.with_y(2.0)).filter(|p| p.distance(home) < 420.0 && hidden(p)))
        .expect("somewhere behind a wall");
    net.server.game.sensors.push(Sensor {
        id: 9999,
        owner: seats[defender],
        pos: spot,
        normal: Vec3::Y,
        placed_at: net.server.game.time,
        heard: None,
        broken: false,
    });
    let calm = |net: &mut Net, seconds: f64, run: bool| {
        // One step is one frame of one of the two.
        for step in 0..(seconds * 200.0) as usize {
            for (i, fighter) in net.server.game.fighters.iter_mut().enumerate() {
                fighter.health = 100.0;
                if !seats.contains(&i) {
                    fighter.body = State::at(far + Vec3::X * 60.0);
                }
            }
            let way = if step / 60 % 2 == 0 { 1.0 } else { -1.0 };
            net.frame(|who, _| Keys {
                side: if run && who == attacker { way } else { 0.0 },
                ..Keys::default()
            });
        }
    };
    let known = |net: &Net, who: usize| {
        let screen = net.people[who].screen.as_ref().unwrap();
        screen.sensors.iter().filter(|s| s.id == 9999).count()
    };
    calm(&mut net, 1.5, false);
    assert_eq!((known(&net, defender), known(&net, attacker)), (1, 0));
    calm(&mut net, 2.5, true);
    let heard = net.server.game.sensors.iter().find(|s| s.id == 9999);
    assert!(heard.expect("still there").heard.is_some(), "heard nobody");
    assert_eq!((known(&net, defender), known(&net, attacker)), (1, 1));
}

/// Holds the trigger while a round ends and returns how many shots the shooter
/// sees in the two seconds after. `later` shifts the rhythm of the gun.
fn shots_after_a_round(weather: Weather, ends_match: bool, later: f64) -> usize {
    let first_to = if ends_match { 1 } else { 2 };
    let mut net = Net::new(rounds(1, first_to), vec![person(0, weather, 300.0)]);
    net.wait_for(Phase::Live);
    let seat = net.seat_of(0);
    // Your team wins, so you live on and can keep shooting.
    net.server.game.fighters[1 - seat].health = 0.0;
    net.wait_for(Phase::After);
    net.wait(3.0 + later);
    let you = &mut net.server.game.fighters[seat];
    (you.main, you.slot) = (Some(Weapon::new(Gun::Rifle)), Slot::Main);
    net.wait(0.3);
    net.people[0].client.press_trigger();
    let next = if ends_match {
        Phase::Over
    } else {
        Phase::Freeze
    };
    net.wait_for(next);
    net.people[0].shots.clear();
    net.wait(2.0);
    let shots = net.people[0].shots.iter();
    shots.filter(|s| s.shooter == YOU).count()
}

#[test]
fn guns_never_fire_faster_when_a_round_or_match_ends() {
    for weather in [GOOD, FAR] {
        for ends_match in [false, true] {
            let shots = (0..if ends_match { 12 } else { 3 })
                .map(|i| shots_after_a_round(weather, ends_match, i as f64 * 0.009))
                .collect::<Vec<_>>();
            println!("match over: {ends_match}, shots shown: {shots:?}");
            // Those that were on their way when the news came.
            assert!(shots.iter().all(|n| *n <= 3));
        }
    }
}

/// What you did to the enemies says how weak they are.
#[test]
fn damage_is_told_to_the_dead_but_in_competitive_only_after_the_round() {
    for competitive in [false, true] {
        let mode = Mode::Rounds {
            team_size: 2,
            first_to: 4,
            competitive,
        };
        let mut net = Net::new(mode, vec![person(0, GOOD, 100.0)]);
        net.wait_for(Phase::Live);
        let seat = net.seat_of(0);
        let team = net.server.game.fighters[seat].team;
        let enemies: Vec<usize> = (0..4)
            .filter(|i| net.server.game.fighters[*i].team != team)
            .collect();
        // Through the walls, right at their feet.
        let victim = enemies[0];
        let pos = net.server.game.fighters[victim].body.pos + sim::Vec3::Y * 20.0;
        net.server.game.flying.push(sim::grenade::Grenade {
            kind: sim::grenade::Kind::Blast,
            owner: seat,
            id: 9999,
            pos,
            vel: sim::Vec3::ZERO,
            age: 9.0,
            resting: false,
            stuck: None,
        });
        net.wait(0.5);
        let done = net.server.game.fighters[seat].dealt.clone();
        assert!(done.iter().any(|d| d.to == victim && d.damage > 5.0));
        let told = |net: &Net| {
            let screen = net.people[0].screen.as_ref().unwrap();
            let others = screen.fighters[1..].iter();
            assert!(others.into_iter().all(|f| f.dealt.is_empty()));
            let dealt = screen.fighters[YOU].dealt.iter();
            // Everyone sees themselves as the first of their own team.
            dealt
                .map(|d| (d.damage, screen.are_enemies(YOU, d.to)))
                .collect::<Vec<_>>()
        };
        assert!(told(&net).is_empty(), "told while alive");
        net.server.game.fighters[seat].health = 0.0;
        net.wait(0.5);
        assert_eq!(told(&net).is_empty(), competitive);
        for enemy in enemies {
            net.server.game.fighters[enemy].health = 0.0;
        }
        net.wait_for(Phase::After);
        net.wait(0.5);
        let expected: Vec<_> = done
            .iter()
            .map(|d| (d.damage, net.server.game.are_enemies(seat, d.to)))
            .collect();
        assert_eq!(told(&net), expected);
    }
}

impl Net {
    /// Some people in bomb rounds on a server with all maps.
    fn on_all_maps(people: usize, first_to: u32, weather: Weather) -> Self {
        let mode = rounds(5, first_to);
        let people = (0..people).map(|i| person(i, weather, 100.0)).collect();
        let mut net = Net::new(mode, people);
        let settings = Settings {
            maps: Map::BOMB.to_vec(),
            ..open_to_all(mode, BotSkill::default())
        };
        net.server = Server::new(settings, 5);
        net.wait(2.0);
        net
    }

    fn propose(&mut self, who: usize, map: Option<Map>) {
        self.people[who].client.propose(map);
        self.wait(1.0);
    }

    fn vote(&mut self, who: usize, option: u8) {
        self.people[who].client.vote(option);
        self.wait(1.0);
    }

    fn matches(&self) -> Vec<usize> {
        self.people.iter().map(|p| p.matches).collect()
    }

    /// Ends the match, with the first team ahead.
    fn end_match(&mut self) {
        let game = &mut self.server.game;
        let time = game.time;
        let rounds = game.rounds.as_mut().unwrap();
        (rounds.phase, rounds.phase_ends) = (Phase::Over, time);
        assert!(self.server.game.is_over());
        self.wait(1.0);
    }

    fn started(&self) -> String {
        let news = self.server.news.iter().rev();
        let mut starts = news.filter(|n| n.contains(" started on "));
        starts.next().cloned().unwrap_or_default()
    }
}

#[test]
fn most_people_must_agree_to_a_restart() {
    for weather in [LAN, AWFUL] {
        let mut net = Net::on_all_maps(3, 7, weather);
        net.propose(1, None);
        for me in &net.people {
            let vote = me.link.vote().expect("everyone is asked");
            assert_eq!((vote.about, &vote.by[..]), (About::Restart, "P1"));
            assert_eq!((&vote.votes[..], vote.people), (&[1, 0][..], 3));
            assert_eq!(vote.result, None);
        }
        assert_eq!(net.people[1].link.vote().unwrap().yours, Some(0));
        assert_eq!(net.people[0].link.vote().unwrap().yours, None);
        // One of three isn't enough, and one vote counts once.
        net.vote(1, 0);
        assert_eq!(net.people[0].link.vote().unwrap().votes, [1, 0]);
        // Changing your mind works.
        net.vote(0, 1);
        assert_eq!(net.people[0].link.vote().unwrap().votes, [1, 1]);
        assert_eq!(net.matches(), [1, 1, 1]);
        net.vote(0, 0);
        assert_eq!(net.people[2].link.vote().unwrap().result, Some(0));
        assert_eq!(net.matches(), [1, 1, 1], "the result is shown first");
        net.wait(3.0);
        assert_eq!(net.matches(), [2, 2, 2]);
        assert!(net.people.iter().all(|p| p.link.vote().is_none()));
        assert_eq!(net.started(), "match 2 started on Depot");
        assert!(net.server.game.time < 4.0);
        net.check_places();
    }
}

#[test]
fn a_vote_can_fail() {
    let mut net = Net::on_all_maps(2, 7, GOOD);
    // One of two is not more than half.
    net.propose(0, Some(Map::Viaduct));
    net.vote(1, 1);
    assert_eq!(net.people[0].link.vote().unwrap().result, Some(1));
    net.wait(3.0);
    assert!(net.people[0].link.vote().is_none());
    // The same person can't go on asking, but someone else may.
    net.propose(0, Some(Map::Viaduct));
    assert!(net.people[0].link.vote().is_none());
    net.propose(1, None);
    assert!(net.people[0].link.vote().is_some());
    // Without an answer, everything stays as it is.
    net.wait(20.0);
    assert_eq!(net.people[0].link.vote().unwrap().result, Some(1));
    net.wait(3.0);
    assert!(net.people[0].link.vote().is_none());
    assert_eq!(net.matches(), [1, 1]);

    // If the other one leaves, the one who asked decides alone.
    net.wait(40.0);
    net.propose(1, None);
    net.people[0].link.leave();
    net.wait(4.5);
    assert_eq!(net.people[1].matches, 2);
}

#[test]
fn every_map_works_online() {
    let mut net = Net::on_all_maps(2, 7, GOOD);
    for (number, map) in [Map::Viaduct, Map::Cistern, Map::Depot]
        .into_iter()
        .enumerate()
    {
        assert_eq!(net.people[0].link.maps(), Map::BOMB);
        net.propose(number % 2, Some(map));
        net.vote(1 - number % 2, 0);
        net.wait(4.0);
        assert_eq!(
            net.started(),
            format!("match {} started on {}", number + 2, map.name())
        );
        net.check_places();
        net.wait_for(Phase::Live);
        // Bots and people move about without the two sides disagreeing.
        let before = net.people[0].link.stats.corrections;
        let end = net.time + 15.0;
        while net.time < end {
            net.frame(|_, _| Keys {
                forward: 1.0,
                ..Keys::default()
            });
        }
        let corrections = net.people[0].link.stats.corrections - before;
        assert!(corrections < 5, "{map:?}: {corrections} corrections");
        assert_eq!(net.people[0].link.status, Status::Playing);
        // Each may ask once a minute.
        net.wait(20.0);
    }
}

#[test]
fn people_choose_the_next_map() {
    let mut net = Net::on_all_maps(3, 7, GOOD);
    net.end_match();
    let vote = net.people[0].link.vote().expect("a vote begins");
    assert_eq!(vote.about, About::NextMap);
    // The next in line comes first, and this one last.
    assert_eq!(vote.maps, [Map::Viaduct, Map::Cistern, Map::Depot]);
    net.vote(0, 1);
    net.vote(1, 0);
    net.vote(2, 1);
    // Everyone has voted, so nobody has to wait for the clock, but the score
    // stays up for its eight seconds.
    assert_eq!(net.people[0].link.vote().unwrap().result, Some(1));
    assert_eq!(net.matches(), [1, 1, 1]);
    net.wait(5.5);
    assert_eq!(net.started(), "match 2 started on Cistern");
    assert_eq!(net.matches(), [2, 2, 2]);
    net.check_places();

    // Without votes, it is the next one after 15 seconds.
    net.end_match();
    net.wait(13.0);
    assert_eq!(net.people[0].link.vote().unwrap().result, None);
    net.wait(5.0);
    assert_eq!(net.started(), "match 3 started on Depot");
}

#[test]
fn maps_change_without_people_too() {
    let mut net = Net::on_all_maps(1, 7, GOOD);
    net.people[0].link.leave();
    net.wait(1.0);
    assert_eq!(net.server.players(), 0);
    net.end_match();
    net.wait(8.0);
    assert_eq!(net.started(), "match 2 started on Viaduct");
}

#[test]
fn a_decision_outlives_the_match() {
    let mut net = Net::on_all_maps(1, 7, GOOD);
    // Alone, you decide at once.
    net.propose(0, Some(Map::Cistern));
    assert_eq!(net.people[0].link.vote().unwrap().result, Some(0));
    net.end_match();
    net.wait(3.0);
    assert_eq!(net.started(), "match 2 started on Cistern");
}

#[test]
fn only_maps_of_the_server_can_be_asked_for() {
    // This server has nothing but Depot.
    let mut net = Net::new(rounds(5, 7), vec![person(0, GOOD, 100.0)]);
    net.wait(2.0);
    net.propose(0, Some(Map::Cistern));
    net.propose(0, Some(Map::Practice));
    assert!(net.people[0].link.vote().is_none());
    // A vote for nothing is no problem.
    net.vote(0, 200);
    net.end_match();
    assert!(net.people[0].link.vote().is_none());
    net.wait(8.0);
    assert_eq!(net.started(), "match 2 started on Depot");
    net.propose(0, None);
    net.vote(0, 200);
    net.wait(3.0);
    assert_eq!(net.started(), "match 3 started on Depot");
}
