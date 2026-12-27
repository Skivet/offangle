use crate::to_meters;
use godot::classes::input::MouseMode;
use godot::classes::notify::Node3DNotification;
use godot::classes::{
    Camera3D, INode3D, InputEvent, InputEventKey, InputEventMouseButton, InputEventMouseMotion,
};
use godot::global::{Key, MouseButton};
use godot::prelude::*;
use sim::rifle::RELOAD_SECONDS;
use sim::{Client, Game, Keys, Shot, State, Tuning, arena, target};

/// Degrees turned per mouse count at sensitivity 1, as in Counter-Strike.
const DEGREES_PER_COUNT: f32 = 0.022;
/// How quickly the camera catches up after a stair, per second.
const STAIR_SMOOTHING: f32 = 18.0;

fn new_game() -> Game {
    Game::new(arena::SPAWN, arena::targets())
}

/// Feeds input to the simulation and shows the result.
#[derive(GodotClass)]
#[class(init, base = Node3D)]
struct Player {
    /// The same scale as Counter-Strike's `sensitivity`.
    #[export]
    #[init(val = 1.5)]
    sensitivity: f32,

    #[init(val = Client::new(arena::gray_room(), new_game()))]
    client: Client,
    /// The game at the instant of the current frame.
    #[init(val = new_game())]
    now: Game,

    last_drawn: Option<State>,
    stair_offset: f32,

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

    fn on_notification(&mut self, what: Node3DNotification) {
        if what == Node3DNotification::WM_WINDOW_FOCUS_OUT {
            self.client.release_trigger();
        }
    }

    fn unhandled_input(&mut self, event: Gd<InputEvent>) {
        let mut input = godot::classes::Input::singleton();
        let captured = input.get_mouse_mode() == MouseMode::CAPTURED;

        if let Ok(motion) = event.clone().try_cast::<InputEventMouseMotion>() {
            if captured {
                let turn = motion.get_screen_relative() * self.sensitivity * DEGREES_PER_COUNT;
                self.client.look(turn.x, -turn.y);
            }
        } else if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            match (button.get_button_index(), button.is_pressed()) {
                (MouseButton::LEFT, true) if captured => self.client.press_trigger(),
                (MouseButton::LEFT, true) => input.set_mouse_mode(MouseMode::CAPTURED),
                (MouseButton::LEFT, false) => self.client.release_trigger(),
                (MouseButton::WHEEL_DOWN, true) if captured => self.client.press_jump(),
                _ => {}
            }
        } else if let Ok(key) = event.try_cast::<InputEventKey>()
            && key.is_pressed()
            && !key.is_echo()
        {
            match key.get_physical_keycode() {
                Key::SPACE => self.client.press_jump(),
                Key::R => self.client.press_reload(),
                Key::T => self.respawn(),
                Key::ESCAPE => {
                    self.client.release_trigger();
                    input.set_mouse_mode(MouseMode::VISIBLE);
                }
                _ => {}
            }
        }
    }

    fn process(&mut self, delta: f64) {
        let (now, shots) = self.client.advance(delta as f32, read_keys());
        self.now = now;
        self.place_camera(delta as f32);
        for shot in &shots {
            let info = describe(shot);
            self.signals().shot().emit(&info);
        }
    }
}

#[godot_api]
impl Player {
    /// A bullet was fired. Positions are in meters.
    #[signal]
    fn shot(info: VarDictionary);

    #[func]
    fn respawn(&mut self) {
        self.teleport(
            Vector3::new(arena::SPAWN.x, arena::SPAWN.y, arena::SPAWN.z),
            0.0,
            0.0,
        );
    }

    /// Places the player, in Source units and degrees.
    #[func]
    fn teleport(&mut self, pos: Vector3, yaw: f32, pitch: f32) {
        self.client.game.player = State::at(sim::Vec3::new(pos.x, pos.y, pos.z));
        self.client.aim.yaw = yaw.to_radians();
        self.client.aim.pitch = pitch.to_radians();
        self.last_drawn = None;
        self.stair_offset = 0.0;
    }

    #[func]
    fn get_speed(&self) -> f32 {
        self.now.player.speed()
    }

    #[func]
    fn is_on_ground(&self) -> bool {
        self.now.player.on_ground
    }

