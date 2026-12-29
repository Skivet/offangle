Early test version. Everyone, including the server, needs this same version: 0.4.5 can't join 0.4.6 servers.

## What's fixed

- **Bots no longer forget the bomb over a duel.** Two bots that kept missing each other from far away could stand there for the rest of the round.
- **Joining a running match or changing teams** no longer shows old kills, points you didn't earn, a red flash or portal sounds.
- **The video settings fit on the screen.** They are on two pages now.
- **Resetting all settings** keeps your name and the server's address and password.
- **Falling through a floor and ceiling portal for a long time** no longer throws you out of the map. There is a top speed now, far above anything else in the game.
- **Nobody gets stuck at the foot of a steep ramp** any more. In rare cases you ended up slightly inside it.
- **Joining a server by a name with several addresses**, such as `localhost`, works.
- **The menu stays in charge** if it opens while you type in the chat.
- **The first knife hit in a new match** always shows its hit marker.

## Install

**Linux:** unpack `Offangle-linux.tar.gz` and run `Offangle.x86_64`.

**Windows:** unpack `Offangle-windows.zip` and run `Offangle.exe`. Windows warns about an unknown publisher, because the game isn't signed: choose *More info*, then *Run anyway*.

**Mac:** this one can appear a few hours after the others. Unpack `Offangle-macos.zip` and move Offangle to Applications. macOS blocks it the first time, because the game isn't signed: try to open it once, then go to *System Settings → Privacy & Security* and choose *Open Anyway*.

To join a server: *Play online*, then paste an invite, or enter an address and password.

`offangle-server-linux` is the dedicated server, which players don't need.
