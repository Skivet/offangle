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
    World {
        brushes,
        ..World::default()
    }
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

/// Sprints for a second, then slides for as long as it lasts.
fn slide(w: &World, sprint: bool) -> (Vec<f32>, State) {
    let t = Tuning::default();
    let run_up = Input {
        forward: 1.0,
        sprint,
        ..Input::default()
    };
    let mut s = run(w, &t, standing(w), run_up, 128);
    let mut speeds = Vec::new();
    let low = Input {
        duck: true,
        ..run_up
    };
    for _ in 0..256 {
        s = step(w, &t, &s, &low, TICK);
        if !s.sliding {
            break;
        }
        speeds.push(s.speed());
    }
    (speeds, s)
}

#[test]
fn ducking_out_of_a_sprint_slides() {
    let w = world(vec![]);
    let (speeds, after) = slide(&w, true);
    assert!((360.0..367.0).contains(&speeds[0]), "{}", speeds[0]);
    let seconds = speeds.len() as f32 * TICK;
    assert!((1.5..1.9).contains(&seconds), "{seconds} s");
    let units = speeds.iter().sum::<f32>() * TICK;
    println!("LAB slide: {seconds:.2} s, {units:.0} units");
    assert!(speeds.windows(2).all(|w| w[1] < w[0]), "only slows down");
    assert!(after.ducked && after.speed() < 130.0);
    assert!(slide(&w, false).0.is_empty(), "not from a normal run");
}

#[test]
fn slides_only_get_a_push_every_two_seconds() {
    let w = world(vec![]);
    let t = Tuning::default();
    let mut s = run(&w, &t, standing(&w), Input::default(), 1);
    let mut fastest: f32 = 0.0;
    // Hammering the key while sprinting must not beat a single slide.
    for i in 0..128 * 6 {
        let input = Input {
            forward: 1.0,
            sprint: true,
            duck: i % 24 < 12,
            jump_pressed: i % 48 == 0,
            // In circles, so the walls don't matter.
            yaw: i as f32 * 0.02,
            ..Input::default()
        };
        s = step(&w, &t, &s, &input, TICK);
        fastest = fastest.max(s.speed());
    }
    assert!(fastest < t.max_speed * t.slide_scale + 25.0, "{fastest}");
}

/// Jumps out of every slide, and ducks for the next one as soon as possible.
#[test]
fn jumping_from_slide_to_slide_barely_beats_sprinting() {
    let floor = cuboid([-9000.0, -16.0, -9000.0], [9000.0, 0.0, 9000.0]);
    let w = World {
        brushes: vec![floor],
        ..World::default()
    };
    let t = Tuning::default();
    let sprint = Input {
        forward: 1.0,
        sprint: true,
        ..Input::default()
    };
    let average = |slide_ticks: usize, stay_low: bool| {
        let start = State::at(Vec3::new(0.0, 0.1, 8000.0));
        let start = run(&w, &t, start, sprint, 128);
        let (mut s, mut slid) = (start, 0);
        for _ in 0..128 * 20 {
            slid = if s.sliding { slid + 1 } else { 0 };
            let input = Input {
                duck: s.sliding || s.slide_wait == 0.0 || stay_low,
                jump_pressed: slid > slide_ticks,
                ..sprint
            };
            s = step(&w, &t, &s, &input, TICK);
        }
        s.pos.distance(start.pos) / 20.0
    };
    let limit = t.max_speed * t.sprint_scale;
    for ticks in [1, 8, 24, 60] {
        for stay_low in [false, true] {
            let share = average(ticks, stay_low) / limit;
            assert!(share < 1.1, "slides of {ticks} ticks: {share}");
        }
    }
}

/// Landing ducked right after a slide must not stop you dead.
#[test]
fn landing_ducked_soon_after_a_slide_keeps_the_speed() {
    let w = world(vec![]);
    let t = Tuning::default();
    let low = Input {
        forward: 1.0,
        sprint: true,
        duck: true,
        ..Input::default()
    };
    let sprint = Input { duck: false, ..low };
    let start = run(&w, &t, standing(&w), sprint, 64);
    let mut s = run(&w, &t, start, low, 24);
    let before = s.speed();
    let jump = Input {
        jump_pressed: true,
        ..low
    };
    s = step(&w, &t, &s, &jump, TICK);
    while !s.on_ground {
        s = step(&w, &t, &s, &low, TICK);
    }
    s = step(&w, &t, &s, &low, TICK);
    assert!(s.sliding && s.slide_wait > 0.0, "{s:?}");
    assert!(s.speed() < before, "no second push");
    let later = run(&w, &t, s, low, 32);
    assert!(later.sliding && later.speed() > before - 60.0, "{later:?}");
}

