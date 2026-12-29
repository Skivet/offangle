//! What each team is trying to do in a bomb round. Individual bots only know
//! their own orders.

use crate::arena::Level;
use crate::depot::{Hold, Lineup, Objective, Site, find_lineups};
use crate::game::Game;
use crate::grenade::{Kind, PORTAL_THROWS, blast_damage, portal_pair};
use crate::movement::STAND_EYE;
use crate::nav::Nav;
use crate::portal::{Portal, place};
use crate::random::Rng;
use crate::rounds::{Bomb, Phase};
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub goal: Vec3,
    pub look: Vec3,
    pub task: Task,
    /// The pair of portals to go through on the way.
    pub via: Option<usize>,
    /// Whether the plan needs this bot to open portals.
    pub buys_portals: bool,
    /// Whether this bot is the one to place a sensor at its site.
    pub buys_sensor: bool,
}

/// Orders start from this.
const NOWHERE: Order = Order {
    goal: Vec3::ZERO,
    look: Vec3::ZERO,
    task: Task::Wait,
    via: None,
    buys_portals: false,
    buys_sensor: false,
};

#[derive(Clone, Copy, Debug)]
pub enum Task {
    Wait,
    Throw(Lineup),
    Open(Shot),
    Plant,
    Defuse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Smoke off the site, flash, then go in together.
    Execute,
    /// Straight in, before the defenders are ready.
    Rush,
    /// Smoke one site, then attack the other.
    Fake,
    /// Smoke off the site, then come from in front and through portals.
    Portals,
}

/// Opens one end of a pair with the portal gun.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub from: Vec3,
    pub at: Vec3,
    pub end: usize,
}

/// The two shots that do the same as a link of the objective.
#[derive(Clone, Copy, Debug)]
pub struct ShotPair {
    pub site: usize,
    pub attack: bool,
    pub shots: [Shot; 2],
}

#[derive(Clone, Copy, Debug)]
enum Job {
    /// Throws one grenade of the lineup's kind; done once fewer than `had` are
    /// left.
    Throw {
        lineup: Lineup,
        had: u8,
        /// What to throw after that.
        then: Option<Lineup>,
    },
    /// Fires the portal gun until both ends are open, or gives up once it was
    /// fired `limit` times.
    Shoot { shots: [Shot; 2], limit: u32 },
}

impl Job {
    fn opens_portals(&self) -> bool {
        match self {
            Self::Throw { lineup, .. } => lineup.kind == Kind::Portal,
            Self::Shoot { .. } => true,
        }
    }
}

/// Where to stand for the shots of each link: the shortest way on foot, with
/// the wall in view and room for a portal on it.
fn find_shots(level: &Level, nav: &Nav) -> Vec<ShotPair> {
    let Some(objective) = &level.objective else {
        return Vec::new();
    };
    let opens = |from: Vec3, at: Vec3| -> Option<Portal> {
        let eye = from + Vec3::Y * STAND_EYE;
        let dir = (at - eye).normalize_or_zero();
        // Looking for room on a wall takes long, so only on the right one.
        let hit = eye + dir * (eye.distance(at) - 4.0);
        if !level.world.is_clear(eye, hit) {
            return None;
        }
        let portal = place(&level.world, eye, dir, std::iter::empty())?;
        (portal.center.distance(at) < 40.0).then_some(portal)
    };
    let links = objective.links.iter().filter_map(|link| {
        let attack = link[0].attack;
        let mut start = objective.bases[!attack as usize][2].pos;
        let mut shots = Vec::new();
        for (end, half) in link.iter().enumerate() {
            let far = nav.distances(start);
            let mut spots: Vec<usize> = (0..nav.nodes.len())
                .filter(|&i| far[i].is_finite())
                .collect();
            spots.sort_by(|&a, &b| far[a].total_cmp(&far[b]));
            let good = |&&i: &&usize| opens(nav.nodes[i], half.lands).is_some();
            let from = nav.nodes[*spots.iter().find(good)?];
            shots.push(Shot {
                from,
                at: half.lands,
                end,
            });
            start = from;
        }
        Some(ShotPair {
            site: link[0].site,
            attack,
            shots: [shots[0], shots[1]],
        })
    });
    links.collect()
}

