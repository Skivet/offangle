# Offangle

Shooter chess: Counter-Strike-style rounds with portals, thinking smoke and
team plans. Fluid gunplay and movement come before everything else.

## Download

Ready-made versions for Linux, Windows and Mac are under *Releases* on GitHub,
with instructions. To build it yourself, read on.

## Play

Needs Rust and Godot 4.8.

```sh
cargo build && godot --path game
```

Run `godot --headless --path game --import` first on a fresh clone, or when
Godot reports missing sounds or an unknown `Player` type.

- **Play online**: join a server by address, or open one from the menu. See
  below.
- **Bomb rounds**: attackers plant at A or B, defenders stop them. Bots on both
  sides follow a plan: smoke and take a site, rush, or fake one and take the
  other. You can overrule your team's plan. "Just watch the bots" shows how
  they do it.
- **Deathmatch**: everyone against everyone.
- **Practice throws**: the bomb map with marked throws. Stand in a ring, put
  the crosshair on the dot, throw. While you hold a grenade, a line shows where
  it will go.
- **Practice range**: dummies, a movement course, and endless grenades.

All keys can be changed under Settings.

| Key | Action |
|---|---|
| WASD, mouse, Space | Move, look, jump |
| Shift | Sprint: faster and louder, and only forward |
| Ctrl / C | Duck / walk silently |
| Ctrl while sprinting | Slide: a fast, loud second. Jump out of it to keep the speed |
| Left click / R | Fire / reload |
| 1–4 | Main gun, pistol, knife, portal gun |
| 5–8 | Smoke, flash, blast, portal pair |
| B, then 1–8 | Buy before a round, or pick a gun |
| Wheel, Q | Next weapon, previous one |
| Guns: right click | Aim down the sights: steadier, but slower |
| Knife: left / right click | Slash / stab, deadly from behind |
| Portal gun: left / right click | Blue / orange portal |
| Mouse back / forward | Blue / orange portal without switching |
| Grenade: left / both / right click | Throw far / medium / soft, on release |
| E / G | Plant or defuse / drop the bomb |
| Z / X | Send your team to A / B |
| Tab | Scoreboard |
| T / V | Practice: back to the start / clear bullet holes |
| F1 | Live tuning panel |

## Good to know

- People, bullets, grenades, smoke and sight all go through portals, and
  everyone can use everyone's portals. Speed is kept: fall into a floor portal
  to fly out of a wall.
- In bomb rounds, the portal gun opens two portals per round, one pair. Moving an
  end counts as another one. Other modes have no limit.
- In competitive bomb rounds, everything but the pistol and the knife costs
  points: SMG 1300, rifle 2700, marksman rifle 3200, portal gun 4750, smoke 300,
  flash 200, blast 300, portal pair 1500. You start each half with 800, and
  whoever survives keeps their things.
- A won round pays 3250, a lost one 1400 and more after several in a row. Kills
  pay 300, with the SMG 600, the marksman rifle 200 and the knife 1500. Planting
  and defusing pay 300.
- In casual bomb rounds and everywhere else, guns are free to pick.
- Blasts destroy every portal they reach, yours too. It doesn't matter whose it
  is. Someone standing in it keeps it open until they step out.
- A portal pair is two grenades that belong together. Throw them whenever you
  like: once both have landed, their violet and green portals are linked. The
  portal gun's blue and orange pair is separate. They stick to the first surface
  where a portal fits, also where the gun can't see, and bounce for 0.4 seconds
  before that. Where nothing fits, the half comes back to your hand.
- The same throw always lands in the same place.
- Smoke fills the space it lands in, up to a fixed volume. It hides you from
  bots exactly where it looks thick. Blasts push it aside for a moment.
- Bots see and shoot through portals, but don't open them or plan routes through
  them yet.
- There is no friendly fire, but your own blast hurts you and flashes blind
  everyone.

## Online

**Open and join** under Play online runs a server inside the game, for as long as
you play. A dedicated one runs without Godot:

```sh
OFFANGLE_PASSWORD=... cargo run --release -p server -- --mode competitive --team-size 5 --bots normal
```

`--help` lists the options. It listens on UDP port 27128.

`deploy/` runs it in a locked-down container: only the server program, no rights,
read-only, with limits on CPU and memory. Load `firewall.nft` as well, at every
start of the machine. It stops the container from opening connections itself.

```sh
cd deploy && cp .env.example .env   # and fill it in
sudo nft -f firewall.nft
docker compose up -d --build
```

- Players and server must be built from the same source, or they refuse each
  other. Update them together.
- Moving and shooting never wait for the network. Your machine runs your actions
  at once and the server checks them. If it disagrees, you glide to the right
  place.
- Hits count where you saw the enemy, up to 0.3 seconds back. In return, you can
  be hit just after reaching cover.
- Bots fill empty places and take over for people who leave.
- The server only tells you where an enemy is if you could see or hear them now
  or within a quarter of a second. Smoke doesn't count as cover for this, so a
  modified game could still see through smoke. Right after a new portal opens,
  enemies behind it appear one round trip later.
- Set a password for a server that strangers can reach. It is never sent, only a
  proof of knowing it. Eight wrong ones lock an address out for a minute. The
  rest of the traffic is not encrypted.

## Layout

- `sim/`: the rules of the game in plain Rust, with no engine code. Uses Source
  units and a 128 Hz tick.
  - `movement`, `rifle`, `body`, `portal`, `grenade`: how things behave.
  - `game`: one tick of everything together. `rounds`: the bomb mode.
  - `arena`, `depot`: the levels. `nav`: finds routes on any level.
  - `bot`: one bot. `tactics`: the plan of a team.
  - `client`: turns mouse and keys at any frame rate into ticks, and makes
    shots appear on the next frame.
  - `crew`: all bots of a game. `past`: where everyone was a moment ago.
    `awareness`: what a player could see or hear.
- `net/`: the server, a player's connection to it, and what they send. Contains
  no sockets except in `socket`, so tests can simulate bad connections.
- `server/`: the dedicated server program.
- `bridge/`: connects `sim` to Godot.
- `game/`: the Godot project. The sounds are placeholders written by
  `game/tools/make_sounds.py`.

## Test

```sh
cargo test
godot --path game -s tools/smoke_test.gd -- --no-save   # opens a window for two minutes
```

Add part names such as `portals` or `rounds` after `--no-save` to run only
those. `join` needs a running server: `join address=127.0.0.1`.

Godot 4.8 occasionally hangs while exiting on Wayland, even with an empty
project. If a finished run doesn't close, kill the process.

## Release

Set `config/version` in `game/project.godot`, commit, then tag it:

```sh
git tag v0.1.0 && git push github v0.1.0
```

`.github/workflows/build.yml` tests and packs the game, and starts each package
once before publishing it. The Mac version follows when GitHub has a Mac free. Versions below 1.0 are marked as
pre-releases.

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md): you may play, change and share
Offangle, but not make money with it. The Rust packages and Godot have their own
licenses, which come with every download.
