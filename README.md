# Offangle

![OFF/ANGLE](docs/images/logo.png)

Shooter chess: Counter-Strike-style rounds with portals, thinking smoke and
team plans. Fluid gunplay and movement come before everything else.

![Site A at night, with containers, neon signs and the city behind it](docs/images/site-a.jpg)

It is an early version, and everything may still change.

## What it does differently

| | |
|---|---|
| ![An orange portal opening in a ring of glowing triangles, with the other end of the street behind it](docs/images/portals.jpg) | **Portals.** People, bullets, grenades, smoke and sight all go through, and everyone can use everyone's. Blasts destroy them. |
| ![A green portal with a view of site B behind the wall, and the other half in the hand](docs/images/portal-pair.jpg) | **Portal pairs.** Two grenades that belong together. Throw one over a wall now and the other when you need it. |
| ![Smoke with a large hole blown into its front](docs/images/smoke.jpg) | **Smoke** fills the space it lands in, pours through portals, and is torn open by blasts. |
| ![A sensor on the ground, reporting that it hears one person](docs/images/sensor.jpg) | **Sensors**, only for defenders. They warn the team when enemies run past. Attackers can walk by silently or shoot them. |
| ![The gun held at an angle during a slide](docs/images/slide.jpg) | **Movement.** Counter-strafing and air-strafing as in Counter-Strike, plus a slide out of a sprint. Good hops are rewarded, within limits. |
| ![The shop with its prices before a round](docs/images/shop.jpg) | **Bomb rounds** with points to spend, and bots on both sides that follow a team plan. |

## Download

