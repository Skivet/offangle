//! Player movement: ground friction and acceleration, air-strafing, jumping,
//! ducking, sliding, stairs and surfing.

use crate::portal::{self, Portal, Space, carry_aim};
use crate::rifle::Aim;
use crate::{Hull, Trace, Tuning};
use glam::Vec3;
use serde::{Deserialize, Serialize};

const HALF_WIDTH: f32 = 16.0;
pub(crate) const STAND_HEIGHT: f32 = 72.0;
const DUCK_HEIGHT: f32 = 54.0;
pub const STAND_EYE: f32 = 64.0;
pub const DUCK_EYE: f32 = 46.0;
/// Ducking in the air pulls the feet up, which is what makes crouch-jumps
/// reach higher than plain ones.
const AIR_DUCK_LIFT: f32 = (STAND_HEIGHT - DUCK_HEIGHT) / 2.0;
const STEP_HEIGHT: f32 = 18.0;
/// Surfaces steeper than this (about 45.6 degrees) can't be stood on.
const WALKABLE_Y: f32 = 0.7;
/// Rising faster than this means leaving the ground, even right next to it.
const LEAVE_GROUND_SPEED: f32 = 140.0;
/// Acceleration is scaled as if running at least this fast, so slow-walking
/// and heavy weapons still respond immediately.
const MIN_ACCEL_SPEED: f32 = 250.0;
/// Slides begin above this share of running speed, and end below the other.
const SLIDE_FROM: f32 = 1.12;
const SLIDE_UNTIL: f32 = 0.55;

/// A vault begins this close to the wall, or a tenth of a second before it.
const VAULT_NEAR: f32 = 6.0;
const VAULT_SECONDS_AHEAD: f32 = 0.1;
/// Even from standing still, you get over the edge this fast.
const VAULT_SPEED: f32 = 120.0;
/// How far a vault goes on over the edge before it counts as failed.
const VAULT_FORWARD: f32 = 48.0;
/// Falling faster than this, nobody holds on to a ledge.
const VAULT_FALL: f32 = -200.0;

/// Nobody can stand on people who move faster than this.
const STEADY_SPEED: f32 = 60.0;
/// Feet stay this far above a head, as above any ground.
const HEAD_GAP: f32 = 1.0 / 32.0;
/// Heads coming up lift feet that are this little below them.
const HEAD_LIFT: f32 = 6.0;

/// Leaving a portal in the floor is at least this fast.
const FLOOR_EXIT_SPEED: f32 = 270.0;
/// Nothing gets faster than this. Portals in the floor and ceiling let people
/// fall forever, and in one tick nobody may get past a wall behind the exit.
pub(crate) const FASTEST: f32 = 3500.0;

/// Everything the player asked for during one tick.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Input {
    /// -1 to 1.
    pub forward: f32,
    /// -1 (left) to 1 (right).
    pub side: f32,
    /// Radians, increasing to the left.
    pub yaw: f32,
    /// Radians, increasing upward. Only matters when passing portals.
    pub pitch: f32,
    /// Jump was pressed since the last tick.
    pub jump_pressed: bool,
    pub jump_held: bool,
    pub duck: bool,
    /// Slow and silent.
    pub walk: bool,
    /// Faster, louder, and only forward.
    pub sprint: bool,
    /// Looking down the sights: accurate, but slow.
    pub aim: bool,
    /// Speed with what is in hand, as a share of the speed with the rifle. The
    /// game sets this itself.
    pub pace: f32,
    /// The same for the time to raise the sights, and the speed with them up.
    pub raise: f32,
    pub sights_pace: f32,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            forward: 0.0,
            side: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            jump_pressed: false,
            jump_held: false,
            duck: false,
            walk: false,
            sprint: false,
            aim: false,
            pace: 1.0,
            raise: 1.0,
            sights_pace: 1.0,
        }
    }
}

