# arcade_shooter

A first-person arcade shooter with Counter-Strike-style gameplay, plus
portals. Fluid gunplay and movement come before everything else.

## Play

Needs Rust and Godot 4.8.

```sh
cargo build && godot --path game
```

Run `godot --headless --path game --import` first on a fresh clone, or when
Godot reports missing sounds or an unknown `Player` type.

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
| WASD, mouse, Space or wheel down | Move, look, jump |
| Ctrl / Shift | Duck / walk quietly |
| Left click / R | Fire / reload |
| 1–5, Q | Rifle, portal gun, smoke, flash, blast; previous one |
| Portal gun: left / right click | Blue / orange portal |
| Mouse back / forward | Blue / orange portal without switching |
| Grenade: left / both / right click | Throw far / medium / soft, on release |
| E / G | Plant or defuse / drop the bomb |
| Z / X | Send your team to A / B |
| Tab | Scoreboard |
| T / C | Practice: back to the start / clear bullet holes |
| F1 | Live tuning panel |

## Good to know

- People, bullets, grenades, smoke and sight all go through portals, and
  everyone can use everyone's portals. Speed is kept: fall into a floor portal
  to fly out of a wall.
- The same throw always lands in the same place.
- Smoke fills the space it lands in, up to a fixed volume. It hides you from
  bots exactly where it looks thick. Blasts push it aside for a moment.
- Bots see and shoot through portals, but don't open them or plan routes through
  them yet.
- There is no friendly fire, but your own blast hurts you and flashes blind
  everyone.

## Layout

- `sim/`: the rules of the game in plain Rust, with no engine code. Uses Source
  units and a 128 Hz tick.
  - `movement`, `rifle`, `body`, `portal`, `grenade`: how things behave.
  - `game`: one tick of everything together. `rounds`: the bomb mode.
  - `arena`, `depot`: the levels. `nav`: finds routes on any level.
  - `bot`: one bot. `tactics`: the plan of a team.
  - `client`: turns mouse and keys at any frame rate into ticks, and makes
    shots appear on the next frame.
- `bridge/`: connects `sim` to Godot.
- `game/`: the Godot project. The sounds are placeholders written by
  `game/tools/make_sounds.py`.

## Test

```sh
cargo test -p sim
godot --path game -s tools/smoke_test.gd -- --no-save   # opens a window for two minutes
```

Add part names such as `portals` or `rounds` after `--no-save` to run only
those.

Godot 4.8 occasionally hangs while exiting on Wayland, even with an empty
project. If a finished run doesn't close, kill the process.
