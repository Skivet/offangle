//! Bomb rounds: attackers plant, defenders stop them. No respawns until the
//! next round, and the sides swap at half time.

use crate::World;
use crate::arena::Level;
use crate::depot::Objective;
use crate::game::{Game, hurt};
use crate::grenade::{Kind, PORTAL_THROWS};
use crate::gun::Gun;
use crate::rifle::Weapon;
use crate::shop;
use glam::Vec3;
use serde::{Deserialize, Serialize};

const FREEZE_SECONDS: f64 = 5.0;
/// Shopping takes longer.
const SHOPPING_SECONDS: f64 = 12.0;
const ROUND_SECONDS: f64 = 100.0;
pub const BOMB_SECONDS: f64 = 35.0;
const AFTER_SECONDS: f64 = 4.0;
pub const PLANT_SECONDS: f32 = 3.0;
pub const DEFUSE_SECONDS: f32 = 5.0;
const REACH: f32 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Time to plan. Nobody can move.
    Freeze,
    Live,
    /// The round is decided.
    After,
    /// The match is.
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Bomb {
    Carried(usize),
    /// Thrown or dropped, and in the air until it rests.
    Dropped {
        pos: Vec3,
        vel: Vec3,
        /// Where whoever let go of it stood.
        from: Vec3,
        by: usize,
        at: f64,
        rested_at: Option<f64>,
    },
    Planted {
        pos: Vec3,
        site: usize,
        at: f64,
    },
    Defused {
        pos: Vec3,
    },
    Exploded {
        pos: Vec3,
    },
    /// What defenders know until they see it or it is planted.
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    Eliminated,
    Exploded,
    Defused,
    OutOfTime,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rounds {
    /// Counts from 1.
    pub number: u32,
    /// Rounds needed to win the match.
    pub first_to: u32,
    /// Won so far by each team; you are in team 0.
    pub wins: [u32; 2],
    /// The team that attacks this round.
    pub attackers: usize,
    pub phase: Phase,
    pub phase_ends: f64,
    pub bomb: Bomb,
    pub result: Option<(usize, Reason)>,
    /// Whether everything costs points.
    pub competitive: bool,
    /// Rounds each team lost in a row.
    pub losses: [u32; 2],
}

impl Rounds {
    pub fn new(first_to: u32, competitive: bool) -> Self {
        Self {
            number: 0,
            first_to,
            wins: [0; 2],
            attackers: 0,
            phase: Phase::After,
            phase_ends: 0.0,
            bomb: Bomb::Carried(0),
            result: None,
            competitive,
            losses: [0; 2],
        }
    }

    pub fn is_planted(&self) -> bool {
        matches!(self.bomb, Bomb::Planted { .. })
    }
}

impl Game {
    /// Whether this fighter belongs to the attackers of the current round.
    pub fn is_attacker(&self, who: usize) -> bool {
        let rounds = self.rounds.as_ref();
        rounds.is_some_and(|r| self.fighters[who].team == Some(r.attackers))
    }

    pub fn are_enemies(&self, a: usize, b: usize) -> bool {
        let team = |i: usize| self.fighters[i].team;
        a != b && (team(a).is_none() || team(a) != team(b))
    }

    fn alive_in(&self, team: usize) -> usize {
        let mates = self.fighters.iter().filter(|f| f.team == Some(team));
        mates.filter(|f| f.is_alive()).count()
    }

    /// How long holding the use key takes to do something here: planting or
    /// defusing. `None` if there is nothing to do.
    pub fn work_needed(&self, objective: Option<&Objective>, who: usize) -> Option<f32> {
        let (rounds, objective) = (self.rounds.as_ref()?, objective?);
        let fighter = &self.fighters[who];
        if rounds.phase != Phase::Live || !fighter.is_alive() || !fighter.body.on_ground {
            return None;
        }
        let pos = fighter.body.pos;
        match rounds.bomb {
            Bomb::Carried(carrier) if carrier == who => {
                let on_site = objective.sites.iter().any(|s| s.contains(pos));
                on_site.then_some(PLANT_SECONDS)
            }
            Bomb::Planted { pos: bomb, .. } if !self.is_attacker(who) => {
                (bomb.distance(pos) < REACH).then_some(DEFUSE_SECONDS)
            }
            _ => None,
        }
    }

    /// Whether someone has both hands on the bomb. Attackers only ever plant,
    /// and defenders defuse.
    pub fn is_planting(&self, who: usize) -> bool {
        let fighter = &self.fighters[who];
        fighter.work > 0.0 && fighter.is_alive() && self.is_attacker(who)
    }

    /// The part of `end_tick` that belongs to bomb rounds.
    pub(crate) fn update_rounds(&mut self, level: &Level) {
        let Some(objective) = &level.objective else {
            return;
        };
        let Some(mut rounds) = self.rounds.take() else {
            return;
        };
        let time = self.time;

        if rounds.phase == Phase::Live || rounds.phase == Phase::After {
            self.update_bomb(&mut rounds, objective, &level.world);
        }
        if rounds.phase == Phase::Live
            && let Some((winner, reason)) = self.decide(&rounds)
        {
            rounds.wins[winner] += 1;
            rounds.result = Some((winner, reason));
            self.pay(&mut rounds, winner);
            rounds.phase = Phase::After;
            rounds.phase_ends = time + AFTER_SECONDS;
        } else if time >= rounds.phase_ends {
            match rounds.phase {
                Phase::Freeze => {
                    rounds.phase = Phase::Live;
                    rounds.phase_ends = time + ROUND_SECONDS;
                }
                Phase::After if rounds.wins.contains(&rounds.first_to) => {
                    rounds.phase = Phase::Over;
                }
                Phase::After => self.start_round(&mut rounds, objective),
                Phase::Live | Phase::Over => {}
            }
        }
        self.rounds = Some(rounds);
    }

    fn update_bomb(&mut self, rounds: &mut Rounds, objective: &Objective, world: &World) {
        let time = self.time;
        match rounds.bomb {
            Bomb::Carried(who) => {
                let fighter = &self.fighters[who];
                let pos = fighter.body.pos;
                if !fighter.is_alive() {
                    // It falls where they died, even out of a jump.
                    let vel = fighter.body.vel * 0.5;
                    rounds.bomb = Bomb::let_go(who, pos, pos + Vec3::Y * 30.0, vel, time);
                    self.fighters[who].let_go_of_bomb();
                } else if fighter.work >= PLANT_SECONDS
                    && let Some(site) = objective.sites.iter().position(|s| s.contains(pos))
                {
                    rounds.bomb = Bomb::Planted {
                        pos,
                        site,
                        at: time,
                    };
                    self.fighters[who].let_go_of_bomb();
                    self.fighters[who].earn(shop::PLANT);
                }
            }
            Bomb::Dropped { .. } => match self.bomb_taker(world, rounds.attackers, rounds.bomb) {
                Some(who) => rounds.bomb = Bomb::Carried(who),
                None => self.bring_back(world, objective, &mut rounds.bomb),
            },
            Bomb::Planted { pos, at, .. } => {
                if let Some(hero) = self.fighters.iter_mut().find(|f| f.work >= DEFUSE_SECONDS) {
                    hero.earn(shop::DEFUSE);
                    rounds.bomb = Bomb::Defused { pos };
                } else if time >= at + BOMB_SECONDS {
                    rounds.bomb = Bomb::Exploded { pos };
                    for i in 0..self.fighters.len() {
                        let away = self.fighters[i].body.pos.distance(pos);
                        let damage = 500.0 * (-(away / 550.0).powi(2)).exp();
                        if self.fighters[i].is_alive() && damage > 1.0 {
                            // Nobody gets credit for these.
                            hurt(self, i, i, damage, pos, time, 0);
                        }
                    }
                }
            }
            Bomb::Defused { .. } | Bomb::Exploded { .. } | Bomb::Hidden => {}
        }
    }

    fn decide(&self, rounds: &Rounds) -> Option<(usize, Reason)> {
        let (attack, defend) = (rounds.attackers, 1 - rounds.attackers);
        match rounds.bomb {
            Bomb::Exploded { .. } => return Some((attack, Reason::Exploded)),
            Bomb::Defused { .. } => return Some((defend, Reason::Defused)),
            _ => {}
        }
        if self.alive_in(defend) == 0 {
            return Some((attack, Reason::Eliminated));
        }
        if rounds.is_planted() {
            return None;
        }
        if self.alive_in(attack) == 0 {
            return Some((defend, Reason::Eliminated));
        }
        (self.time >= rounds.phase_ends).then_some((defend, Reason::OutOfTime))
    }

    fn pay(&mut self, rounds: &mut Rounds, winner: usize) {
        let loser = 1 - winner;
        rounds.losses[winner] = 0;
        rounds.losses[loser] += 1;
        let mut loss = shop::for_loss(rounds.losses[loser]);
        if loser == rounds.attackers && matches!(rounds.bomb, Bomb::Defused { .. }) {
            loss += shop::PLANTED_ANYWAY;
        }
        for fighter in &mut self.fighters {
            let won = fighter.team == Some(winner);
            fighter.earn(if won { shop::WIN } else { loss });
        }
    }

    fn start_round(&mut self, rounds: &mut Rounds, objective: &Objective) {
        rounds.number += 1;
        rounds.attackers = (rounds.number >= rounds.first_to) as usize;
        rounds.phase = Phase::Freeze;
        rounds.phase_ends = self.time
            + if rounds.competitive {
                SHOPPING_SECONDS
            } else {
                FREEZE_SECONDS
            };
        // Both halves start from nothing.
        let fresh = rounds.number == 1 || rounds.number == rounds.first_to;
        if fresh {
            rounds.losses = [0; 2];
        }
        rounds.result = None;

        self.portals.fill([None; 2]);
        self.doomed.clear();
        self.flying.clear();
        self.loose.clear();
        self.smokes.clear();
        self.gaps.clear();
        self.sensors.clear();
        let mut places = [0; 2];
        for who in 0..self.fighters.len() {
            let team = self.fighters[who].team.expect("rounds are played in teams");
            let base = &objective.bases[(team != rounds.attackers) as usize];
            let place = places[team] + rounds.number as usize;
            places[team] += 1;
            let before = self.fighters[who].clone();
            self.arrive(who, base[place % base.len()]);
            let fighter = &mut self.fighters[who];
            fighter.protected_until = 0.0;
            let defends = team != rounds.attackers;
            if !rounds.competitive {
                fighter.grenades[Kind::Sensor as usize] = defends as u8;
                continue;
            }
            // Survivors keep what they have.
            let survived = before.is_alive() && !fresh;
            fighter.kept = before.main.map(|w| w.gun).filter(|_| survived);
            fighter.main = fighter.kept.map(Weapon::new);
            fighter.pistol = Weapon::new(if survived {
                before.pistol.gun
            } else {
                Gun::Pistol
            });
            fighter.portal_gun = survived && before.portal_gun;
            fighter.grenades = if survived { before.grenades } else { [0; 5] };
            // The other half went with the last round, so it is replaced.
            let halves = &mut fighter.grenades[Kind::Portal as usize];
            *halves = halves.next_multiple_of(PORTAL_THROWS);
            fighter.slot = fighter.best_slot();
            if fresh {
                fighter.points = shop::START;
            }
        }
        let attackers: Vec<usize> = (0..self.fighters.len())
            .filter(|&i| self.fighters[i].team == Some(rounds.attackers))
            .collect();
        rounds.bomb = Bomb::Carried(attackers[rounds.number as usize % attackers.len()]);
    }
}
