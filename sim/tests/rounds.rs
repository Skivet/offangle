use sim::game::{Act, Input, Press, Slot, YOU, step};
use sim::grenade::Kind;
use sim::gun::Gun;
use sim::nav::Nav;
use sim::rifle::Aim;
use sim::rounds::{Bomb, Phase, Reason};
use sim::shop::Item;
use sim::{Client, Game, Keys, State, TICK, Tuning, Vec3, depot::depot};

#[test]
fn every_useful_place_on_the_map_can_be_reached() {
    let level = depot();
    let nav = Nav::build(&level);
    let objective = level.objective.as_ref().unwrap();
    let mut places: Vec<(String, Vec3)> = Vec::new();
    for site in &objective.sites {
        places.push((format!("plant {}", site.name), site.plant));
        places.extend(
            site.gather
                .iter()
                .map(|p| (format!("gather {}", site.name), *p)),
        );
        places.extend(
            site.holds
                .iter()
                .map(|h| (format!("hold {}", site.name), h.pos)),
        );
        places.extend(
            site.guards
                .iter()
                .map(|h| (format!("guard {}", site.name), h.pos)),
        );
        assert!(site.contains(site.plant), "can't plant at {}", site.name);
    }
    places.extend(objective.mid_holds.iter().map(|h| ("mid".into(), h.pos)));
    places.extend(objective.lineups.iter().map(|l| (l.name.into(), l.from)));
    places.extend(level.spawns.iter().map(|s| ("base".into(), s.pos)));
    let start = objective.bases[0][2].pos;
    for (name, pos) in &places {
        let hull = State::at(*pos).hull();
        assert!(
            level.world.is_free(*pos, hull),
            "{name} at {pos} is inside something"
        );
        let node = nav.nodes[nav.nearest(*pos)];
        assert!(node.distance(*pos) < 48.0, "{name} at {pos} is off the map");
        assert!(!nav.route(start, *pos, 1).is_empty(), "no way to {name}");
    }
    let length = |from: Vec3, to: Vec3| {
        let route = nav.route(from, to, 1);
        route.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() / 215.0
    };
    let enemy = objective.bases[1][2].pos;
    for site in &objective.sites {
        let (attack, defend) = (length(start, site.plant), length(enemy, site.plant));
        println!(
            "{}: attackers {attack:.1} s, defenders {defend:.1} s",
            site.name
        );
        assert!(defend + 2.0 < attack && attack < 25.0);
    }
    for a in &objective.bases[0] {
        for b in &objective.bases[1] {
            let eye = Vec3::Y * 64.0;
            assert!(
                !level.world.is_clear(a.pos + eye, b.pos + eye),
                "bases see each other"
            );
        }
    }
}

#[test]
fn lineups_land_where_they_should() {
    let level = depot();
    let targets = [
        [930.0, -1010.0],
        [625.0, -350.0],
        [1100.0, -620.0],
        [-910.0, -1010.0],
        [-680.0, -496.0],
        [-1100.0, -620.0],
        [176.0, -940.0],
        [1250.0, -170.0],
        [-1320.0, -170.0],
    ];
    for (lineup, target) in level.objective.unwrap().lineups.iter().zip(targets) {
        let miss = (lineup.lands.x - target[0]).hypot(lineup.lands.z - target[1]);
        println!(
            "{}: {miss:.0} units off, strength {}, lands {}",
            lineup.name, lineup.strength, lineup.lands
        );
        let allowed = if lineup.kind == Kind::Flash {
            200.0
        } else {
            70.0
        };
        assert!(miss < allowed, "{}", lineup.name);
    }
}

fn run(level: &sim::arena::Level, game: &mut Game, inputs: &[Input], seconds: f64) {
    for _ in 0..(seconds / TICK as f64).ceil() as usize {
        *game = step(level, &Tuning::default(), game, inputs, TICK).0;
        game.end_tick(level);
    }
}

