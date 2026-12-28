//! Every number that shapes how the game feels, with a range for the live
//! panel.

macro_rules! adjustable {
    (
        $(#[$struct_doc:meta])* $struct:ident
        flags { $($(#[$flag_doc:meta])* $flag:ident;)* }
        $($(#[$doc:meta])* $name:ident = $default:literal, $min:literal, $max:literal;)*
    ) => {
        $(#[$struct_doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $struct {
            $($(#[$doc])* pub $name: f32,)*
            $($(#[$flag_doc])* pub $flag: bool,)*
        }

        impl Default for $struct {
            fn default() -> Self {
                Self { $($name: $default,)* $($flag: false,)* }
            }
        }

        impl $struct {
            /// `(name, min, max)` for each numeric value.
            pub const FIELDS: &[(&str, f32, f32)] = &[$((stringify!($name), $min, $max),)*];

            pub fn get(&self, name: &str) -> Option<f32> {
                match name { $(stringify!($name) => Some(self.$name),)* _ => None }
            }

            /// Clamps to the field's range. Returns false for an unknown name.
            pub fn set(&mut self, name: &str, value: f32) -> bool {
                match name {
                    $(stringify!($name) => { self.$name = value.clamp($min, $max); true })*
                    _ => false,
                }
            }
        }
    };
}

adjustable! {
    /// Movement and gun feel, shared by everyone in the game.
    Tuning
    flags {
        /// Holding jump keeps hopping instead of needing a press per jump.
        auto_bhop;
    }
    /// Running speed with the rifle out; CS uses 215 for the AK and 250 for a
    /// knife.
    max_speed = 215.0, 100.0, 500.0;
    accelerate = 5.5, 1.0, 20.0;
    friction = 5.2, 0.0, 15.0;
    /// Friction acts as if you move at least this fast, which makes stops crisp.
    stop_speed = 80.0, 0.0, 200.0;
    air_accelerate = 12.0, 0.0, 200.0;
    /// Cap on speed gained along the strafe direction; low values are what
    /// make air-strafing a matter of turning rather than holding a key.
    air_speed_cap = 30.0, 0.0, 100.0;
    gravity = 800.0, 200.0, 1600.0;
    /// Launch speed; sqrt(2 * 800 * 57) clears 57 units.
    jump_speed = 301.99338, 100.0, 600.0;
    walk_scale = 0.52, 0.1, 1.0;
    duck_scale = 0.34, 0.1, 1.0;
    /// How fast the eyes move between standing and ducking.
    duck_eye_speed = 180.0, 50.0, 1000.0;
    /// Shots per minute.
    fire_rate = 600.0, 60.0, 1200.0;
    recoil_scale = 1.0, 0.0, 2.0;
    /// How quickly recoil settles after you stop firing, per second.
    recoil_recovery = 8.0, 1.0, 30.0;
    /// How much of the recoil the camera shows. Bullets always get all of it.
    camera_recoil = 0.45, 0.0, 1.0;
    /// Spread values are the largest random angle, in degrees.
    spread_still = 0.15, 0.0, 3.0;
    spread_moving = 9.0, 0.0, 20.0;
    spread_air = 15.0, 0.0, 30.0;
    spread_per_shot = 0.25, 0.0, 2.0;
    spread_recovery = 6.6, 1.0, 30.0;
}

adjustable! {
    /// How good the bots are. The default is the normal difficulty.
    BotSkill
    flags {}
    /// Seconds from seeing someone to acting on it.
    bot_reaction = 0.3, 0.05, 1.0;
    /// Typical aiming mistake, in degrees.
    bot_aim_error = 1.1, 0.0, 5.0;
    /// How sharply bots turn towards what they aim at.
    bot_turn_speed = 10.0, 2.0, 30.0;
    /// Share of the recoil pattern they pull back against.
    bot_recoil_control = 0.6, 0.0, 1.0;
    /// How often they go for the head.
    bot_headshots = 0.2, 0.0, 1.0;
}

impl BotSkill {
    pub fn easy() -> Self {
        Self {
            bot_reaction: 0.5,
            bot_aim_error: 2.2,
            bot_turn_speed: 6.0,
            bot_recoil_control: 0.3,
            bot_headshots: 0.05,
        }
    }

    pub fn hard() -> Self {
        Self {
            bot_reaction: 0.19,
            bot_aim_error: 0.55,
            bot_turn_speed: 16.0,
            bot_recoil_control: 0.85,
            bot_headshots: 0.4,
        }
    }
}