#[test]
fn slides_can_be_left_at_any_time() {
    let w = world(vec![]);
    let t = Tuning::default();
    let sprint = Input {
        forward: 1.0,
        sprint: true,
        ..Input::default()
    };
    let low = Input {
        duck: true,
        ..sprint
    };
    let start = run(&w, &t, standing(&w), sprint, 128);
    let sliding = run(&w, &t, start, low, 24);
    assert!(sliding.sliding);
    // Standing up brings back normal running at once.
    let up = run(&w, &t, sliding, sprint, 32);
    assert!(!up.sliding && !up.ducked && up.speed() < 290.0);
    // A jump carries the speed along.
    let jump = Input {
        jump_pressed: true,
        ..low
    };
    let air = step(&w, &t, &sliding, &jump, TICK);
    assert!(!air.on_ground && air.speed() > sliding.speed() - 5.0);
}

/// Hops for ten seconds, with two mouse sweeps of `sweep` degrees to each side
/// per jump and the matching key held. Presses jump `late` ticks after
/// landing, or before it if negative. Returns the average speed made good.
fn hop(sweep: f32, late: i32) -> f32 {
    let w = World {
        brushes: vec![cuboid([-9000.0, -16.0, -9000.0], [9000.0, 0.0, 9000.0])],
        ..World::default()
    };
    let t = Tuning::default();
    let sprint = Input {
        forward: 1.0,
        sprint: true,
        ..Input::default()
    };
    let start = State::at(Vec3::new(0.0, 0.1, 8000.0));
    let mut s = run(&w, &t, start, sprint, 128);
    let (from, seconds) = (s.pos.z, 10);
    let (mut landed, mut flown, mut yaw) = (0, 0, 0.0);
    for _ in 0..128 * seconds {
        landed = if s.on_ground { landed + 1 } else { 0 };
        let fall = s.vel.y + (s.vel.y * s.vel.y + 2.0 * t.gravity * s.pos.y).sqrt();
        let left = (fall / t.gravity / TICK) as i32;
        let input = if s.on_ground {
            Input {
                yaw,
                jump_pressed: landed > late.max(0),
                ..sprint
            }
        } else {
            const SWEEP_TICKS: i32 = 48;
            let to_left = flown / SWEEP_TICKS % 2 == 0;
            let turned = (flown % SWEEP_TICKS) as f32 / SWEEP_TICKS as f32 * 2.0 - 1.0;
            flown += 1;
            let side = if to_left { -1.0 } else { 1.0 };
            yaw = -side * turned * sweep.to_radians();
            Input {
                side: if sweep > 0.0 { side } else { 0.0 },
                yaw,
                jump_pressed: late < 0 && left == -late,
                ..Input::default()
            }
        };
        s = step(&w, &t, &s, &input, TICK);
    }
    (from - s.pos.z) / seconds as f32
}

#[test]
fn hopping_rewards_strafing_and_timing() {
    let t = Tuning::default();
    let sprint = t.max_speed * t.sprint_scale;
    let share = |sweep, late| hop(sweep, late) / sprint;
    let (plain, decent, great) = (share(0.0, 0), share(8.0, 0), share(25.0, 0));
    let (early, too_late) = (share(25.0, -5), share(25.0, 5));
    println!(
        "plain {plain:.2}, decent {decent:.2}, great {great:.2}, early {early:.2}, late {too_late:.2}"
    );
    assert!(plain < 1.01, "nothing to gain without strafing");
    assert!((1.04..1.12).contains(&decent));
    assert!((1.12..1.25).contains(&great), "worth it, but not absurd");
    assert!((early - great).abs() < 0.03, "a little early is as good");
    assert!(too_late < decent, "but late is not");
}