#[test]
fn planting_defusing_and_exploding_decide_rounds() {
    let level = depot();
    let mut game = Game::bomb_rounds(&level, 1, 3, false);
    let mut inputs = vec![Input::default(); 2];
    let phase = |g: &Game| g.rounds.as_ref().unwrap().phase;
    let bomb = |g: &Game| g.rounds.as_ref().unwrap().bomb;
    let plant = level.objective.as_ref().unwrap().sites[0].plant;

    // Nobody moves before the start.
    inputs[YOU].movement.forward = 1.0;
    let start = game.fighters[YOU].body.pos;
    run(&level, &mut game, &inputs, 2.0);
    assert!(phase(&game) == Phase::Freeze && game.fighters[YOU].body.pos.distance(start) < 2.0);
    inputs[YOU].movement.forward = 0.0;
    run(&level, &mut game, &inputs, 3.5);
    assert_eq!(phase(&game), Phase::Live);

    // Planting takes 3 seconds without a break, on a site.
    inputs[YOU].using = true;
    run(&level, &mut game, &inputs, 3.5);
    assert_eq!(bomb(&game), Bomb::Carried(YOU));
    game.fighters[YOU].body = State::at(plant);
    run(&level, &mut game, &inputs, 2.0);
    inputs[YOU].using = false;
    run(&level, &mut game, &inputs, 0.1);
    inputs[YOU].using = true;
    run(&level, &mut game, &inputs, 2.0);
    assert_eq!(bomb(&game), Bomb::Carried(YOU));
    run(&level, &mut game, &inputs, 1.2);
    assert!(matches!(bomb(&game), Bomb::Planted { site: 0, .. }));

    // Defused in time.
    inputs[YOU].using = false;
    game.fighters[1].body = State::at(plant + Vec3::X * 40.0);
    inputs[1].using = true;
    run(&level, &mut game, &inputs, 5.1);
    let rounds = game.rounds.as_ref().unwrap();
    assert_eq!(
        (rounds.result, rounds.wins),
        (Some((1, Reason::Defused)), [0, 1])
    );

    // Next round: planted and left to explode.
    inputs[1].using = false;
    run(&level, &mut game, &inputs, 9.5);
    assert_eq!(
        (phase(&game), game.rounds.as_ref().unwrap().number),
        (Phase::Live, 2)
    );
    game.fighters[YOU].body = State::at(plant);
    inputs[YOU].using = true;
    run(&level, &mut game, &inputs, 3.2);
    inputs[YOU].using = false;
    run(&level, &mut game, &inputs, 35.0);
    let rounds = game.rounds.as_ref().unwrap();
    assert_eq!(
        (rounds.result, rounds.wins),
        (Some((0, Reason::Exploded)), [1, 1])
    );
    assert!(!game.fighters[YOU].is_alive(), "too close to the bomb");

    // Sides swap for the third round, and running out of time is a loss.
    run(&level, &mut game, &inputs, 4.5 + 5.0 + 100.5);
    let rounds = game.rounds.as_ref().unwrap();
    assert_eq!(
        (rounds.attackers, rounds.result),
        (1, Some((0, Reason::OutOfTime)))
    );
    assert!(game.fighters[YOU].is_alive());
}

#[test]
fn the_bomb_can_be_dropped_and_picked_up() {
    let level = depot();
    let mut game = Game::bomb_rounds(&level, 2, 3, false);
    let mut inputs = vec![Input::default(); 4];
    run(&level, &mut game, &inputs, 5.5);
    let Bomb::Carried(who) = game.rounds.as_ref().unwrap().bomb else {
        panic!()
    };
    inputs[who].presses = vec![Press {
        at: 0.0,
        aim: game.fighters[who].aim,
        act: Act::DropBomb,
    }];
    run(&level, &mut game, &inputs, 0.005);
    inputs[who].presses.clear();
    run(&level, &mut game, &inputs, 0.5);
    assert!(matches!(
        game.rounds.as_ref().unwrap().bomb,
        Bomb::Dropped { .. }
    ));
    let place = game.fighters[who].body;
    game.fighters[1 - who].body = place;
    run(&level, &mut game, &inputs, 0.1);
    assert_eq!(game.rounds.as_ref().unwrap().bomb, Bomb::Carried(1 - who));
}