/// From where each defender stands to where the attackers come in, by site.
fn find_sensor_throws(level: &Level) -> Vec<Lineup> {
    let sites = level.objective.iter().flat_map(|o| &o.sites).enumerate();
    let wanted = sites.flat_map(|(site, s)| {
        s.holds.iter().map(move |hold| {
            let from = [hold.pos.x, hold.pos.z];
            let to = hold.look.to_array();
            ("sensor", site, false, Kind::Sensor, from, to)
        })
    });
    find_lineups(&level.world, wanted.collect())
}

pub struct Tactics {
    rng: Rng,
    round: u32,
    /// The last round in which the jobs were given to those with grenades.
    equipped: u32,
    /// The site the attackers are going for, and how.
    pub site: usize,
    pub style: Style,
    /// When the attackers go in, once decided.
    go_at: Option<f64>,
    /// A person named the site this round, so nobody has to guess.
    called: bool,
    /// The other site people are pushing instead, and since when.
    pushed: Option<(usize, f64)>,
    /// Who makes portals this round, in each team.
    makers: [Option<usize>; 2],
    /// How many portals each fighter had passed when the attack began.
    passages: Vec<u32>,
    jobs: Vec<Option<Job>>,
    pub shot_pairs: Vec<ShotPair>,
    pub sensor_throws: Vec<Lineup>,
    pub answers: Vec<Lineup>,
    /// What defenders throw at attackers who wait outside, and until when.
    answering: Vec<Option<(Lineup, f64)>>,
    posts: Vec<(usize, Hold)>,
    /// The site the defenders are helping, and until when.
    pub alarm: Option<(usize, f64)>,
    /// Where each fighter was last seen by the other team, and when.
    pub sightings: Vec<Option<(Vec3, f64)>>,
    /// Fighters played by people, who take no orders.
    people: Vec<bool>,
    ticks: u32,
}

const MID: usize = 2;
/// From here on, someone much closer to one site than to the others is on the
/// way there.
const PUSH_DISTANCE: f32 = 1300.0;
/// Someone this close to where the bomb can be planted has gone in.
const INSIDE_DISTANCE: f32 = 150.0;
/// How long a person has to push another site before the team follows.
const PUSH_SECONDS: f64 = 1.0;
/// A sensor this close to the middle of a site watches over it.
const SENSOR_NEAR: f32 = 1100.0;
/// Attackers this close to where they gather are about to come in.
const WAITING_NEAR: f32 = 300.0;

/// From where each defender stands to where it hurts waiting attackers most.
fn find_answers(level: &Level) -> Vec<Lineup> {
    let sites = level.objective.iter().flat_map(|o| &o.sites).enumerate();
    let holds = sites.flat_map(|(site, s)| s.holds.iter().map(move |hold| (site, s, hold)));
    let wanted = holds.clone().flat_map(|(site, s, hold)| {
        let from = [hold.pos.x, hold.pos.z];
        let to = s.gather.iter().map(|g| g.to_array());
        to.map(move |to| ("answer", site, false, Kind::Blast, from, to))
    });
    let mut found = find_lineups(&level.world, wanted.collect()).into_iter();
    let mut answers = Vec::new();
    for (_, site, _) in holds {
        let damage = |l: &Lineup| {
            let all = site.gather.iter().map(|g| g.distance(l.lands));
            all.map(blast_damage).sum::<f32>()
        };
        let throws = found.by_ref().take(site.gather.len());
        let best = throws.max_by(|a, b| damage(a).total_cmp(&damage(b)));
        let best = best.expect("attackers gather somewhere");
        // A flash flies just like it.
        answers.extend([Kind::Blast, Kind::Flash].map(|kind| Lineup { kind, ..best }));
    }
    answers
}