#[test]
fn a_jump_pressed_far_too_early_is_forgotten() {
    let w = world(vec![]);
    let t = Tuning::default();
    let jump = Input {
        jump_pressed: true,
        ..Input::default()
    };
    let up = step(&w, &t, &standing(&w), &jump, TICK);
    let again = step(&w, &t, &up, &jump, TICK);
    let landed = run(&w, &t, again, Input::default(), 110);
    assert!(landed.on_ground);
}

/// Runs at a box, jumps close to it, and holds jump or lets go at once.
fn jump_at(height: f32, hold: bool, sprint: bool) -> (State, f32) {
    let t = Tuning::default();
    let w = world(vec![cuboid([-99.0, 0.0, -900.0], [99.0, height, -40.0])]);
    let run_up = Input { sprint, ..FORWARD };
    let mut s = standing(&w);
    s.pos.z = 200.0;
    while s.pos.z > 40.0 {
        s = step(&w, &t, &s, &run_up, TICK);
    }
    let before = s.speed();
    let mut fastest = 0.0f32;
    for tick in 0..100 {
        let input = Input {
            jump_pressed: tick == 0,
            jump_held: hold || tick < 8,
            ..run_up
        };
        s = step(&w, &t, &s, &input, TICK);
        assert!(w.is_free(s.pos, s.hull()));
        fastest = fastest.max(s.speed());
    }
    assert!(fastest <= before.max(FORWARD.pace * t.max_speed * t.sprint_scale) + 1.0);
    (s, fastest)
}

#[test]
fn holding_jump_vaults_over_what_a_jump_cannot_reach() {
    for (height, over) in [(40.0, true), (64.0, true), (80.0, true), (90.0, false)] {
        for sprint in [false, true] {
            let (s, _) = jump_at(height, true, sprint);
            assert_eq!(s.pos.y > height - 1.0, over, "height {height}: {s:?}");
            assert!(s.vault.is_none(), "height {height}: {s:?}");
        }
    }
    let (tapped, _) = jump_at(80.0, false, false);
    assert!(tapped.pos.y < 1.0, "a short press only jumps: {tapped:?}");
}

#[test]
fn vaulting_needs_room_on_top() {
    let t = Tuning::default();
    let shelf = cuboid([-99.0, 0.0, -900.0], [99.0, 64.0, -40.0]);
    let roof = cuboid([-99.0, 110.0, -900.0], [99.0, 120.0, -40.0]);
    let w = world(vec![shelf, roof]);
    let start = standing(&w);
    let jump = Input {
        jump_pressed: true,
        jump_held: true,
        ..FORWARD
    };
    let s = run(
        &w,
        &t,
        step(&w, &t, &start, &jump, TICK),
        Input {
            jump_held: true,
            ..FORWARD
        },
        100,
    );
    assert!(s.pos.y < 1.0 && s.vault.is_none(), "{s:?}");
}

#[test]
fn random_vaulting_never_gets_stuck() {
    let level = sim::depot::depot();
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 40) as f32 / (1u64 << 24) as f32
    };
    let (t, mut vaults, mut highest) = (Tuning::default(), 0, 0.0f32);
    for run in 0..240 {
        let mut s = State::at(level.spawns[run % level.spawns.len()].pos);
        let mut input = FORWARD;
        for tick in 0..128 * 40 {
            if tick % 48 == 0 {
                input.yaw += (random() - 0.5) * 3.0;
                input.jump_held = random() < 0.7;
                input.sprint = random() < 0.5;
                input.duck = random() < 0.1;
            }
            input.jump_pressed = tick % 48 == 1 && input.jump_held;
            let before = s;
            s = step(&level.world, &t, &s, &input, TICK);
            vaults += (s.vault.is_some() && before.vault.is_none()) as u32;
            highest = highest.max(s.pos.y);
            assert!(s.pos.is_finite() && s.vel.is_finite());
            assert!(
                level.world.is_free(s.pos, s.hull()),
                "stuck: run {run}, tick {tick}, {s:?}"
            );
        }
    }
    assert!(vaults > 50, "only {vaults} vaults");
    assert!(highest < 224.0, "nobody gets onto the roofs: {highest}");
}
