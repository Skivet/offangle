# How to play Offangle

Offangle is a team shooter with bomb rounds, smokes and portals, for Windows, Mac
and Linux. It is an early test version, so expect rough edges.

1. [Install the game](#1-install-the-game)
2. [Start playing](#2-start-playing)
3. [How a round works](#3-how-a-round-works)
4. [The keys you need](#4-the-keys-you-need)
5. [Good to know](#5-good-to-know)
6. [If something doesn't work](#if-something-doesnt-work)

## 1. Install the game

Open the [releases page](https://github.com/Skivet/offangle/releases) and look
under *Assets* of the newest version. Everyone who plays together needs the same
version.

![The download list on GitHub, with the files for Linux, Mac and Windows marked](images/download.jpg)

You don't need the other files.

### Windows

1. Download `Offangle-windows.zip`.
2. Open your *Downloads* folder, right-click the file and choose *Extract All*,
   then *Extract*.
3. Open the new `Offangle` folder and double-click `Offangle.exe`.
4. Windows may show a blue window saying it protected your PC. That's because the
   game isn't signed yet. Click *More info*, then *Run anyway*. You only do this
   once.

Keep all the files in the folder together, or the game won't start.

### Mac

1. Download `Offangle-macos.zip` and double-click it to unpack it.
2. Drag *Offangle* into your *Applications* folder.
3. Open it once. macOS blocks it, because the game isn't signed yet. Close the
   message.
4. Go to *System Settings → Privacy & Security*, scroll down and click *Open
   Anyway*. You only do this once.

### Linux

1. Download `Offangle-linux.tar.gz` and unpack it.
2. Open the new `Offangle` folder and run `Offangle.x86_64`.

Or in a terminal, from your downloads folder:

```sh
tar xzf Offangle-linux.tar.gz
./Offangle/Offangle.x86_64
```

### Updates

When there is a newer version, the game's menu shows a *Get version …* button that
opens the download page. Install it the same way as the first time.

## 2. Start playing

Choose *Play online* to join friends. To play against bots instead, choose *Bomb
rounds* or *Deathmatch*, and try *Range* to practice first.

![The start menu, with Play online marked](images/start.jpg)

### Join with an invite

An **invite** is one line of text from whoever runs the server. It holds the
server's address and password, so keep it private.

1. Copy the whole invite.
2. Start Offangle, choose *Play online* and enter your name.
3. Click *Paste invite and join*.

![The Play online page: 1 is your name, 2 is the button to paste the invite](images/join.jpg)

Then pick a team. Bots fill the empty places, and the teams switch between
attacking and defending at half-time.

![Picking a team: attackers on the left, defenders on the right](images/team.jpg)

The game remembers the server, so next time you only click *Join*.

### No invite?

You can open your own server on the same *Play online* page, under *Or open a
server on this computer*. Friends on your home network can join at the address
shown there. For friends elsewhere, your router has to forward UDP port 27128 to
your computer. The [README](../README.md#online) explains how to run a dedicated
server.

## 3. How a round works

Bomb rounds are the main mode, usually five against five. The first team to win 7
rounds wins the match, unless the server is set up differently. There are no ties:
at 6 to 6, one last round decides. The sides switch after round 6. The bars below
the score show how many wins each team still needs.

- **Attackers** carry a bomb to site A or B, plant it and guard it for 35 seconds.
- **Defenders** stop them, or defuse the bomb once it's planted.
- Either team also wins by taking out the other one. If the bomb is planted,
  defenders still have to defuse it.

When guns cost points, you can also hurt your teammates, so watch where you shoot.

### Buying

Each round starts with a few seconds to buy guns and grenades. Press **B** to open
the shop, then the number of what you want. Press it again to return it.

![The shop: what you can afford is bright, and the rest shows how many points you're short](images/shop.jpg)

You earn points by winning rounds, getting kills, planting and defusing. If you
survive, you keep your things. Some servers let you pick guns for free instead.

### What's on the screen

![A round in progress, with five numbered parts of the screen](images/screen.jpg)

1. Time left, both scores and who's still alive. Your team is blue.
2. The map, with bomb sites A and B, your team and the enemies it sees. Green
   areas lie below the street.
3. Your health.
4. What you carry, and the key for each.
5. Bullets left.

### The maps

There are three: *Depot*, *Viaduct*, with a bridge between the sites, and
*Cistern*, where B is at the bottom of a drained pool and an underground hall
leads to both sites. To get to know them against bots, choose one under *Bomb
rounds → Map*.

After a match on a server, everyone votes for the next map: press its number. To
start a match again or go to another map right away, press Esc and choose *Vote*.
The others are asked, and more than half of the people have to agree.

![Site B on Cistern, with the way into the underground hall at the back](images/cistern.jpg)

## 4. The keys you need

| Key | What it does |
|---|---|
| W A S D, Space | Move, jump |
| Hold Space at a ledge | Climb over it |
| Shift | Sprint |
| Ctrl | Duck, or slide while sprinting |
| C | Walk silently |
| Left click, right click | Shoot, aim down the sights |
| R | Reload |
| 1 to 4 | Main gun, pistol, knife, portal gun |
| 5 to 9 | Smoke, flash, blast, portal pair, sensor |
| 0 | The bomb, if you carry it: hold the left button to aim, let go to throw. Right button: a short throw |
| B | Shop |
| E | Plant, defuse or pick up a gun |
| G | Throw your gun to a teammate; hold it to throw the bomb at once |
| Middle click | Mark a spot for your team |
| U, Y | Chat with your team, with everyone |
| J, N | Vote yes or no, when someone on the server asks |
| Tab | Scoreboard |

You pick up guns by walking over them. If you'd rather not, turn that off under
*Settings → Game*. Guns on the ground move when you shoot them, and blasts throw
them several meters.

You can change every key under *Settings*. Controllers work too, but there's no
aim assist yet. The [README](../README.md#play) has the full list.

## 5. Good to know

- **Tap, don't spray.** Single shots and short bursts hit best.
- **Portals:** the portal gun places a blue and an orange end. You can walk, shoot
  and throw grenades through them, and so can your enemies.
- **Portal pair:** a cheaper way to get a portal. You throw two grenades, and you
  can throw them at different times.
- **Wooden crates don't stop bullets.** Steel and concrete do.
- **Boosting:** stand on a teammate's head to reach higher spots.
- **Smoke** blocks everyone's view. A blast tears a hole in it for a moment.
- **Sensors** are only for defenders. They beep when enemies run past and show
  your team where. As an attacker, walk silently or shoot them.

![A sensor on the ground, reporting that it hears one person](images/sensor.jpg)

## If something doesn't work

| What you see | What to do |
|---|---|
| *The server runs another version of the game* | Download the newest version from the releases page |
| *There is no invite to paste* | Copy the whole line again, then try once more |
| *Wrong password* | Ask for a new invite |
| *Can't find the server* | Check your internet connection, then ask whether the server is running |
| *The server is full* | Wait until someone leaves |

If the game runs slowly, lower *Quality* under *Settings → Graphics* first, then
*Resolution*.

![The graphics settings, with Quality at the top](images/settings.jpg)

For anything else, tell whoever shared the game with you what you did and what you
saw. A screenshot helps a lot.