impl Tactics {
    pub fn new(seed: u64, fighters: usize, level: &Level, nav: &Nav) -> Self {
        Self {
            rng: Rng::new(seed ^ 0x7AC7),
            round: 0,
            equipped: 0,
            site: 0,
            style: Style::Execute,
            go_at: None,
            called: false,
            pushed: None,
            makers: [None; 2],
            passages: vec![0; fighters],
            jobs: vec![None; fighters],
            shot_pairs: find_shots(level, nav),
            sensor_throws: find_sensor_throws(level),
            answers: find_answers(level),
            answering: vec![None; fighters],
            posts: Vec::new(),
            alarm: None,
            sightings: vec![None; fighters],
            people: vec![false; fighters],
            ticks: 0,
        }
    }

    pub fn set_person(&mut self, who: usize, person: bool) {
        self.people[who] = person;
    }

    /// The plan of a team in words.
    pub fn describe(&self, attacking: bool, objective: &Objective) -> String {
        let site = |i: usize| objective.sites[i].name;
        match (attacking, self.style, self.alarm) {
            (true, Style::Execute, _) => format!("Smoke and take {}", site(self.site)),
            (true, Style::Portals, _) => {
                format!("Portals behind {}", site(self.site))
            }
            (true, Style::Rush, _) => format!("Rush {}", site(self.site)),
            (true, Style::Fake, _) => {
                format!(
                    "Fake {}, then take {}",
                    site(1 - self.site),
                    site(self.site)
                )
            }
            (false, _, Some((i, _))) => format!("Everyone to {}", site(i)),
            (false, ..) => "Hold both sites".into(),
        }
    }

    /// The person decides: attack this site, or defend it with everyone.
    pub fn call(&mut self, who: usize, site: usize, level: &Level, game: &Game) {
        if game.is_attacker(who) {
            self.called = true;
            if let Some(objective) = &level.objective {
                self.attack_site(site, objective, game);
            }
        } else {
            self.alarm = Some((site, game.time + 15.0));
        }
    }

    fn attack_site(&mut self, site: usize, objective: &Objective, game: &Game) {
        let started = game
            .rounds
            .as_ref()
            .is_some_and(|r| r.phase != Phase::Freeze);
        self.site = site;
        self.style = if started { Style::Rush } else { Style::Execute };
        self.go_at = None;
        self.pushed = None;
        self.give_jobs(objective, game);
    }

    /// Sends the attackers in at some time.
    fn go(&mut self, at: f64, game: &Game) {
        self.go_at = Some(at);
        self.passages = game.fighters.iter().map(|f| f.body.passages).collect();
    }

    /// People show what they want by going there: the bots follow them to the
    /// other site, and don't let them go in alone.
    fn follow_people(&mut self, objective: &Objective, game: &Game, bomb: Bomb) {
        let attackers = game.fighters.iter().enumerate();
        let attackers = attackers.filter(|(i, f)| f.is_alive() && game.is_attacker(*i));
        let (people, bots): (Vec<_>, Vec<_>) = attackers.partition(|(i, _)| self.people[*i]);
        let is_inside = |site: usize, pos: Vec3| {
            let site = &objective.sites[site];
            pos.distance(pos.clamp(site.mins, site.maxs)) < INSIDE_DISTANCE
        };
        let is_pushing = |site: usize, pos: Vec3| {
            let away = |i: usize| objective.sites[i].center().distance(pos);
            let mut others = (0..objective.sites.len()).filter(|i| *i != site);
            away(site) < PUSH_DISTANCE && others.all(|other| away(site) < away(other) * 0.7)
        };

        let planned = self.site;
        let waiting = self.go_at.is_none_or(|t| game.time < t);
        if waiting && people.iter().any(|(_, f)| is_inside(planned, f.body.pos)) {
            self.go(game.time, game);
        }

        // Whoever goes along with the plan, or has called for it, settles it.
        let agreed = people.iter().any(|(_, f)| is_pushing(planned, f.body.pos));
        // Bots already on the site only leave it to follow the bomb.
        let busy = bots.iter().any(|(_, f)| is_inside(planned, f.body.pos));
        // Being seen at the wrong site first is part of a fake.
        let faking = self.style == Style::Fake && waiting;
        let other = (0..objective.sites.len()).find(|&site| {
            site != planned
                && people.iter().any(|&(i, f)| {
                    is_pushing(site, f.body.pos)
                        && (!busy || bomb == Bomb::Carried(i))
                        && (!faking || is_inside(site, f.body.pos))
                })
        });
        let Some(site) = other.filter(|_| !agreed && !self.called) else {
            self.pushed = None;
            return;
        };
        let since = match self.pushed {
            Some((before, since)) if before == site => since,
            _ => game.time,
        };
        self.pushed = Some((site, since));
        if game.time - since >= PUSH_SECONDS {
            self.attack_site(site, objective, game);
        }
    }