/// Pulling yourself over a ledge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vault {
    /// Height of the ledge.
    top: f32,
    /// Where to, and how fast once the feet are up there.
    over: Vec3,
    /// How far is left before giving up.
    left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// The bottom center of the player's box.
    pub pos: Vec3,
    pub vel: Vec3,
    pub on_ground: bool,
    /// The ground is a teammate.
    pub on_head: bool,
    pub ducked: bool,
    pub eye_height: f32,
    pub sliding: bool,
    /// Seconds on foot until a slide starts with a push again.
    pub slide_wait: f32,
    /// Seconds for which a jump pressed in the air still counts on landing.
    pub jump_wait: f32,
    pub vault: Option<Vault>,
    /// How far the sights are up, from 0 to 1.
    pub sights: f32,
    /// How portals turned the view since the start of the tick, to be added
    /// to the aim.
    pub turn: Aim,
    /// Portals passed so far, and the last way in and out.
    pub passages: u32,
    pub last_door: Option<(Portal, Portal)>,
}

impl State {
    pub fn at(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            on_ground: false,
            on_head: false,
            ducked: false,
            eye_height: STAND_EYE,
            sliding: false,
            slide_wait: 0.0,
            jump_wait: 0.0,
            vault: None,
            sights: 0.0,
            turn: Aim::default(),
            passages: 0,
            last_door: None,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * self.eye_height
    }

    /// Horizontal speed, the number players care about.
    pub fn speed(&self) -> f32 {
        self.vel.with_y(0.0).length()
    }

    pub fn hull(&self) -> Hull {
        hull(self.ducked)
    }

    /// Where someone else can stand: only on people who keep still with both
    /// feet on real ground, so there are no towers.
    pub fn shoulders(&self) -> Option<Vec3> {
        let steady = self.on_ground && !self.on_head && !self.sliding;
        let still = self.speed() < STEADY_SPEED && self.vault.is_none();
        let top = self.eye_height + STAND_HEIGHT - STAND_EYE;
        (steady && still).then_some(self.pos + Vec3::Y * top)
    }
}

fn hull(ducked: bool) -> Hull {
    let height = if ducked { DUCK_HEIGHT } else { STAND_HEIGHT };
    Hull {
        mins: Vec3::new(-HALF_WIDTH, 0.0, -HALF_WIDTH),
        maxs: Vec3::new(HALF_WIDTH, height, HALF_WIDTH),
    }
}

/// Advances the player by `dt`. A pure function, so clients can predict and
/// servers can replay it.
pub fn step<'a>(
    world: impl Into<Space<'a>>,
    tuning: &Tuning,
    state: &State,
    input: &Input,
    dt: f32,
) -> State {
    step_over(world, &[], tuning, state, input, dt)
}

/// The same with teammates to stand on: `heads` are the tops of theirs.
pub fn step_over<'a>(
    world: impl Into<Space<'a>>,
    heads: &[Vec3],
    tuning: &Tuning,
    state: &State,
    input: &Input,
    dt: f32,
) -> State {
    let mut mover = Mover {
        world: world.into(),
        heads,
        tuning,
        dt,
        s: *state,
    };
    mover.run(input);
    mover.s
}

/// Whether someone at `feet` stands over this head.
fn is_over(feet: Vec3, head: Vec3) -> bool {
    let away = (feet - head).abs();
    away.x < HALF_WIDTH * 2.0 && away.z < HALF_WIDTH * 2.0
}

/// The horizontal direction the keys point in, or zero.
pub fn wish_dir(input: &Input) -> Vec3 {
    let (sin, cos) = input.yaw.sin_cos();
    let forward = Vec3::new(-sin, 0.0, -cos);
    let right = Vec3::new(cos, 0.0, -sin);
    (forward * input.forward + right * input.side).normalize_or_zero()
}

struct Mover<'a> {
    world: Space<'a>,
    /// The tops of the heads that can be stood on.
    heads: &'a [Vec3],
    tuning: &'a Tuning,
    dt: f32,
    s: State,
}