    /// Time the last stop took to become accurate; zero before the first.
    #[func]
    fn get_last_stop_ms(&self) -> f32 {
        self.client.last_stop_ms
    }

    #[func]
    fn get_ammo(&self) -> u32 {
        self.now.rifle.ammo
    }

    /// From 0 to 1 while reloading, otherwise -1.
    #[func]
    fn get_reload_progress(&self) -> f32 {
        match self.now.rifle.reload_left {
            0.0 => -1.0,
            left => 1.0 - left / RELOAD_SECONDS,
        }
    }

    /// The largest random angle, in degrees, of a shot fired now.
    #[func]
    fn get_spread(&self) -> f32 {
        self.now.rifle.spread(&self.client.tuning, &self.now.player)
    }

    #[func]
    fn get_target_count(&self) -> u32 {
        self.now.targets.len() as u32
    }

    #[func]
    fn is_target_up(&self, index: u32) -> bool {
        self.now.targets[index as usize].is_up()
    }

    #[func]
    fn get_target_position(&self, index: u32) -> Vector3 {
        to_meters(self.now.targets[index as usize].pos(self.now.time))
    }

    /// The hittable body boxes, as `[center, size]` in meters from the feet.
    #[func]
    fn get_target_boxes() -> Array<VarArray> {
        let boxes = target::BOXES.iter();
        boxes
            .map(|(_, a, b)| varray![to_meters((*a + *b) / 2.0), to_meters(*b - *a)])
            .collect()
    }

    #[func]
    fn get_target_head_center() -> Vector3 {
        to_meters(target::HEAD_CENTER)
    }

    #[func]
    fn get_target_head_radius() -> f32 {
        target::HEAD_RADIUS * crate::METERS_PER_UNIT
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
        self.client
            .tuning
            .get(&name.to_string())
            .unwrap_or(f32::NAN)
    }

    #[func]
    fn set_tuning(&mut self, name: GString, value: f32) {
        if !self.client.tuning.set(&name.to_string(), value) {
            godot_warn!("unknown tuning value: {name}");
        }
    }

    #[func]
    fn set_auto_bhop(&mut self, enabled: bool) {
        self.client.tuning.auto_bhop = enabled;
    }

    #[func]
    fn reset_tuning(&mut self) {
        self.client.tuning = Tuning::default();
    }

    fn place_camera(&mut self, delta: f32) {
        let player = self.now.player;
        // Stairs move the feet instantly; let the camera glide instead.
        if let Some(last) = self.last_drawn
            && last.on_ground
            && player.on_ground
        {
            let rise = player.pos.y - last.pos.y;
            let walkable_rise = player.speed().max(last.speed()) * delta * 1.1 + 0.5;
            if rise.abs() > walkable_rise {
                self.stair_offset = (self.stair_offset - rise).clamp(-24.0, 24.0);
            }
        }
        self.stair_offset *= (-STAIR_SMOOTHING * delta).exp();
        self.last_drawn = Some(player);

        let eye = player.eye() + sim::Vec3::Y * self.stair_offset;
        let view = self
            .client
            .aim
            .offset(self.now.rifle.punch * self.client.tuning.camera_recoil);
        let mut camera = self.base().get_node_as::<Camera3D>("Camera");
        camera.set_position(to_meters(eye));
        camera.set_rotation(Vector3::new(view.pitch, view.yaw, 0.0));
    }
}

fn read_keys() -> Keys {
    let keys = godot::classes::Input::singleton();
    let down = |key| keys.is_physical_key_pressed(key);
    let axis = |minus, plus| down(plus) as i8 as f32 - down(minus) as i8 as f32;
    Keys {
        forward: axis(Key::S, Key::W),
        side: axis(Key::A, Key::D),
        jump: down(Key::SPACE),
        duck: down(Key::CTRL),
        walk: down(Key::SHIFT),
    }
}

fn describe(shot: &Shot) -> VarDictionary {
    let mut info = vdict! {
        "from" => to_meters(shot.from),
        "to" => to_meters(shot.to),
        "normal" => Vector3::new(shot.normal.x, shot.normal.y, shot.normal.z),
        "target" => -1,
    };
    if let Some(hit) = shot.hit {
        info.set("target", hit.target as i64);
        info.set("part", hit.part.name());
        info.set("damage", hit.damage);
        info.set("killed", hit.killed);
    }
    info
}