    /// Keeps the plan up to date. Call once per tick.
    pub fn update(&mut self, level: &Level, game: &Game) {
        let (Some(rounds), Some(objective)) = (&game.rounds, &level.objective) else {
            return;
        };
        if rounds.number != self.round {
            self.round = rounds.number;
            self.plan(objective, game);
        }
        // Only now is it known who bought which grenades.
        if rounds.phase != Phase::Freeze && self.equipped != self.round {
            self.equipped = self.round;
            self.give_jobs(objective, game);
        }
        for (job, fighter) in self.jobs.iter_mut().zip(&game.fighters) {
            if let Some(Job::Throw {
                lineup,
                had,
                then: Some(then),
            }) = *job
                && fighter.grenades[lineup.kind as usize] < had
            {
                *job = Some(Job::Throw {
                    lineup: then,
                    had: fighter.grenades[then.kind as usize],
                    then: None,
                });
            }
        }
        self.ticks = self.ticks.wrapping_add(1);
        if !self.ticks.is_multiple_of(16) {
            return;
        }
        self.look_around(level, game);
        self.believe_marks(game);
        self.raise_alarm(objective, game);
        if rounds.phase == Phase::Live && !rounds.is_planted() {
            self.follow_people(objective, game, rounds.bomb);
        }
        for who in 0..game.fighters.len() {
            self.answering[who] = self.answer(who, objective, game);
        }

        if self.go_at.is_none() && rounds.phase == Phase::Live {
            let left = rounds.phase_ends - game.time;
            let smokes_done = self.jobs.iter().enumerate().all(|(i, job)| match job {
                Some(job @ Job::Throw { lineup, .. })
                    if lineup.kind == Kind::Smoke && lineup.attack =>
                {
                    is_done(game, i, job)
                }
                _ => true,
            });
            let portals_done = self.style != Style::Portals
                || self.open_pair(0, game).is_some()
                || self.makers[0].is_none_or(|who| !game.fighters[who].is_alive());
            let in_place = self.style == Style::Rush || smokes_done && portals_done;
            if in_place || left < 45.0 {
                // Smokes take a few seconds to land and spread.
                let wait = if self.style == Style::Rush { 0.0 } else { 4.0 };
                self.go(game.time + wait, game);
            }
        }
    }

    fn plan(&mut self, objective: &Objective, game: &Game) {
        self.site = self.rng.index(objective.sites.len());
        // Someone who still has a portal gun is a reason to use it, unless
        // everyone gets one anyway.
        let gun = game.is_competitive() && self.gunner(true, game).is_some();
        self.style = match self.rng.unit() {
            r if gun && r < 0.5 => Style::Portals,
            r if r < 0.45 => Style::Execute,
            r if r < 0.65 => Style::Rush,
            r if r < 0.8 => Style::Fake,
            _ => Style::Portals,
        };
        self.go_at = None;
        self.called = false;
        self.pushed = None;
        self.alarm = None;
        self.sightings.fill(None);

        // Two to each site and one to mid, in a new order every round.
        let first = self.rng.index(2);
        let shuffle = self.rng.index(3);
        let mut places = [first, 1 - first, MID, first, 1 - first]
            .into_iter()
            .cycle();
        self.posts = (0..game.fighters.len())
            .map(|i| {
                let place = if game.is_attacker(i) {
                    0
                } else {
                    places.next().expect("endless")
                };
                let holds = match place {
                    MID => &objective.mid_holds,
                    site => &objective.sites[site].holds,
                };
                (place, holds[(i + shuffle) % holds.len()])
            })
            .collect();
        self.choose_makers(game);
        self.give_jobs(objective, game);
    }

