# arcade_shooter

A first-person arcade shooter with Counter-Strike-style gameplay. Fluid gunplay
and movement come before everything else.

Status: movement, one rifle and practice targets in a gray test room.

## Run

Needs Rust and Godot 4.8.

```sh
cargo build && godot --path game
```

Run `godot --headless --path game --import` first on a fresh clone, or when
Godot reports missing sounds or an unknown `Player` type.

| Key | Action |
|---|---|
| WASD, mouse | Move, look |
| Space or wheel down | Jump |
| Ctrl / Shift | Duck / walk |
| Left click | Fire |
| R | Reload |
| T | Back to the start |
| C | Clear bullet holes |
| F1 | Live tuning panel |
| Esc | Release the mouse (click to capture it again) |
| Alt+F4 | Quit |

Mouse sensitivity uses the CS scale. It is the `sensitivity` property on the
`Player` node in `game/main.tscn` (default 1.5).

## Layout

- `sim/`: the rules of the game in plain Rust, with no engine code. Uses Source
  units and a 128 Hz tick. The recoil pattern is in `sim/src/rifle.rs`, and
  `sim/src/client.rs` is what makes shots appear on the next frame.
- `bridge/`: connects `sim` to Godot.
- `game/`: the Godot project. The sounds are placeholders written by
  `game/tools/make_sounds.py`.

## Test

```sh
cargo test -p sim
godot --path game -s tools/smoke_test.gd    # opens a window for a few seconds
```

Godot 4.8 occasionally hangs while exiting on Wayland, even with an empty
project. If a finished run doesn't close, kill the process.
