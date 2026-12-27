use crate::to_meters;
use godot::classes::input::MouseMode;
use godot::classes::{
    Camera3D, INode3D, InputEvent, InputEventKey, InputEventMouseButton, InputEventMouseMotion,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;
use sim::movement::wish_dir;
use sim::{Input, State, TICK, Tuning, World, arena, step};

/// Degrees turned per mouse count at sensitivity 1, as in Counter-Strike.
const DEGREES_PER_COUNT: f32 = 0.022;
const MAX_PITCH: f32 = 89.0;
/// After a long hitch, slow down rather than simulate a burst of ticks.
const MAX_FRAME_TIME: f32 = 0.1;
/// Below this share of full speed, rifles in CS are accurate.
const ACCURATE_SPEED: f32 = 0.34;
/// How quickly the camera catches up after a stair, per second.
const STAIR_SMOOTHING: f32 = 18.0;

/// Runs the simulation at a fixed rate and draws the camera at any rate.
#[derive(GodotClass)]
#[class(init, base = Node3D)]
struct Player {
    /// The same scale as Counter-Strike's `sensitivity`.
    #[export]
    #[init(val = 1.5)]
    sensitivity: f32,

    #[init(val = arena::gray_room())]
    world: World,
    tuning: Tuning,
    #[init(val = State::at(arena::SPAWN))]
    state: State,

    yaw: f32,
    pitch: f32,
    jump_pressed: bool,
    /// Time not yet covered by a full tick.
    leftover: f32,

    last_drawn: Option<State>,
    stair_offset: f32,
    braking_ticks: Option<u32>,
    last_stop_ms: f32,

    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for Player {
    fn ready(&mut self) {
        let mut input = godot::classes::Input::singleton();
        // Deliver every mouse report instead of one merged event per frame.
        input.set_use_accumulated_input(false);
        input.set_mouse_mode(MouseMode::CAPTURED);
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        let mut input = godot::classes::Input::singleton();
        let captured = input.get_mouse_mode() == MouseMode::CAPTURED;

        if let Ok(motion) = event.clone().try_cast::<InputEventMouseMotion>() {
            if captured {
                let turn = motion.get_screen_relative() * self.sensitivity * DEGREES_PER_COUNT;
                self.yaw = (self.yaw - turn.x.to_radians()).rem_euclid(std::f32::consts::TAU);
                let limit = MAX_PITCH.to_radians();
                self.pitch = (self.pitch - turn.y.to_radians()).clamp(-limit, limit);
            }
        } else if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            if button.is_pressed() {
                match button.get_button_index() {
                    MouseButton::WHEEL_DOWN if captured => self.jump_pressed = true,
                    MouseButton::LEFT if !captured => input.set_mouse_mode(MouseMode::CAPTURED),
                    _ => {}
                }
            }
        } else if let Ok(key) = event.try_cast::<InputEventKey>()
            && key.is_pressed()
            && !key.is_echo()
        {
            match key.get_physical_keycode() {
                Key::SPACE => self.jump_pressed = true,
                Key::R => self.respawn(),
                Key::ESCAPE => input.set_mouse_mode(MouseMode::VISIBLE),
                _ => {}
            }
        }
    }

    fn process(&mut self, delta: f64) {
        let mut input = self.read_input();
        self.leftover += (delta as f32).min(MAX_FRAME_TIME);
        while self.leftover >= TICK {
            self.leftover -= TICK;
            self.state = step(&self.world, &self.tuning, &self.state, &input, TICK);
            self.measure_stop(&input);
            self.jump_pressed = false;
            input.jump_pressed = false;
        }

        // Draw where the player is right now by simulating the partial tick,
        // instead of blending old ticks and showing movement late.
        let now = step(
            &self.world,
            &self.tuning,
            &self.state,
            &input,
            self.leftover,
        );
        self.draw(now, delta as f32);
    }
}

#[godot_api]
impl Player {
    #[func]
    fn respawn(&mut self) {
        self.state = State::at(arena::SPAWN);
        self.last_drawn = None;
        self.stair_offset = 0.0;
        self.yaw = 0.0;
        self.pitch = 0.0;
    }

    /// Places the player, in Source units and degrees. For tools and tests.
    #[func]
    fn teleport(&mut self, pos: Vector3, yaw: f32, pitch: f32) {
        self.respawn();
        self.state.pos = sim::Vec3::new(pos.x, pos.y, pos.z);
        self.yaw = yaw.to_radians();
        self.pitch = pitch.to_radians();
    }

    #[func]
    fn get_speed(&self) -> f32 {
        self.state.speed()
    }

    #[func]
    fn is_on_ground(&self) -> bool {
        self.state.on_ground
    }

    /// Time the last stop took to become accurate; zero before the first.
    #[func]
    fn get_last_stop_ms(&self) -> f32 {
        self.last_stop_ms
    }

    /// One `[name, min, max]` array per adjustable value.
    #[func]
    fn get_tuning_fields(&self) -> Array<VarArray> {
        Tuning::FIELDS
            .iter()
            .map(|&(name, min, max)| varray![name, min, max])
            .collect()
    }

    #[func]
    fn get_tuning(&self, name: GString) -> f32 {
        self.tuning.get(&name.to_string()).unwrap_or(f32::NAN)
    }

    #[func]
    fn set_tuning(&mut self, name: GString, value: f32) {
        if !self.tuning.set(&name.to_string(), value) {
            godot_warn!("unknown tuning value: {name}");
        }
    }

    #[func]
    fn set_auto_bhop(&mut self, enabled: bool) {
        self.tuning.auto_bhop = enabled;
    }

    #[func]
    fn reset_tuning(&mut self) {
        self.tuning = Tuning::default();
    }

    fn read_input(&self) -> Input {
        let keys = godot::classes::Input::singleton();
        let down = |key| keys.is_physical_key_pressed(key);
        let axis = |minus, plus| down(plus) as i8 as f32 - down(minus) as i8 as f32;
        Input {
            forward: axis(Key::S, Key::W),
            side: axis(Key::A, Key::D),
            yaw: self.yaw,
            jump_pressed: self.jump_pressed,
            jump_held: down(Key::SPACE),
            duck: down(Key::CTRL),
            walk: down(Key::SHIFT),
        }
    }

    /// Times how long it takes to become accurate after releasing or
    /// reversing the movement keys.
    fn measure_stop(&mut self, input: &Input) {
        let accurate = self.state.speed() <= self.tuning.max_speed * ACCURATE_SPEED;
        let braking = self.state.on_ground && wish_dir(input).dot(self.state.vel) <= 0.0;
        self.braking_ticks = match (self.braking_ticks, accurate) {
            (Some(ticks), true) => {
                self.last_stop_ms = (ticks + 1) as f32 * TICK * 1000.0;
                None
            }
            (ticks, false) if braking => Some(ticks.unwrap_or(0) + 1),
            _ => None,
        };
    }

    fn draw(&mut self, now: State, delta: f32) {
        // Stairs move the feet instantly; let the camera glide instead.
        if let Some(last) = self.last_drawn
            && last.on_ground
            && now.on_ground
        {
            let rise = now.pos.y - last.pos.y;
            let walkable_rise = now.speed().max(last.speed()) * delta * 1.1 + 0.5;
            if rise.abs() > walkable_rise {
                self.stair_offset = (self.stair_offset - rise).clamp(-24.0, 24.0);
            }
        }
        self.stair_offset *= (-STAIR_SMOOTHING * delta).exp();
        self.last_drawn = Some(now);

        let eye = now.eye() + sim::Vec3::Y * self.stair_offset;
        let rotation = Vector3::new(self.pitch, self.yaw, 0.0);
        let mut camera = self.base().get_node_as::<Camera3D>("Camera");
        camera.set_position(to_meters(eye));
        camera.set_rotation(rotation);
    }
}