impl Mover<'_> {
    /// Like tracing through the world, except that whoever comes down on a
    /// teammate's head stops there. From the side and from below they are air.
    fn trace(&self, start: Vec3, end: Vec3, hull: Hull) -> Trace {
        let mut trace = self.world.trace_person(start, end, hull);
        for head in self.heads {
            let (above, below) = (start.y - head.y, end.y - head.y);
            if above < -0.01 || below >= 0.0 || trace.start_solid {
                continue;
            }
            let fraction = (above / (above - below)).max(0.0);
            let at = start.lerp(end, fraction);
            if fraction < trace.fraction && is_over(at, *head) {
                trace.fraction = fraction;
                trace.end = at.with_y(head.y + HEAD_GAP);
                trace.normal = Vec3::Y;
            }
        }
        trace
    }

    /// The head these feet stand on.
    fn head_below(&self) -> Option<Vec3> {
        let feet = self.s.pos;
        let near = |head: &&Vec3| (feet.y - head.y).abs() < 0.1 && is_over(feet, **head);
        self.heads.iter().find(near).copied()
    }

    /// Someone who gets up takes along whoever stands on them.
    fn be_lifted(&mut self) {
        if self.s.vel.y > 0.0 && !self.s.on_ground {
            return;
        }
        let feet = self.s.pos;
        let under =
            |head: &&Vec3| (0.0..HEAD_LIFT).contains(&(head.y - feet.y)) && is_over(feet, **head);
        if let Some(head) = self.heads.iter().find(under) {
            let up = feet.with_y(head.y + HEAD_GAP);
            if !self.world.trace_person(feet, up, self.s.hull()).hit() {
                self.s.pos = up;
            }
        }
    }

    fn run(&mut self, input: &Input) {
        self.be_lifted();
        self.duck(input.duck);
        let raise = self.dt / (self.tuning.sights_seconds * input.raise).max(0.01);
        let raise = if input.aim { raise } else { -raise };
        self.s.sights = (self.s.sights + raise).clamp(0.0, 1.0);

        // Only running counts, so jumping from slide to slide doesn't pay off.
        if self.s.on_ground && !self.s.sliding {
            self.s.slide_wait = (self.s.slide_wait - self.dt).max(0.0);
        }

        if self.s.vault.is_some() {
            self.vault(input);
            return;
        }

        // Half of gravity before the move and half after makes jump height
        // independent of the tick rate.
        let half_gravity = 0.5 * self.tuning.gravity * self.dt;
        self.s.vel.y -= half_gravity;

        let wants_jump = input.jump_pressed || (self.tuning.auto_bhop && input.jump_held);
        if self.s.on_ground && (wants_jump || self.s.jump_wait > 0.0) {
            // Leaving before friction runs is what lets a well-timed hop keep
            // its speed.
            self.limit_hop(input);
            self.s.on_ground = false;
            self.s.jump_wait = 0.0;
            self.s.vel.y = self.tuning.jump_speed - half_gravity;
        } else if wants_jump {
            self.s.jump_wait = self.tuning.jump_early;
        } else {
            self.s.jump_wait = (self.s.jump_wait - self.dt).max(0.0);
        }

        let input = &Input {
            yaw: input.yaw + self.s.turn.yaw,
            ..*input
        };
        let dir = wish_dir(input);
        let start = self.s.pos;
        if self.s.on_ground {
            self.s.vel.y = 0.0;
            self.update_slide(input);
            if self.s.sliding {
                self.slide(dir);
            } else {
                self.friction();
                self.walk_move(dir, self.ground_speed(input));
            }
        } else {
            self.s.sliding = false;
            if input.jump_held && !input.duck && input.forward > 0.5 && self.grab_ledge(dir) {
                return;
            }
            self.air_move(dir);
        }

        self.pass_portal(start, input);
        self.find_ground();
        self.s.vel.y -= half_gravity;
        self.s.vel = self.s.vel.clamp_length_max(FASTEST);
        if self.s.on_ground {
            self.s.vel.y = 0.0;
        }
    }

    /// Starts a vault if there is a ledge right ahead that the hands can reach,
    /// and room to stand on it.
    fn grab_ledge(&mut self, dir: Vec3) -> bool {
        let reach = self.tuning.vault_reach;
        if reach <= 0.0 || self.s.vel.y < VAULT_FALL || dir == Vec3::ZERO {
            return false;
        }
        let (hull, pos) = (self.s.hull(), self.s.pos);
        let towards = self.s.vel.dot(dir).max(0.0);
        let near = dir * (towards * VAULT_SECONDS_AHEAD).max(VAULT_NEAR);
        let wall = self.world.trace_person(pos, pos + near, hull);
        if !wall.hit()
            || wall.start_solid
            || wall.normal.y.abs() > 0.1
            || wall.normal.dot(dir) > -0.6
        {
            return false;
        }
        // Up, over the edge and back down.
        let up = self
            .world
            .trace_person(pos, pos + Vec3::Y * reach, hull)
            .end;
        let there = up + near * wall.fraction + dir * 8.0;
        if self.world.trace_person(up, there, hull).hit() {
            return false;
        }
        let ledge = self
            .world
            .trace_person(there, there - Vec3::Y * reach, hull);
        if !ledge.hit() || ledge.start_solid || ledge.normal.y < WALKABLE_Y {
            return false;
        }
        // Never faster than you came.
        let over = dir * towards.max(VAULT_SPEED);
        self.s.vault = Some(Vault {
            top: ledge.end.y,
            over,
            left: VAULT_FORWARD,
        });
        self.s.vel = Vec3::ZERO;
        true
    }

    /// Up along the wall, then over the edge until there is ground below.
    fn vault(&mut self, input: &Input) {
        let Some(mut vault) = self.s.vault else {
            return;
        };
        let (start, hull) = (self.s.pos, self.s.hull());
        let missing = vault.top + 0.1 - start.y;
        let way = if missing > 0.0 {
            Vec3::Y * missing.min(self.tuning.vault_climb * self.dt)
        } else {
            vault.over * self.dt
        };
        let moved = self.world.trace_person(start, start + way, hull);
        self.s.pos = moved.end;
        self.s.vel = way / self.dt;
        if missing <= 0.0 {
            vault.left -= way.length();
        }
        self.s.vault = Some(vault);
        let passages = self.s.passages;
        let turned = Input {
            yaw: input.yaw + self.s.turn.yaw,
            ..*input
        };
        self.pass_portal(start, &turned);
        if moved.hit() || moved.start_solid || vault.left <= 0.0 || self.s.passages != passages {
            self.s.vault = None;
        } else if missing <= 0.0 {
            self.find_ground();
            if self.s.on_ground {
                self.s.vault = None;
            }
        }
    }

    /// Every hop loses a share of what is above sprinting speed, so chaining
    /// them only pays off with good strafing. Jumping out of a slide that began
    /// with a push is free.
    fn limit_hop(&mut self, input: &Input) {
        let sprint = self.tuning.max_speed * input.pace * self.tuning.sprint_scale;
        let speed = self.s.speed();
        // The wait only starts to run down after the slide.
        let pushed = self.s.sliding && self.s.slide_wait == self.tuning.slide_wait;
        if speed > sprint && !pushed {
            let kept = (sprint + (speed - sprint) * self.tuning.hop_keep) / speed;
            self.s.vel.x *= kept;
            self.s.vel.z *= kept;
        }
    }

    /// Ducking with more than running speed starts a slide, and so does landing
    /// ducked. Out of a sprint it gets a push, but only some time after the last
    /// one. Without the push it carries on with the speed you have.
    fn update_slide(&mut self, input: &Input) {
        let running = self.tuning.max_speed * input.pace;
        let speed = self.s.vel.length();
        if self.s.sliding {
            self.s.sliding = self.s.ducked && input.duck && speed > running * SLIDE_UNTIL;
            return;
        }
        let fast = speed > running * SLIDE_FROM && !input.aim;
        if !(self.s.ducked && input.duck && fast) {
            return;
        }
        self.s.sliding = true;
        if input.sprint && input.forward > 0.5 && self.s.slide_wait == 0.0 {
            self.s.slide_wait = self.tuning.slide_wait;
            self.s.vel *= (running * self.tuning.slide_scale / speed).max(1.0);
        }
    }

    fn slide(&mut self, dir: Vec3) {
        // Down a slope it keeps going, up a slope it ends sooner.
        let below = self.s.pos - Vec3::Y * 2.0;
        let floor = self.world.trace_person(self.s.pos, below, self.s.hull());
        if floor.hit() && floor.normal.y < 0.999 {
            let downhill = floor.normal.with_y(0.0) * floor.normal.y;
            self.s.vel += downhill * self.tuning.gravity * self.dt;
        }
        let speed = self.s.vel.length();
        // Keys bend the way, but never add speed.
        let bent = self.s.vel + dir * self.tuning.slide_steer * self.dt;
        let left = (speed - self.tuning.slide_drag * self.dt).max(0.0);
        self.s.vel = bent.normalize_or_zero() * left;
        self.walk_move(Vec3::ZERO, 0.0);
    }

    /// Comes out of the other portal once the middle of the body crosses one.
    fn pass_portal(&mut self, start: Vec3, input: &Input) {
        let hull = self.s.hull();
        let middle = (hull.mins + hull.maxs) / 2.0;
        let Some((entry, exit)) = self.world.crossed(start + middle, self.s.pos + middle) else {
            return;
        };

        // Always upright on the other side, and fully inside the opening.
        let half = (hull.maxs - hull.mins) / 2.0;
        let arrived = entry.carry_point(exit, self.s.pos + middle) - exit.center;
        let fit = |axis: Vec3, opening: f32| {
            let room = (opening - half.dot(axis.abs()) - 0.02).max(0.0);
            axis * arrived.dot(axis).clamp(-room, room)
        };
        let center = exit.center
            + fit(exit.right(), portal::HALF_WIDTH)
            + fit(exit.up, portal::HALF_HEIGHT)
            + exit.normal * arrived.dot(exit.normal).max(0.0);

        let pos = center - middle;
        if !self.world.is_free(pos, hull) {
            // Something blocks the exit, so the entrance acts as a wall.
            self.s.pos = start;
            self.s.vel -= entry.normal * self.s.vel.dot(entry.normal);
            return;
        }
        self.s.pos = pos;
        self.s.vel = entry.carry_dir(exit, self.s.vel);
        if exit.normal.y > 0.5 {
            // Enough to clear the rim instead of falling straight back in.
            self.s.vel.y = self.s.vel.y.max(FLOOR_EXIT_SPEED);
        }
        // `input.yaw` already includes earlier turns, `input.pitch` doesn't.
        let aim = Aim {
            yaw: input.yaw,
            pitch: input.pitch + self.s.turn.pitch,
        };
        let turned = carry_aim(entry, exit, aim);
        self.s.turn.yaw += turned.yaw - aim.yaw;
        self.s.turn.pitch += turned.pitch - aim.pitch;
        self.s.passages += 1;
        self.s.last_door = Some((*entry, *exit));
    }

    fn ground_speed(&self, input: &Input) -> f32 {
        let scale = if self.s.ducked {
            self.tuning.duck_scale
        } else if input.aim {
            self.tuning.sights_speed * input.sights_pace
        } else if input.walk {
            self.tuning.walk_scale
        } else if input.sprint && input.forward > 0.5 {
            self.tuning.sprint_scale
        } else {
            1.0
        };
        self.tuning.max_speed * input.pace * scale
    }

    fn duck(&mut self, want: bool) {
        if want && !self.s.ducked {
            self.s.ducked = true;
            if !self.s.on_ground {
                self.shift_feet(AIR_DUCK_LIFT);
            }
        } else if !want && self.s.ducked {
            let lowered = self.s.pos - Vec3::Y * AIR_DUCK_LIFT;
            let free = self.world.is_free(lowered, hull(false))
                && !self.trace(self.s.pos, lowered, hull(false)).hit();
            if !self.s.on_ground && free {
                self.s.ducked = false;
                self.shift_feet(-AIR_DUCK_LIFT);
            } else if self.world.is_free(self.s.pos, hull(false)) {
                self.s.ducked = false;
            }
        }

        let target = if self.s.ducked { DUCK_EYE } else { STAND_EYE };
        let max_change = self.tuning.duck_eye_speed * self.dt;
        self.s.eye_height += (target - self.s.eye_height).clamp(-max_change, max_change);
    }

    /// Moves the feet without moving the eyes.
    fn shift_feet(&mut self, up: f32) {
        self.s.pos.y += up;
        self.s.eye_height -= up;
    }

    fn friction(&mut self) {
        let speed = self.s.vel.length();
        if speed < 0.1 {
            self.s.vel = Vec3::ZERO;
            return;
        }
        let drop = speed.max(self.tuning.stop_speed) * self.tuning.friction * self.dt;
        self.s.vel *= (speed - drop).max(0.0) / speed;
    }

    fn walk_move(&mut self, dir: Vec3, wish_speed: f32) {
        let room = wish_speed - self.s.vel.dot(dir);
        if room > 0.0 {
            let gain = self.tuning.accelerate * wish_speed.max(MIN_ACCEL_SPEED) * self.dt;
            self.s.vel += dir * gain.min(room);
        }
        if self.s.vel.length_squared() < 1.0 {
            self.s.vel = Vec3::ZERO;
            return;
        }

        let dest = self.s.pos + self.s.vel * self.dt;
        if self.trace(self.s.pos, dest, self.s.hull()).hit() {
            self.step_move();
        } else {
            self.s.pos = dest;
        }
        self.stay_on_ground();
    }

    fn air_move(&mut self, dir: Vec3) {
        let room = self.tuning.max_speed.min(self.tuning.air_speed_cap) - self.s.vel.dot(dir);
        if room > 0.0 {
            let gain = self.tuning.air_accelerate * self.tuning.max_speed * self.dt;
            self.s.vel += dir * gain.min(room);
        }
        self.slide_move();
    }

    /// Moves along the velocity, sliding off whatever is in the way.
    fn slide_move(&mut self) {
        let original = self.s.vel;
        let mut time_left = self.dt;
        let mut planes: Vec<Vec3> = Vec::with_capacity(4);

        for _ in 0..4 {
            if self.s.vel == Vec3::ZERO {
                break;
            }
            let dest = self.s.pos + self.s.vel * time_left;
            let trace = self.trace(self.s.pos, dest, self.s.hull());
            if trace.start_solid {
                self.s.vel = Vec3::ZERO;
                return;
            }
            self.s.pos = trace.end;
            if !trace.hit() {
                return;
            }
            time_left *= 1.0 - trace.fraction;
            planes.push(trace.normal);

            let start_vel = self.s.vel;
            let clear_of_all = planes
                .iter()
                .map(|&n| clip(start_vel, n))
                .find(|v| planes.iter().all(|n| v.dot(*n) >= -0.001));
            self.s.vel = match (clear_of_all, planes.as_slice()) {
                (Some(vel), _) => vel,
                // Wedged between two surfaces: follow the crease.
                (None, [a, b]) => {
                    let crease = a.cross(*b).normalize_or_zero();
                    crease * crease.dot(start_vel)
                }
                _ => Vec3::ZERO,
            };
            // Never bounce backwards out of a corner.
            if self.s.vel.dot(original) <= 0.0 {
                self.s.vel = Vec3::ZERO;
            }
        }
    }

    /// Tries the move both along the floor and from one stair higher, and
    /// keeps whichever got further.
    fn step_move(&mut self) {
        let start = self.s;
        self.slide_move();
        let along_floor = self.s;

        self.s = start;
        let rise = Vec3::Y * (STEP_HEIGHT + 1.0 / 32.0);
        self.s.pos = self.trace(start.pos, start.pos + rise, start.hull()).end;
        self.slide_move();
        let down = self.trace(self.s.pos, self.s.pos - rise, start.hull());
        self.s.pos = down.end;

        let travelled = |s: &State| (s.pos - start.pos).with_y(0.0).length_squared();
        let landed = down.hit() && down.normal.y >= WALKABLE_Y;
        if !landed || travelled(&along_floor) > travelled(&self.s) {
            self.s = along_floor;
        }
    }

    /// Hugs the floor when walking down stairs and slopes.
    fn stay_on_ground(&mut self) {
        let hull = self.s.hull();
        let top = self.trace(self.s.pos, self.s.pos + Vec3::Y * 2.0, hull).end;
        let down = self.trace(top, self.s.pos - Vec3::Y * STEP_HEIGHT, hull);
        if down.hit() && !down.start_solid && down.normal.y >= WALKABLE_Y {
            self.s.pos = down.end;
        }
    }

    fn find_ground(&mut self) {
        self.s.on_ground = false;
        self.s.on_head = false;
        if self.s.vel.y > LEAVE_GROUND_SPEED {
            return;
        }
        let down = self.trace(self.s.pos, self.s.pos - Vec3::Y * 2.0, self.s.hull());
        if down.hit() && down.normal.y >= WALKABLE_Y {
            self.s.on_ground = true;
            self.s.pos = down.end;
            self.s.on_head = self.head_below().is_some();
        }
    }
}

/// Removes the part of `vel` that points into a surface.
fn clip(vel: Vec3, normal: Vec3) -> Vec3 {
    let out = vel - normal * vel.dot(normal);
    out - normal * out.dot(normal).min(0.0)
}
