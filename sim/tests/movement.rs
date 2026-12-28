use sim::movement::{DUCK_EYE, wish_dir};
use sim::{Brush, Input, State, TICK, Tuning, Vec3, World, arena, step};

const FORWARD: Input = Input {
    forward: 1.0,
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
};
const IDLE: Input = Input {
    forward: 0.0,
    ..FORWARD
};

/// The movement numbers people quote for CS are for 250 u/s.
fn knife() -> Tuning {
    Tuning {
        max_speed: 250.0,
        ..Tuning::default()
    }
}

fn cuboid(a: [f32; 3], b: [f32; 3]) -> Brush {
    Brush::cuboid(a.into(), b.into())
}

/// A big floor plus whatever else a test needs.
fn world(extra: Vec<Brush>) -> World {
    let mut brushes = vec![cuboid([-9e3, -64.0, -9e3], [9e3, 0.0, 9e3])];
    brushes.extend(extra);
    World { brushes }
}

fn run(world: &World, tuning: &Tuning, mut s: State, input: Input, ticks: usize) -> State {
    for _ in 0..ticks {
        s = step(world, tuning, &s, &input, TICK);
    }
    s
}

fn standing(world: &World) -> State {
    let s = run(world, &knife(), State::at(Vec3::Y), IDLE, 32);
    assert!(s.on_ground);
    s
}

fn ticks_until_slow(world: &World, mut s: State, input: Input) -> usize {
    let accurate = knife().max_speed * 0.34;
    (0..256)
        .find(|_| {
            s = step(world, &knife(), &s, &input, TICK);
            s.speed() <= accurate
        })
        .expect("player slows down")
        + 1
}

#[test]
fn reaches_but_never_exceeds_run_speed() {
    let (w, t) = (world(vec![]), knife());
    let straight = run(&w, &t, standing(&w), FORWARD, 256);
    let diagonal = run(
        &w,
        &t,
        standing(&w),
        Input {
            side: 1.0,
            ..FORWARD
        },
        256,
    );
    assert!(
        (straight.speed() - 250.0).abs() < 0.1,
        "{}",
        straight.speed()
    );
    assert!(
        (diagonal.speed() - 250.0).abs() < 0.1,
        "{}",
        diagonal.speed()
    );
}

#[test]
fn counter_strafing_beats_letting_go() {
    let w = world(vec![]);
    let running = run(&w, &knife(), standing(&w), FORWARD, 256);
    let release = ticks_until_slow(&w, running, IDLE);
    let counter = ticks_until_slow(
        &w,
        running,
        Input {
            forward: -1.0,
            ..FORWARD
        },
    );
    let ms = |ticks: usize| ticks as f32 * TICK * 1000.0;
    println!(
        "accurate after: release {:.0} ms, counter-strafe {:.0} ms",
        ms(release),
        ms(counter)
    );
    assert!(
        counter * 3 < release * 2,
        "counter {counter}, release {release}"
    );
}

#[test]
fn jump_height_does_not_depend_on_tick_rate() {
    let (w, t) = (world(vec![]), knife());
    for rate in [64.0, 128.0, 500.0] {
        let start = standing(&w);
        let mut s = step(
            &w,
            &t,
            &start,
            &Input {
                jump_pressed: true,
                ..IDLE
            },
            1.0 / rate,
        );
        let mut apex = s.pos.y;
        while !s.on_ground {
            s = step(&w, &t, &s, &IDLE, 1.0 / rate);
            apex = apex.max(s.pos.y);
        }
        assert!(
            (apex - start.pos.y - 57.0).abs() < 0.1,
            "{rate} Hz: {}",
            apex - start.pos.y
        );
    }
}

#[test]
fn air_strafing_gains_speed_but_holding_forward_does_not() {
    let (w, t) = (world(vec![]), knife());
    let mut airborne = State::at(Vec3::Y * 2000.0);
    airborne.vel = Vec3::NEG_Z * 250.0;

    let straight = run(&w, &t, airborne, FORWARD, 64);
    assert!((straight.speed() - 250.0).abs() < 0.1);

    let mut s = airborne;
    for i in 0..64 {
        let yaw = i as f32 * 1.0f32.to_radians();
        s = step(
            &w,
            &t,
            &s,
            &Input {
                side: -1.0,
                yaw,
                ..IDLE
            },
            TICK,
        );
    }
    println!("0.5 s air-strafe: 250 -> {:.0} u/s", s.speed());
    assert!(s.speed() > 270.0, "{}", s.speed());
}

#[test]
fn a_hop_timed_to_the_landing_keeps_speed() {
    let w = world(vec![]);
    let t = Tuning {
        auto_bhop: true,
        ..knife()
    };
    let running = run(&w, &t, standing(&w), FORWARD, 256);
    let s = run(
        &w,
        &t,
        running,
        Input {
            jump_held: true,
            ..FORWARD
        },
        512,
    );
    assert!((s.speed() - 250.0).abs() < 0.5, "{}", s.speed());
}

#[test]
fn climbs_stairs_but_not_ledges() {
    let t = knife();
    for (height, climbs) in [(18.0, true), (20.0, false)] {
        let w = world(vec![cuboid([-99.0, 0.0, -900.0], [99.0, height, -100.0])]);
        let s = run(&w, &t, standing(&w), FORWARD, 128);
        assert_eq!(
            s.pos.y > height - 1.0,
            climbs,
            "height {height}: {:?}",
            s.pos
        );
    }
}

