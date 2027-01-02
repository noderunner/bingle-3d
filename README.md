# Bingle 3D

A native 3D client for [Bingle](https://github.com/noderunner/bingle), the server for playing
abstract strategy games, built with [Bevy](https://bevyengine.org/) in Rust for Linux and Windows.

Bingle already has a browser UI. This client plays the same games through the same public
REST/WebSocket API, and draws them as a table in 3D. It has no rules of its own: the server
says what the position is, what the legal moves are and who is to move, and the client decides
only how that looks ([ADR 0124](https://github.com/noderunner/bingle/blob/main/docs/decisions/0124-the-server-says-what-things-are-clients-decide-how-they-look.md)).

> **Status: stage 4 of the [plan](docs/plan.md).** The app connects to a Bingle server, lists its
> open games and the games it can play, and shows any game being played, live, on a table in 3D:
> two of the server's bots, or a game in progress. A game can be played against the server's bots;
> resigning, joining a game by its room and playing a person come next.

> **AI-generated code.** As with Bingle, most of this project is expected to be written by an AI
> assistant (Claude, by Anthropic) working with the project's author, who directs the design and
> tests the result. Review it as you would any code you did not write yourself.

## How it fits together

```
 bingle-3d (this repo)                       bingle (Go server)
 ┌──────────────────────────────┐            ┌──────────────────────────────┐
 │ Bevy app                     │  HTTPS     │ /api       REST: game defs,  │
 │  ├─ scene: board, pieces,    │◄──────────►│            games, selections,│
 │  │   camera, picking         │            │            moves             │
 │  ├─ net: HTTP + WebSocket    │  WSS       │ /ws/{code} live move and     │
 │  │   on its own thread       │◄───────────│            state events      │
 │  └─ appearance: defaults,    │            │                              │
 │      optional per-game files │            │ rules engine, bots, SQLite   │
 └──────────────────────────────┘            └──────────────────────────────┘
```

- **The server is the authority.** The client never decides whether a move is legal: it asks
  for the legal selections and narrows them as the player clicks, as the web page does.
- **Any game can be drawn from its meaning alone**: board positions and adjacency from the game
  definition, a palette by seat, a shape by piece type. A game may later get a hand-made
  appearance in this client, but never needs one.
- **No game is named in shared code.** Game-specific appearance lives in per-game files, so
  games kept out of public repositories (Bingle's private overlay) can bring their own, and a
  server can offer a game's look for the client to fetch.

## Downloads

Builds for Windows, Linux and the Steam Frame are on the
[releases page](https://github.com/noderunner/bingle-3d/releases): unpack one and run the
program inside, no compiling needed. All have VR in them: they start in the headset when SteamVR
is running, and in a window otherwise.

- **Windows**: run `bingle-3d.exe` (the program is unsigned, so Windows may warn: *More info*,
  *Run anyway*).
- **Linux** (x86-64, glibc 2.35 or newer): run `./bingle-3d`. The OpenXR loader is in `lib/`
  beside it.
- **Steam Frame**, on the headset itself with no PC: see [below](#on-the-steam-frame).

A Bingle server may offer these builds itself, from the menu on its logo, with a **setup file**
that names the server and who you are there. Put `bingle-3d-setup.toml` beside the program (in
the unpacked folder) and start it: the client connects to that server as you, with nothing to
type. See [below](#a-servers-setup-file).

## Building

You need [rustup](https://rustup.rs/); `rust-toolchain.toml` picks the compiler (Rust 1.100), and
rustup fetches it on the first build. The first build compiles Bevy and takes several minutes;
later ones take seconds.

```sh
cargo run                                   # a window with the scene
cargo run -- --frames 120 --screenshot a.png  # render 120 frames, save a PNG, quit
cargo test                                  # unit tests, no window needed
cargo clippy --all-targets -- -D warnings   # as CI runs it
```

Right-drag (or the arrow keys) orbits the camera, middle-drag or Shift with right-drag (or W, A,
S, D) pans it across the table, and the wheel zooms (or scrolls the panel, over it). On a game
played on a map, Ctrl with the wheel zooms the map itself within the board, about the place under the
pointer, and Ctrl with a middle-drag moves it; the camera stays where it is. Mist along the board's edge
says that the map goes on there. A double-click on an area of
a map brings the camera to it, and with Ctrl zooms the map into it instead; the same again goes back. An area
that hangs over the board as a globe is turned by dragging it, on it or from just beside it, and clicked as any
other. In a battle where you
say which of your units takes each hit, click the unit, or drag the glowing die onto it (in a headset, pick the die up
and put it down there). Where a game's look has them, a flag with both sides' emblems stands where a battle is
fought until it is over, and a marker on the board's rim lies beside whoever plays first and points to who is
next. C (or
*Coordinates* in the escape menu's *Game Options*) shows the board's coordinates, engraved along
its edges. F5 connects again. G flies a free camera anywhere about the place (W, A, S, D, Q and E
move it, Shift faster, right-drag looks), and G or Esc goes back to the table. Every key and
gesture is listed in the escape menu, *Settings*, *Key Bindings*.

As a piece awakens on such a map, the room's lights go down and take its player's color, the camera
comes back to the middle of the table and the map is zoomed into the area, which is brought to the middle
though it lies at the map's edge (past that there is only a dark mist); once it has awakened, all of it is
as you had it. *Atmospheric Awakening* in *Game Options* turns that off, and it awakens on the whole map.

The client starts on a login screen: the server's address, with a light beside it once it has
been checked (when you leave the field, or press Enter): green when the client can use the
server, yellow when a Bingle answered but its version and the client's do not go together (one
of them needs updating), red when nothing usable answered. Then *Log in* with a username and
password, or *Continue as guest*, with a guest key you were given before (optional: left empty,
the one kept for that server is used, or the server gives a new one). *Auto-login* skips this
screen at the next start, with the session or guest key kept (never a password); *Logout* in the
escape menu (Esc) comes back to it and turns auto-login off.

Once connected, the main screen is laid out as Bingle's web page: tabs (*Games* and *Global Chat*
work; *Puzzles*, *Ratings* and *Tournaments* are shown greyed), and in *Games* a choice
of *New* (a card for each game, with a picture of the game in play that the client draws from
the server's sample position, marks such as *Beta* or *Prototype*, and how many play it; click
one to set it up) or *Active* (the games being played or waiting for
players). Esc opens a menu, on the main screen or in a game: *Resume*, *Main Menu* (back to the
main screen from a game; the game goes on), *Settings*, *Game Options* (where the table stands,
the board's wood, whether the camera follows what the other seats play, *Atmospheric Awakening*,
the coordinates and the legal moves lit, where the game has a use for them, and, where its look has them,
another layout of the map and an area of it as a globe over the board), *Profile* (who you are
playing as, and your friends), *Resign* (in a game you play, asked once more), *Logout* and *Quit* (to the
desktop). In a game it is headed by the game's name and its room code, which *Copy* puts on the
clipboard. Esc goes back a page at a time.

*Play a bot* on a game in the list starts a game in which you have the first seat and the server's
strongest bot the others. When it is your move, a see-through stone follows the pointer where a
click would be taken (L, or *Legal moves* in *Game Options*, also lights every such place): click one, and the
stone is shown there; click it again, press Enter or choose *Play* to play it, or right-click
or press Backspace (or *Back*) to take it back, one click at a time. A piece that moves is
picked up with a click and hovers over its space, the places it may go lit; a click on one
carries it there and sets it down (in Amazons a see-through arrow then shows where a click
shoots). In a game where each turn is one stone placed (Go, Hex and the like), a stone waits
over your bowl, and a click carries it where you play. Whatever you take up waits over where
it came from, and the pointer stays as it is. Picking up,
setting down and playing each make a sound, in every game, and a crowd cheers when
you win and groans when you lose (none with `--no-audio-devices`); so do a piece taken off the
board, each of a battle's dice as it lands, and a piece rising out of a portal, softly, and a
game's look may give any of them a sound of its own, and one to a piece that goes from place to place, whoever
moves it, and to one that is captured and kept. A choice that is not a cell, such as
swapping sides in Hex, is a button on the panel. The client only offers what the server lists as legal, and sends
the move by its notation. *Watch* on a game of your own in the list (one you left) takes your seat
again.

*New game…* on a game in the list sets one up: your seat, who plays each of the others (a person,
who joins later, or one of the server's bots), and the time (no clock, a game clock such as
5 min + 3 s, or a time for each move). A game with factions, maps or expansions to choose has them
here too, as on its web page, with its ready-made setups and those you saved. *All bots, to watch*
puts a bot in every seat, and you watch. While a game waits for people the panel shows the room code
(and the game's web address) to send them. In a timed game each seat's time is shown beside it and
counts down. *Join* on a game in the list
that is waiting for players takes a free seat in it. Your name is `name` in `config.toml`
("Player" by default); if somebody at the table already has it, you join as "Player 2". *Resign*
(on the game's panel, or in the escape menu) gives up a game you are playing, after asking once
more.

The games being played are read again every few seconds while the list is open. *Only with a free
seat* narrows it to games you could join, and *Find games* on a game to that game in every size.

*Watch two bots* on a game in the list starts a game between two of the server's bots and shows
it as they play; *Watch* on an open game shows that game. From the command line:

```sh
cargo run -- --watch-bots hex-11           # a new bot game of Hex (11×11), by its id
cargo run -- --watch 7ZKMXP                # the game in this room
cargo run -- --play-bot hex-7              # a new game of Hex (7×7) against the server's bot
cargo run -- --host hex-7                  # a new game of Hex (7×7), waiting for a person
cargo run -- --join 7ZKMXP                 # a free seat in this room's game (or watch it)
cargo run -- --new-game hex-7              # the form that sets up a new game of Hex (7×7)
cargo run -- --sign-in                     # the login screen, even with auto-login on
cargo run -- --menu keys                   # the menu open at a page: menu, settings, graphics,
                                           # keys, controller, options, profile or friends
cargo run -- --friends                     # the menu open at Profile, Friends (signed in)
cargo run -- --talk ana                    # the conversation with the friend @ana
```

In a game you play, *Join the voice chat* on the game's panel talks with the others at the table,
in the client or on Bingle's web page: each has a volume, and there are *Mute*, *Deafen*, push to
talk (hold V), the microphone and speaker to use (*Devices*), and *Leave*. `--voice` joins at
start.

*Chat* on the game's panel, or T, opens the game's chat on the right, for players and for those
who watch: what was said before, what is said now, and a line to write (Enter sends; Esc or a
click on the table gives the keys back to the game). Closed, the button counts the messages not
read. It shares its place with the moves: opening one closes the other. `--chat` opens it
with the game. Letters the client's font lacks (emoji, Arabic, Chinese) are empty boxes, and there
is no chat in a headset yet.

*Write* beside a friend on the friends page opens what you have said to each other, and a line to
write. A friend who is away finds it later. What you have not read is counted, as the web page
does: reading it in one clears it in the other. The latest 200 messages are shown.

*Test Room* on the main screen is a table with no game being played, for the games the server can lay
by hand (Bingle 1.52's API or later; without it there is no such tab). Choose a game, its map and who is in
it, then:

- **Pieces**: choose one and click the board to put it there; *Choose and move* drags a piece to another
  place; *Take off* takes away what is clicked. *Undo* and *Redo* go back and on.
- **Values**: whose turn it is, and what each seat has.
- **Battles**: those that could be fought where the pieces stand, played out as in a game, as often as you like.
- **Animations**: what the piece chosen can be seen doing, one at a time.
- **Saved**: keep the position under a name, open one kept, or play from it, against bots or with every seat
  yours. Each is a file in the folder `positions` beside `config.toml`, to copy or send. A position left without
  saving it can be gone back to from *Test Room* until the client is closed.

```sh
cargo run -- --test-room hex-11            # a test room for this game, as it starts
cargo run -- --test-room ford.json         # and one at a position that was saved
```

*History* on the game's panel, or H, lists the game's moves on the right, in place of the chat. A
move chosen is shown on the table as the position after it, which the panel says is *not the game
now*; *Earlier*, *Later* and *Now* (Page Up, Page Down, End; Esc also returns) go through them.
The game goes on meanwhile, nothing can be played, and a move you were building is there again
when you return. A game that tells its story has the chosen move's under the list. In a headset
there are only the steps. `--at-ply 12` opens a game there.

In a game whose look has a status board (the seats and what each has, on the right), a click on a
seat opens its card: where the game has a book of reference ([docs/codex.md](docs/codex.md)), all
there is to know of that seat's faction, its pieces, books and tasks as they stand now. A
click on any of them opens its page beside the card, with its rules, what it goes together with
and, folded under them, what the rulebook has settled about it. Esc closes the page, then the
card. `--card 2` opens the second seat's at the start, `--card 2,rulings` at a page of it. The
button on the left side of that panel, or M, hides the whole of it at the window's edge and shows it
again, as T, H and a seat's card do. It stays as you leave it (`panel_collapsed` in `config.toml`).

*Global Chat* is the one chat everybody on the server shares, as on the web page's home: what was
said before, what is said now, and a line to write (Enter sends). The tab counts the lines said
while another tab (or a game) was open, and since the client was last open (kept per server in
`config.toml`; the first time on a server counts nothing). An account writes under its handle; a
guest only where the server lets guests; where one may not, the tab says why instead of showing a
field. `--global-chat` opens the tab. It is plain text, as the game's chat is, and there is no
emoji picker, translation or headset panel yet.

Signed in, *Call* beside a friend who is online rings them, in the client or on Bingle's web page;
the call shows in a small notice at the top right of the window (and at the top of the friends
page), with *Answer* and *Decline* when somebody rings you, and *Mute* and *Hang up* while you
talk. It uses your default microphone and speaker. What
your microphone picks up of the speaker is taken out (echo cancellation, as a browser does, with
the background noise lowered and the level evened out), so speakers work; it takes a few seconds
to settle at the start of a call. `--voice-check` tries them: for ten seconds you
hear yourself, through a voice connection on your own machine, with no server and no window. It
lists the devices it can see.

Players connect directly where their networks allow it. Where one does not (a strict NAT, some
mobile and office networks), the call goes through the server's TURN relay, when the server has
one (Bingle's `BINGLE_RTC_TURN_URLS`; relays reached over UDP for now). `--relay-only` sends
every call through the relay, as a browser's `iceTransportPolicy: "relay"`: to try it, or to keep
your address from the others in the call.

```sh
cargo run -- --host hex-7 --voice          # host a game, and join its voice chat once seated
cargo run -- --call ana                    # ring the friend @ana once she can be rung (or answer her)
cargo run -- --voice-check                 # hear your microphone through your speaker
cargo run -- --host hex-7 --voice --relay-only   # the same call, only through the relay
```

Any game is drawn from what the server says about it: a hex board's cells as hexagons, a grid's
as squares, cut into one slab of wood on a felt table, lit by a real room's light; pieces as
stones in their seat's color, and the edges a seat must connect (its `goals`) with the board's
rim stained and the cells along them shaded in its color. *Game Options* in the escape menu
chooses the board's wood: teak, walnut or cherry.
A game may have a look of its own (`assets/appearance/`): Hex is played with slate and
clamshell stones, and Go, Gomoku, Pente and Meridians with the same stones on the points where
the board's lines cross, each player's in a wooden bowl beside the board. Tak has its blocks,
walls and capstones, stacked as they are played, and what each player has left stands beside
the board at their right hand: click it to take a stone (the wheel turns it from flat to
standing), then click where it goes. A stack clicked is picked up whole; the wheel puts its
stones back down one at a time, and each click then drops one where it goes. Fendo has pale
and orange pawns, the ones each player has left in stock standing beside the board, and dark
wooden fences on the squares' sides: click a pawn in stock to add one, or move a piece; the
pointer then becomes a fence, which shows where it would go as it comes near a side of the
piece's square (the wheel goes round them too), and a click puts it there. To build without
moving, click the piece, then the bowl of fences both players share.
Draughts wooden checkers; Breakthrough,
Brandubh and Fist turned chessmen; and Amazons its queens on a chessboard of pale and dark
wood with a dark border, and red checkers for arrows. Blooms' stones are polished minerals (red
jasper and tiger's eye for Warm, lapis lazuli and slate for Cool), each color in a small wooden
bowl beside the board: click a bowl to take a stone, then click where it goes. What each player
captures is carried to a small wooden tray in front of them, with a square for every capture the win
needs. The client needs a Bingle whose API is 1.47 or newer. Games a server builds from its private
overlay (commercial games, marked `private`) are shown only when the client has their look: one the
server offers, or one in the private folder.

Where the table stands is yours to choose, and nobody else's business: the server knows nothing
of it, and each player at a table may be sitting somewhere else. *Place*, in the escape menu's
*Game Options*, chooses between the plain *Table*, the *Garden*: a platform of tatami half
out over a pond of carp and lilies, beside raked gravel and rocks, a maple in autumn, a pine and
bamboo close round it and clouds adrift beyond the fence, with a cushion for each seat of the game, and the
*Sanctum*: a vaulted stone room at night, the board under a ring of candles, mist on the floor,
moonlight through a high window, and across the table a great hearth whose fire burns green.
The choice is kept (`environment` in `config.toml`);
`--environment garden` chooses for one run. Until you choose, a game's look may suggest a place,
where that game is shown.

A place sounds like itself, quietly, under the game: the garden's still air with a bird now and
then and its thread of water, the sanctum's hearth and the wind in its vault; the plain table is
silent. Each is a loop cut from CC0 recordings, crossfaded as the place changes. *Settings,
Ambience* goes round *Quiet* (the default), *On* and *Off* (`ambience` in `config.toml`: `off`,
`quiet` or `on`).

While a game is opened, a picture stands over the window, with a line that fills. Behind it all the game is
drawn with is read, and what may be shown later in it is drawn once, so that nothing is missing or halts
when it is first seen. The first game of a run takes from two seconds to about ten, for one of a hundred figures;
the same again far less. `--loading-screen` keeps the picture there, to look at it.

A place may have music too: the sanctum's is slow and dark, a choir, low strings, a piano and a far
bell in a stone vault, four minutes that run on into their own start. *Settings, Music* turns it on
or off (`music`), and the slider under it says how loud it is (`music_volume`, 0 to 100; 50 until you
move it).

```sh
cargo run -- --environment garden --play-bot go-9x9
cargo run -- --environment garden --view 60,15,2 --frames 200 --screenshot garden.png
```

`--view YAW,PITCH,RADIUS` puts the camera somewhere for a picture: degrees round the table (0 is
your side), degrees above it, and metres from its middle. Two more numbers, `,X,Z`, aim it at a
place on the table instead: metres to the right of the middle, and towards you; a sixth, `,H`,
how high over the table.

The positions a click would be taken on glow: a line of light traced round each, with short
streaks rising from it. `--legal-moves` starts with every such position lit, and `--no-bloom`
without the camera's bloom, as a headset sees the table. `--no-dof` starts without depth of
field, so a picture taken close is sharp all over. Neither changes what `config.toml` keeps.

The client starts fullscreen, at the resolution the desktop is in. Esc, *Settings* turns
fullscreen off and chooses a resolution (in fullscreen, one the monitor offers; in a window, the
window's size), kept in `config.toml` (`fullscreen`, `resolution = "1920x1080"`). `--windowed`
or `--fullscreen` chooses for one run; a run with `--frames` or `--screenshot` is a 1280×720
window unless `--fullscreen` says.

*Settings, Graphics* (not in a headset) steps each effect through its values, at once: ambient
occlusion (Off, Low, High), anti-aliasing (Off, FXAA, SMAA, TAA, MSAA 4×: with MSAA there is no
ambient occlusion), depth of field, bloom, the sun's shadows (Off, Low, Medium, High) and its
contact shadows, and the frame limit. `config.toml` keeps them (`ambient_occlusion`,
`anti_aliasing`, `depth_of_field`, `bloom`, `shadows`, `contact_shadows`, `max_fps`); a run with
`--frames` or `--screenshot` uses the defaults whatever it says.

A timed game of two seats with a game clock has a chess clock beside the board, at the first
seat's right hand: a wooden case with an analog face at each seat's end, counting down to twelve,
and an amber lamp lit under the face whose time runs. *Settings, Chess clock* leaves it out
(`chess_clock = false` in `config.toml`). The panel's times stay.

Moves that arrive together (bots answering at once) are shown one at a time, as on Bingle's page
(its ADR 0178). *Settings, Move pace* goes round *Normal* (the default: 0.8 s between moves, 0.3 s
between the steps of one), *Slow*, *At once* and *Fast* (`move_pace` in `config.toml`: `off`,
`fast`, `normal` or `slow`). Your own move is shown at once, a catch-up lasts at most 5 s (3 s in a
timed game), the clocks keep the server's time, and a click or a key shows the rest.

The window draws at most 60 frames a second, which a board game does not need more than, so the
GPU and its fans can rest. `max_fps` in `config.toml` changes it (0 draws at the monitor's pace),
and `--max-fps N` for one run. On a 144 Hz monitor, 72 keeps in step with it.

`--frame-times` logs, every second, how long a frame takes (`frame_wall_time`) and how long each pass
of its drawing took on the processor and on the graphics card: the first thing to look at when the
client is slow.

`--telemetry FILE` writes every frame down, to find the slow ones and why they were: a JSON object a line,
each with its `kind`. Times are in milliseconds, but for `at`, in seconds since the client started.

- `head`: the client's version, the system, the graphics card and its driver, the picture's size, the graphics
  settings and `--vr-trade`. A `settings` line follows whenever one of them is changed.
- `frame`, for each: what it `took`, from its start to the next one's; what it `had` (what `max_fps` gives, or the
  headset's display) and whether it was `over` that, by more than a tenth; the `game`'s own work in it, before
  the wait for the next; and how long each of its `passes` took on the processor (`cpu`) and on the graphics card
  (`gpu`). In a headset also how many of the display's pictures were `missed` because of it. `loading` says that a
  loading screen stood over it. Passes run at once, and the graphics card works on a frame while the game is at
  the next, so they do not add up to what the frame took.
- `second`, once a second: the program's `memory` in MiB, its use of the processor in percent of one core
  (`program`), and how busy each of the `cores` is.
- `summary`, the last: the `median` frame, what the slowest hundredth took or more (`slowest_1_percent`), how many
  were `over`, the median of each pass, and the worst `spikes` (from half as long again as the median on), each
  with what took `longer` in it than usual. Nothing there says that the frame waited for something not measured,
  such as the system. What a loading screen covered is only counted.

An existing file of that name is written over. Nothing is sent anywhere, and no player, server, room or game is
named in the file, so it can be attached to an issue. To read one with `jq`:

```sh
bingle-3d --telemetry slow.jsonl
jq 'select(.kind == "summary")' slow.jsonl
jq -c 'select(.kind == "frame" and .over)' slow.jsonl
```

What neither says (one call to the graphics card, one shader, when each system ran) is for other tools:
[RenderDoc](https://renderdoc.org) takes a frame of the running client apart, and
[Tracy](https://github.com/wolfpld/tracy) shows a timeline of every system, from a build with
`--features bevy/trace_tracy`.

In a headset that limit is off: the VR runtime paces the frames to the headset's display, not the
PC's monitor, even when the picture is streamed to it. `vr_refresh_rate` in `config.toml` (or
`--vr-refresh 90` for a run) asks the headset for one of its own rates (72, 90, 120…, the nearest
it offers), where the runtime lets an application choose (OpenXR's `XR_FB_display_refresh_rate`);
otherwise the log says so, and the rate is set in the runtime's own settings (SteamVR's).

While the table is in a headset the window shows what you see, for others to watch or to record: the picture
of your left eye, cut to the window's shape, at whatever size you make the window. It is a copy, so nothing
is drawn again for it. `vr_mirror = false` in `config.toml` turns it off, and the window then only says that
the table is in the headset. `--vr-window` for a run (or `vr_window = true`) has the window draw the table
from a camera of its own instead, which is still while your head moves and is turned with the mouse; that takes
much more from the headset's frames. `--vr-mirror` shows what you see for a run, whatever `config.toml` says.

Where the frames still do not keep up, `vr_trade` in `config.toml` (or `--vr-trade LIST` for a run) gives
up some of the picture: `figures=8000,cascades=2,shadowedge=hard` can hardly be seen from a seat;
`lamps=4` and `msaa=2` can. What each saves is in
[docs/vr-performance.md](docs/vr-performance.md).

`--showcase` lays every piece's model on the table, with the dice and a few playing cards of the
usual deck, and nothing else: to look at them. `--card-face FILE` and `--card-back FILE` try a picture (a JPEG or
a PNG, 5 to 7) on the cards' sides. In front of them the tallest piece passes from one portal to
another on a plank, over and over (the passage between Alice chess's boards). In a run `--frames`
limits, time goes on by a thirtieth of a second a frame, so a frame shows the same moment on any
machine: the first passage starts at frame 60 and takes about 55 frames.

```sh
cargo run -- --showcase --view 15,38,0.5
cargo run -- --showcase --view 0,40,0.22,0,0.24 --frames 80 --screenshot sinking.png
```

`--models NAME[,NAME...]` shows those models and nothing else: side by side, on black, in the plain
table's light (or `--environment`'s), each as its look draws it, the camera framing them from in
front. A name is a piece's in a look (`knight`) or a model's file (`models/chess/knight.glb`,
`knight.glb`); `NAME@SEAT` is that piece as one seat of its look has it, and with no seat it is
the first seat's. A model no look draws is shown in grey, and a name nothing answers to stops the
run with the names there are. `--view` turns the camera: its distance may be far less than at a
table (0 keeps the one that frames them), and its `X,Z,H` are measured from the models' middle.
With `--private-dir`, a private look's pieces are shown the same way.

```sh
cargo run -- --models knight
cargo run -- --models king@white,knight@black,pawn --no-dof --frames 120 --screenshot row.png
cargo run -- --models knight@black --no-dof --view 180,8,0.05,0,0,0.01 --frames 120 --screenshot head.png
```

`--test-hand N` lays a made-up card game of three seats on the table, with you holding N cards of
the usual deck, without a server: to look at the hand along the bottom of the window. Give the run a
`--server` nobody listens on, since a card clicked is sent there.

```sh
cargo run -- --test-hand 13 --server http://127.0.0.1:9 --frames 120 --screenshot hand.png
```

With `--test-deal` the same game is at its start instead: the table bare until frame 60, then the
deck shuffled and N cards (up to 17) dealt to each seat. In a run `--frames` limits, time goes on
by a thirtieth of a second a frame, so a frame shows the same moment on any machine: the shuffle
from frame 60 to 90, the deal after it.

```sh
cargo run -- --test-hand 13 --test-deal --server http://127.0.0.1:9 --frames 75 --screenshot riffle.png
```

**With a controller**: an Xbox one, a Steam Controller, or any other gamepad the system shows
plays everything the mouse does. As it comes:

| | |
|---|---|
| D-pad | chooses the next thing that way: a button, a place on the board, a piece; a ring marks it, or light running round the border of a map's area |
| Left stick | slides the camera across the table |
| Right stick | turns and tilts the camera; in a list, scrolls it |
| LT, RT | the camera further and closer |
| LB, RB | the panel before and the next, or fewer and more while you choose how many |
| A | takes what is chosen; held, drags it |
| B | goes back a step from what is open, or in the move you are making |
| X | plays the move, or says OK to what is shown |
| Y | looks at the place chosen |
| LB held, over a map | the map instead of the camera: the left stick moves it, LT and RT zoom it, Y zooms into the place chosen, and the right stick pressed shows it whole |
| Left stick pressed | the free camera: the left stick moves, the right looks, LT and RT go down and up, RB is faster, LB slower; B goes back to the table |
| Right stick pressed | the camera back to the board |
| Menu | the escape menu |
| View | your seat's card |

*Settings*, *Controller* gives each button another action (*The chat* and *The moves so far* have
none at first), sets how fast the camera goes, inverts up and down and swaps the sticks. It is
kept in `config.toml` (`[controller]`).

The hand is hidden while you play with the controller, and comes back as soon as you move the
mouse or press a key; the next press of the controller hides it again.

**While Steam runs, it holds a Steam Controller for itself**, and other programs see none: add the
client to Steam (*Games*, *Add a Non-Steam Game to My Library*) and start it from there, with a
gamepad layout in Steam's controller settings. Steam then shows the client an Xbox controller, so
its buttons are named as an Xbox one's are. With Steam closed, a Linux kernel with the
controller's driver shows the client the controller itself. An Xbox controller needs none of
this.

**In a headset**: the place and the table at their real size, controllers that point and click,
a plain room with the login and main screens on a large screen in it, the game's panel beside the table, a
menu, and a keyboard. Build with the `vr` feature. A build with it starts in the headset by itself when
SteamVR (or Monado, or WiVRn) is already running, and in the window otherwise; `--vr` starts in
the headset whatever is running (which starts SteamVR), and `--desktop` stays in the window.

```sh
cargo run --features vr -- --environment garden --play-bot go-9x9
```

What it needs besides the usual build:

- **On Windows, CMake**, since the OpenXR loader is built from source there:
  `winget install Kitware.CMake`, then a new terminal.
- **On Linux, the OpenXR loader** (`libopenxr_loader.so.1`; Fedora's `openxr-libs`), at run time.
  A release has its own in `lib/`.
- **SteamVR set as the OpenXR runtime** (in SteamVR's settings, under OpenXR).

You are sat at the table when the headset is
first tracked; press Home in the window to be sat again from where your head is. The window
keeps the interface. Without a runtime the client says so and runs in its window alone.

Each controller is a hand of dark glass where your own is, its first finger out. What it points at lights up,
and no beam is drawn: a button, a tab or a panel's row is lit, a figure you may take has a pale line
round it and an arc of light from your fingertip to it, and anywhere else on the table a small bead of light lies where you point. Pull the
trigger on a cell or a piece to click it, as the mouse does. A hand that is on a figure, holds one or the slate,
or is a fist (its grip held about nothing) points at nothing.

With controllers that feel your fingers (the Steam Frame's, the Index's), the hand's fingers are yours: lift one off
the controller and it is held out, rest your thumb on a button and it lies down, pull the trigger and the first
finger goes in with it, which does not move what you point at. A hand that takes hold of something closes about
that instead, until it lets go. The log says how each hand's fingers are known: from SteamVR's own reckoning of
their joints, or, where a runtime has none, from which buttons you touch.

The lower face button (A, or X on the left) plays the move being built, as Enter
does, and the upper one (B or Y) goes back: in the move, or, while you look at the slate in your hand,
in what you are reading there. The left stick walks you ahead or back and slides you
sideways, and pressing it sits you at the table again; the right stick turns you and lifts or
lowers you, and pressing it opens the escape menu (main menu, logout, quit) in front of you.
On a game played on a map, hold both grips, with the slate below in neither hand, to take hold of it: pull your
hands apart to zoom in and put them together to zoom out, within the board, and move one hand, the other kept
still, to move the map. Tap either grip twice to zoom in on the area you point at (or have your hand over), and once more on
the same area to have the whole map back.
The left controller's menu button (the Steam Frame's *View* button) opens a menu in front of
you: play the move, go back, sit again, show the legal moves or the coordinates,
change the place, quit. The client starts in a plain dark room, there with the headset's first picture, with
the login screen and the main screen before you on a large screen: the games on large cards, a page of them at
a time (the wide buttons at either side turn the page), *Resume* for the game you were in, and *Play* the
largest button of a game you have picked. The place and the table are made once you open a game, and the room
stays round you, saying *Setting the table…*, until all of it can be seen at once. In a game's lobby and once it is
over, its panel (the players, the clock, its buttons) stands at your front left; while it is played, what is there
is on the slate in your hand (below). With the right hand pointing at a panel, the right stick scrolls it. While a field that takes typing has the focus, a keyboard
stands before you; *Hide* puts it away. All of it is back in the window when you leave the
headset. SteamVR's controller bindings can change all of these.

In a game with a panel of actions, they lie on the edge of the board nearest you, as buttons, while the game
waits for you, and what the seats have there takes their place while it waits for another. The Steam Frame's
right bumper (an Index's right trackpad, pressed) changes between the two at any time, until the game next
waits for somebody else; on any controller, *Action buttons* in the menu does. Point at one
and pull the trigger: it lights up, you feel it in the hand, and a slate over the row says what it
does. One with several choices shows them
in its place, with a button back. A button that stands for a new figure to put on the board gives you the figure:
point at it and close the grip, and the figure flies out of the button into your hand. The places it may go light
up; open the grip over one to put it there, or anywhere else to have it go back. If that slate is in your way, have it told past the far edge of the board
instead, or not at all: *Action tooltips* in the menu, or in *Settings* (`vr_action_tips` in `config.toml`:
`near`, `across` or `off`). A choice shown as wheels in the window (which way round the seats play,
which of them is first) is made on such a slate over the row, a stone button for each wheel, and nothing is
opened in front of you for it. `--vr-ui` has all of this in the window too, for the mouse.

While you may move figures on the board, the figures you may move glow. Reach for one: a hand gets smaller as it
comes near a figure, and the one it would take has a pale line round it, which goes from one to the next as your
hand does. Held far out, a hand goes further than your arm does, so the whole board is in
reach. Close the grip to pick the figure up (you feel it): it grows with the hand as you lift it, and is its
own size again as you bring it down. Carry it over an area, which lights up where the figure may go, and open
the grip to put it down; anywhere else, it goes back where it stood. The trigger does the same. It is so in every
game played on a board, and with what lies beside the board too: take a stone from its bowl or from over it, a
piece from your supply, a tile from the stock. A stack comes whole, by its top piece. Where a game has you place a
piece with no bowl or supply to take it from, that piece waits for you beside the board. A piece that a click
would take off the board (a ring you may remove) you pick up, and put down anywhere away from where it stood. In
a game with a panel of actions an arc over the board shows where each figure you put down came from, until you
send the move. `--vr-hand` makes the mouse such a hand in the window.

Cards are held the same way. Of your own hand of cards, those you may play now can be taken: bring a hand to
one (it has a blue rim) or pull it to you from afar, and open the grip over the table to play it. Where it will lie
glows. Let go of it where the others stand in the fan, or off the table, and it goes back. The trigger on a card
still plays it at once. In a patience a card comes with those on it, and goes on a pile that takes them.

A figure out of reach comes to you. Point at it, and it has a line round it, with an arc of light in your own paint from your
finger to it. Close the grip and hold it: you have hold of the figure where it stands. Now pull your hand back
fast, or flick your wrist up, and it flies over the table into your hand, where it is like any figure you picked
up. Open the grip before you pull, and nothing has happened; open it while the figure flies, and it goes back.
It takes the grip: the trigger, from afar, is a click. `--vr-pull` holds such a hand before you in the window:
it points where the mouse does, the left button is its grip, and the mouse drawn down fast is the pull.

While the game asks you for nothing on the board (another player's turn, or yours before you choose an
action), you may pick up any figure to look at it: bring a hand to it, or pull it to you from afar. Close the
grip, turn the figure about and look; open the grip anywhere, and it goes back where it stood.

In a game that lays a slab with places cut in it beside each seat's emblem, pick a slab up to read it, yours or
anybody's: bring a hand to it and close the grip, or point at it and pull it to you from afar. It turns to face you
in your hand. Take any edge or corner of it with the other hand's grip and move that hand out or in to make it larger
or smaller. Open the grip that holds it, anywhere, and it goes back where it lay, as large as it was. A place on
your own that is lit is still clicked with the trigger, on the table or in your hand.

A globe that hangs over the board can be taken in the hand too: with the grip, a hand on it, or pointing at it from
afar and yanking the hand back. Carry it wherever you like over the table, and turn it as you do; let go, and it
hangs there. With both hands on it, pull them apart or together to make it larger, up to three times, or smaller.
It is there, as large, the next time (`vr_globe` in `config.toml`). Let go of near where it hung at first, it goes
back there, and so it does as you point at it and tap a grip twice. The trigger held, pointing at it, turns it where
it hangs. For what is to be looked at on it, such as dice thrown there, it stands upright and as large as it was made.

Point at a pile of your own tokens that lie face down and pull the trigger to see what they are worth: they fly
to you, turning over as they come, and what they come to together stands over them. Any click sends them back.
They stand where what a button does is told, near you or across the board.

In any game, the Frame's left bumper (an Index's left trackpad, pressed; *Slate in the
hand* in the menu on any controller) brings up a slate in your left hand with the game's menu on it, and puts
it away. In most games that is the game's panel: the players, the clock, your choices and the buttons that play a
move and take it back, with the chat and the moves opening over it. It comes up by itself as the game begins. In a
game with a status board it is that: the round, the phase and the scores, the seats, the chat and the history. Point at it with the
other hand to turn its tabs, open a seat's card and read on in the book of the rules; the right stick
scrolls, and B goes back a page, to the card, and to the board. Left and right on the Frame's D-pad turn the
tabs too. A section over the board says what you are
asked now ("Choose an action."), and on another player's turn whose it is. To have both hands free, press the
grip of the hand that has the slate: it stays in the air just where it is. To take it again, bring either hand
near any of its edges and press that hand's grip. Put away and brought up again, it is where you left it, or in
your left hand if that is behind you or out of reach. To make the slate larger or smaller, bring a hand very
near any of its corners: the hand is drawn onto the corner, and you feel it. Hold the grip and move the hand out
or in; the slate stays that size the next time (`vr_slate_size` in `config.toml`). What you can click on it
lights up as you point at it, and you feel it. `--vr-slate` holds it up in the window, for the mouse.

You can make the table larger or smaller, in any game with a board. Bring either
hand very near any corner of the board's slab, until it is drawn onto it, hold the grip and move your hand away from the
middle of the table or towards it. The slab, the board and all that lies on it grow with it, up to as much
as the room holds with everybody round the table; the seats and those who sit in them keep their size and
move out with its edge. A slab on a table gets no thicker. A place's own table is made wider only once the board no
longer fits it; the sanctum's is as wide as the game on it needs, at any size: small for a chessboard, wider for a
board with bowls beside it. The action buttons on the slab keep their size too, within your reach, and so does the
slate that says what they do. It stays that size the next time (`vr_table_size` in `config.toml`), and Home sits
you at its edge again. `--table-size 1.5` sets it for one run, and with `--vr-ui` shows it in the window.

On the Steam Frame, the client asks SteamVR for the Frame's own controllers (Valve's
`XR_VALVE_frame_controller_interaction`), so the right *Menu* button opens the escape menu and
the left *View* button the menu; A and B play the move and go back, as the D-pad's bottom and
top do.

**The HUD** (a trial) is carried with your head, round the edge of your view: the action tray's
choices below the middle (pull the trigger on one to make it), the phase and the round above, and
placeholder panels left and right. The Steam Frame's right Y button shows and hides it (the left
grip on other controllers, as it is let go). *Settings* › *Adjust HUD* shows it with a grip beside each gadget:
pull the trigger on a grip and move the beam to bring that gadget in or take it out, and *Done*
keeps it. `--hud` shows it in the window too, to look at it.

### On the Steam Frame

The Frame runs Linux on arm64, and a build for it is made on an x86-64 Linux machine against
Valve's Steam Runtime 4 arm64 SDK (its files, about 750 MB, fetched once into `target/`). It
needs clang and CMake (in the build container: `sudo dnf install cmake`).

```sh
rustup target add aarch64-unknown-linux-gnu
bash scripts/frame-sysroot.sh                 # Valve's files, checked by their SHA-256
bash scripts/release-build.sh steam-frame     # into target/dist/bingle-3d-steam-frame/
```

To put it on the headset:

1. On the Frame, *Steam Settings > System > Enable Developer Mode*; then, under *Developer*,
   *Set User Password*.
2. On the PC, install the **SteamOS Devkit Client** from Steam (it is under *Software*). On the
   Frame, *Settings > Developer > Pair new host*; in the client's *Devkits* tab, *Register* it.
3. In the client's *Title Upload*: a name, the folder `target/dist/bingle-3d-steam-frame` (or a
   release's unpacked), start command `bingle-3d`, and the runtime **steamrt4 arm64**. Valve's
   Frame pages say "Sniper": that arm64 runtime was retired, and on the Frame "Sniper" is the
   x86 one, which runs the program through an emulator that refuses it, silently.
4. Upload. It is then in the Frame's library under *Non-Steam*, started from the Steam menu.
   Give it `%command% --vr` as its launch options.

Its log is Steam's, on the Frame (`ssh steamos@frame`, then `~/.local/share/Steam/logs`).
It is slow on the Frame for now: the scene was made for a desktop graphics card.

### Releases

Every merge into main is a release. [The release workflow](.github/workflows/release.yml)
gives it the next patch of the major and minor `Cargo.toml` says (`scripts/release-version.sh`:
`0.0.3` after `v0.0.2`), tags the merge `v` and that version, builds the three archives with
`scripts/release-build.sh` (the version written into them by `scripts/release-stamp.sh`, never
committed) and publishes them as a GitHub release. `Cargo.toml` keeps `MAJOR.MINOR.0-dev`: a
build from the source says it is not a release, on the login screen and in the escape menu as a
release says its version. To raise the major or minor version, change it there in a pull
request (`0.1.0-dev`); its merge is released as `0.1.0`. A pull request that changes the
release's scripts runs the builds without tagging or publishing. With the archives it publishes
`release.json` (`scripts/release-json.sh`): the version, and the version of Bingle's API the
builds were made for, which a server that offers the builds reads to offer only those it can be
used by. Each archive is also signed, so a client can tell a build is the project's own
(`<archive>.sig`: [docs/releases.md](docs/releases.md) says what is signed and how to check it).
A client updates itself from the server it plays on, when that server offers a newer signed
build: [docs/releases.md](docs/releases.md#updating-in-place) says what the player sees, how to go
back, and what a server's operator keeps for it.

The models, textures and light are made by Blender, run from scripts, from CC0 sources; how to
make them again, or add to them, is in [assets-src/README.md](assets-src/README.md). Building
the client does not need Blender: what the scripts make is committed.

## Connecting to a server

The client connects to `http://127.0.0.1:8080` unless told otherwise, which is where a Bingle
built from source listens (`make build && ./bin/bingle` in a checkout of Bingle).

```sh
cargo run -- --server localhost:9000             # another server, for this run only
cargo run -- --server https://games.example.com
```

To change it for good, set `server` in `config.toml`, in `~/.config/bingle-3d/` on Linux
(`$XDG_CONFIG_HOME/bingle-3d/`) or `%APPDATA%\bingle-3d\` on Windows:

```toml
server = "https://games.example.com"
name = "Ana"    # the name you sit at a table under ("Player" if not set)
```

- **Plain `http://` only reaches this machine.** Any other server must use `https://`, as Bingle
  itself requires ([ADR 0065](https://github.com/noderunner/bingle/blob/main/docs/decisions/0065-the-connection-must-be-secure.md)).
  An address without a scheme gets `http://` for this machine and `https://` otherwise.
- **A server with its own certificate** (`BINGLE_TLS_SELFSIGNED=1`) is not trusted at first. The
  client shows the certificate's SHA-256 fingerprint; compare it with the one the server printed
  when it started, and if they are the same, choose *Trust this certificate*. That certificate,
  and only that one, is trusted for that server from then on (it is kept in `config.toml`).
- **A guest key** is made the first time the client meets a server and kept in `keys.toml`,
  beside `config.toml` and readable only by you, so the server knows it is the same guest next
  time. Delete the file to start again as a new guest.
- **Logging in** to an account (on the login screen, or *Sign in* under the server's status) keeps the session in
  `keys.toml` too, so the client stays signed in between runs until *Sign out* or *Logout*. Your games as a
  guest on that server become the account's. Accounts are made on the server's web page.
  Signed in, the escape menu's *Profile*, *Friends* lists your friends and who of them is online,
  requests, and invitations to games, and *Write* opens a conversation with a friend; a small
  notice at the top right of the window says when something waits there. Your friends see you
  online while the client runs.
- `BINGLE3D_CONFIG_DIR` points the client at another directory, to keep a development setup apart.
- <a id="a-servers-setup-file"></a>**A server's setup file** (`bingle-3d-setup.toml`, from the
  menu on the server's logo; Bingle's
  [ADR 0151](https://github.com/noderunner/bingle/blob/main/docs/decisions/0151-the-server-offers-the-3d-client-and-a-setup-file.md))
  is taken in once at start: from beside the program, or from `--setup FILE`. Its server, your
  name and the fingerprint of a certificate the server made for itself go into `config.toml`;
  a guest's key goes into `keys.toml`, and the client is that guest; an account's sign-in code
  is spent for a session, which is kept as any sign-in's is. The client then logs in by itself
  (`auto_login`), once it is that player. **The file is deleted once it is used up**, since it
  says who you are: at once, or, with a sign-in code, when the code is spent or the server turns it down (it works
  once, for a day: after that, download the file again or log in with your password). If the
  server cannot be reached the file stays for the next start; one the client cannot read (a
  newer format, a server it may not use) is left alone, and the login screen says why. With a
  setup file, its server is the run's, whatever `--server` says.
- **Game links** (*Join with Bingle3D* and *Watch with Bingle3D* on a server's page; Bingle's
  [ADR 0163](https://github.com/noderunner/bingle/blob/main/docs/decisions/0163-a-link-opens-the-3d-client-at-a-game.md)):
  the client offers once, on its first run, to open `bingle-3d://` links, and *Settings* turns
  it on and off (`--register-link` and `--unregister-link` from a script). It is for you alone,
  with no administrator's rights: on Windows a key under `HKEY_CURRENT_USER\Software\Classes`,
  on Linux `~/.local/share/applications/bingle-3d.desktop`, made the default with `xdg-mime`.
  While it is on, the copy you started last is the one links open. A link opens the client at
  its game, through the login screen's check of its server; a server you have not used is
  shown and asked about first, and a link that would make you somebody else there asks before
  it does. Not on the Steam Frame. A link clicked while the client runs goes to the copy
  running, which asks before leaving a game being played; a copy started without a link, or by
  a script, starts as it always has.
- **A game's look from the server**: a server may offer the look of a game this client does not
  ship (an install pack's `clients/bingle-3d/`, Bingle's ADR 0147). The client fetches it when the
  game is opened (its card's picture when the list shows it), checks it, and keeps it in the
  platform's cache directory (`~/.cache/bingle-3d`, `%LOCALAPPDATA%\bingle-3d\cache`), up to 2 GB;
  `BINGLE3D_CACHE_DIR` names another. The main screen's pictures of the games, which the client
  draws, are kept there too (`pictures`, up to 64 MiB), over an update of the client as well. `bash scripts/pack-server.sh` runs a Bingle, built from the
  checkout beside this one, with a pack that offers one (`tests/pack/`).
- A server built with Bingle's private overlay offers games this repository does not draw. The
  client shows them only with their look: one the server offers, or the private folder of their
  looks (`bingle-3d/assets` in the overlay): `--private-dir DIR`, `BINGLE3D_PRIVATE_DIR`,
  `private_dir` in `config.toml`, or else a folder named `private` beside the program (where a
  build that carries the looks puts them, so it finds them however it is started). A look in the private folder is used before one the server
  offers, which is how a look is tried before it goes into a pack.

**Windows**: install the [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
with the *Desktop development with C++* workload, then rustup, then `cargo run`.

**Linux** needs the development headers Bevy links against: on Debian or Ubuntu,
`libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev` (and `libxkbcommon-x11-0` to run
under X11, which a desktop already has); on Fedora, `alsa-lib-devel systemd-devel wayland-devel
libxkbcommon-devel`.

**Immutable Fedora (Bazzite, Silverblue, Kinoite)**: rather than layering packages onto the
system, build in a container that shares your home directory, display and devices: a
[distrobox](https://distrobox.it/) (Bazzite's), or a [toolbox](https://containertoolbx.org/)
(Silverblue's and Kinoite's). The setup script uses whichever is installed, distrobox first:

```sh
bash scripts/toolbox-setup.sh               # once: creates the `bingle-3d` container
distrobox enter bingle-3d -- bash -lc 'cargo build'   # or: toolbox run -c bingle-3d …
./target/debug/bingle-3d                    # run on the host
```

Run the binary on the host if you use NVIDIA's driver: the container has no NVIDIA libraries and
would draw in software. `cargo run` inside it still works, just slowly.

CI checks and tests on Linux and Windows, and on Linux also opens the window under Xvfb, renders
60 frames in software and keeps a screenshot (the `smoke-screenshot` artifact).

## License

MIT, as Bingle is: see [LICENSE](LICENSE). The interface's typefaces are Fira Sans and Noto Serif
Condensed Bold, under the SIL Open Font License ([assets/fonts/OFL.txt](assets/fonts/OFL.txt),
[assets/fonts/NotoSerif-OFL.txt](assets/fonts/NotoSerif-OFL.txt)). The games are independent implementations of
published rules; their names and designs belong to their designers and publishers, who are
credited in each game's information on the server.