/// Ten bots play whole matches. Both sides must have a chance, sites must be
/// taken, and the smokes must be thrown.
#[test]
fn bots_play_whole_matches_with_tactics() {
    let matches: Vec<_> = (1..=6u64)
        .map(|seed| {
            std::thread::spawn(move || {
                let mut client = Client::bomb_rounds(5, 6, seed % 2 == 0, seed, true);
                let mut log = Vec::new();
                let (mut decided, mut planted, mut smokes, mut most) = (0, false, 0, 0);
                for _ in 0..(1500.0 / TICK) as usize {
                    client.advance(TICK, Keys::default());
                    let game = &client.game;
                    let rounds = game.rounds.as_ref().unwrap();
                    planted |= rounds.phase == Phase::Live && rounds.is_planted();
                    most = most.max(game.smokes.len());
                    for f in &game.fighters {
                        let p = f.body.pos;
                        assert!(p.x.abs() < 1536.0 && p.z.abs() < 1408.0 && p.y > -1.0, "escaped {p}");
                    }
                    if rounds.phase == Phase::After && rounds.number > decided {
                        decided = rounds.number;
                        smokes += most;
                        let (winner, reason) = rounds.result.unwrap();
                        let attack = winner == rounds.attackers;
                        let left = rounds.phase_ends - 4.0;
                        let style = client.style().unwrap();
                        let alive = game.fighters.iter().filter(|f| f.is_alive()).count();
                        let guns = game.fighters.iter().filter(|f| f.main.is_some()).count();
                        println!("match {seed} round {decided}: {guns} guns, {style:?}, attackers {}, {reason:?}, planted {planted}, {alive} alive, at {left:.0}",
                            if attack { "win" } else { "lose" });
                        log.push((attack, reason, planted, seed % 2 == 0));
                        (planted, most) = (false, 0);
                    }
                    if game.is_over() {
                        break;
                    }
                }
                assert!(client.game.is_over(), "the match never ended");
                (log, smokes)
            })
        })
        .collect();
    let results: Vec<_> = matches.into_iter().map(|m| m.join().unwrap()).collect();
    let log: Vec<_> = results.iter().flat_map(|r| r.0.clone()).collect();
    let share = |n: usize| n as f32 / log.len() as f32;
    let attack = share(log.iter().filter(|r| r.0).count());
    let planted = share(log.iter().filter(|r| r.2).count());
    let timeouts = share(log.iter().filter(|r| r.1 == Reason::OutOfTime).count());
    let smokes = results.iter().map(|r| r.1).sum::<usize>() as f32 / log.len() as f32;
    println!(
        "{} rounds: attackers win {:.0}%, planted {:.0}%, out of time {:.0}%, {smokes:.1} smokes at once",
        log.len(),
        attack * 100.0,
        planted * 100.0,
        timeouts * 100.0
    );
    for competitive in [false, true] {
        let these: Vec<_> = log.iter().filter(|r| r.3 == competitive).collect();
        let won = these.iter().filter(|r| r.0).count() as f32 / these.len() as f32;
        println!(
            "competitive {competitive}: attackers win {:.0}% of {}",
            won * 100.0,
            these.len()
        );
    }
    assert!((0.25..0.75).contains(&attack));
    assert!(planted > 0.3 && timeouts < 0.15 && smokes > 0.8);
}

/// A competitive match of one against one, in which nobody moves.
struct Duel {
    level: sim::Level,
    game: Game,
}

impl Duel {
    fn new() -> Self {
        let level = depot();
        let game = Game::bomb_rounds(&level, 1, 4, true);
        Self { level, game }
    }

    fn act(&mut self, who: usize, act: Act) {
        let mut inputs = vec![Input::default(); 2];
        inputs[who].presses.push(Press {
            at: 0.0,
            aim: Aim::default(),
            act,
        });
        self.game = step(&self.level, &Tuning::default(), &self.game, &inputs, TICK).0;
        self.game.end_tick(&self.level);
    }

    fn shop(&mut self, item: Item) -> u32 {
        self.act(YOU, Act::Shop(item));
        self.game.fighters[YOU].points
    }

    /// Lets time pass until a phase begins.
    fn until(&mut self, phase: Phase) {
        for _ in 0..(200.0 / TICK) as usize {
            self.act(YOU, Act::Call(0));
            if self.game.rounds.as_ref().unwrap().phase == phase {
                return;
            }
        }
        panic!("never got to {phase:?}");
    }
}

#[test]
fn everything_but_the_pistol_costs_points() {
    let mut duel = Duel::new();
    let you = |duel: &Duel| duel.game.fighters[YOU].clone();
    assert_eq!((you(&duel).points, you(&duel).slot), (800, Slot::Pistol));
    assert!(you(&duel).main.is_none() && !you(&duel).portal_gun);
    // Too expensive, then affordable, then returned.
    assert_eq!(duel.shop(Item::PortalGun), 800);
    assert_eq!(duel.shop(Item::Gun(Gun::Rifle)), 800);
    assert_eq!(duel.shop(Item::Grenade(Kind::Flash)), 600);
    assert_eq!(duel.shop(Item::Grenade(Kind::Flash)), 800);
    assert_eq!(you(&duel).grenades, [0; 4]);
    // Two smokes fit.
    let points = [0; 3].map(|_| duel.shop(Item::Grenade(Kind::Smoke)));
    assert_eq!(points, [500, 200, 800]);

    // Without the portal gun there are no portals, not even quick ones.
    duel.until(Phase::Live);
    duel.act(YOU, Act::Portal(0));
    assert_eq!(you(&duel).portal_shots, 0);
    duel.act(YOU, Act::Switch(Slot::Main));
    assert_eq!(you(&duel).slot, Slot::Pistol);
    assert_eq!(
        duel.shop(Item::Grenade(Kind::Flash)),
        800,
        "too late to buy"
    );

    // Time runs out, and you attacked: a loss for you, a win for them.
    duel.until(Phase::Freeze);
    assert_eq!(you(&duel).points, 800 + 1400);
    assert_eq!(duel.game.fighters[1].points, 800 + 3250);
}