    /// A bot with a portal gun, other than the one with the bomb.
    fn gunner(&self, attacks: bool, game: &Game) -> Option<usize> {
        let carrier = match game.rounds.as_ref().map(|r| r.bomb) {
            Some(Bomb::Carried(who)) => who,
            _ => usize::MAX,
        };
        (0..game.fighters.len()).find(|&i| {
            let free = i != carrier && !self.people[i];
            free && game.is_attacker(i) == attacks && game.fighters[i].portal_gun
        })
    }

    /// Someone other than the one with the bomb, and for the defenders the one
    /// who watches mid.
    fn choose_makers(&mut self, game: &Game) {
        let carrier = match game.rounds.as_ref().map(|r| r.bomb) {
            Some(Bomb::Carried(who)) => who,
            _ => usize::MAX,
        };
        let bots = |attacks: bool| {
            let all = 0..game.fighters.len();
            all.filter(move |&i| game.is_attacker(i) == attacks && i != carrier)
        };
        // Best of all someone with a portal gun.
        let armed = |attacks| {
            let gunner = self.gunner(attacks, game);
            gunner.filter(|_| game.is_competitive())
        };
        let attacker = armed(true).or_else(|| bots(true).rfind(|&i| !self.people[i]));
        let middle = bots(false).find(|&i| !self.people[i] && self.posts[i].0 == MID);
        let (gunner, chance) = (armed(false), self.rng.chance(0.35));
        self.makers = [
            attacker.filter(|_| self.style == Style::Portals),
            gunner.or(middle.filter(|_| chance)),
        ];
    }

    /// The pair that the maker of a team has opened.
    fn open_pair(&self, team: usize, game: &Game) -> Option<usize> {
        let maker = self.makers[team]?;
        let pairs = [maker, portal_pair(&game.portals, maker)];
        let open = |pair: &usize| game.portals[*pair].iter().all(Option::is_some);
        pairs.into_iter().find(open)
    }

    fn give_jobs(&mut self, objective: &Objective, game: &Game) {
        self.jobs.fill(None);
        let target = match self.style {
            Style::Fake => 1 - self.site,
            _ => self.site,
        };
        let attack = objective
            .lineups
            .iter()
            .filter(|l| l.attack && l.site == target);
        let mut attack: Vec<Lineup> = attack.copied().collect();
        if self.style == Style::Rush {
            attack.retain(|l| l.kind == Kind::Flash);
        }
        let carrier = match game.rounds.as_ref().map(|r| r.bomb) {
            Some(Bomb::Carried(who)) => who,
            _ => usize::MAX,
        };
        for (i, fighter) in game.fighters.iter().enumerate() {
            if self.people[i] || !fighter.is_alive() {
                continue;
            }
            let carries = |l: &Lineup| fighter.grenades[l.kind as usize] > 0;
            let lineup = if game.is_attacker(i) {
                let next = attack.iter().position(carries);
                next.filter(|_| i != carrier)
                    .map(|next| attack.remove(next))
            } else {
                // Now and then a defender smokes off the way in right away.
                let place = self.posts[i].0;
                let mut own = objective
                    .lineups
                    .iter()
                    .filter(|l| !l.attack && l.site == place && carries(l));
                own.next().copied().filter(|_| self.rng.chance(0.3))
            };
            let mut job = lineup.map(|lineup| (lineup, None));
            if fighter.grenades[Kind::Sensor as usize] > 0 && self.places_sensor(i, game) {
                let (place, post) = self.posts[i];
                let near = |l: &&Lineup| l.from.distance(post.pos);
                let throws = self.sensor_throws.iter().filter(|l| l.site == place);
                let first = throws.min_by(|a, b| near(a).total_cmp(&near(b)));
                job = first.map(|first| (*first, lineup));
            }
            let portals = fighter.grenades[Kind::Portal as usize] == PORTAL_THROWS;
            let attacks = game.is_attacker(i);
            if portals && self.makers[!attacks as usize] == Some(i) {
                let mut links = objective.links.iter();
                let link =
                    links.find(|l| l[0].attack == attacks && (!attacks || l[0].site == target));
                job = link.map(|[first, second]| (*first, Some(*second))).or(job);
            }
            self.jobs[i] = job.map(|(lineup, then)| Job::Throw {
                lineup,
                had: fighter.grenades[lineup.kind as usize],
                then,
            });
            if fighter.portal_gun && self.makers[!attacks as usize] == Some(i) {
                let mut pairs = self.shot_pairs.iter();
                let pair = pairs.find(|p| p.attack == attacks && (!attacks || p.site == target));
                if let Some(pair) = pair {
                    self.jobs[i] = Some(Job::Shoot {
                        shots: pair.shots,
                        limit: fighter.portal_shots + 6,
                    });
                }
            }
        }
        // Without portals it is an ordinary attack.
        let made = self.makers[0].and_then(|who| self.jobs[who]);
        let made = made.is_some_and(|job| job.opens_portals());
        if self.style == Style::Portals && !made && self.equipped == self.round {
            self.style = Style::Execute;
            self.makers[0] = None;
        }
    }

