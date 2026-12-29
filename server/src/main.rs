//! The dedicated server.

use net::{DEFAULT_PORT, Mode, Server, Settings, socket};
use sim::{BotSkill, Map};
use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const HELP: &str = "\
Usage: server [options]

  --mode competitive|casual|deathmatch
                             what to play (competitive). In competitive bomb
                             rounds, guns cost points; in casual ones, they
                             are free
  --maps NAME,NAME,...       where to play bomb rounds, in this order: depot,
                             viaduct, cistern (all). With several, players vote
                             for the next one after each match
  --team-size N              players per team in rounds, 1 to 5 (5)
  --first-to N               rounds needed to win (7)
  --fighters N               players in deathmatch, 2 to 12 (8)
  --minutes N                length of a deathmatch (10)
  --bots easy|normal|hard    skill of the bots, who fill empty places (normal)
  --listen ADDRESS:PORT      where to listen (0.0.0.0:27128)

Players need the password in the environment variable OFFANGLE_PASSWORD. Without
one, everyone who can reach the server may join.
";

struct Options {
    settings: Settings,
    listen: String,
}

fn parse_maps(names: &str) -> Result<Vec<Map>, String> {
    let mut maps = Vec::new();
    for name in names.split(',').map(str::trim) {
        let known = |map: &&Map| map.name().eq_ignore_ascii_case(name);
        let map = Map::BOMB.iter().find(known);
        let map = *map.ok_or(format!("there is no map called \"{name}\""))?;
        if maps.contains(&map) {
            return Err(format!("--maps has {name} twice"));
        }
        maps.push(map);
    }
    Ok(maps)
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Options, String> {
    let (mut mode, mut bots) = ("competitive".to_string(), BotSkill::default());
    let (mut team_size, mut first_to) = (5, 7);
    let (mut fighters, mut minutes) = (8, 10);
    let mut maps = Map::BOMB.to_vec();
    let mut listen = format!("0.0.0.0:{DEFAULT_PORT}");
    while let Some(option) = arguments.next() {
        let value = arguments.next().ok_or(format!("{option} needs a value"))?;
        let number = |low: u32, high: u32| {
            let number = value.parse().ok().filter(|n| (low..=high).contains(n));
            number.ok_or(format!("{option} must be from {low} to {high}"))
        };
        match option.as_str() {
            "--mode" => mode = value,
            "--maps" => maps = parse_maps(&value)?,
            "--team-size" => team_size = number(1, 5)? as usize,
            "--first-to" => first_to = number(1, 30)?,
            "--fighters" => fighters = number(2, 12)? as usize,
            "--minutes" => minutes = number(1, 120)?,
            "--bots" => {
                bots = match value.as_str() {
                    "easy" => BotSkill::easy(),
                    "normal" => BotSkill::default(),
                    "hard" => BotSkill::hard(),
                    _ => return Err("--bots must be easy, normal or hard".into()),
                }
            }
            "--listen" => listen = value,
            _ => return Err(format!("unknown option {option}")),
        }
    }
    let mode = match mode.as_str() {
        "competitive" | "casual" => Mode::Rounds {
            team_size,
            first_to,
            competitive: mode == "competitive",
        },
        "deathmatch" => Mode::Deathmatch {
            fighters,
            minutes: minutes as f64,
        },
        _ => return Err("--mode must be competitive, casual or deathmatch".into()),
    };
    Ok(Options {
        settings: Settings {
            mode,
            maps,
            bots,
            password: std::env::var("OFFANGLE_PASSWORD").unwrap_or_default(),
        },
        listen,
    })
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let options = parse(arguments.into_iter()).unwrap_or_else(|error| {
        eprintln!("{error}\n\n{HELP}");
        std::process::exit(2);
    });
    let socket = UdpSocket::bind(&options.listen).unwrap_or_else(|error| {
        eprintln!("Can't listen on {}: {error}", options.listen);
        std::process::exit(1);
    });
    let seed = SystemTime::now().duration_since(UNIX_EPOCH);
    let seed = seed.map_or(1, |time| time.as_nanos() as u64);
    println!(
        "Offangle server, listening on {} for {:?}",
        options.listen, options.settings.mode
    );
    if let Mode::Rounds { .. } = options.settings.mode {
        let names: Vec<&str> = options.settings.maps.iter().map(|m| m.name()).collect();
        println!("Maps: {}", names.join(", "));
    }
    if options.settings.password.is_empty() {
        println!("No password is set: everyone who can reach this may join");
    }
    let mut server = Server::new(options.settings, seed);
    // Say goodbye to everyone when asked to stop.
    let stop = Arc::new(AtomicBool::new(false));
    let told = stop.clone();
    ctrlc::set_handler(move || told.store(true, Ordering::Relaxed)).expect("no other handler");
    if let Err(error) = socket::serve(&socket, &mut server, &stop) {
        eprintln!("The network failed: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maps(arguments: &[&str]) -> Result<Vec<Map>, String> {
        let options = parse(arguments.iter().map(|a| a.to_string()));
        options.map(|o| o.settings.maps)
    }

    #[test]
    fn maps_are_chosen_by_name() {
        assert_eq!(maps(&[]).unwrap(), Map::BOMB);
        let chosen = maps(&["--maps", "Cistern, depot"]).unwrap();
        assert_eq!(chosen, [Map::Cistern, Map::Depot]);
        for wrong in ["", "yard", "depot,", "depot,Depot"] {
            assert!(maps(&["--maps", wrong]).is_err(), "took \"{wrong}\"");
        }
    }
}
