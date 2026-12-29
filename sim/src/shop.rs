//! Points: earned by playing well, spent before each round of a competitive
//! match. Elsewhere everything is free.

use crate::game::{Fighter, Game, Slot};
use crate::grenade::{Kind, PORTAL_THROWS};
use crate::gun::Gun;
use crate::rifle::Weapon;
use crate::rounds::Phase;
use serde::{Deserialize, Serialize};

pub const START: u32 = 800;
pub const MOST: u32 = 12_000;
pub const WIN: u32 = 3250;
/// For a lost round. Losing again and again pays more each time, so that
/// nobody is out of the match early.
const LOSS: u32 = 1400;
const LOSS_MORE: u32 = 500;
const LOSS_STEPS: u32 = 4;
pub const PLANT: u32 = 300;
pub const DEFUSE: u32 = 300;
/// For everyone in a team that planted but lost.
pub const PLANTED_ANYWAY: u32 = 600;
/// Outside of rounds a new gun can be picked for this long after a respawn.
const PICK_SECONDS: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    Gun(Gun),
    PortalGun,
    Grenade(Kind),
}

impl Item {
    /// The order they are offered in.
    pub const ALL: [Self; 12] = [
        Self::Gun(Gun::Heavy),
        Self::Gun(Gun::Smg),
        Self::Gun(Gun::Shotgun),
        Self::Gun(Gun::Rifle),
        Self::Gun(Gun::Marksman),
        Self::Gun(Gun::Sniper),
        Self::PortalGun,
        Self::Grenade(Kind::Smoke),
        Self::Grenade(Kind::Flash),
        Self::Grenade(Kind::Blast),
        Self::Grenade(Kind::Portal),
        Self::Grenade(Kind::Sensor),
    ];

    /// Whether you can carry only one of the two.
    pub fn takes_place_of(self, other: Self) -> bool {
        match (self, other) {
            (Item::Gun(a), Item::Gun(b)) => a.is_sidearm() == b.is_sidearm(),
            _ => false,
        }
    }

    pub fn price(self) -> u32 {
        match self {
            Item::Gun(Gun::Pistol) => 0,
            Item::Gun(Gun::Heavy) => 700,
            Item::Gun(Gun::Smg) => 1300,
            Item::Gun(Gun::Shotgun) => 1500,
            Item::Gun(Gun::Rifle) => 2700,
            Item::Gun(Gun::Marksman) => 3200,
            Item::Gun(Gun::Sniper) => 4750,
            // Two holes in the map, where you want them. A team has to save
            // up for one.
            Item::PortalGun => 4750,
            Item::Grenade(Kind::Smoke) => 300,
            Item::Grenade(Kind::Flash) => 200,
            Item::Grenade(Kind::Blast) => 300,
            Item::Grenade(Kind::Portal) => 1500,
            Item::Grenade(Kind::Sensor) => 400,
        }
    }
}

/// Points for a kill. The riskier the weapon, the more it pays.
pub fn reward(with: Slot, gun: Option<Gun>) -> u32 {
    match (with, gun) {
        (Slot::Knife, _) => 1500,
        (_, Some(Gun::Shotgun)) => 900,
        (_, Some(Gun::Smg)) => 600,
        (_, Some(Gun::Marksman)) => 200,
        (_, Some(Gun::Sniper)) => 100,
        _ => 300,
    }
}

pub fn for_loss(in_a_row: u32) -> u32 {
    LOSS + LOSS_MORE * (in_a_row.max(1) - 1).min(LOSS_STEPS)
}

/// How often one bought grenade can be thrown.
fn throws(kind: Kind) -> u8 {
    match kind {
        Kind::Portal => PORTAL_THROWS,
        _ => 1,
    }
}

impl Fighter {
    pub(crate) fn earn(&mut self, points: u32) {
        self.points = (self.points + points).min(MOST);
    }

    fn has(&self, item: Item, most: &[u8; 5]) -> bool {
        match item {
            Item::Gun(gun) if gun.is_sidearm() => self.pistol.gun == gun,
            Item::Gun(gun) => self.main.as_ref().is_some_and(|w| w.gun == gun),
            Item::PortalGun => self.portal_gun,
            Item::Grenade(kind) => self.grenades[kind as usize] >= most[kind as usize],
        }
    }