    /// Teammates tell each other what they see.
    fn look_around(&mut self, level: &Level, game: &Game) {
        for (i, seen) in game.fighters.iter().enumerate() {
            if !seen.is_alive() {
                self.sightings[i] = None;
                continue;
            }
            let spotted = game.fighters.iter().enumerate().any(|(j, f)| {
                let ahead = (seen.body.pos - f.body.pos).normalize_or_zero();
                f.is_alive()
                    && game.are_enemies(i, j)
                    && !f.is_blind(game.time)
                    && f.aim.dir().dot(ahead) > 0.5
                    && game
                        .sight(&level.world, f.body.eye(), seen.body.eye())
                        .is_some()
            });
            if spotted {
                self.sightings[i] = Some((seen.body.pos, game.time));
            }
        }
    }

    /// An enemy someone pointed out counts as seen, there and then.
    fn believe_marks(&mut self, game: &Game) {
        for mark in &game.marks {
            let Some(enemy) = mark.enemy.filter(|i| game.fighters[*i].is_alive()) else {
                continue;
            };
            let seen = &mut self.sightings[enemy];
            if seen.is_none_or(|(_, at)| at < mark.at) {
                *seen = Some((mark.pos, mark.at));
            }
        }
    }

    /// The blast or flash a defender throws at attackers who are known to wait
    /// outside.
    fn answer(&self, who: usize, objective: &Objective, game: &Game) -> Option<(Lineup, f64)> {
        let fighter = &game.fighters[who];
        let (place, post) = self.posts[who];
        let had = |l: &Lineup| fighter.grenades[l.kind as usize] > 0;
        let planted = game.rounds.as_ref().is_some_and(|r| r.is_planted());
        let bot = !self.people[who] && !game.is_attacker(who);
        if !bot || !fighter.is_alive() || place == MID || planted {
            return None;
        }
        let current = self.answering[who].filter(|(l, until)| game.time < *until && had(l));
        if current.is_some() {
            return current;
        }
        let posted = fighter.body.pos.distance(post.pos) < 80.0;
        let free = self.jobs[who].is_none_or(|job| is_done(game, who, &job));
        if !posted || !free {
            return None;
        }
        let site = &objective.sites[place];
        let outside = |p: Vec3| site.gather.iter().any(|g| g.distance(p) < WAITING_NEAR);
        let seen = self.sightings.iter().enumerate().filter(|(i, s)| {
            let fresh = s.is_some_and(|(pos, at)| game.time - at < 2.0 && outside(pos));
            game.is_attacker(*i) && fresh
        });
        if seen.count().max(heard_near(site, 1.0, game)) < 2 {
            return None;
        }
        let near = |l: &&Lineup| l.from.distance(fighter.body.pos);
        let throws = self.answers.iter().filter(|l| l.site == place && had(l));
        let first = throws.min_by(|a, b| near(a).total_cmp(&near(b)));
        first.map(|l| (*l, game.time + 3.0))
    }

