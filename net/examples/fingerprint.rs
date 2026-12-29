//! Prints a number for the rules in this build, and one for how a match between
//! bots goes. The first must be the same on every system, or players can't join
//! each other. The second shows whether the systems calculate exactly alike. If
//! not, the server corrects tiny differences.

use net::{Mode, Server, Settings};
use sim::{BotSkill, Map};

fn main() {
    let settings = Settings {
        mode: Mode::Rounds {
            team_size: 5,
            first_to: 4,
            competitive: true,
        },
        maps: vec![Map::Depot],
        bots: BotSkill::default(),
        password: String::new(),
    };
    let mut server = Server::new(settings, 1);
    let mut hash = 0u64;
    for _ in 0..128 * 40 {
        server.advance();
        for fighter in &server.game.fighters {
            for part in fighter.body.pos.to_array() {
                hash = (hash ^ part.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    println!("rules {}", net::protocol::version());
    println!("match {hash}");
}