Get the newest version from [Releases](https://github.com/Skivet/offangle/releases),
then unpack it and start it:

| System | File | Start |
|---|---|---|
| Windows | `Offangle-windows.zip` | `Offangle.exe` |
| Mac | `Offangle-macos.zip` | *Offangle*, from the Applications folder |
| Linux | `Offangle-linux.tar.gz` | `Offangle.x86_64` |

**[How to play](docs/PLAY.md)** shows every step with pictures: installing, the
warnings from Windows and macOS, joining a server, and your first round.

A release can only join servers of the same version. The Mac file can appear
later than the others.

## Play

To run it from source, you need Rust and Godot 4.8.

```sh
cargo build && godot --path game
```

Run `godot --headless --path game --import` first on a fresh clone, or when
Godot reports missing sounds or an unknown `Player` type.

- **Play online**: join a server by address, or open one from the menu. See
  below.
- **Bomb rounds**: attackers plant at A or B, defenders stop them. Bots on both
  sides follow a plan: smoke and take a site, rush, or fake one and take the
  other. Defenders place sensors, and throw a blast and a flash at attackers they
  know to be waiting outside. You can overrule your team's plan with a call, or
  by pushing the other site: after a second, the bots come along. "Just watch
  the bots" shows how they do it.
  You choose the map before you start, see [Maps](#maps).
- **Deathmatch**: everyone against everyone.
- **Throws**, under Practice: the bomb map with marked throws. Stand in a ring,
  put the crosshair on the dot, throw. While you hold a grenade, a line shows
  where it will go.
- **Range**, under Practice: dummies, a movement course, and endless grenades.

![The start screen, with the modes on the left and the city behind them](docs/images/menu.jpg)

All keys can be changed under Settings. Esc opens the menu during a game.

### Maps

| Bomb map | A | B | Between them |
|---|---|---|---|
| *Depot* | On a low platform | In a yard | Mid, with doors |
| *Viaduct* | Up on a terrace | Down in a yard | A bridge over the plaza |
| *Cistern* | In a yard with a ledge | At the bottom of a drained pool | A plaza, and a hall below it |

Servers play all three in turn, unless they are set up differently. Players can
vote for another one, see [Online](#online).

![Site B on Cistern: a drained pool with crates, and the way into the hall below the plaza](docs/images/cistern.jpg)

On *Cistern*, whoever holds the hall below the plaza threatens both sites. Ways
into it are a ramp and a shaft from the plaza, a gate from B and a ramp from A.
You can also jump into the pool from its rim. Bots rarely go through the hall.

| Key | Action |
|---|---|
| WASD, mouse, Space | Move, look, jump |
| Shift | Sprint: faster and louder, and only forward |
| Ctrl / C | Duck / walk silently |
| Hold Space, running at a ledge | Vault over it, if it is no higher than your head |
| Ctrl while sprinting | Slide: a fast, loud second. Jump out of it to keep the speed |
| Middle click | Mark what you look at for your team |
| Y / U or Enter | Chat with everyone / with your team |
| Left click / R | Fire / reload |
| 1–4 | Main gun, pistol, knife, portal gun |
| 5–9 | Smoke, flash, blast, portal pair, sensor |
| 0, or one wheel step up from the main gun | The bomb, if you carry it |
| B, then 1–9, 0, - and = | Buy before a round, or pick your guns |
| Wheel, Q | Next weapon, previous one |
| Guns: right click | Aim down the sights: steadier, but slower |
| Knife: left / right click | Slash / stab, deadly from behind |
| Portal gun: left / right click | Blue / orange portal |
| Mouse back / forward | Blue / orange portal without switching |
| Grenade or bomb: left / both / right click | Throw far / medium / soft, on release |
| E | Plant or defuse, or take the gun you look at |
| G | Throw your gun to a teammate. Hold: throw the bomb |
| Z / X | Send your team to A / B |
| J / N | Online: vote yes / no |
| Tab | Scoreboard |
| T / V | Practice: back to the start / clear bullet marks |
| F1 | Live tuning panel |

Controllers work too, in the menu as well. Plug one in and press something; the
hints on the screen follow whatever you used last. There is no aim assist.

| Controller (Xbox names) | Action |
|---|---|
| Left stick | Run, or walk silently if tilted less than half. Click: sprint |
| Right stick | Look. Click: mark for your team |
| RT / LT | Fire / sights, and whatever else the mouse buttons do |
| A / B | Jump, or vault if you hold it / duck, until pressed again |
| X | Reload. At a site or the bomb: hold to plant or defuse. Looking at a gun on the ground: take it |
| Y, LB, RB | Last weapon, previous one, next one |
| D-pad | Up: shop. Left / right: send your team to A / B. Down: throw your gun, or hold to throw the bomb |
| View / Menu | Scoreboard / menu |

Settings has the turning speed, dead zone and so on under Controller, and every
button under Buttons.

## On the screen

![A bomb round: score at the top, map on the left, weapons on the right](docs/images/round.jpg)

- **Top**: the time and both scores, with a mark for everyone who is still alive.
  Your team is blue, the other one orange-red. The middle turns red once the bomb
  is planted.
- **Left**: the map of the level, with your team and the enemies it sees. What
  lies below the street is green, on *Cistern*. Health is at the bottom, and your
  points above it in competitive rounds.
- **Right**: who killed whom and with what. A yellow target stands for a
  headshot. Below that is everything you carry, with its key, and your ammo.
- **Tab** shows kills, deaths, your team's points and, online, everyone's ping.
- When a round is decided, a banner says who won it and why, in green for your
  team and red for the other, with its own sound.
- To hide the small numbers at the top left, turn off *Show speed, spread and
  fps* under Settings, Video.

## What you hear

- **Steps**: running carries 28 meters, sprinting and sliding 45. Walking and
  ducking are silent. If you hear your own steps, others can, too.
- **Reloading** carries 13 meters: the magazine comes out, a new one goes in,
  and the bolt closes. You can see it, too: the other hand goes down to the belt
  for the new magazine. Each gun has its own shot, and the smaller the gun, the
  higher the clicks.
- **Walls** muffle sounds, and what is behind you sounds a little duller.
- **Portals** let sound through. It comes out of the opening, as far away as it
  really travelled, so an open portal can give you away. One within a few steps
  hums.
- A **crack** close to your ear is a bullet that missed you.
- **Metal** rings when a bullet hits it. Containers get a hole that glows for a
  moment, concrete chips and throws up a little dust. Slides and landings raise
  dust as well, always too thin and too low to hide in.

Settings, Sound has the volume, and a separate one for the city in the
background.

## Find your way

The light strips and signs show which part of the map you are in: pink for A,
teal for B, yellow for the middle, violet for the attackers' base and blue for
the defenders' base. The walls have a tint of the same color. The tower with
the rings is always in the north.

Enemies glow orange at the edges and teammates blue, and so do collars, visors
and light strips. No skin changes that. The portal gun looks the same for
everyone, too.

![Warden with a helmet full of sensors, Specter with a half mask and Vesper with a mechanical arm](docs/images/people.jpg)

Three characters fight on both sides: Warden, Specter and Vesper, each in two
sets of colors. They differ only in looks. Bullets hit the same shape.

Pick a skin for your own guns under Settings, Video: Service, Nightshift or
Redline. Skins only change colors, and everyone sees yours.

![The guns in their three skins](docs/images/skins.jpg)

## Graphics

Settings, Graphics has four quality levels. High is the default; computers without a
separate graphics card start on Low. These are frame rates at 1440p on a Radeon
RX 5700 XT:

| Level | Bomb round | Two portals in view | What it draws |
| --- | --- | --- | --- |
| Low | 420 fps | 435 fps | Flat surfaces, no reflections, no glow |
| Medium | 420 fps | 350 fps | Detailed surfaces, reflections in puddles, glow |
| High | 285 fps | 240 fps | Reflections all over the wet ground, shading in corners, smoother edges |
| Ultra | 260 fps | 220 fps | Softer shadows and finer shading |

- You can also set each part yourself. If the game is still slow, lower the
  *Resolution*; menus and crosshair stay sharp.
- No level helps you see others. Light, haze, smoke and who casts a shadow
  are always the same, and reflections never show people.
- Nothing here delays your input. Leave vsync off, and set the frame cap a bit
  below what your screen can show if it has adaptive sync.
- Shops, signs, cables and roofs are only for looks. Bullets, grenades and
  people touch nothing but walls, boxes and platforms.
- Nobody gets out over the outer walls, however fast a portal throws them, and
  no portal opens on top. Whatever you throw still flies over.

## Good to know

- People, bullets, grenades, smoke and sight all go through portals, and
  everyone can use everyone's portals. Speed is kept: fall into a floor portal
  to fly out of a wall.
- The portal gun shoots through open portals, too: the new end opens where the
  shot comes out and lands. Aim at an open portal to reach a place you can only
  see through it. A single end without its partner stops the shot.
- The portal gun never runs out, but it recharges. As soon as its two portals
  connect, each color needs 10 seconds until you can place it again, and moving
  one of them later costs only that one. A single portal without its partner can
  be moved freely. Half a ring on each side of the crosshair shows how far they
  are. Only one pair per gun is open at a time. A gun you pass on keeps
  recharging where it was, and practice has no wait at all.
- In competitive bomb rounds, everything but the pistol and the knife costs
  points: heavy pistol 700, SMG 1300, shotgun 1500, rifle 2700, marksman rifle
  3200, heavy sniper 4750, portal gun 4750, smoke 300, flash 200, blast 300, portal pair 1500,
  sensor 400. You start each half with 800, and whoever survives keeps their things.
- A won round pays 3250, a lost one 1400 and more after several in a row. Kills
  pay 300, with the shotgun 900, the SMG 600, the marksman rifle 200, the
  heavy sniper 100 and the knife 1500. Planting and defusing pay 300.
- The heavy sniper kills with one hit to the head, chest or stomach. Its bullet
  goes on through people and keeps 75 % of its damage behind each: a full-health
  enemy survives a second-hand hit to the chest, but not to the stomach. In
  competitive rounds that includes your teammates. It holds 5, fires every 1.5
  seconds, reloads in 3.7, needs its scope, and slows you down more than any
  other gun.
- Planting takes 3 seconds and both hands. Your gun is away, a reload you had
  started is lost, and once the bomb is down or you let go, it takes 0.3 seconds
  to draw it again. First comes the code, then the pin: once that is out, after
  two seconds, the light blinks. Whoever defuses can shoot as soon as they let go.
- Bullets go through wooden crates and nothing else. Every low crate you see
  planks on is wooden; steel, concrete and everything taller is safe. Through a
  normal crate, the marksman rifle keeps about 75 % of its damage, the rifle and
  the heavy pistol 60 %, the SMG 35 % and the pistol 30 %, and the shotgun's
  pellets stay in the wood. More wood costs more. Practice has a crate of each
  kind with a dummy behind it.
- In casual bomb rounds and everywhere else, guns are free to pick.
- Guns can change hands in bomb rounds. You throw the one you hold to where you
  look, and a teammate without a main gun or portal gun catches it by touching
  it. A gun bought for someone else leaves you your own, but what you gave away
  can't be returned for points.
- The dead drop everything but the small pistol and their grenades, with the
  bullets that were left. You can swap your gun for one you look at.
  Bullets knock guns on the ground away, and blasts throw them several meters,
  so you can keep one from the enemy or get it out of a dangerous spot. The bomb
  stays where it is.
  Whatever is on the ground when a round ends is gone. Under Settings → Game
  you can turn off picking guns up by touch, and switching to them.
- Once you are dead, the lower right corner lists the damage you did to each
  enemy, blasts included. In competitive rounds it only appears when the round
  is over, because it tells how weak the enemies are.
- Whoever has the bomb can take it in both hands and throw it like a grenade:
  far, medium or soft. Without switching, it is thrown by holding the key for
  guns for a quarter of a second, or at once with the knife, a grenade or the
  small pistol in hand. It flies as far as a gun at most, bounces off walls and goes through portals. A teammate
  catches it by touching it, enemies can't, and you can take it back after 1.5
  seconds. Where only a boosted player gets, it stays for 3 seconds. After that,
  or out of the map, it comes back to where you threw it from.
- The heavy pistol takes the pistol's place. One shot to the head kills, and so do
  two to the body up to about 23 meters. It jumps a lot, so wait for it to settle.
- The shotgun fires eight bullets in a fixed pattern, of which only the turn is
  random. It kills with one shot across a small room, about five meters. At ten
  meters it takes two, and across a street it hardly hurts.
- Only defenders have sensors. You throw one like a grenade, and it sticks to
  whatever it hits first. It hears enemies who run within 15 meters, through
  walls and portals too, and sprinting from further away. The team learns which
  sensor it was and how many it heard, never where they are. Walking and ducking
  are silent. It beeps out loud, so attackers know that they were noticed, and
  one bullet or a blast breaks it. A team can have two at once, and a third
  replaces the oldest. It costs 400 points, and in casual rounds every defender
  gets one.
- Blasts destroy every portal they reach, yours too. It doesn't matter whose it
  is. Someone standing in it keeps it open until they step out.
- A portal pair is two grenades that belong together. Throw them whenever you
  like: once both have landed, their violet and green portals are linked. The
  portal gun's blue and orange pair is separate. They stick to the first surface
  where a portal fits, also where the gun can't see, and bounce for 0.4 seconds
  before that. Where nothing fits, the half comes back to your hand.
- The same throw always lands in the same place.
- Vaulting gets you onto everything up to 84 units, about two meters, which
  includes most single crates. You keep your speed but never gain any, you can't
  aim well on the way, and others hear it like running. A short press of the jump
  key is only a jump.
- You can stand on a teammate's head. They duck, you jump on, they get up, and
  from there you can climb almost twice as high as alone. It works only while
  they stay in place: if they walk off or die, you fall. Nobody can stand on a
  third person, and from the side teammates never block each other. Bots hold
  still while you stand on them.
- Places made for this: on Depot, the gap in the wall next to mid doors, the
  tall crate behind A and the long block at B; on Viaduct, from the plaza
  straight onto A's terrace, and the tall crates on both sides of the bridge.
  Whoever is up there is seen from far away, and one blast hits both. In the
  range, a dummy next to the platform lets you try it alone.
- A slide starts with a push and slows down from there, over about ten meters. It
  goes further downhill. Holding it to the very end costs time, because you still
  have to get up. The next push is ready after two seconds on foot. Before that,
  you slide with the speed you have, also when you land ducked.
- Hopping pays off if you strafe in the air and time your jumps: a good run is
  about a sixth faster than sprinting. Hopping straight ahead gains nothing, and
  each landing takes half of the speed above a sprint. A jump pressed up to
  0.05 seconds early still counts.
- A mark stays for six seconds. On an enemy in plain sight, it turns into a
  warning. Your team sees it through walls and on the map, and bots on your team
  believe it. Enemies never get it.
- Smoke fills the space it lands in, up to a fixed volume. It hides you from
  bots exactly where it looks thick. Blasts push it aside for a moment.
- Bots slide, buy portal pairs and take routes through them. One of their plans
  is built around it. They also use the portal gun if they can afford it.
- Your own blast hurts you, and flashes blind everyone.
- In competitive bomb rounds, you can hurt teammates. Bullets stop at them and
  do a third of their damage, blasts do half. Killing one costs 300 points and
  doesn't count as a kill. You get a red warning instead of a hit marker. Bots
  step aside rather than shoot past you. Knives never hurt teammates, whoever
  stands right inside a teammate shoots past them, and it ends with the round.
  Everywhere else, bullets go through teammates without hurting them.

## Known limits

- Bots don't chat, and they only pick up guns they happen to walk over. They
  climb and drop off ledges where it saves a detour, but don't stand on crates
  or boost each other. They use the portal gun only from places they worked out
  before the match, not on the spur of the moment.
- Each portal you can see draws the scene again, which costs about 0.3 to 1.1
  milliseconds per frame at 1440p on a Radeon RX 5700 XT. *Portal picture
  quality* under Settings, Graphics helps on slower machines.

## Online

**Open and join** under Play online runs a server inside the game, for as long as
you play. A dedicated one runs without Godot:

```sh
OFFANGLE_PASSWORD=... cargo run --release -p server -- --mode competitive --team-size 5 --bots normal
```

`--help` lists the options. It listens on UDP port 27128. `--maps cistern,depot`
sets which maps it plays, in this order; without it, all of them. A server
opened from the menu begins with the *First map* you pick there.

Players decide together where to go on:

- **After a match**, everyone has 15 seconds to choose the next map with the
  number keys. The most votes win. If there is a tie, or nobody votes, the map
  that comes first in the server's order after this one is next.
- **During a match**, *Vote* in the menu asks for a restart or another map. The
  others answer with J or N, or in the menu, which also works with a
  controller. It happens three seconds after more
  than half of the people on the server said yes, in the middle of a round, too.
  Alone, you decide at once. Everyone can ask once a minute.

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
- Whoever clicks first wins, whatever their ping. The server works out when each
  player really clicked. If your shot would kill someone with a slower
  connection, it waits until an earlier click of theirs would have arrived: about
  half the difference between your pings, and never more than 50 ms. Two people
  never kill each other with guns or knives.
- Every shot you see yourself fire is heard by everyone, even if you had already
  lost by then. It hurts nobody, and the death screen says how late it was.
- Clicks are only known to the frame, so at 300 fps the order is certain from
  about 3 ms apart, and at 60 fps from about 10 ms. Whoever is more than 50 ms
  further from the server than their opponent can still lose close calls. The
  server has to believe a player's clock within limits, so a modified game could
  claim to have clicked a little earlier.
- Bots fill empty places and take over for people who leave.
- You pick a team after joining. *Change team* in the menu (Esc) switches later,
  before the next round. If the other team has no bot left to replace, you trade
  places with someone who wants to switch, too.
- The server only tells you where an enemy is if you could see or hear them now
  or within a quarter of a second. Smoke doesn't count as cover for this, so a
  modified game could still see through smoke. Defenders only learn where the
  bomb is when they could see it. Right after a new portal opens, enemies behind
  it appear one round trip later.
- Set a password for a server that strangers can reach. It is never sent, only a
  proof of knowing it. Eight wrong ones lock an address out for a minute. The
  rest of the traffic is not encrypted.

## Layout

- `sim/`: the rules of the game in plain Rust, with no engine code. Uses Source
  units and a 128 Hz tick.
  - `movement`, `rifle`, `body`, `portal`, `grenade`: how things behave.
  - `game`: one tick of everything together. `rounds`: the bomb mode.
  - `arena`, `depot`, `viaduct`, `cistern`: the levels. `nav`: finds routes on any level.
  - `bot`: one bot. `tactics`: the plan of a team.
  - `client`: turns mouse and keys at any frame rate into ticks, and makes
    shots appear on the next frame.
  - `crew`: all bots of a game. `past`: where everyone was a moment ago.
    `awareness`: what a player could see or hear. `loose`: dropped guns. `bomb`: the
    bomb on its way to someone.
    `duel`: who wins when two people shoot at once.
- `net/`: the server, a player's connection to it, and what they send. Contains
  no sockets except in `socket`, so tests can simulate bad connections.
  `clock` works out when a player clicked, and `ballot` counts votes.
- `server/`: the dedicated server program.
- `bridge/`: connects `sim` to Godot.
- `game/`: the Godot project.
  - `sounds/`: made by `tools/make_sounds.py`, which needs Python with numpy.
    Guns, steps and hits start from public domain recordings in
    `tools/recordings/`, and the rest is calculated. `sound.gd` plays them and
    decides how they reach you.
  - `style/`: the look of everything. `scenery` builds the city, the signs and
    the shops, `world.gdshader` paints walls and ground, `style` makes skins
    and grenades, and `gun_models.gd` the guns, all in code.
  - `style/people/`: the characters. `tools/make_people.py` sculpts them in
    Blender 5: `blender -b --factory-startup -P game/tools/make_people.py --
    game/style/people`. `people.gd` gives them their colors.
  - `scaled_layer.gd`: colors, fonts and building blocks that the menu and the
    display share. `menu`, `hud`, `chat`, `score_bar`, `scoreboard`, `shop`,
    `vote` and `radar` use them.
  - `pad.gd`: controllers. Their buttons become the same actions as keys.
  - `icons/`: the weapon pictures, drawn from the real models. After changing a
    gun, run `godot --path game -s tools/make_icons.gd`.
  - `icon.png`, `logo.png`, `start.png`: the logo, drawn by `tools/make_logo.py`,
    which needs Python with Pillow and also makes the icons for Windows and Mac.
- `docs/`: `PLAY.md` is the guide for players, and `images/` has all pictures.

## Test

```sh
cargo test
godot --path game -s tools/smoke_test.gd -- --no-save   # opens a window for a few minutes
```

Add part names such as `portals` or `rounds` after `--no-save` to run only
those. `join` needs a running server: `join address=127.0.0.1`. Keep the window in
front and leave the mouse alone, or some checks fail.

Godot 4.8 occasionally hangs while exiting on Wayland, even with an empty
project. The game then ends itself after four seconds, with exit code 142.

## Release

Set `config/version` in `game/project.godot` and `version` in `Cargo.toml`, say
what is new in `release/NOTES.md`, commit, then tag it:

```sh
git tag v0.4.0 && git push origin v0.4.0
```

`.github/workflows/build.yml` tests and packs the game, and starts each package
once before publishing it. If the menus or the display changed, take new pictures
for `docs/images/`, too. Versions below 1.0 are marked as pre-releases.

The Mac version is built on Linux in a container, `release/mac/Dockerfile`, which
is only made for releases. It follows once GitHub has a Mac free to start it on.
To build the library yourself:

```sh
mkdir -p out && docker build -t offangle-mac release/mac
docker run --rm -v "$PWD:/game:ro" -v "$PWD/out:/out" offangle-mac
```

## License

[PolyForm Noncommercial 1.0.0](LICENSE.md): you may play, change and share
Offangle, but not make money with it. The Rust packages and Godot have their own
licenses, which come with every download.