    fn raise_alarm(&mut self, objective: &Objective, game: &Game) {
        self.alarm = self.alarm.filter(|(_, until)| game.time < *until);
        for (index, site) in objective.sites.iter().enumerate() {
            let seen = self.sightings.iter().enumerate().filter(|(i, s)| {
                game.is_attacker(*i)
                    && s.is_some_and(|(pos, at)| {
                        game.time - at < 4.0 && pos.distance(site.center()) < 800.0
                    })
            });
            let smokes = game
                .smokes
                .iter()
                .filter(|s| s.age(game.time) < 6.0 && s.pos.distance(site.center()) < 600.0);
            let heard = most_of_them(site, 1.0, game);
            if seen.count() >= 2 || smokes.count() >= 2 || heard {
                self.alarm = Some((index, game.time + 8.0));
            }
        }
    }

    pub fn order(&self, who: usize, level: &Level, game: &Game) -> Order {
        let mut order = self.plain_order(who, level, game);
        order.buys_portals = self.makers.contains(&Some(who));
        order.buys_sensor = self.places_sensor(who, game);
        let going = self.go_at.is_some_and(|t| game.time >= t) && self.style == Style::Portals;
        // Half of them come from behind, the others from in front.
        let mates = (0..who).filter(|&i| !game.are_enemies(who, i)).count();
        let behind = mates % 2 == 0 && game.fighters[who].body.passages == self.passages[who];
        let planted = game.rounds.as_ref().is_some_and(|r| r.is_planted());
        if going && behind && !planted && game.is_attacker(who) {
            order.via = self.open_pair(0, game);
        }
        order
    }

    fn plain_order(&self, who: usize, level: &Level, game: &Game) -> Order {
        let objective = level.objective.as_ref().expect("bomb map");
        let rounds = game.rounds.as_ref().expect("bomb rounds");
        if let Some(job) = &self.jobs[who]
            && !is_done(game, who, job)
            && !rounds.is_planted()
            && self.go_at.is_none_or(|t| game.time < t + 4.0)
        {
            let doing = |goal, look, task| Order {
                goal,
                look,
                task,
                ..NOWHERE
            };
            match job {
                // The flash comes last, just before going in.
                Job::Throw { lineup, .. }
                    if lineup.kind != Kind::Flash
                        || self.go_at.is_some_and(|t| game.time > t - 1.8) =>
                {
                    return doing(lineup.from, lineup.lands, Task::Throw(*lineup));
                }
                Job::Shoot { shots, .. } => {
                    let ready = |end| game.fighters[who].portal_wait(end, game.time) == 0.0;
                    let next = shots
                        .iter()
                        .find(|s| game.portals[who][s.end].is_none() && ready(s.end));
                    if let Some(shot) = next {
                        return doing(shot.from, shot.at, Task::Open(*shot));
                    }
                }
                _ => {}
            }
        }
        if game.is_attacker(who) {
            self.attack(who, objective, game, rounds.bomb)
        } else {
            self.defend(who, objective, game, rounds.bomb)
        }
    }

    fn attack(&self, who: usize, objective: &Objective, game: &Game, bomb: Bomb) -> Order {
        let hold = |hold: Hold| Order {
            goal: hold.pos,
            look: hold.look,
            task: Task::Wait,
            ..NOWHERE
        };
        let site = &objective.sites[self.site];
        match bomb {
            Bomb::Planted { site, .. } => {
                let guards = &objective.sites[site].guards;
                return hold(guards[who % guards.len()]);
            }
            Bomb::Dropped { pos, .. } if self.is_nearest(who, pos, game) => {
                return Order {
                    goal: pos,
                    look: site.center(),
                    task: Task::Wait,
                    ..NOWHERE
                };
            }
            _ => {}
        }
        if self.go_at.is_none_or(|t| game.time < t) {
            return Order {
                goal: site.gather[who % site.gather.len()],
                look: site.center(),
                task: Task::Wait,
                ..NOWHERE
            };
        }
        if bomb == Bomb::Carried(who) {
            return Order {
                goal: site.plant,
                look: site.guards[0].look,
                task: Task::Plant,
                ..NOWHERE
            };
        }
        hold(site.guards[who % site.guards.len()])
    }