    fn give(&mut self, item: Item) {
        match item {
            Item::Gun(gun) if gun.is_sidearm() => {
                self.pistol = Weapon::new(gun);
                self.slot = self.best_slot();
            }
            Item::Gun(gun) => {
                self.main = Some(Weapon::new(gun));
                self.slot = Slot::Main;
            }
            Item::PortalGun => self.portal_gun = true,
            Item::Grenade(kind) => self.grenades[kind as usize] += throws(kind),
        }
    }

    fn give_back(&mut self, index: usize) {
        let item = self.bought.remove(index);
        self.points += item.price();
        match item {
            Item::Gun(gun) if gun.is_sidearm() => self.pistol = Weapon::new(Gun::Pistol),
            Item::Gun(_) => self.main = self.kept.map(Weapon::new),
            Item::PortalGun => self.portal_gun = false,
            Item::Grenade(kind) => self.grenades[kind as usize] -= throws(kind),
        }
        let empty = match self.slot {
            Slot::Main => self.main.is_none(),
            Slot::PortalGun => !self.portal_gun,
            Slot::Grenade(kind) => self.grenades[kind as usize] == 0,
            _ => false,
        };
        if empty {
            self.slot = self.best_slot();
        }
    }

    /// The main gun, or the pistol.
    pub fn best_slot(&self) -> Slot {
        if self.main.is_some() {
            Slot::Main
        } else {
            Slot::Pistol
        }
    }
}

impl Game {
    pub fn is_competitive(&self) -> bool {
        self.rounds.as_ref().is_some_and(|r| r.competitive)
    }

    /// Whether this side can have it.
    pub fn is_for(&self, who: usize, item: Item) -> bool {
        item != Item::Grenade(Kind::Sensor) || self.has_sensors(who)
    }

    /// Whether this fighter can buy, or pick a gun, right now.
    pub fn can_shop(&self, who: usize) -> bool {
        let fighter = &self.fighters[who];
        let in_time = match &self.rounds {
            Some(rounds) => rounds.phase == Phase::Freeze,
            None => self.endless || self.time < fighter.arrived_at + PICK_SECONDS,
        };
        fighter.is_alive() && in_time
    }

    /// Buys something, or returns it if there is no room for more. Where nothing
    /// costs points, picks the guns for this life and the next ones.
    pub(crate) fn shop(&mut self, who: usize, item: Item) {
        if item == Item::Gun(Gun::Pistol) {
            return;
        }
        let competitive = self.is_competitive();
        let mut item = item;
        if let (Item::Gun(gun), false) = (item, competitive) {
            let fighter = &mut self.fighters[who];
            if !gun.is_sidearm() {
                fighter.pick = gun;
            } else if fighter.pick_sidearm == gun {
                // The second time takes the usual pistol again.
                fighter.pick_sidearm = Gun::Pistol;
                item = Item::Gun(Gun::Pistol);
            } else {
                fighter.pick_sidearm = gun;
            }
        }
        if !self.can_shop(who) || !self.is_for(who, item) {
            return;
        }
        let most = self.loadout;
        let fighter = &mut self.fighters[who];
        if !competitive {
            if matches!(item, Item::Gun(_)) && !fighter.has(item, &most) {
                fighter.give(item);
            }
            return;
        }
        let price = item.price();
        if fighter.has(item, &most) {
            while let Some(index) = fighter.bought.iter().rposition(|b| *b == item) {
                fighter.give_back(index);
            }
            return;
        }
        // Another gun replaces the one bought before it.
        let other = fighter.bought.iter().position(|b| b.takes_place_of(item));
        let returned = other.map_or(0, |index| fighter.bought[index].price());
        if fighter.points + returned < price {
            return;
        }
        if let Some(index) = other {
            fighter.give_back(index);
        }
        fighter.points -= price;
        fighter.bought.push(item);
        fighter.give(item);
    }
}
