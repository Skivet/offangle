//! What sets the guns apart. `Tuning` describes the rifle; the others are
//! relative to it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gun {
    #[default]
    Rifle,
    /// Fast on its feet and strong up close.
    Smg,
    /// One hit to the head or two to the body at any distance, but it needs
    /// its scope.
    Marksman,
    /// Always there.
    Pistol,
    /// Takes the pistol's place. One hit to the head or two to the body, but
    /// only if you wait for it to settle.
    Heavy,
    /// Many small bullets at once. Deadly in a room, harmless across a street.
    Shotgun,
    /// One hit to the body kills, and the bullet goes on through people. Heavy,
    /// slow, and useless without its scope.
    Sniper,
}

#[derive(Debug)]
pub struct Stats {
    pub name: &'static str,
    /// Keeps firing while the trigger is held.
    pub automatic: bool,
    /// Seconds between shots, times the rifle's.
    pub interval: f32,
    pub magazine: u32,
    pub reload_seconds: f32,
    pub damage: f32,
    /// Damage left after every 500 units travelled.
    pub falloff: f32,
    /// Running speed, times the rifle's.
    pub pace: f32,
    pub recoil: f32,
    /// Spread standing still, moving, and from recent shots.
    pub still: f32,
    pub moving: f32,
    pub bloom: f32,
    /// How much closer everything looks with the sights up.
    pub zoom: f32,
    /// Seconds to raise the sights, and speed with them up.
    pub raise: f32,
    pub sights_pace: f32,
    /// Spread standing still with the sights up, on top of `still`.
    pub sights_still: f32,
    /// Bullets per shot, and how far they fan out, in degrees.
    pub pellets: u8,
    pub fan: f32,
    /// Damage to the head, times the usual.
    pub head: f32,
    /// How many units of wood a bullet gets through. It loses its damage evenly
    /// on the way.
    pub pierce: f32,
    /// Share of the damage a bullet keeps behind everyone it hits. At zero it
    /// stays in the first one.
    pub through: f32,
}

const RIFLE: Stats = Stats {
    name: "Rifle",
    automatic: true,
    interval: 1.0,
    magazine: 30,
    reload_seconds: 2.4,
    damage: 36.0,
    falloff: 0.98,
    pace: 1.0,
    recoil: 1.0,
    still: 1.0,
    moving: 1.0,
    bloom: 1.0,
    zoom: 1.35,
    raise: 1.0,
    sights_pace: 1.0,
    sights_still: 1.0,
    pellets: 1,
    fan: 0.0,
    head: 1.0,
    pierce: 160.0,
    through: 0.0,
};

const SMG: Stats = Stats {
    name: "SMG",
    interval: 0.75,
    magazine: 32,
    reload_seconds: 2.0,
    damage: 24.0,
    falloff: 0.87,
    pace: 240.0 / 215.0,
    recoil: 0.6,
    still: 3.0,
    moving: 0.35,
    bloom: 0.8,
    zoom: 1.2,
    raise: 0.8,
    sights_pace: 1.5,
    pierce: 100.0,
    ..RIFLE
};

const MARKSMAN: Stats = Stats {
    name: "Marksman rifle",
    automatic: false,
    interval: 4.5,
    magazine: 10,
    reload_seconds: 2.8,
    damage: 72.0,
    falloff: 0.995,
    pace: 200.0 / 215.0,
    recoil: 2.5,
    still: 14.0,
    bloom: 2.0,
    zoom: 3.0,
    raise: 1.7,
    sights_pace: 0.7,
    sights_still: 0.05,
    pierce: 260.0,
    ..RIFLE
};

const PISTOL: Stats = Stats {
    name: "Pistol",
    automatic: false,
    interval: 1.4,
    magazine: 13,
    reload_seconds: 1.9,
    damage: 30.0,
    falloff: 0.92,
    pace: 240.0 / 215.0,
    recoil: 1.4,
    still: 1.6,
    moving: 0.5,
    bloom: 2.2,
    zoom: 1.15,
    raise: 0.7,
    sights_pace: 1.5,
    pierce: 90.0,
    ..RIFLE
};

const HEAVY: Stats = Stats {
    name: "Heavy pistol",
    interval: 3.5,
    magazine: 7,
    reload_seconds: 2.2,
    damage: 55.0,
    falloff: 0.95,
    pace: 230.0 / 215.0,
    recoil: 3.6,
    still: 1.2,
    moving: 0.9,
    bloom: 5.0,
    raise: 0.85,
    sights_pace: 1.3,
    pierce: 160.0,
    ..PISTOL
};

const SHOTGUN: Stats = Stats {
    name: "Shotgun",
    automatic: false,
    interval: 8.5,
    magazine: 6,
    reload_seconds: 2.9,
    damage: 19.0,
    falloff: 0.7,
    pace: 225.0 / 215.0,
    recoil: 3.0,
    // The fan is what limits it, so it doesn't matter much how you move.
    still: 1.0,
    moving: 0.15,
    bloom: 0.5,
    zoom: 1.15,
    raise: 0.9,
    sights_pace: 1.5,
    pellets: 8,
    fan: 3.5,
    // Or a single stray one would kill from far away.
    head: 0.5,
    pierce: 0.0,
    ..RIFLE
};

const SNIPER: Stats = Stats {
    name: "Heavy sniper",
    automatic: false,
    interval: 15.0,
    magazine: 5,
    reload_seconds: 3.7,
    damage: 115.0,
    falloff: 0.995,
    pace: 175.0 / 215.0,
    recoil: 5.0,
    still: 22.0,
    moving: 1.5,
    bloom: 2.0,
    zoom: 4.0,
    raise: 2.6,
    sights_pace: 0.5,
    sights_still: 0.03,
    pierce: 280.0,
    through: 0.75,
    ..RIFLE
};

impl Gun {
    pub const ALL: [Self; 7] = [
        Self::Rifle,
        Self::Smg,
        Self::Marksman,
        Self::Pistol,
        Self::Heavy,
        Self::Shotgun,
        Self::Sniper,
    ];

    pub fn stats(self) -> &'static Stats {
        match self {
            Gun::Rifle => &RIFLE,
            Gun::Smg => &SMG,
            Gun::Marksman => &MARKSMAN,
            Gun::Pistol => &PISTOL,
            Gun::Heavy => &HEAVY,
            Gun::Shotgun => &SHOTGUN,
            Gun::Sniper => &SNIPER,
        }
    }

    /// Whether it goes where the pistol is.
    pub fn is_sidearm(self) -> bool {
        matches!(self, Gun::Pistol | Gun::Heavy)
    }

    pub fn damage_at(self, distance: f32) -> f32 {
        self.stats().damage * self.stats().falloff.powf(distance / 500.0)
    }
}