    fn defend(&self, who: usize, objective: &Objective, game: &Game, bomb: Bomb) -> Order {
        if let Bomb::Planted { pos, site, .. } = bomb {
            if self.is_nearest(who, pos, game) {
                return Order {
                    goal: pos,
                    look: objective.sites[site].gather[0],
                    task: Task::Defuse,
                    ..NOWHERE
                };
            }
            let holds = &objective.sites[site].holds;
            return Order {
                goal: holds[who % holds.len()].pos,
                look: pos + Vec3::Y * 40.0,
                task: Task::Wait,
                ..NOWHERE
            };
        }
        let (place, post) = self.posts[who];
        if let Some((lineup, _)) = self.answering[who] {
            return Order {
                goal: lineup.from,
                look: lineup.lands,
                task: Task::Throw(lineup),
                ..NOWHERE
            };
        }
        let sure = |site: usize| most_of_them(&objective.sites[site], 12.0, game);
        let post = match self.alarm {
            // One stays behind, in case it is a fake.
            Some((site, _)) if site != place && (!self.stays(who, game) || sure(site)) => {
                let holds = &objective.sites[site].holds;
                holds[who % holds.len()]
            }
            _ => post,
        };
        Order {
            goal: post.pos,
            look: post.look,
            task: Task::Wait,
            ..NOWHERE
        }
    }

    /// One defender at each site.
    fn places_sensor(&self, who: usize, game: &Game) -> bool {
        let place = self.posts[who].0;
        let same =
            |i: &usize| !self.people[*i] && !game.is_attacker(*i) && self.posts[*i].0 == place;
        place != MID && (0..game.fighters.len()).find(same) == Some(who)
    }

    /// The first living defender of the other site keeps watching it.
    fn stays(&self, who: usize, game: &Game) -> bool {
        let place = self.posts[who].0;
        let same = |i: &usize| {
            !self.people[*i]
                && !game.is_attacker(*i)
                && game.fighters[*i].is_alive()
                && self.posts[*i].0 == place
        };
        place != MID && (0..game.fighters.len()).find(same) == Some(who)
    }

    /// Whether `who` is the closest bot of its team to a place.
    fn is_nearest(&self, who: usize, pos: Vec3, game: &Game) -> bool {
        let mates = game.fighters.iter().enumerate();
        let mates =
            mates.filter(|(i, f)| !self.people[*i] && f.is_alive() && !game.are_enemies(who, *i));
        let nearest = mates.min_by(|a, b| {
            let distance = |f: &crate::game::Fighter| f.body.pos.distance(pos);
            distance(a.1).total_cmp(&distance(b.1))
        });
        nearest.is_some_and(|(i, _)| i == who)
    }
}

/// How many enemies one sensor at a site heard in the last `seconds`.
fn heard_near(site: &Site, seconds: f64, game: &Game) -> usize {
    let sensors = game.sensors.iter();
    let near = sensors.filter(|s| s.pos.distance(site.center()) < SENSOR_NEAR);
    let counts = near.map(|s| s.count(game.time, seconds));
    counts.max().unwrap_or(0)
}

/// Most attackers running at one site is more than a trick.
fn most_of_them(site: &Site, seconds: f64, game: &Game) -> bool {
    let fighters = game.fighters.iter().enumerate();
    let living = fighters.filter(|(i, f)| game.is_attacker(*i) && f.is_alive());
    heard_near(site, seconds, game) * 2 > living.count()
}

fn is_done(game: &Game, who: usize, job: &Job) -> bool {
    let fighter = &game.fighters[who];
    let done = match job {
        Job::Throw { lineup, had, .. } => fighter.grenades[lineup.kind as usize] < *had,
        Job::Shoot { limit, .. } => {
            fighter.portal_shots >= *limit || game.portals[who].iter().all(Option::is_some)
        }
    };
    done || !fighter.is_alive()
}
