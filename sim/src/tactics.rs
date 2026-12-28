//! What each team is trying to do in a bomb round. Individual bots only know
//! their own orders.

use crate::arena::Level;
use crate::depot::{Hold, Lineup, Objective};
use crate::game::Game;
use crate::grenade::Kind;
use crate::random::Rng;
use crate::rounds::{Bomb, Phase};
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub goal: Vec3,
    pub look: Vec3,
    pub task: Task,
}

#[derive(Clone, Copy, Debug)]
pub enum Task {
    Wait,
    Throw(Lineup),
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
}

/// Throws one grenade of the lineup's kind; done once fewer than `had` are
/// left.
#[derive(Clone, Copy, Debug)]
struct Job {
    lineup: Lineup,
    had: u8,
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
    jobs: Vec<Option<Job>>,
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

impl Tactics {
    pub fn new(seed: u64, fighters: usize) -> Self {
        Self {
            rng: Rng::new(seed ^ 0x7AC7),
            round: 0,
            equipped: 0,
            site: 0,
            style: Style::Execute,
            go_at: None,
            jobs: vec![None; fighters],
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
            let started = game
                .rounds
                .as_ref()
                .is_some_and(|r| r.phase != Phase::Freeze);
            self.site = site;
            self.style = if started { Style::Rush } else { Style::Execute };
            self.go_at = None;
            if let Some(objective) = &level.objective {
                self.give_jobs(objective, game);
            }
        } else {
            self.alarm = Some((site, game.time + 15.0));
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
        self.ticks = self.ticks.wrapping_add(1);
        if !self.ticks.is_multiple_of(16) {
            return;
        }
        self.look_around(level, game);
        self.raise_alarm(objective, game);

        if self.go_at.is_none() && rounds.phase == Phase::Live {
            let left = rounds.phase_ends - game.time;
            let smokes_done = self.jobs.iter().enumerate().all(|(i, job)| match job {
                Some(job) if job.lineup.kind == Kind::Smoke && job.lineup.attack => {
                    is_done(game, i, job)
                }
                _ => true,
            });
            let in_place = self.style == Style::Rush || smokes_done;
            if in_place || left < 45.0 {
                // Smokes take a few seconds to land and spread.
                let wait = if self.style == Style::Rush { 0.0 } else { 4.0 };
                self.go_at = Some(game.time + wait);
            }
        }
    }

    fn plan(&mut self, objective: &Objective, game: &Game) {
        self.site = self.rng.index(objective.sites.len());
        self.style = match self.rng.unit() {
            r if r < 0.6 => Style::Execute,
            r if r < 0.82 => Style::Rush,
            _ => Style::Fake,
        };
        self.go_at = None;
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
        self.give_jobs(objective, game);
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
            self.jobs[i] = lineup.map(|lineup| Job {
                lineup,
                had: fighter.grenades[lineup.kind as usize],
            });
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
            if seen.count() >= 2 || smokes.count() >= 2 {
                self.alarm = Some((index, game.time + 8.0));
            }
        }
    }

    pub fn order(&self, who: usize, level: &Level, game: &Game) -> Order {
        let objective = level.objective.as_ref().expect("bomb map");
        let rounds = game.rounds.as_ref().expect("bomb rounds");
        if let Some(job) = &self.jobs[who]
            && !is_done(game, who, job)
            && !rounds.is_planted()
            // The flash comes last, just before going in.
            && (job.lineup.kind != Kind::Flash || self.go_at.is_some_and(|t| game.time > t - 1.8))
            && self.go_at.is_none_or(|t| game.time < t + 4.0)
        {
            return Order {
                goal: job.lineup.from,
                look: job.lineup.lands,
                task: Task::Throw(job.lineup),
            };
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
                };
            }
            _ => {}
        }
        if self.go_at.is_none_or(|t| game.time < t) {
            return Order {
                goal: site.gather[who % site.gather.len()],
                look: site.center(),
                task: Task::Wait,
            };
        }
        if bomb == Bomb::Carried(who) {
            return Order {
                goal: site.plant,
                look: site.guards[0].look,
                task: Task::Plant,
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
                };
            }
            let holds = &objective.sites[site].holds;
            return Order {
                goal: holds[who % holds.len()].pos,
                look: pos + Vec3::Y * 40.0,
                task: Task::Wait,
            };
        }
        let (place, post) = self.posts[who];
        let post = match self.alarm {
            // One stays behind, in case it is a fake.
            Some((site, _)) if site != place && !self.stays(who, game) => {
                let holds = &objective.sites[site].holds;
                holds[who % holds.len()]
            }
            _ => post,
        };
        Order {
            goal: post.pos,
            look: post.look,
            task: Task::Wait,
        }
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

fn is_done(game: &Game, who: usize, job: &Job) -> bool {
    let fighter = &game.fighters[who];
    !fighter.is_alive() || fighter.grenades[job.lineup.kind as usize] < job.had
}
