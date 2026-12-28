use sim::nav::Nav;
use sim::{BotSkill, Client, Keys, TICK, Vec3, arena};

struct Report {
    kills: u32,
    your_deaths: u32,
    shots: usize,
    hits: usize,
    headshots: usize,
    /// Share of time a living bot barely moved for two seconds.
    idle: f32,
}

/// Plays a match in which the person never touches the keyboard.
fn play(bots: usize, seconds: f32, seed: u64, skill: BotSkill) -> Report {
    let mut client = Client::deathmatch(bots, 1e9, seed);
    client.bot_skill = skill;
    let mut r = Report {
        kills: 0,
        your_deaths: 0,
        shots: 0,
        hits: 0,
        headshots: 0,
        idle: 0.0,
    };
    let mut before: Vec<Vec3> = client.game.fighters.iter().map(|f| f.body.pos).collect();
    let (mut idle, mut samples) = (0, 0);
    for tick in 1..=(seconds / TICK) as usize {
        for shot in client.advance(TICK, Keys::default()).1 {
            r.shots += 1;
            if let Some(hit) = shot.hit {
                r.hits += 1;
                r.headshots += (hit.part == sim::body::Part::Head) as usize;
            }
        }
        for fighter in &client.game.fighters {
            let p = fighter.body.pos;
            assert!(
                p.x.abs() < 1024.0 && p.z.abs() < 1024.0 && p.y > -1.0,
                "escaped: {p}"
            );
            assert!(
                client.level.world.is_free(p, fighter.body.hull()),
                "inside a wall: {p}"
            );
        }
        if tick % 256 == 0 {
            for (i, fighter) in client.game.fighters.iter().enumerate().skip(1) {
                if fighter.is_alive() {
                    samples += 1;
                    idle += (fighter.body.pos.distance(before[i]) < 30.0) as u32;
                }
                before[i] = fighter.body.pos;
            }
        }
    }
    r.kills = client.game.fighters.iter().map(|f| f.kills).sum();
    r.your_deaths = client.game.fighters[0].deaths;
    r.idle = idle as f32 / samples as f32;
    r
}

#[test]
fn every_spawn_can_be_walked_to_from_every_other() {
    let level = arena::yard();
    let nav = Nav::build(&level);
    println!("{} walkable spots", nav.nodes.len());
    for a in &level.spawns {
        assert!(
            level.world.is_free(a.pos, sim::State::at(a.pos).hull()),
            "blocked: {:?}",
            a.pos
        );
        assert!(
            nav.nodes[nav.nearest(a.pos)].distance(a.pos) < 60.0,
            "off the map: {:?}",
            a.pos
        );
        for b in &level.spawns {
            assert!(!nav.route(a.pos, b.pos, 1).is_empty());
        }
    }
}

#[test]
fn bots_play_a_lively_match() {
    let r = play(5, 120.0, 1, BotSkill::default());
    let accuracy = r.hits as f32 / r.shots as f32;
    println!(
        "normal, 2 min: {} kills, you died {}, {} shots, {:.0}% hit, {:.0}% of hits to the head, {:.1}% idle",
        r.kills,
        r.your_deaths,
        r.shots,
        accuracy * 100.0,
        r.headshots as f32 / r.hits as f32 * 100.0,
        r.idle * 100.0
    );
    assert!(r.kills > 25, "{} kills", r.kills);
    assert!((0.08..0.6).contains(&accuracy), "accuracy {accuracy}");
    assert!(r.idle < 0.08, "idle {}", r.idle);
}

#[test]
fn harder_bots_kill_more() {
    // One match says little, so add up a few.
    let kills = |skill: BotSkill| -> u32 {
        (0..6)
            .map(|seed| play(5, 40.0, seed, skill.clone()).kills)
            .sum()
    };
    let (easy, hard) = (kills(BotSkill::easy()), kills(BotSkill::hard()));
    println!("easy {easy} kills, hard {hard}");
    assert!(hard as f32 > easy as f32 * 1.25, "easy {easy}, hard {hard}");
}
