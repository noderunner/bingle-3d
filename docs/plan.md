# Plan: a 3D client for Bingle

Status: stage 9 under way, with a main screen and an escape menu: a game can be played against the server's bots or a person, found,
set up and started from its lobby; the player can sign in to an account, has friends and can talk
to them; Hex has a look of its own, made by the asset pipeline, and the table can stand in a
garden (2026-11-20); Tak, draughts and the games played with chessmen have their pieces
(2026-11-21). In a build with the `vr` feature the whole client works in a SteamVR
headset, with its controllers (decision 10; 2026-11-21).
Stage 4's and stage 5's last checks, against the web page by hand, are the maintainer's. The desktop client comes first: Hex, a game
browser, accounts, friends and voice chat.

## Goal

A native client, built with Bevy, that plays every Bingle game through the server's public API on
Linux and Windows, and draws the table in 3D. It should be pleasant for the games that suit 3D
(Tak's stacks, Go's stones, a card table) and still correct for every other game, drawn from
defaults.

## What the client must respect

These come from Bingle's own decisions, and the client is built around them rather than around them
being changed:

- **Every game is playable through the API alone**
  ([game plugins plan](https://github.com/noderunner/bingle/blob/main/docs/history/game-plugins-plan.md#every-game-is-playable-through-the-api-alone)).
  The client needs no rules code. It reads `GET /api/game-defs/{id}` for the board and pieces,
  `GET /api/games/{code}/state` for the position, `GET /api/games/{code}/selections` for the legal
  selections and their gestures, and posts a move by its notation.
- **The server says what things are; each client decides how they look**
  ([ADR 0124](https://github.com/noderunner/bingle/blob/main/docs/decisions/0124-the-server-says-what-things-are-clients-decide-how-they-look.md)).
  A seat's color (`red`) is a name, not a value to draw with: what this client draws it as is its
  paint, its own, which the server is never told
  ([ADR 0154](https://github.com/noderunner/bingle/blob/main/docs/decisions/0154-a-color-is-a-name-and-paint-is-each-clients-own.md)).
  The standard look paints a color whose name is a color word the client knows as the word says,
  and any other by seat (`look::seat_paint`); a game's look may paint it otherwise
  (`seats.<color>.paint`, `appearance::seat_paint`), and nothing else turns a color into paint.
  Wherever the client names a seat or a color (the new-game form, the game's panel and its lobby,
  whose impulse it is and who won, the games being played, a choice of a stone by its color), the
  viewer's own paint stands beside the name: a dot for each color the seat plays
  (`Appearances::seat_paints`), and no words. The list of games being played has one color for
  each seat (the API's `players` carry no `colors`), so a seat of several shows one dot there.
  Facts such as tints and badges arrive by
  name, with words that explain them; their look is ours to choose. The web page's `web.yaml` is
  the web page's: we may read it for hints, but must not depend on it.
- **Words** ([ADR 0114](https://github.com/noderunner/bingle/blob/main/docs/decisions/0114-impulses-selections-moves-and-gestures.md)):
  impulse, selection, move, ply and gesture mean here what they mean in Bingle, in code and docs;
  and seat, color, label and paint (ADR 0154), in `CLAUDE.md`'s Words.
- **The connection must be secure** ([ADR 0065](https://github.com/noderunner/bingle/blob/main/docs/decisions/0065-the-connection-must-be-secure.md)):
  plain HTTP only to loopback; otherwise HTTPS/WSS, including a server's self-signed certificate,
  which the client should accept by its SHA-256 fingerprint rather than by turning checks off.
- **Commercial games stay out of public repositories**
  ([ADR 0127](https://github.com/noderunner/bingle/blob/main/docs/decisions/0127-commercial-games-in-a-private-overlay.md)).
  Shared client code names no game, and a game's appearance can come from outside this repository.

## Technical choices

| Area | Choice | Why |
|---|---|---|
| Engine | Bevy **0.20.x** (0.20.1 is current), pinned to a minor version | Upgrade deliberately, one Bevy release at a time: each one breaks APIs |
| Language | Rust, edition 2024, `rust-version` = Bevy's MSRV (1.97.1 for 0.20) | Matches Bevy |
| Layout | One crate to start; split into a workspace (`net`, `appearance`, app) once there is a reason | Keep it small until it hurts |
| HTTP | a blocking client (`ureq` 3.5) on a dedicated network thread, with our own `rustls` connector in its chain (`src/net/tls.rs`) | No async runtime to integrate with Bevy's; no OpenSSL to find on Windows. ureq has no setting for a verifier of our own, which trusting a self-signed certificate by fingerprint needs; the connector uses ureq's `unversioned` transport API, so ureq is pinned to 3.5 |
| TLS | `rustls` with *ring*, Mozilla's roots (`webpki-roots`), and certificates the player has trusted, by SHA-256 | *ring* builds with a plain C compiler on Windows; aws-lc-rs needs cmake and nasm. The same configuration will serve the WebSocket |
| WebSocket | `tungstenite` with `rustls`, on the same thread model | Server-push only: one socket per watched room |
| Net ↔ ECS | channels; the network thread sends events, systems turn them into Bevy messages/resources | The ECS never blocks on I/O |
| JSON | `serde` structs written by hand for the parts of the API we use, tolerant of unknown fields | The API adds fields often; we should not break when it does |
| Picking | Bevy's built-in picking | Clicks become gestures; gestures narrow the legal selections |
| Config | `config.toml` in the platform's config directory (server, trusted fingerprints) and `keys.toml` beside it (a guest key per server, owner-only on Linux) | Same places on Linux (XDG) and Windows (`%APPDATA%`); the config can be shared without giving a guest away; a file that cannot be read is reported and never overwritten |
| API types | checked against the JSON Schema Bingle publishes (`schema/bingle-api-1.49.0.schema.json`): a test builds the smallest and the fullest message the schema allows and reads both | Catches a field that is renamed, required or retyped when the schema is updated |
| Voice | `rtc` (webrtc-rs's sans-I/O stack, on *ring*) and `rusty-opus`, on a thread of its own; devices through `cpal`; echo cancellation through `sonora` | Speaks what browsers speak with no async runtime and no aws-lc-rs; sound must leave every 20 ms, which the network thread's blocking calls cannot promise (decision 7) |
| Text | Fira Sans (SIL OFL), compiled into the binary; Noto Serif Condensed Bold (SIL OFL) for a status board's lettering | Bevy's built-in font is ASCII only, and game names are not ("Hex (11×11)"); a look cannot carry a font, since a server sends none |
| Assets | Made by Blender 5.3, run headless from Python scripts (`assets-src/`), from CC0 sources listed with their hashes; the results committed in `assets/` and compiled into the binary | Scripts can be read, reviewed and run again by a person or an agent; a `.blend` file cannot. CC0 ships with no conditions (decision 8) |
| Textures | JPEG, given mipmaps by the client when they load (`src/textures.rs`); the room's light as prefiltered KTX2 cubemaps | Bevy 0.20 makes no mipmaps, and lossless KTX2 with them is ten times the size; Bevy's runtime-filtered environment light filters every frame |
| Appearance | TOML files in `assets/appearance/`, one per game (or family of variants), by game id, each saying the format it is written in (`format`, `appearance::FORMAT`) | Data, never code; `toml` is already a dependency. Replaces "RON or YAML" in the plan before. The format lets a look from a server say what it was written for |
| CI | GitHub Actions on `ubuntu-latest` and `windows-latest`: `fmt` and `clippy -D warnings`, `test`, and a smoke run on Linux, jobs that run at once and compile no more than each needs | The only way to know Windows builds without a Windows machine at hand |

## Stages

Each stage ends with something that runs, and is one pull request or a few.

### Stage 0: this repository (done, #1)

README, this plan, `.gitignore`.

### Stage 1: a window on Linux and Windows (done, #2)

- `cargo new`-shaped project: `Cargo.toml` with Bevy 0.20 (default features for now), a
  `rust-toolchain.toml`, and the usual dev profile (`opt-level = 1` for our code, `3` for
  dependencies, so a debug build runs at a usable frame rate).
- `src/main.rs` opens a window titled *Bingle* and draws a lit 3D scene: a ground plane, a
  placeholder board (a 7×7 grid of tiles built in code), a few pieces, a camera that orbits with the
  mouse, and an FPS readout in debug builds.
- A `--frames N` flag that quits after N frames, so CI and scripts can run the app and see it exit
  cleanly.
- CI as above, with the Linux job installing `libasound2-dev libudev-dev libwayland-dev
  libxkbcommon-dev`. Stretch: run `--frames 120` under Xvfb with Mesa's software Vulkan (lavapipe)
  and keep a screenshot as an artifact.
- **Done when** `cargo run` shows the scene on the maintainer's Linux desktop (Wayland and X11) and
  on Windows, and CI is green on both.

### Stage 2: talk to a server (done, #4)

- A network thread, the config file, `POST /api/guest` once and the key kept for later runs.
- A screen listing `GET /api/game-defs` and the open games from `GET /api/games`.
- Loopback HTTP for development against `make build && ./bin/bingle`; HTTPS with normal
  certificates; a self-signed server accepted by fingerprint after the player says so.
- **Done when** the client lists a local server's games, and says plainly when the server is not
  there or its certificate is not trusted.
- Also: `GET /api`'s `api_version` checked first (same major, at least the minor the client was
  built for), with a plain message when the server or the client is too old; an unreachable server
  tried again every 5 s; `--server` for one run. Changing the server from inside the client waits
  for the game browser (stage 5), which needs text entry.

### Stage 3: watch Hex (done, #5)

- Build the board from Hex's game definition: its positions, their hex coordinates and the board's
  layout, with generic defaults for the pieces (shape by type, color by seat). Nothing in the code
  names Hex: the same path draws any hex board, and square boards and points follow later.
- Start a bot match (`POST /api/bot-matches`), join as a spectator over `GET /ws/{code}`, and
  animate each `move` event; reload state on a `state` event or a `move_seq` gap.
- **Done when** two bots can be watched playing Hex to the end, from nothing but the API.
- As built: API 1.1 (for bot matches). The layout coordinates the server sends are used as they
  are, one unit between neighbours, so a hex board, a grid and a board of points all draw from the
  same code; the cells' shape comes from the board's kind (hexagons, squares, round spots) and
  every piece is a stone in its seat's color, with a word the client knows (`red`) drawn as that
  color and any other from a palette by seat. Shapes by piece type wait for an appearance file,
  since `pieces.*.shape` is leaving the API (ADR 0124). Each `move` event carries the whole
  position, so the client replaces what it shows and drops in only the pieces that are new, and
  rings the last move. The camera frames each new board. *Watch two bots* on any two-player game
  in the list, *Watch* on a game in progress, and `--watch-bots GAME` / `--watch ROOM`. The bots
  are the server's MCTS bot when it has one (then minimax, tactical, or the first listed).
- **Then**: which edges each seat must join in Hex was only in words in API 1.1 (seat labels,
  `win_rules`); [bingle#216](https://github.com/noderunner/bingle/issues/216) added it as data in
  API 1.2, and stage 4 draws it (below). The socket is reopened after 5 s if it drops mid-game.

### Stage 4: play Hex

- Create a game against a built-in bot, read `selections`, and turn clicks into gestures that
  narrow them, with preview and confirm as the web page does; submit the move by notation.
- Highlight legal targets, the last move, whose impulse it is, and the result.
- Join a game by room code; play a person over the WebSocket.
- Resign, the swap rule, and the end of the game as the server reports it.
- **Done when** a whole game of Hex can be played against a bot and against the web page.
- As built so far (#6: playing the bots). *Play a bot* in the list, or
  `--play-bot GAME`, makes a game with `opponent` set to the server's strongest bot, the player in
  the first seat under the name in `config.toml` (`name`, "Player" by default). The client knows
  its seat from `GET /api/games/{code}`'s `yours`, and opens the game's socket as that seat's
  player (`role=player`, with the guest key), so the seat shows as connected; *Watch* on a game of
  one's own therefore takes the seat again. On its impulse the client reads `selections`, and
  `src/play.rs` narrows them by gestures as the web page's move builder does: a click on a
  position also makes the choices before it that only one selection allows (the stone, in Hex),
  and a choice that is not a position (swapping sides) is a button. Each selection made asks the
  server what may follow (`made`, `ply`); the move that ends the impulse is shown as see-through
  pieces and waits for a second click, Enter or *Play*, and Backspace goes back (Esc did too, until
  the escape menu took it). Where something has been chosen towards a selection (not at its
  start, where the one choice may be a pass or a swap) and exactly one choice that is no click
  on the board is offered, and making it completes the selection (`Turn::ending_choice`: the
  end of a chain of jumps, a step that pins nothing), *Play* and Enter make that choice and send
  the move once the server says it is whole (`Turn::end`), and the choice has no button; with
  two or more such choices they stay buttons and *Play* waits. If the server does not say the
  move is whole, nothing is sent. A game that plays on a click is unchanged, and the hints line
  says *Play* ends the move where it does. The move is
  sent whole, by notation, with its `ply`; it arrives on the socket like everyone else's. A move
  refused because the game moved on reads the state again. API 1.1 still covers all of it.
- Each seat's goal on the board: the client targets API 1.2 for the game definition's `goals`
  (bingle#216) and reads the board's `regions`. Every `connect` goal's regions get a strip in the
  seat's color along their cells' sides that face off the board (a neutral one for a goal every
  seat shares); a side of a corner cell in two regions goes to the one it faces most, so each
  edge shows one color. The way a region faces is square to the line of its cells, away from the
  board's middle. Nothing names Hex: any board with connect goals is drawn the same way, and a
  goal type the client does not know is skipped. A server older than API 1.2 is now refused.
- Playing a person. *Play a person* in the list, or `--host GAME`, makes a game with no
  `opponent`: the player has the first seat, and the panel shows the room code and the game's
  `invite_url` while it waits. *Join* on a waiting game in the list, or `--join ROOM`, takes a free
  seat (`POST …/join`) when the game is waiting for players and none of its seats is the
  client's already; otherwise the game is only opened, so `--join` on a full game watches it.
  A seat goes by its player's name, so a name already at the table is numbered ("Player 2").
  Who sits where is read again from every `state` event's `seats`, so a person who joins appears
  at once and the game starts on its own. *Resign* asks once more, then `POST …/resign`; the end
  of the game arrives on the socket like a move. A 403 now shows the server's reason; only a
  401 means the server wants an account. Checked against a Bingle on loopback: hosted and joined
  by a guest, joined a guest's game (the swap rule offered on the first reply), and a
  resignation seen ending the game.
- **Next**: a whole game of Hex against the web page, by hand, which is stage 4's test; then
  stage 5. Leaving a waiting game (`…/leave`) and offering a draw are not built.

### Stage 5: a game browser

- The games the viewer may find (`GET /api/games`, filtered by game with `?family=` and to those
  with a free seat with `?open_seats=1`), refreshed while the screen is open; join a seat or watch.
- Create a game with its options (seats, bots in chosen seats, clocks, a lobby), and wait in the
  lobby until the host starts it.
- The game definitions with their names and descriptions, so a game can be chosen before Bingle
  has more than Hex drawn well in 3D (any other game is drawn from defaults).
- **Done when** a game made in the browser can be found and joined from the client, and the other
  way round.
- As built so far (finding games). The list of games being played is read again every 5 s while
  it is on screen (connected, no game open), and only redrawn when it changed. *Only with a free
  seat* asks for `open_seats=1`; *Find games* on a game asks for its `family` (its id when it has
  none), so it lists every size of that game, and *Every game* clears it. A new connection keeps
  the filters. A waiting game with a seat free has *Join*, one being played *Watch*.
- A new game set up by the player (*New game…* on a game, or `--new-game GAME`): the player's
  seat, a person (an open seat) or one of `GET /api/bots` in each other seat (`seat`,
  `seat_bots`), and the time: no clock, a game clock (`clock_seconds`,
  `clock_increment_seconds`) or a time a move (`move_time_seconds`), from a few presets.
- The form has every choice the web page's has (2026-12-21, `new_game.rs`; the rules of what can
  be picked with what are `setup_picks.rs`, which draws nothing). It names no game: what a game
  offers is its `setup-catalog` (tabs, items, presets, swaps) and its kept setups are
  `/api/setup-profiles`, both by family. The picks are sent as `options`. Besides: *You too* (a
  seat more for this player), real time and its warnings, a start at a set time, who can find it,
  and the host's start.
- What lies on the board where the players say (issue #433: the catalog's `tokens`, each with
  `slots`) is picked with the rest, under *Other*. Once it is, the form has a row of the positions
  each slot may lie on, as the catalog says them (`areas`, less those `barred` by a faction that may
  sit here): one is chosen from the start, so a game can be made at once, and no two slots have the
  same. From a server whose catalog does not say where they may lie, they are not offered.
- *All bots, to watch* seats a bot in every seat, at any size of table, and this client watches
  (`POST /api/bot-matches` with `bots` and `options`, API 1.50). A match of two is still asked for
  as `bot_a` and `bot_b`, which every server reads.
- Where a table is set up with more factions than seats, the lobby offers a player those nobody
  holds (*Be …*, `POST …/seat-faction`). That changes the game's id and start, so a `state` event
  whose reason is `faction` opens the game again.
- Clocks: each seat's time is beside it on the panel. The time of the seat on impulse is
  `impulse_deadline` less `server_time`, so this machine's clock does not matter, and is counted
  down between reports; a game clock's other seats show what they have left. Under 10 s it turns
  amber.
- A chess clock on the table (2026-11-27, issue #73: `chess_clock.rs`, the pipeline's
  `chess_clock.py`): in a game of two seats with a game clock, beside the board at the first
  seat's right hand, clear of what lies there, each seat's face at its end. A face shows twelve
  o'clock less the time left (hour, minute and second hands; the flag falls at nothing left), the
  lamp under the face whose time runs is lit, and that end's button stands up. It only shows,
  and stands unless *Settings* leaves it out (`chess_clock`). Its case is the board's wood. Not
  yet for more seats, a time a move, or a card game on its cloth; no tick.
- The lobby: while a game this client has a seat in has not started, the panel offers each open
  seat (*Sit here*, or one of `GET /api/bots` in it), the host *Remove* on every other taken seat,
  and *Leave*, which goes back to the list. A game made with *Start: when I say* on the form
  (`lobby`) waits for its host's *Start*, offered once every seat is taken; one without starts by
  itself when the last seat is. The server decides who may do what (the host is `host_seat`, and
  passes to the next person when the host leaves); the panel only leaves out what it would
  refuse, and shows a refusal. A `state` event does not say which seat is this client's, so it is
  found by its player's name, which only one person at a table goes by: it follows a move to
  another seat, and is gone once this client leaves or is removed. These calls came into Bingle's
  schema in API 1.4 ([bingle#224](https://github.com/noderunner/bingle/issues/224)), which the
  client now needs. A seat's faction (`seat-faction`) is not offered: Hex has none.
- The games to start, grouped by family (48 on Bingle today, in 21 families): one card for each
  game, its sizes, layouts and variants as chips on it, and the card's buttons for the chip
  chosen. The server gives no name for a family, so it is made from the members' names: what
  they share before their parenthesised part ("Hex" for "Hex (7×7)"), each chip then going by
  that part ("7×7"); members that share no such name keep their own, under the name of the member
  whose id is the family's. That member is chosen to begin with. Chips are in natural order (7×7
  before 11×11). The choice is kept while the client runs.
- **Next**: the "done when" check, by hand against the web page both ways.

### Stage 6: accounts

Friends, direct messages and calls need a signed-in account (ADR 0105); a guest key is not enough.

- Sign in with a handle and password (and a second factor when the account has one), keep the
  session between runs beside the config, and sign out.
- **Settled with Bingle**: a sign-in made for native clients that answers with a session token
  ([bingle#227](https://github.com/noderunner/bingle/issues/227), built in bingle#228, API 1.5,
  Bingle's ADR 0138). The other ways were a browser's session cookie (with `X-Bingle-Session`),
  or new scopes on API tokens (made on the web page and pasted in, and not a sign-in).
- As built. *Sign in* under the server's status opens a form in place of the lists: the handle
  and the password (`POST /auth/login` with `token: true`), then, for an account with a second
  factor, the code from its authenticator app or a recovery code (`POST /auth/second` with
  `pending`). The guest key goes with the sign-in as its bearer, so the guest's seats become the
  account's; the key then stops working and is forgotten. The session's token (`bgs_…`) is kept
  in `keys.toml` per server, and from then on every call and the game's socket carry it in place
  of the guest key. The status reads *Signed in as …* with *Sign out* (`POST /auth/logout`; the
  token is forgotten even if the server cannot be told). A token the server no longer knows
  (expired, signed out everywhere, a new password) is forgotten, the client goes on as a guest,
  and says so. Signed in, the client sits down under the account's display name. An account
  that must change its password is told to do so on the web page: the client cannot yet.
- Text entry is Bevy's `TextInput` for the handle and the code. It cannot hide what is typed yet,
  so the password has a field of the client's own (`sign_in.rs`): a dot for each character,
  typing, Backspace and pasting, no cursor to move; the password is never logged and is cleared
  once sent. Tab moves between fields (Bevy's `TabNavigationPlugin`), Enter sends, Escape closes,
  and the camera's arrows and the move keys stand aside while a field has the keyboard. A
  server that admits only accounts offers *Sign in* beside its refusal.
- Not built: signing up, signing in through a provider (OIDC: it needs a browser), changing a
  password. `--sign-in` opens the form at start.

### Stage 7: friends

- The friends list with who is online (`GET /api/friends`), requests in and out, and invitations to
  games; ask, answer, remove, invite to a game the player has a seat in.
- Live changes over `GET /ws-dm` (`friends` events), and the presence setting (ADR 0106).
- Direct messages between friends, over the same socket.
- **Done when** two clients, or the client and the web page, can befriend each other, see each
  other come online, and invite each other to a game.
- As built (friends). While an account is signed in, the network thread opens its own socket,
  `/ws-dm`, with the session token, and reads it in the same loop as the game's (opened again
  5 s after it drops); a `friends` event (it carries nothing) reads the list again, as does the
  socket opening. The thread also says the account is here (`POST /here`) every minute, since
  the server forgets it after two and a half; signing out says it has gone. Whether a friend is
  online is never pushed, only worked out when the list is read, so while the panel is open the
  list is read every 10 s, as Bingle's page does every 8.
- The friends panel stands on the right while signed in, during a game too (since 2026-12-14 a
  page of the escape menu instead, with notices for a call and what waits: *The escape menu*,
  below). Closed, it is one button that counts what waits (requests in, invitations not
  answered). Open: invitations
  (*Join* accepts and joins the game, as *Join* on the list does; *Decline*; *Dismiss* for news
  of one answered), requests in (*Accept*, *Decline*), friends with a dot for online (*Remove*,
  asked twice; *Invite* while this client has a seat in a game that has not started), requests
  out (*Cancel*), a handle field to ask somebody, and the four settings (`show_presence`,
  `accept_invites`, `mail_requests`, `mail_messages`). `--friends` opens it at start.
- Direct messages (`direct_messages.rs`; Bingle's ADRs 0168 and 0169; #203). *Write* beside a
  friend, here or not, opens the conversation in a panel of its own under the friends panel,
  which gives way to it (*Back to friends* returns). It is the game chat's list and field: the
  latest 200 messages (`POST /dm/history`; no further back yet), read when it is opened and again
  when the account's socket opens with one open, and what arrives on that socket (`dm` events),
  from either side and from anywhere the account is signed in; the socket's `ready` gives the
  account's own address, which tells its messages from the friend's. A refusal is shown and the
  text kept. Each friend keeps what was written to them until it is sent, in memory only (#219).
  Somebody no longer a friend has no field. `--talk HANDLE` opens one at start.
- What is unread is the server's count, the same on every device: `POST /dm/threads` each time the
  socket opens, then the messages that arrive and `dm-read` events. A conversation is marked read
  (`POST /dm/read`) while it shows and the window has the focus, so a client left open behind
  other windows clears nothing elsewhere and stops no mail; in a headset, while the main screen
  shows. Only friends on the list count. It shows on *Write* (*Write · 2*) and in the closed
  panel's *waiting*. Nothing is kept on disk. Not built: translations, blocking.
- A seat kept for a friend (Bingle's ADR 0107). Signed in, each seat of the new game form also
  offers the account's friends (`@bob`); a friend has one seat at most. The game is made with
  `reserved_seats`; the server then keeps it waiting for its creator's *Start* (the form shows
  *When I say* chosen and says why) and invites the friend. In the lobby a kept seat reads *kept
  for @bob*, offers nothing (nobody else may sit there), and the host is told it can start once
  they have sat down; the room code is only offered while some open seat is anybody's. The games
  list says *a seat is kept for you*, and *Join* (or *Join* on the invitation) takes it, the
  server giving that seat first. A game whose open seats are all kept for others is only
  watched, rather than refused. Reservations do not come with `state` events: a friend sitting
  down is seen as the seat being taken.
- Not built: the host giving a kept seat up (`POST /games/{code}/release`), which is in Bingle's
  `docs/api.md` but not its schema, so it is for Bingle first.
- **Next**: the "done when", by hand against the web page; then stage 8.

### Stage 8: voice chat

The game's voice chat and calls between friends, interoperating with the web page
([voice.md](https://github.com/noderunner/bingle/blob/main/docs/voice.md)): audio only, peer to peer
over WebRTC, the server relaying only the signalling. Everything a client uses is in Bingle's
schema since API 1.6 ([bingle#229](https://github.com/noderunner/bingle/issues/229)), with what
a browser puts in each message and what the page expects of the other end.

- The call list (`POST /api/games/{code}/voice` as a heartbeat), offers, answers and ICE candidates
  through `voice/signal` and the `only=voice` WebSocket, ICE servers from `GET /api/rtc/config`;
  direct calls through `/api/dm/call`, `/api/dm/signal` and `/ws-dm`.
- Mute, deafen, a volume per person, push to talk, and a choice of microphone and speaker.
- The WebRTC stack is `rtc` with `rusty-opus` (decision 7). In four pull requests: the engine,
  with no Bingle in it; calls between friends; the game's voice chat; then echo cancellation
  (`sonora`, pure Rust), measured once calls work (until then, headsets are best).
- As built (the engine, `src/voice/`). A call is an `Engine`: a thread of its own, told who is in
  the call, who offers to whom and what the other ends sent, and saying what to send them; it
  knows nothing of Bingle. One UDP socket and one peer connection per person, nonblocking and read
  every 5 ms at most; Opus at 48 kHz, mono, 20 ms a frame, sent as the microphone's clock delivers
  it, with up to three lost packets concealed (in-band FEC for the last). It does what the page
  does: one audio track, no data channel, candidates trickled both ways and those that come before
  their description kept; an offer from a new connection of the other end (a new certificate)
  answered on a new one; in a game's call, after a failure, the side that offers restarts ICE
  1.5 s later, up to three times, and the other sends `retry`. Host candidates and STUN's
  server-reflexive ones, and TURN relays (below). The microphone and the
  speaker are cpal's, any rate and channels, resampled to and from the call's; the voices are
  mixed with a little queued each (40 ms) and a volume each. Speaking (the page's level, held
  300 ms) is reported for each person and for this end. Devices are chosen by cpal's id, since
  names repeat under ALSA.
- Tested by two engines talking over loopback (sound both ways, volume, mute, deafen, a `retry`
  bringing up a new connection), and by hand against headless Chromium both ways, the page's
  offer answered and the engine's offer answered (0 packets lost, the tone heard at its level).
  `--voice-check` plays the microphone back through the speaker over a connection on this
  machine, to try the devices.
- As built (calls between friends, `src/call.rs`). *Call* beside each friend who is online
  rings them (`POST /dm/call` with `join`); their client or page rings, and *Answer* is the same
  call. Each end hears the other join as a `dm-call` ring on the account's socket, and the call
  is on: the ICE servers are read (`GET /rtc/config`, for each call, since TURN credentials
  expire), the lower address offers, and the engine's messages go through `/dm/signal` and come
  back as `dm-rtc`, those that come before the connection starts kept for it. The side that
  answers starts only once the server has taken its answer, since a signal before both have
  joined is refused. *Hang up* is `join` false, heard at the other end as a `dm-call` end (with
  `dropped` when they joined another call). The call shows above the friends panel, open or
  closed (since 2026-12-14 in a notice at the window's bottom right, and at the head of the
  friends' page): *X is calling* with *Answer* and *Decline*, *Calling X…*, *Connecting to X…*,
  *In a call with X* (and *speaking*), with *Mute* and *Hang up*. A `retry` from the other end
  is answered with a new offer; the client does not retry by itself, as the page does not.
- Two things the server does not do, worked around here: declining tells the caller nothing
  (the one declining never joined), so a call rings for at most a minute and then says *No
  answer*; and an event sent to an account before its socket listens is lost, so the network
  thread now opens the account's socket before it says the account is here (a friend who sees
  it online may ring at once).
- Tested: the call's steps without Bevy (ringing, answering, refusal, declining, ringing out,
  a second caller while busy, the order the server must take an answer in), the requests'
  shapes against a fake server, the types against the 1.6 schema, a call starting a real
  connection that offers, and by hand two clients calling each other through a Bingle on
  loopback (`--call`, with `--no-audio-devices`), both connected.
- As built (the game's voice chat, `src/voice_chat.rs`). A player with a seat has *Join the voice
  chat* on the game's panel. Joining is the page's order, on the network thread: the game's voice
  socket (`/ws/{code}?…&only=voice`) first, `joined` awaited, the ICE servers read, then the seat
  announced (`POST /voice` with `active`), again every 15 s; the socket is opened again if it
  drops, and the list read then. Each seat in the call gets one connection, the higher seat
  offering and restarting ICE after a failure (the lower asking with `retry`); who joins and
  leaves comes as `voice` events and with each heartbeat, and a seat that comes back is
  connected again. The WebRTC messages go out through `/voice/signal` and come in as `rtc`.
  *Leave*, leaving the game, or losing the seat leaves (`active` false). One call at a time:
  joining hangs up a friend's call, and a friend's call taking the account out of this one (a
  `voice` leave for its own seat) is said on the panel.
- The panel: who is in the call, each with a dot (connecting, connected, no connection),
  *speaking*, and a volume (− and +, 0 to 200 %, kept by name as the page keeps it); *You* with
  *speaking*, *muted* or *hold V to talk*; *Mute*, *Deafen* (mutes too), *Push to talk (V)* (not
  while typing in a field), *Devices* (each microphone and speaker, numbered where names repeat,
  switched during the call), *Leave*. `--voice` joins once seated. Device choices and volumes last
  for the run; keeping them in `config.toml` waits for a settings screen.
- Tested: the list's changes and who offers, the microphone's state, a call joined connecting to
  the others and offering to the lower seat only, being taken out of the call, the types and
  events against the schema, and by hand against a Bingle on loopback: two clients in one game's
  call, both connected; and **the client and Bingle's page** (headless Chromium, fake
  microphone, driven like Bingle's own `voice_ui_test.go`): the page shows the client's seat
  connected and plays its audio track, the client shows the page's player connected, and sees
  them leave.
- **Done when** a player in the client and one on the web page can talk during a game: done,
  with the page; by ear on two machines is the maintainer's to try.
- As built (echo cancellation, `src/voice/echo.rs`). What the microphone hears is cleaned as the
  page asks the browser to (`echoCancellation`, `noiseSuppression`, `autoGainControl`), by
  `sonora`: WebRTC's own audio processing (AEC3, noise suppression, AGC2) ported to Rust, seven
  crates of its own and nothing else. The mixer keeps a copy of what the speaker pulled, which the
  voice thread hands the canceller before each frame from the microphone, 10 ms at a time; the
  canceller finds the echo's delay itself. It runs only while a microphone is open, cleans frames
  even while muted so it keeps up with the room, and the *speaking* shown for this end is taken
  after it, so one's own speaker no longer counts as speaking. About 0.4 ms of one core per 20 ms
  frame.
- Measured with recorded speech (the speech fixtures that `rusty-opus` and `sonora` ship), played
  and heard back directly and off three reflections, with microphone hiss: the echo lowered by 24
  to 30 dB at delays from 20 to 200 ms (20 to 26 dB with noise suppression and gain control on
  too), steady over 30 s. When both ends speak at once the local voice is ducked, as AEC3 does in a
  browser. A steady pure tone is not cancelled (its echo has no place in time to find), which
  speech never is. Tested by a voice-like signal heard back 50 ms later at half its level (lowered
  by more than 20 dB in ten seconds), a voice passing when nothing plays, and the mixer's copy of
  what it played.
- As built (TURN relays, `src/voice/relay.rs`). The `turn:` servers among the ICE servers, with
  the credentials Bingle makes for each call (coturn's `use-auth-secret`), give each connection
  an allocation on its own socket, through rtc's TURN client (sans I/O, like the rest): the
  relayed address is trickled as a relay candidate, what comes from the relay server is the
  relay's to read and its packets reach the connection as arriving at the relayed address, and
  what the connection sends from that address goes through the relay (the first packets to a new
  address are dropped while the relay is asked to let it through; ICE sends its checks again).
  The relay refreshes the allocation and its permissions, binds channels, and gives the
  allocation back when the call ends. The first relay is used, as browsers use them all; relays
  reached over TCP or TLS (`?transport=tcp`, `turns:`) are not, yet, for networks that let no UDP
  out at all. `--relay-only` offers only the relay's candidate (a browser's
  `iceTransportPolicy: "relay"`), to try a relay or to keep one's address from the others; with
  no relay offered, it says so, and a relay that refuses fails the call.
- Tested: the relays found among the ICE servers (UDP only, with credentials), relay only with no
  relay, a relay refusing, and two engines that may only use a relay talking through a small TURN
  server in the tests (`fake_turn.rs`: a 401 then the allocation, permissions, channels, Send
  and Data indications, refreshes), sound both ways and every packet relayed. Not tried here
  against coturn or a browser through one (the agent's sandbox runs no container): the
  maintainer's to try.
- **Next**: a relay reached over TCP or TLS, if players need it; by ear, a call on speakers and
  one through coturn.

### Stage 9: a table worth looking at

The first hand-made look, Hex's, and the pipeline that makes it, so that more can follow (decision 8).

- The pipeline (`assets-src/README.md`): `bash scripts/assets.sh` runs Blender headless on the
  scripts in `assets-src/blender/`, which fetch the CC0 sources listed in `sources.toml` (checked
  by SHA-256) and write `assets/`. `previews` renders the assets in Cycles for a person to look
  at. Blender is Flathub's, on the host (it renders on the GPU there); the toolbox has none.
- The room: an HDR photograph of a room (Poly Haven, CC0), graded by the pipeline for a table
  top (its floor, below the horizon, made the dim table the board stands on; its colors at half
  saturation) and filtered into the diffuse and specular cubemaps Bevy's `EnvironmentMapLight`
  reads, on every 3D camera. It is the fill light, kept low; a key light from beyond the board,
  with the room's window turned to it, makes the highlights and shadows, so what faces the
  player reflects the dim room and dark polish stays dark. A felt-covered table fading into the
  room with distance.
- Every camera: SSAO (stones grounded, cut lines dark), TAA (fine grain steady, shadows filtered
  over time), contact shadows, bloom on highlights only, a shallow depth of field focused where
  the orbit camera looks.
- Every board is one slab of wood with a rounded rim, its cells cut into it and darkened lines
  between them; the grain is mapped by position, so it runs on across cells, with the grain's
  relief three times finer than its color. The player chooses the wood: teak, walnut or cherry,
  each with the color of an oil finish (stopgap buttons at the bottom right; since 2026-12-14 the
  escape menu's *Game Options*). Every
  piece is a lens-shaped stone modelled in Blender, each turned, sized and leaning a little
  differently. These are the generic defaults (`look.rs`), for every game.
- Each goal's edge: the slab's rim along it is stained, and its cells shaded with a soft gradient
  towards it (fading out a third of the way across), in the seat's color; a corner on two seats'
  edges is split between them.
- The camera pans as well as orbiting (middle-drag, Shift with right-drag, W A S D). The board's
  coordinates can be shown along its edges (C, or a button): where every position is named as
  letters then a number, a column's letters at its two ends and a row's number at its two sides,
  engraved in the board's margin (glyphs of the client's font, rendered by the pipeline into an
  atlas of the cut's color and its walls' slopes); a board named otherwise shows none.
- Games played on points (Go, Gomoku, Pente, Meridians; their appearance file says
  `[board] on = "points"`, as the web page's `style: points` does for its own look): a plain slab
  with lines cut between neighbouring positions (a square grid, or three ways on a hexagonal
  board), thicker along the edge, and the stones on the crossings; a click lands on an unseen
  disc at each point, which glows as a soft dot when it would be taken. An appearance file may mark
  positions with a dot, per game id (`[board.marks]`): Go's star points, for each size. A mark
  may be a table with a material of its own and a thin ring round it of another, unlit and
  thinner than the last move's (`{ at, material, ring }`, format 4): where a count that wins is
  reached, say.
- A position a click would be taken on glows (`highlight.rs`): a line of light traced round
  its edge and short streaks of light rising from it, slowly moving, drawn by a shader of the
  client's own and added to the picture; a point's is a ring small enough to read as a dot.
  It replaced an amber stain of the cell's own material; laid under the glow, the stain was
  judged not needed, and is gone. A position is lit while the player lights the legal moves (L),
  while something is chosen towards the selection, or, where a game's look names the
  selection's action (`[play] lit`, format 4), always: a removal on a table with no board,
  where nothing else shows what may be taken. Where it says `[play] asked` (format 26), any
  position is lit whenever a click on one is all the turn can go on by (an area chosen for a
  piece the move puts down), with no panel icon or piece in hand to light it; it is not the
  default, since in a game of placing stones that is every turn, and the whole board. The board only marks what is lit and its outline, so another
  effect can take the glow's place. The glow is tuned twice: for the window's camera, which
  blooms (the chosen look), and for where there is no bloom, a headset's eyes; `--no-bloom`
  shows the window as they see it. Fence sides are no longer lit: the see-through fence on the side aimed
  at shows where one goes.
- Lighting the legal moves is off by default (at the start of most games every position is one,
  and the whole board lit up); *Legal moves* or L turns it on (`toggles.rs`). The see-through
  stone under the pointer still shows where a click would play. **Anything in hand is lifted
  over where it came from and bobs there, and the pointer stays as it is; a see-through copy
  shows where a click would put it. Something follows the pointer only while the button is
  held down on it** (a drag), in every game alike (2026-11-27, #97). Once a
  piece is picked up, the places it may go are lit whatever the setting, as a chess program
  shows them; it is lifted and bobs over its own space, and a click on it again puts it down. A click on where it goes carries it there: across the board at the
  height it was held, then lowered onto it (a third of a second in all), and it stands there
  before the move is sent. Once the move is sent, what it puts down (Amazons' arrow) is shown
  solid at once, without waiting for the server, and is not dropped in again when the server's
  position arrives. Backspace, or a right-click (the right button pressed and let
  go with the pointer all but still, so a right-drag still turns the camera), goes back one
  click at a time. What a move
  then aims (Amazons' arrow) is not held at all: a see-through one lies on the space a click
  would shoot at. The server does not say what an aim puts down, so a
  game's appearance names it (`aimed`); asking the API for it belongs in Bingle. Without it,
  nothing is shown where a move aims: an aim may put nothing down (Fist's pin captures the piece
  aimed at where it stands), and it was drawn as the generic stone. A target a click takes a
  piece on (a pin's) glows red instead of in candlelight (`highlight::Tone`). What the move
  being built is sure to take is not drawn until the move is played or taken back, and each
  piece it moves is see-through where it lands, in its place when it takes the piece there,
  whether it takes anything or not (`board::show_taken`, #76; 2026-11-27): the board shows the
  position the confirming click leaves, a pin once chosen, and each piece a jump captures once
  the player says so rather than sparing it. Before the click, the copy under the pointer
  stands over the piece a click would take, which stays drawn: hiding what is under the
  pointer would move what it is over.
- **A piece on the board may also be dragged** (2026-11-27, #98; `drag.rs`): pressed, carried
  under the pointer while the button is held down, and let go where it goes. Clicking still
  works as it did, and nothing chooses between the two. A press becomes a drag only when the
  pointer leaves the pressed piece's own space with the button down, with no count of pixels,
  so a headset's ray drags as the mouse does; the piece is then picked up, if a click had not
  done it, and held under the pointer (`hand::Held`, the pointer itself hidden), its targets
  lit. Let go over a space it goes to, it is the click there, by the same code
  (`play::click_at`): the same see-through preview and the same confirming click, Enter or
  *Play* (a game that plays on a click plays on the drop); it is carried from under the
  pointer to where it is put. A drop does not play the move (the maintainer, #98). A target
  the piece does not travel to stays a click: Fist's pin and Amazons' arrow are aimed at, and
  a lifted unit (Courtfall's) acts on the piece where it strikes or shoves (`Turn::carries_to`).
  Let go on its own space, the piece stays lifted there; anywhere else (a space it may not go
  to, off the board, over a panel), or a right-click, Backspace or the escape menu while it is
  carried, and the turn is as it was before the press. A press and release that never leaves
  the space is the click it always was, a lifted piece put down included, and a piece lifted
  by a click is dragged on from where it hovers. The hints say a piece may be clicked or
  dragged. What lies beside the board, and a Tak stack, are dragged too (#99, below),
  as are a patience's cards (#100).
- **A piece part-way through a chain** (Fist's jumps) stands where it landed: on the last of
  the landings every selection still possible agrees on and the player has clicked, read from
  each selection's `path` (`Turn::legs`, `Turn::stands_at`), so a piece dropped or clicked on
  its first landing stays there; before, it stayed lifted over where it started until the
  chain was whole. It is never in hand while a choice on the panel is waited for (what happens
  to the piece jumped); once another landing may follow, it hovers where it stands and may be
  clicked on or dragged from there (`Turn::held_at`). `path` is API 1.20's already. Both come from what each legal selection captures,
  which the server says from API 1.10 (bingle#269; `Turn::takes_at`, `Turn::taking`), so the
  client reads no game's rules for them; it needs a server of 1.10 or newer (1.14 since Alice
  chess's boards were drawn apart: below). A region the
  board names may have its cells in a material of the look's (`[board.regions]`): Fist's keep
  is in a chessboard's dark squares. A chessboard's
  squares are lit in their own wood, stained amber and glowing: glow alone barely shows on pale
  maple. A game's look may inlay a border round the cells (`[board] border`), a flat band of
  its own material between the cells and the coordinates. Which games want legal moves on from
  the start is for later. A board's cells are the same
  material as the wood round them. The coordinates are smaller, half way across the margin
  between the outermost spaces or lines and the rim, on every board; a column is named only
  where it ends on the first or last row.
- **A jump is drawn as an arc** (2026-11-27, #101; `arcs.rs`): one for each hop of the move
  being built, from where the piece left to where it landed, rising over what stands between
  and coming down on the landing, in the highlight's candlelight with a brighter stretch running
  the way the piece went. A hop is read, not reasoned about (`Turn::hops`): a selection that
  moves a piece `from` somewhere along a `path` and is no stack move (it counts its pieces) hops
  along it, as API 1.20 says (bingle#352), so draughts' jumps and Fist's alike. In a chain each
  landing clicked adds its arc (`Turn::legs`); they stay while the move waits to be confirmed,
  each Back takes one off, and they go once it is played. What the jump takes or turns over is
  shown as before: the arc says only where the piece went. It is two ribbons crossed along a
  parabola, one lying and one standing, so it reads from over the board and from low across it;
  it rises over the tallest kind of piece, and further the longer it spans, so a flying king's
  long jump still clears a piece next to its landing. Not built: an arc for a move another seat
  has played, or one over the landing under the pointer before the click.
- **A piece passes between boards by portal** (2026-11-27, #69; `portal.rs`), for a game whose
  look says so (`[board] passage = "portal"`: Alice chess). It comes down on the square of its
  own board it moved to, as any moved piece does (or is there already, carried by the player),
  a portal opens under it in the square's own outline, it sinks in, a portal opens on the same
  square of the other board, and it rises out of it; about 1.8 s in all, finished at once when
  the next move comes, nothing played for a position loaded whole. The pieces of one move pass
  together (castling's king and rook); a piece captured on the square goes at once, as before.
  Nothing is cut from a piece going in: the board is opaque, so what is under its top is not
  drawn, and the pieces keep their own materials. The portal darkens the square and traces a
  cool line of light round it, arms of light turning inside; tuned for bloom and without. The
  shape (the position's outline) and the pieces of a move passing together were chosen in the
  maintainer's absence, and are easy to change.
- Blooms (`assets/appearance/blooms.toml`): stones of polished minerals drawn with numpy
  (`assets-src/blender/minerals.py`), after photographs of real semi-precious Go stones the
  maintainer owns: red jasper and tiger's eye for Warm, lapis lazuli (with a little of
  sodalite's veining) and black slate for Cool. A small wooden bowl of each color beside the
  board, a seat's two at its two hands; the bowls are Go's model made smaller (`[bowls] size`),
  stood by the board's own outline so a hexagonal board's narrowing near side brings them in.
  A click on a bowl takes a stone of its color (the seat's colors, `colors`, and each piece's,
  `pieces[].color`, are read from the game definition); it waits over the bowl, bobbing, while
  the cells it may go to are lit, and a click on one carries it there and sets it down, as a
  piece moved is; the bowl again puts it back. Any game with bowls carries what it places from
  them (Go's stones too). A one-stone turn ends with the server's `done`, a button on the panel;
  `may_end` (a move sent part way) is read too, though only a one-seat game sets it. The lit
  cells of a plain board are stained amber as well as glowing, as a chessboard's are: the glow
  alone barely showed on teak.
- Captures in trays (`trays.rs`): a small tray in front of each seat, between the board and its
  player, of the board's own wood (it changes with the board's), with a square for each capture
  its win wants (`counters[].max`: 15, 20, 25, 40 and 50 on Blooms' five boards). Wide and
  shallow: one row of up to ten, otherwise two rows (8 by 2, 10 by 2, 13 by 2, 20 by 2, 25 by 2;
  first tried in full rows of up to ten, which made the bigger boards' trays deep). The counts are the position's `reserves` (by the seat's color word, then the
  counter's id). The server does not say which stones were taken (a move's `captured` names one
  cell), so the board sees it: what leaves the board as a seat's count goes up, not of a color
  it plays, is its capture, carried from where it stood (straight up clear of its neighbours,
  across, and set into the next empty square, one after another), each with a soft wooden
  "tock", a little higher or lower each time, so several in a row do not grate. A game opened
  with captures made has its trays filled at once in the other seat's colors by turns; a count
  past the squares (the last turn may take more) stacks on the first. Any game whose definition
  has a counter with a count wanted gets them, with no look of its own; `[trays]` may give a
  material and a size. The camera frames the board with the player's tray in front of it. No
  number is shown: the squares are the score.
- Tak: what each seat has left to place stands beside the board at its right hand
  (`supply.rs`): its stones on their edges, face to face, a low wall along the board's side from
  the seat's near corner, and its capstones upright nearest it (the definition's `reserves`,
  each piece's `pool`, the position's counts). A click on the player's own takes a flat stone
  (the plain piece of the pool: the first another may go on) or a capstone; it waits over the
  place it came from, bobbing, and the wheel turns a flat stone into a standing one and back
  (any kind of the same pool). A click on a cell carries it there. A stack clicked is picked up
  whole, as much of it as may be carried; the wheel puts its stones back down on it one at a
  time (and takes them up again), until the first drop; each click then drops the bottom stone
  carried where it goes, what is left held over it. The camera does not zoom while the wheel is
  the move's. Its opening places the other seat's stone, shown in that color (`opening.owner`).
  The road goals every seat shares no longer shade the board's edges in no one's color: that
  marking says something only where each seat has its own (Hex). Generic: any game whose seats
  keep pieces in reserve gets a supply. At more than two seats the side at a seat's right hand
  is the next seat's, so each seat's supply lies on its own side instead (#226): along the
  board's near edge before it, within its share of the table, rows going out towards it, and
  its board of words (`seat_boards.rs`) beyond them.
- Fendo (`assets/appearance/fendo.toml`): chess pawns of boxwood and of orange-stained maple, and
  fences of dark walnut (`fences.py`: a slender rail 90 % of a cell's side long, so a square's
  corners show between the fences round it). The fences are the walls the position's view gives
  (`ext.view.walls`, pairs of neighbouring squares, as Bingle's page draws them for any game
  whose rules are written in Go), so any game with walls in its view gets them; one that has
  just appeared drops in. Each seat's pawns in stock stand beside the board at its right hand,
  as Tak's stones do, counted by the view's `stock` counter (`[supply]`: the reserves do not
  say), and a click on the player's own takes one (the `add` choice), which waits over its
  place; a click on a square, or a square clicked at once, adds it there. The fences never run
  out, so they are heaped in one bowl that both players take from, beside the middle of the
  board's side (beyond the other seat's pawns there), where it reads as shared. Once the piece
  has moved, the fence is taken up by itself (`auto_take`: once nothing but a fence may follow)
  and waits lifted over the bowl, as a stone taken from one does; to leave the piece
  where it stands, it is picked up and the bowl clicked. The sides of the piece's square the
  fence may go on are lit; the one the pointer comes near shows a see-through fence (in place of
  its light), and a click anywhere on the board puts it there, carried and set down. The wheel
  goes round the sides as well (`play::SideAim`), the camera leaving it alone. Nothing is shown
  under the pointer over an empty square before a pawn is taken: a stone there misled (the
  selection does not say what it adds); with a pawn in hand, a see-through pawn.
  Which action builds on which side is the look's (`[fences] sides`: the API names the actions
  but not their sides). The panel's fence buttons still work.
- Games of placing a stone (Go, Gomoku, Pente, Meridians, Hex, Havannah, Mycelium, Othello,
  Yavalath) play alike: each seat's stones in a turned bowl beside the board (Othello's discs
  excepted, below) (the looks:
  `points.toml`, `hex.toml`, and `stones.toml` for the rest, slate and shell, and jade for
  Mycelium's green), and on the player's turn a stone waits lifted over the player's bowl,
  bobbing, with a see-through stone on the point or cell under the pointer; a click carries it
  there from the bowl. This is the default for any game whose every click places one stone
  (`Turn::auto_hand`: the same choices before one click, nothing after, nothing moved), look or
  no look; with no bowl nothing is held, and the see-through stone alone shows where a click
  plays. A pass or a swap stays on the panel. Which games have bowls is each look's: the
  definitions do not say which games are of this kind (two have their rules in Go and name no
  placing action).
- Courtfall (`assets/appearance/courtfall.toml`): its units are the chessmen, by the piece each
  is in the definition (a Warden is a pawn, an Outrider a knight, an Arbalest a bishop, a
  Juggernaut a rook, the Champion a queen), of boxwood and ebonised walnut. Its terrain is what
  the position's view tints each hex with (`ext.view.tints`, a key of the legend by position,
  as Bingle's page colors them), drawn as the look's `[tints]` say (`tints.rs`): Overgrowth,
  Mire and Hazard as hexagonal tiles of teak stained green, blue and red (`tiles.py`: a tile a
  little narrower than a cell, so the board's lines show round it, 2.4 mm thick), laid on the
  hex, lit with it while a click there would be taken, the units standing on them; the Eye as a
  dot of ink stamped on its hex. A key the look does not name (the deployment zones) is not
  drawn. During the draft the tiles still to lay (the view's `tiles_left`, `[stock]`) wait
  beside the board to the first seat's left, a column of each color, each tile the size of the
  board's. On the player's draft a click on one takes it up (`Turn::take_to_place`): it
  is lifted over its place in the column, bobbing, as Fendo's fence waits over its bowl, and only
  the hexes that tile may go on are lit; over one of them the tile is shown there see-through, in
  place of the hex's light, following the pointer from hex to hex; a click on one of them makes both of the selection's
  gestures (the hex, then the tile, as Courtfall's selection has them) and the tile is carried
  down onto it, solid, until the move is played; a click on another hex leaves it in hand, and
  another tile clicked takes its place. Chosen the old way (the hex, then the tile's button on
  the panel), it is carried there from its column. Every tile is cut from the same place in the wood: one grain for all,
  for now. Any game whose view tints positions or counts a shared stock gets the same from a
  look of its own.
- **A bag the pieces are drawn from** (2026-11-29; `[bag]`, `supply.rs`): a game whose seats
  draw their pieces at random through the turn starts each with none, so nothing stood at a
  seat's side for them (a supply was only what a seat starts with). A look with a bag has a
  cloth pouch standing beside the board to the first seat's left, clear of any supply there, tied closed with a
  drawstring (`models/bag.glb`, `bags.py`: its `cloth` and its `cord` each a material of the
  look's), and each seat's supply is then a **pile of each kind** it starts with none of: lying
  flat, one on another, with room for as many as the look says a seat may `hold` (four), in
  its place in the line whether or not anything is in it, so a kind is always found where it
  was. A piece the position gives a pile that it did not have **comes out of the bag's mouth**,
  small, and is carried over to the pile, one after another (`hand::Route`, as a capture goes
  to its tray), whoever drew it. Only a rise in the position's own count is a draw: a board
  just opened shows what its seats hold where it lies, and a piece whose laying is taken back
  goes back to its pile from the board, not from the bag. The bag is closed and nothing of what is in it is drawn; the
  game's panel counts it where the view does (`ext.view.supply`, each kind's color and how
  many): a dot in each color's paint and its number, under the seats. Nothing here names a game, and
  a look of format 2 cannot say `bag`, so the format is 3.
- **What comes from a bowl, a supply or the stock may be dragged from it** (2026-11-27, #99;
  `drag.rs`), so whatever a click takes up, a press and a move carry, in every game. A press on
  a bowl, a seat's own supply, the bowl of fences or a tile of the stock (each a `drag::Source`)
  becomes a drag when the pointer leaves it with the button down (read from picking's hover
  map, since nothing there is a space): it is taken up as a click takes it, unless it is in
  hand already, and held under the pointer. What already waits lifted over where it came from
  is pressed there too, on itself or on its source (a click on it puts it back, as one on its
  source does); the stone the turn holds by itself (Go's,
  Hex's, Othello's) is carried from its bowl with nothing chosen. Let go over the board, it is
  the click there (a fence goes on the side aimed at; a tile on a hex it may go on); anywhere
  else, or where that click is refused, the turn is as it was before the press, and what was
  taken up goes back. A press and release on it is still the click it was. The
  wheel turns a stone carried into another of its pool. Amazons' arrow is not dragged: a press
  on the amazon just landed would clash with the click there that takes its move back (the
  maintainer). **A Tak stack** is carried whole by a press and a move, as a click picks it up
  whole (`Turn::stack_at`: over its space, then over the last space one was dropped on), each
  stone held as high over the lowest as it stands; the wheel still leaves some behind while
  the button is down. Let go over the next space, it is one drop, as a click is, and what is
  left hovers there (`Carry::Over`) to be pressed and carried on. A sweep that drops a stone on
  every space crossed is not built.
- **Any like piece of a store can be taken** (2026-11-29, #141; `alike.rs`). Where the pieces
  taken from a region are all alike (a pool of marbles in a column of each color), the server
  lists each move once, from one position of the region, and its gestures click that one:
  before, only that piece could be taken. Now a click or a press on another position of the
  same region holding the same pieces counts as that click (`play::counts_as`,
  `Turn::take_alike`), they are all lit with it, and the piece taken is the one that moves:
  the board draws each of the two as the other while the move has that click
  (`Turn::stand_in`). The move sent is the one listed. A region is such a store only while
  everything standing in it is alike and no selection offered puts, aims, passes or takes
  anything there, and the piece named is one a selection moves out of it (not one taken away
  where it stands): so a region of a board's own squares (its edges, a zone units start in,
  the rings the marbles go on) is not one, as the issue asks ("board cells keep working exactly
  as they do now") and its rule alone would not have kept. Another like piece taken while one
  is in hand is taken instead.
- A piece whose moves do not have it clicked (Courtfall's unit, once activated: each of its
  selections says it moves from its hex, and is a click on where it goes, then what it does
  there) is picked up by a click on it (`Turn::unclicked_from`, `Turn::lifted`): it is lifted
  over its hex, as a chess piece is, with the sound of a piece picked up, the hexes it
  may go to or act on are lit, and over an empty one it may go to a see-through copy of it
  stands there (none over a unit it would strike or shove: it does not go there). A click on
  one of them moves it, carried from over its hex; a click on it again, or Back, puts it
  down; a click where it may not go leaves it in hand. Its second action starts from where
  the first put it: the board follows the piece the move being built has moved
  (`show_turn`'s `origin`), so it is lifted over where it now stands and carried on from there.
- The game's panel says what the seat on impulse is asked in the server's words, for any game
  whose view says it (`ext.view.impulse`, else `prompt`: Courtfall's "Choose where to lay a
  tile (Overgrowth 4, Mire 3, Hazard 3 left).", "Choose a Court."), as Bingle's page does:
  under "Your move." until the player chooses something (then how to go on from there, as
  before), and under whose move it is for everyone else. A game that says nothing keeps the
  generic hints.
- Commercial games are not shown, even when a server offers them, unless the private folder
  has their look (below, *Private games*; Bingle's ADR 0127). The client may not name them, so
  it asked Bingle to mark them (bingle#260): API 1.8 marks the games a server builds from its
  private overlay `private`, and the client, now requiring 1.8, leaves those without a look out
  of the *New* and *Active* lists, and their tables (`session::public`). A public server marks
  none.
- A board's lines are as thick round the outside as between its cells: the darkened layer under
  the cells is grown by a cell's margin, since round the outside only one cell's margin made the
  line (half as thick). The cells stand only 0.3 mm proud of the lines, not 1.2 mm: the deeper
  trenches between cells were darkened by shadow and ambient occlusion, so the lines round the
  outside, walled on one side only, still looked thinner. A points board's thicker edge lines are
  a Go board's, on purpose.
- Sounds as a seat is played (`sounds.rs`), the same for every game by default (made for
  Amazons first, and the default for now); a game's appearance may give any of them another
  (`[sounds]`): a piece picked up, a piece set down (when a carried piece touches the board, or
  as one is placed or an arrow shot), and the move sent. A light tap of wood, a soft thump with a
  quick decay (a die dropped on felt; a ringing clack of wood on wood was too much), and a soft
  key press on a well-lubricated mechanical keyboard as the move is sent (two marimba notes were
  too much). The game's end, for the player's own seat, as it happens (not a game opened over):
  a crowd's short cheer as it is won, with applause, or a groan as it is lost (a loss with every
  seat too); a draw is silent. The crowd is synthesised as the rest are: a score of voices of
  their own pitch and start, each a glottal buzz through a vowel's three formants, gliding
  ("eh" to "ah", rising, for the cheer; "aw" to "oh", falling, for the groan). Only the
  player's own; the opponent's moves are silent for now, but for what they capture.
  With `--no-audio-devices` Bevy's audio plugin is left out, so such a run (an agent's, a
  screenshot's) opens no speaker; before this Bevy opened the default output at every start.
  This way of picking up and moving pieces is the desktop client's for every game; the headset
  may want another.
- Texture resolution, judged on the GPU: walnut at 4K against 2K was not worth four times the
  memory, so the woods stay at 2K. Oak was tried and left out: its open grain caught too much
  glare.
- The appearance file (`appearance.rs`, decided: TOML): per game id, the pieces' model, what each
  seat's pieces and rim are made of, and each seat's paint (in the panels, and shading its
  cells; `colour` until format 2 of the file). Hex's: slate and clamshell stones (the shell a
  little translucent), the slate side's rim stained ebony and the shell side's in maple.
- **The paint contract** (ADR 0154, decision 4), which a test holds every shipped look and the
  standard look to (`paint_contract.rs`). Within one game: the paints of all its colors can be told
  apart, and the order of lightness is kept (`white` the lightest of the game's colors, `black` the
  darkest). A new look's author reads it so: a seat's `paint`, the `tint` of the material of its
  pieces, what that material looks like (its texture's average times its tint), and the rim of a
  goal, each on every wood the board may be made of, must differ in OKLab by at least 0.08 between
  any two colors of a game, and `white` must be at least 4 L* lighter than every other color
  (`black` darker). The colors of each game are a short table in the test (`GAMES`): a game
  an appearance file names must be in it. A seat's `paint` is the dot beside its name, so it is
  also held within 0.1 in OKLab of what its pieces look like on each wood (`MAX_FROM_PIECES`): a
  veined stone's average need not be met, but a dot clearly paler, darker or of another hue
  than its pieces fails.
- As built. JPEG textures get mipmaps and a repeating, anisotropic sampler when they load, and
  each material using one is built again (Bevy does not rebuild a material when its image
  changes). Bevy's `jpeg` feature is the only new code (zune-jpeg). PCSS soft shadows were left
  out: they are behind an experimental feature, noisy and costly; TAA's filtering does enough.
- A model for each kind of piece (2026-11-21). An appearance file names a model for each piece
  id, how it `stands` (a stone lies loose; a turned piece upright; a block square to the board,
  a quarter turn any way, and as a hand sets it down, up to 5° askew and 1.3 mm aside of the
  middle each way, so the blocks of a stack do not line up; a piece with a face looks across
  the board from its seat's side) and,
  for a piece that is nobody's, a material of its own. A kind it does not name is the generic
  stone. A piece is stood by its model's foot, and what is on it in a stack is raised by its
  model's height, both read from the model's file, so a stack may be of several kinds: Tak's
  flat stones under a wall or a capstone. Or by less, where its look says (`rests_at`, format 5):
  a cup with a hollow a ball sits in, the ball raised to the hollow's floor, at rest, carried
  and dragged alike. **A look may say how large a piece is** (`size`, a number from 0.3 to 3
  against its model, format 6; anything else is a problem of the look): one model for a small
  piece and a large one. Its size is read in one place (`PieceLook::scale`) and is in every
  number the board keeps of the piece (`PieceKit`: its foot, its height, where what stands on
  it rests, its box), and in the scale it is drawn at wherever it is put (`Kit::drawn`), so
  nothing is scaled in one place and left at the model's numbers in another: the room it
  takes in a seat's supply, the pile it makes there, how high what stands on it is put, the
  box a click is found on, the light round it on a point, the see-through copy where it would
  go, the arc over the tallest piece, a disc's lift as it turns over, the showcase. `rests_at`
  is said of the model as made and is as much higher on a larger piece, so a look written for
  a model stays right. A piece in hand is lifted over where it rests as far as any other (a
  stack in hand of several sizes keeps together); carried, it goes across as high over where
  it is put as it is large (`hand::travel` reads how large it is drawn). A tray's squares and
  a position are no larger for it: a look that makes a piece larger than its cell has it
  overhang there as on the board. A seat's marker (`[markers]`) takes a piece's model and has
  a size of its own. A color word no seat plays may have a look too (the
  pawn that is neither side's in Fist), and one with none still gets a color. The move being
  built shows the piece it would put down (the selection's `piece`, or what stands where it
  moves `from`), and nothing over a position a click would only pick a piece up from.
- The pieces, made by the pipeline:
  - **Chessmen**: king, queen, bishop, knight, rook and pawn of the usual pattern, the king
    46 mm tall for a 28 mm cell. Five are turned from profiles; the knight's head is an outline
    of its side given a carved head's thickness. Pale and near-black wood. Chess and its
    variants (Chess960, Crazyhouse, Antichess, Atomic, Alice: `chess.toml`) are played with the
    whole set on Amazons' chessboard of walnut and maple squares, a king in check stamped red on
    its square (the view's `check` tint). Alice's two boards are two boards side by side, each
    its own slab, inlay and coordinates, a cell's width and a little table between them: the
    server lists each board's positions from API 1.14 (`boards`, bingle's ADR 0148), and
    `Layout::of` sets them apart, each as large as one board alone. A game on several boards
    needs nothing of its own in the client. Breakthrough (pawns), Amazons (queens on a checkered board, and a red checker for an
    arrow), Brandubh (pawns and a king) and Fist (the whole set, its ownerless pawn a queen of
    green copper) are played with them.
  - **Checkers**: a wooden draughtsman with a milled edge, stained red or black; a king is two.
  - **Tak**: a square block (a flat stone) and the same block on its edge, corner to corner (a
    wall), in pale and dark wood. Its capstone is the chessmen's pawn, in the same wood (the
    maintainer's choice, over a capstone of Tak's own that was made and dropped).
  - **A playing card**: a blank one of the usual size with a place on each side for a picture
    (a JPEG or a PNG of 5 to 7), and a back to give it until a game brings its own.
  - **The usual deck's faces**: a PNG for each of the 52 cards of spades, hearts, diamonds and
    clubs, ace to king, drawn by the pipeline with no picture to start from (`card_faces.py`):
    the rank and suit in two corners, the suit as many times as the rank counts in the places
    cards have them, and for a court card a crown, a coronet or a plumed cap in a frame, twice,
    so it reads the same from either end. The client finds one by the suit's symbol and the
    rank's label as the server gives them (`props::standard_face`), so no game is named. With
    them, the 16 a deck numbered from 1 to 13 has where the usual one has its aces and courts
    (2026-11-25): a 1, an ace with 1 in its corners, and an 11, a 12 and a 13, each its figure,
    large, between two suits, since that many suits are not counted at a glance. 1.3 MB
    together. No jokers: no game deals one yet.
  - **A die**: six sides, pips hollowed out, turned to show a number (`props::die_showing`).
  - **A two-sided disc and a ring** (2026-11-23): a disc 15 mm across, light on one side and
    dark on the other (its parts `light` and `dark`, each a face and half the edge), shown
    either side up by turning it over (`props::disc_shows`); and a ring 25 mm across and 7 mm
    tall that a disc lies inside, in a seat's material. Made for the games played with rings
    and markers that turn over; their looks (and the game itself, a private one) come later,
    from outside this repository (decision 2). Generic ivory and near-black for now
    (`look::disc_light`, `disc_dark`).
  - **Reversi's discs** (2026-11-23): the same disc 24 mm across (`disc_large.glb`), to fill a
    28 mm square. A piece's look may give it two sides (`sides`, the material of each of its
    model's two parts, and `up`, which side each seat's lie up); the board draws any piece of
    such a kind, wherever it is made, as its upper half and a child for its lower
    (`board::dress_sides`, after everything that makes a piece), the halves' materials swapped
    for a seat whose second side is up, since the halves are each other's mirror image. A disc
    that changes hands is the same disc turned over where it lies (`sides.rs`): raised, half a
    turn away from the move played, and down again, each further from the move a little later
    than the one before, with the soft sound of a capture as each lands. No bowls: a heap of
    stones would not do for discs, so no disc is held: the see-through one under the pointer
    shows where a click plays.
- A patience's cards are drawn (below); no game's dice, discs or rings yet. `props.rs` holds how
  these models are read. `--showcase` lays every piece model, the discs and rings, the dice and
  some cards on the table,
  to look at an asset in the client's own light; `--card-face` and `--card-back` try a picture
  on a card, and `--view` takes a place on the table to look at.
  `--models NAME[,NAME...]` (`model_view.rs`) shows only what is named, to look at one model
  closely: the showcase shows everything, small, behind a clock and blurred by depth of field
  from near. Each name is a piece's in a look or a model's file, `NAME@SEAT` one seat's, drawn
  by the showcase's own `stand` (materials, seat parts, size, clips) with its look's line; in a
  row on black, in the plain table's light and nothing of the table (`Environment::bare`, an
  environment in no file, chosen for the run and never kept); the camera frames them from in
  front and may come to 2 cm (`camera::Closest`), with `--view` measured from their middle. An
  unknown name stops the run before a window opens, with the names there are. In a script's
  run the pointer is not drawn (`cursor::NoPointer`).
- Cost: 3 MB of models. A chessman is 3,700 to 6,500 triangles, a checker 5,000, a die 2,900,
  a disc 3,000 (3,900 the large one) and a ring 4,600;
  a board full of them (Fist's thirty) is over 100,000, and held the display's 60 frames a
  second on the maintainer's GPU. Not measured on the Steam Frame.
- Open:
  - **Pictures as SVG.** The client reads JPEG and PNG (Bevy does), not SVG, and Bingle's page
    draws its cards as SVG in code. To put an SVG on a card it must be made a picture: ahead of
    time, by a tool the pipeline does not have (Blender's own import reads filled shapes, but
    no text and no strokes), or in the client by a rasteriser such as `resvg`, a dependency to
    weigh. Not decided.
  - A card with no picture: a card of the usual deck now has one. The generic face of any
    other card, drawn from what the server says it is (its suit's symbol and its rank), still
    belongs with card zones; so do a table's card sets (Bingle's ADR 0085), whose art is each
    client's to draw.
  - The court cards are plain: what a rank wears, not a figure. Whether they want figures, as
    printed cards have, is the maintainer's to say.
  - A board of squares is plain wood: light and dark squares, where a game is known by them
    (draughts), would be an appearance's to ask for.
- **Next**: the maintainer's eye on it, on the GPU; pictures on these games' cards in the main
  screen; then the card zones of games that are not a patience.

### The main screen and the escape menu (UI basics)

- The list panel is now the main screen, laid out as the web page's home: the server's status
  above, then tabs (*Games* and *Global Chat* (#199); *Puzzles*, *Ratings* and *Tournaments* are shown
  greyed until they are built), and in *Games* a toggle between *New* and *Active*.
- *New* is the web page's gallery: a card for each family (`families.rs`), with its picture, its
  title, its marks (*Prototype*, else *Beta* while the default member's `version` is below 1.0,
  and *Tutorial* when a member has one; `version` and `tutorials` are API 1.6's, so no new
  schema) and how many play it ("2–4 players", every member counted). A card opens the game's
  setup in place of the cards (*← All games* returns): a larger picture, the members as chips,
  the description, and *Play a bot*, *New game…*, *Watch two bots* (*Watch bots…*
  at a larger table: the form, with a bot in every seat) and *Find games* (which shows
  *Active* filtered to the game).
- *Active* lists every unfinished game the server lists, with a line under each (`2 seats · Black`:
  the seats, and the color of the seat to move, or `2 seats · 1 free` while waiting). A game the
  client has a seat in (API 1.26's `GET /me/games`, a guest or an account alike) says *Resume*;
  the *My Games* filter narrows the list to those and adds the ones the server's list leaves out,
  and keeps the free-seat and *Find games* filters as they are (those games are left out while
  either is on). Finished games are not listed.
- A card's picture is the game in play, drawn by the client (*The games' pictures*, below,
  2026-11-28, #68). Before that it was the appearance file's (`[card.pictures]`), which only Go,
  Gomoku and Pente had (a board the pipeline rendered); that key is now the picture of a game the
  client does not draw.
- In a game, Esc opens the escape menu (`escape_menu.rs`): *Resume*, *Main Menu* (as the game
  panel's *Back*: the game goes on at the server), *Settings*, *Game Options* and *Profile*
  (greyed until built) and *Quit*. It covers the window, so clicks reach neither the board nor
  the panels, and the move keys and the camera stand aside. A text field with the keyboard is
  let go of by the first Esc. Backspace now takes a gesture back, which Esc did before.
- *Settings* is built (2026-11-23): fullscreen or a window, and the resolution (`display.rs`),
  kept in `config.toml` (`fullscreen`, `resolution`). Fullscreen is the default (decision 14).
  Esc on *Settings* goes back to the menu. Its *Graphics* page (decision 16) has a row for each
  effect and the frame limit. A row for the chess clock (`chess_clock`) followed (#73), and one
  for the pace at which moves are shown (`move_pace`, `pace.rs`; #145, Bingle's ADR 0178: the
  page's values).
- Found while building it: the interface is blended in linear light (the cameras are HDR), so a
  faint white over the dark panels shows much lighter, and a nearly opaque panel much more
  see-through, than the same colors on the web page. The new parts use opaque colors.
- The pointer is the client's own (`cursor.rs`), never the system's cursor, which some
  platforms showed again now and then while it was meant to be hidden under a piece in hand. It is
  an arrowhead of brushed metal (decision 38), over every panel, its tip the hot spot. It is
  hidden while what a drag holds is in its place. A drawn pointer trails the system's by a frame;
  it is not drawn in a headset, whose pointers are rays. The table says whether a click would do
  something (`play::click_takes`, and `card_table`'s), from the server's legal selections, as a
  click would: the free camera and a controller's ring go by it.

### The login screen

- The client starts on a login screen (`login.rs`) rather than connecting at once: the server's
  address, the sign-in's username and password (and a second factor's code), *Log in*,
  *Continue as guest*, an optional guest key, and *Auto-login*.
- The address is checked when the player leaves its field, presses Enter in it, and at start:
  the network thread switches its session to it (`use_server`) and reads `GET /api`, with the
  same version check as connecting, and who the kept session is there (`Request::Probe`). The
  light beside it: green (usable), yellow (a Bingle whose API and the client's do not go
  together: either is out of date), red (nothing usable: not there, not Bingle, a bad address,
  or a certificate not trusted, which can be trusted there by its fingerprint). No guest key is
  made to look.
- *Continue as guest* ends any account's session kept for that server, then takes the guest
  key typed once the server says it knows it (a key it does not know is refused, and the kept
  one stays), else the kept one, else a new one. A kept session still good on the server is
  offered as *Continue as <handle>*.
- *Auto-login* (`auto_login` in `config.toml`) goes straight to the main screen at the next
  start, with the session token or guest key kept in `keys.toml`. **No password is ever kept**:
  an account's session is what lasts. Options that act on the server at start (`--watch`,
  `--play-bot`, `--new-game`, `--friends`, …) go straight in too; `--sign-in` shows the login
  screen whatever the config says. An address the player typed is remembered once in.
- Esc's menu is now also on the main screen (*Main Menu* greyed there), with *Logout*: out of
  any game, the account's session ended, auto-login turned off, back to the login screen with
  the username filled in. *Sign in* on the main screen goes to the login screen too; its old
  form on the list panel is gone.
- The escape menu is the home of what stood on the screen beside the table (2026-12-14, the
  maintainer's asks): nothing stands along the window's bottom now but the game's own (the panel
  of actions, a hand of cards), which keeps clear of the column on the right.
  - *Game Options* (on the main screen too, as the rows were: the place stands behind it): *Place*,
    with *As the game suggests*, which leaves it to the game's look again; *Board*, the woods;
    *Coordinates* and *Legal moves*, whose keys C and L still work.
  - *Settings*, *Key Bindings*: every key and gesture the client reads and what it does, grouped,
    in place of the line of hints along the bottom; in a headset, the controllers' too. A test
    keeps it to what the code reads. In two columns where the window has room, so the whole page
    shows in a 1280×720 window; where it has not, one, scrolled. Every page's *Back* stays in
    sight under what scrolls.
  - *Profile*: who plays, an account or a guest; for an account, *Friends*, a page of its own with
    the friends panel and a conversation (`--friends` opens it), greyed for a guest with a word
    why. On the screen only small notices stand for them, in the corner at the window's bottom
    right, under the column (at first at the top right, left of the column, where they covered the
    right end of a battle's card, its last step, in a 1280×720 window; nothing else stands in that
    corner, the panel of actions and its plaque keeping left of the column, and nothing at the top
    middle is under them now): a ringing call (*Answer*, *Decline*, then the call's own controls),
    over the menu too (at the column's head then, which the menu dims: its *Key Bindings* reaches
    the window's bottom corners, its *Back* along its foot), and one quiet button saying what waits
    (invitations, friend requests, messages) that opens the page (not while the menu is open: its
    *Profile* says it).
  - *Resign*, in a game this client plays while it is played, asks first (as the game panel's,
    which stays); the menu closes once the game has ended. In a game the menu is headed by its
    name and room code, with *Copy* (Bevy's clipboard).
- **Esc in a field gives the field up and does nothing else** (2026-12-14), in every field of the
  client's (the friends' and a conversation's, the chats', the login screen's and the
  sign-in's, and what a headset's keyboard types into); the next Esc opens the menu or goes back
  a page. Bevy's field lets go of the keyboard by itself on Esc and passes the key on, so the
  menu, a moment later, saw no field and acted on the same Esc: the key is taken from the keys
  in one place before the field is told of it (`escape_menu::escape_gives_up_field`), so nothing
  after sees it, while the field is still told and lets go; a headset's menu button lets go of a
  field first in the same way.

### Environments: where the table stands

A place to play in, in place of the plain table: the player's own choice, which the server knows
nothing of (decision 9). First draft, for the maintainer's eye.

- An environment is a file (`assets/environments/<id>.toml`, `environment.rs`): its model, its
  sun, its sky's light and what is seen behind everything, its mist, the camera's exposure and
  reach, cushions, and the materials its model's parts are named for. The plain table
  (`room.toml`) is one too: what `scene.rs` had as constants is now its data. `scene.rs` builds
  whichever is chosen and takes the last one down. The table top stays at y = 0 with its middle
  at the origin, so boards, pieces and the camera know nothing of where they are.
- *Place* (stopgap buttons, with the woods; since 2026-12-14 the escape menu's *Game Options*,
  where *As the game suggests* leaves it to the game's look again) chooses; `environment` in
  `config.toml` keeps the choice, `--environment` chooses for a run, and `--view` puts the camera
  somewhere for a picture.
- **The garden** (made anew 2026-12-28): a low walnut table on four and a half tatami mats, on a
  platform of hinoki in a yard 13 m across, on a terrace high among the clouds. Nearly half of the
  yard is a pond that goes in under the platform: river stones all round it, lilies, lotus, iris and
  horsetails in it, sixteen carp, and what stands behind it given back in its surface. Nearly a third
  is a rock garden, raked gravel and rocks and nothing that grows. What is left is a bank of moss,
  planted close: a maple in autumn between the table and a low sun, so its shade falls across the
  board, a pine clipped into clouds, bamboo, clipped shrubs, azaleas, camellias, ferns and sedge; a
  stone lantern; and a stone basin fed by a bamboo spout. A bamboo fence, and beyond it only sky.
- A cushion lies on the floor for each seat of the game (two when there is none), the first on
  the player's side and the others evenly round the table.
- Games of stones keep them in bowls (`bowls.rs`): an appearance file's `[bowls]` puts a turned
  wooden bowl at each seat's right hand, by the board's corner, heaped with stones in that seat's
  material. Go, Gomoku, Pente and Meridians have them, on the plain table too. Only to look at.
- How it is made (`assets-src/README.md`). The garden is modelled by a script (`garden.py`) and
  exported as one glTF file with no materials; a part's material is a name, which the
  environment's file gives a look, read by the client and by Cycles alike. Everything is made in
  code but the rocks (a scanned CC0 set, made lighter). The trunks and limbs of the trees and the
  stones round the pond are shapes in Sculta (`assets-src/sculta/`); the leaves are cards, each with a
  spray of leaves modelled one by one and rendered from above (`leaves.py`), lit as the round of their
  crown is and darker the deeper in it they lie; the gravel's furrows are in its texture and the
  mesh's mapping bends them round the rocks.
- **It moves.** Leaves tremble and boughs swing in a light air (`leaves.rs`, a place's `sway`). The
  water is a shader (`pond.rs`, a place's `[[waters]]`): ripples, rings where the thread falls and
  where a carp turns, the web of light on the bed, the stones dark where they are wet, less seen the
  deeper it is; it gives back a picture of what stands round it, made with the garden's light, and the
  sky as it is. The clouds have a body (`clouds.rs`, `[sky.clouds]`): marched by a compute shader into
  a cubemap a little at a time, once for both eyes of a headset.
- **A headset's sky was white** (found and fixed 2026-12-28): Bevy leaves a skybox to be toned with the
  whole picture, which a camera with no high dynamic range target never is. `backdrop.rs` draws it toned.
- Its light is made from the garden itself: Cycles renders all round from just above the table,
  under the same sun and sky as the client's, and that panorama is filtered into the cubemaps as
  the room's photograph is. So the board is lit by the maple's red and the moss's green as well
  as the sky, and a stone reflects the garden. What polished things reflect is dimmed to under
  half (a polarising filter): under an open, misty sky a lacquered board was veiled in white.
  The sky is a photograph with its sun clipped out, since the client's sun is a light of its own.
- Daylight needed an exposure of its own (EV 11.8, against a room's 9.7), four shadow cascades
  reaching 30 m where the room has two reaching 4 m, and a smaller aperture, so the garden is
  seen and not only the board. The camera goes back 2.2 m at most there, under the maple's
  boughs. (Since the yard is smaller, 2026-12-28, they reach 18 m.)
- Cost: about 272,000 triangles in 165 meshes, where the garden before had 117,000 in 77. Measured
  2026-12-28 on a laptop's RTX 5080 in a window of 2560 × 1440 with MSAA and no bloom, which is the
  nearest a window comes to a headset's eye: 4.1 ms of the GPU's time a frame looking over the pond,
  6.4 up at the trees (3.4 before) and 7.5 into the maple. The clouds are 0.4 to 0.5 ms of it, once for both eyes,
  and the shadows about 1. **Not measured in a headset**, whose two eyes have more pixels than that.
- Not built: leaves falling through the air, a deer-scarer; settings for the hardware (how far
  shadows reach), which wait for more environments to measure (the effects are in *Settings,
  Graphics* now: decision 16); a light in the lantern after dark.
- **The sanctum** (2026-12-12), for games of horror, war and mystery: a vaulted stone room at
  night, a round table on a dais under a ring of candles hung from the vault, whose spot of light
  the board lies in, as bright as on the plain table; stools for the seats, old flagstones, two
  sheets of mist drifting apart over the floor, tall cases of books, a tomb, a door, four
  candlesticks and two braziers whose flames waver (`flicker`, `flames`: the light and the
  flame's glow together), and cold moonlight through a high window, falling on the floor beside
  the table and seen in the air under it. Made as the garden is (`sanctum.py`,
  `sanctum_surfaces.py`, `sanctum_light.py`): scanned CC0 flagstones and ashlar, the books, the
  window's leading, the mist and the moonbeam drawn in code, and its light from Cycles under the
  same lamps as the client's (`[[lamps]]`, new in an environment's file: a point or a spot, its
  shadows as *Graphics* chooses). A card's picture is lit by its strongest lamp
  (`Environment::key_light`), as the board is.
- **Its hearth** (2026-12-22, `sanctum_hearth.py`): a great fireplace built into the north wall,
  across the table from the player, where the door was (that is behind the player now): a breast
  of the walls' ashlar, a low pointed arch between two columns, a mantel with candles, an eye and
  its feelers carved over the arch, iron dogs and charred logs, and a fire that is jade green and
  goes out in violet. It is what the place's crackle is the sound of; the loop is still one
  recording heard from nowhere in particular, since the fire and the wind are mixed in it. The
  fire is the flame material (`flame.rs`) drawn another way: on a piece a flame is inked, which
  in a room looked like cut paper, so a material of the place that burns is drawn as light
  (`airy`, `Toons::add_to_place`). Two lamps are its light, with no shadows: a small one in its
  mouth for the stone round it, and a wide cone into the room, which does not reach the shelves
  beside the breast (a light with no shadows shone through their sides). Both hang lower than the
  table's top, so none of it falls on the board.
- **The tomb's candles and books** (2026-12-26, `sanctum_books.py`): old books lie on the tomb under the
  west window, a pile laid down anyhow and a smaller one, and between them a great one open at two leaves
  of writing in no alphabet, round a sign. Their shapes are Sculta's (`sculta/old_books.sculta`), their
  leather one picture in three tints. The candles there had flames and lit nothing: they stand in three
  groups about the books now, each with a lamp at its tallest wick, which reaches the wall behind and the
  floor before the tomb and nothing of the table. Every candle's flame glows as the hearth does: the
  material was `unlit`, which leaves its `glow` out, so it was a dull yellow and never wavered.
- **Its books flickered** (fixed 2026-12-22) because they stood in one another: every spine is in
  the shelf's one plane, and a leaning book was turned into the one it leaned on, and each book
  of a pile was laid by its own thickness and not by those under it. Faces in one plane that look
  the same way and overlap are drawn as far away as each other, so which is seen changes with
  every frame. A leaning book now leans on the other's edge and a pile is stacked; the cases'
  cornices, sides and backs overlapped so too, and no longer do. A book lying flat also had its
  spine's whole height squeezed into its thickness, gilt lines too fine to hold still: its spine
  is turned now, as the book is.
  `nothing_in_the_sanctum_flickers` (`environment.rs`) finds any such faces in the model that an
  eye in the room could see.
- **Its pedestal and seats** (2026-12-21, `[environment] pedestal`, look format 60): a game that
  lays nothing beside its board may have it stand on a pedestal of carved stone as large as the
  board's own slab, an eye in its front and tentacles up its corners, carved of the same stone,
  with no table round it; and a seat of that stone at each player's side of the board, where their
  emblem lies and turned to it, its back a living tentacle in that player's color. The place's
  file says which nodes they are and
  what they stand in place of (`[pedestal]`, `environment::Pedestal`); a place without one keeps
  its table. The board says how large its slab is and where the players sit
  (`environment::BoardStand`, set by `board::build`), and `scene::furnish` stretches the one
  pedestal to that and lays the seats. A seat whose back stands between a camera and the board is
  not drawn while it does (`scene::clear_the_view`): looking low across the board from one's own
  side shows the board. Other games there keep the round table and its stools, since cards,
  bowls and trays lie beside their boards.
- **Who sits there, and the floor** (2026-12-22, `[environment] inlay` and `sitter`, look format
  66, `sitters.rs`): a look may lay a piece of its game in the floor under the pedestal, as wide
  as the dais, whose light goes over to the color of whoever's turn it is; and seat a figure of
  its own in every seat but the player's, made sitting, in that seat's cloth. It breathes, and
  each at moments of its own (9 to 26 seconds apart) plays one of the clips the look names.
- **The seats live** (2026-12-22, `[pedestal.alive]`, `limbs.rs`): the limb at each seat's back
  sways a little all the time, and every few seconds does one of six things: draws its tip in,
  lifts it and tastes the air, leans round one side of whoever sits there and then the other,
  swallows, flexes its suckers one after another, or stirs its roots. No two seats keep time, and
  none does the same twice running. It is wet: a film of slime creeps down it in rivulets that
  the lamps glint on in hard strokes, strands and films of slime hang between its tip, its neck
  and the stone and are drawn out as it moves, and drops gather, stretch their threads and fall.
  The place says all of it, so no look has to, and it needs no format. The pedestal's own
  tentacles, for a while green and wet as these, are carved stone again (the maintainer's
  choice): what is alive is the player's, and the board stands on stone.
- **Room for every seat** (`Stand::larger`): where the seats round a board would stand into each
  other, the board and its pedestal are larger against the room, by as little as clears them. The
  board is the measure of everything on the table, so it is the room, its seats and its lamps
  that are drawn smaller about the table's top, the lamps' power with the square of it, and the
  light on the board is the same.
  **Every camera sorts the lamps from 0.1 m on** (`scene::FIRST_SLICE`, 2026-12-24): Bevy cuts the
  view into slices of depth from 5 m to the farthest any lamp reaches, and near a board of ten or
  eleven seats, in the room at its smallest, none reached 5 m. The slices were then nothing deep,
  no lamp was found, and the board was black until the camera went back.
- **A game's look may suggest it** (`[environment] suggests`, look format 37; decision 9's
  amendment): until the player chooses a place, a game whose look suggests one is watched there,
  and the plain table comes back when it is left.
- Cost, on the maintainer's GPU (an RTX 2080 Ti, 1280×720 under gamescope, every effect on,
  a game of four seats on a picture board): about 32,500 triangles in 51 meshes, 1.9 MB of
  textures and 2.5 MB of light, seven lamps of which the candles' ring alone casts shadows. The
  GPU's work a frame was about 2.0 to 2.4 ms against the plain table's 1.5 and the garden's
  2.2, in the noise of other work on the card: the lamps' clustering and the spot's shadow map
  are most of the difference, the mist's two see-through sheets 0.1 ms. The client grew by 6 MB.
- **Next**: the maintainer's eye on it; then what it says.

### Patience: cards on the table (2026-11-22)

Solitaire and its variants (draw three, Spider of one, two and four suits, FreeCell) are
played, from Bingle's patience vocabulary (ADR 0122) and nothing of any one game's: any game
that declares a patience plays the same way.

- A game is played as a patience when it has cards and an action of the kind `patience`
  (`patience::plays`). Its board (one cell) stands aside, and its cards lie on a dark green
  cloth (`card_table.rs`): a row beyond with the stock and the waste, or the free cells, to the
  left and the foundations, or the finished runs, to the right, and the columns below it,
  fanned towards the player, closer when long. The vocabulary names the piles' zones
  (`t1`…, `f1`…, `c1`…, `stock`, `waste`, `done`), so the layout is read from the zones the
  position has: a game dealt whole (FreeCell) shows no stock. Each pile's place is printed on
  the cloth.
- A card's face is the usual deck's (`props::standard_face`, by its suit's symbol and rank);
  one this client may not see lies face down. The waste fans its top three.
- **Click and swap**: a click on a card a move starts with lifts it and the cards on it. They
  hover over their pile, bobbing, and the pointer stays as it is. Each pile they may go on glows;
  the one under the pointer shows them see-through where they would land. A click there puts
  them down and plays the move. A click on the pile they came from, on the bare cloth, a
  right-click or Backspace puts them back; a click on another card that moves takes it instead. A card sent
  home (`to-f`) is shown going to its suit's foundation when the view lists the suits
  (`patience::home`), since the server, not the click, chooses which. The stock draws, turns
  the waste back or deals, whichever is legal; *Finish* is the panel's button.
- **Or dragged** (2026-11-27, #100), by the board's mechanism (`drag.rs`, a `CardPress`
  recorded by `card_table.rs`): a press on a card, the pointer leaving it with the button
  down, lifts what a click there would and carries it under the pointer, held near its edge so
  what it is aimed at stays in sight (`hand::Held`, the pointer itself hidden); the piles it may
  go on glow, and the one under the pointer shows it see-through, as for a click. Let go over a
  pile a click would put it on, it is that click, and the move plays at once (a patience plays
  on a click: the one place a drop sends a move). Let go anywhere else (its own pile, a pile it
  may not go on, the bare cloth, a panel), a right-click, Backspace or the escape menu, and the
  turn is as it was before the press. A press and release on the card is the click it always
  was (every click on a patience's cards and places is one), and cards lifted by a click are
  pressed where they wait, over their own pile, and carried on. A game laid by its look is
  played by clicks as before.
- A game of one seat has *Play* on its setup (`browser::setup_actions`), which makes the game
  with this client in its seat, and it starts at once; *New game* at its end makes another.
- The gestures the view says are drawn on the table (`panel_actions`) are no buttons, and the
  panel says to click where the cards go.
- Cards go where the position puts them by the hand's own carrying, one after another (a row
  dealt, a run off the table, *Finish*), over the piles and down; a card that was face down
  where it came from (drawn, turned up in its column, dealt) turns over on the way.
- Not built: the suit's mark on an empty foundation; lighting the cards that
  move (L lights a board's legal moves, not a patience's); the web page's flight home and
  celebration when a game is won; a themed card set (ADR 0085); a headset's ray pointer is not
  tried. (Bowling Solitaire, below.)
- **Next**: the maintainer's eye on it, and a game played through.

### Bowling Solitaire: a card game laid by its look (2026-11-23)

Bowling Solitaire is not a patience: its rules are written in Go, and a play is pins, then the
ball that knocks them down (`pin-e`, `pin-f`, `pin-g`, `ball-1`). So its look lays it out, and
shared code names no game:

- An appearance file's `[cards]` (`bowling-solitaire.toml`) says where each zone's pile lies
  (in metres, the whole centred on the table by itself) and how its cards lie, the choice a
  click on it makes, which choices are made `together`, and the view's score sheet. Any card
  game may have one; a game with cards and one is laid on the cloth as a patience is
  (`card_table::on_table`), its cards from the view's `table` when the position keeps none of
  its own (`Position::card_zones`).
- The pins are a rack, the back row farthest from the player; the three ball piles stand to
  the right in line with the front pin, and what is out of play is fanned beyond them.
- A click on a pin chooses it, or lets it go, in any order (`card_table::Together`, kept by
  the client, as the web page keeps it); a chosen pin hovers over its place. The ball piles
  whose top card knocks down exactly the pins chosen glow, and a click on one throws it: the
  play's gestures are sent in the order the server lists them (`throw`, `Turn::enter_all`,
  since `Turn` alone takes a pin clicked first as ambiguous when one play reaches it straight
  away and another after another pin). The ball and the pins are carried out of play, and the
  next ball turns up. A click on the bare cloth, or Backspace, lets the pins go. *End this
  ball* is the panel's button.
- The panel shows the score sheet (the view's `bowling`): ten frames with their marks and
  totals, the one being played outlined, and the score.
- A game of one seat is started with *Play* (the patience's work), so it is started from its
  card in the main screen.
- Not built: which pins a ball could take, lit before any is chosen (L); the score sheet's
  strike and spare marks are the server's, drawn as text.
- **Next**: the maintainer's eye on it, and a game bowled through.

### Private games: the private folder (2026-11-24)

The games Bingle builds from its private overlay (ADR 0127) are drawn from a folder of looks
this repository may not hold (decision 2). This repository names none of them, here too.

- **The private folder** is laid out as `assets/` is: `appearance/*.toml`, and any models,
  textures, sounds and pictures of its own. `--private-dir`, else `BINGLE3D_PRIVATE_DIR`, else
  `config.toml`'s `private_dir` names it, else it is a folder named `private` beside the
  program (2026-12-04): a build that carries the private looks puts them there, and a launcher
  that names them is not needed, since the program is also started by a game's link and by its
  own update, which know nothing of a launcher. Its files are read once at start-up and found by the
  same paths as ours (`assets::all`), so a private look names our models (the disc and the
  ring) or its own the same way. A file in place of one of ours is left out, and logged: a
  private look adds to the client, and never changes what another game draws.
- **A private game is shown when the folder has its look** (`Appearances::private_games`,
  `session::public`); without one it stays hidden, as before. The binary is the same for
  everyone. A table of a game made from it with setup options is listed when it is
  (`session::hides`; *Downloaded looks*, below).
- **Its home is the overlay**: `bingle-3d/assets/` in `bingle-private`, beside the server's
  code for the same games, with an asset pipeline of its own there when a game needs models of
  its own. `cargo test` with `BINGLE3D_PRIVATE_DIR` set also checks the folder's looks (they
  read, and name only files and materials that exist), for the overlay's CI.
- **The first** (its look in the overlay) is a game of rings and two-sided markers on a points
  board: the ring and disc models (#48), each seat's side of a marker up and a marker turned
  over where it lies (`sides.rs`), and the view's tints stamped round what stands there. It is
  watched and played from the generic code, with no change to it.
- **Its pieces cut from marble** (2026-11-25): the disc and the ring are flat on top with sharp
  edges, as cut from a slab (Reversi's larger disc stays a turned counter), and the ring has
  a second part, `trim`, a band round each edge of its top. Two polished marbles, white and
  black, are the pipeline's (`minerals.py`), each seamless so that a piece mapped in metres
  is cut from it at its real size. A material may be a metal (`metallic`), and **a seat's
  look may give a part of its pieces' models a material of its own** (`seats.<word>.parts`):
  the look trims one seat's rings with polished gold and the other's with polished silver. A
  part that neither the piece's look nor its seat's names is drawn in the piece's own
  material, so a model that gains a part is whole under a look written before it had one.
  Every piece of one kind is cut from the same place in the marble (a model has one mapping),
  told apart only by the way each is turned.
- Not built for it, and generic when they are: a count of
  the view's in trays (they follow `GameInfo.counters`); what a seat has to place at setup
  beside the board when nothing counts it; and the piece shown see-through where a click would
  place it when a selection does not name it (a disc is shown where a ring is placed).
- **What a move turns over** is shown before it is sent: each piece is see-through in the color
  it turns to, as a piece placed is (`board::show_taken`, `Turn::turning`; 2026-11-27). The
  server says which pieces and what color (API 1.20's `converts_to`, bingle#293), so the client
  never guesses: a move may turn over the mover's own pieces as well as another seat's.
- **What a whole move takes off** without a selection capturing it (a piece the end of the
  impulse removes) is shown taken before *Play*, from the position after the move that the
  server sends where nothing is rolled or drawn (API 1.37, bingle#447; `Turn::leaves_off`,
  #144; 2026-11-30). Without that position the client shows what it did before.
- **The second** is played with move cards: each card shows where a piece may go, and a seat
  chooses one of its own, then a piece and where it goes. **Move tiles** (`move_tiles.rs`,
  the look's `[move_tiles]`): each card of the view's is a tile of pale wood beside the board,
  the grid cut into it and its squares stamped in ink (the piece's in black, where it may go in
  vermilion), its name engraved under the grid with the coordinates' glyphs and a seal in its
  stamp's seat's color beside it. Everything on a tile is drawn from the view (its moves, as
  its holder sees them, and its name), so no card is in this repository. A seat's tiles lie in
  front of it, reading from its side, and the side's at the right hand of the seat on impulse,
  which takes it next; the camera frames them with the board. A click on a tile the seat may
  choose (they glow) makes the look's choice and the card's id; the one chosen is lifted until
  the move is played; when the cards change hands each tile travels to its new place, rising
  over the board on the way. The tile and the ink stamp are the pipeline's (`move_tiles`).
- Not built for it: a hint on the tile of where the chosen card would take the piece under the
  pointer, and the tiles in the showcase. (The squares the view tints are its look's stamps.)
- **The third** has no board: tiles laid on the table, which grow as they are placed and moved,
  and climb on each other. **A game with no board** (the look's `[board] on = "table"`, as the
  web page's `style: free`; the API does not say it) has no slab, lines or coordinates: its
  positions are unseen cells on the table, each lit when a click there would be taken, and
  raised to the top of what stands on it, so a climb is lit where it is seen (`raise_cells`).
  The server's field is far wider than play, so the camera, and what stands beside the board
  (the supply), keep to the cells within five of the middle (`table_frame`); the field keeps
  the layout's pitch, so its tiles are a little smaller than a boxed set's. **A piece's own
  parts** (the look's `parts`): its model's parts after the first in materials of their own,
  the same on every seat's piece, as a child of the piece made wherever the piece is
  (`dress_parts`, as `dress_sides` dresses a disc): an engraving's paint in a tile of its
  seat's color. The tiles are the overlay's own models, made by a pipeline script there that
  uses this one's helpers.
- Not built for it: a seat's supply lying face up (it stands on edge, as any flat piece's
  does), and the parts in the showcase.

### Downloaded looks: a game's look from the server (2026-11-26)

A server may offer the look of a game this client does not ship: an install pack carries a
folder for each client, `clients/bingle-3d/`, laid out as `assets/` is, and the server lists and
serves it without reading it (Bingle's ADR 0147, *Every client's files*; API 1.17, bingle#302).
The client fetches it, checks it, keeps it, and draws the game with it exactly as with a
built-in or private-folder look, so one build of the client plays a private game on any server
that offers its look (bingle#303). This repository still names no game: its test pack's look is
for Bingle's own Draughts fixture.

- **Knowing what a server offers**: a game's `clients` (in the list and in its info) name the
  clients the server has files for. A game the server marks `private` is shown when it offers
  this client a look, or the private folder has one (`session::public`). The client requires
  API 1.17.
- **Fetching** is the network thread's (`downloads/fetch.rs`): the index first
  (`GET /api/game-defs/{id}/clients/bingle-3d`), then only the files the cache lacks, each a
  mebibyte at a time by byte range (`If-Range` its hash), so the thread answers everything else
  in between, a download broken off goes on from where it stopped, and one abandoned stops at
  once. A game's whole look is fetched when the player opens it, unless the client has a look
  of its own for it (built in, or in the private folder: how a look is tried before it goes
  into a pack); the game waits to be drawn, its panel says how far the fetching has got, and
  *Play without it* draws it from the defaults at once. What happened in the game meanwhile is
  read again once it is drawn. The list asks, for each family whose look the server offers, for
  its appearance file and its card's picture only.
- **Keeping** (`downloads/cache.rs`): files in the platform's cache directory, each by its
  SHA-256, so a file shared by two variants, two versions or two servers is fetched once; the
  index each server last gave for each game beside them (used when the server cannot be asked).
  The cache keeps 2 GiB, and drops what was used longest ago. `BINGLE3D_CACHE_DIR` names another
  folder.
- **Trust** (`downloads/check.rs`): everything from a server is hostile until checked, against
  the client's own limits, whatever the server's were:
  - each file matches its hash when it is fetched and each time it is read;
  - only appearance files, binary glTF, PNG, JPEG, KTX2 and Ogg Vorbis are taken; nothing else
    is fetched. A look is data and never code: no shader, no script;
  - at most 4,096 files and 1 GiB a look, 32 MiB a model or picture, 8 MiB a sound and 1 MiB an
    appearance file;
  - what a decoder is given: pictures at most 4,096 pixels a side (a model's own too), a model's
    meshes at most 500,000 vertices, no list in it over 4 million, and no buffer or picture it
    names outside itself (which the asset server would follow); a sound at most 60 s;
  - paths keep to a look's folder. A fetched file is found under `downloads/<sha256>.<kind>`,
    never by its path, and the look that names it is renamed to match, so it adds to the client
    and never replaces a file the client ships or another game's. A file a look names (a model,
    a picture) by one of the client's own paths or its private folder's is not taken: the
    client's own is used;
  - a look that cannot be read is left out, as a whole, and logged, and the game is drawn from
    the defaults: one written for a later format, one that does not say its format, one that
    names a file it did not bring (or that was refused) and the client does not have.
- **Drawing**: the look is an appearance file like any other, for the game it came with alone,
  whatever its `games` say (a pack's game ids carry its version), and its card's picture is the
  one it gives that game, or its only one. It may name the client's own models, materials and
  sounds, as a private look does. Of several appearance files in a look, the one that names the
  game is read, else the only one.
- **A look holds for the games made from its game with setup options** (2026-11-29). A game set
  up with options has an id of its own, its base's, `~` and a word for what was chosen (`g~x`;
  Bingle's ADR 0028), and is in every other way an ordinary game; a look named its games by
  exact id, so one for `g` did not hold for `g~x` unless it listed each by hand. Now an id that
  nothing names whole is read as its base's, in one function (`appearance::said_of`) that every
  such question goes through: which look is a game's (built in, the private folder's or a
  server's, and which of a server's several appearance files), what a look says by game id
  (`board.marks`, `card.pictures`), the picture on a card, and whether a private game's table
  is listed (`session::hides`: exactly when its base's look is on hand). Something that names
  `g~x` whole, a file's `games` or a key of one of those tables, still wins for it. **The base
  is read from the id**, cut at the first `~` with something on both sides, as the server cuts
  it (`made_from`): the API has no field for it, and `family` is the base only where the base
  has no family of its own (a size of a game made with the pie rule has the family of every
  size). The look's format does not change: no file is read otherwise than before, but one
  that listed such an id by hand no longer needs to.
- **The appearance file has a format number** (`format`, now 2): a look from a server must say
  it; a built-in or private one may leave it out. Format 2 (2026-11-27, ADR 0154) calls a seat's
  paint `paint`, which format 1 called `colour`; a file of format 1 is still read, `colour` and
  all, and a client that reads only format 1 leaves a file of format 2 out, as it does any later
  format, and draws the game from its defaults.
- **An environment file's `sun` and `fog` say `color`** (2026-11-27); a file written before says
  `colour` and is still read (a serde alias; the file has no format number). `src/spelling.rs`
  fails on the old spelling anywhere else.
- **Tried** against a Bingle built from its main branch with the Draughts fixture pack, marked
  private, and this repository's `tests/pack/clients/bingle-3d/` as its folder
  (`scripts/pack-server.sh`): the game is listed with the pack's picture, and opening it fetches
  its look (jade and carnelian checkers, its own textures) and draws it.
- Not built: fonts or environments in a look; what was refused shown anywhere but the log.

### A server's setup file (2026-11-26)

A Bingle server can hand its players this client and a setup file made for the server and for
whoever asks (Bingle's ADR 0151, bingle#309): which server, and who to be there. A client run
for the first time then starts as that player with nothing to type (#82).

- **The file** is `bingle-3d-setup.toml`: `format = 1`, `server`, and, as the player was in the
  browser, an account's `name` and `sign_in_code`, or a guest's `guest_key`; and
  `certificate_sha256` from a server with a certificate it made for itself. `setup.rs` reads
  it, with no Bevy in it.
- **Found** by `--setup FILE`, else beside the program, which is where a player unpacking a
  build can put it and where the Steam Frame's upload takes it from.
- **Taken into the config store before anything connects**: the server, the name and the
  certificate (a `trusted` entry for the server's origin) to `config.toml`, a guest's key to
  `keys.toml` (and a session kept for that server forgotten here: the file says who to be),
  and `auto_login` on for a guest. An account's is turned on once its code has signed in, with
  what the login screen remembers: a code the server turns down must not leave the client
  going in by itself as a new guest.
- **A sign-in code is kept nowhere.** It is the run's first request (`Request::SetupSignIn`,
  `POST /auth/login {code}`, API 1.18), sent from the login screen: signed in, the main screen
  follows as after a sign-in typed there; refused, the login screen says what the server said,
  with the server filled in. The guest key goes with it as with any sign-in; one the server no
  longer knows is refused before the code is looked at, so the code is then tried alone.
- **Deleted once used up**, since it holds a credential: at once without a code, and when the
  code is spent or refused with one. Not reached, the server leaves the code good, so the file
  stays for the next start. A file that cannot be taken (another format, a server the client
  may not use, a config that cannot be written) is left where it is and the player is told, on
  the login screen too, which now shows the client's notices.
- **Its server is the run's**, whatever `--server` says: the code is good nowhere else.
- **`release.json`** is published with each release (`scripts/release-json.sh`: the version and
  `API_VERSION`), for a server to offer only the builds its API can be used by.
- Not built: a private folder found beside the program by itself. A link that opens the
  installed client at a game is *A link opens the client at a game*, below.

### A card game of several seats: a table laid round its seats (2026-11-25)

The first game with hands of cards that each player keeps to themselves, and the first for
more than two seats, is one of the overlay's (so it is not named here, and its look is there).
What it needed is generic, and any card game of several seats is drawn the same way from a
look of its own:

- **A seat's own view.** A game whose rules are written in Go (`engine: "ruleset"`) may keep
  secrets from a seat, so the server sends everybody a public view of the position, on the
  socket too. A client that holds a seat now reads the position as that seat
  (`/state?player_name=`, as the web page does): when the game is opened, when it is read
  again, and for every event, on the network thread, before the event reaches the table
  (`net::own_view`), so the player's hand is never drawn face down and then turned up. A
  guest who holds several seats (a game played against oneself) plays, and sees as, the one
  on impulse (`Table::yours`).
- **A table laid round its seats** (`Layout::seated`, the look's `[cards.piles.<zone>] seat`):
  a zone each seat has lies in front of its seat, on the seat's own terms (to its right, and
  from the middle towards it), the cloth is round, and the whole is seen from the seat this
  client plays, with play going to the left. A hand `held` is the player's own fanned in
  front of them and tilted up to them, each card over the one to its left so its corner is
  read, and anybody else's **standing in the air beyond the table's edge, its back to the
  table**. A pile `played` (a trick) lies in the middle, each card a little towards the seat
  that played it, as the view's captions say who did. A pile shown `unless` another has
  cards (the trick before) stays where it was played until the next is led, and a card it
  shows is not also drawn where else the position has it. A trick finished by the last card
  stays in the middle (#147, Bingle's ADR 0182, API 1.45): the position's zone that says
  `from` (where its cards were last together) is shown there, every card, the one that took it
  (`taken_by`, the card captioned with that seat's label) lifted and glowing, for the pace's
  gap between two impulses, until the next move is shown, or a click or a key (a click on a
  card of the hand plays it too: what is on the table is the game's own position). Never with
  *At once*, nor at a table the pace does not govern, nor for a table just opened or read
  again; no zone's name or caption is read, so a game needs no entry in its look. A `row` shows what a seat has
  taken. A card the client may not know shows its back from both sides.
- **The moves since the player's last turn** (#146, Bingle's #449 and `docs/ui.md`, API 1.46's
  `reaction`): at a table of three or more seats a seated player sees every move the others
  played since their own last full turn, in the order played, and can have them shown again.
  *Since 2026-12-06 (Bingle's #550, the maintainer's call: the numbers were distracting) the
  marks below are gone: only the last move played on the board is marked, at a table of three
  or more in the paint of the seat that played it, a square tinted darker where a piece started
  and lighter on every other square it touched (a ring on a board of points or areas) (`last_move.rs`, `Table::last_marks`), for a
  spectator too; a pass, a card or an answer to a reaction leaves the move before it marked.
  *Show again* stays, and marks each frame's move the same way. What follows is how they
  were built.*
  The boundary, the numbering and the fallback are the web page's, as built: a move is the
  player's turn when it is theirs, they chose it, and it answered no reaction (`auto`,
  `auto_play`, and the server's `reaction` say otherwise, so an answer to a reaction does not
  clear the marks, after a reload either); only the other seats' moves are marked, numbered
  from one, a move with no square (a pass, a card) taking its number and showing nowhere; with
  none, the last move is marked as before (a table of two, a spectator, a game against
  oneself, a game whose moves could not be read). The marks come from what the moves say
  (`from`, `to` or `path`, `aim`, of every selection), not from comparing positions: the list
  is read once (`GET …/moves`, `moves.rs`, which #197's history reads too) and each move
  shown joins it (`Table::moves`). Each marked square has a ring in the seat's paint and a
  plate with the number, its rim in the seat's paint (not by paint alone), up to three plates
  side by side where more moves touched it (`since_marks.rs`); the plate floats over what
  stands there and turns to whoever looks (a headset's eye too), as the counts do. *Show
  again* (a button in the panel, with its words: there are no tooltips to carry an icon) draws
  the position after the player's turn and then after each of those moves
  (`GET …/state?at_ply=`, as the player's own view, one read ahead), at the pace's gap between
  impulses (*Normal* at *At once*, no cap), over the game, which waits unchanged in
  `Table::again`; nothing is offered to play meanwhile, a click or a key, a move shown, a
  reload or another game ends it. **Not done:** arcs for the moves (the jump arcs draw only
  the move being built), a spoken text (the client has no screen-reader layer), a setting to
  turn the marks off (the client has no *Highlight last move* setting), and a table drawn by
  a game's own page module (not a thing here). A table that draws no board (cards) has the
  button and no marks; it redraws its cards at each frame. Older servers (before API 1.46)
  are refused, as for any newer API.
- **A click on a card of the hand plays it** (`[cards] play`: the look's choice, then the
  card's kind; the game says whether that plays, discards or passes it). The cards that may be
  played stand a little out of the fan while not all may be, and the one under the pointer
  further.
- **The words of a piece** (#201; `piece_words.rs`): with the pointer resting half a second on a
  piece on the board or in the player's own supply, the card of words the board of choices has
  (moved to `words_card.rs`) says what the server calls the piece, how many stand there, its rules
  and the position's tint, in a game where two kinds or more have rules: the web page's words, in
  its order. Not yet in a headset.
- **A board of choices** (`choice_grid.rs`, the look's `[grid]`): the view's lines of boxes
  as a board of wood on the table, a tile for each box with the look's picture for it and
  each line's picture at its head. A click on a box makes its choice. A box a seat crossed
  has that seat's marker on it, small, carried there from in front of the seat; a box out of
  the game is covered; the box left on a line has a brass rim; with the legal moves lit (L)
  the boxes that may be crossed are.
- **Seat markers** (`seat_markers.rs`, the look's `[markers]`): a piece for each seat, by its
  color word, standing in front of the seat and looking to the middle, the part the look
  names in the seat's own color. Once the view puts the seats on sides, the markers of one
  side are made of one material and the other's of another (pale wood and dark, as a chess
  set's), so partners are seen to be; the seat the view names has a ring round its marker's
  foot. Clicks on the markers make the choices that name seats (a team picked by its
  members): one that no other choice names more seats than is made at once, a seat that may
  be one of several hovers until another is clicked or the player's own marker settles it,
  and the player's own marker alone makes the choice that names nobody. The panel's buttons
  make the same choices, in the view's words for them (`view.labels`).
- **A move of several selections is drawn as the server previews it** (`WatchStatus::shown`):
  the seat that picks the team goes on to choose a card in the same impulse, so nothing is
  sent yet, and the cards, the grid and the markers are drawn from the preview of the
  selections made (the team's woods, the ring, the card gone from the hand) until the move is
  played or taken back.
- **The panel counts for each seat** what the look names of the view's counters
  (`[panel] counters`: points, tricks taken), under the seat's name, with the view's labels;
  a counter the view does not give a seat is left out for it.
- **A deck numbered from 1 to 13** has faces too (`card_faces.py`): `1`, `11`, `12` and `13`
  of each suit beside the usual 52, found the same way (`props::standard_face`).
- The pictures and the markers' models are the look's own, made by scripts in the overlay
  that use this pipeline's helpers.
- **After the maintainer's first games (2026-11-25)**:
  - A player's hand could not be read once the team had been picked. A move event's `seq`
    counts selections and a state's `move_seq` counts moves, and the client took them for
    one number: after the first move of two selections (a team, then a card) the seat's own
    view never matched the event it was read for, and the public view, with the hand face
    down, was kept. An event's state now says the moves played after it (from its `ply` and
    `ends_impulse`), and the table follows the socket's count of selections apart
    (`Table::seq`). A turn is no longer asked again halfway through a move of its own.
  - A box of the grid that may be crossed is lit while the pointer is over it. The pointer over a box, or a line's head, shows a card of
    words beside it: what the line decides, and what that box would make the rule, as the
    view says (`label`, `hint`), so no picture has to be guessed at.
  - A marker may have several parts in its seat's color (`seat_parts`: its plinth, its eyes).
- **The player's hand along the bottom of the window (2026-11-28, #74)**: outside a headset
  the player's own hand is drawn flat in the window, not fanned in the world
  (`hand_strip.rs`), each card its face's picture; in a headset it stays in the world. Its
  cards lie unseen at the near edge of the cloth (`Layout::lay_strip`): a card dealt is carried
  there over the table and joins the strip as it lands, and a card played leaves the strip and
  sets off from there. A card that may be played is a button (a click plays it, as on the fan);
  while not all may, those that may stand a little up out of the strip, and the one under the
  pointer stands up further, over its neighbours, to be read. The strip lies between the game's
  panel and the rows of buttons at the bottom right (`hud::BottomRight`), above the line of
  words; a long hand overlaps as far as it must to fit (`hand_strip::place`), and a window too
  narrow for that has it above the rows. Only the cards take the pointer. The other seats'
  hands still stand in the air. The issue's open choices taken so: the other hands as they
  were, the overlap and the raised card under the pointer, and the camera where it was.
  `--test-hand N` lays a made-up game of three seats, the player holding N cards, with no
  server, to look at it.
- Not built: a card dragged to the middle; the cards a seat may play lit (they stand out
  instead); a place printed for a pile on a round table; a taken trick carried to its
  winner's pile (the trick is held in the middle for a moment, then goes to the zone the position has it in);
  the round table in a headset is not tried.
- **Next**: the maintainer's eye on it, and a game played through with other people.

### A deck shuffled and dealt (2026-11-28, #78)

- Any card game, a patience too, with nothing new in its look (`deal.rs`, `card_table.rs`).
  The server shuffles and deals and says neither, so both are shown only where the client
  need not guess: **at the start**, when it sees a game at its first position (`move_seq` 0,
  active: opened then, or watched as it starts), the deck shuffled and then dealt, once per
  game (not again when the table is laid afresh, entering a headset); and **a deal** whenever
  one move carries three cards or more from one pile to two others or more (a patience's row
  from the stock). A game opened part-way, or a position after a gap, shows neither. A shuffle
  in the middle of a game is never guessed from two positions: if a game needs one shown,
  Bingle must say so (no public game does).
- **Nothing shown that may not be known**: every card shuffles and travels face down and turns
  up only on its way to where the position shows it to this client; a card the client does
  not know has its back on both sides. The order is the server's.
- The shuffle is one riffle (`Deck::riffle`), about a second: the deck cut into halves side by
  side, their inner edges lifted, the cards falling in turn into one deck, squared. A deal goes
  from the deck round the piles one card at a time (round the seats in the game's order from
  its first; a patience's columns from the left, as a column of seven is dealt by hand), the
  cards of the deck's own pile staying; two seconds at the most, however many cards. The deck
  is the look's `[dealing] deck`, else the `stock`, else the first pile the position leaves
  empty that lies squared or played to (a free cell, the trick), else the table's middle. A
  card for the player's hand is carried to the near edge and joins the strip as it lands; in
  a headset it lands in the fan. A look may turn the shuffle off (`[dealing] shuffle = false`)
  or both (`deal = false`). Bowling Solitaire's deck is its out-of-play pile.
- A press of the primary button anywhere, or the next position, ends either at once, every
  card where it rests, and that press does nothing else (`Dealing::holds_clicks`).
- The issue's open choices taken so: round the seats one card at a time from the deck's own
  place, one riffle, and no sound (a card dealt lands silently: `Route::lands` may be none); a
  shuffle's and a card's sounds come later, with the pipeline's.
- `--test-hand N --test-deal`: the made-up table at its start, dealt from frame 60 of a run a
  script limits, time going on a thirtieth of a second a frame.

### A link opens the client at a game (2026-11-28, #77)

A server's page offers *Join with Bingle3D* and *Watch with Bingle3D* beside *Join* and
*Watch* (Bingle's ADR 0163, bingle#312, API 1.30): a link in the client's own scheme,
`bingle-3d://join?server=…&room=…&code=…`, which the client registers. Built to that contract;
the maintainer was away, and every choice here is one the maintainer may reverse.

- **A link is hostile input.** `link::Link::parse` is the one reader: exactly the contract's form
  (the scheme, `join` or `watch`, `server`, `room` and an optional `code`, each percent-decoded
  once), and the whole link refused for anything else: another scheme or action, user info, a
  port or a path after the action, a fragment, a parameter not listed or given twice, a missing
  `server` or `room`, a value failing its pattern, over 1024 characters, a raw character the
  page would have encoded. The one `/` Windows 11 puts between the action and the parameters
  as it hands the program a link (`bingle-3d://join/?…`; the page never writes it) is no path
  (2026-11-28, #126, which found every link from Windows refused; bingle#403 asks for the
  contract to say so). Its `server` is read by a grammar narrower than the client's address
  rule (`https://host[:port]`, `http://` to `localhost`, `127.0.0.0/8` or `[::1]` only; a name of
  letters, digits and dashes, or an address written as an address), then by that rule, and the
  two must agree. A message about a link never repeats it, and its `Debug` leaves the code out.
- **`--link URL` is the only way in**, and the last argument: anything after the link refuses the
  run, so a link that splits on its way (a quote in it, on Windows) cannot add an option. Nothing
  in a link becomes an option or reaches a shell.
- **Registered for the current user only**, no administrator's rights (`link_handler.rs`): on
  Windows `HKCU\Software\Classes\bingle-3d`, its command `"<program>" --link "%1"`; on Linux a
  `.desktop` entry, `Exec="<program>" --link %u`, made the default with `xdg-mime` (run as a
  program with fixed arguments). What each is given is a plain function, tested everywhere; the
  registry's write, read back and removal is tested on Windows in CI. Offered once, on the main
  screen of a first run that no script limits (`open_links` in `config.toml` keeps the answer);
  *Settings* turns it on and off; `--register-link` and `--unregister-link` from a script.
  **While it is on, each start points the links at the copy started** if they point elsewhere,
  so a copy moved or unpacked anew takes them over. The Steam Frame registers nothing.
- **The server in a link is not trusted** (`link_open.rs`). One this client has never used (no
  key, session or trusted certificate for it, and not the configured one) is shown and asked
  about before anything is sent there, not even the login screen's probe. Then the login
  screen's check, as for any server: its certificate, `http` to this machine only, the API
  version; anything wrong stays on the login screen with its reason, and the link goes on once
  it is put right. A link carries no fingerprint, and none is taken from one.
- **The code** (`link::decide`): when the client is somebody on that server already, it says who,
  and that the link would make it the account or the guest who opened the link (a code says no
  more until it is spent), and asks; *Stay as …* joins without trading. Traded with
  `POST /auth/client {code}` **with no bearer** (`Session::trade_link_code`): nothing is merged.
  An account's session is kept over the guest key, which stays for signing out. A guest's key
  takes the place of the one kept, **which is set aside, never dropped** (`keys.toml`'s
  `set_aside`, per server, the newest first; none is ever dropped, and none is sent anywhere):
  the login screen's *Back to your earlier guest* takes it back, setting the one held aside in
  its turn, last, so taking back again reaches the older ones. The client's own session there,
  if any, is signed out first (its own token, to that server only). Spent, too old
  or too many (`401`, `429`): the client joins as who it already is, and says so over the game
  (`LinkOpen::said`, closed with *OK*); the code is never tried again, and never logged or kept.
- A link handed to a copy already running was not built here; it is *A link clicked while the
  client runs goes to the running copy*, below. A setup file taken in the same run sets the link aside (both say who to be), and the player is
  told to open it again. A real click in a browser was not tried by an agent.

### A link clicked while the client runs goes to the running copy (2026-11-28, #123)

A link clicked while a copy runs no longer opens a second window: the copy the system starts
hands the link's text to the one running and quits (`link_channel.rs`). The maintainer was away;
each choice here is the issue's first suggestion, and one the maintainer may reverse.

- **Only the same user can reach the channel, and never a TCP port.** Linux: a Unix socket,
  `links.sock`, inside a directory of the client's own, `$XDG_RUNTIME_DIR/bingle-3d` (else
  `<config dir>/run`), made 0700 and refused when it is anybody else's or wider, so the socket
  (then set 0600) is never reachable by another user, even for a moment; the umask is left
  alone. Windows: `\\.\pipe\bingle-3d-links-<the user's SID>`, owned by the user with a protected
  DACL granting only the user (the default gives Everyone and anonymous read),
  `PIPE_REJECT_REMOTE_CLIENTS`, `FILE_FLAG_FIRST_PIPE_INSTANCE` and one instance; the handing
  copy writes only to a pipe the user owns, as another user could make one of that name while
  no copy holds it. The name says nothing secret. Nothing new in `Cargo.toml` but `windows-sys`
  features.
- **Only a link's text crosses it**, and a newline; one byte back says it was taken. The running
  copy accepts on a thread of its own, reads once (1025 bytes at most, within 250 ms), closes the
  connection whatever came, and gives the text to `Link::parse`; anything else is dropped with a
  log line that does not repeat it. A queue of four links waits for the next frame; more are
  dropped. A copy with no frame for 3 s does not take one.
- **The handing copy can never hang a start**: 500 ms in all (each read and write 300 ms, the
  whole on a thread it leaves behind past the bound, which then writes nothing), then it starts
  on its own exactly as without a copy running. Which copy listens is a lock beside the socket
  (`links.lock`, `File::try_lock`), so a socket left by a crash (its connect refused) is replaced
  and one that answers is never taken over; on Windows the first-instance flag.
- **Only links**: only a run started with `--link` (one that parsed, no script limiting it)
  hands over. A copy listens unless the run is a script's or a special one (`--frames`,
  `--screenshot`, `--watch` and its kin, `--new-game`, `--setup`, `--showcase`, `--models`, `--test-hand`), in
  a headset, or a build that registers no links. Those, and a second copy started by hand, start
  as they always have.
- **The same questions as a link at start** (`link_open::take_handed`): a link for the game shown
  only brings the window forward; a game being played (a seat of this client's, not finished) is
  asked about first (*Leave this game?*: *Leave*, *Stay*); then a server never used is asked about
  before anything is sent there, and nothing is left until it is answered; then the login
  screen's check and who to be. One question at a time: a second link for the same server and
  room takes the place of the one asked about (its code is the newer: a code is good for a
  minute), any other is not opened, and the question says so.
- **Bringing the window forward**: unminimised, focus asked for and attention asked for. X11:
  `_NET_ACTIVE_WINDOW`, which a window manager preventing focus stealing shows as urgent
  instead. Windows: the handing copy, started by the browser, allows the running copy to come
  forward (`AllowSetForegroundWindow`) before handing over; else the taskbar button flashes.
  Wayland: a program cannot raise itself; the compositor is asked for attention
  (xdg-activation), which most show as a flash or a notice, and the question waits in the window.

### The games' pictures (2026-11-28, #68)

The pictures on the main screen's cards (the *New* gallery's, and the larger one in a game's
setup) show each game in play, drawn by the client with its own models and materials
(`card_pictures.rs`), as the plan on the issue said.

- **The server's sample, never one made up here.** A card game (a patience, or a game whose
  look has `[cards]`) is its `sample_view` laid out as its table lays it
  (`card_table::lay_picture`); a game that starts empty its `preview` (API 1.31, Bingle's ADR
  0164, with its `start`'s reserves); any other its `start`. A game with none of them, or a card
  game with no table look, is not drawn, nor is a game whose look the server offers before the
  whole look is here (it would be drawn in the standard look the table does not show it in):
  such a card shows its look's `[card.pictures]` if it names one, else the blank square, as
  before. So an appearance file from a server or a pack that names a picture keeps working; the
  client's own files name none any more, and the pipeline's `cards` step and its picture are gone.
- **Drawn once, one game at a time, while no game is open.** The definition is asked for one
  game at a time (`Request::GameInfo`, the next while one is drawn). Its board is built as the
  table builds it (`board::lay_picture`: the slab, its pieces at rest, bowls and trays; not what
  the systems that follow the watched game add, such as the supply beside it or a view's
  tints) under a root of its own that is not the watched board's, on render layer 6
  (`Propagate<RenderLayers>`), with a sun of its own on that layer. The camera is from the
  player's side at the table camera's angle, 30° across, framing the slab's outline with a
  margin (`frame`), with the default effects and the environment's sky, whatever the *Graphics*
  page says, into a 440 × 440 image. Once everything it draws has loaded and the renderer has no
  pipeline waiting to compile, twelve frames more let TAA settle; then the camera, the sun and the
  board go, and the image is the card's. A game opened meanwhile takes the unfinished one down,
  to be drawn again after. The pictures' meshes and materials are kept until all are drawn, so a
  texture is read and given its mipmaps once, not again for each picture that has it.
- **Each member its own**, so the picture changes with the size chip. Only the member a family's
  card shows is drawn (below, 2026-12-31), in the gallery's order. An *Active* game shows no
  picture of its own position. Another server's pictures are drawn anew.
- **Measured** (the debug build, on the maintainer's GPU under gamescope's headless backend at
  1280 × 720, a scratch server with 54 games): with the gallery on screen the frame rate is 60
  before and after (gamescope paces it), the GPU's work a frame 1.6 ms before and 2.2 ms after on
  average (0.12 and 0.25 ms of it the interface's, its pictures now images), in the noise of the
  card's clocks. While they are drawn: about 15 frames each, the gallery's 22 in about 10 s after
  connecting and all 54 in 19 s. A texture loaded for the first time (the first board, the
  minerals, the card faces) still holds one frame up by 0.2 to 0.65 s while its mipmaps are made
  (`textures.rs`), as opening that game would. So the fallback, a pipeline step, is not needed.

#### The main screen stands before a plain background, and starts sooner (2026-12-21)

- **No place behind the menus.** The main screen, the login screen and the lobby stand before one
  plain dark node (`front.rs`). The room was built and lit at every start, and its textures, those
  of what is kept warm and the skies of every place were loaded, before anybody had opened a game.
  They wait now for a game, or for a second of calm once the main screen has all its pictures; the
  camera then draws them behind the background until no pipeline is waiting, and rests.
- **Mipmaps are made where a texture is read** (`textures.rs`'s loader), not on the main thread
  between two frames: with a faster `mip_chain` (tables for sRGB's light both ways) and half the
  machine's cores to read with, from two to eight.
- **An update draws no picture again**, which reverses what #198 decided below. With a release for
  every merge, "every update draws the gallery once" was nearly every start. The key names what
  draws a picture in the program's place: `kept_pictures::DRAWN`, a number raised by hand when the
  drawing changes, and the names and lengths of the program's own models and textures. The number
  can be forgotten, as #198 says; a picture then shows a game as an earlier client drew it, until
  its look, its version or its definition changes.
- **A definition that has not changed is not asked for.** The server's list says a digest of each
  (Bingle API 1.51), and a kept picture's file holds the one it was drawn from. A server before
  that is asked for each definition as before.
- **Measured** (release builds before and after, on the maintainer's GPU, a loopback server's 61
  games, gamescope's headless backend at 1920 × 1080): from the list being read, a later start
  shows every picture in 0.03 s where it took 3.3 s to have asked about each, and so does the
  first start of another build, which drew 60 pictures in 11 s. The first start of all still
  draws them, in 10 s. The first frame comes after 0.32 to 0.35 s, as before; the fourth no
  longer takes 0.48 s, and the longest of the start is one of about 0.1 s, as the scene is built
  behind the background.

#### Only what the cards show is drawn (2026-12-31)

The first start with a large folder of private looks (half a gigabyte, 1,700 files) held the
pointer up for half a minute. Shaders were not the cause: without the folder, a first start with
every cache empty ran at 60 frames a second from its first second on. The pictures were: every
member of every family was drawn, about fifty of one family for a gallery that shows one card of
it, each with its whole board and figures.

- **One picture a family**: the member its card shows, the default one until the player chooses
  another (`browser::ChosenMembers`). A member's own picture is drawn when it is first chosen, and
  kept as the others are; until it is there the card shows the one the family has.
- **A frame uploads 16 MB at most while no game is open** (`card_pictures::UPLOADS`, by Bevy's
  `RenderAssetBytesPerFrame`), so a large look is handed to the graphics card over several frames.
  A picture is not taken while anything may still wait for that. A game being opened has its loading
  screen and no such limit, and neither has a scripted run, which counts its frames.
- **Measured** (release builds before and after, on the maintainer's GPU, gamescope's headless
  backend at 1920 × 1080, a loopback server, the client's, the driver's and the disk's caches
  empty). Before: 113 pictures to draw, 2 to 40 frames a second from the fifth second on with
  frames of up to 0.47 s, and 52 drawn after half a minute, when the client passed the 8 GB it was
  given. After: 25 pictures in 10.6 s, with 1.5 s of late frames in all, the longest 0.2 s, and 60
  frames a second otherwise. So no notice asks the player to wait.

#### Kept between starts (2026-12-03, #198)

A picture drawn is kept on disk (`kept_pictures.rs`), and at the next start the gallery is filled
from there before anything of a game is asked for, loaded or drawn. As decided on the issue:

- **The key** is the file's name, a SHA-256 of all a picture depends on that is known before its
  game's definition is asked for (`Facts`): the server's origin, the game and its version, the
  program (its version, its file's length and time), the graphics card and driver, the wood, the
  environment and the game's look as loaded, and, for a look of the private folder, a digest of all
  that folder's files. A changed one is a miss. The graphics settings are not in it: a picture has
  the defaults. Every update draws the gallery once; a hand-raised version would be forgotten.
  (Changed 2026-12-21, above.)
- **Shown at once and checked after.** The file holds a digest of the sample it was drawn from
  (`sample_of`: the `GameInfo` the client reads, never the server's raw answer, of which an example
  move changes each time). Each definition is asked for as before, one at a time; another sample is
  drawn, and takes the old picture's place once done. Games with no kept picture come first. A game
  the server deals anew for each request is drawn at each start, until the server has one sample
  for it.
- **The file** is a header (a digest over the key, the sample and the picture) and a PNG without
  alpha (190 to 266 KB), in `<cache>/pictures`, written beside its place and moved there. It is
  checked, its size too, before it is decoded, and deleted when it is not what was written. 64 MiB
  are kept, what was used longest ago going first; clients may share the folder.
- **Whose**: the origin is in the key, and a picture is looked for only for a game the list shows
  and the client would draw, so a private game's is shown only where that game is offered; a game
  whose look the server offers has none until that look is here, as before. The files stay after
  signing out, as downloaded looks do: they show samples, nobody's game.
- **Off the main thread**: reading, checking and decoding on a thread of its own, given to the cards
  in batches; reading back by Bevy's `ReadbackOnce`; packing and writing on its I/O tasks.
- **Measured** (a release build on the maintainer's GPU, a shared machine, under gamescope's headless
  backend at 1280 × 720, 60 pictures of a loopback server's games, from the list being read): 18 to
  20 s to fill the gallery before, 0.17 to 0.18 s from disk, and 3 s in all with each definition
  checked and the two games dealt anew drawn. Most of the time before is not loading or compiling
  but the frames each picture counts, one game at a time. The first game opened is no slower in
  a way seen over the noise (`warm_boards`, since replaced by decision 51, and `warm_cards` compile what it draws with).
- **The first fill** (nothing kept: the first start, and the first after an update; #202,
  2026-12-03): a picture counts 4 frames in place of 12 (`SETTLE`), still one game at a time:
  about 17 s to 9 s for 60 pictures, measured as above. Of 2, 4, 6, 8 and 12 frames, 8 could not
  be told from 12 by number, and 4 is a little over the noise between two drawings and was not
  seen in the pictures. Several at once is faster (four: 6 s at 12 frames) and was left out: a
  camera each drew broken lines and other boards' lines, most likely since Bevy hands out TAA's
  histories by size, in the order it meets the cameras, and all the pictures have one size.
  Cameras kept for the whole fill avoid it, but only while that order stays as it is, and a wrong
  picture would be kept on disk.

### A board that is a picture, with areas of any outline (2026-12-01)

A game whose positions are places on a picture (a map) can be drawn as that: its look says
`[board] on = "areas"` and gives the picture and each position's area (`[board.areas]`, look
format 7). Nothing here knows any game: the server says which positions there are and how they
touch, and where each is on a picture is the look's (Bingle's ADR 0124).

- **The look** (`appearance::AreasLook`): `picture`, a material of the file's with an `albedo`
  (PNG, JPEG or KTX2, as any texture); `size`, how wide and deep it lies on the table, in
  metres, from 0.05 to 1.5 either way; `canvas`, the picture's width and height in the units
  the areas are measured in (its pixels, say), the same shape as `size`, x to the right and y
  towards the first seat from the picture's far left corner; and `at.<position id>`, each
  area: its `outline` (a list of polygons, one or several, each a list of corners either way
  round, hollows and all, 1,024 corners at the most), where its pieces `stand`, the `room` free round there (the radius
  of the largest circle about `stand` inside the outline, or less), and, where the picture
  does not show the area, a `plate`, a material it is drawn in.
- **What is a problem of the look** (`Appearance::problems`; a server's look with one is left
  out whole): `on = "areas"` without the areas or the areas without it, a picture that is no
  material of the file's or has no `albedo`, a size out of range, a canvas of another shape
  than the size, an outline that leaves the canvas, has fewer than three corners or more than
  1,024, or crosses itself, pieces standing outside their area, more `room` than there is, a plate of no
  material.
- **The board** (`board::Surface::Areas`): a slab of the board's wood, a frame of it round
  the picture, the picture lying on its top. It is as large as the look says, so it may be
  wider than the 0.5 m a board of cells is held to (`MAX_SIZE`), and the camera frames it
  from as far back as it needs. Its pieces are their models' own size (the full pitch,
  `PITCH`; a piece's `size` says the rest), each position's standing where its area says
  (`Layout::on_areas`). No lines, cells or coordinates are drawn, and no goal's edge.
- **An area** is a flat mesh of its polygons (`areas::flat`, cut into triangles by ear
  clipping, `areas::triangles`, so a hollow outline is cut as it is), unseen over the picture
  or drawn in its plate's material: **a click anywhere inside its outline is a click on its
  position, and nowhere else** (Bevy's mesh picking finds it on that mesh; `areas::holds`
  says the same of a point, and a test holds the two together). A piece standing in an area
  is a click on it too, as on any board. Each polygon of an area is an entity of its own with
  the position's id, so a lit area is **lit along each of its own outlines**
  (`highlight::Trace::Area`: a band as wide all along it, drawn in from its own sides by
  `areas::inset`, where a cell's is drawn in towards its middle, and as wide and as high as a
  full cell's whatever the area's size).
- **An area for a position the game does not have** is not drawn and takes no click (a look
  may hold more areas than one table uses). **A position the look gives no area** is a round
  space on the wood beyond the picture's far side, in a row in the server's order
  (`areas::spare`), the slab reaching round them: every game still draws, whatever its look
  leaves out.
- **Where a position is** is asked in one place, `Layout::of`, with the game's look; the board
  keeps the layout it was built with (`Kit::layout`) and its systems read that, where each
  made it again every time before.
- Not built: a plate is flat, of no thickness to stand
  on; nothing engraves or prints an area's name; the last move's ring is a cell's, round
  where the pieces stand; and what lies beside the board (supplies, trays, bowls) is placed
  round the slab as round any other, which a table of many seats round a wide picture may
  want otherwise. (Several pieces at one position are arranged by its `room` since the next
  section.)

### Several pieces at one position, side by side (2026-12-01)

A position may hold what stands in it, where nothing is built on anything (the units in an
area of a map): its look says `[board] gather = "crowd"` (look format 8; `stack`, the
default, is what every board did), and optionally `crowd_least`, how small the pieces may be
drawn to fit, against their full size (from 0.2 to 1; 0.6 without). It is for any board: a
picture's areas, cells, points or the table. Nothing here knows any game, and nothing is
asked of the server: a position's pieces are the list it always sent.

- **Like pieces are one model with their count over it.** The pieces of one kind and one
  color at a position are drawn once (`crowd::groups`), and when they are several the number
  floats over the model (`counts.rs`, below). So a position with five of one unit and a
  larger one beside them is two models, not six. A kind whose look says `die` shows its
  count as a die does, while a die has that many sides.
- **Where they stand** (`crowd::stand`, plain arithmetic): one color's together, the colors
  in the seats' order (one no seat plays after them), and of one color the largest first.
  The first is put down, the second beside it, and each after that touching the one before
  it and one more, as near the first as it fits (a coil), 2 mm apart at full size; the whole
  is then centred on where the position's pieces stand. A piece's reach is half its model's
  box across, as drawn (`Kit::reach`).
- **In the room the position has**: an area's `room` (or, where its look does not say, what
  its outline leaves round where its pieces stand, `areas::room`), a cell's half width, a
  point's or a round space's own. At their full size while they fit; then all of that
  position smaller together, down to `crowd_least`; past that they reach beyond the room,
  still side by side and never on one another. One piece alone is in the middle at its full
  size, as on any board.
- **The same pieces always stand the same way**, however the server lists them, and each is
  set down (turned, leaning) by its position, kind and color, not by its place in the list.
  When one joins or leaves, a model that is still there is the same entity: it goes by
  itself to where it now rests (`hand::carry`, to its `Rest`) with its new number, and is
  not taken away and dropped in again (`board::stays_in_crowd`); only a kind new to the
  position is dropped in. Such a model is not "gone" to a seat's tray either.
- **The number** (`counts.rs`, which knows nothing of boards): what stands for several is
  marked `Counted` (how many, how far over its origin, how large), and gets a small light
  plate with dark figures in the client's own glyphs (the engraving atlas,
  `coordinates::upright`), over its top, following it wherever it is carried. It is turned
  to the camera that draws it, by render layer (the table's, a card picture's own, a
  headset's eye before a flat camera), is unlit so it reads in any light, casts no shadow,
  and is never picked: a click goes through it to what is behind. Its size is the board's,
  not the crowd's: a crowd made smaller keeps numbers that can be read.
- **A click on any of them is a click on the position**, as on any piece. The piece the
  move being built names by its place in the position's list is the model that stands for
  it (a model's place is its last piece's).
- **What the move being built puts on a crowd** (a piece moved there, a see-through one
  where a click would place it, a stone carried from a bowl) stands on the board beside
  what stands there, where the coil would have it, and with the model of its own kind and
  color if there is one (`Kit::put_on`, the one place a piece is put on what is at a
  position); what stands there stays as it is until the move is played, and all are centred
  then. Nothing stands on anything (`Kit::stack_height` is nothing).
- Not built: a model that stands for several is carried whole by the move being built
  (lifted, moved, shown see-through as taken) though the move takes one of them, until the
  server's position follows; a stack carried by count (`Turn::stack_moves`) is not thought
  through for a crowd; the number is as large near as far, and two over neighbours may
  overlap from a low view; a seat's supply beside the board is laid out as ever.

### A board of words before each seat (2026-12-01)

A game whose seats each keep a board of their own in front of them (a player board) can have
one drawn there: its look says `[seat_boards]` (look format 9). It is a placeholder that says
whose place it is, and only shows. Nothing here knows any game, and nothing is asked of the
server: what a board says of its seat is the seat's `label`, which the API has always given,
so a game made with setup options (`g~x`) names its seats itself.

- **The look** (`appearance::SeatBoardsLook`), every key optional: `size`, how wide it is and
  how deep, from its far side to its seat's, in metres (0.20 by 0.13 without, from 0.05 to
  0.5 either way); `material`, a material of the file's that it is made of (a pale maple
  without, which the engraving reads on); and `lines`, the look's own words under the label,
  a line each, the same on every seat's board (three lines at the most, of 48 characters at
  the most). A size out of range, a material the file lacks, or more lines or longer ones
  are problems of the look.
- **What a board is** (`seat_boards.rs`): a thin board (3 mm) with rounded corners; along its
  far side a band in its seat's paint (`appearance::seat_paint`, the one resolver, so the
  look's `seats.<color>.paint` where it gives one), a dark line round it so a pale paint
  shows on a pale board; under the band the seat's label, large;
  under that the look's lines, smaller. Everything on it is in proportion to its depth
  (`sheet`, `band`), and a line too long for its width is as small as fits.
- **The words** are engraved with the client's own glyphs (the atlas the coordinates and the
  numbers over a crowd use), set as type is: each glyph as wide as its own ink, a letter's
  gap between letters and a word's between words (`coordinates::words`, with each glyph's
  width measured from the atlas, which a test reads again), a line as one mesh lying flat
  (`coordinates::lying`). The atlas has small letters and figures only: **capitals are drawn
  as their small letters, and anything else but a space is left out**, as on a move tile.
- **Where they lie** (`seat_boards::places`, plain arithmetic): each on the line from the
  table's middle to its seat (the seats sit round the table as everywhere, the first on the
  player's side), turned to read from that seat, its far side 15 mm beyond the game's board
  and beyond whatever lies beside that between it and the middle (a tray, a supply, a bowl:
  `BesideBoard`'s boxes, of which it then is one, so the chess clock keeps clear of it too).
  **No two seats' boards meet**, however small the game's board and however many the seats:
  each lies no nearer the middle than where it is wholly within its own seat's share of the
  table. Round a picture 0.90 m wide, five boards of the usual size lie just beyond it.
- **The camera frames them** with the board (`BoardBuilt`): the first seat's nearer the
  player, the others to the sides and away, so a table of four round a wide picture is seen
  from farther back than the picture alone.
- **Read from a seat.** A board reads from its own seat, as one on a real table does: from
  the player's side the first seat's is the right way up and the others' are not. In a
  headset the player sits at the first seat with it before them, nothing in it turning to
  the eye. Its label's small letters are about 13 mm high at the usual size and its lines'
  8 mm: read at arm's length in a headset, and in the window from near the table (the wheel,
  W A S D), not from where the whole table is framed.
- A game whose look does not ask has none, and is drawn and framed as it always was.
- Not built: a board says nothing of the game as it is played (a seat's counters and
  details are the panel's still); the seat of the player is not turned to the camera (the
  table is always seen from the first seat's side); it keeps clear of nothing a look lays
  before a seat by other means (move tiles, a seat's marker), and a card game's table has
  none; the atlas has no capitals, accents or punctuation; nothing but the label and the
  look's lines can be put on one (no picture, no places for pieces).

### A material drawn flat (2026-12-01, #171)

A look may ask for a material to be drawn flat, as a cel is inked (look format 10), so that a
figure painted in flat inks keeps its flatness in the client's light. Nothing here knows any
game.

- **The keys** (`look::MaterialSpec`): `shading = "toon"`, with `bands` (2 to 8, 3 without)
  and `shade` (0 to 1, 0 without), or `shading = "unlit"`. `bands` or `shade` without toon, a
  number out of range, or `shading` with `opacity` are problems of the look; a way of shading
  the client does not have is no look it reads.
- **Unlit** is `StandardMaterial::unlit`: exactly its color, no shadow on it.
- **Toon** (`toon.rs`, `toon/toon.wesl`) is an `ExtendedMaterial<StandardMaterial, _>` with a
  fragment shader of its own. It measures the light on a white, rough, non-metal copy of the
  surface with Bevy's own lighting, takes the sun's share out of it (as face on and in the
  open, and as it reaches the point, through its shadow), cuts that share into `bands` steps no
  lower than `shade`, and draws the albedo by the steps plus the rest of the light (the sky's,
  the room's), with its glow. No shine. A band's edge is softened over a pixel. The sun is many
  times brighter than the sky here, so a `shade` of even 0.15 lifts the darkest band well above
  the shaded side of a lit piece: 0 by default.
- **Decided: the rest of the client never sees the toon material.** Pieces, parts and kits keep
  their `Handle<StandardMaterial>`, which the board dresses, makes see-through and turns over by
  (`show_taken`, `dress_sides`, `dress_parts` query it), so swapping the component would have
  lost a toon piece to all of them. A material made from a toon look is registered by its id
  (`Toons::add`, in `board::Tools::material`, the showcase and a game's picture); its twin is
  made, and made again when the standard one changes (a board's wood chosen again); and in the
  render world each mesh in a registered material is pointed at the twin
  (`RenderMaterialInstances`, which Bevy keeps one per entity by an untyped id, specializing by
  it), after Bevy's own extraction. A see-through copy is a new standard material, unregistered:
  **a ghost of a toon piece is drawn as today's ghosts are.**
- `--showcase` has a large knight in a red lacquer three ways beside the clock: lit, toon,
  unlit.
- Not built here: **a line round a piece** (the issue's third part), built after in #174 (*A
  line round a piece*, below). Point and spot lights fall on a toon material smoothly,
  with the sky's (the scene has none). The Cycles previews draw a toon material as any other.
  A toon material is drawn toon on a board and what it lays (pieces, parts, bowls, trays), in
  the showcase and in a game's picture; elsewhere a look's material is drawn lit (an
  environment's, a seat's marker, a card's, a move tile's), until one asks. Not yet looked at
  in a headset.

### A piece with a skeleton (2026-12-02, #172)

A piece's model may have a skeleton, whose animations the client plays as the piece stands,
arrives, moves, is taken and acts (look format 11). Nothing here knows any game.

- **The key** (`appearance::PieceLook::clips`): a moment to the name of one of the model's
  animations. The client's own moments are `stands`, `arrives`, `moves` and `taken` (and,
  later, `turns`, `rises`, `calls`, `offers`, `offered`, `fights` and `held`); **any
  other is the id of an action of the game** (`devour`, `submerge`), played once when a move
  does it, so a faction's ability needs nothing new of the server: the `move` event's `action`,
  `piece`, `color`, `from` and `to` (`api::Played`, kept as `Table::played`). The look's
  problems: no skeleton, more than 64 joints or 4 to a vertex, not one root, a skeleton not at
  the model's origin, an animation the file lacks, clips with sides or a die. A moment that is
  no action of the game is said once when it is opened.
- **Who plays what** (`rig::moments`): an action a look names plays on the piece where the
  selection went (or came from), of its kind and color; if none there has the clip (Devour names
  no piece), on each of the acting seat's pieces that has it. Otherwise the piece where it went
  plays `moves`, or `arrives` if it came from nowhere. A piece put into a tray plays `taken`. A
  move's moment waits up to 1.5 s for its piece to be dressed.
- **Standing** (`rig::who_stands`, `board::may_stand`): the 24 nearest the camera of those on
  top of their stacks, or waiting in a seat's supply (Great Cthulhu before it is summoned), loop
  `stands`; a piece in a tray holds still; a ghost, a piece taken or under another, and every piece with **Still pieces**
  on (a graphics setting, off by default: less motion) hold their rest pose. **The board
  chooses among a table's pieces only** (#192): a rigged piece that is neither on the board nor
  in a supply keeps what its maker told it. Choosing among every dressed piece (as #181 left
  it) told the showcase's standing pieces to hold still a frame after they were laid out.
- **Decided: the skin is built by hand, not by spawning the file's scene.** The board knows a
  piece by its own entity's mesh and material (`dress_parts`, picking, `show_taken`), which a
  scene would move to a child in a material of the file's. A kind with clips is registered by
  its mesh (`rig::Rigs`), and any entity drawing it is dressed: the joints as its children in
  the file's hierarchy and rest pose, named as Bevy's glTF loader names its targets
  (`AnimationTargetId::from_names`), the file's inverse bind matrices and clips loaded by label,
  one graph per kind.
- `models/rigged_pawn.glb` (the `rigged` step): the chessmen's pawn with three joints and
  `idle`, `arrive` and `spin`. `--showcase` stands it twice by the knights: one standing, one
  arriving at the start of each passage.
- **Every mesh of a skinned model is drawn skinned** (2026-12-02, found with the first real
  one, Cthulhu Wars' Great Cthulhu): Bevy draws a mesh with joints in its skinned pipeline, and
  one drawn without a `SkinnedMesh` fails the GPU's validation, which quits the client. A
  warm board (`warm.rs`) and the showcase lay a model's parts side by side, not under a dressed
  piece, so a part drawn anywhere but on a dressed piece gets a skeleton of its own at rest
  (`rig::dress_parts`), and a model with a skin is registered even when its look names no
  clips. The showcase stands a look's piece with clips as a board would.
- **Clips fade into one another** (2026-12-02, #176): every change of clip takes `rig::FADE`
  (0.2 s), through Bevy's `AnimationTransitions`: into a moment, from one into another, back
  to standing, and into the rest pose, which is a clip the client makes for each kind
  (`rest_clip`: every joint held where it rests), so a piece settles into it rather than
  snapping. **Decided: one fixed length, no look key**: one suits the clips there are; a look's
  own (`blend`) can come when one needs another. Measured on the showcase's arriving pawn: its
  top rose 15 px in two frames as `arrive` cut in, and eases up over the fade now; once the
  fade is over the frames are the same as before.
- **Pieces of a kind stand apart** (2026-12-02, #191): every piece started `stands` at the
  clip's first frame, so several of one figure laid out together breathed as one. Each now
  starts at a place of its own in the clip (`rig::phase`), and comes back to it after a moment
  or after holding still; a moment played once starts at its first frame. A clip is read after
  its piece starts standing, and its length is not known until then: the piece is moved once
  the clip is read. **Decided: a counted step, nothing random.** Each kind counts its pieces
  as they first stand, and the nth starts n steps of the golden ratio round the clip: the
  first where the clip starts (a kind with one piece standing plays as it did), any run of
  pieces spread over the clip with no two close (of 24, none within a fiftieth of it), and a
  picture at a frame the same on any machine. A piece that never stands (a ghost, a part laid
  loose) takes no number. **Decided: no speed of its own per piece**: two pieces stay as far
  apart as they started, which reads as natural for a loop of breathing; it can follow if it
  does not. No look key.
- **The Cycles previews pose a skeleton** (2026-12-02, #178): `PIECE_VIEWS=rigged` renders a
  sheet of the rigged pawn bound to its skeleton, at rest and then in each animation at its
  start, its middle and its peak (the key furthest from rest), each pose the action evaluated
  at that frame on a copy of the pawn and its skeleton (`rigged.pose_at`). Its first sheet
  showed the `rigged` step's clips turning its bones about the wrong axes: a bone's own Y runs
  along it, so `spin` tipped the head over rather than turning it, `idle`'s lean was a twist
  and `arrive` squashed the pawn across rather than down. Fixed in #183: each is keyed in the
  table's axes and turned into the bone's (`rigged.lean`, `rigged.stretch`).
- **A piece of two sides with a skeleton** (2026-12-02, #177): the look's `clips` on a piece
  with `sides`. Its lower half (the model's second part, `sides_kit`'s `under`) is registered
  as a part of the rig, bound to the piece's skeleton: a skinned two-sided model would have
  drawn it without one and quit the client. `dress_sides` changes only materials, so a turn over
  leaves the skin as it was. **Decided: one set of clips for the kind**, no `sides.<side>.clips`:
  the piece never lies upside down (its halves are mirror images, and only their materials
  swap), so a clip moves the same halves whichever side is up; a game that wants a side to act
  apart names an action. **Decided: moments play while it turns over**: the turn moves the
  whole piece, its skeleton under it; it stands as it goes over. A moment of the client's own,
  `turns`, plays once as it lands, its new side up. `models/rigged_disc.glb` (the `rigged` step)
  is one, posed in the `rigged` preview sheet; the showcase turns it over at each passage.
- **Decided: a die keeps no skeleton** (#177): a die lies turned to show a stack's count
  (`props::die_side`), its model's up any of six ways, so a clip made upright would play on its
  side on five of them; and a die counts a stack, it does not act. A wobble before it settles
  would be its motion's, not a skeleton's. `clip_problems` says so.
- **A piece taken off the table falls before it goes** (2026-12-12): `taken` played only on a
  piece carried to a tray, so in a game with none a killed figure simply vanished. Now a piece
  the position no longer has, of a kind and color the table has fewer of (`fewer_on_table`: not
  one that moved, passed by portal, or stands elsewhere in its crowd), whose look has a `taken`
  clip, stays where it stood as a `Leaving` (no `PieceAt`, never picked), plays the clip, and
  then shrinks away over `GOING` (0.3 s) and is gone; with *Still pieces* it only shrinks. A
  clip is held there at most `FALLING_MOST` (3 s). **Decided: the client takes the base away,
  not the clip**: a model's root does not move (assets-src/README), so a clip ends with its
  figure gone into its base and the client shrinks what is left. Where the move being built
  shows the position after it (a crowd), it falls as the move is built, and comes back if the
  move is taken back.
  **It stays as its clip left it while it shrinks** (`rig::Final`, 2026-12-24): it went back to
  standing over those 0.3 s, as after any moment, so what had sunk into the ground came up out
  of it again, small, as it went. A piece carried to a tray does go back: it lies there whole.
- **A placement's `arrives` plays on the piece it put down** (2026-12-12): of several alike
  where it went (a crowd of three alike), the last in the position's list, not all of them;
  so with `moves`. A piece that rose out of a portal by the action plays its `rises`, not
  `arrives` as well.
- **A battle's pieces fight as its dice are thrown** (2026-12-12): a client moment of its own,
  `fights`, played on every piece at the battle's position (`[battle]`, `battle::Follow`) that
  has a clip for it, both sides', as the dice are thrown and again at a reroll; not for a throw
  seen at rest (a game opened mid-battle). **Decided: no `[battle]` key**: a moment the look's
  `clips` names says which clip, as for every other moment.
- Not yet looked at in a headset.

### A line round a piece (2026-12-02, #174)

A look may ask for a dark line round a piece, as a comic or a cel inks one, drawn by the client
(look format 12), so a model need not carry one of its own. Nothing here knows any game.

- **The key** (`appearance::PieceLook::outline`, `outline::OutlineLook`): `outline = { width,
  color }` on a piece, not a material (a line belongs to a figure, not a paint). The width is in
  metres at the model's own size, above 0 and at most 5 mm, so a piece drawn larger, or smaller
  in a crowd, has a line in proportion; the color is sRGB, as a `tint`.
- **Decided: metres in the world, not pixels on the screen.** A shell in the world is the same
  in both eyes of a headset; one pushed in clip space may not be, and is left out.
- **Decided: the client makes the shell's mesh.** `outline::shell_of` copies a part's mesh with
  its normals averaged over the vertices at one place (to a micrometre), so a hard edge (split
  normals) opens no gap, with no change to the pipeline or any model; only what the shell needs
  is kept (positions, normals, joints and weights, indices), once per mesh.
- **How it is drawn** (`outline.rs`, `outline/outline.wesl`): each part of an outlined kind has
  a child (`Shell`) drawing its copy in an `OutlineMaterial`, whose vertex shader pushes each
  vertex out along its normal and then moves it as Bevy's `mesh.wesl` does, by its skeleton when
  it has one; front faces culled, so only the rim behind the piece shows; one flat color; no
  depth prepass, no shadow, never picked. A kind is registered by its meshes
  (`Outlines::register`, in `board::Tools::piece_kit`) and every entity drawing one gets its
  shell wherever it was spawned (board, picture, warm board), as `rig.rs` dresses; a `Line` lines
  one entity alone (the showcase's). The board never sees a shell: its systems ask for
  `MeshMaterial3d<StandardMaterial>`.
- **A rigged piece's line bends with it**: the shell shares the part's `SkinnedMesh`, and waits
  for it (a mesh with joints drawn without a skin quits the client, #179).
- **Hidden while its part is see-through** (`AlphaMode::Blend`: a ghost, a piece shown taken).
- **A part turned inside out has no line round it** (`shell_of`: its triangles enclose less than
  nothing). It is a line already, a model's own shell, and a shell round it would come out the
  right way round, covering the piece: found outlining Great Cthulhu, whose model carries its
  `ink`, which was drawn solid black until this. A model that keeps its own shell can so be
  outlined too.
- Deep creases in a carved model (the knight's mane) show a little of the shell's far side: ink
  in the creases, as a pen would put it.
- `--showcase`: a fourth knight beside the three of #171, toon with a line round it; and the
  arriving rigged pawn lined, its line squashing and rising with it.
- Cost: one more draw of each outlined part, at about its own cost, and a copy of each outlined
  mesh. Not built: a line on a material, a width in pixels. **Not yet looked at in a headset**,
  though it is drawn there wherever a look asks for it. No look asks for it yet: the first is to
  be Great Cthulhu's, in the private overlay, dropping the shell its model carries.

### A badge drawn as a piece (2026-12-02, #187)

A game's view may mark a position with badges (`ext.view.badges`: for each position, keys of
the game's legend), as it tints one: what the rules put there that is no piece of the position
(a structure, and whose it is). A look may say a badge is drawn as a piece of its own (look
format 13). Nothing here knows any game.

- **The key** (`appearance::BadgeLook`): `[badges.<key>] piece = "<a piece of the file>"`. A
  key the look does not name is not drawn, as with tints; a piece the file has not is a problem
  of the look.
- **Decided: among a crowd, it is one of the crowd, and the first.** Where a position's pieces
  stand side by side (`gather = "crowd"`) the badge's piece takes room as they do
  (`Kit::crowded`): first in the coil, so in the middle with the pieces round it, and as small
  as they all are. Nothing overlaps, and the arithmetic is the crowd's own (`crowd::stand`).
  Not chosen: laid under the crowd as a floor (a crowd is wider than most structures, so
  some would stand on it and some hang off it).
- **Under a stack** it lies on the position as a tint's tile does, on the tile where there is
  one, each on the last in the view's order, and the stack stands on them (`Kit::floor`, each
  piece's `rests_at`).
- **It is the board's, and nobody's**: its look's material, its model's other parts theirs; a
  click on it is a click on its position (`Spot`); the move being built does not change it.
  When its crowd changes it is carried to where it now stands (`hand::Rest`), not made again.
- **Kinds of one model** (one structure, lit for one seat or another, each a piece of the look
  naming the same model with another material for a part): `board::dress_parts` found a
  piece's parts by its mesh, which is the same for all of them, and so gave every one the
  first's. It goes by the piece's kind now (`PieceAt`, `OfKind`). `--showcase` left all but
  the first out for the same reason, and shows each.
- Not built: a badge as a stamp or with a count; the badges of a move's preview. **Not yet
  looked at in a headset.**

### A piece of the position on a badge's piece (2026-12-02, #189)

A structure may have one of its position's pieces on it: the one that holds it. Which one is
the game's to say. A look may say that a badge's piece carries it, and where the view names it
(look format 14):

```toml
[badges.tower-red]
piece = "tower-red"
carries = { kinds = "keepers", color = "red" }
```

- **The key** (`appearance::CarriesLook`): `kinds` is the name of a map of the view's
  (`ext.view.<kinds>`: for a position, the kind of piece on its structure), `color` whose piece
  it is.
- **Decided: the look names the view's key.** The view has no general way to say which piece
  stands on a structure, and the client knows no game. A look is written for its game, and
  names a key of its view already (`[stock] counts`, `[supply] counter`). Not chosen: a
  convention every server would follow (a decision of Bingle's, not this client's), and
  guessing from the badge's key.
- **In a crowd** (`Kit::crowded`, `badges::carried`, `badges::without`): the first piece of
  that kind and color in the position's list stands on the badge's piece, in its middle, at
  its `rests_at`, as small as the crowd is. It is a model of its own (`PieceAt::on_badge`),
  with no count; the model beside it stands for the others of its kind and color, one fewer,
  and is gone when it stood for that one alone. The two take the room of the larger.
- **Nothing on it** where the view names no kind for the position, or the position has no such
  piece: the crowd is as it was.
- **Under a stack** `carries` changes nothing: the whole stack stands on the badge's piece.
- A click on it is a click on its position, as on any piece of a crowd. Not built: a gesture
  of its own for the piece on a structure. **Not yet looked at in a headset.**

### A game's chat (#196)

As built (`src/chat.rs`, `src/side.rs`):

- **Where**: a column on the right holds the friends panel and, under it, the chat: opening one
  closes the other, and a call that rings pushes the chat down. *Chat (T)* on the game's panel
  opens it, with a count of the unread. Closed, it takes no key, click or room.
- **Arriving**: the latest 100 lines are read when the game opens, when it opens again, and when
  the panel does (the server drops events for a client that falls behind, and a finished game's
  socket is not reopened); pushed lines are merged by id, 300 held. No `?after=`: it answers with
  the oldest lines after an id, so it would have to be paged.
- **Writing**: as the seat on impulse of those held, or as a spectator by a name nobody at the
  table has. One message in flight; a refused one stays in the field with the server's reason.
  No permission is asked about first (guests and accounts hold `chat_game` unless an
  administrator says otherwise, and a `403` may be about the name).
- **Typing**: play's keys, the camera's, push to talk, the pace's "any key shows the rest" and
  *Show again*'s "any key ends it" stand aside while a field has the keyboard.
- **Text is data**: control, line-separator and bidirectional override, embedding and isolate
  characters go; long words wrap; no links.
- **Later**: translations (`chat_translation`), letters the font lacks (#75: drawn as empty
  boxes), and a headset, where the window's panels are hidden during a game.
- Shared with the global chat (#199): `Log`, `clean`, the list and the field. With the move
  history (#197): the column.

### The moves of a game, and looking back (#197)

As built (`src/history.rs`, `src/net/past.rs`):

- **Where**: the column on the right, one at a time with friends and chat; *History (H)* on the
  game's panel. The steps stand on that panel, so a headset has them too (its list comes with the
  chat's panel).
- **The list** is read once (`GET …/moves`, when opened, for any table) and grown from events
  (`Table::moves`): number, dots, label, the server's notation. At most 200 rows are drawn, in
  blocks of 100; an arriving move adds one.
- **Looking back** sets the live position aside as *Show again* does (`Table::again`, `look`), but
  the game goes on under it: an event is applied to the live position and the old one put back.
  The pace holds nothing meanwhile, and what it held is shown first. An undo, the game opened
  again or a change of seat, account or server returns to the game. The turn waits in `LookBack`
  and comes back if the game has not moved on. Not begun while a move is being sent.
- **Nothing animates** in the past or on the way back, one step included: a board's pieces and a
  card table's cards lie at once, and no trick is held, moment played or start dealt.
- **Reading**: as the seat held (the one on impulse of several), one `?at_ply` at a time, only
  when chosen, 16 kept. It costs the server more the earlier the move (noderunner/bingle#523).
- **Told**: only of the move looked at (`GET …/history`, not in Bingle's schema, the same for
  every viewer), read when first wanted and again for a move since.
- **Later**: replay by itself, analysis, the list in a headset.

### The Global Chat tab (#199)

As built (`src/global_chat.rs`, the network thread's `GlobalLink`):

- **Where**: the main screen's tabs can be chosen (`MainScreen::tab`); the chat has an area of its
  own beside the list, so a list rebuilt does not take the typing.
- **Socket**: `/ws-chat` is open only while the main screen shows (so unread is right) and closed
  in a game (each open socket adds up to 25 ms to a turn of the one network thread). Every
  opening reads the latest 200 lines (`?after=` returns the oldest after an id, so it is not
  used); lines merge by id, 300 held. It reopens by itself after a loss, every 5 s.
- **Unread**: lines newer than the last read, not one's own, as the tab's count (99+); the first
  time on a server counts nothing (the page counts everything). The number is kept per server in
  `config.toml`, not `keys.toml` (not a secret), a second after it changes.
- **Who may write**: `caps` of `/auth/me` with the session or the guest key as bearer. An account
  writes under its handle whatever name goes with it; without `chat_global` the tab says why
  instead of showing a field.
- **Refusals, text, keys**: as the game's chat. No links.
- **Later**: the emoji picker, translations, and a panel in a headset.

### A seat's card (2026-12-04)

As built (`src/game_panel.rs`, API 1.49, Bingle's ADR 0172 as amended):

- **What**: a seat's `details` of kinds `pieces` (pieces standing by the seat, off the board: a
  pool, pieces taken) and `rows` (lines in the game's words, each perhaps marked done or not yet:
  what a seat has earned, what it still has to do) are the seat's card. The web page draws some
  games' with their page scripts; this client draws any game's from what the view says alone.
- **Where**: under the seat's line in the game's panel, opened by a button beside the seat's
  counters, one seat's at a time (a second closes the first) and none in another room. A kind
  of piece is its look's picture (`picture`, or `pictures` by the color word: appearance format
  15) and "4/6", faint when none are left, or, with no picture, its color's dot and its name.
  A row is its words after a box, filled when done, its words faint until then. A row's `note`
  is not shown: the panel has no hover cards.
- **The panel scrolls** rather than run past the window: it ends a margin above the line along
  the window's bottom, and the wheel over it scrolls it, not the camera.
- **Later**: a row's note, and the card drawn on the board before each seat (`seat_boards.rs`).

### An action panel (2026-12-04)

A prototype, as built (`src/action_panel.rs`, appearance format 16). It names no game: the look
says which picture stands for which actions, and the server what may be selected and what each
action is called and does (`ActionDef::hint`, from API 1.49's `ActionDTO`).

- **The look**: `[[action_panel.icons]]`, each with the `actions` it stands for (a selection's
  `action`, as `[play] lit` names them), an optional `picture`, and `pieces`, the piece a choice
  of it stands for where its selections name none. Sixteen icons at the most, an action in one
  icon only, and a picture the client has, or the look has a problem.
- **Where**: a card along the window's bottom, over the line of keys, centred between the game's
  panel and the rows of buttons at the bottom right. It shows while this client has a seat in a
  game not yet over; on another seat's impulse every icon is faint.
- **What a click on an icon does** follows from what comes next towards its selections: one
  choice, made; several, shown in a row over the card, each its piece's picture; a click on the
  board, whose positions it lights. An icon without a picture is its choices themselves, side by
  side. Every other choice the game's panel would have offered as a button (an action, not a
  piece or a count) is a tile with its label, and the game's panel then offers none: *Play*,
  *Back*, pieces and counts stay there.
- **Pointed at**, an icon that may be chosen is rimmed and glows in the paint of the seat being
  played, the card of words says its label and hint, and the positions its selections go to next
  are lit on the board whatever the player's setting (`PanelAim`, read by `board::show_turn`).
  Chosen (its row open, its positions lit, its choice made, or its selection waiting for *Play*)
  it stays so until the move goes on.
- **A click on the board that could begin several selections** begins one of the chosen icon's
  (`Turn::prefer`): with moving chosen, a click on an area where something could also be built
  moves from it, where before it began nothing.
- **Sounds**: the pointer coming onto an icon that may be chosen ticks, softly and higher than a
  piece picked up (`Cue::Point`); a choice made tocks (`Cue::Choose`). Both are files the client
  already has.
- **Later**: an icon's cost (the web page shows what each action costs now, from its page
  script), a key for each icon, the panel in a headset (it is the window's alone), and the
  tiles' own pictures.

### A crowd's move, a supply off the table and what a choice costs (2026-12-04)

As built, after the action panel was first played with (`src/board.rs`, `src/action_panel.rs`,
appearance format 17):

- **A crowd's piece moved by the move being built stands where it went, alone.** Where pieces
  gather as a crowd, the pieces of one kind and color at a position are one model with their
  count over it, and a crowd has no top: carrying "the top piece" carried that whole model, its
  number with it (a unit moved out of a group of five showed as five, sunk into the map), until
  the move was played. Now such a board is drawn from the position as the move leaves it
  (`crowd_after`): each piece a selection has put somewhere (`Turn::moved`) is taken from among
  those where it was (the last of the kind it names, of the mover's color) and drawn among those
  where it went, and nothing of a crowd is carried or lifted. Only for the turn of the position
  shown (`Turn::asked_at`), so a move played is not made twice for a frame.
- **What a move puts down is never the client's own stone** in a game whose look gives its
  pieces models: a selection that names no piece (a unit recruited) is shown as the piece the
  look's action panel says its choice stands for (`ActionIcon::pieces`), or not at all. So is one
  that names what is no kind of piece (decision 57).
- **`[supply] off_table`**: a seat's pieces left to place are not laid beside the board, for a
  game whose own choices (its action panel's) bring them on and whose panel counts them.
- **`[action_panel.costs]`**: the view's map of what each choice costs now, by its value. Its
  number is on a disc over the icon's corner (on one standing for a piece always, on another
  where it costs something) and on its card, in the look's words. **`[action_panel.facts]`**:
  the view's list of each kind of piece a seat has, by `id`, and the fields of it the card of a
  choice standing for one says (a unit's strength), each in the look's words. Both read the
  view by the names the look gives, as `[panel] counters` does: the client knows no game's.
- **Later**: a crowd's piece lifted while the player chooses where it goes (it would be a model
  of its own, split from its kind's), and a piece's card on a board of crowds (`piece_words.rs`
  says nothing there).

### A battle, its parts and its dice (2026-12-05)

As built, after a battle was played through in the client and found to tell the player nothing:
a battle was declared, the server went through every part it could in one move (no ability to
use before the dice: straight on to them, and on to whatever waited on a choice), and the
player was next asked which unit takes a hit, or where a unit that must fall back goes, with no
word of the dice or of the battle (`src/battle.rs`, appearance format 18):

- **`[battle]`**: where the view keeps the battle under way (`view`), and how the card says it:
  its heading (`title`), its `parts` in order (the view's `part`, each with its words), the part
  the dice are rolled in (`roll`), what a die's `faces` mean (the least face that gives each),
  and what each side takes (`results`: a field of the view's side and its words). The client
  knows no game's battle: the view says where it is, what part is under way, each side's seat
  and dice, and the abilities of the part that ask for a choice.
  A side may be of the board's own pieces, which no seat plays: the view gives it a `name` and a
  `color`, and the look that color's paint and emblem, as it has them for a seat's.
- **A card over the board** names the battle and lights the part under way, those behind it
  done, those ahead faint; lists the abilities of that part (the one the game waits on
  brighter); and, once the dice are thrown, each side's dice, each lit as its face means, and
  what it takes.
- **The parts a battle went through in one move are lit one at a time**, a moment apiece
  (`battle::STEP`), from when it moved on, so a part with nothing to do in it is still seen to
  pass. A battle under way when a game is opened is shown where it is at once.
- **The dice are thrown on the battle's position** as the card comes to the roll (and again if
  they change there: a reroll): each side's in a row of its own, ahead of what stands there, in
  its seat's paint, tumbling down to the face rolled, with a ring under each in the card's color
  of what it means. Once the battle is over the card and the dice stay for that position and go
  with the next move; one over before the client saw it is not shown.
- **Two battles one after the other** (2026-12-19): an ability may have a battle of its own fought
  before the one declared. The view says what such a battle came about by (`by`: the ability's
  name, on the card after the title), which also tells it from another between the same seats at
  the same position, and keeps it beside the one that follows (`earlier`: the same fields, over).
  The first is shown to its end and lies there to be read, then the second is shown from its
  start, also where one move decided both. Both keys are the view's to give or leave out.
- **Later**, found in the same play-through, and since done (*A move in words, and a battle
  played by clicks*, below): the panel's question before *Play* was the move's notation, and
  after an action that is a click on a position (not a move) was chosen it said "Click or drag
  it where it goes"; a unit that must fall back was not marked on the board (its selection
  named a piece and where it goes, not where it is); a unit the move removes stayed on the
  board until the move was played.

### A piece called up through a portal (2026-12-05)

A game whose pieces are brought onto the board by an action (a summoning) may show it: the piece
rises out of a portal that opens where it arrives, while one of its color there calls it up
(look format 19). Nothing here knows any game.

- **The key** (`appearance::PieceLook::rises`): the actions, by id, that put this kind of piece
  on the board by a portal. A piece new on the board whose selection was one of them (its `to`,
  and its kind and color where the selection names them) is not dropped in: it starts its whole
  height under where it will stand, hidden, and rises out of a round portal (`portal::round`,
  half again as wide as the piece) once it has opened (`portal::Emergence`: the portal opens half
  a second after the move is shown, the piece rises over a second, and the portal closes behind
  it). The portal is the passage's (`portal.rs`); a move played meanwhile ends it at once. An
  action it names that is no action of the game is said once when the game is opened.
  An action whose move names no position (`board::called_up`, 2026-12-23) raises such a piece
  wherever it is new on the board, whoever played it and whoever's it is: one that is called for
  first, and comes only once the other seats have answered, comes by the last of their answers.
  An action that is many choices, each listed by the game as its own, is named with the one that
  raises the piece (`board::choice_of`, 2026-12-27: a move's action and what it names, joined).
- **Two moments** (`rig::RISES`, `rig::CALLS`): the piece plays `rises` as it starts up, and the
  pieces of its color where it rises that have a `calls` clip play it as the move is shown: only
  the one on a badge's piece there (a gate's keeper), if one of them is. A figure's clip of
  calling holds a hand up for the half second before the portal opens and the second the piece
  takes to rise.
- **Not done**: only one kind has a clip for it so far. (A piece that joins one of its kind and
  color in a crowd was counted, not drawn again, so nothing rose: since the next entry, it is a
  model of its own and rises.)

### Submit in the tray, a choice by a glowing piece, and no counted crowds (2026-12-05)

Three things a player of an action-panel game found slow (look format 20). Nothing here knows
any game.

- **One Submit** (`appearance::ActionPanelLook::submit`, `Turn::submit`, `action_panel::Press::Submit`):
  the look may name the choices that end a turn (`done`). Such a choice gets no tile of its own:
  while the move may be sent, or one of them made, the panel's last tile is **Submit**, which
  makes it and sends the move (Enter does the same). The game panel then shows no Play button of
  its own, so a turn ends with one click, always in the same place.
- **A choice by a piece** (`picks.rs`, `aura.rs`): the look may name choices that say whose
  pieces an action is against (`[action_panel.picks]`: a choice and the color whose pieces it
  names) and the kinds each action is against (`[action_panel.against]`). Once the action is
  chosen, the pieces a click would choose by glow red, breathing (the piece's own mesh drawn
  again round it, inside out, its light added: `aura.wesl`), and their position is not lit, so
  the click goes on the piece. A click on one makes all the selection's remaining gestures
  (`PieceAim`, `play::click_at`). Where two selections want the same piece told apart, the click
  is one on its position and the panel tells them apart.
- **No counted crowds** (`crowd::groups`, `Kit::crowd_scale`): in a crowd, each piece is a model of
  its own, with no number over it. Every piece of the board is drawn at one size: its full size
  while every position's pieces fit, else as small as the fullest position needs (`crowd::fit`),
  never under the look's `crowd_least`. The move being built counts (a unit moved into a full area
  makes the whole board smaller before it is sent), and the board grows back when there is room.
  Pieces alike at one position are told apart by their order there (`PieceAt::nth`), so one that
  stays is moved, not dropped in again.
- **Not done** then: a piece the move being built takes away was drawn until the move was sent
  (done since, below); the badges' pieces were sized by the position as it is (done since: a
  preview stands where the piece will, 2026-12-06).

### Aiming the camera at a place, for pictures (2026-12-05)

A script's picture of a game had to move the camera by sending the window wheel turns and drags,
which a software renderer at two frames a second takes unreliably (#235). Now a place on the
board is named instead (`aim.rs`):

- **`--center-on POSITION[,POSITION...]`**: each time a board is put on the table, the camera
  looks at these positions, or at a piece standing at one (`PIECE@POSITION`, halfway up it),
  from as far as frames them all with a little of the board round them. `--view Y,P,R` gives
  the angles, and the distance unless R is 0; its X,Z,H is refused beside it. A piece not yet
  on the board is waited for, 600 frames at most, then said in the log.
- **F**: the camera looks at the position under the pointer, keeping its angle and distance.
- **`--no-panels`**: every panel hidden, for a picture of the table alone.
- **`board::Places`**: where a position's middle and a piece are on the table, for whatever
  aims at them.

So one run takes the picture by itself: `--watch ROOM --center-on cultist@east-africa --frames
160 --screenshot shot.png`. Neither new option is carried on to the program a self-update
starts. Not done: moving the camera while a run goes on, other than by F (a key a script under
Xvfb cannot send without a window manager to give the window the keyboard).

### A board of stone, and the seats' emblems that say whose turn it is (2026-12-05)

A game of several seats round a map wanted its turn read off the table, not only off the panel
(look format 21). Nothing here knows any game.

- **A board of the look's material** (`[board] material`, `board::slab_material`): the slab,
  its rim, its sides and its round spare spaces are of a material of the look's in place of the
  board's wood (a slab of stone), mapped in metres as a wood is; the player's choice of wood
  then changes nothing of it. The margin a look may ask for is up to 6 spacings now
  (`appearance::MARGIN_MOST`), room for what is set into it.
- **Emblems** (`[emblems]`, `emblems.rs`): for each seat whose color the look names, a piece of
  the look set into the board's margin on the seat's side (`base`), on the line from the
  table's middle to the seat, half way across the margin, turned to be read from the seat
  (since 2026-12-14 square to a side of the margin instead, with what lies beside it: *Each
  seat's things square to a side of the slab*); `sunk` of it is under the board's top (nothing is cut out of the slab: its top hides what is
  under it), and the seat's own piece (`piece`) stands in its middle where the base's
  `rests_at` says. Both are drawn `size` times what they are on the board, and dressed as any
  piece is (parts, a line round them). They only show.
- **The turn's light** (`highlight::Beacon`, `cell_glow.wesl`'s beam): while it is a seat's
  impulse and the game is played, its emblem has a line of light round it in the seat's paint,
  spilling outward over the board, and streaks of the same light rising from it into the air,
  each its own height, two stretches of light running up each one. The paint is made light by
  its hue alone, so a dark paint is as bright as a pale one. It is the highlight's own shader
  with one more part, tuned for a camera that blooms and one that does not as the rest is.
- **Not done**: no hole is cut in the slab, so a base cannot be sunk below its own floor; a
  board with no slab (`on = "table"`) has no emblems; nothing sounds as the light moves on.

### A choice among orders of the seats, made on a wheel (2026-12-05)

A game whose first seat chooses which way round the table play passes wanted that choice made
on the table's own pieces, not on two buttons (look format 22). Nothing here knows any game.

- **The look says** (`[wheels]`, `wheels.rs`) which of the game's choices are shown as wheels,
  where the view lists the seats in the order each gives (`order`: `ext.view.<order>.<choice>`),
  the piece each wheel is and which way round it its order runs (`choices`), each seat's piece
  by its color word (`seats`), and where and how large those lie on a wheel (`radius`, `size`,
  the wheel's `rests_at`). What shows the way on a wheel (an arrow) is its model's.
- **Shown when the choices are all the turn has to say**: every choice offered is one of the
  look's and no click on the board is. The window is darkened and the wheels stand side by side
  over it, each seat's piece on each in that choice's order, the first at the top, with the
  choice's label under it and the view's words for what is asked over them. Two orders that
  are each other's reverse from the same seat put every seat in the same place on both wheels:
  only the way round differs.
- **A click on a wheel makes its choice**, and sends the move where the server says that is
  the whole of it (`Turn::end_with`); where the impulse goes on, the turn does, and *Back*
  brings the wheels back. Either way the window is as it was at once. The pointer over one lifts it and lights the ground under it in the paint of
  the seat being played. *Look at the table first* takes the wheels away for that turn: the
  choices are still on the panel.
- **Drawn as the table's pieces are**: `board::show_wheels` lays them of the board's own kit on
  a stage under the board, on a render layer of their own, so they are dressed as any piece is
  (parts, toon, a line round them); a camera of `wheels.rs` draws that layer into a see-through
  picture, lit as the table is (`scene::light_overlay`), which the interface shows over the
  darkened window. The camera and its sun are there only while wheels are shown.
- **Not done**: only the seat that chooses sees them (another seat sees the panel's words).
- **Decided (2026-12-05, the maintainer): a board's seats stay where they are**,
  counter-clockwise in seat order (`TAU * i / seats`), though a card table's sit clockwise
  (`card_layout::seat_turn`) and an order a game calls clockwise so passes round a board's
  emblems the other way.

### What each seat has, counted beside its emblem, and a flame (2026-12-05)

A game that keeps two numbers and a pile of hidden tokens for each seat wanted them on the
table, by the seat's emblem, not only in the panel (look format 23). Nothing here knows any
game: the look names the view's counters and the piece that stands for each.

- **A counter is a piece and a number** (`[[tallies.counters]]`, `tallies.rs`): the piece
  stands where the look puts it from the emblem's middle, as the seat sees it (to its right,
  towards it), and the number is engraved in the board beside it, read from the seat's side,
  in the cut the board's coordinates are made with. That cut is cut wood's, so a look may
  tint it (`cut`: on a board of stone, the dark of the stone's joints). First it floated on
  `counts.rs`'s plate, turned to whoever looks; the maintainer wanted it stamped into the
  stone (2026-12-05), which also keeps it still while the camera turns. A dark cut on dark
  stone was then hard to read, so a look may ask for a line round each number in its seat's
  paint (`rim`): the atlas's glyphs grown all round, made from the atlas itself at run time
  (no new file of the pipeline's), drawn flat under the cut in the paint made light.
- **A counter is a pile** (`[[tallies.piles]]`): that many of a piece in stacks of at most
  `most` (three unless said), each piece a little aside of and turned from the one under it,
  further stacks to the seat's right. What is past the board's edge lies on the table.
- **A seat looks at its own pile**: where the look names the view's list of what each piece
  is worth (`values`) and the view has one of the right length for a seat, which a server
  that keeps it secret lists for the viewer's seat only, that pile takes a click. The window
  darkens and the pieces are shown one by one, each as the piece the look gives its worth
  (`faces`), the one under the pointer lifted and lit; any click puts them back. Nothing is
  sent: it only shows. A seat with no such list has a pile that only shows.
- **Pieces turned face up** (`shown`, 2026-12-05): where the view lists what those a seat
  has shown are worth, to everybody, they lie in the pile as their worths' pieces, before
  those face down and in stacks of their own, and anybody's click looks at them. The seat's
  own look shows them with those it still holds, which are labelled face down. A look at a
  pile shows twelve at the most (`spread::MOST`): a longer one is cut short. In a headset the tokens
  themselves are brought to the player since 2026-12-26 (`tokens_aloft.rs`; VR, step 10).
- **One overlay for both** (`spread.rs`): the wheels' darkened window, row, camera and hover
  became a module that knows neither wheels nor piles; each says what it shows in `Open` and
  the board lays the pieces on its stage. The wheels behave as they did.
- **A material that burns** (`shading = "flame"`, `flame.rs`): a shader of our own that moves
  a flame's mesh in the vertex shader by what the mesh's texture coordinates say of it and
  draws it in the look's two paints, as flat as a cel. It rides the toon registry, so every
  place a look's material is built reaches it; it has no depth prepass and no line round it.
- **Not done**: a pile's pieces are not carried to and from it as the count changes (they
  appear and go); a headset shows the spread on its window screen as it does the wheels,
  untried; the flame is not seen by ambient occlusion or depth of field's focus (no
  prepass), which at a small piece's size does not show.

### Pieces offered up, kneeling until they are taken (2026-12-05)

A game in which some of a seat's own pieces are chosen, one by one, to be sacrificed and then
taken all at once by a choice of its own wanted them chosen on the board, not on the panel, and
the choice seen before it is made (look format 24). Nothing here knows any game: the look names
the actions (`[action_panel.offer]`).

- **Chosen by a click on the piece** (`choose`, `picks.rs`): a selection of such an action that
  needs only clicks, at most one on a position and one on a kind, is a pick among the seat's own
  pieces where it stands (`from`): those glow red, as an enemy's do for a pick against it. The
  server names the piece's position as `from` and no `to`, so no ghost is drawn.
- **Each piece chosen kneels** (`board::show_offered`): it plays its `offers` moment once and
  then its `offered` one round and round (`rig::Holds`), glows no more, and another of its kind
  there is picked next. Which one kneels is the board's choice among those alike: one not on a
  badge (what keeps the badge goes last), and the last of them first. *Back* makes it stand again.
- **Taken by a choice of its own** (`take`): it is never made for the player, even when it is
  the only one left (`Turn::keep`), so it is a tile on the panel, labelled by the server. Once
  made, the pieces it took leave the board (`take_offered`) before the server says so.
- **Not done**: the pieces taken vanish (no fall or fade); the moments are only those of a figure
  with a skeleton, so a piece without one just stops glowing.

### A slab of places beside each emblem, and tablets chosen among (2026-12-06)

A game in which each seat earns tablets of rules, each by meeting one of its own requirements,
wanted the requirements and the tablets earned read off the table, and the choice of a tablet
made on the tablets themselves (look format 25). Nothing here knows any game: the look names the
view's lists and the pieces.

- **A slab beside each emblem** (`[slates]`, `slates.rs`): a piece of the look lying where the
  look puts it from the emblem's middle, as the tallies do, with places cut in it at points of
  its model the look gives. Each place has the view's words written on its floor
  (`ext.view.seats.<seat>.<sockets>`: `words`, `done`, `tablet`); where the view says a tablet
  lies there, a tablet of the look lies in it, its rim the part a seat's look paints, worn as
  the color the view gives it, and the tablet's title and words on its face.
- **Words on stone** (`inscriptions.rs`): a game's words, any length and any letters, which the
  engraved glyphs cannot be, are set in the interface's typeface into a picture of their own by
  a camera that draws once and goes (in the run's first seconds it stays until four seconds
  after the first began: the first drawing of words into a picture is made ready over some
  frames, and one drawn before then came out blank); the picture lies on the face, see-through
  but for its words, lit as the stone is. Small on the table (256 pixels across), large where looked at
  (768). A picture of words has no smaller levels, so on the table, far off, it shimmers a
  little; there it is too small to read anyway.
- **Looked at by anybody**: a click on a slab shows it large over the darkened window (the
  spread's), standing to face the player; any click puts it back. Public, at any time. In a headset it is
  picked up instead (*VR*, step 14). A
  spread's stage says how much wider than deep each thing's share is (`Stage::wide`), so a
  slab fills the window's width rather than a square.
- **Tablets to choose among**: where the view lists the tablets a choice offers
  (`ext.view.<offered>`, by the value of the action each is chosen with) and they are all the
  turn offers, they stand large side by side over the window, the one pointed at lifted and lit
  as a wheel is; a click makes its choice as its button would, and *Submit* sends the move. The
  tablet then lies in its place once the server says so. A tablet's title is on it, so it is
  not written under it again (`Item::on_it`); the card of words says the title and the rule.
- **Not done**: a tablet is not carried from the choice to its place (it appears there); a
  place's words on the slab looked at have no card of their own; nothing reads the words aloud
  beyond the spread's labels.

### A pen beside each emblem for what a seat holds (2026-12-06)

**Until 2026-12-26**: what a seat holds is lights on its emblem now (*What a seat holds, as lights on its
emblem*, below), and no look's pen is laid.

A game in which a seat captures the pieces of others and holds them until they go home wanted
them seen on the table, by the seat that holds them (look format 28). Nothing here knows any
game: the look names one of a seat's details of kind `pieces` (API 1.49) and the piece the pen
is; the server says what the detail holds.

- **A pen beside each emblem** (`[captives]`, `captives.rs`): a piece of the look lying where
  the look puts it from the emblem's middle, as a slab does, with a floor at a height of its
  model and a room on it the look gives. The detail's pieces stand on the floor, each a model
  of its own in its own color, facing the seat that holds them: in rows, the far one filled
  first, each row half a place aside of the one before where there is room, so the far ones are
  seen between the near ones. As large as on the board while they fit, and further apart where
  there is room to spare; once they do not fit, all smaller together, as large as the rows
  that fit them largest allow (`captives::lay`). Laid again only when what the detail holds
  changes (`Floor`).
- **Looked at by anybody**: a click on a pen, or on a piece in it, shows it large over the
  darkened window, with what stands in it; any click puts it back. Seen from further towards
  the seat than a slab is (`board::PEN_TILT`), so the pieces show their fronts, not their heads.
- **What marks it is the look's**: the one game that has it draws a pit cut in a slab of stone,
  an iron chain lying round its lip from ring to ring.
- **Not done**: a piece captured is not carried from the board to the pen (it appears there,
  and is gone from the board, as the server says); the pieces stand still in it, in their rest
  pose; a seat with no pen in its look's emblems has none.

### What a move carries along, where it goes (2026-12-06)

A selection that leads a line of stones on (a head, the tail after) names only where the head
goes: the stones that follow were left where they stood, and the server's preview's stamps
showed the new spaces bare, so a player placing another stone did not see the board they placed
on. Nothing here knows any game: what moved is found from the preview (look format 29 for the
glow).

- **Carried where the preview has them** (`shifts.rs`, `Shifted`): each piece gone from where
  the move being built shows it is paired with the nearest like piece the preview has new, each
  selection's preview from where the one before left them, so a stone moved on stays that stone:
  carried there and solid, a stone placed from a bowl carried on with it, and one taken off where
  it went hidden. Back undoes each as it undoes the selection.
- **The piece leading them glows** (`[tints.KEY] glow`): a tint of the view's with a glow in the
  look glows the piece on its position in that paint (`glow_tinted`), wider than a pick's red,
  while a look's `[play] lit` lights where it may go.
- **Not done**: the stones jump to their new spaces rather than slide along the line; pairing is
  by distance, so a game whose pieces cross each other's paths may see two swapped.

### Choices as pieces along the bottom (2026-12-06)

A choice of how many of something to take was a row of buttons in the game's panel, read and
not seen. A look's `[action_tray]` (format 30) shows such choices as the pieces they are about,
floating in a row along the window's bottom, over the table. Nothing here knows any game.

- **What shows each is the look's**: `[[action_tray.choices]]`, left to right, each an action's
  value, the piece it is shown as and how many (1 to 4: side by side, a triangle, a square), in
  the seat's color. The game's panel offers no button for one the tray shows.
- **The table stays free**: not darkened, and only the pieces take the pointer, so the camera
  turns and pans and the board is clicked as ever while the tray is up.
- **Pointed at, it glows and grows**: an aura in the seat's paint round each piece's body (not
  its inlaid marks, whose glow would veil the face), and a little larger.
- **Not done**: the pieces do not fly to where they go once chosen, and the tray has no keys.

### A tray the bag stands on (2026-12-06)

- **What**: a look's `[bag]` may have a `tray` (format 31, `src/bag_tray.rs`): a model of the
  look's own, smaller than the board, standing beside it where the bag would stand alone, with the
  bag in its middle at `bag_size` (half, where not said). In each socket the look names lies a piece of
  its kind, and beside it how many of that kind the bag holds is engraved, from the view's
  `supply` (`Position::view_supply_of`), cut again as it changes. What else the model carves
  (arrows between the sockets, a game's own) is the model's: the client names no kind and
  draws nothing between them.
- **Why a model**: the sockets and what is engraved round them are one piece of wood, made by
  the pipeline as any carving is; the client knows only where the sockets are and where each
  count goes, in the model's own metres.
- **Not done**: the stones in the sockets only show what the bag holds; a click on them does
  nothing.

### Units moved by a click on them (2026-12-06)

A move of several units, each from an area to another, was a click on the area, the unit's name
among the panel's buttons, then where it went; what it moved stood solid where it went, as if
played. A look's `[action_panel] moves` (format 32) names the selections that move one of the
seat's own pieces.

- **They glow, and a click picks one up**: once the panel's icon for them is chosen, and again
  after each one while nothing is chosen towards the next, each piece one may move glows in the
  seat's paint (`picks.rs`, `Pick::moves`), its area not lit. A click on it makes the click on its
  area and on its kind (`Turn::enter_picked`, the start of a selection); where it may go is lit,
  and the pointer there shows it there see-through. Where one of the kind there would leave a post
  of its own by a gesture of another name, a click moves one that does not.
- **Another seat's, where a move names one** (2026-12-27): a gesture may say whose piece it is
  (`kind@color`: one this seat has the say of for now). It is picked up, sent off or takes a hit by
  a click on one of that color, beside the seat's own of the same kind.
- **Moved, see-through until sent**: where pieces stand as a crowd, each a move has taken to
  another position is drawn there see-through (`crowd_moved`), as a carried piece is where it
  lands on any other board.
- ***Submit* says what it makes**: where it is a choice the look says ends the turn, it is called
  as the game calls that choice (Done).
- **Not done**: the one on a post is moved by a click on it only where it is the last of its kind
  there; else by a click on its area and its name on the panel, as before.

### A picture sunk in the slab (2026-12-06)

A map lay on the slab's top, flush with the stone round it. A look's `[board.areas] sunk` (format
33, at most `SUNK_MOST`) lays it that far below the top, in a hollow cut to the picture's size:
the top round it (`slab::top_around`), the hollow's walls and floor (`slab::hollow`), all of the
board's material. The picture, its areas and the pieces on them are as much lower (`Kit::surface`);
a position the look gives no area stays on the top beside it (`Kit::raised`), and so do the
emblems, tallies and seat boards on the margin. Every picture board may say it, of any size.

- **Not done**: what is drawn from `Footing` alone (arrows) stands at the
  picture's height, so on a position beside a sunk picture it is under the top. No look has such
  a position yet.

### Water that moves near its shore (2026-12-06)

A map's seas were still. A material's `waves` (format 34) names a grayscale picture over the
mesh's own texture coordinates: white at a shore, fading to black as far out as the waves reach.
Its twin (`waves::WavesMaterial`, registered by `Toons::add` as the toon and flame ones are) is
the `StandardMaterial` lit as any other, its color lightened towards a pale foam along narrow
crests, 2.5 across the reach, each taking four seconds to come in as far as the next, faintest
far out; a slow swell along the shore keeps them from being copies of the coast. The game's own
script makes the picture, as it makes the map's: the client knows nothing of seas.

### No ring for the last move on a map, and every action on the panel (2026-12-07)

- **A picture's areas have no last-move mark**: neither the board's own ring nor the rings in the
  seat's paint (`last_move.rs`). Round where units came from and went to, in a picture's middle,
  a ring said nothing their places did not and looked out of place. Boards of cells and points
  keep theirs.
- **Every action open that no icon stands for is a tile on the action panel**, even where a click
  on the board would make it (`Turn::choices` leaves those out of the game's panel, as a button
  that repeats a click): an ability whose places nothing else goes to was on neither, and could
  be found only by clicking the place. Not the choice *Submit* makes.

### A track cut into the margin (2026-12-07)

A game's track of steps (what each costs, and a marker on the one reached) was only words in the
panel. A look's `[track]` (format 35) cuts it into the slab: a round space for each number of a
list in the view, the number engraved on its floor with a line round it, and one more past them
with a piece of the look lying in it (the end). Where it goes is the client's (`track::row`):
along a side of the margin, in the longest stretch left free by what lies round the seats'
emblems (`[emblems] reach`, how far along its side), the far side first, smaller where the
stretch or the margin is; the slab's top is then cut round the spaces and the picture's hollow
together (`slab::top_with_holes`, a small ear clipping: no crate). The marker is a seat's light
in the look's paint made a shadow (`Beacon::dark`, multiplied), so it may be black.

- **Not done**: a track on a board of several slabs, or with no free stretch (it is then not
  laid); the marker moving from one space to the next (it is there at once).

### A flame as strong as its count, and rounder stone (2026-12-07)

A tally's brazier burned the same whatever the count beside it. A look's `burns` on a tally
(format 36) says the count at which its piece's flame burns fullest: with less it is smaller
(scaled about the flame's root, so it still rises from the coals) and dimmer, with more no
fuller, and with none it is a thin wisp of grey smoke, broken into rising puffs. One material
serves every brazier, so the strength is each mesh's own: Bevy's `MeshTag`, which the flame
shader reads (`flame::Burning`). A slab's top edges were sharp at the 5 mm the client rounds
them: a look's `[board] round` rounds them more, and a sunk picture's hollow and a track's
spaces now have their lips rounded too (`slab::rounded_hollow`).

### A move in words, and a battle played by clicks (2026-12-12)

A game of several seats round a map was played through in the client, every seat clicked
(Xvfb), through its setup, a piece placed, a move of several units, a piece called up, a
structure built, a battle with a kill, a pain and a retreat, a reward chosen, and the phase
that ends the round. Nothing here knows any game.

- **The move in words**: the question before *Play* (or *Submit*) says the selections made in
  the definition's words (`game_panel::selection_words`: an action's label, a piece's, the
  positions' names, API `PositionDTO.name`), the notation only where a game gives none. An
  action chosen asks what its definition says it asks (`ActionDef.impulse`), else "Click where
  to play." where nothing is in hand. **Actions opened on the action panel** say what they ask
  before anything is clicked (`opened_asks`: a piece to move, or the definition's question). A
  choice of a kind of piece is labelled by the piece's label (`choice_label`).
- **A piece that must fall back** (every selection moves it from a position it does not have
  clicked, as a retreat's does once its server says where from) glows as one being moved does,
  and a click on it picks it up (`picks::falls_back`); where it may go is lit as before. An
  area's ring is wider, to be seen on a bright map seen whole.
- **What the move being built takes off a crowd** (a unit a battle kills, whose selection names
  a kind and no position) is drawn no more once the server's preview of the selections made
  has it gone (`board::take_previewed`, `Turn::preview_of`), and sizes the board and the
  badges' pieces as the move leaves them, until the move is played or taken back. A crowd no
  longer reads `Turn::leaves_off` (pieces above those that stay: a crowd has no top).
- **What the turn asks, of the move being built**: the tablets a choice offers and the wheels
  are headed by the preview's question, as the panel is (a reward earned, not "Choose an
  action."); the action panel's costs and words read the preview too (a choice priced by a
  phase the move begins shows its cost on its tile).
- **Not done**, found in the play-through: the battle's card lights the part of the game's
  position, not of the move being built (a kill assigned, it still lights *Kills* while the
  panel asks for the pain); a kill or a pain is assigned by the panel's buttons, not by a click
  on the unit (its selection names no position: the battle's area would have to be its `from`,
  as a retreat's now is); the wheels over the window reach under the game's panel, and their
  *Look at the table first* over the action tray, which shows the same choices again behind
  them; the choices of a group with no question of its own (which piece to call up) keep the
  position's question; ending a phase with nothing done is two clicks (*Finish*, then
  *Submit*) where the look does not name its choice among those that end a turn.

### A place that sounds like itself, and the big moments heard (2026-12-12)

- **Ambience**: an environment may name a loop of its own sound (`ambience`), played quietly
  under the game for as long as the table stands there and crossfaded over 2.5 s as the place
  changes (`ambience.rs`). The garden has still air among trees with a bird now and then and a
  thread of water; the sanctum a fire a little way off and a low wind in its vault; the plain
  table none. *Settings, Ambience*: *Quiet* (the default, half as loud), *On*, *Off*
  (`ambience` in `config.toml`). **Recorded, not synthesised**: cut from CC0 recordings on
  Freesound, fetched by URL and checked by SHA-256 as the scanned textures are
  (`assets-src/sounds/ambience.py`), each a loop crossfaded into its own start, mono Ogg, about
  -35 dBFS RMS with peaks under -20: well under the effects. Freesound serves its own Ogg of a
  recording without signing in, and only that, so the pipeline fetches that.
- **The big moments**, whoever plays them, with soft defaults for every game a look may replace
  (`[sounds] roll`, `rise`, `taken`, look format 38): each of a battle's dice as it lands
  (`battle.rs`, varied in pitch as captures are), a piece as it starts up out of a portal
  (`board::rise_pieces`), and a piece taken off the board by a move shown, where no tray keeps
  it (`sounds::taken`: fewer of a color than before, or fewer in all where pieces turn over).
  A battle that begins has one only where the look gives it (`fight`, format 70).
- **Not done**: nobody has listened yet (an agent cannot); sound placed in the room (a stereo
  field, the brazier to one side); a different loop by night or day; the win and loss crowd,
  still the synthesised placeholders.

### The battle card follows the move, and a hit is assigned by a click (2026-12-12)

The rest of what the play-through before found, and a second one: a game of five seats round
a map, every seat clicked, through setup, things called up, a reward and its tablets, an
action of a seat's own, two battles with a kill, pains and retreats, the phase that ends the
round, and on to the end through the API. Nothing here knows any game.

- **The battle's card reads the move being built** (`battle::source`): while a turn for the
  game's position is being built and nothing older is looked at, the card is the server's
  preview of the selections made, one move on, so a kill assigned lights the next part at
  once; a battle the preview ends stays for the move it ends in. Its steps and dice are still
  keyed to the move they are of.
- **A hit assigned to a kind of piece where it stands** (a selection that names a piece and
  its `from`, and no position of its own: one gesture of that kind left) makes those pieces
  glow as ones being moved do, and a click on one makes it (`picks::named_from`;
  `play::sense`, `PieceAim`).
- **A spread keeps clear of the game's panel**: in a window, what darkens it stands to the
  panel's right and above the bottom line (`spread::padding`), and the action panel is hidden
  while it shows (`Open::darkens`), so *Look at the table first* is not over the same choices
  again. A headset's overlay keeps its whole picture.
- **The game's panel is drawn again when an icon of the action panel is opened**
  (`game_panel::redraw`, `PanelAim`): before, an icon's question waited for the next change of
  the position.
- **Ending a phase with nothing done is one click** where the look names the choice among
  those that end a turn (`[action_panel] submit`): the private looks now do, and their server
  says the turn is over with it.
- **A selection's words** leave out a "piece" the game names no piece by that the choice's
  label already says (a reward taken: "Second Wind", not "Second Wind: second-wind").
- **Not done**: a single legal place is still clicked (an action with one place it may go is
  two clicks, the action and the place); tablets offered stand in one row, small where there
  are six (their words are on the card the pointer brings); a tablet chosen still waits for
  *Submit* (decided 2026-12-06, the wheels send theirs: for the maintainer); a thin model is
  clicked on its base or body, not its wings (Bevy's ray cast, as the supply's was); the
  game's panel counts the position's numbers, not the preview's. (The tablets, the thin
  model and the panel's numbers: done in the section after.)

### A game opened draws at once, and what the last play-through left (2026-12-12)

Found playing a map game of five seats, every seat clicked; nothing here knows any game.

- **Nothing on the table is black as a game opens.** The warm board (`warm.rs`) compiled the
  board's wood and the pieces, but not what a look makes its board of: a slab of stone, its
  cells, a picture (`board_materials`, and the picture on its own mesh), so for a second the
  slab and the map were black, the prepass's depth over the clear color. And a look that
  suggests another place moved the camera to a sky still loading: a pipeline is made for a
  view with the sky's light or without, so everything was made again without it and drawn
  black for two to three seconds more (on the maintainer's GPU, under gamescope). Every
  place's sky is now loaded from the start and kept (`scene::Skies`; three pairs, 6 MB of
  files). Measured opening a game from the main screen, pictures every half second: black
  for about three seconds before, none after.
- **A piece on the board is clicked on a box of its model's size** (`SimplifiedMesh`, as the
  supply's pieces are), so a thin figure is clicked on its wings and arms, not only its body.
  A crowd's pieces stand apart by their boxes already, so one box does not cover another.
- **A battle's dice land clear of what stands there** (`battle::clear_ahead`): the rows go
  just in front of the nearest piece they would land on, among the battle's crowd or beside
  it, and no further than twice the reach they had.
- **The game's panel counts the preview's numbers** while a move is built
  (`WatchStatus::shown`, as the board does): a cost is counted as the selection that spends it
  is made.
- **More than four things spread over the window stand in two rows** (`spread::ROW_MOST`,
  `Stage::at`, `spread::rows`), the first the longer, the second in the middle under it, each
  larger: five tablets in a 1280 x 720 window are 274 px wide in place of 137, and their words
  read. Their words under them, where they have any, lie over the foot of their share. A
  tray stays one row along the bottom.
- **Still for the maintainer**: whether a tablet chosen sends the move without *Submit*, and
  whether an action with one legal place takes it by itself.

### A track round a corner (2026-12-12)

A track along one side read as a ruler laid by the board. A look's `[track] corner` (format 39)
turns it round one of the slab's corners: some spaces up one side, on round the corner in an arc
about it (half the margin out, as the slab's own edge is rounded there), and the rest along the
next side, each space the same distance from the last as the crow flies, so the arc is spaced as
the straights are
(`track::round_corner`). The corner is the one with the most room either side that what lies
round the emblems leaves free up to it, the far one first, then the left; the row is centred on
the corner's middle, pushed along where one side is too short, smaller where the whole is, and
each space keeps its gap from what lies in the margin there, which neither side sees. With no
free corner it lies along a side as before. The numbers still read from the player's side.

The slab's top round the spaces had gaps in it: two things wrong in what cuts it. The spaces'
rounded lips could meet where the stone between them was thin (the lip is now at most four
tenths of it, `track::lip`), and the cut joining a hole to the outline was let through a short
edge of a neighbour's lip, since whether two edges crossed was measured as a product of areas
(`slab::crosses` now measures distances), which left the ear clipping stuck short of the end.

- **Not done**: a row round more than one corner; numbers turned to follow the row.

### Banners as the turn and the phase change (2026-12-12)

The turn passing to another seat was told only by the panel's bold line and, where a look has
emblems, a light on the board's edge; a round's phase changing, by nothing outside the panel. A
banner now fades in at the top of the window (a quarter of a second), holds (a second and a
half; two for a phase) and fades out (half a second): the seat's label with its dots beside it,
and under it who sits there, or "Your turn" with the seat's label under it (`banners.rs`). A
game whose look says `[banner]` (format 40: the view's key that says the phase, the one that
counts the rounds, and the words for each phase) has a larger one as the phase changes, "Round 3"
over the phase's words, shown before the turn's when both change in one move, never at once. A
phase the look gives no words for (a game's end) has none.

- **Only a change the table shows.** What `net::release_moves` lets through at the move pace,
  not what arrives; while moves wait, the turn's banner waits for the last of them, so a
  catch-up shows one, for the seat it ends on. Nothing while *Show again* or the history shows
  an earlier position, nor for a table opened, read again or changed otherwise than by a move
  (`Table::played` is the move event the position was told by).
- **Not at every move.** A table of one seat, or one where this client holds several, has no
  turn banners (its phases' still show).
- A new banner replaces the one showing from as far as it had faded in, so it does not flicker.
  Only words, at the top between the game's panel and the column on the right; the wheel and
  clicks pass through. *Settings*' *Turn and phase banners* (`banners` in `config.toml`, on by
  default and in a run a script limits).
- **In a headset** the window's UI roots go to the screen across the table, which is hidden
  while a game is watched; the banner hangs on a panel of its own over the far side of the table
  instead, shown only while one shows (`vr_panels.rs`).
- **A phase may have a banner of its own** (format 64). `[banner] opens` says the words the log
  heads a phase with: what the log tells under them is told on its banner, a line for each, held
  long enough to read (`banners::Opened`), and nothing the player is asked opens over it
  (`banners::PhaseTold`, which `wheels.rs` waits for). `[banner.art.scenes]` gives it a picture
  over its words in place of a seat's emblem, with a second one of where its light is, which
  breathes and runs along it (`banners/scene.wesl`).
- **What happens within a phase may have one too** (format 70): a heading of `opens` that ends in
  `*` opens at any heading that starts so, and its banner is called what the heading says, no round
  over it. A scene may have a `paint` of its own.
- **Not done**: a sound with the banner; words of the client's own for a phase (the look's only).

### The player's seat in front of the board (2026-12-13)

Every seat's things were laid round the board from the first seat's place, on the player's side:
whoever else played saw their own emblem, counters and pen off to one side or across the table.
A look's `[board] front = "viewer"` (format 41) now puts the seat this client plays in front,
below the board, and the others round the table from it in the order of play (`seating.rs`; since
2026-12-27 the way the clock goes, *Seats sit as the wheels run* below).
**The board itself does not turn**: a map stays the right way up for everybody, and only the
seats' places turn round it. Everything laid for a seat goes by its place, not its index among
the game's seats: emblems and what lies beside them (tallies, slates, pens), boards of words,
bowls, supplies, trays and score dots, move tiles, the chess clock's ends, and the way a seat's
pieces face across the board. The places themselves are the same whoever sits where, so a track
in the margin and the camera's framing are unchanged; what is said of "the first seat's side"
(the bag, the fences, the stock) is now said of the seat in front. The board is built again
when the seat in front changes (a spectator sits down).

- **Only where a look asks.** A board whose own orientation is a seat's keeps the first seat in
  front: a chessboard's first rank is white's, so turning the seats round it would put a seat's
  tray on one side and its pieces on the other, and the right answer there is the camera going
  round to the player's side, which is not built. Nothing a client can read tells the two kinds
  of board apart, so the look says it (decision 19).
- **Of several seats this client plays** (a game against oneself), the first in the game's
  order sits in front for the whole game: the table does not turn as the impulse passes between
  them, which would build the board again at every move. A spectator sees the first seat in
  front, as before.
- A card game's table already sat round the viewer (`card_layout::seat_turn`), and is unchanged.
- **Not done**: a chessboard seen from the player's side (the camera's start turned).

### A battle's dice with pictures on their sides (2026-12-13)

A playtest asked for a game's combat dice to show what each side means, not pips: a picture
where a face gives something, blank where it gives nothing, while any other roll stays a plain
die. A look's `[battle] pictures` (format 42) gives a picture by a side's number; its battle's
dice are then the pipeline's blank die (`models/die_blank.glb`, the die with no pips) with each
picture laid on its side's flat (`props::die_picture`, `DIE_FLAT` across), its top to the far
side once that side is up, drawn in the die's ink (its colors times the pips' paint, its alpha
the cover: dark on a light die, light on a dark one) and the sides it does not name blank.

- **Only a battle's dice.** The key is the battle's, so a die drawn for anything else keeps its
  pips. Today no other roll is drawn at all: a game's other rolls reach the client only as the
  server's words.
- **The face still matches the roll**: a picture lies on the side whose number it is given, and
  `die_showing` turns that side up as before; the ring under it and the card still say what the
  face means from `faces`.
- A server's look names the pictures among its files, so they are fetched with it.

### The track's next cost lit (2026-12-13)

The marker on a look's track is a shadow round its space, which reads on pale stone and hardly
on dark: the number in it, what the next step costs, was lined as every other. A look's
`[track] lit` (format 43) is a paint for that number's line: each number has a second line in
it, a little brighter than its paint made light (`track::LIT`, `tallies::Rim::bright`: an unlit
line, so it glows only where the camera blooms), shown in place of its own while the marker
stands there (`track::mark`, by visibility alone: each line's material is made once; a first
try that took a line's material off to have it made again in the lit paint drew the old one). A look with no `rim`
has only the lit line, on the marker's number. The dark marker stays.

- **Not done**: the marker or the lit line moving from one space to the next.

### Nothing chosen for the player where the look says so (2026-12-13)

The client took for the player any choice that every legal selection made (`Turn::take_forced`),
and so made a selection by itself where there was only one: a lone *Done*, the one enemy an
ability may name. The move still waited for *Submit*, but the choice itself was never shown.
The maintainer's rule is that an action is never taken for the player, even where it is the
only option. A look's `[play] choose_alone = true` (format 44) leaves such a selection for the
player at the start of each selection: its first choice is a tile on the panel, or *Play* where
it ends the turn, and the click makes the rest. **What every selection begins with, after which
the player still chooses**, is taken as before: a click on where, or which of several. It is
only a prefix the player could not choose differently, and it never makes a selection without
them. Only where a look asks: in a game of one action a turn (a stone placed, a pass when
nothing else is legal), the old way saves a click and hides no choice that matters.

### Following the other seats' turns (2026-12-13)

The maintainer, after playing against three bots: the banners help a little, but several bot
turns in a row are still hard to follow, battles included, and the banners do not show for
every bot turn. They did not: while moves waited to be shown, the turn's banner waited for the
last of them, so a round of bots showed one banner, for the seat it ended on, and a seat that
took several turns in a row (the others out of power) showed none. And a whole round was held
to five seconds (ADR 0178's cap), its battle stepping through its parts while the next move
already replaced it. Now:

- **Every turn of another seat is told, with what it did.** A move's banner says the seat and,
  where the game narrates, what each selection did in its own words, as the position after it
  keeps them (`moves::told`: Bingle's `ext.log`, else `ext.events`); the turn's banner takes
  them as the seat's first selection shows, and a seat that moves again has a banner of its
  own. A phase's or a turn's banner follows the one showing; only a new move replaces it.
- **The next move waits for what the table shows of the last** (`pace::Pacer::hold`,
  `net::Paced::hold`): a banner until it has been read (a moment, more for each line, at most
  four seconds), a piece being carried, a battle's parts and dice, and two seconds to read how
  it ended. At most seven seconds a move, scaled by *Move pace* (`Pace::dwell`); nothing at
  *At once*.
- **Each turn has its own cap where the clock waits for the board** (`pace::Cap::Each`): five
  seconds for one seat's selections, the gap before each turn its own, so that a round of
  three bots is seen turn by turn rather than in five seconds altogether. A timed or real-time
  game keeps ADR 0178's cap on the whole catch-up (`Cap::Whole`). This departs from ADR 0178's
  second limit for untimed games, and is for the maintainer to confirm there (a note to amend
  it is with this change's pull request). A click or a key still shows everything at once, but
  no longer one that turns or slides the camera (`camera::KEYS`, the right and middle buttons):
  watching the moves from elsewhere does not hurry them.
- **A piece another seat moves is carried across** (`travel.rs`, `board::carry_moved`): a copy
  of the model it joined lifted where it stood, carried over and set down, the model new there
  unseen until it lands. Read from the `move` event (`Played`), never by comparing positions;
  the player's own moves are their hand's.
- **The last move is marked on a picture's areas too**: a band drawn in from each area's outline
  in the seat's paint, darker where its pieces left and lighter where they went
  (`highlight::area_band`); a crowded map read at a glance.
- **A battle's banner stands under its card**, not over it.
- *Settings*' row, now *Banners (turns, moves, phases)*, turns them all off, and nothing then
  waits for them; *Move pace* scales every wait, and *At once* has none.
- **Since your move**: while it is the player's turn, the game's panel lists what the others did
  since their last move, in the game's words, each seat's turn on a line with its dots, the
  latest three (`moves::told_since`, from the position's event log).
- **Not done**: the camera easing towards a move far off screen (the whole map is in view at
  the start; a player who zoomed in has touched the camera, and it would fight them); a sound
  as a carried piece lands.

### The last move's band as thin as the map's ink (2026-12-13)

The maintainer, after playing again: the bands round the areas of the last move should be no
thicker than the map's black lines between areas. They were 12 mm wide, drawn in from each
area's outline. The client cannot know how wide a picture's lines are, so a look says it:
`[board.areas] line` (format 45), the width of the line the picture draws between two areas, in
the canvas's units, as its outlines are. Where it says, the band is that wide and lies on that
line, the line taking the seat's paint, darker round where pieces left and lighter round where
they went (`last_move::bands`). Without it the band is as it was.

- **On the line, not beside it**: the band lies 0.05 mm over the picture (or over a plate an
  area is drawn as), under the area's top. Raised over the top and its light's ring, as the wide
  band was, it floated almost a millimetre over the picture and was seen beside the line, by
  about its own width, from the camera's usual angle.
- **Two areas of the move that share a side split the line between them**: the band is in two
  halves either side of the outline, each inner half over the outer halves, an end's over a
  start's, so each area's shade shows on its own side and no two halves in different shades lie
  at one height to flicker.
- **A line where pieces left is half as dark** (20% towards black, not 40%): so thin a line in
  the wide band's darker shade read as the ink itself from the camera's usual distance, not as
  the seat's paint; the lighter shade, where they went, is as it was.
- **Chosen with pictures over a band beside the line**, inside the area: that one left the black
  line between two lines of paint, as thick again as the ink altogether. On a coast, whose ink is
  thicker, the band lies in the middle of it, black on either side.
- **Not done**: a width for coasts of their own (the band is the line between areas' width
  everywhere, so never thicker than the ink).

### A status board of the seats (2026-12-13)

The maintainer asked for a themed panel of the seats at the table and what each has to track, in
place of the game panel's plain lines, and nothing else in it (no voice, history or way back).
It is generic: a game's look says what it shows and with which pictures (`[status]`, format 46),
and the client how it is laid out and how it moves (`status_board.rs`). Nothing changes for a
game whose look has none.

- **Where**: at the head of the column on the right, above the friends', chat's and moves'
  panels, which it pushes down (`side.rs`). The game's panel keeps the left (what the seat on
  impulse is asked, its buttons, voice, history), and the board is not in the way of either.
  Sized for a window 1080 pixels tall and scaled with its height (0.85 to 1.5); where the seats
  do not fit (five at 720 pixels), its plaques are compact (`Lines`, `COMPACT`: shorter lines,
  a smaller medallion), then smaller, down to 0.7.
  **400 pixels wide since 2027-01-01** (356 before): a seat with six figures ran out of its plaque.
  The line is spaced by the digits its figures have, in place of two for each, which kept the
  widening to what six need with one digit each but one; past that the whole line is smaller, figures
  too. 460 pixels would have held six of two digits at full size, and was turned down for the room it
  takes from the table.
- **The table is framed between the panels**: while the board shows, the camera stands back
  until the game's board's near corners lie between the game's panel and the column
  (`camera::Room`, `OrbitCamera::framing`), so nothing at the board's edges (a seat's emblem,
  what lies by it, a track) is under either; it follows the room while the player has not
  moved the camera. A battle's card along the window's top, and what is spread over the window
  (a choice's wheels, a pile looked at), keep to the same room. Without a status board, all is
  as it was.
- **A plaque for each seat** in the order they sit (`Seating`): the seat's emblem in a medallion
  whose glow is in its paint, its label, its player (a bot's name too; "YOU" on the player's
  own), the view's counters the look names as figures, slots or a meter, the first player's
  mark, portraits of pieces lit while some are on the table, and the view's words that name
  another seat. The heading has the round and the phase (`[banner]`'s keys) and numbers of the
  view's own maps (`globals`).
- **It moves with the game, at the table's pace** (`WatchStatus::shown`): a light runs round
  the plaque of the seat on impulse (a `UiMaterial` of ours, `light.wesl`) and its medallion
  breathes, the others a touch dimmer; a figure that changes pops and what it gained rises off
  it; a meter slides; the winner's plaque is crowned with light.
- **Its lettering is a serif compiled in** (Noto Serif Condensed Bold, about 750 KB), which the
  look chooses (`face`). A look cannot carry a font: a server sends none of the kinds it would
  be (the text of an issue for Bingle is with this change's pull request).
- **Not done**: a look's own font; the board in a headset other than as one more panel on the
  screen across the table; anything a player clicks on it but a seat's card.

### An action bar of the look's own (2026-12-13)

The maintainer asked for the action panel to be made again in the status board's spirit: new
icons, a frame and grounds, highlights and motion. It stays generic: what the panel shows and
does is as before (`action_panel.rs`), and a look that wants a bar names its pictures
(`[action_panel.bar]`, format 47); without them the plain card is drawn, as before.

- **Drawn from one reading** (`action_panel::Now`): the plain card and the bar draw the same
  slots, so a click does the same on either.
- **The bar** (`action_panel/bar.rs`): a frame cut in nine, a crest whose eye opens in the
  player's paint on their turn, each choice a tile cut in nine with a paint layer in the seat's
  paint, a cost on a coin, a piece's picture in a ring, the row of choices an icon opens on a
  ledge standing on the bar over the tile that opened it, and the move sent by a seal, quiet
  until it may be sent and then breathing in the paint. Any choice may have a picture of the
  look's (`[action_panel.pictures]`), or a mark beside its words (`[action_panel.marks]`).
- **It moves, and never in the way**: it rises on the player's turn and settles, dimmer, while
  another seat plays; tiles arrive and leave one after another, the bar opening and closing up
  for one among others (a bar or a row new as a whole is laid out at once, its tiles fading in
  their places); under the pointer a tile lifts and glows in the paint made light, pressed it
  sinks, chosen it pops and the status board's running light goes round it. A tile is kept by
  its key and changed in place, so a motion goes on through a change. Hover and press take under
  150 ms, and a click is never delayed.
- **What the status board and the bar share is in `panel_art.rs`**: the picture cut in nine,
  the paint made light, the lettering's colors, the running light.
- **A tile that may not be chosen is darkened and cooled, not greyed**: an image's color can only
  multiply its picture, and greying it would take a shader of our own per picture. Darker and
  bluer reads as "not now" at 720 pixels.
- **Not done**: the card of words in the bar's style; a picture of its own for each state (the
  client dims, lights and moves the same pictures).

### Each seat's things square to a side of the slab (2026-12-14)

The maintainer asked for what lies along the slab's edge to stop showing "partially rotated":
each seat's emblem lay where the line from the table's middle to its seat crossed the margin,
turned to face that seat, and what lies beside it (its slab of places, its pen, its tallies) was
laid in that turned frame. With four seats that is the middle of each side; with three or five,
a seat's things lay at an angle across the margin, part of them on the table or over the map.

- **Square to a side** (`emblems::places`): a seat's emblem and what lies beside it, its group
  (`board::emblem_group`: a box of its base, the look's `reach`, and the slab, pen, tallies'
  pieces and piles whose middle is in the margin; what a look puts further out stays on the
  table, as before), lie along one side of the margin, read from outside it, half way across
  the margin (or as near as keeps the group in it), wholly within it and clear of the side's
  ends. Nothing lies across a corner, where the slab is rounded.
- **The sides shared in the order the seats sit** (`emblems::share`): each seat to the side
  whose way out is nearest its own (of two as near, the longer, then the one further round the
  table): on a board twice as wide as it is deep, three seats sit before the player, at the
  right and at the left, five before the player, at the right, two across and at the left.
  Several on one side are spread along it in that order, as far from each other as from the
  side's ends. A side that cannot hold its seats passes the one at an end on to the next side,
  while that one has room; where none has, every seat's group is drawn smaller alike
  (`Place::scale`), on any convex board. A side too short for one seat's group at full size (a
  corner cut off a hexagonal board of hexagons, the end of a long narrow board) holds none,
  unless no side is long enough.
- **The cushions and the camera are as they were**: a seat still sits where it did, and on the
  boards that have emblems today its things are at most a tenth of a turn from facing it (of
  five seats, the two across the table).
- **The track finds its room as before**: what lies in the margin is each seat's whole group,
  and the track turns the corner with the most room that leaves: round a wide board, the far
  corner at the left with three or four seats, and with five the one at the player's left, as
  the two across leave less at the far ones. It keeps its own gap from a seat's group by it.
- Three seats were tried both ways, at the right and left or both across the table (pictures
  from above and from the player's seat): at the ends, each seat's things are nearer its
  cushion and turned less from it, larger to the player, and the far corners are left to the
  track; both across, they were small and upside down to the player, and the track came to the
  player's corner.

### The status board's tabs: the chat and the moves (2026-12-14)

The maintainer asked for tabs on the status board: one for the game's chat, themed, with the
voice chat's state and buttons, and one for the history. It stays generic: the look names the
pictures (`[status.tabs]`, `[status.chat]`, `[status.history]`, format 48), the client lays the
tabs out and draws what is in them (`status_board/tabs.rs`, `chat_page.rs`, `history_page.rs`).

- **Three tabs under the heading**: the seats (as the board was), the chat and the history, one
  page shown at a time. The board keeps its place and its size whichever shows: the page is as
  tall as the seats' plaques, never less than room to chat on a board of two or three seats.
- **The tab chosen is what is open**: the chat's tab is the chat open, the history's the moves'
  list open, so T and H, `--chat` and `--at-ply` open them as they opened the panels, and a
  click on a tab does the same. For a game with a status board they are these tabs only: no
  panels of their own in the column and no buttons on the game's panel; every other game keeps
  its panels. The friends' notices (a call, what waits) stand in the corner under the column.
- **The chat's tab** has its lines (the seat's emblem, the name in its paint made light, a
  spectator's plainly, the server's quieter), a field in the look's art that takes the keyboard
  as the tab is chosen (Esc gives it up, T again goes back to the seats), and at its head the
  voice chat: whether this client is in the call, who is with each seat's emblem, a ring in
  their paint round whoever speaks, *Join*, *Mute*, *Leave*, and the rest (volumes, deafen,
  push to talk, devices) when asked. The lines not read are counted on its tab's badge; a line
  that arrives never changes the tab.
- **The history's tab** has *Show again* and *Since your move* at its head, while there is
  something to show, the moves as rows (number, emblem, the game's own words where the server
  tells them, else the notation) and the steps through them. **Leaving it goes back to the game
  now**: nothing else on the board would say that an old position is shown.
- **A look with `[status]` but none of the new keys** has plain tabs, pages and buttons.
- **Not done**: who is in a call before joining it (the client learns it only once in the
  call); the tabs in a headset other than as the board is there (on the screen across the
  table, unseen during a game).

### No card on the left while a game is played (2026-12-14)

The maintainer asked for the card on the left (the game's panel: what the seat on impulse is
asked, the buttons, chat, voice, history) to go, now that the status board and the bar show what
it did. For a game whose look has a status board, it stands aside while the game is played
(`game_panel::Aside`); every other game keeps it as it was.

- **Its parts have homes**: the seats are the status board's, as are chat, voice and the
  moves' history (its tabs); resigning and the way back to the games are the escape menu's.
  What the card said and offered of a turn is the action panel's: a tile for every choice it
  would have offered, *Back* (a tile standing apart before the seal; Backspace and a
  right-click still take back) and *Try again*, and its words on a **plaque over the bar**
  (`action_panel/plaque.rs`): a problem with the move, what is asked, the move so far, what an
  action chosen asks next. A look may draw it in its own art (`plaque`, cut in nine, and
  `back`, format 49), else it is a plain dark box.
- ~~**Another seat's turn is said too**, on the same plaque, quieter~~ (changed 2026-12-21,
  below): the plaque over the bar is the player's alone.
- **The card comes back outside play**: while the game opens, in its lobby (its seats and
  bots), at its end (the result, and *Play again*, *New game* or *Watch another*) and when the
  server cannot be reached (only the way back): none of those has another home, and none is
  play. What has a home on the board's tabs stays there then too: the card has no *Show
  again*, *Since your move* or voice chat for such a game.
- **The board is framed in the room the panels leave, by a shifted lens**: with nothing at the
  left, the camera's room reaches the window's left edge, and the board is drawn in the middle
  of the room between it and the status board, above the bar and a plaque of one line
  (`camera::Floor`), by shifting the camera's lens (a `SubCameraView`). Moving the camera
  sideways instead would shear the board's sides, and turn it about a point off the board.
  What the bottom covers is reckoned from the window alone, so the board does not move as the
  plaque grows a line or a row of choices opens: a second line may come over the board's near
  margin.
- **Not done**: shadows' cascades are still fitted to the unshifted view (Bevy fits them to the
  projection alone): a shadow at the very edge of the room might be fitted coarser; nothing
  shows it.

### Every figure looks at the player (2026-12-14)

The maintainer asked for the unit figures to face the player's seat: a map's figures stood as a
chess knight does (`forward`), each looking across the board from its own seat's side, so the
player saw their own figures' backs and the others' sides. The map's seat in front is the
player's (`[board] front = "viewer"`, 2026-12-13).

- **A stance, not a key of the board** (`stands = "front"`, look format 50,
  `appearance::Stands::Front`): a look says it of each kind of piece, as it says `forward`, so
  a game whose figures face the player may still have chessmen or other pieces that look
  across the board (a game's look may name the client's knight). A key of `[board]` would have
  turned every piece with a face at once.
- **Parallel, not converging**: every such figure looks the same way, towards the player's side
  of the table (+z, `board::FRONT`), give or take as much as a knight does, not each turned to
  the seat's own place as actors on a stage cheat out. Both were drawn from the player's seat at
  1920×1080 and 1280×720 and close: from the seat, a figure at the map's near corners looks
  less than 30° past the player's eye and still shows its face; turned to a point, each looked
  at the eye only from where the camera started. The camera keeps its angle as the player pans
  and zooms (`camera.rs`), so a figure looked at closely faces it exactly when they are parallel
  and is turned away when they converge; and a headset's eye, the garden's cushion and the
  sanctum's sit at different distances, which a point would be right for only one of. Parallel
  also keeps a figure carried across the map facing the same way all the way.
- **Wherever it stands** (`Kit::facing_of`): on the map, in a crowd, on a Gate (a badge's piece),
  in a seat's tray or supply and on its emblem, and so while a move
  is built (see-through), carried, rising out of a portal or falling as it leaves. A rigged
  figure turns with its root, its clips as before. Whatever is spread
  over the window faces the camera as before; the board is laid again when the seat in front
  changes, which turns nothing a figure.

### Four things the pictures of a long game showed (2026-12-14)

Pictures of a game of five seats with a status board and an action bar, at 1280×720 and
1920×1080, showed four things wrong; each is put right here.

- **A banner keeps to the room the panels leave.** It was centred on the window, and at 720
  pixels tall one whose words reach its full width ran under the status board's column. It now
  stands in the room `camera::Room` says the panels leave the table, as a battle's card and what
  is spread over the window do, centred there, and its words wrap within that room rather than
  its type growing smaller (`banners::edges`, `widest`): at 1080 pixels it stands over the board,
  left of the window's middle. With nothing beside the game its room is the whole window, as it
  was (a game with no status board is unchanged), and in a headset its panel. The friends'
  notices stand in the corner under the column now, out of its way.
- **What a figure gained or lost rises within its own line.** It rose 20 pixels off the figure,
  into the line of the seat's name over it, for 1.6 seconds. It now stands beside the figure at
  its shoulder, a little smaller and a few pixels clear of it, and rises from where its top is
  level with the figure's to its line's top, fading in 1.2 seconds (`status_board::rise_span`;
  the value's node is as tall as its line, so that it can). Over the figure there is no room for
  it on a compact board, where the name's line comes within a pixel of the figures'; and beside
  the figure's middle, as first tried, it read as a sum with it ("7−1"). The pop and the slide
  are as they were.
- **Another seat's words are said as theirs.** The server's words for the seat on impulse are
  written to that seat ("You drew a card — choose which one."), and after its label alone on the
  plaque they read as if said to the player. They are now quoted after "is asked:" (*● West is
  asked: “You drew a card — choose which one.”*), and where they are longer than 80 characters
  the plaque says only whose turn it is (*● West to play*; `plaque::of_another`). Chosen by
  pictures: quoted, a short question is plainly that seat's, in a line or two; a long one is a
  move being built, everything chosen so far and how to go on, which took three lines and more
  over the bar and said again what the seat's banner over the table was saying at that moment,
  so there whose turn it is is enough. The player's own turn reads as it did.
- **What another seat is asked is its banner's, not the plaque's** (2026-12-21, asked for by
  the maintainer). The plaque over the action bar said, quieter, what each other seat was asked
  ("● West is asked: “Choose a stone to give up.”"), and a player read it as being
  asked themselves: only what concerns the player stands over their bar now. The same words,
  quoted after "is asked:", go on the seat's banner at the top of the window
  (`banners::Says::Asked`), with its turn's and again whenever the server asks it something
  else; a selection it then makes takes them off (they are answered) and says what it did. The
  banner fades as banners do, so a long wait is shown by the status board's running light
  round the seat on impulse, as before; a spectator has no plaque at all.
- **Words on the table are read sharp** (2026-12-21, asked for by the maintainer: a tablet's
  long words on a slab looked at were grey specks). Their picture has no mipmaps, so one sample
  of it, drawn three times smaller, skipped strokes; and its words were sized by a count of
  characters that left a third of the face empty. They are now shown by a material of ours
  that averages a grid of samples across each pixel (`inscriptions::WordsMaterial`), matt,
  written in a larger picture where looked at (1280 pixels across, 384 on the table), and made
  as large as their laid-out room allows (`inscriptions::refit`). Generating mipmaps on the GPU
  (Bevy 0.20's `MipGenerationJobs`) was the other way; it needs a storage format (no sRGB) and
  a render-world system ordered between the inscription's camera and the table's, more than
  sixteen samples for a few small quads.
- **The History tab's two counts agree.** Its head counted the moves the others played since the
  player's last full turn (*Show again*'s), then told the turns of the log since the player's last
  selection, three at the most: "4 moves since yours" over "the last 3". It now tells those very
  moves (`Table::since`), each in the game's words as the position's log keeps them, its
  selections found by their numbers (`moves::told_by`), else its notation as its row has it; six
  at the most, which leaves the moves under them room at 720 pixels, and where there are more,
  the last six, headed "the last 6 of 9". At a table of two, where *Show again* counts none, it
  tells the other's moves since the player's turn, as it did.

### A seat's card as the reference of its faction (2026-12-19)

The maintainer asked for the card a click on a seat's plaque opens to be made again in the status
board's art, and to hold everything a player would need to know of that seat's faction: each piece
with its cost, its strength, its rules and the books that change it, each book with its rule and
what the rulebook has settled about it, and so on. It had listed the seat's details as lines.

- **The words are the game's, in one file: its codex** (`src/codex.rs`, [docs/codex.md](codex.md)).
  A file of the game's assets on its server, read once as the game is opened, that says what every
  piece, book, task and ability is and does, what is settled about it with the page of the
  rulebook, and advice; and how they hang together. What moves stays in the position (which books
  a seat has, what a piece costs now, who holds whom), and the codex says under which keys. So the
  client has no rules text and knows no game's words (Bingle's ADR 0124), and any game may have
  one. *Not taken*: the words in the view (some 200 KB sent with every position, mostly the same)
  and in the look (the look says how things look, and a rule belongs beside the code that plays it).
  **A ruling says whose it is** (2026-12-30): its page of the rulebook, or, where the rulebook leaves
  something open and the game settles it, a `source`, a few words of the codex's own, shown where the
  page would be. *Not taken*: marking it in the answer's words, or a kind the client words itself. No
  new format: a client that does not know the key shows the ruling without that line.
- **The card stays, its pages open beside it.** The card is the seat's whole faction at once: its
  ability, a tile for each piece (cost, strength, a pip for each there is), its books, bound shut
  until it has them, its tasks, its captives, and ways on to the rest. A click on any of them slides
  a leaf out from under the card with the page of that thing, which leads on to others, *Back* the
  way one came. Opening a page over the card was tried first and lost: a player compares (which
  book changes this piece, who else has one) and was for ever going back.
- **What the rulebook settles folds under the page** (*Rulings & errata*, how many there are on its
  bar), so that a rule is read first and argued after; every ruling of a faction together is a page
  of its own, the things it can have in this game first. Each says where the rulebook says it, and,
  where this game plays it another way, that (`here`): a reference that is wrong about the game it
  stands beside is worse than none.
- **The position widens it.** A seat that takes on a piece, a book or a captive of anybody's has it
  on its card, with its page; what nobody has yet is a page of its own, a kind at a time, with what
  it costs to have; and the map being played has a page with a picture of the look's own across it
  and the position's lists first (what lies where now).
- **It is drawn in the look's art** (`[status.card]`, format 51), lettered as the board is, its
  heading the plaque grown large; a look with none of it has a plain card, and a game with no codex
  its seats' details, as before. The card of words beside the pointer is on the look's plate too
  (`words_card::WordsPlate`). A line of a hint that is only `---` is drawn as a rule across the
  card (`words_card::parts`, 2026-12-27), between the things one choice gives.
- **Its size follows the window's height** as the board's does and never goes under the panels along
  the bottom; where a window is too narrow for both, the leaf lies over the card. It is drawn again
  only when what it says changes, and keeps where it was scrolled to.
- **Esc closes it a step at a time** (the leaf, then the card) before it opens the menu.
- **A page may be read alone** (2026-12-21): the board's line under its heading (`[status.line]`,
  format 52) names what the game is played on (an entry of the codex the view names, with its
  picture) and how many of what else (numbers of the view's, by kind, each with its icon); a click
  on either half opens its page in the card's place with no card beside it, read as the player's
  seat (a spectator's, the first seat), and the same click again puts it away. A plaque's click
  brings the card beside it.
- **A picture board's layers** (2026-12-21): what a printed map says over its picture (the areas'
  names, marks of the rules) may be pictures of their own over it (`[[board.areas.layers]]`,
  format 53), which *Game Options* shows or hides by label, for the run: a player who knows the
  map may want it bare, and one learning it every mark.
- **Areas that ice over** (2026-12-21): a picture board's look may say which areas ice may come
  to and the view's badge of one iced over (`[board.areas.ice]`, format 54). Until it comes, such
  an area has frost along the inside of its edges, its middle clear, so the board says where the
  ice may still come with no mark of its own; under the badge, the whole of the area is ice,
  creeping in from its rim as it comes. Which areas are iced over is the server's; how ice looks
  is the client's (`ice.rs`, a shader of ours). A printed glyph that says the same is a layer of
  the look's like any other, so a player may hide it and go by the ice alone.
- **Areas that burn away** (2026-12-23, asked for by the maintainer: "a special shader effect" for
  spaces a map loses for good): the look says the view's badge of an area that is gone and how deep
  the pit it leaves is (`[board.areas.pit]`, format 75). Under the badge the area is a hole burnt
  through the board, seen into from wherever the camera is: broken rock cracked with fire down its
  sides, molten where they end, pieces of the crust hanging in it, sparks rising, and far below a
  slow cloud of embers and stars. Nothing is cut out of the board: a sheet over the area follows
  each line of sight down through the pit (`pit.rs`, `pit.wesl`), from how far each point of the
  area lies from its outline, as the ice's does. As the badge comes, the pit opens from the area's
  middle in three seconds, the ground blackening and cracking ahead of its edge, with the look's
  sound; its fire then cools to a glow. A piece the badge has (`[badges]`) stands at its mouth.
- **Not done**: a search over the codex; the codex anywhere but on a seat's card or that line (the action panel's
  card of words could lead to a page); a game without a status board, whose panel keeps its plain
  card; a headset, where the card is with the board on the screen across the table, unseen during
  a game.

### The camera follows the other seats (2026-12-21)

The maintainer asked for the camera to go where another seat plays, at a game with a map: to the
area of the action, to the seat's slab for a tablet gained or used, to the track for an action
that moves its marker, and to the whole map for anything else; and a row of *Game Options* to
turn it off. The note of 2026-12-13 left this undone for fear of fighting a player
who had moved the camera: here the player's hand wins.

- **As each selection of another seat is shown** (after the pace releases it, as its banner is),
  the camera glides there from the angle the player looks from, most of the way in half a
  second (`camera::Glide`, `glide_step`). Turning, sliding or zooming it stops the glide where
  it is; the next selection sends it on again. Not for the player's own moves, nor one made for
  their seat, nor at a table of only theirs, nor while an earlier position is shown, nor in a
  run a script frames (`--view`, `--center-on`).
- **Where is read from the selection and from what it changed** (`follow::aim`, no Bevy): the
  positions it names on the board; a battle under way, or one it ended (a hit assigned, a
  retreat, keeps the battle in sight); the positions whose pieces changed; the track, where its
  marker moved; a seat's slab, at the place whose choices hold its action (an ability used, a
  requirement taken as an action), else the first place that changed (a tablet gained, a
  requirement met), the mover's own first, shown large rather than gone to (below); where it
  is, if an earlier selection of the same
  move was followed (the *Done* that ends a move); and else the board as it is framed, which
  the camera then follows as the room changes, as a camera never moved does
  (`camera::Framed`). Nothing names a game: the battle, the track and the slabs are the look's
  (`[battle]`, `[track]`, `[slates]`), and what happened the view's.
- **How close**: positions as `--center-on` frames them; a track no nearer than 0.3 m, whole and
  clear of the banners.
- **A slab is shown, not gone to** (until 2026-12-22, below: *Banners that say one thing*). The camera stays where it is, and the seat's slab is
  shown large over the darkened window, as a click on it shows it, facing the player whichever
  side of the table it lies on, the place the selection had to do with lit (`slates::Pointed`).
  There is no button to leave by: it goes by itself as a later selection is followed anywhere
  else (the camera moving on), or as the turn comes to the player, and with any click as ever. It
  never covers something else spread over the window, such as the player's own slab looked at.
  The first build went to the slab on the table, from the player's side, where a seat across the
  table had its tablets upside down; the maintainer asked for this instead.
- *Game Options*' *Camera Follows Opponents* (`follow::CameraFollows`, `camera_follows` in
  `config.toml`), on when nothing is kept.

### Banners in a look's own art (2026-12-21)

The banners at the top of the window were a plain plate with a line of a seat's paint. A game's
look may now have them in its own art (`[banner.art]`, format 55; `src/banners/art.rs`):

- **The seat's emblem, a border and a see-through dark.** The emblem is in the status board's
  medallion; the border is one picture in greys, drawn in five tones of the seat's paint, so a
  look has one for every seat; it reaches out from the emblem as a seat's first banner shows, and
  moves a little after. The words are on a dark that runs out softly, with no plate's edge.
- **What was done has its icon**, one the look has already: the action panel's, a book's cover or
  a piece's portrait. A look names one only for an action with none of those.
- **What a line names is in bold**, in the paint of the seat whose it is, with a small picture
  before the words the look has one for. The names come from the server and the look, never from
  the client, and the game's words are not changed.
- **A game whose look has no art** has the plain plate, as before, and says the same.

### A turn's banner, a turn confirmed, and the camera's way back (2026-12-21)

Asked for by the maintainer, after playing with the banners and the camera above:

- **A turn's banner is its seat's, whoever is asked something in it.** The impulse passes to a
  seat asked to react, and the banner passed with it. Where the look names the view's key that
  says whose turn it is (`[banner] turn`, format 56: a seat and the turn's number,
  `banners::Turn`), the banner stays the turn's: what the others do is told on it, each line by
  its seat, and so is what they are asked ("Seat 3 is asked: …"). The server says whose turn it
  is; the client does not guess it. A game whose look names no key has a banner for each seat on
  impulse, as before, and so has the player's own turn, whose seats asked would otherwise be told
  under "Your turn".
- **Each turn may be confirmed** (*Game Options*, *Confirm Opponents Actions*; `confirm_turns` in
  `config.toml`, off until chosen). Another seat's banner stays for its whole turn, then has a
  button at its foot, *OK* (the look's picture, `[banner.art] ok`; a plain button on a plain
  plate), and nothing more is shown until it is clicked. Within a turn, moves go at the table's
  pace; a click elsewhere or a key hurries the rest of that turn, and never passes its end.
  No key is bound to it, so that none pressed for something else confirms a turn unread.
  - Only at a table where this client has one seat: not to a spectator, nor in a game against
    oneself.
  - It has its banner even with *Settings*' banners off; the phases' then stay off.
  - The game itself does not wait: the server's clocks run on, and are shown as they are.
  - While the player is asked something in another's turn, its banner goes as any other, since it
    lies over what they choose from; what is played after they answer has one again.
  - A move the player makes by another client, or a position read again after the connection was
    lost, shows everything up to it, as with any pace.
- **A seat's own view is only taken for the event it is of** (`net::same_moment`): of a move of
  several selections, the view read again could already have a later one in it, which showed the
  next turn for a moment. `move_seq` counts moves, so the log's last selection is compared too.
- **The camera goes back to the board as the player's turn comes** (`follow::Homeward`), where it
  follows the others at all: once what the last move shows is over (three seconds at the most),
  or the last turn is confirmed. Not when the player is only asked something in another's turn,
  since what they are asked about is what the camera is at; nor once they have moved the camera
  themselves meanwhile.

### A structure comes and goes as a piece does (2026-12-21)

A badge the view marks a position with is drawn as a piece of the look (`badges.rs`), and was
there, or gone, from one frame to the next, whatever its model could do. Now it comes and goes as
a piece put on the table or taken off it does:

- **Its piece's own clips.** One a move puts there plays `arrives`, from the first frame it is
  drawn; one a move takes off plays `taken` where it stood, then shrinks away. A look says so as
  for any piece (`clips`); one whose piece has no such clip comes and goes at once, as before.
- **A sound for each, only if its look has one** (`[badges.<key>] sounds = { arrives, taken }`,
  format 57; `sounds::Own`). There is none of every game's: most marks come and go often, and
  mean something different in each game.
- **Only as a move is shown** (`badges::Told`): not as a game is opened or read again, nor while
  an earlier position is looked at, nor on the way back from one.

### A piece rises out of a sea, under a storm (2026-12-21)

A piece called up comes by a portal, great or small. A look may give one a scene of its own
instead (`[pieces.<id>] sea`, format 58; `sea.rs`), by the actions its `rises` names:

- **What is seen, in 9.8 s.** Clouds gather over the area and it rains there; the position's own area
  floods, from the middle out to its outline, and the water runs high; it domes up, lit from
  under, and the piece is raised out of it (from 2.4 s, over 2.6 s); at 5.3 s it wakes, lightning
  coming down behind it; from 6.8 s the sea drains and the storm passes. The piece's `rises` clip
  is made to these times, which are `sea.rs`'s.
- **How it is drawn.** The water is a grid over each of the area's polygons, raised by a shader of
  ours, its shore read from the distance field the ice is drawn by (`ice::field`). The clouds are a
  box of noise marched through, over the area and clear before the piece. Rain, spray and what runs
  off the piece are one mesh whose every quad the shader places from the scene's clock. Nothing is kept
  from one frame to the next, and nothing is left once it is over.
- **The room goes dark with it** (`scene::Weather`), and the lightning is a light that casts
  shadows. The lights go back to exactly what the environment says. It never flashes more than
  three times in a second.
- **The camera goes to it** (`follow::attend`), low, whoever called the piece up, and back to where
  it was; not with *Camera Follows Opponents* off, and not once the player moves it.
- **The next move waits** until a second after the piece has woken, as `pace` lets it. One played
  all the same (the player's own) cuts it short: the piece stands where it should at once, and
  the storm fades in about a second, its sounds with it (`sounds::Hush`).
- **Its sounds are the look's** (`sounds = { gathers, rises, wakes, ebbs }`); without them it is
  silent.
- **With *Still pieces* on there is no sea**: the piece comes by a portal, as any other does.

### Menus on the action bar, and a piece given up (2026-12-21)

Look format 59. Nothing here knows a game.

- **A menu** (`[[action_panel.icons]] menu = { label, hint }`): an icon that stands for choices of
  several names, which it lists in the row it opens. `choices` names them by their value, or by
  the start of it (`"trade-*"`), for a game whose selections all have the same `action`; an icon
  that names a choice so has it before one that names its action. A menu is on the bar only while
  it has something open, and opens its row even for one choice, so that nothing is done by the
  click that asks what there is. A choice in it that stands for no piece the client draws has no
  portrait and no coin of nothing.
- **A row too long for the bar's room** takes as many lines as it needs, about as long as each
  other (`bar::wrapped`). The widths are the tiles' own as laid out: words in two lines take the
  widest a tile may be, which reckoning them by their letters had too narrow.
- **A piece given up** (`[action_panel.gives]`): each that may be glows pale gold where it
  stands, the panel offering none of them; the one clicked glows red, and *Submit* sends it. No
  second click says where it goes, though the selection names a position: it goes nowhere. Of
  several alike, the figure clicked is the one that glows and leaves. Where one of them stands
  on a badge and the choices tell it apart (`post`), a click on it is that choice.
- **A glow whose color changes** is drawn in the new one (`aura::repaint`); before, it kept the
  first until it was taken off.
- **A click reaches past a piece in front that no click chooses by**: a great one's wing over the
  pieces to choose from took their clicks.

### Nothing is laid over what the table is showing (2026-12-21)

Nothing here knows a game, and no look changes.

- **A battle is seen to its end first** (`src/moment.rs`): the banners, the tablets or wheels a
  choice is spread as, and the action panel's choices wait until its card has caught up, its dice
  lie still and how it ended was there to read. Before, a banner told of the kills over the dice
  still in the air, and the tablet earned by the battle covered the window at once. A battle that
  waits for a choice of the player's asks it once the dice of that part have landed.
- **An awakening too**, to its end: the storm of `sea.rs` holds the next move and whatever would
  be laid over it until it has all but passed (9 s; it held them for 6). What a move shows may
  hold the next one 10 s (`pace::MOST_HOLD`; it was 7).
- **A choice in a battle does not wait for a banner** (2026-12-22): a banner kept back while a
  battle waits for a seat's choice held the next move until it had been read, and the next move
  is that choice: each waited for the other, up to the 8 s after which the seat is named. The
  next move now waits for an untold banner only while something plays (`Moment::next_waits`).
- **A battle over is not fought again.** The server's preview of a move being built may have no
  battle in it; the card then took the old one, back in the view as the choice was taken back or
  sent, for a new one, and threw its dice again. `Follow::past` knows it.
- **The dice stay on the board** (`battle::arrange`): within a picture sunk in its slab, whose
  walls they went through by the edges: more rows where one is too long, the block moved along,
  behind the pieces where there is no room before them. No ring lies under a die any more: the
  card says what each face means.

### What is at hand while playing (2026-12-22)

- **A row of small buttons under the status board** (`src/quick_row.rs`): the map's layers, each
  shown or hidden by a button of its own that comes out beside it; the camera's following of the
  others' moves; the confirming of their turns. They are *Game Options*' own settings, a click away.
- **The whole panel on the right can be put away** (2027-01-01, #439; `src/status_board/collapse.rs`), by a
  button on its left frame or M, for every game with a status board. The table and what stands along the
  bottom have its room at once. **What it shows brings it back when it is opened** (the chat, the moves, a
  seat's card), rather than standing somewhere else meanwhile: there is one place for each of them. The
  friends' notices go to where its head was, since the bar of actions has their corner.
- **Which seat plays first** is chosen as the way round is (`[wheels.picks]`, look format 61): the
  window darkened, and the piece of each such seat's emblem to click, lit in its paint.
- **A board between panels is framed closer** (`camera::OrbitCamera::framing`): as wide as the room
  between them most of the way to its near edge (`CORNERS_IN`), so its near corners are cut off a
  little and all the rest is larger. It was as far back as the near corners of its whole slab.

### What the rules do to the board is seen as it is done (2026-12-22)

A position the rules change in answer to a player's choice (an area ices over, and what stands
there is buried) was easily missed: their own moves had no banner and were not followed, and the
ice crept in without a sound.

- **A heralded badge** (`[badges.<key>] heralded`, look format 62): a move that puts it on the
  board is told on a banner, in the game's words, and followed by the camera, whoever plays it.
  After a move of the player's own the camera stays while it is seen (`follow::VISIT`) and read, then
  goes back to the board, unless they take it. Not chosen: telling and following every move of
  the player's own; they made it.
- **A badge that covers another's piece** (`covers = "<key>"`): it goes over that one where it
  stands and takes no room of its own among the crowd; without that one it is not drawn.
- **A pool beside an emblem** (`[pool]`, format 63; `pools.rs`): the pieces of a seat's detail stand
  to their feet in water of ours, ringed by a piece of the look's, there only while any do. Room is
  kept for it beside the emblems of the seats the look names, and it follows the server's preview
  as the move is built.
- **A choice may go as it is made** (`[play] at_once`, the first choices of such selections): where
  what it does is to be seen before the next is chosen, *Play* is not asked for once the move is
  whole.
- **The ice is heard** (`[board.areas.ice] sound`) as a move brings it, once however many areas it
  comes to.

### Banners that say one thing (2026-12-22)

Asked for by the maintainer, after more games with the banners of the day before. Look format 67.

- **One selection at a time.** Each one's words take the place of the last one's, where they were
  added under them; what is left at the end of the turn, over its button, is what was done last.
  Each is held until it has been read, a long line longer (`banners::reading`).
- **No name over the words** where the banner has the seat's emblem (`banners::by_emblem`): not the
  seat's label nor its player's name. "Your turn" stays, and so does the label on a plain plate,
  which has nothing else to say whose it is.
- **No banner where nothing is done.** The look names the actions that are nothing to tell
  (`[banner] silent`); a turn of only those has no banner and nothing to confirm. So a banner with an
  emblem waits for the seat's first selection, where it came as the turn passed, and does not say
  what the seat is asked in its own turn: the status board's light says who is to play.
- **No slab over the window for what another seat does.** Showing it large as they gained a tablet
  or met a requirement was too distracting: the camera stays where it is, and the banner tells.
- **The ice is heard.** Its sound was asked for and never loaded (`sounds::files_of` left it out), so it
  was silent. A look's own sound that is not listed there is now loaded as it is wanted, late
  rather than never.

### The heading opens the book (2026-12-22)

Asked for by the maintainer: the line under the status board's heading took room the seats could
use, for what is read once or twice in a game. Look format 68.

- **A click on the heading opens a page of the book** (`[status] page`: a section set apart), alone
  beside the board as the line's halves did (`status_board::Opens`). A list the view gives can hold
  what the line's left half opened as one more entry.
- **It is lit under the pointer**, its words with it: `[status] heading_hover`, or a line of gold.
- `[status.line]` stays for a look that has it.

### A piece breaks out of the ice, and a badge has a place of its own (2026-12-22)

Asked for by the maintainer. Look format 69.

- **A piece may awaken out of a glacier** (`[pieces.<id>] icebound`, `icebound.rs`), by the actions
  its `rises` names, as others do out of a sea or a blizzard. **What is seen, in 10.6 s**: ice grows
  over the position's area block by block and heaps up where the piece will stand (to 3 s); it
  cracks three times (3.5, 4.3 and 5 s), further each time, with a light in the cracks; the heap
  bursts (5.7 s), its blocks are thrown off, and the piece comes up out of the opening; from 8 s
  the ice breaks up into floes and sinks away in a cold mist. The next move waits for that.
- **Its light and its sounds are the look's** (`glow`; `sounds = { forms, cracks, bursts, thaws }`).
- **A badge's piece may have a place of its own on a position** (`[badges.<key>] at = { <position> =
  [x, y] }`, a point of the picture): a slot the board has printed for it. It lies there at its full
  size, and the position's pieces stand as they would without it, where it was one of their crowd
  and as small as they are. On a position it has no place on it still is.

### A piece chosen where it stands (2026-12-22)

From a play-through: what is done with a piece without moving it, and which piece must flee, were
asked for by tiles and a confirmation. Look format 70.

- **An action panel's menu may offer what is done with a piece where it stands** (an icon's
  `stays`): a gesture that ends where it began, on the piece it lifted. Opened, the pieces it may
  be done with glow, and a click on one is the whole choice: it goes on at once
  (`LegalSelection::stays`, `Turn::in_place`). One nothing allows now is there, faint, and says so.
- **A piece named by a choice may then have to go somewhere** (`[action_panel] named`,
  `picks::sent`): the pieces that may be named glow on the board in place of tiles, another seat's
  among them, and once one is clicked the positions it may go to do. One kind only is chosen
  already, and glows with where it may go. One whose selection has where it stands clicked as well
  is chosen whole by the one click on it (2026-12-31): it was asked where to, and the only answer
  was where it stood.
- **Not done**: the piece chosen drawn on its way before the move is sent.

### The status board says more, and a battle is told on a banner (2026-12-22)

From the same play-through, and what the maintainer said of the first of it. Look format 71.

- **A battle's card is drawn as the banners are** (`[battle] banner`, `banners/fight.rs`), under the
  scene of the banner it names: the battle's name, its parts in a line with the one under way lit,
  and its sides face to face, each with its emblem, its dice as they landed and what it takes. It
  is **in place of** the plain card and of that banner, not beside them: the two said the same dice
  twice. It is as large as a banner for a moment once the dice lie still, and smaller while the
  battle goes on, since what is chosen in it is chosen on the board it stands over.
- **A track may be told in the heading** (`[status.track]`), on its plate under the round and the
  phase: its icon, its numbers in a row with the one the marker stands at lit, and its end; a label
  only where the look has one. A plate with ornament at its ends has a taller picture for it (`plate`,
  `plate_hover`, format 72), since cut in nine it would stretch. The track cut into the margin may keep to
  the corner at the player's right hand, whoever plays (`[track] corner = "right"`).
- **Something moves in the crests while the server is waited for** (`[waiting]`, `crest_wait.rs`): a
  sheet of pictures, over the status board's crest and the action panel's, once a move has been on
  its way for a moment, and then for long enough to be seen.
- **The history's rows**: what happened since the player's last move stands in a frame of its own,
  apart from all the moves; words cut off have a button that unfolds them (`whole`); and a move
  that put a piece on the board in a scene of its own has one that plays it again (`replay`): the
  position before the move is shown, then the move, by *Show again*'s own frames
  (`Table::begin_replay`), and the game stands as it is meanwhile.
- **The rest of the voice chat is a panel beside the board** (`status_board/voice_options.rs`), in
  the look's art with an icon for each of its choices, in place of rows that pushed the chat down.
- **When a player is asked about their reactions is chosen in *Game Options*** (`reactions.rs`), as
  on the server's page: for each of them, when something is aimed at the player, after any other
  player's action, or after chosen players'. The server keeps the choice, and the client none of it.
- A plaque has more room at its right, and the board is a little wider for it.

### A battle that is over leaves the table (2026-12-22)

Nothing here knows a game, and no look changes.

- **Its card and its dice go once they have been read** (`battle::Reads`, `Follow::leave`): two
  seconds after the card has caught up, at *Normal*. They stayed for the position the battle ended
  in, until the next move: into the next player's turn, for as long as that player thought. The
  banners, the action panel and what a choice is spread as wait until they are gone, and the
  camera stays with the battle until then. As it ends the card is as large as a banner again, to
  say what each side took.
- **What is confirmed is more than turns** (*Confirm Opponents Actions*): the card of a battle that
  is over and the banner of a phase have the button too, whoever's move brought them, and nothing
  more is shown until it is clicked.
- **The client starts in 2 seconds where it took 34** with a private folder of 35 looks (a debug
  build): the JSON of each model was read again for each look that names it, several times
  (`assets::model_json`). It is read once and kept.

### As near as the pieces are small (2026-12-22)

Nothing here knows a game, and no look changes.

- **The nearest the camera comes follows the pieces** (`follow::come_closer`, `camera::Closest`): four
  times as far as the smallest kind of piece on the board is large as it is drawn, which then fills
  about a third of the window's height; no nearer than 3 cm, and never held further off than the
  20 cm it was. A crowd's pieces are drawn smaller as the board fills (`Kit::crowd_scale`), so the
  same 20 cm showed less and less of them.
- **The camera that follows the others' play comes as near**: where pieces stand side by side it
  frames what stands there (`Places::crowd`), no wider than it framed a position before, and looks
  over the crowd's middle, so that heads are clear of the banners. A piece that rises out of a sea,
  a blizzard or a glacier is seen from as near as it is small, too.
- **A piece a menu of the action panel puts on the board is chosen in the menu first**
  (`Turn::in_a_menu`): with nothing chosen, an empty position showed such a piece see-through under
  the pointer, and a click there put it down, wherever that was all a click could begin.

### Water (2026-12-22)

A map's seas moved only within a few millimetres of their coasts, by crests so faint that the rest
looked like painted board. The shader is made again (`src/waves/waves.wesl`), and no look changes:

- **The whole sea moves**: a swell of several waves that cross lightens, darkens and bends what is
  painted there, by a line's width and not at all at a coast; a web of light drifts over it, brighter
  in the shallows, with a finer one in it as the camera comes near; the open sea is darker; the
  crests on the coasts are stronger, torn, and leave surf along the shore; and the water is smooth,
  so the room's lights glint on it.
- **The field says more** (`waves`, still a picture over the mesh): its red is what the grey one
  was, its green where there is water and its blue how open it is. An older client reads only the
  red, so a look needs no new format; and a grey field has water only near its shores, as before.
- Every length is a share of the picture's width, so the water is as large on every map. What
  would be finer than a pixel fades out.

### A round's banner, and the game's end (2026-12-22)

- **A phase's scene may name its banner** (`title` of a `[banner.art.scenes]`, format 73, `{}` the
  round). A round begins with a phase, whose banner was that phase's with the round small over it;
  now the round is its heading, large, and the phase's words stand under it between two rules.
- **How a game ended is a banner of its own** (`[banner.end]`, format 73, `banners/standings.rs`). It
  was a line in the game's panel. Who won and how, what the winner's number is made of, and every
  seat in the order it finished. The look names what a seat must have to win at all (`qualify`, a
  counter at its most) and what the seats are ranked by (`rank`); the server says who won, and that
  seat is first whatever the counters say. Each seat has the look's counters and its tokens: one for
  each number a list in the view has, that number on it, or how many of a kind.
- It is one more banner in the queue and not a window: it comes after the last battle's card, hangs
  where the banners do in a headset, and has their *OK*. It waits for a click whether or not the
  player confirms the others' turns, and comes once for each time the table is opened, a game
  opened after its end too.

### A piece awakens out of the dark (2026-12-22)

Asked for by the maintainer. Look format 74.

- **A piece may awaken out of the dark** (`[pieces.<id>] umbra`, `umbra.rs`), by the actions its
  `rises` names, as others do out of a sea, a blizzard or a glacier. **What is seen, in 11.3 s**: the
  room's light goes down, and shadow creeps in over the board from its edges in fingers, drinking
  the light; pale eyes open in the dark round it, a pair at a time, and look about; a black pool
  opens where the piece will stand, arms of shadow stand up round it, and it is drawn up among them
  (3.2 to 5.7 s) with a cold light behind it. All the eyes shut; and a great burning eye of three
  lobes opens behind it (6.1 s), a wave of fire goes out over the board, the piece throws its arms
  wide, and every eye opens again, alight. The great eye sinks into the piece's own (8.5 s) and
  goes out in it, and the dark is drawn down into the pool, turning (from 8.9 s). The next move
  waits for most of that.
- **Where the piece's own eye is, its light and its sounds are the look's** (`eye`, in the model's
  metres; `fire`, `rim`; `sounds = { gathers, rises, wakes, drains }`).

### A piece awakens out of a mire (2026-12-23)

Asked for by the maintainer. Look format 76.

- **A piece may awaken out of a mire** (`[pieces.<id>] mire`, `mire.rs`), by the actions its
  `rises` names, as others do out of a sea, a blizzard, a glacier or the dark. **What is seen, in
  12 s**: night falls, and a great pale moon comes up behind where the piece will stand, a dead wood
  against it; black water wells up over the board in fingers, with rafts of scum on it, mist over it
  and fireflies about, and dead trees grow out of it all round (from 0.8 s). The water swells, and
  the piece heaves itself up out of it in three heaves (3.0 to 5.8 s), each running out over the
  water in a ring. For a moment nothing moves. Then it bellows (6.4 s): its throat burns, the moon
  turns to the color of that from its edge in, the fireflies are gone, and as the bellow reaches them
  the trees wake, which were never trees. The piece's hooves come down (7.75 s) and throw up the
  water, the trees bow, and sink; the moon goes and the water drains away, turning (from 9.4 s). The
  next move waits for most of that.
- **What stands round it is a model of the look's** (`young = { model, material, parts, clip }`), with
  a skeleton and one clip made to the scene's times; so are where the piece's own maw is (`maw`, in
  the model's metres), the moon's light and the throat's (`moon`, `glow`) and its sounds (`sounds =
  { gathers, rises, wakes, drains }`). Without `young` the mire is as it is, with nothing in it.

### A piece awakens in a masque, and one out of an abyss (2026-12-23)

Asked for by the maintainer. Look format 77, for both.

- **A piece may awaken in a masque** (`[pieces.<id>] masque`, `masque.rs`). **What is seen, in 12.6 s**:
  the board goes dark, a house round it in which masks sit in rows; a stage long rotten stands up on it
  (0.2 to 1.9 s), and its footlights are lit one by one. The curtain opens (2.4 to 3.9 s) on another
  country: two suns over a lake, a city, black stars. A trap opens in the boards, and the piece is wound
  up through it, slowly (3.9 to 6.5 s). For a moment nothing moves. Then a sign burns behind it (7.1 s),
  the curtain tears into scraps, and all the house looks up. It bows (9.0 s); the curtain closes (9.9 s),
  the lights go out, and the stage goes down again.
- **A piece may awaken out of an abyss** (`[pieces.<id>] abyss`, `abyss.rs`). **What is seen, in 11.7 s**:
  the board cracks, light under it, and falls in from where the piece will stand (0.4 to 2.9 s); there are
  stars under it, and a hole that draws them in, burning round its edge. What it swallowed before comes up
  out of it and wheels round. Eyes open far down in it, one after another (from 2.0 s), and come up; the
  piece hauls itself out over the edge (4.0 to 6.4 s). It wakes (6.9 s), and again (7.35 s), and at each a
  wave runs out from it, over the plain and up the sky, and carries off what wheels there. The hole
  draws all of it in, and shuts (from 9.2 s), and the board is there again.
- **The stage and the wreckage are models of the look's** (`stage`, `wrack`: `{ model, material, parts,
  clip }`, as a mire's `young`), each with a skeleton and one clip made to the scene's times; so are where
  the piece's eyes are (`eyes`), the colors (`cloth`, `sign`; `hot`, `cold`, `gaze`) and the sounds
  (`sounds = { gathers, rises, wakes, closes }`). Every one may be left out.

### An abyss kept inside its area (2026-12-23)

Asked for by the maintainer. Look format 83 (`within = true` in `[pieces.<id>] abyss`).

- **All of the scene stays inside the area the piece rises in**, cut off straight up from its outline, so a
  small area shows less of it. The area alone falls away: its outline is the board broken off, whose side is
  seen under its far edge, lit from below. There is no sky round the board, and the room is let down half
  as far, so the rest of the board is still there to be seen. Dust, embers and the two waves end at the
  outline; a figure that wheels across it is cut there, its inside one flat light. The piece is never cut,
  nor the light of its eyes, and the lamps still light what stands near.
- **How**: the area's polygons are measured once as the scene begins (`ice::field_over`, as the ice and the
  sea are), and each shader reads how far a place is inside them. Without the key nothing is changed.

### A piece breaks up through the ground (2026-12-23)

Asked for by the maintainer. Look format 82 (`[pieces.<id>] breach`, `breach.rs`).

- **What is seen, in 7.2 s**, where a piece goes to a position and destroys what is built there: it goes
  down into the ground where it was (1.1 s); where it goes the ground trembles, and all on it, harder and
  harder; cracks run out with a light in them (from 1.1 s), and it heaves up. The piece bursts out (3.2 s):
  slabs of the board are thrown up, what was built there flies to pieces, and whatever stood on that is
  thrown up, turning over, and falls into its maw, which shuts on it (4.45 s) and swallows. The slabs
  sink, the ground closes (from 5.7 s), and the piece stands there.
- **When it is seen is read from the stages the view gives**, and from no word of a game's: one that moves
  the piece, and a next with fewer standing where it went. Moved anywhere else it is carried as any piece.
- **The look has** where the maw is (`maw`, in the model's metres), the colors (`earth`, `dust`, `glow`),
  what is left of what was built there (`wreck`: `{ model, material, parts, clip }`), the sounds
  (`sounds = { rumbles, bursts, swallows, closes }`), and the piece's two moments (`clips`' `dives` and
  `breaches`), which are made to the scene's times. Every one may be left out.

### What a throw did, who was sent, and what comes up out of the ground (2026-12-24)

Asked for by the maintainer. Look format 84, all of it.

- **A piece with a `breach` comes up through the ground wherever it goes**, also where there is nothing for
  it to destroy: the same in about half the time (3.9 s), with its clip `surfaces` and one sound for all of
  it (`sounds.stirs`).
- **A small piece may spring up out of the ground** (`[pieces.<id>] spring = { earth, dust, sound }`, and its
  clip `springs`) where a stage has it come to a position from nowhere: a little ground is thrown up, and
  it with it. Several come one after another.
- **Dice thrown for something are marked once they lie still**: a stage of the view says `passes`, true or
  false, and a green tick or a red cross stands up from them, over the position they were thrown for, with
  a sound for each (`[sounds] passes`, `fails`). Tick and cross are told apart by shape as well as by color.
- **A piece that another seat's power sent somewhere** (the view's `dazed`) has blue stars and light wheel
  round its head for a few seconds, with a sound (`[dazed]`: `paint`, `sound`), and the camera goes to it.
- **A frame the graphics card refuses no longer ends the program** (`refused_frames.rs`): it happened once
  in some dozens of tables opened while this was made. What it was is found and mended since
  (`rig::Rigs::register`): a game opened while the main screen was still drawing the picture of one with
  the same pieces could have a figure's part loaded a second time and drawn without its skeleton, and then
  every frame was refused and the program ended.
- **A figure is clicked on all of its height**: the box it is clicked on was round its foot, half of it
  under the board.

### What the seats hold, under the track, and a structure that differs by its place (2026-12-24)

Asked for by the maintainer. Look format 85, both.

- **A line of the status board says whose the structures of a kind are** (`[[status.holdings]]`, one for
  each kind, side by side under the track): the kind's icon, then an emblem for each one a seat holds, those
  of whoever holds most first. One that nobody holds shows nothing. It is for a game where to hold all of a
  kind wins: how near anybody is to it is read at a glance, where a counter on each seat's plaque was not.
  Which they are is a list of the view's that the look names (`list`, `only`, `seats`); what holding them
  does is said under the pointer, in the look's words.
- **A badge may be drawn as another piece on some positions** (`[badges.<key>] pieces`): one structure on one
  half of a map and another on the other half, or the same one with other figures on its foot. It takes the
  place of figures floating before it (`labels`, format 81), which stood out from the map: a client still
  draws those for a look that asks for them.

### Every awakening keeps to its area (2026-12-24)

Asked for by the maintainer: scenes made for one camera looked awkward from far off, from above and in a
headset, where a player's head is wherever they hold it. No look key changes.

- **A scene changes the board only inside the area its piece awakens in**, whichever scene it is, and what
  stands there is cut off at the outline. What is in the air may go past it, but only higher than whatever
  stands on the areas beside it, so that nothing goes through another piece.
- **There is no picture round the board or behind the piece any more**: not the wall of dark with its
  smoke, nor the night with its wood, the house with its masks, the painted country behind the curtain, the
  sky of stars, the white of the blizzard or the curtain of rain. In their place there is air about the
  piece (smoke, mist, a cloud, driven snow) that is as deep as it looks from every side, with the scene's
  light in it, and the room's light goes down as it did.
- **The dark**: the great eye opens over the piece's head and not behind it, so it is over it for everyone.
  **The mire**: the moon is a ball that hangs over the area, its light a shaft down through the mist; the
  trees stand in the area, as large as there is room for. **The masque**: the stage is as large as its area
  has room for, and turned a little aside where it has more so; the piece plays on it as small as the stage
  is, and when that is gone it grows to its size in the light that is left (from 11.6 s, for 1.5 s), so the
  scene is 14.0 s long where it was 12.6. The country behind the curtain is towers and two suns that are
  there. **The abyss**: always as `within` had it. **The blizzard**: a whirling column over the area, with
  the eyes burning in it, and snow on the area's ground. **The ice**: its blocks are thrown up more than
  out, and are splinters before they would come down beside the area. **The sea**: a storm of its own over
  the area, and rain in that alone.

### A map in relief (2026-12-24)

Asked for by the maintainer: a map whose areas do not all lie in one plane, its seas the lowest and its
lands in a few steps, to look at and to tell apart.

- **A picture board's areas may stand higher than the picture** (`[board.areas.relief]`, look format 86,
  `relief.rs`): the look gives each a height, up to 25 mm, and a material for its sides. Each is a block:
  its top is the picture's own part of it, with what is printed over the picture there (names, marks:
  hidden and shown with the rest of their layer), its edge a lip of about a millimetre that the picture's
  own line runs down, its sides a crag, each facet lit flat. The picture itself lies where it lay, so its
  moving water still reaches its shores.
- What stands on an area stands that much higher, and a click on its side is a click on it.
- **A scene lies on the top of its own area**, at that height. (While a scene still covered the whole board,
  the areas sank into the picture for it; see *Every awakening keeps to its area*.)
- **Areas that ice over or burn away may have heights as well** (look format 87): the ice lies on the
  area's flat top, within its lip, and the pit is eaten down from there. (In format 86 such a look was
  refused, as both were drawn on the picture.)
- **An area round another** has a slit in its outline, from its outer edge to its inner one. It is closed
  before the block is cut, so that the top is whole across it.
- **An area that not every game of the look has** may be given a height: without its position the picture
  lies there as it is. It is for an area with a plate of its own, laid over the corner of higher ones.

### A map adrift in space (2026-12-24)

Asked for by the maintainer. A map may be pieces of a world that lie in the dark between the stars, which
its picture had painted, with arrows for the areas that touch over the map's edges. Look format 88.

- **What is seen between the areas may be a material** (`[board.areas] under`) in place of the picture,
  where every one of them has a height: one that has none would lie under it, and is a problem.
- **Outer space is a material** (`space`, `space.rs`): clouds of two colors that turn over slowly, stars
  that twinkle at three depths, a shooting star every few seconds, and worlds the look hangs there, each
  lit from one side with its air along its rim. All of it lies as far under the board as it looks: it
  moves against the areas as the camera does, and in a headset it is deep.
- **Areas that touch though they lie apart are joined by wormholes** (`[board.areas.links]`,
  `wormholes.rs`): a throat of light arched from the one to the other, wide at its mouths, with two
  streams of light in it, one each way. The look says which areas and where each mouth lies, and a mouth
  must lie wholly on its area.
- **One closes when an area it joins burns away**, and opens again where that is taken back.
- It costs the graphics card about nothing: at 1920 by 1080 the opaque pass of such a map took 0.59 ms with
  the sky and 0.67 with the picture, and the see-through one 0.42 with fourteen wormholes and 0.40 without.

### A building on a map, and its engine at work (2026-12-26)

Asked for by the maintainer: a building a map only had as a mark on its picture is to stand there, and its
engine is to be seen running. Look format 91.

- **A look may stand a model on its map that is no piece** (`[board.areas.landmarks.<name>]`,
  `landmarks.rs`): where in which area, each part's material, a line round it, and a light. It stands on its
  area's ground, however high, is never picked, grows and goes with the map as that is zoomed, and goes
  down through the portal with the pieces when something awakens there.
- **An engine at work is a material** (`shading = "engine"`, `engine.rs`): every four and a half seconds a
  pulse runs up a column of plasma, through coils that light in turn, into a globe under a net of light,
  which flares and dies down; small lamps go on and off, and its light lies on the ground and on what
  stands near. Nothing in it flashes.

### A piece awakens within a pyramid of light (2026-12-26)

Asked for by the maintainer. Look format 92.

- **A piece may awaken within a pyramid of light** (`[pieces.<id>] pyramid`, `pyramid.rs`). **What is seen, in
  12.1 s**: the light fails, and lines run in over the area from its outline (0.1 to 1.9 s); out of them blocks
  of clouded glass rise and lock together, course by course (1.0 to 3.7 s), signs burning in some of them. A
  shape is raised within (3.3 to 5.5 s). Its eye opens (5.7 s) and looks to its one side and to its other, its
  gaze a beam that crosses the walls. They crack (from 7.0 s) and burst (8.2 s): every shard is flung out,
  turning, and goes up as embers, and a square wave runs out over the ground. The lines go out (from 10.0 s).
- **The look says** where its eye is (`eye`), the light of the stones and that of the eye (`stone`, `gaze`)
  and its sounds (`sounds = { gathers, rises, opens, bursts }`). Every one may be left out.
- **What nobody played may awaken so too**: a stage of a selection (`ext.view.stages`) may name the `action`
  a player's piece would have come by, and the piece it puts down is shown as if it had (`Stage::played`).

### A rite is seen over the whole map (2026-12-26)

Asked for by the maintainer. Look format 93.

- **A selection may be a rite that a seat performed** (the view's `rite`: `{color, at, signs}`, whose, from
  which positions, and for how many signs), and a look may have it seen (`[rite]`, `rite.rs`). **What is seen,
  in 7.2 s**, in the seat's paint: the room goes dark, and each of those positions kindles (0.25 to 1.05 s) and
  sends up two strands of light wound about each other, while a great sign is drawn on the map (0.3 to 2.5 s), a
  ring of letters of no alphabet about a star of seven points. The streams feed a black heart over the middle
  of the map (1.4 to 3.5 s), a star going round it for each sign. It falls in on itself (3.7 s) and comes down
  as a shaft of light (4.25 s), and a wave runs out to the map's edge (1.2 s): the land behind it lies black, its
  cracks alight, and is itself again.
- Whoever keeps such a position raises their hands, if the model can (its moment `calls`).
- **The look says** the light of the heart and the wave (`light`) and two sounds (`sounds = { gathers, breaks }`).
  Every one may be left out.
- **The next move waits until the wave has run out** (5.8 s); one the table shows meanwhile cuts it short. The map
  is seen whole while it plays, and the camera that follows play goes to where all of it is seen. Not while the
  pieces are kept still.

### What a seat holds, as lights on its emblem (2026-12-26)

The pen beside each emblem took as much of the margin as the slab of places did, for something there is
little of, and its figures were small there. The maintainer asked for it to go (look format 94).

- **On the table**: a light for each piece the seat's detail holds, in the paint of the color it was taken
  from, on the places the look says stand round the emblem's base, in the base's model's own metres
  (`[captives] lights`; `captives.rs`). They fill from the far side as a clock goes, and past the last
  place stand between the first ones: as many again. **A light stays where it is** while others come and go
  (`settled`), so one more is seen as one more, not as all of them moved along. One that comes kindles, and
  one whose piece goes home dies down.
- **On a seat's card**: on the portrait of each of its pieces, the emblem of whoever holds one, for each
  held, on its page too. So the table says how many a seat holds and of whom, and the card which they are.
- A light is a small dome in the paint and a glow on the stone round it, both unlit and with no bloom
  asked of the camera, so they read in a headset as in the window.
- **A look's old pen is read and set aside** (`pen`, `at`, `floor`, `room`), so a server's older look is
  still drawn, without it.
- The room it leaves is the slab's: the one look that had both has a slab half as large again, level with
  the emblem.

### A hole torn in the air is a material (2026-12-26)

A figure that climbs out of a rift was to have the rift's inside painted on it. The maintainer asked for a
shader in place of the flat picture. Look format 97.

- **A material may be a rift** (`shading = "rift"`, `rift.rs`): nothing of it lies on the surface it is drawn
  on. Each point of it looks on along its own line of sight, through nine layers of cloud that wind down a
  throat, past stars at three depths, to a light far off at its end. So what is behind moves against the edge
  as the camera does, and in a headset it is deep.
- **Its `glow` is the light it is torn with**, brightest along the edge and licking in from there, and its
  `tint` the dark it opens on. A seat's look may give a piece's part such a material, so that each seat's
  piece comes through a rift of its own light.
- **It goes with its mesh as any other does**, so a skeleton's bone tears it open and shuts it, and what is
  behind grows and shrinks with it. What it asks of the mesh is at the head of `rift/rift.wesl`.
- **No line is drawn round a part that is light in every seat's look**, as none was round one that is light in
  the piece's own (`PartKit::alight`).

### A turn ended by a tile of its own (2026-12-23)

Asked for by the maintainer: *Submit* and *End Turn* in place of the one seal, so that a seat may go
on after what must be sent (a fight, what others answer) and its turn ends only when it says so. Look
format 79 (`[action_panel.end]`, and the bar's `end_seal`).

- **Which one may be pressed is read from the view** (`Turn::may_submit`, `Turn::may_end_turn`): a key
  of it says whether the choice that ends a move ends the turn, or a part of it. A game with secrets
  does not tell what a whole move leaves, so that is not asked: a move ends the turn where its last
  selection is that choice, or one the look names (a pass).
- **One click ends the turn from the middle of a part of it**: the part is ended, then the turn, and
  all of it is sent. Where the part's end asks something first, the player answers it and presses
  again.
- **Enter is the seal that may be pressed**, *Submit* before *End Turn*: so is the one button of a
  controller, and of a headset's, that plays the move.
- The question before a move is sent leaves out the choices that only end a part of it.

### The pieces as a layer of the map, and how many there are of each (2026-12-23)

Asked for by the maintainer: to see the map without what stands in the way of it, and to read in the
codex how many of a kind of piece are left.

- **The pieces are one more of the map's layers** (`[board.areas.pieces]`, look format 80: its `label`
  and its button's `icon`), hidden and shown as the drawings are. Hidden, they are
  not drawn and a click goes through them to the place they stand in; the game is as it was. What the view's badges put on the map
  stays, which is the point: the places and what is built on them are what is left to read.
- **A piece the position counts has its dots on its own page and on a row that leads to it**, not
  only on its tile on a seat's card: so those nobody has yet are counted too, where the view says how
  many there are of them.

### What one selection brings about, a stage at a time, and banners in brief (2026-12-23)

- **Stages** (`stages.rs`): a game's rules may do several things after one selection (a piece of the
  board's own rolls a die, goes where it says, takes what stands there off), and the position sent is
  the one after them all. Its view may say what the position was like on the way (`ext.view.stages`: for
  each how many of the selection's lines of the log were told by then, the positions it is about, its
  dice, the piece it moved, and what of the cells and of the view was otherwise). The table shows each
  in turn as it shows a selection: the piece is carried, the badges it took go, the camera goes there,
  the dice are thrown there with their pips, and its lines are added to the banner of the heading they
  are under. The next move waits until the last has been; a click shows it all; where turns are
  confirmed, each heading's banner has its button once all of it is told.
  Where several seats throw for the same places, one stage each, **the dice lie together in one row**
  (`Staged::row`), each in its seat's paint, and stay until the log opens another part; the places are kept
  from the first throw on, so none moves as the next falls. One that more will lie beside is read for less
  (`READ_ON`). What a stage is about is seen lower in the window and from further off (`follow.rs`,
  `UNDER_BANNER`): its phase's banner stands at the top and grows by its lines.
- **A row of the history whose move opened a part of the log** (a line between dashes) tells what happened in
  it line by line, and more of it before the rest is folded away (`history_page.rs`, `PARTED_LONGEST`).
- **A line in brief**: an entry of the log may have a short form of each of its lines
  (`ext.log[].brief`), which the banners say in place of the line, one that is empty not at all. The
  history says the lines as they are.
- **Pictures for words** in a banner in the look's art: a seat's emblem in place of its name, a
  counter's icon in place of the word that is counted ("2 ◆"), and before the name of a book what
  stands for it. What another seat is asked is no longer said there: what it answered is.
- No new key in a look: `[banner.opens]` and `[banner.art.scenes]` give a heading its banner as before.

### Figures before a structure's foot (2026-12-23)

A badge's piece may be numbered, by position (`[badges.<key>] labels`, look format 81): a few figures,
small letters and dashes, such as what a die must show to mean the structure standing there. The
maintainer wanted them read by going near, with no plate or mark on the map to see from afar.

- `tags.rs` draws them: pale, with a dark line round them, from the glyph atlas the counts are written
  in (`coordinates::cover_image`, white, so they take any paint). The atlas has no dash, so a dash is a
  bar of its own; the atlas is left as it is, since the board's engraving is cut from it too.
- They stand just off the piece's foot **on the side of whoever looks**, and go round it as the camera
  does, so the piece never hides them; what stands nearer may, as it hides the foot.
- How large they are follows from how wide the piece is, within bounds (`Kit::tagged`). They are never
  picked.

### No table before it is known, and scenes that end at the border (2026-12-24)

Asked for by the maintainer, both seen while playing.

- **The wooden table was drawn for a moment before the pedestal.** The place a game is played in is the
  game's from the moment it is being opened, and until it is known whether the board stands on a pedestal
  no table is drawn at all.
- **A scene ends at the board's raised edge**, as if that were a wall: near a corner less of it is seen, and
  no tree, plank or wreck of it grows through the stone. Where a board's picture is not sunk, that is the
  slab's own edge. What is round the board or over it (the sky, the house, clouds and what falls from them)
  goes on past it, as it is not on the board.

### A test room (2026-12-24)

Asked for by the maintainer: a place for trying battles and animations, and for keeping positions to
play from (puzzles).

- **No game is being played there.** *Test Room* on the main screen lists the games whose definition the
  server can lay by hand (`arranges`, API 1.52; the client still talks to older servers, which list none);
  one chosen, its setup is chosen as for a game, its map and who is in it, and a table opens at its start.
- **The server lays every change** (`POST /api/game-defs/{id}/arrange`, Bingle's ADR 0187) and keeps nothing:
  a client that holds no rules cannot say where a piece may stand, what may be counted or how a battle goes.
  It says what there is to put, to set and to fight, so the panel names no game's things. The position is the
  client's, whole and unread, with those before it (*Undo*, *Redo*).
- **What is seen is what a game shows**: a room is watched as a game is, by a table whose room no game has, and
  what happens in it is told to that table as a game's moves are: a piece put down, a battle's moves one after
  another at the player's pace, a piece awakening, springing or breaking up through the ground. So nothing is
  drawn twice, and what is tried there is what players will see.
- **A panel of plain buttons**, whatever the game's look, as the maintainer asked: pieces, values, battles,
  animations and what is saved. On the board a click chooses an area, puts there what is in hand or takes it
  off, and a piece is dragged to where it goes.
- **A position is a file** of the player's (`positions` beside `config.toml`): the game and its setup, whose
  turn it is and the position. A game against bots or against oneself starts from it by the ordinary
  `start_state`, so any server that has the game plays it.

### A piece comes through a gateway (2026-12-27)

Asked for by the maintainer, for one piece of the private overlay's.

- **A piece may awaken through a gateway** (`[pieces.<id>] gateway`, look format 98, `gateway.rs`; `light` and
  `sky` are its two paints, and it has four sounds). **What is seen, in twelve seconds**: a lock of five rings
  draws itself on the ground, each ring falling twice nearer its place as a tumbler does; a silver key comes
  down out of the air, goes in over the slot and turns, and the rings' marks fall into line; the rings leave the
  ground and whirl round a ball of another sky that swells up out of the keyhole, with great globes in it; that
  bursts from its crown down, and there is the piece, among what is left of it; the rings lie down about it one
  after another, and the lock goes out.
- **The ball is a place and not a picture of one**: each point of it is drawn along its own line of sight, so
  its stars and clouds stay where they are as whoever looks goes round it, and each eye of a headset sees them
  as deep as they look.
- **The piece is hidden by the ball while it is raised**, and by nothing stood before it, so it is as well
  hidden from behind and from above.
- **On the ground all of it is cut off at the area's outline**, the lock's rings too, which in a narrow area are
  larger than there is room for; in the air they go past it only over what stands beside it.

### A piece is found asleep under a heap of rock (2026-12-27)

Asked for by the maintainer, for one piece of the private overlay's.

- **A piece may have slept under the ground** (`[pieces.<id>] slumber`, look format 99, `slumber.rs`; `eyes` and
  `mouth` say where those are, `light` and `gaze` are its two paints, and it has four sounds). **What is seen,
  in thirteen seconds**: the ground breaks into columns of black rock, from its middle out, that heap
  themselves up over a light far down between them; the heap breathes, twice, its cracks brighter as it fills
  and steaming as it sinks; black things well up round it, stand and open their eyes; it opens, and the piece
  is carried up asleep on a seat of the same columns; it yawns, and the sparks, the steam, those that stand
  round it and at last the light of the room are drawn in to its mouth; it lets that go, the stones leap as
  the breath goes over them, and it is awake; then they sink, its seat the last.
- **The room goes darker than in any storm, and only for the yawn**: a scene may ask for more than a storm's
  dark (`Weather`), which takes from the lights what a storm leaves of them. It goes over a second and comes
  back once.
- **The columns are cut out of the area's own outline**, each without a hollow, and are lower towards it: a
  heap cut off sheer at a coast was a glowing wall from the front.

### A piece is born of the first slime (2026-12-27)

Asked for by the maintainer, for one piece of the private overlay's.

- **A piece may awaken out of the first slime** (`[pieces.<id>] genesis`, look format 100, `genesis.rs`; `flesh`,
  `glow` and `slime` are its paints, `stones` the model that stands round it, and it has five sounds). **What is
  seen, in thirteen seconds**: slime wells up in spots that run together over the area, blisters bursting in
  it; great stones are thrust up out of it and signs write themselves on them, whose light runs through the slime
  to its middle; there an egg as large as the piece swells up, and an eye opens in it and looks about; to the
  beat of a heart the eye divides and the egg after it, five times; the heart stops, the light sinks, and all
  thirty-two eyes look at whoever looks at them; they shut, the heap is torn open, and there is the piece; the cells
  slough off it, fall into the slime and creep away, an eye in each; and all of it is called back, and the piece
  takes it in.
- **The eyes look at whoever looks, from whichever side**, so the heap has no back: each client's are turned to
  its own player, and a headset's to its wearer.
- **The cells are not a clip**: how a heap of balls presses itself into flats and furrows is worked out for each
  corner as it is drawn, so it is as smooth near as far, and a model of it need not be carried.
- **The stones are moved by the scene**, so where there is room for fewer there are fewer, each clear of what stands
  on the board; their model has no more of a skeleton than a scene's models must.
- **A scene cut short ends what its piece was doing in it** (`rig::Ends`), here and in every other awakening: the
  piece's clip is made to the scene, and went on alone for as long as it had left, so a piece that was still small
  or folded up while something hid it stood on the board like that for seconds. It fades to its stance now.

### A place has its music (2026-12-27)

Asked for by the maintainer: a dark soundtrack for the sanctum, a way to turn the music off, and a slider.

- **An environment may name a piece of music** (`music`), played over and over under the game while the table
  stands there (`music.rs`), beside its ambience and faded as that is. The sanctum has one; the garden and the plain
  table none. **Composed and synthesised, not recorded** (`assets-src/sounds/music.py`): four minutes in D
  minor, a drone, a men's choir, low strings, a felted piano's four notes and a far bell, which run on into their
  own start. -20 dBFS RMS in its file; at the usual volume 12 dB under that, below the effects.
- **It is decoded as it is played.** Bevy's own loop keeps every sample it has decoded, some sixty megabytes here.
- ***Settings, Music***: *On* (the default) or *Off* (`music` in `config.toml`), and under it a slider from 0 to 100
  (`music_volume`, 50 by default), heard as it is dragged and kept once let go of, with a button at each end for a
  controller, whose directional pad goes from button to button. It is the client's first slider: the page is not
  drawn again while it is dragged, and a headset's beam that slips off the panel meanwhile stays where it was on it.
- **Not done**: nobody has listened yet (an agent cannot); music for the garden; music that follows the game.

### A piece comes down with the moon (2026-12-27)

Asked for by the maintainer, for one piece of the private overlay's.

- **A piece may come down with the moon** (`[pieces.<id>] moonlit`, look format 101, `moonlit.rs`; `eyes`, `moon`
  and `round` say where its eyes are and the moon it bears behind its head, `pale` and `gaze` are its two paints,
  `cats` what leaps out of it, and it has four sounds). **What is seen, in thirteen seconds**: night falls and a
  moon waxes over the area, which turns to grey dust and craters under it as it fills; black cats leap down out
  of its face, a dozen of them, and sit in a ring looking up; it opens, and is a cat's eye, that looks at whoever
  is looking, to the one side, to the other, and down; it comes down, its slit wide, and closes, and stands on
  the ground; it draws in off the piece that is within it, up into the moon that has behind its head; the piece
  strikes the ground, its eyes light, and a ring of light goes out over the dust as the cats bow; then they leap
  up over it, one after another, into its moon, and the dust goes.
- **What stands in a scene may have a second clip** (an actor's `then`), which goes on from the first: the cats
  come at times of their own and all attend at one.
- **The eye looks at the player**, whoever looks and from however high, and only then about: level, it was the
  lid that was seen from the table.
- **In a small area the cats are smaller**, so that there are some: at one size there was no room for any in the
  smallest.

### A piece awakens out of a star (2026-12-27)

Asked for by the maintainer, for three pieces of the private overlay's of which the third is what the first two come
to: theirs were to be shorter and simpler, and its the grandest of the three.

- **A piece may awaken out of a star** (`[pieces.<id>] nova`, look format 102, `nova.rs`; `act` says which of three
  scenes it is, `eyes` and `heart` where its eyes are, in the order they light, and its heart, `hot` and `cold` are
  its two lights, and it has up to five sounds).
- **`burst`, in five seconds**: a spark over the ground is a star, that swells with three beats as the ground
  breaks open under it; it is torn apart from within and flung out as embers, and there the piece is, roaring.
- **`collapse`, in five**: the same the other way about. All there is runs inward to a black ball with a ring of
  light round it; that falls in on itself, down into the piece's own heart, and threads of light creep out of it
  over the ground.
- **`union`, in fourteen**: a sky of stars opens; a star and a black one wheel about one another, each drawing its
  light after it, the dark one feeding on the bright, nearer and faster until they meet; they are one, half of
  each, whirling; it stops, and for a moment nothing moves; it opens along a spiral, and is a galaxy about the
  piece, an arm of each light; its eyes light one after another; it roars, and all of it is wound up into its heart.
- **The galaxy is thinned before the piece**, for whoever looks and from wherever: it hid the face it was all for.

### An area is scourged (2026-12-27)

Asked for by the maintainer. Look format 103.

- **A selection may be one that scourges an area** (the view's `scourge`: `{color, at, dice}`, whose, where, and with
  how many dice), and a look may have it seen (`[scourge]`, `scourge.rs`). **What is seen, in 6.6 s**: the air over
  the area cracks, and is ripped open on somewhere else (0.5 to 1.1 s); what is loose is drawn up into the tear, and
  something gathers in it; a beam comes down (1.75 s) and is drawn over the ground along a coil, from the outline in to
  the middle. Behind it the ground is molten, and a third of a second after it has gone by bursts into flame, one
  place after another; the land burns black out from there, its cracks alight. It pours at the middle, and is cut off
  (4.2 s): a wave of light runs out to the outline, the ground behind it is itself again, and the tear shuts.
- **What stands there stays**, and trembles as the beam goes by. Whom the game kills with nothing left to choose falls
  as the beam is cut off, in the light, by a stage before the position it led to; whoever has to choose is asked after it.
- The more dice, the thicker the beam.
- **The look says** the light of all of it (`light`, the seat's paint without) and three sounds
  (`sounds = { tears, burns, shuts }`). Every one may be left out.
- The area is made large and the room dark for it, as for a piece that awakens, and it goes by the same setting. The next
  move waits for it (5.25 s); one the table shows meanwhile cuts it short. Not while the pieces are kept still.
- The test room has it, of any piece: *Its area scourged*.

### Dice given out by hand, seats as the wheels run, and a track in two lanes (2026-12-27)

Asked for by the maintainer, after a game. Look format 104.

- **What was rolled is given out by its die.** Whom each result of a battle falls to was chosen by a click on
  the unit, and still is. The enemy's dice that show what is being given out glow meanwhile, and each may be
  picked up, with the mouse or a headset's hand, and put down on a unit: the one it would fall to has a line
  round it, and that is the click on that unit. Let go of anywhere else, the die goes back to where it fell. The dice on the
  table are those still to be given out, however they are given (`[battle.assign]`: the action, what each part
  of the battle gives out, and the view's field of a side that says how many are left; `battle/assign.rs`).
- **Seats sit as the wheels run.** The seats went round the table from the player against the clock, first to
  the player's right, while the wheels that show a choice of the order of play run with it: the wheel that said
  clockwise named the seats in the order they sat the other way round. They sit with the clock now, the next in
  the order of play at the player's left (`Seating::clockwise`), and the status board lists them as before.
- **A track's spaces in two lanes** (`[track] zigzag`): by turns either side of the margin's middle, as far apart
  as the flat of the margin has room for, each the same gap from every other. In a margin of 70 mm a row is
  about two thirds as long.
- **A piece may be put down where others stand**, where a position's pieces stand side by side. A piece picked
  up that no click had chosen could not be let go of over a position with anything on it, as on a board of one
  piece a space: with a retreat to choose, only the empty areas took it.

### Dice lie on the area they land on (2026-12-28)

A battle's dice were laid at the height of the area it is in. They land in front of what stands there, in
rows longer than most areas are wide, so many of them lay on a neighbour with a height of its own: sunk in
the block of a higher one, or in the air over a lower one, in the window as in a headset. Each die now lies
on the highest ground there is under any of it (`battle::ground`, `Raised::beneath`), and says so to the
zoomed map (`map_zoom::RestsOn`), which took the ground under its middle.

### A piece out of its button (2026-12-28)

In a headset a new piece is put on the board by hand as one that is moved is. With a row of choices open that
each bring one, the grip closed as the beam is on a button makes that choice, and the piece flies out of the
button into the hand; the places it may go are lit, and it is put down on one. Let go of anywhere else, it goes
back into the button and nothing is chosen. The trigger is a click on the button, as before. Which buttons do
so is read off the turn (`Turn::brings`: every selection the choice goes on to puts one new piece at a
position), so no game says anything for it. The slate over the row tells of it.

### Who is first, where a battle is, and what is built is seen and heard (2026-12-28)

Look format 105. Each is a look's to ask for, and none names a game.

- **A marker beside whoever plays first** (`[first]`, `src/first.rs`): it stands on the board's rim beside their
  emblem and points along the rim to whoever plays next. The view says who is first and which way round play goes,
  so it turns about where a game turns the order round, and is carried across as another seat becomes the first.
- **A flag where a battle is fought** (`[battle.flag]`, `src/battle/flag.rs`): it drops into the position as the battle
  begins, with a sound, both sides' emblems on it. The card over the board says where a battle is in words, and in
  a headset it may be behind the player's back.
- **A piece may be heard as it plays a moment** (a piece's `sounds`, by the moment of its `clips`): what stands where
  something is built works at it, and is heard at it. An action that names no piece is played by all of that seat's
  there, but where one of them stands on a badge it is that one's to do. The outline of a part that its bone
  draws larger, as a tool taken into the hand, is as thin as the rest of the piece's.
- **A piece that goes from place to place is heard** (`[sounds] moves`), in every seat's hands.
- **A piece may lie on a tablet** (the view's `on` of a tablet, a piece and its color): what one seat laid on
  another's to keep it from being used, which until now was a line of its words.

### Dice on the area they are thrown for, and a globe within reach (2026-12-28)

Asked for by the maintainer. Look format 106.

- **What an area is scourged with is thrown on it.** The selection said how many dice, and only its scene was seen;
  the stage it is told by may name them now, as a battle's phase does, and they are thrown in the area as the air
  over it cracks, in the paint of whoever scourges it, half as large again as a battle's where there is room. They
  lie where they fell, under the beam, until the scene is over, though the stage they came with is over before.
- **On a globe they lie on the ball**, which is seen whole for it, and for all that is done there.
- **A globe hangs low, turns easily, and in a headset is taken in the hand** (decision 49).

### After that

- The rest of a game: clocks, undo and take-back requests, draw offers, replay by itself and analysis;
  reserves and pools; tints and counters by name, and the badges no look draws as a piece; card zones for card games that are not
  a patience.
- More games: boards that are neither a grid nor hexagons, reserves beside the board (Tak's
  stones in hand), drawn from their definitions.
- Appearance (begun in stage 9): a camera per game; hand-made looks for a few more games that
  reward it; more of the private overlay's games (*Private games*).
- Ray tracing in the lighting: a plan in phases, with what Bevy 0.20's Solari offers and costs
  on a real card, is [ray-tracing.md](ray-tracing.md), for the maintainer to decide on (#80).
  Nothing of it is built.
- Other languages: a plan with what it would cost (the client's words counted, Bevy's text tried with
  Arabic, Chinese, Japanese and Korean) and whether to do it or send players to the web page, is
  [languages.md](languages.md), for the maintainer to decide on (#75). Nothing of it is built.
- Maybe macOS and the Steam Deck; tutorials and puzzles. (Release builds: decision 11; a
  controller: decision 31.)

### VR: usable (2026-11-21)

The aim is the same table in SteamVR, through OpenXR: first with the headset's controllers, a
ray and a trigger being the same gesture as a click, and later with hand tracking, pinching a
piece. It was to wait for the desktop client (decision 6); decision 10 starts it beside it.

What the desktop client has kept for it:

- **Real-world scale**: one unit is a metre, the table top is at y = 0 and a board is the size of
  a real one.
- **Input becomes gestures in one place**: nothing but picking and the flat camera reads the mouse.
- **The camera is replaceable**: nothing depends on there being exactly one camera or on where it
  is.

Steps:

1. **A spike** (built; it runs in the maintainer's headset through SteamVR on Windows):
   `--vr`, in a build with the `vr` feature, starts an OpenXR session, and the environment
   chosen is drawn for each eye with the player sat at the table (`src/vr.rs`). An eye has the
   environment's light and MSAA, and none of the flat camera's effects. The window shows a
   copy of what the player sees (step 11) and draws no table of its own (`src/window_rests.rs`), unless
   `vr_window` or `--vr-window` has it; and the sun's shadows are drawn once for
   both eyes (`src/eye_shadows.rs`). Before, a frame had the table three times and the shadows
   three times; the two together took 28% off a frame on a crowded board (35.8 to 25.8 ms on an
   RTX 2080 Ti at 2644 × 2644 an eye). A frame there also waits for the processor, which readies
   every batch of every view again each frame: with the toon materials in one binding and no views
   left for the maps the second eye does not draw, that went from 20.0 to 15.4 ms (a Core i9-9900K,
   the pictures made small so that nothing else counted). With no runtime it says so and runs in the window alone.
2. **A ray from each controller** (built; it works in the maintainer's headset): each is one of Bevy's
   pointers (`src/ray_pointer.rs`), so its trigger on a cell or a piece is the click the mouse
   makes, through `play.rs` unchanged. A face button plays the move and another goes back.
   The sticks move the player about: ahead and back and sideways, a turn, up and down.
   The ray is no longer drawn (2026-12-26; step 10 says why).
3. **A menu in the headset** (built; it works in the maintainer's headset): the left hand's
   menu button opens a panel in front of the player (`src/vr_panels.rs`), Bevy UI drawn into
   an image by a camera of its own and pressed with the same beam (`src/world_panel.rs`,
   `ray_pointer::Panel`): the move, sitting again, what is shown, the place, quit.
4. **The game's panel in the world** (built; it works in the maintainer's headset): the window's own panel, given to a
   panel beside the table while a headset's session runs, and back to the window after. And
   **starting in the headset by itself** when a VR runtime is already running (its server
   process is looked for: SteamVR's `vrserver`, Monado's, WiVRn's), as games do; `--vr` and
   `--desktop` decide instead, and a run that `--frames` or `--screenshot` limits does not
   look.
   Bindings are suggested for the controllers OpenXR's core names, and SteamVR maps the
   headset's own onto them.
5. **The rest of the interface in the world** (built; it works in the maintainer's headset): every UI root of the
   window's but the game's panel is given to a screen before the player while a session runs
   (in a room of its own since 2026-12-26: decision 47)
   (the login screen, the main screen, friends), shown while no game is watched; the right
   stick scrolls a panel the beam is on; and a keyboard of our own (`src/vr_keyboard.rs`)
   stands before the player while a field that takes typing has the focus, sending what the
   real keyboard would. SteamVR's own keyboard belongs to OpenVR, not OpenXR: using it would
   mean loading Valve's `openvr_api` library beside OpenXR, so it is set aside. **The escape
   menu** has a panel of its own, opened in front of the player by pressing the right stick
   (or Esc), or the Steam Frame's right *Menu* button. SteamVR shows the Frame's controllers to
   an OpenXR game as Touch controllers, with no right Menu button, unless the game asks for
   Valve's `XR_VALVE_frame_controller_interaction`; the client asks for it (a runtime without
   it goes on without), and suggests bindings for the Frame's own profile where it is taken.
6. **On the Steam Frame itself** (built; it runs on the maintainer's Frame, with no PC): a
   build for arm64 Linux, made on x86-64 against Valve's Steam Runtime 4 arm64 SDK
   (`scripts/frame-sysroot.sh`, `scripts/release-build.sh steam-frame`), with the OpenXR loader
   built for it in `lib/` beside the binary, uploaded by Valve's SteamOS Devkit Client
   (README). It is far too slow to play for now: the Frame's graphics are a phone's, and the
   scene was tuned on a desktop card. Next: a lighter standalone preset (each eye's
   resolution, shadows, MSAA, a lighter garden), measured on the device.
7. **What is spread, and the game's panel where the player wants it** (2026-12-06; not yet
   tried in a headset): what `spread.rs` lays over the darkened window (the wheels, a pile
   looked at, a slab, the tablets a choice offers) went to the screen across the table, which
   is hidden during a game, so it was never seen. It has a panel of its own now, opened in front
   of the player each time something is spread, as the escape menu is. The game's panel has a
   bar over its top edge and a corner at its top right (`src/panel_grip.rs`): a pull of the
   trigger on the bar carries the panel along the beam, turned to the hand, and on the corner
   sizes it (half to two and a half times) about the middle of its top edge; neither is a
   click. It stays where it was put for the run; keeping it in `config.toml` is for later.
8. **A HUD, as a trial** (2026-12-07; not yet tried in a headset): panels standing still in
   the world, pictures of the window's UI, proved hard to use in a headset. So what is not a
   thing of the table may be a gadget at the edge of the player's view instead, carried with
   the head as a helmet's display is (`src/vr_hud.rs`). First the action tray (below the
   middle: a button for each choice, its label and its count as dots, the beam's trigger on
   one making it; nothing is spread for the tray meanwhile), the phase and the round (above:
   the game's view's `phase` and `round`, else the ply or the move), and placeholders left and
   right. Flat shapes and words only, unlit, at 0.7 m, drawn over everything on a render layer
   only the eyes draw; a button or a grip takes the beam before anything nearer
   (`ray_pointer::Target`, `OnTop`). Hidden under a menu or a spread, and outside a game. The
   Steam Frame's right Y shows and hides it (`config.toml`'s `hud`); *Settings* › *Adjust
   HUD* shows a grip beside each gadget, which the beam carries in or out (6° to 50° from the
   middle; `hud_reach`). `--hud` shows it in the window, with the window's camera. Open: whether
   it reads better than the panels; whether it should follow the head with a little lag rather
   than at once (it is placed from the frame's head pose, which the runtime refines once more
   before drawing, so it may swim a little on a quick turn); and what goes in the placeholders.
   There is no phase or round in Bingle's API: the view's own are read, as identifiers.
9. **The interface as things of the table** (2026-12-25; not yet tried in a headset): what a game
   asks of the player belongs on the table in a headset, not on a pane in the air. First the action
   panel's icons, as buttons lying on the board's margin on the player's side
   (`src/slab_buttons.rs`), in place of what the seats have there: a button (the Steam Frame's right
   bumper) changes between the two, since a margin has room for one of them and both are wanted, and
   the headset's menu does for controllers with no button to spare. They change by themselves too
   (2026-12-26; `slab_buttons::Follows`): the buttons lie there as the game comes to wait for the player,
   and what the seats have as it waits for another, once it has for a moment; what the player changes by
   hand stays until then. Each is a block of stone with the
   look's own icon raised in it from the picture itself, so a look needs nothing new; the one under
   the beam comes up, is lit as a position is and is felt in the hand. `--vr-ui` has them in the
   window, for the mouse. Then what the button pointed at does, on a slate of stone that hovers over
   the row and leans back to the player's eyes (`src/slab_tooltip.rs`): the look's own slab, a dark
   tablet laid over its places, and an interface drawn on that (`src/stone_slate.rs`). And the
   status board on such a slate in the left hand (`src/hand_slate.rs`), brought up by that hand's
   bumper, its tabs turned by its directional pad: the very column of the window's right, laid on the
   slate's face, with a seat's card and the book's pages over the board. `--vr-slate` holds it before
   the window's camera. Not tried in a headset yet: how it sits in the hand (`held`) is reckoned.
   Over the board, in the same stone, a section says what the player is asked now, as the window's
   plaque does (`src/hand_slate/prompt.rs`), and any of its corners, drawn out or in with either hand,
   makes it from half to twice as large, growing out of the hand that holds it
   (`src/hand_slate/size.rs`); the size is kept. The grip of the hand that has it lets go of the slate, and
   either hand's closed near an edge takes it again (`src/hand_slate/held.rs`, 2026-12-26, in place of an anchor
   and a grip drawn on its corners): **a hand reaches for the thing itself, so nothing is drawn to be pointed
   at**, and it is drawn onto a corner it comes very near, which says that it may be taken
   (`src/grasp/handhold.rs`). An edge does so from hardly further off, though the grip takes one from 10 cm: a
   hand drawn there from so far could not point at what is by the edge. Let go of, the slate stays in the world
   where it is, since whoever puts it down puts it beside the table. It is in the hand again when it is brought
   up where the player would not see it, or its button would seem to do nothing. What a beam may click on the slate is lit, by a
   shader of ours in the scene just over its face, and felt (`src/hand_slate/touch.rs`), as the buttons on the
   board are: it is told by the parts every button of the interface has, so the pages know nothing of it.
   What is on the slate stands out of it (`src/hand_slate/relief.rs`, 2026-12-26): a picture on a flat face
   looked like a screen held in the hand. **The interface is not modelled a second time**: a block's front is
   the picture of the interface itself, higher up, its edges rounded off and shaded, a shadow about its foot,
   so that a page made for the window has its relief by saying which of its parts are plates.
   The button that goes back is the slate's while the player looks at it (`src/hand_slate/back.rs`): from a page
   to the one before, to the card, to the board. With nothing left to go back from it does nothing, so that a
   press too many takes back no choice.
   A choice shown as wheels (the way round the seats play, which of them is first) was the last to open a pane
   in front of the player. It is made on a slate of its own now, over the row where a button is told of
   (`src/wheel_slate.rs`, 2026-12-26): a round button of stone for each, the wheel's own pieces lying in its
   dish, moved, lit and felt as the row's buttons are. The panel does not offer the choice meanwhile, and there
   is no *Look at the table first*: the table is in view beside the slate.
10. **Figures moved by hand** (2026-12-25; not yet tried in a headset): pointing at one of a crowd of small
   figures with a beam and pulling a trigger was fiddly, and nothing like moving a figure. So while the player
   may pick figures up to put them somewhere, each controller is a hand (`src/grasp.rs`), a model of ours of
   smoked glass, half as large as a real one so that it hides little. It is drawn to a figure it comes near
   and stays on it until it is well away or clearly nearer to another, to the side of the player's line of
   sight. The grip (or the trigger) picks the figure up, with a short pulse; it goes with the hand, the area
   under it lights up where it may be put down, and the grip opened puts it there or lets it go back. **To the
   rest of the client it is a drag like any other** (`drag.rs`), so the rules of what may go where are asked
   as they always were. A hand goes further than the arm that holds it out, as the board is wider than a
   sitter's reach. What was moved, from where to where and what the moves have cost so far was told on a large
   slate past the board's far edge, where it hid nothing of the map. **That slate is gone** (2026-12-27): it was
   far from where the player looks, and in the way of what stands there. Each way a figure was put down has an
   arc over the board instead, from where it was to where it is (`src/arcs.rs`), until the move is sent.
   `--vr-hand` has one hand in the window, for the mouse.
   **After it was played in a headset** (the same day): a hand that lay flat and small, ahead of the controller
   and along its beam, was nobody's own. It is now where the player's is and as large: OpenXR says where the
   palm is about a controller (its grip pose), and how the hand lies there was fitted to a model of the Steam
   Frame's own controller. That large it would cover the figures, so it gets smaller as it comes near one, by how
   tall that is, and the figure grows with the hand as it is lifted, up to two and a half times, and is its own
   size as it comes down. **Both go by where the hand is, not by time**: nothing changes size by itself. The
   bands about its wrist are gone, and the arm fades out instead. Its reach beyond the arm begins further out,
   so that over most of the board it is where the player's hand is. How that feels is again only reckoned.
   **Any figure may be picked up to be looked at** while the board waits for nothing (2026-12-25): on another
   seat's turn, and on the player's until they choose an action. A controller is a beam then, which the buttons
   and the panels need, and a hand only near a figure. It is no drag: nothing is asked of the turn, no area is
   lit, and the figure goes back wherever the grip opens. Both grips closed at once are the map's still, though
   one of them met a figure. **A figure in the hand may have a moment of its own** (a piece's `clips`, `held`, look
   format 90), looped for as long as it is held: one that would rather be put down. It has it whoever's it is, and
   also while it is only looked at (2026-12-26, asked for by the maintainer; at first only one to be moved had).
   **The hands are always there** (2026-12-26, asked for by the maintainer): a controller that was a beam at one
   moment and a hand at the next was two things to learn. It is the hand now, in the main menu too, and the beam
   comes out of its first finger, which is held out along it while there is nothing to take hold of. Coming to a
   figure, the finger bends in with the others and the beam goes; so it does as a fist, and in the hand that has
   the slate. The hand has no seat's paint where the player has no seat.
   **No straight beam, and figures pulled over from afar** (2026-12-26, asked for by the maintainer, after the
   gloves of Half-Life: Alyx; not yet tried in a headset): a laser out of a fingertip was the one thing about the
   hands that was a tool's and not a hand's. What is pointed at says so itself. A button, a tab or a handle is lit
   as it was, and nothing is drawn to it (but on the flat panels, since the same day: below). A figure that may be
   taken glows, and a strand of light in the player's paint is bent over the table to it from the fingertip
   (`src/grasp/strand.rs`), beads running along it to the hand, the way the figure will come. The grip closed takes hold of it there, and the hand drawn back fast, or
   the wrist flicked up, has it fly over along that line and into the hand (`src/grasp/yank.rs`), where it is
   carried as one picked up is, and to the rest of the client is the same drag. **Nothing has happened until the
   yank**: the grip opened before it lets go of nothing, so tapping it twice still looks closer at a map, and
   both grips are still the map's. Only the grip does it, since the trigger from afar is the click it always
   was. A figure is small from there and a hand shakes, so the one nearest the ray is meant, within two degrees,
   and stays so until another clearly is. **A bead of light is left** (`ray_pointer::bead`), only where the ray
   meets something of the table that says nothing by itself, an empty space or a bowl: without it there is no
   telling which of them the trigger would click. How far and how fast a yank is was reckoned at a desk, and is
   to be tuned in a headset. `--vr-pull` has such a hand in the window, for the mouse.
   **A hand is no longer drawn onto the figure it is near** (2026-12-26, asked for by the maintainer after playing
   so): in a dense crowd it stuck to one, and had to be pulled away from it to come to the next. It stays the
   player's own, and the figure it would take has a pale line round it, outside its ink (`outline::Marked`). That
   is the nearest to the place between the fingertips, and keeps the line only until another is an eighth nearer.
   The hand goes to the figure as it takes hold of it. All that may be moved glow in the player's paint as they
   did, so a brighter glow would not have told the one from the rest.
   **What an action button does is told where the player wants it** (`slab_tooltip::ActionTips`, 2026-12-26, asked
   for by the maintainer): over the buttons, where it stood before part of the board; past the board's far edge,
   two and a half times as large, so about as large to the eye; or nowhere. It is in the headset's menu, and in
   *Settings* there (`vr_action_tips`). Across, it has the place of the slate of what was moved, which makes way.
   **A pile looked at comes to the player** (`tokens_aloft.rs`, 2026-12-26, asked for by the maintainer; not yet
   tried in a headset): its tokens were a flat picture on a screen, opened in front of the player. They now fly
   from where they lie to where a button's words are told, and what they come to is on one more over them, in the
   seat's paint. Only those that still count come: the ones turned up lie face up on the table already. They stand
   where the player chose for the words, over the row where those are turned off.
   **What may be clicked on a panel has the strand too** (2026-12-26, asked for by the maintainer; not yet tried in
   a headset): in the menus, the main screen and a game's setup a button under the beam changed its shade and that
   was all, which said little about where on a wide screen the hand was pointing. The strand a figure from afar has
   is bent over from the fingertip to the place on the button the beam is on, and flares up while the trigger is
   down; between two buttons it swings over, and beside them, or on one that is turned off, there is none, so it
   says that a click there does something. It was for the flat panels alone, since what is on the slate in the hand is
   lit by a shader of its own already; played in a headset (2026-12-27), it was missed there, and it is for every
   panel now. The buttons on the board, which are no panel, are still only lit.
11. Sitting at the seat played; comfort and settings; the window showing what the headset sees. The last is
   there (2026-12-26, asked for by the maintainer, to show the game to others and to record it; not yet tried in
   a headset): the first eye's finished picture is copied to one of the client's own and shown over the window
   (`src/eye_mirror.rs`). It was to be asked for, and is there by default since it adds about 0.1 ms to a
   frame of 12 (a camera of 3036 × 3036 in an eye's place, on an RTX 5080 Laptop); `vr_mirror = false` in
   `config.toml` leaves the few words that were there. It is not what the window did before
   it was given a rest, which was the table a third time, from a camera that is nobody's; that is still
   `--vr-window`. An eye's picture is as good as square, so a wide window shows its middle. The head's every
   movement is in it: a picture held steadier than the head would have to be drawn on its own.
12. **The hands of step 10 following the player's own fingers** (2026-12-27, asked for by the maintainer, and tried
   by them in a headset with the Steam Frame's controllers: the hands follow theirs): with a controller in the
   hand, built. The Steam Frame's and the Index's feel each finger along the handle and on the buttons, and SteamVR
   works out from that where the joints of the hand are, which it tells an OpenXR game as it would of a bare one
   (`XR_EXT_hand_tracking`; seen with the Frame's, whose fingers were drawn by their joints). The plugin asked for
   that all along, and nothing read it. Each length of the model's fingers is laid along the player's own
   (`src/grasp/fingers.rs`), and the hand lies about the controller where their joints have it, in place of where
   that was reckoned to be. Where a runtime has no joints to tell of, the fingers go by what they touch: the thumb
   on a button, the first finger on the trigger, the others on the grip. The log says which it is.
   Two things are not the player's own. **A hand that has something in it is made to be about that**, since a real
   fist would go through the figure. And **the ray starts where the first finger would be held out**, though the
   finger drawn is bent on the trigger: by the finger itself, a trigger pulled would turn the aim aside just as it
   counts. So a hand that points with its finger on the trigger no longer looks as if it pointed; held out, the
   finger lies along the ray as it did.
   Open: whether a fist is drawn shut or as about the controller is the runtime's to say
   (`XR_EXT_hand_joints_motion_range`, which SteamVR has, would let the client ask). Not tried: the Index's
   controllers (SteamVR takes what is suggested for them), and the fingers by touch alone. Bare hands, with no
   controller (a pinch for the trigger), are still to come.
13. **The same hands in every game** (2026-12-27, asked for by the maintainer; not yet tried in a headset). Steps 9
   and 10 were built for a game whose look has a panel of actions, a status board and a pedestal, and each part
   asked for one of them. None does now.
   **What a hand may take is what a press may drag** (`drag.rs`, `play::may_carry`), in a game with no look too: a
   piece on the board, with those of its stack that go along, and what lies beside it (a bowl, the stone that waits
   over it, a supply, the stock, a bowl of fences). A bowl gives a piece of what is in it; of a line of pieces the
   very one leaves, and its place stays empty until it is put back. So there is one rule of what may be carried, and
   the hand, the yank, the line round what it would take and the light where it goes all follow from it. The places
   it may go are lit while it is held, whatever the player has set, but where nearly every place is one.
   **Any table may be made larger**: one with no pedestal by its slab's corners as well. A place says which of its
   nodes are its table and how much floor there is (`[seating.table]`); the table is made wider only once the board
   no longer fits it, and the cushions go out with its edge.
   **The game's menu is on the slate**: with no status board, the game's own panel, written larger, with its chat
   and its moves over it. It comes up by itself as the game begins, once, since the player's choices and the button
   that plays a move are there alone. In the lobby and at the end, with the slate put away, it stands beside the
   table as it did, so that the way on is never out of sight.
   **After it was played in a headset** (the same day; what follows is not yet tried in one):
   **What a click only takes off the board could not be picked up**, since no drag carries it: a ring removed at the
   end of a turn. A hand lifts it, and puts it down anywhere but where it stood (`Lifts::Off`,
   `play::may_take_off`); only one that stands alone, as of a stack the hand would hold the top. And **a piece placed
   by a click on a space, with no bowl and no supply to take it from**, was nowhere to be picked up: it waits beside
   the board while there are hands (`Kit::hand`).
   **The slate of what was moved is only for a game with a panel of actions.** Where one piece is moved, or one ball
   put down, the board shows it, and the slate was large and said nothing.
   **A larger board is not a thicker one** (`table_size/slab.rs`): the player's room is what is scaled, so the slab
   grew in height with it. It is let down into the table by what is too much, with all that is on it, and what
   stands beside it stays on the table. Not one on a pedestal, nor a map that zooms.
   **The sanctum's table is as wide as its game needs** (`TableTop::least`): two metres of wood round a board of 28
   centimetres left it lost in the middle. What lies beside a board counts, and nobody sits nearer than they did; a
   player already sat down is sat again where the table's edge has moved. The garden's keeps its size: it is a part of
   the place, low, with cushions round it.
   **Cards are taken by hand too.** They had been left to the trigger, which plays a card at a pull, with no way to
   think better of it, and a fan's cards are narrow to point at. Only those that may be played now are offered. One is
   reached for along the strip of it that is seen, has a rim (the line round a figure is a shell, and a card has no
   inside to push it out from), and is pointed at by where the ray meets it, never by the angle, since the cards of a
   fan are as near a ray as each other. It is played by being put down well away from the fan, over the cloth: any
   place there will do, and the one where it will lie glows.
14. **A seat's slab picked up to be read** (2026-12-27, asked for by the maintainer; not yet tried in a headset).
   A click on a slab beside an emblem hung a flat picture of it before the player, the window's own view of it, with
   the table dimmed behind. Now a click there does nothing but what the slab's places do, and the grip takes the
   thing itself, anybody's, in either hand (`slates/in_hand.rs`): from beside it, or from afar with the pull that
   brings a figure over.
   **It turns to the player as it comes**, held by its lower corner: a slab lies flat, small, and most of them the
   other way round, so held as it was taken the hand would lie over its words and the player would have to turn
   their wrist about. **The other hand draws it larger by any edge or corner**, out of the hand that has it, up to
   55 centimetres. Its words are then shown from the large picture that the view over the window has, once that is
   written, since the small one it lies there with looked soft so near. The size is not kept, as the menu slate's is:
   let go of anywhere, it goes back to where it lies and is as large as it was.
   **The grip is held, not pressed once**, unlike the menu slate's: that one is carried for a whole game, and this
   is looked at for a moment and dropped.

Open: the headset sets the room's floor aside (the head is put at a sitter's eye point, so any
chair does); whether the floor should count where the player really kneels. CI does not build
the `vr` feature yet (the release workflow does, on a tag).

A note on hands: [Frametop](https://github.com/Frametop/frametop) tracks hands on the
Steam Frame itself and publishes them to files rather than through OpenXR, so using it would mean
running the client on the headset. It is young and changing; look at it again then.

## Decisions

Settled 2026-11-16:

1. **Assets ship with the client, and a game's look may come from the server.** Models,
   textures and sounds live in this repository and are packaged with the binary. A server may
   offer the look of a game the client does not ship (an install pack's, Bingle's ADR 0147),
   which the client fetches, checks and keeps (*Downloaded looks*, 2026-11-26).
2. **Private games' appearance is loaded from a folder at run time.** The binary is the same for
   everyone; a private build is the public binary plus a folder of appearance files from
   `bingle-private`, found by a configured path. Shared code still names no game. (Built
   2026-11-24: a private game is shown when that folder has its look; *Private games*.) It
   stays beside looks from a server: for the overlay's games, and for making a look before it
   goes into a pack, since a look in the folder is used before one the server offers.
3. **Bingle publishes a schema and an API version** (done in
   [bingle#212](https://github.com/noderunner/bingle/issues/212), Bingle's ADR 0134), so the client
   checks the server it talks to at start-up and says clearly when it is too old or too new, rather
   than failing mid-game. The client's types stay hand-written and tolerant, and are tested against
   the schema of the API version they target.
4. **Platforms: Linux and Windows.** CI builds both; the maintainer runs Windows builds by hand
   from time to time. The Steam Deck and macOS are left out for now but not ruled out.
5. **Development on Linux happens in a container** (`scripts/toolbox-setup.sh`) on the
   maintainer's immutable Fedora desktop: build there, run on the host where the GPU driver is.
   A distrobox since 2026-11-28, when Bazzite's update had removed `toolbox` (the container
   was made again from the old one's contents); a toolbox where only that is installed.
6. **The desktop client first, and Hex first.** One game, Hex, played end to end, and the platform
   around a game (a game browser, accounts, friends, voice chat), before more games or VR. VR waits
   until that works; the desktop client only keeps the few habits above that make it possible.

Settled 2026-11-20:

7. **Voice is WebRTC through `rtc` 0.21 with `rusty-opus`**, on a thread of its own. A spike put
   both `rtc` and `str0m` against Chromium, each sending and receiving Opus with nothing lost.
   `str0m` was set aside: its pure-Rust crypto still enables a certificate generator that pulls in
   aws-lc-rs, which the client keeps out (it needs cmake and nasm on Windows). `rtc` builds on
   *ring*, `rustls` and `rcgen` alone (77 crates more, none of them C but *ring*). Both do no I/O
   of their own, so the client owns the sockets. The voice thread is the one exception to all
   network I/O being on the network thread: a frame must go every 20 ms, and that thread waits on
   blocking calls. It shares nothing with the network thread but channels; the signalling still
   goes through the network thread, as every call to the server does.

Settled 2026-11-20, with the maintainer:

8. **Assets are made by scripts, from CC0 sources.** Blender (pinned to 5.3) runs headless on
   Python scripts in `assets-src/`; textures and light are scanned CC0 material (Poly Haven),
   fetched by URL and SHA-256, never committed as sources; models and procedural textures are
   made by the scripts. Sounds are synthesised by a script of their own
   (`assets-src/sounds/sounds.py`: Python's standard library, then ffmpeg for Ogg Vorbis, which
   Bevy's default audio already reads, so no crate is added), nothing recorded. What they make is
   committed in `assets/` and compiled into the binary (decision 1). Appearance files are TOML. Hex's look: slate and clamshell stones on a wooden
   board of the player's choosing, each side's goal edges colored to match its stones.
9. **Where the table stands is the client's, and each player's.** An environment is chosen on
   this client and kept in its config; the server is not told and the game does not depend on
   it, so two players at one table may be in different places. An environment is data and a
   model made by the pipeline (decision 8), never code, and whatever it is the table top is at
   y = 0 with its middle at the origin. The first is a Japanese garden.
   *Amended 2026-12-12*: a game's look may **suggest** a place (`[environment] suggests`,
   look format 37), where the table stands while that game is watched by a player who has
   **never chosen one** (`environment::Own`: no `environment` in `config.toml`, no
   `--environment`, no click on *Place* yet), and the plain table again when the game is left.
   It never overrides a choice: the first click on *Place*, the suggested place's included,
   makes the place the player's own from then on, and `--environment` wins for its run. The
   server still knows nothing of it; a look suggests, as it suggests a wood.
10. **VR starts now, beside the desktop client, behind a feature.** Decision 6 kept it until the
    desktop client worked; with environments built, the interface, the cameras' effects and
    gestures are better shaped knowing what a headset needs. It is OpenXR through
    `bevy_mod_openxr`, the only maintained way from Bevy to SteamVR, an optional dependency of
    the `vr` feature so that the usual build and CI are as before. Until it is released for
    Bevy 0.20 it is taken by revision from the pull request that ports it
    (awtterpip/bevy_oxr#212); move to the release when there is one.

Settled 2026-11-21, with the maintainer:

11. **Every merge into main is a release, with builds for Windows, Linux and the Steam
    Frame** (changed 2026-11-28, #125: until then a tag pushed by hand cut one, and a merge
    nothing). `.github/workflows/release.yml` gives the merge the next patch of Cargo.toml's
    major and minor (`scripts/release-version.sh`: one more than the newest `v*` tag of those,
    or 0), tags it, builds the three with the `vr` feature and that version
    (`scripts/release-stamp.sh`, for the build alone: nothing is committed back to main, which
    would put open branches in conflict over `Cargo.lock`) and publishes them as a GitHub
    release. Cargo.toml says `MAJOR.MINOR.0-dev`; major and minor are raised there by hand, in
    a pull request. The client shows its version at the foot of the login screen and the
    escape menu (`src/version.rs`), so a player can match it to the version Bingle's logo menu
    offers (from the release's folder and its `release.json`; Bingle offers what its operator
    puts there, and fetches nothing). The version job runs one merge at a time and tags before
    building, so a merge whose builds fail leaves a tag with no release, and the next merge
    goes on from it; a run again of the failed jobs keeps its version. Merges close together
    build side by side, and an older one can be published last: it is then not marked
    GitHub's latest, which stays with the newest version (`scripts/release-latest.sh`,
    2026-12-20, after v0.0.120 and v0.0.121 took it from v0.0.122). Linux
    is built on the oldest supported Ubuntu (glibc 2.35) and ships the OpenXR loader beside
    the binary, found through its runpath (`$ORIGIN/lib`); Windows links the loader in. The
    Frame's build is cross-compiled against Valve's Steam Runtime 4 arm64 SDK sysroot, pinned
    by version and SHA-256, and runs in the Frame's `steamrt4 arm64` runtime. The first is
    0.0.1.
    **The compiled dependencies are cached** for each platform (2026-12-20, #131), so a merge
    compiles the program alone. The key is the compiler, `Cargo.toml`, `Cargo.lock` and the
    scripts that build: when one changes, everything is compiled once more and a new cache
    saved. The program's own files stay out of it. `actions/cache` does it, as in CI, and no
    third party's action. A pull request's run cannot write what a release reads: GitHub keeps
    its caches apart from main's.

Proposed 2026-11-22, for the maintainer to settle (the patience pull request):

12. **A patience's move plays as soon as it is whole.** Every other game previews the move
    that ends the impulse and waits for Enter or a second click; in a patience the click that
    puts the cards on a pile is that second click (the pile showed them there, see-through,
    before it), and a game is hundreds of moves. That holds for a move the server says may
    end the impulse as well as one that must (one that turns no card up may be followed by
    more in the same impulse, ADR 0121): each is sent as it is made. Nothing is taken for the
    player either,
    however few moves there are (`Turn::clicks_only`): a lone move is not made by itself.

Proposed 2026-11-23, for the maintainer to settle (the frame limit's pull request):

13. **The window draws at most 60 frames a second by default.** A board game needs no more,
    and the monitor's pace (vsync) on a laptop panel can be 144 or 240: at 240 a frame every
    4 ms, each the whole table with its effects, kept two and a half cores and the GPU busy for
    nothing. Measured on the maintainer's 2080 Ti, at the 1280×720 window, showcase: uncapped
    ~250 fps, 2.6 cores, 160 W at the GPU; at 60, 0.65 of a core and 71 W, against 59 W idle.
    The effects themselves are cheap (about 1.1 ms of GPU a frame, SSAO the largest at 0.22),
    so they stay. `max_fps` in `config.toml` sets it (0 is the monitor's pace), `--max-fps`
    for a run; a settings screen will show it. In a headset there is no limit of ours: the
    runtime holds each frame for the headset's display, and a wait of our own would only make
    frames miss their turn. What is chosen there is the headset's own display rate
    (`vr_refresh_rate`, `--vr-refresh`: 72, 90, 120…, the nearest of those the session
    offers), asked of the runtime through `XR_FB_display_refresh_rate`, so it is the rate of
    the headset streamed to, never the PC monitor's. A runtime without the extension (SteamVR,
    as far as is known; the Frame's runtime is untried) keeps its own setting, and the log says
    so. On a 144 Hz monitor 60 does not divide the refresh and a camera turning may judder:
    72 or 0 there.

Proposed 2026-11-23, for the maintainer to settle (the fullscreen pull request):

14. **The client starts fullscreen, at the desktop's resolution.** That is borderless
    fullscreen on the monitor the window opens on: nothing is switched, and the resolution is
    the one the monitor is already in, so it needs no detecting before the window exists. A
    resolution chosen in *Settings* is, in fullscreen, an exclusive mode of the monitor's own
    of that size (its highest refresh rate), greyed where the monitor lists no such mode; where
    the platform cannot switch (Wayland), winit falls back to borderless at the desktop's
    resolution. In a window it is the window's size; *Any size* leaves it to the player.
    Resolutions larger than the monitor are not offered. A run limited by `--frames` or
    `--screenshot` stays a 1280×720 window (`--fullscreen` to override), so a script's
    picture is the same everywhere; a headset leaves the window alone.

Proposed 2026-11-25, for the maintainer to settle (the upload memory's pull request):

15. **Uploads wait in system memory, never in a small window into the card's.** On the
    maintainer's 2080 Ti the client drew 10 frames a second on the desktop, at any resolution,
    with 4 ms of the card's work in a frame. wgpu's allocator puts the staging buffers every
    upload goes through in memory that is on the card and mapped for the processor: on a card
    without a resizable BAR, a window of 256 MB (a heap of 246 MB) the whole desktop shares.
    It is taken 64 MB at a time, then 128; the textures loaded at start fill the first block,
    the second takes the window past its budget (196 MB, 50 of them other programs'), and from
    then on a write to it runs at about 18 MB a second: a 256 KB buffer took 28 ms to make,
    against 0.08 ms. A frame uploads a megabyte or so (the lights' clusters, the interface's
    vertices), so it took 100 ms. Three runs in four went that way; under gamescope, and in a
    run whose first block was enough, the same build drew 60. The allocator falls back to
    ordinary memory when the card refuses a block, so the client asks for blocks of 256 MB,
    which that window can never hold (`src/gpu_memory.rs`, wgpu's `MemoryHints::Manual`): the
    same buffer then takes 0.03 ms, and eight runs in eight drew 60 at 3440×1440. A card whose
    whole memory is mapped keeps its uploads there. The cost is 256 MB of system memory taken
    in one piece at the first upload, where wgpu's own choice starts at 64. A headset's device
    is made by the OpenXR plugin with wgpu's defaults: not changed, and to be watched there.
    `--frame-times` logs a frame's time and each drawing pass's, which is how this was found
    (the passes were fast; the time was in Bevy's own systems writing buffers).

Proposed 2026-11-27, for the maintainer to settle (the graphics options' pull request):

16. **A *Graphics* page under *Settings* steps each effect through its values, at once.** One row
    an option, `Name: Value`, each click the next value: ambient occlusion (Off, Low, High),
    anti-aliasing (Off, FXAA, SMAA, TAA, MSAA 4×: FXAA and SMAA are Bevy's, in the build already),
    depth of field, bloom, shadows (Off, Low, Medium, High: the sun's shadow map is 1024, 2048
    or 4096 texels a cascade; its distance is the environment's), contact shadows, and the frame
    limit (30, 60, 120, the monitor's pace; `max_fps`, which had no control). A page of its own,
    since *Settings* already holds the resolutions. No presets, no motion blur (a table that
    mostly stands still gains little from it; it would be a new effect, for an issue of its
    own). The defaults are what has always been drawn (High, TAA, on, on, Medium, on, 60), so a
    player who touches nothing sees no change. SSAO and TAA need MSAA off: choosing MSAA sets
    ambient occlusion to Off, and the row says "not with MSAA" greyed (a config that has both is
    read the same way); the shadows' temporal filtering is TAA's, Bevy's Gaussian filter
    otherwise, and no option of its own. Turning bloom off also takes the camera's high dynamic
    range target away, as `--no-bloom` has always drawn it, and flips `scene::BloomOn`, so the
    highlights' glow and the arcs retune. A headset's cameras (4× MSAA, nothing screen-space)
    are never touched and a headset has no limit of ours, so the *Graphics* item is greyed
    there. A run limited by `--frames` or `--screenshot` uses the defaults, and ignores
    `max_fps`, whatever `config.toml` says; `--no-bloom` still starts without bloom (the page shows it off, but is not kept: another row's change leaves the kept `bloom` as it was, and only a click on the Bloom row writes it), and `--no-dof` without depth of field, the same way (`graphics::HeldOff`). Kept as
    `ambient_occlusion`, `anti_aliasing`, `depth_of_field`, `bloom`, `shadows` and
    `contact_shadows`; a value it does not know is the default, with a warning.

Settled 2026-11-29, with the maintainer (issue #149, the first of three for a client that updates
itself from the server it plays on):

17. **Releases are signed, so a client can tell a build is the project's own.** Once the client
    offers and installs a newer version, any server it is pointed at (a `bingle-3d://` link can
    do that) could hand it a program; a server hash proves a download is whole, not whose it is.
    Each archive is signed with an Ed25519 key whose private half is a secret, `RELEASE_SIGNING_KEY`,
    of an Actions *environment* named `releases` that admits deployments from main only (a
    repository secret can be read by a run of any branch). Only the release workflow's `sign` job
    declares that environment and gets the secret, in the one step that signs. What is signed is
    four lines (a format line, the version, the platform, the archive's SHA-256), written in
    `src/release_signature.rs`, which `tools/release-sign` includes, so the workflow and the
    client cannot disagree; the signature is `<archive>.sig`, base64 and a newline, which a
    server carries to clients without checking it. The client holds a short list of accepted
    public keys (the maintainer's first), so a key can be replaced by a release before the old
    one is taken away. The update (decision 18) checks it. [docs/releases.md](releases.md) says
    how, and what to do if the key is lost or leaked.

Settled 2026-11-30, with the maintainer (issue #150, the third of the three):

18. **The client updates itself from the server it plays on.** Once a run, on the main screen,
    it asks its own server (the one `config.toml` names, never a link's or a `--server`'s for one
    run) what it offers, and asks the player about a newer build only once its signature checks,
    for the client's own platform; a newer version is greater as numbers. It downloads a range at
    a time into its cache, checks the length, hash and signature through the handle it then
    unpacks from, reads the archive strictly with readers of its own over `flate2` (no `tar` or
    `zip` crate), tries the new program with `--version`, and swaps the files in place **file by
    file inside the program's folder**, the program last, since Windows cannot rename a folder
    that holds a running program. The old program is kept one version back as
    `bingle-3d.previous`, the way back from a version that starts but misbehaves. A start tidies
    what a stopped update left. The new program is started with the options that say how the
    client runs and `--updated-from`, which every later version must go on reading.
    `src/update/`; [docs/releases.md](releases.md), *Updating in place*.
19. **Where a board is nobody's side's, a look may seat the player in front of it.** The
    first seat sits on the player's side unless the game's look says `[board] front = "viewer"`;
    then the seat this client plays does (of several, the first; a spectator's, the first seat),
    and the others round the table from it in the order of play, the way the clock goes, while the board stays as it
    is. Not for every game: a board whose orientation is a seat's (a chessboard) would have its
    seats' things on one side and their pieces on the other. Which seat sits at which place is
    `seating.rs`'s alone; whatever lays something for a seat asks it for the seat's place.

Proposed 2026-12-20, for the maintainer to settle (issue #132, and a build after an edit):

20. **A release compiles the program in sixteen units, and each dependency in one.** In one unit,
    as before, a single core compiled the program for most of a release's build while the rest
    stood idle: 554 seconds of the 738 a release took from nothing here, against 143 in sixteen
    (333 from nothing). The program runs slightly more slowly for it: thin LTO optimises across
    the units, but not as thoroughly as within one. A frame of a watched game took 0.3 to 0.6%
    longer and 1 to 2% more processor time (Go 19×19 and chess, at an unlimited rate under
    gamescope on the maintainer's desktop, about 3 ms a frame), and one of the showcase under
    1% (at the 60 frames a second the client draws by default, a frame has 16.7 ms). The
    showcase's start took 3.8 seconds more processor time over its first 600 frames, spread
    over the threads, in about the same time, for a reason not found; a watched game's start
    did not. The Steam Frame, whose processor is far smaller, was not measured. Thin LTO
    stays, and so do the dependencies' single units, whose compiling a merge no longer
    repeats (decision 11). The assets compiled in are a static, so the program holds them once
    and not once in each unit that reads them: it is 156 MB, against 152 in one unit, where
    sixteen copies of a constant made it 283. `Cargo.toml` sets the units for the whole
    profile and one for every dependency, and not the other way round: a profile of the
    program's own package loses the `strip` that `scripts/release-build.sh` sets, and the
    program kept its symbols.

21. **A debug build has no LTO, and line tables alone of debug info.** Cargo's default for a profile
    that optimises, as `dev` does the program (`opt-level = 1`), is thin LTO across the program's
    own units, and after an edit that took two thirds of the build. An edit moves the lines below
    it, so every unit that inlines from the file edited changes, and each was optimised again.
    Without it, and with line tables in place of full debug info, `cargo build` after a one-line
    edit takes 14 seconds where it took 41 to 65 (in `crowd.rs`), 35 where it took 65 (in
    `board.rs`, whose 20,000 lines are the largest unit), and `cargo test` 23 where it took 79 (on
    the maintainer's desktop, in the container). With no LTO a build from nothing took 275 seconds
    where it took 452. A frame of a debug build takes about a seventh longer (4.3 ms against 3.8 in
    a watched game of Go), and a release is as it was. A backtrace still has its files and lines; a
    debugger shows no variables.

22. **What is written on a map is drawn finer than the map.** A picture board's layers (names,
    marks) were pictures as large as the map, so letters were soft at the closest look, and a map
    four times as fine would be four times as large. A layer may name a `sheet` instead and the
    `patches` that go from it onto the map (format 64, `areas.rs`): one mesh of quads, so it costs
    what one picture did, and only what is drawn is stored.

23. **A piece may awaken in a blizzard** (`blizzard`, format 65, `blizzard.rs`), as one may out of
    a sea: both are `sea::Rising`, which tells the time, the sound, the light and the camera, and
    each has its own module for what is drawn. Snow hides the piece, eyes burn where the piece's
    will be, it laughs, and the snow is torn open round it. Nothing in it flashes (tested), and
    whoever keeps the pieces still sees a portal instead.

24. **What a look puts in the room is the room's, not the board's** (`inlay`, `sitter`, format 66,
    `sitters.rs`). They are pieces of the look, but marked `OfRoom`: the systems that dress the
    board's pieces in their parts pass them by, and they go when the room does. Paint
    goes on a living thing by its reflections too (`reflects`): a wet skin under candles gives
    back mostly the candles' orange, whatever color it is itself.

25. **What grows in a place is bound to joints by the client** (`limbs.rs`). The place's file has
    it at rest with no skeleton: each vertex says how far along its limb it is, and the joints
    are found from that as the room is furnished. A vertex shader of our own would have had to
    move it alike in the depth prepass, the shadows and the motion vectors; a skinned mesh is
    moved alike in all of them by Bevy, one mesh serves every seat, and what the joints do is
    plain Rust with tests. A strand of slime is held at each end by where it clings, so it is
    drawn out with nothing more said.

26. **A piece may awaken out of the ice** (`icebound`, format 69, `icebound.rs`), the third of
    `sea::Rising`'s elements. The ice is solid and not a sheet: the area's outline is cut into
    blocks round a spiral of points, small over the piece and larger further off, each a mesh of
    its own moved by a rule with no systems in it (`Block::placed`), so that it can crack, be
    thrown and sink, and be tested for all of that. They are painted by where they lay in the ice
    as it grew, so the paint goes on from block to block and stays with one that is thrown. The
    light in the cracks comes up a step with each and dies away once: nothing flashes (tested).

27. **A piece may awaken out of the dark** (`umbra`, format 74, `umbra.rs`), the fourth of
    `sea::Rising`'s elements. The dark round the board is a far wall and eight shells of smoke
    inside it, each drawn only from within: one box of dark, tried first, hid the room and left
    whatever stands on the board as clear as before, and the piece did not stand out. The arms are
    one mesh of tubes that its vertex shader bends, so a hundred cost one draw; they write depth, or
    an arm behind showed through one before it. The great eye is placed from where the camera is, so
    it is behind the piece for whoever looks. It opens in half a second, once, and only wavers after:
    nothing flashes (tested). At 2560 × 1440 the scene kept to the 60 frames a second it was held to,
    on the maintainer's desktop. **Changed** (36): nothing is round the board now, and the great eye is over
    the piece and not behind it.

28. **An area may burn away** (`[board.areas.pit]`, format 75, `pit.rs`). The pit is a sheet over
    the area and a shader that follows the line of sight down through it, not a hole cut in the
    board and a model under it: the board is one picture with a table under it, an area's outline
    is any polygon, and what is under the table would have had to be hidden from every side. The
    walls are found in 26 steps by how far a point lies from the outline, which the ice's picture
    of that already says, so a pit costs its own pixels and nothing where there is none; each eye
    of a headset looks into it from its own place. At 1920 × 1080 with three pits and a board of
    pieces the client kept to 60 frames a second in a debug build, on the maintainer's desktop.
    Its light opens with it and dies down once: nothing flashes (tested).

29. **A piece may awaken out of a mire** (`mire`, format 76, `mire.rs`), the fifth of `sea::Rising`'s
    elements, and the first with models of its own in it: what stands round the piece plays a clip
    rather than being bent by a shader, since each is to be a tree and then something alive, seen
    close. The water is one sheet raised in its vertex shader, the moon, the trees and what burns in
    their eyes worked out on it from where they are and not from a second view of the scene, so it
    costs no more than it covers. The models are read as soon as the look is known and drawn from the
    scene's start, far too small to see: one first drawn as it was to appear was black for a moment.
    What stands round it keeps clear of the pieces already on the board, and is never between the
    piece and whoever looks.
30. **A piece may awaken in a masque or out of an abyss** (`masque` and `abyss`, format 77, `masque.rs`
    and `abyss.rs`), the sixth and seventh of `sea::Rising`'s elements, under one format since they came
    together. What stands in a scene beside the piece is `cast.rs`'s now, for these and the mire. A stage
    has a front, and so has what must stay clear of whoever looks: such a scene is turned once, as it
    begins, to where the camera will be, and stays so if the player then moves it. The hole is not
    modelled and nothing is cut out of the board: a flat sheet over it, whose shader finds along the line
    of sight how deep the well is there, so the pieces on the board stand where they stood, as over glass.
    **Changed** (36): the stage is made to fit its area, and neither scene takes more than that.

31. **A controller is a device like the mouse, not another way to play** (`gamepad.rs`,
    2026-12-23). Its buttons become what the mouse and the keys send, so every click, drag and card
    of words works with one from the day it is made, and no panel has a second way through it to be
    kept up. At first the left stick moved the pointer too, and the directional pad only made it
    jump. **Changed the day after**: nobody wants to steer a hand with a stick, and one that jumps
    is a hand all the same. Now the pad chooses: the thing chosen is a thing (a button, a place on
    the table), marked with a ring, and stays chosen while its list scrolls, its panel is built anew
    or the camera goes; the pointer is kept on it, unseen, and the left stick is the table's. The
    interface's things are found by its buttons; the table's are said by the module they are of
    (`cursor::Locate`), beside where it says what the pointer feels there. The player has the
    controller or the mouse and keys, whichever was used last: with the one there is no hand on the
    screen, with the other no ring. On a map the ring was a small circle somewhere in a large area,
    lost on a bright picture: an area has its whole border marked instead (`gamepad/border.rs`,
    2026-12-24), by dashes of light that run round it on a dark seat, since a still band is what
    a click's light and the last move already are. The presses are counted from what the controller says, not from
    how a button is found once a frame, and one controller is listened to at a time: Steam shows
    its own beside the one in the player's hands, and of the two together a quick press was one
    held, or none. The buttons are the player's to give out (`bindings.rs`); the sticks and the pad
    are not, but may change sides. The reading itself (`driver.rs`) is ours, on the gilrs Bevy
    builds: Bevy's own plugin panics over a controller it has not met, and passes on gilrs's
    panics over one that has just gone. **Its gilrs-core is a copy of ours with one change**
    (`vendor/gilrs-core`, 2026-12-24): on Windows the published one passed over what Steam changed
    without a new time. Of 32 presses recorded from a Steam Controller the client saw 21, and four
    buttons stayed down after they were let go of, the pad among them, which then went on by itself.
    The copy goes once a published version has it put right.

32. **The free camera is a camera laid over the table's** (`free_camera.rs`, 2026-12-23), not
    another state of it: the table's goes on as it would, unseen, and the flight writes the
    camera's transform after it. So nothing that aims or frames the board had to learn of it, and
    going back is only stopping. It flies through what stands in a place but not out of it: the
    place's file says how far (`[camera] roam`).

33. **A piece that breaks up through the ground is the board's own ground broken** (`breach`, format 82,
    `breach.rs`, 2026-12-23), not a hole painted over it: the picture there is cut into plates that lie
    where it lies until they move, so the scene begins with nothing to be seen, and what is thrown up is
    the place's own. It is one of `sea::Rising`'s elements for the clock, the sounds and the camera those
    have. The table's own change is what destroys: the stage in which it is gone is shown at the moment
    the piece bursts out, so nothing had to be hidden or kept that the position does not have.

34. **What dice were for is one word of the view's, `passes`** (2026-12-24), not worked out from what the
    position became: a throw may do what it was for and change nothing, and a client that guessed would
    have to know the game's rule. It is the same for who was sent (`dazed`): the move says whose piece went
    and by whom it was played, but not that its owner had no say.

35. **A map's relief is blocks cut out of its picture** (`[board.areas.relief]`, format 86, `relief.rs`,
    2026-12-24), not a height map over it or a model of the map. The outlines a click is found by are
    already there, and are exact, so what is seen is what is clicked; the picture stays one file, painted
    flat; and each area keeps a flat top, on which pieces stand as on any board. What it costs is that
    whatever puts something on the board asks how high the ground is there (`Kit::top`).

36. **A scene is a thing on the table, not a view of one** (`plot.rs`, `air.rs`, 2026-12-24). The first
    scenes were staged for the camera the client brings to them, with walls and pictures behind the piece.
    A player in a headset is not brought anywhere, and one at a screen may have zoomed out. So each is made
    to be looked at from anywhere: on the board it is held to its area, and behind the piece there is air.
    The air is slices and not marched, since a headset's eyes have no picture of the depth to stop a march
    by, and the depth buffer hides a slice by what stands before it, for each eye. A figure was made small
    for its stage rather than the stage left to stand over the areas beside it, and grows when it is alone.
    With no scene over the whole board, a map in relief need not sink for one any more.

37. **The space under a map is a window, not a room** (`space.rs`, 2026-12-24): one sheet at the picture's
    height whose shader follows each line of sight on into the dark. Models of worlds under the board would
    want a hole through the table and light of their own, and be drawn twice in a headset for what is seen
    through a few gaps. It is laid over the picture rather than in place of it, as the blocks and a breach
    are cut out of that. The worlds are the look's to say, by where they lie on the board, as only the look
    knows where its gaps are.

38. **The pointer is one arrowhead, whatever it is over** (`cursor.rs`, 2026-12-24, the maintainer's
    design). It was a small glove that opened, pointed or reached by what a click would do, and an I-beam
    over a field: a pointer that kept changing drew the eye from the table. What it told is told where it
    is: a button lights under the pointer, and the legal moves can be lit (L).
    Every game has the same one, and a look cannot give another. It is a picture made by
    the pipeline from a model (`assets-src/sculta/pointer.sculta`), not a model drawn at each frame: it
    never moves but as a whole, and the glove had a camera, a light and 36 meshes of its own.

39. **A map is zoomed by scaling the board's root, in the hollow it lies in** (`map_zoom.rs`, 2026-12-24),
    not by the camera, nor by a second picture of the map laid over the first. The player's eye stays where
    it is, which a headset's must; the slab, the emblems and what lies round them keep their size; and
    whatever lays a piece, a light or a die on the map goes on working in the map's own metres, since what
    hangs from the root comes along. What lies past the hollow's edge is cut off in the meshes themselves
    (`map_zoom/cut.rs`), on the processor and only as the view changes, so that no shader had to learn of
    an edge, of the client's own or of Bevy's, in any pass, and a click finds only what is seen. A piece
    is a model and hollow, so it is not cut: it is drawn smaller as it comes to the edge, and is gone past
    it. Only a map whose every position has an area zooms: one with places on the wood beside it, or pieces
    carried to it from there, has one size. A scene in which a piece awakens has the whole map while it
    lasts, as it is made in the table's own metres.

40. **A double-click on an area of a map looks closer at it** (`area_view.rs`, 2026-12-24): the camera comes
    to it, from the angle the player looks from and as near as shows all of it between the panels; with Ctrl
    the map is zoomed into it and the camera stays. The same again goes back, to the framed board or the
    whole map. The first click is not held back to see whether a second comes, which would make every click
    on a map late: it is made at once, and the second takes back what it chose. Only on a map, where a
    second click on the same place in 0.4 s is seldom a move; on a board of cells it puts a piece down
    again.
    **In a headset a grip tapped twice does it** (`grip_taps.rs`, 2026-12-25), and zooms the map: the player's
    head is their own, and is not carried anywhere. The area fills the map's whole window, as no camera says
    what of the table they see. A grip has a tap to spare on every controller but where the left one shows the
    HUD, which then waits a third of a second for the second tap; one held longer than a tap does not.

41. **A zoomed map grows along the table and no higher, and its names and signs do not grow**
    (`map_zoom.rs`, 2026-12-24). Zoomed five times, the highest areas stood far over the slab they lie in,
    and the names covered what they name. So an area is as high on the table at any zoom as on the whole
    map, which the slab's lip was made for, and so is what is painted on it thick; the pieces, which are
    models, grow every way alike, from the top of the area they stand on. The root is still scaled alike
    every way (decision 39): what lies on the map is made thinner by as much, just before it is drawn, so
    nothing that lays a thing on the map had to learn of it. Names, signs, and the width of an area's lip
    and cliff are made anew for each size (`Shaped`), about their own middles.
    **A map that goes on past its window says so**: it runs out into a dark mist banked against the stone,
    on those sides alone where there is more of it, and never when it is whole. A tube in the air between
    two areas was cut as with a knife there; it fades out before it comes to the edge.
    **With a controller the map is had as with Ctrl, by a button held**: the one for the panel before,
    which is under the left hand and does nothing by being held. With it the same stick and triggers that
    move the camera move the map, so there is nothing new to learn but the one button. A button of its own
    was not to be had without taking one of the twelve from what it does, and a mode to go in and out of
    would leave a player wondering which they are in. Pressed and let go of, it goes to the panel before as
    it did, on the way up instead of down, and only over a map that zooms.

42. **What awakens has a stage set for it** (`awakening.rs`, 2026-12-24; *Game Options*' *Atmospheric
    Awakening*, on when nothing is kept): the room's lights go down and take the color of the seat whose
    piece it is, the camera comes to the board as it is framed, the map is zoomed into the area as with Ctrl
    and a double-click, the scene plays, and then lights, map and camera are as the player had them. It
    begins 1.3 s later for that, so nothing of it is missed on the way.
    **The camera is taken there whether it follows the others or not, and for the player's own move too**:
    the option is what asks for it, and it is given back to where it was. In a headset it stays, as the
    head is the camera there, and the lights and the map alone are staged.
    **A scene is built at the size it is seen at**, and not scaled with the map: its lamps, its fog and its
    shaders are all in the table's metres, and a light's reach or the depth of a fog does not grow with a
    parent's scale. So its reach, its height and its area are multiplied as it is made, and it is laid on the
    map made smaller by as much. Without a stage it has the whole map, as before.
    **What awakens is told from what is only summoned by the action**, with no new word in a look: a piece
    with a scene of its own, or one that comes by an action by which another piece with a scene does. So one
    that rises out of a portal by the same action has the stage too, and the many small ones that come by
    another have none, which would stop the game at every turn. Another move played ends it at once.

43. **What awakens has its area to itself** (`clearing.rs`, 2026-12-24). A piece awakened at its place in the
    crowd, often at the area's edge and with others standing in its scene. Now all else in the area, pieces
    and buildings and marks, goes down through a portal in the 1.3 s before the scene, the piece awakens in
    the middle, and once the scene is over it goes to its own place and the rest comes up through a portal
    round where they stand, in 1.35 s more. It is so with *Atmospheric Awakening* off as well, whose scene
    then begins 1.3 s later than it did; not with still pieces, which have no scene.
    **The middle is where there is room**: of the places with about the most room to the area's edge, the
    nearest to the middle of it all, so that in an area that turns a corner it is still in it, and never on
    a wormhole's mouth.
    **They go down as one, as deep as the tallest**, rather than each by its own height, and are not drawn
    once they are under, since a scene may open the ground.
    **They are only drawn elsewhere.** Where they rest was not touched: the hand, the crowd and another
    move all go on writing there, and each would have had to know that a piece was away.
    The next move waits for all of it, so the longest a move may hold the next is 13.5 s, from 10.
44. **The row of an icon's choices says what is left to call up, and a choice of the order of play says
    the order** (`action_panel.rs`, 2026-12-25). Which piece to call depends on how many are out and
    how many are left, which only the seat's card said, a click away. Each piece in the row now has
    the card's own pips over its foot (lit for those out, red for those lost, dim for those left), so
    the two never disagree. Not on the tiles of the bar itself, whose pieces are one of a kind or
    the ones a player has most of, and where the pips would be a second row of marks under every
    turn. A choice of the order of play, once the wheels are put aside, has no picture of who follows whom:
    its card shows the seats' emblems left to right in the order the view gives it, first to last, in
    place of words that say which way round, since which way that is depends on where one sits.
    No new format: both read what a look and its codex say already.
45. **A map may have another layout, which the player may lay in its place** (`other_layout.rs`,
    2026-12-25). A map that goes round prints the areas at its edges twice, whole at the one and cut in two at
    the other, and one had to know the two for one. A look may now lay the same areas otherwise
    (`[board.other]`, look format 89), each once and as large as there is room for, and *Game Options* has a
    row for it by the name the look gives it, off until asked for and kept by that name, so it holds for every
    game with a layout of that name.
    **It is a whole second `[board.areas]`**, its picture, layers, heights and wormholes with it, and not a
    list of what differs: an area that is wider has its name, its marks and its standing place elsewhere, so
    little would be left to share. **The same areas, by the same ids**: a look whose other layout lacks one is
    refused, as pieces there would have nowhere to stand.
    **It is the look that is told, not each that reads it**: `BoardLook::areas` gives the one that is laid, so
    battles, sounds, the hand and the camera follow without knowing of it. The board is built again when it is
    changed, in the middle of a game too, and a kept picture of the game is another's.
    **What joins the two sides is a wormhole over all the map**, so a look may say how high they rise
    (`highest`): over the pieces beside it, which is enough between neighbors, it would go through whatever
    stands in the middle.
46. **A table is made larger in a headset by drawing the player's room smaller** (`table_size.rs`, 2026-12-26).
    A player may draw the table out by any of its corners, with either hand, up to as much as the place
    holds with the seats round it. Scaling the board itself would have reached everything that lies on one: its pieces' heights,
    the lamps, fog and shaders of a scene, which are in the table's metres (decision 42), the hand's reach and
    the zoomed map, whose root has a scale of its own (decision 39). The board stays as it is, and the
    headset's tracking space is scaled instead, with the place and its seats, which was drawn smaller about a
    large board already. To the player that is the same.
    **The seats are moved, not scaled**: they are as large to the player at every size, as is what they hold,
    their slate, their hands and the panels before them.
    **The action buttons are the player's too, though they lie on the slab** (asked for by the maintainer,
    2026-12-26): grown with it, a row of them went out of reach at both ends. The row is laid as on a table of
    its own size and drawn on the board as much smaller as the player's room is, about
    the middle of the edge and as far in from it as ever, and so is the slate over it, or the one a choice of
    wheels is made on. What the seats have on the margin grows with the table, as all else on the board.
    **The largest is worked out, not chosen**: the size at which a seat would first leave the floor or stand
    in a candlestick, for the board and the seats of the game, and 2.5 at the most.
    **A game's piece in the floor is built into it**, so that a seat may stand on it or beside it: it had
    lain on the floor as a step, whose edge the seats would have been drawn through. The room is raised to
    it and not the piece let down, since the seats and the pedestal stand at the height the table is at.
    **In a headset the room is as large as life, however many sit at the table** (2026-12-27, asked for by the
    maintainer; not yet tried in one). Seats that would have stood through each other round a board had been
    given room by drawing all of the place smaller, seats and sitters with it: by half with seven or eight
    players. In the window nobody can tell, and it is still so there. In a headset the player keeps their own size,
    and sat among figures of half of it as a giant. There the seats now keep theirs, and are drawn up round the
    table's corners along a rounded line until none touches the next, and only as far out as that needs: seven stand
    as near the table as two do, and eight 6 centimetres further off.
47. **A headset starts in a plain room, and goes to the table once that can be seen whole** (`front_room.rs`,
    `browser/large.rs`, 2026-12-26). The window had had no place behind its menus since 2026-12-21
    (`front.rs`), but a headset still built one: black until about five seconds after the start in the
    simulated headset, then a table with nothing on it and the main screen small across it. The room is one
    mesh of flat paint with no light, texture or file, and is there with the first picture.
    **The place waits for a game, however calm the main screen is**: building it would hold up the frames a
    head moves by.
    **The table is looked at by another camera while it is set**, since the eyes, which see the room alone,
    would have nothing of it loaded or compiled. A pipeline is made for a kind of view, so that camera has to
    be an eye in all that says which: the format of its picture, its samples, its light, its first pass for
    the depth, and that its projection is not Bevy's own. With a plain projection every pipeline was made
    again as the eyes came to the table, half a second of black. Now they come to it finished, 2.2 seconds
    after a board of chess is laid, and in 12 at the most.
    **The main screen is another there, by the same actions**: large cards on pages in place of a small list
    that scrolls, since a beam from an arm's length shakes and a stick that scrolls has to be known of. What
    is long and seldom used, the new game's form and the test rooms, is the window's written larger, with what
    makes the game over it. The global chat has never been in a headset, so its tab is not there either.

48. **A stage's area is in the middle, and past the map is the void** (`map_zoom/view.rs`, `veil.rs`,
    2026-12-26; on decision 42). A map zoomed by its player always covers its window, so an area at the map's
    edge stood at the window's, as much as 400 mm off the middle, and could be drawn no larger than it had
    room for there. What awakens is now looked at in the middle wherever its area lies, as large as the area
    lets it be; of one much longer than it is wide, the part about the piece.
    **What the window then shows past the map is fogged**: the mist's own shader over the bare stone, dark at
    the bottom, streaming, banked against the map's edge and reaching over it raggedly, so the straight cut of
    the picture is not seen. It is there only while the map ends within its window, which the player's own zoom
    never brings about: that keeps to the map as before.
    **A scene keeps to the window too**: a long area drawn so large goes on past it, and its sea ran out over
    the slab's stone and the seats.

49. **An area may be a globe that hangs over the board** (`globe.rs`, 2026-12-26). An area that is no place of
    the map's own was a disc printed beside it. A look may now have it as a ball in the air
    (`[board.areas.globe]`, look format 95), with its pieces standing all round it, which the player turns by
    dragging it. It is asked for in *Game Options* by the name the look gives it, off until then, as another
    layout is (decision 45).
    **To all that lays, carries and lights pieces the area is flat**: a round place in the air at the ball's
    highest point, as wide as the ball is from its top to its foot along the ground. Only as it is drawn is
    what is there wrapped round the ball. So the crowd's own rule spreads the pieces, a selection or a drag
    ends on it as anywhere, and nothing that asks where a position is had to learn of a ball.
    **A place in the world and one on the board were already two things** (decision 39), and the one that takes
    the one to the other (`MapZoom`) knows the ball as well.
    **A drag of less than a few degrees is a click on the area**, so the hand that turns it is the hand that
    plays there.
    **The ball and what is on it cast no shadow on the board.** The lamp is right above, and the shadows lay on
    the map as black blots that looked like something played there.
    **The board is framed with it**, looking a little beyond the board's middle, so that it is only as much
    farther off as it must be. A move between the two is seen from there. For what awakens on it the camera
    goes to the ball, since the map cannot be drawn larger to bring it nearer.
    **It hangs low, and may be had in a headset's hand** (2026-12-28, look format 106): a look may hang the ball as
    little as 0.08 m clear of the board, where its middle was at least 0.4 m over it. So the flat place no longer goes by the ball: it is
    always 0.52 m over the board's top, higher than any figure, and what is drawn is taken from there to wherever
    the ball is, however it is turned and as large as it is. What is nearer to the board than to the ball is the
    board's. In the window it only turns, but a press just beside it takes hold of it as well.
    **In a headset it is a thing to take hold of** (`globe/in_hand.rs`), as a seat's slab is, from beside it or from
    afar; with two hands it is made larger, one to three times. Unlike a slab it stays where it is let go of, since
    where it hangs is where one plays: that is kept in `config.toml`. It is a player's own, so nobody else sees it
    moved, and what is to be watched on it, a scene or dice, has it upright and as large as it was made.

50. **No more than six threads run the systems** (`assets::threads`, 2026-12-26). There was one for every core
    left over: 16 on a Core Ultra 9 275HX, which has 8 fast cores and 16 slow ones. Once a second or oftener a
    frame took 40 ms among frames of 10, in the window as in a headset.
    **They were Bevy's transform workers.** Every thread that runs the systems takes part in working out where
    everything stands (`propagate_parent_transforms`), and one with nothing to do asks for work over and over
    without resting. Now and then they filled all 8 fast cores for some 35 ms, while threads that were ready to
    run, some of them the client's own, waited behind them and most of the slow cores had nothing to do.
    **Fewer threads cost nothing**: in the window, over 13 seconds with a board of pieces, as many runs as are given:

    | threads | frames over 25 ms | the game's part of a frame, median | the slowest hundredth of them |
    |---|---|---|---|
    | 16 | 14, 21, 21 | 3.8 ms | 38 ms |
    | 8 | 5, 1 | | |
    | **6** | 2, 1, 1, 0 | 3.4 | 5 |
    | 4 | 0, 2 | 3.5 | 6 |

    In a Steam Frame, streamed to from the same machine with the trades of #375, pictures that came more than
    45 ms after the last went from 12 and 15 in 13 seconds to 2 and 2, and those left came with stalls in SteamVR's
    own video encoder. What is left in the window is mostly the wait for its next picture.
    **To find such a thing, record it with Windows' own `wpr`** (`-start CPU.light`) and look at which threads
    were ready and not running, not at the client's own times: those only say that everything was slow at once.

51. **A game is opened behind a picture, and is seen when all of it is there** (`loading.rs`, `stock.rs`,
    2026-12-27). A game of many figures was black for four seconds, then a bare board, then figures
    without their textures that came one by one until the thirteenth second, with the first question already
    asked over it; and what first showed in the middle of a game was not there for its first frames.
    **The game is held until its files are read, and its table laid after that**, as it was already held for a
    look that is downloaded: nothing that builds a board has to know of it. All the look names is read, and not
    only what is on the table at first, and stays until another game's look is opened.
    **Each file is read once.** Bevy 0.20 reads a model again for every part of it that is asked for before it is
    here, a dozen times for a figure with clips; so it is read as a whole first.
    **So are the models of the pictures on the games' cards** (2026-12-29, issue 391): a picture lays the whole
    board of its game, and was let go of before the next was laid, so that the games of one look had its models
    read again for each. What the pictures are drawn with is kept until the last of them is drawn, and a game
    opened meanwhile takes it from there; and a card, the generic stone and the clock beside a board, which any
    game may be drawn with, are kept for the whole run. How many times a model was read is counted
    (`assets::ModelReads`), so a test can say that it was once.
    **What comes later is rehearsed**: a shader is compiled the first time something is drawn with it, so one of
    everything a look may show is drawn once behind the picture. Each part of the client lays out its own, since
    only it knows of what; a line in the log names what was missed. What a table keeps hidden at first, and what
    the camera does not look at yet, is drawn there too.
    **The warm board is gone** (`warm_boards`, which kept one of every look's pieces and boards in the scene
    between games): it read every look there is as a player came back to the list, and the next game waited for
    all of it, five seconds for one that was here already. A game's own rehearsal does what it was for.
    **It never waits for ever**: a file that cannot be read is done with, a table that never comes to rest is
    seen after twelve seconds in which nothing went on, and an error takes the picture away at once.
    **The picture is of no game**, for any is opened behind it.

52. **A turn has one banner, which stays until the turn is over** (`banners.rs`, 2026-12-29; the maintainer's
    choice). It went away once it had been read, and every move shown hid it for a moment, so that nothing
    opened over a battle not yet known of. Where the other seats are offered reactions and bots decline them at
    once, each of those was such a move: the banner went and unrolled again several times a second. So a move
    just shown keeps back what would open, and leaves alone what is open; and the banner of the seat whose turn
    it is goes when the server says that the turn is another's, or when there is another banner to show.
    **It still makes way for the player**: asked something in another seat's turn, they have it out of the
    way once it has been read, since it stands over what they choose from.
    **What a player is to do is said in the fewest words**: "Select a piece to move." and "Select
    destination.", with a mouse, a controller or a hand alike, in place of saying how each does it.
    **The history's page is as tall as the window lets it be**, where the seats' and the chat's keep the
    board's size: it is a list to look through, and nothing under it is waited for.
    **A sound that says what was just done has to be heard over the place's music on a small speaker.** A
    look's sounds for a piece that moves and for a battle that begins were there and were played, and nobody
    heard them: they peaked at -13 and -17 dBFS, nearly all of it under 200 Hz, with music at -20 all the
    while. So such a sound is made to peak near -5 with most of it between 300 Hz and 3 kHz; and a piece that
    moves is heard as it sets out, all the way over, not as it lands.

53. **Webs, wind and words between a map's areas** (look format 107, 2026-12-29; asked for by the maintainer).
    **An area hung with webs** (`[board.areas.webs]`, `webs.rs`): what a seat did to an area for good was said by
    a badge of the view's that nothing drew. Webs are spun over a part of the area only, about half of it, by its
    edges: what stands there, its name and its marks go on being read, and it is still told from any other by its
    own paint. They are not a piece: nothing takes them, and a piece would have had to share the area's room.
    **The ground between the areas may be a surface as well as a window** (`[board.areas] under`): the sheet laid
    there for outer space (format 88) takes any material, so a map's areas may stand on a plain. What moves on it
    is a material's `wind` (`wind.rs`): a gust now and then in one place or another, and most of the ground still,
    since something that moves all the time beside what a player looks at is a distraction.
    **What a map says beside its areas is a layer that lies `between` them**: the sheet covers the picture and its
    layers, so such a layer lies over it. It is hidden and shown by its label like any other.
    **A doorway needed nothing new**: a model that is no piece (format 91) with a rift in it (format 97), seen
    from before and behind.

54. **A menu of one is no menu, and what is not chosen is not shown** (look format 108, 2026-12-31; asked for by
    the maintainer).
    **Several pieces an action may bring take one place on the action panel** (an icon's `folds`): each of them
    stood there itself, and with four of them the panel was half portraits. Of one there is nothing to choose, so
    it stands there as before, however many prices it may be had at.
    **What a menu puts on the board is chosen there first, whichever way the look names it** (`Turn::in_a_menu`):
    a menu that names its `actions` and no `choices` was not asked, so the one thing that could go to an area was
    seen there under the pointer before the menu was opened, and after it was shut.
    **A piece another takes the place of is gone** (`take_previewed`): an area with one fewer and one more has as
    many as it had, which was taken for no change. What comes in its place is seen once the move is played, unless
    the selection names it.
    **What a selection made puts down is told by that selection alone** (`Turn::shown_placed`): one that names no
    piece was drawn as the piece of whatever could be chosen next there.
55. **A piece goes under with others and comes up with them** (look format 109, 2026-12-31; asked for by the
    maintainer). Pieces that left an area together, to come back elsewhere together, were carried to a seat's pool and
    back one by one like any others. A piece's `depths` names the actions that take it down (`sinks`), those that send
    others after it in the same move (`with`) and those that bring all of them back (`surges`), with the water's paint,
    the light in it and seven sounds, and its `clips` may have a moment for each (`sinks`, `surges`). **Going under**
    takes 6 s for the piece alone and up to 9 s with a full area: the water turns and takes the others one by one, the
    piece last, and the pool fills as each goes. **Coming up** takes 5 s and the piece is out within 2 s: a shadow
    passes, it breaks out of a column of water, and the others are thrown out round it. What was turned down: a
    scene for each that goes (a full area would take a minute); waiting for the move's last selection before any of it
    begins (a player who chooses one at a time would see nothing for as long as they think); and clearing the area as
    an awakening does, since who stays there is what the move decided. It works on land as on water, for the area is
    flooded and drained; it is told apart from an awakening by being the move's and no piece's first coming; and its
    stage is set or not by the same option.
56. **A piece is raised out of a burning shaft** (look format 110, 2026-12-31; asked for by the maintainer). A piece's
    `hellmouth` is another scene it awakens in, of 13 s: the light fails, five fires catch round the area and a star of
    five points is drawn between them, one toward whoever looks; the ground it has cut is stone and gives way, the
    points first and then the middle, down a shaft with a fire far below; the middle comes up with the piece on it, dark
    against that; it locks, a torch is lit on the piece where the look says (`torch`), a ring of fire runs out over the
    ground once, and its shadow stands in the smoke behind it; and the stones come up into their places. The look gives
    the paint of the fire and of the depth, and five sounds. **The ground opens to a real depth though the board is
    whole**: what is under it is drawn where it is and told to the depth buffer as just over the board. An abyss does
    that by marching rays in one sheet, which has no room for stones that turn or for the piece itself. What was turned
    down: cutting a hole in the board's own mesh (every kind of board would need it, its picture's layers too); and the
    piece seen only once it is over the edge (that it stands in the fire as it comes is what the scene is for).
57. **One place says what a selection puts down, and a name that is no piece puts down nothing** (2027-01-01, #440).
    A selection's `piece` may be the name of a card or an ability used on a position, and the API does not say which.
    The check of it stood in one of the places that showed a piece and not in the others, so an ability that was all
    there was to click had the client's stone under the pointer, and out of its button for a headset's hand. Now
    `kinds.rs` says it for all of them (`Kinds::put_down`): the kind it names if the client can draw that; else the
    kind the look has its choice stand for (`ActionIcon::pieces`), which the unchecked name had hidden; else nothing.
    **The stone is for a game whose look has no models**: every kind of such a game is one, as before. Where a look has
    models, a name without one is logged once a run as a warning, with the game. **A piece that is on the board is
    drawn all the same**, as the stone, with that warning: it is there, and not to see it is worse than to see it as
    something plain. What was turned down: each look listing the names that are no pieces (one forgotten is a stone
    again). Since then the API says it (59).
58. **A file of every frame, for finding the slow ones** (2027-01-01, #392). `--telemetry FILE` writes what each frame
    took, had and spent in each pass, and ends with a summary that names the worst frames and what took longer in
    them than usual. **JSON, an object a line, and not CSV**: the passes differ from run to run and with the settings,
    and a new field breaks no reader. **An option, and not a row in *Settings***: it is for whoever looks for what is
    slow, and a player who is asked for a file can be told the option; a row can come if one is often asked for.
    **The frame's number travels with its times**: what the graphics card says comes back frames later, and Bevy
    does not say of which frame it is, so the number is recorded among the measurements themselves. What was turned
    down: counting how many frames late they come, which changes from one to the next. **The game's own work is
    timed too**, which the issue did not ask for: a frame that is slow with every pass as quick as ever would
    otherwise say nothing of why. Frames under a loading screen are written and left out of the summary, whose
    worst would all be theirs.
59. **What arrives by a selection is the server's to say** (2027-01-01; API 1.56, Bingle's ADR 0189). A selection's
    `puts` lists the pieces that stand on a position after it and did not before, each with its color, so a card that
    brings a creature shows that creature under the pointer and one that brings nothing shows nothing, with no word
    of either in a look. `Kinds::put_down` goes by it for a selection that moves nothing, and the piece is drawn in
    **the color the server says**: what a player brings may be another's, or nobody's. **Of one that moves a piece,
    that piece is still shown as it is where it starts**: what it turns into there is seen once the move is played,
    as before. Of several that arrive at one place, one is shown: the one the selection names, else the first. From an
    older server, which says nothing, all is as 57 has it, so `API_VERSION` stays. The test of what random games put
    down takes `puts` too, and the list of names that show nothing is only for what is not said.
60. **The games' pictures are files made ahead of time** (2027-01-01, #432; the maintainer's). It turns round #68
    (drawn by the client as it runs) and #198 (kept between starts): a first start loaded every game's board and
    pieces to fill the main screen, for about 10 s with many looks, and did so again for another server, wood or
    driver. The client still draws them, with the code that lays a table, but for a script: `--card-pictures DIR`
    draws every game of a server's that has a look, and `assets-src/card_pictures.py` makes the files of that.
    - **A PNG of 256 colors**: 96 kB a picture where all colors took 225 and the strongest compression 174, and no
      difference to be seen side by side. A JPEG would be a third of it.
    - **Each game has its own, unless it looks like another's**: two pictures of which no spot (a fiftieth of a
      side) differs by more than 30 of 255 share one file (two drawings of one game differ by 20 at most, the two
      games nearest each other by 64). The look names it (`[card.pictures]`), so a private
      folder's and a server's are found as ours are.
    - **A test says when one is old** (`picture_record.rs`): by a digest of what of the look a picture can show, of
      the files that names and of those every picture shares. Not of sounds, panels or what happens in play, so a
      look may change there freely. A position changed in Bingle alone it cannot see.
    - **The games with no look have one for this** (`appearance/standard.toml`), which says nothing else.
    - **The board's wood is the default one** in every picture, whatever the player chose.
