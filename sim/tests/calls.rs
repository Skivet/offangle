//! Whether the bots go where the person on their team wants them.

use sim::crew::Crew;
use sim::game::{Input, YOU, step};
use sim::nav::Nav;
use sim::rounds::Phase;
use sim::{BotSkill, Game, Map, State, TICK, Tuning, Vec3};

/// The person runs onto a site and stays, perhaps after calling for one.
/// Returns the plan at the start, and how many of the four bots had been on
/// `watched` up to 20 seconds later.
fn push(
    map: Map,
    site: usize,
    called: Option<usize>,
    watched: usize,
    seed: u64,
) -> (String, usize) {
    let level = map.load();
    let sites = &level.objective.as_ref().unwrap().sites;
    let mut game = Game::bomb_rounds(&level, 5, 6, false);
    let mut crew = Crew::new(&level, &game, seed);
    crew.set_person(YOU, true);
    crew.think(&level, &Tuning::default(), &BotSkill::default(), &game);
    if let Some(site) = called {
        crew.call(YOU, site, &level, &game);
    }
    let plan = crew.intel(YOU, &level, &game).plan;

    let bases: Vec<Vec3> = game.fighters.iter().map(|f| f.body.pos).collect();
    let route = Nav::build(&level).route(bases[YOU], sites[site].center(), 1);
    let (mut pos, mut next) = (route[0], 0);
    let mut there = None;
    let mut came = [false; 4];
    while there.is_none_or(|t| game.time < t + 20.0) {
        crew.think(&level, &Tuning::default(), &BotSkill::default(), &game);
        let inputs = crew.inputs(|_| Input::default());
        game = step(&level, &Tuning::default(), &game, &inputs, TICK).0;
        game.end_tick(&level);

        // Only the orders matter here: the defenders stay at home, and none
        // of the attackers can die.
        for (i, fighter) in game.fighters.iter_mut().enumerate() {
            if i < 5 {
                fighter.health = 100.0;
            } else {
                fighter.body = State::at(bases[i]);
            }
        }
        if game.rounds.as_ref().unwrap().phase == Phase::Live && next < route.len() {
            let left = route[next] - pos;
            pos += left.clamp_length_max(250.0 * TICK);
            next += (left.length() < 4.0) as usize;
            game.fighters[YOU].body = State::at(pos);
        } else if next == route.len() && there.is_none() {
            there = Some(game.time);
        }
        for (bot, came) in game.fighters[1..5].iter().zip(&mut came) {
            let at = bot.body.pos;
            // The walls of both sites towards the attackers.
            *came |= at.distance(sites[watched].center()) < 700.0 && at.z < -216.0;
        }
    }
    (plan, came.iter().filter(|came| **came).count())
}

/// Every case on its own thread, as each plays most of a round.
fn all<T: Send>(maps: &[Map], seeds: u64, run: impl Fn(Map, u64, usize) -> T + Sync) -> Vec<T> {
    let run = &run;
    std::thread::scope(|scope| {
        let cases = maps
            .iter()
            .flat_map(|map| (1..=seeds).map(move |seed| (*map, seed)));
        let threads: Vec<_> = cases
            .map(|(map, seed)| scope.spawn(move || [0, 1].map(|site| run(map, seed, site))))
            .collect();
        let results = threads.into_iter().flat_map(|t| t.join().unwrap());
        results.collect()
    })
}

#[test]
fn bots_follow_a_person_who_pushes_without_a_call() {
    let runs = all(
        &[Map::Depot, Map::Viaduct, Map::Cistern],
        6,
        |map, seed, site| {
            let (plan, came) = push(map, site, None, site, seed);
            let name = ["A", "B"][site];
            println!("LAB {map:?} {seed}, pushing {name}, plan \"{plan}\": {came} of 4 came");
            (plan.ends_with(name), came)
        },
    );
    // One may be held up by a fight on the way, and very rarely two.
    let few = runs.iter().filter(|(_, came)| *came < 3).count();
    assert!(few <= 1 && runs.iter().all(|(_, came)| *came >= 2));
    assert!(runs.iter().any(|(fits, _)| !fits), "every plan fit anyway");
}

#[test]
fn a_call_counts_for_more_than_where_the_person_goes() {
    let runs = all(&[Map::Depot], 4, |map, seed, site| {
        push(map, site, Some(1 - site), 1 - site, seed).1
    });
    assert!(runs.iter().all(|came| *came >= 3), "{runs:?}");
}