#[test]
fn crouch_jump_reaches_a_64_unit_crate() {
    let t = knife();
    let w = world(vec![cuboid([-99.0, 0.0, -900.0], [99.0, 64.0, -40.0])]);
    let attempt = |duck: bool| {
        let mut s = standing(&w);
        s.pos.z = 200.0;
        while s.pos.z > 45.0 {
            s = step(&w, &t, &s, &FORWARD, TICK);
        }
        s = step(
            &w,
            &t,
            &s,
            &Input {
                jump_pressed: true,
                ..FORWARD
            },
            TICK,
        );
        run(&w, &t, s, Input { duck, ..FORWARD }, 128).pos.y
    };
    assert!(attempt(true) > 63.0);
    assert!(attempt(false) < 1.0);
}

#[test]
fn cannot_stand_up_under_a_low_ceiling() {
    let t = knife();
    let w = world(vec![cuboid([-99.0, 58.0, -400.0], [99.0, 128.0, -40.0])]);
    let blocked = run(&w, &t, standing(&w), FORWARD, 128);
    assert!(blocked.pos.z > -25.0, "{:?}", blocked.pos);
    let inside = run(
        &w,
        &t,
        standing(&w),
        Input {
            duck: true,
            ..FORWARD
        },
        256,
    );
    let released = run(&w, &t, inside, IDLE, 32);
    assert!(released.pos.z < -40.0 && released.ducked);
    assert_eq!(released.eye_height, DUCK_EYE);
}

#[test]
fn surfing_a_steep_ramp_stays_airborne_and_keeps_speed() {
    use sim::world::Uphill;
    let t = knife();
    let ramp = Brush::ramp(
        [0.0, 0.0, -9e3].into(),
        [160.0, 320.0, 9e3].into(),
        Uphill::PosX,
    );
    let w = world(vec![ramp]);
    let mut s = State::at(Vec3::new(60.0, 260.0, 0.0));
    s.vel = Vec3::NEG_Z * 600.0;
    // Facing -Z, the ramp climbs to the right: hold into it.
    let s = run(&w, &t, s, Input { side: 1.0, ..IDLE }, 64);
    assert!(!s.on_ground && s.pos.y > 100.0, "{s:?}");
    assert!(s.speed() > 590.0, "{}", s.speed());
}

/// Random play in the real room must never end up inside a wall or outside it.
#[test]
fn random_play_never_gets_stuck_or_escapes() {
    let w = arena::gray_room();
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f32 / (1u64 << 24) as f32
    };
    for run in 0..60 {
        let t = Tuning {
            auto_bhop: true,
            air_accelerate: 100.0,
            ..knife()
        };
        let mut s = State::at(arena::SPAWN);
        let mut input = IDLE;
        for tick in 0..128 * 30 {
            if tick % 24 == 0 {
                input = Input {
                    forward: (random() * 3.0).floor() - 1.0,
                    side: (random() * 3.0).floor() - 1.0,
                    yaw: input.yaw + (random() - 0.5) * 2.0,
                    jump_held: random() < 0.5,
                    duck: random() < 0.3,
                    ..IDLE
                };
            }
            input.yaw += (random() - 0.5) * 0.05;
            s = step(&w, &t, &s, &input, TICK);
            assert!(s.pos.is_finite() && s.vel.is_finite());
            assert!(
                w.is_free(s.pos, s.hull()),
                "stuck: run {run}, tick {tick}, {s:?}"
            );
            assert!(s.pos.x.abs() < 1600.0 && s.pos.z.abs() < 1600.0 && s.pos.y > -1.0);
        }
    }
}

#[test]
fn wish_dir_matches_godot_axes() {
    assert!(wish_dir(&FORWARD).abs_diff_eq(Vec3::NEG_Z, 1e-6));
    assert!(wish_dir(&Input { side: 1.0, ..IDLE }).abs_diff_eq(Vec3::X, 1e-6));
    let left = Input {
        yaw: std::f32::consts::FRAC_PI_2,
        ..FORWARD
    };
    assert!(wish_dir(&left).abs_diff_eq(Vec3::NEG_X, 1e-6));
}

/// Walks the given headings from a starting point in the real room.
fn walk_arena(from: [f32; 3], legs: &[(f32, usize)]) -> State {
    let (w, t) = (arena::gray_room(), knife());
    legs.iter()
        .fold(State::at(from.into()), |s, &(yaw_degrees, ticks)| {
            run(
                &w,
                &t,
                s,
                Input {
                    yaw: yaw_degrees.to_radians(),
                    ..FORWARD
                },
                ticks,
            )
        })
}

#[test]
fn arena_ledges_can_be_reached_on_foot() {
    let surf = walk_arena([-1436.0, 1.0, 1560.0], &[(0.0, 300)]);
    let stairs = walk_arena([900.0, 1.0, 900.0], &[(0.0, 280)]);
    let ramp = walk_arena([400.0, 1.0, 264.0], &[(-90.0, 220)]);
    assert!(surf.on_ground && surf.pos.y > 380.0, "{surf:?}");
    assert!(stairs.on_ground && stairs.pos.y > 127.0, "{stairs:?}");
    assert!(ramp.on_ground && ramp.pos.y > 127.0, "{ramp:?}");
}