#[test]
fn points_buy_guns_that_survivors_keep() {
    let mut duel = Duel::new();
    duel.game.fighters[YOU].points = 9000;
    assert_eq!(duel.shop(Item::Gun(Gun::Smg)), 7700);
    assert_eq!(
        duel.shop(Item::Gun(Gun::Rifle)),
        6300,
        "the SMG is returned"
    );
    assert_eq!(duel.shop(Item::PortalGun), 1550);
    assert_eq!(duel.shop(Item::PortalGun), 6300);
    assert_eq!(duel.shop(Item::PortalGun), 1550);
    assert_eq!(duel.shop(Item::Grenade(Kind::Smoke)), 1250);
    duel.until(Phase::Live);
    duel.until(Phase::Freeze);
    let you = duel.game.fighters[YOU].clone();
    assert_eq!(you.main.as_ref().unwrap().gun, Gun::Rifle);
    assert!(you.portal_gun && you.portals_left == 2 && you.grenades[0] == 1);
    assert_eq!(you.points, 1250 + 1400);
    // Swapping the gun that was kept, and changing your mind.
    duel.game.fighters[YOU].points = 5000;
    assert_eq!(duel.shop(Item::Gun(Gun::Rifle)), 5000, "already there");
    assert_eq!(duel.shop(Item::Gun(Gun::Marksman)), 1800);
    assert_eq!(duel.shop(Item::Gun(Gun::Marksman)), 5000);
    assert_eq!(
        duel.game.fighters[YOU].main.as_ref().unwrap().gun,
        Gun::Rifle
    );

    // Losing again pays more. The second half starts from nothing.
    duel.until(Phase::Live);
    duel.until(Phase::Freeze);
    assert_eq!(duel.game.fighters[YOU].points, 5000 + 1900);
    duel.until(Phase::Live);
    duel.until(Phase::Freeze);
    let you = &duel.game.fighters[YOU];
    assert_eq!(duel.game.rounds.as_ref().unwrap().number, 4);
    assert_eq!(
        (you.points, you.portal_gun, you.main.is_none()),
        (800, false, true)
    );
}

#[test]
fn casual_rounds_give_a_free_pick() {
    let level = depot();
    let mut duel = Duel {
        game: Game::bomb_rounds(&level, 1, 4, false),
        level,
    };
    duel.shop(Item::Gun(Gun::Marksman));
    let gun = |duel: &Duel| duel.game.fighters[YOU].main.as_ref().unwrap().gun;
    assert_eq!(gun(&duel), Gun::Marksman);
    duel.until(Phase::Live);
    duel.shop(Item::Gun(Gun::Smg));
    assert_eq!(gun(&duel), Gun::Marksman, "not during a round");
    duel.until(Phase::Freeze);
    assert_eq!(gun(&duel), Gun::Smg);
    assert!(duel.game.fighters[YOU].portal_gun);
}

#[test]
fn one_portal_grenade_makes_a_pair() {
    let mut duel = Duel::new();
    duel.game.fighters[YOU].points = 2500;
    assert_eq!(duel.shop(Item::Grenade(Kind::Portal)), 1000);
    assert_eq!(duel.shop(Item::Grenade(Kind::Portal)), 2500);
    assert_eq!(duel.shop(Item::Grenade(Kind::Portal)), 1000);
    assert_eq!(duel.game.fighters[YOU].grenades, [0, 0, 0, 2]);
    duel.until(Phase::Live);
    for (n, yaw) in [(1, 0.0_f32), (2, 90.0)] {
        duel.act(YOU, Act::Switch(Slot::Grenade(Kind::Portal)));
        for _ in 0..(1.5 / TICK) as usize {
            duel.act(YOU, Act::Call(0));
        }
        let mut inputs = vec![Input::default(); 2];
        inputs[YOU].presses.push(Press {
            at: 0.0,
            aim: Aim {
                yaw: yaw.to_radians(),
                pitch: 0.4,
            },
            act: Act::Throw(0.55),
        });
        duel.game = step(&duel.level, &Tuning::default(), &duel.game, &inputs, TICK).0;
        for _ in 0..(3.0 / TICK) as usize {
            duel.act(YOU, Act::Call(0));
        }
        let open = duel.game.portals[2 + YOU].iter().flatten().count();
        assert_eq!(open, n, "after throw {n}");
    }
}
