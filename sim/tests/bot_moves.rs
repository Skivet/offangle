//! What bots can do beyond walking and shooting.

use sim::gun::Gun;
use sim::nav::{Nav, should_jump};
use sim::rifle::Weapon;
use sim::{BotSkill, Client, Input, Keys, Map, State, TICK, Tuning, Vec3, step};

#[test]
fn there_are_ways_over_ledges() {
    for map in [Map::Yard, Map::Depot, Map::Viaduct, Map::Cistern] {
        let level = map.load();
        let begin = std::time::Instant::now();
        let nav = Nav::build(&level);
        let (mut up, mut down, mut over) = (0, 0, 0);
        for (from, to) in nav.leaps() {
            match to.y - from.y {
                y if y > 18.0 => up += 1,
                y if y < -18.0 => down += 1,
                _ => over += 1,
            }
        }
        let took = begin.elapsed().as_millis();
        println!("win {map:?}: {up} up, {down} down, {over} over, built in {took} ms");
        assert!(up + down + over > 0, "{map:?}");
    }
}

#[test]
fn bots_climb_when_it_is_shorter() {
    let mut climbed = 0;
    let mut stuck = 0;
    for seed in 0..3 {
        let mut client = Client::bomb_rounds_on(Map::Depot, 5, 7, false, seed, true);
        let mut before = [false; 10];
        let mut since = [0; 10];
        for _ in 0..(50.0 / TICK) as usize {
            client.advance(TICK, Keys::default());
            for (i, fighter) in client.game.fighters.iter().enumerate() {
                let vaulting = fighter.body.vault.is_some();
                climbed += (vaulting && !before[i]) as u32;
                since[i] = if vaulting { since[i] + 1 } else { 0 };
                stuck += (since[i] == 128) as u32;
                before[i] = vaulting;
            }
        }
    }
    println!("win: {climbed} climbs in 150 s of ten bots");
    assert!(climbed > 0 && stuck == 0, "{climbed} climbs, {stuck} stuck");
}

#[test]
fn bots_with_shotguns_get_close_and_kill() {
    let mut client = Client::deathmatch(5, 1e9, 4);
    client.bot_skill = BotSkill::default();
    let (mut shots, mut hits, mut kills, mut far) = (0, 0, 0, 0.0f32);
    for _ in 0..(60.0 / TICK) as usize {
        for fighter in client.game.fighters.iter_mut().skip(1) {
            if fighter.main.as_ref().is_some_and(|w| w.gun != Gun::Shotgun) {
                fighter.main = Some(Weapon::new(Gun::Shotgun));
            }
        }
        let fired = client.advance(TICK, Keys::default()).1;
        for shot in fired.iter().filter(|s| s.gun == Gun::Shotgun) {
            shots += (shot.pellet == 0) as u32;
            if let Some(hit) = shot.hit {
                hits += 1;
                kills += hit.killed as u32;
                far = far.max(shot.from().distance(shot.to()));
            }
        }
    }
    println!("win: {shots} shotgun shots, {hits} pellets hit, {kills} kills, furthest {far:.0}");
    assert!(kills > 8, "{kills} kills with {shots} shots");
}

#[test]
fn bots_fire_through_wood_at_whoever_hides_there() {
    let (mut through, mut hits) = (0, 0);
    for seed in 0..6 {
        let mut client = Client::bomb_rounds_on(Map::Depot, 5, 7, false, seed, true);
        client.bot_skill = BotSkill::hard();
        for _ in 0..(45.0 / TICK) as usize {
            for shot in client.advance(TICK, Keys::default()).1 {
                if shot.shooter == 0 || shot.gun == Gun::Shotgun {
                    continue;
                }
                let wood = client.level.world.wood_between(shot.from(), shot.to());
                through += (!wood.is_empty()) as u32;
                hits += (!wood.is_empty() && shot.hit.is_some()) as u32;
            }
        }
    }
    println!("win: {through} shots through wood, {hits} hit");
    assert!(through > 0);
}

/// Runs at a ledge the way bots do, but comes from the side at full speed.
fn gets_over(map: &sim::Level, from: Vec3, to: Vec3) -> bool {
    let mut body = State::at(from + Vec3::Y * 0.05);
    let dir = (to - from).with_y(0.0).normalize();
    body.vel = Vec3::new(-dir.z, 0.0, dir.x) * 200.0;
    (0..260).any(|_| {
        let way = (to - body.pos).with_y(0.0);
        let wish = way.normalize_or_zero();
        let input = Input {
            forward: 1.0,
            yaw: (-wish.x).atan2(-wish.z),
            jump_held: true,
            jump_pressed: should_jump(&map.world, &body, wish),
            ..Default::default()
        };
        body = step(&map.world, &Tuning::default(), &body, &input, TICK);
        body.on_ground && (body.pos.y - to.y).abs() < 20.0 && way.length() < 24.0
    })
}

#[test]
fn ways_over_ledges_work_even_with_a_bad_run_up() {
    for map in [Map::Yard, Map::Depot, Map::Viaduct, Map::Cistern] {
        let level = map.load();
        let nav = Nav::build(&level);
        let all: Vec<_> = nav.leaps().collect();
        let good = all.iter().filter(|(a, b)| gets_over(&level, *a, *b));
        let good = good.count();
        assert!(
            good * 10 >= all.len() * 9,
            "{map:?}: {good} of {}",
            all.len()
        );
    }
}
