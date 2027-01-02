# Working on bingle-3d, for an agent

bingle-3d is a native client for [Bingle](https://github.com/noderunner/bingle), built with Bevy in
Rust for Linux and Windows. It plays Bingle's games through the server's public API and draws them
in 3D. It has no rules of its own. [README.md](README.md) covers building; [docs/plan.md](docs/plan.md)
holds the stages, the decisions made so far and the open questions. This file is the working
agreement, adapted from Bingle's own `CLAUDE.md`, which wins where the two disagree about how work
reaches GitHub.

## Secrets and host paths

Credentials and identities come from the environment, and are referred to **only** by the name of
the variable that holds them. **Never write a token, a key, an account name, a key's path or a path
on the maintainer's machine into a file in this repository**: not in a comment, a test fixture, a
commit message or a pull request. If you need one of these and the variable is unset, say so and
stop; do not guess, and do not read it out of a dotfile into anything you commit.

| Variable | What it holds |
|---|---|
| `BINGLE_GH_APP_ID` | the client ID of the GitHub App that agent work acts as (Bingle's; it is installed here too) |
| `BINGLE_GH_APP_KEY` | the path to that app's private key |
| `BINGLE_GH_REMOTE` | a repository's HTTPS URL. It is set for `bingle`; **override it for this repository** (below) |

Repository administration uses a separate maintainer-held credential that agent work never needs
and should never look for.

## Acting on GitHub

**Agent work acts on GitHub only as the GitHub App**, through Bingle's `scripts/ghapp`. Never
through a personal account: not the maintainer's, and not a second account made for an agent (one
was suspended; Bingle's `CLAUDE.md` explains why). Do not `git push` over SSH, even though `origin`
is an SSH URL: fetching that way is fine, pushing is not.

The helper lives in a checkout of Bingle beside this one. Build it once per session into a scratch
directory, and point it at this repository:

```sh
(cd ../bingle && go build -o "$SCRATCH/ghapp" ./scripts/ghapp)       # $SCRATCH: any temp dir
export BINGLE_GH_REMOTE=https://github.com/noderunner/bingle-3d.git
R=noderunner/bingle-3d
"$SCRATCH/ghapp" api GET "/repos/$R/pulls?state=open"                 # any REST call, as the app
"$SCRATCH/ghapp" api POST "/repos/$R/pulls" < pr.json
"$SCRATCH/ghapp" api GET "/repos/$R/commits/<sha>/check-runs"         # a pull request's CI
"$SCRATCH/ghapp" push <branch>                                         # see below
```

`api` sends the path exactly as given: it does not fill in `{owner}/{repo}`. To act on Bingle itself
(for example to open an issue there), set `BINGLE_GH_REMOTE` back to Bingle's URL for that call.

## Branches, pushes and merges

- Work on a branch and open a pull request. **Never merge unless the maintainer tells you to.**
- **Told to merge when CI passes, merge as soon as the pull request's checks are green.** Every merge
  into `main` starts a GitHub release (`release.yml`), which takes much longer: do not wait for an
  earlier merge's to finish first, nor for this one's after.
- **Commit locally as usual, then push with `ghapp push <branch>`.** It recreates each local commit
  since `main` through GitHub's API, which signs it as the app, and prints the two commands that
  fetch the branch and move the local one onto GitHub's commits. Run them (the fetch needs the app's
  token as a credential helper, as in Bingle's `CLAUDE.md`), so the next push continues from there.
- **Do not sign commits with anybody's key**, and do not author them as the maintainer: the commits
  on GitHub are the app's, and the local ones are only their source.
- After a rebase or an amend, `push -force` rebuilds the branch on GitHub from `main`. A branch must
  be a straight line of commits on `main` (no merge commits).
- `push` refuses a commit that adds an executable or a link or changes a file's mode, since the API
  sends contents only. So **scripts here are not executable**: run them with `bash scripts/…`. If a
  change truly needs a mode bit, say so and leave that one to the maintainer.
- The app can push `.github/workflows/` files.

## Issues

- **An issue labelled `agent` is yours to act on. Any other is not**, however clear it looks.
- One issue, one branch, one pull request. Put `Fixes #N` in the PR body so the merge closes it.
- Comment a short plan first on anything that is not a plain bug fix, and wait.
- **Say so rather than build something wrong.** If the request conflicts with
  [docs/plan.md](docs/plan.md)'s decisions or with one of Bingle's ADRs that the client follows
  (below), or an ambiguity would change the work materially, comment and label `needs-decision`.
  No PR.
- Label `blocked` when it waits on another issue, a PR, or work in Bingle.
- Work the client needs from the server belongs in Bingle, as an issue there, not as a workaround
  here (bingle#212, the API version and schema, is the first).
- **When you come across what looks like a bug outside your task, open an issue for it, without asking,
  and carry on.** A suspicion is enough: do not fix it on your branch, and do not leave it as a line in
  your summary.
  - Search the issues first, closed ones too. If one covers it, comment there if you have something to add.
  - Open it in the repository whose code is at fault: this one, Bingle for the server, or Bingle's private
    overlay for anything about one of its games. Set `BINGLE_GH_REMOTE` to that repository's URL for the
    call (`ghapp api POST "/repos/$R/issues"`): with another's, the labels are silently dropped.
  - Say what happens and what should, where (`file:line`), how to reproduce it, and what you have not
    confirmed. Label it `bug`, and never `agent`: the maintainer decides which issues are taken up.
  - An issue here is public, so the rules on secrets and host paths hold for it. **A suspected
    vulnerability never goes in one**: tell the maintainer instead.
  - List the issues you opened when you report on your task.

## Before pushing

- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass, and so do the tests you
  chose for the change. CI runs these and the whole suite on Linux and Windows with the `ci` profile,
  and on Linux also opens the window under Xvfb, each in a job of its own so that it compiles no more
  than it needs.
- **Do not run the whole suite** (`cargo test` with no filter; it has over 2,400 tests): CI does. Run
  the tests most likely to meet the code paths you changed, **fewer than 500 for a pull request**:
  those of the modules you changed, of the modules that call them, and of what reads the files you
  changed (`assets::`, `appearance::`, `spelling::`). Count a choice before running it; a filter
  matches anywhere in a test's name, so `play::` takes `display::` too:

  ```sh
  cargo test -- --list play:: drag:: | tail -1     # how many
  cargo test -- play:: drag::
  ```
- A test covers the change. For a bug, one that fails before the fix. Keep logic that can be tested
  without a window (layout, camera maths, parsing, protocol handling) in plain functions, and test
  systems with a headless `App` (`MinimalPlugins`), as `src/run_limit.rs` does. **Every test is in
  the crate**, one of the repository's files too (`src/spelling.rs`): for a test in `tests/`, a
  program of its own, `cargo test` would build the whole client a second time.
- **Look at what you changed when it is visual.** Render it (`--frames N --screenshot out.png`) and
  look at the picture. A green build does not prove a scene draws. `--showcase` lays every piece
  model, the dice and some cards on the table, for a model no game draws yet, and a piece passing
  between two portals, the same moment at the same frame on any machine (`--frames`).
  `--models NAME[,NAME...] --no-dof` shows only the pieces or model files named, large, on black
  in the plain table's light: the way to look at one model closely (`NAME@SEAT` for a seat's;
  `--view YAW,PITCH,R,X,Z,H` from their middle, R 0 for the framed distance).
- `docs/plan.md` updated when a stage moves on or a decision is made; README updated when building
  or running changes.
- Push back, in the PR or the issue, on anything that hurts performance, simplicity, security or
  normal UI practice, before building it.

## Building on the maintainer's machine

It is an immutable Fedora desktop with an NVIDIA GPU, and the host has no Rust or development
headers. Build inside the `bingle-3d` distrobox (`scripts/toolbox-setup.sh` makes it; Bazzite has
no `toolbox` since 2026-11-25), as `distrobox enter bingle-3d -- bash -lc '…'` (`~/.cargo/bin` may
not be on `PATH`, so `source ~/.cargo/env` first) and **run the binary on the host**: the container has
no NVIDIA libraries and renders in software (llvmpipe), which is fine for a smoke run and nothing
else. An agent's shell may have no display variables. A window on the maintainer's desktop needs
`WAYLAND_DISPLAY` and `XDG_RUNTIME_DIR` set; say so before opening one, and prefer `--frames` so it
closes by itself. With no window at all and still on the GPU, on the host:
`gamescope --backend headless -W 1280 -H 720 -- ./target/debug/bingle-3d --no-audio-devices --frames 200 --screenshot out.png`
(add `--view YAW,PITCH,RADIUS` to look from somewhere). Headless, run it as CI does: in the container,
`WAYLAND_DISPLAY= xvfb-run -a -s '-screen 0 1280x720x24' ./target/debug/bingle-3d --frames 120 --screenshot out.png`.

**Against a real server**: build Bingle from `origin/main` into a scratch directory (`git archive
origin/main` from `../bingle`, then `go build`), without touching that checkout, which may be on
the maintainer's branch. Run it on loopback with its own database and ports, since the maintainer
may have a Bingle running on the defaults (`BINGLE_ADDR=127.0.0.1:18080`, `BINGLE_METRICS_ADDR`,
`BINGLE_DB_PATH`; add `BINGLE_TLS_SELFSIGNED=1` and `BINGLE_TLS_CACHE` to try a self-signed
certificate). Point the client at it with `--server`, and **always set `BINGLE3D_CONFIG_DIR` to a
scratch directory**, so the maintainer's own config and guest keys are never read or written.

## What the client must respect

These are Bingle's decisions; the client is built around them, not around changing them.

- **API only.** The server is the authority: the client asks for the legal selections and narrows
  them as the player clicks; it never decides legality, and it holds no rules.
- **The server says what things are; the client decides how they look**
  ([ADR 0124](https://github.com/noderunner/bingle/blob/main/docs/decisions/0124-the-server-says-what-things-are-clients-decide-how-they-look.md)).
  A seat's color is a name, not a value to draw with (Words, below). Every game must draw from its meaning alone,
  with generic defaults; a per-game appearance improves that and is never required.
- **No game is named in shared code.** Game-specific looks live in per-game appearance files.
- **Commercial games stay out of this repository**
  ([ADR 0127](https://github.com/noderunner/bingle/blob/main/docs/decisions/0127-commercial-games-in-a-private-overlay.md)). A server marks the games it builds from its
  private overlay `private` (API 1.8); the client leaves them out of every list
  (`session::public`) unless the server offers their look (API 1.17, `downloads/`) or the
  private folder has it. That folder is
  `bingle-3d/assets` in the overlay, read at run time (plan, decision 2; `--private-dir`,
  `BINGLE3D_PRIVATE_DIR`, `private_dir`), and their looks go there. Never add their names,
  art, models or rules text here, not even in a test: a test makes up a game id.
- **The connection must be secure**
  ([ADR 0065](https://github.com/noderunner/bingle/blob/main/docs/decisions/0065-the-connection-must-be-secure.md)):
  plain HTTP only to loopback; a self-signed server is trusted by its fingerprint after the player
  agrees, never by turning certificate checks off.

## Words

[ADR 0154](https://github.com/noderunner/bingle/blob/main/docs/decisions/0154-a-color-is-a-name-and-paint-is-each-clients-own.md)
defines these four, used the same way here as in Bingle:

| Word | Meaning |
|---|---|
| **seat** | a place at the table: its turn in the order, its clock, its result |
| **color** | a name the rules give a set of pieces (`white`, `yellow`, `grey`): an identifier from the API, never a value to draw with |
| **label** | what players call a seat ("White", "Warm", "Attackers") |
| **paint** | what this client draws a color as: an sRGB value, a material |

A field, variable or parameter called `color` holds a name, and a value to draw with is called
`paint`; Bevy's `Color` type keeps its name. **One resolver turns a color into paint**
(`look::seat_paint`, the standard look, and `appearance::seat_paint`, a game's look over it), and
no other code reasons about hue. Wherever the client names a seat or a color, the paint stands
beside the name: a dot for each color the seat plays (`Appearances::seat_paints`, `browser::said`
for a line of words that names seats). The word is spelled `color` everywhere, in code, comments, docs and
data files; `src/spelling.rs` fails on the other spelling and lists the few places that keep it
(a copy of Bingle's schema, and the old key a data file is still read with).

[ADR 0114](https://github.com/noderunner/bingle/blob/main/docs/decisions/0114-impulses-selections-moves-and-gestures.md)
defines these; use them the same way in code, docs and names.

- An **impulse** is the choices one seat makes before the game needs something from elsewhere; the
  **impulse seat** is the seat whose impulse the game is waiting for.
- A **selection** is one self-contained choice within an impulse; a **move** is the selections of one
  impulse, a **pending move** one not yet submitted, and a **ply** one impulse.
- A **gesture** is one thing a player does in an interface: a click, a tap, a drag, a key, a pinch.
  The rules never depend on gestures. In this client every input device (mouse today; controllers
  and hands in VR later) becomes gestures in one place.

A game's own rules and its players' words keep their terms.

## The shape of the code

- `src/main.rs`: options, then the app and its plugins. `src/cli.rs`: command-line options.
- `src/net/`: the server. **All network I/O is on one thread** (`mod.rs`), with blocking calls (a call's sound excepted: `src/voice/`); systems
  send it `Request`s and draw from the `ServerStatus` and `WatchStatus` resources (the watched game,
  and the turn of a seat this client plays). The watched game's
  WebSocket (`socket.rs`, tungstenite over our own TLS) is read in the same loop with a short
  timeout, so it stays one thread. `session.rs` makes the calls and turns every failure into a
  `Problem` worded for the player; `api.rs` holds the API's types and the version check;
  `server_url.rs` the address rule (plain HTTP only to loopback); `tls.rs` the certificate check
  and the connector ureq uses. **A game that may keep secrets from a seat**
  (`GameInfo::may_keep_secrets`: a hand of cards) is sent to everybody as a public view, on
  the socket too: a client that holds a seat reads the position again as that seat
  (`Session::state` with the player's name) before an event reaches the table (`own_view`).
  `WatchStatus::shown` is the position to draw what lies on the table from: the game's, or
  the server's preview of the move being built.
- `src/table.rs`: the watched game as the server last reported it. Every event carries the whole
  position, so it replaces what is known; `move_seq` decides what is stale and what is a gap
  (reload). **A move event's `seq` counts selections, of which a move may be several; a
  state's `move_seq` counts moves**: the table keeps the first apart (`Table::seq`) to tell a
  stale event or a gap, and an event's state says the moves played after it. A game held for its
  files has no table yet, so what is held keeps the count (`stock::Held`). Of several seats
  this client holds (a game against oneself), `yours` is the one on impulse. Its clock is the
  server's latest (`Table::arrived`), not the position shown.
- `src/pace.rs`: moves that arrive together are shown one at a time (Bingle's ADR 0178), plain
  data with the time passed in. `net::take_event` sends each `move` event through it (the
  player's own at once, anything else shows what waits first), `net::release_moves` shows what is
  due each frame, `net::show_the_rest` shows it all on a click or a key, and a reload shows it
  first. Where the player confirms each turn (`net::confirms_at`), one
  at a time instead (`Pacer::one`), each looked at by the banners before the next, and nothing
  past a turn that waits. Not at a table of one seat, of oneself, or of bots alone. *Settings*' *Move pace*
  (`net::MovePace`, `move_pace` in `config.toml`).
- `src/moves.rs`: the moves of a game as `GET …/moves` and the `move` events say them
  (`MoveRecord`: one per impulse, with the squares of each selection, and `origins`, where
  its pieces started), and what is read from them: `since` (the moves the other seats played
  after the viewer's last full turn: theirs, chosen by them, no `auto`, `auto_play` or
  `reaction`; none yet is every move so far) and `Since::frames` (the `at_ply` positions *Show
  again* reads). **The page's boundary and marks (Bingle's `docs/ui.md`), kept the same.** No
  Bevy in it; #197's history reads the same records. `Table::moves` holds them as far as the
  position shown (`Table::set_moves`, `note_move`; a gap or an undo reads them again:
  `moves_asked`), `Table::since`, `last_marks` (at a table of three or more, `paints_last_move`:
  the last move played on the board, each square with whether a piece started there; *Show
  again*'s frame's, the history's), `marks_last_move` (the board's own ring, elsewhere).
  `moves::told` is what selections did in the game's own words, from the position
  (`ext.log`, whose entries count selections, else `ext.events`), `moves::told_since` what
  the others did since the viewer's last (the game panel's *Since your move*), and
  `moves::told_by` what one move did, its selections found in the log by their numbers (the
  status board's *Since your move*).
  `src/last_move.rs`: each of those squares tinted in the seat's paint (a ring on a board of
  points, a band round an area's outline on a picture's areas: `highlight::area_band`; where
  the look says how wide the picture's line between areas is, as wide and lying on that line,
  just over the picture, so it is not seen beside it: `bands`), darker where a piece started
  (such a line half as dark) and lighter elsewhere (`shade`). Nothing numbers a move.
  `src/travel.rs`: another seat's piece moved, carried across from where it stood
  (`carried`, from the event's `Played`, which the table gives its seat and impulse;
  `board::carry_moved` lays the copy, `Traveller`), the model it joined unseen until it lands.
  `src/net/again.rs`: *Show again* (`AgainRun`): the table keeps the game's own position in
  `Table::again` and draws the frames (`begin_again`, `show_frame`, `end_again`); each frame's
  position is `Request::StateAt`, one ahead; `Run::step` takes the time passed in. A move
  event, a reload or another watch ends it (`Table::apply`), as a click or a key does
  (`end_on_input`); `Table::to_play` is false meanwhile.
- `src/config.rs`: `config.toml` and `keys.toml` (guest keys, and the session token of an account
  signed in). Keys never go in `config.toml`, and a file that
  cannot be read is never overwritten.
- `src/setup.rs`: a server's setup file (`bingle-3d-setup.toml`, Bingle's ADR 0151; `--setup`,
  or beside the program), taken into the config store at start, before anything connects: the
  server, the name, a certificate's fingerprint, a guest's key. An account's sign-in code is
  kept nowhere: the network thread spends it first (`Request::SetupSignIn`), from the login
  screen. **The file is deleted once it is used up, and never when the code may still be
  good** (the server was not reached). No Bevy in it. **Never log the code or the key.**
- `src/link.rs`: a `bingle-3d://` link (Bingle's ADR 0163), **hostile input**: `Link::parse`,
  the one reader, accepts exactly the contract's form (with the `/` Windows puts after the
  action) and refuses the whole link for anything else; `decide` says what to do with one given what the client holds for its server (ask about
  a server never used, ask before a code makes it somebody else, trade, join). No Bevy in it.
  **Never log a link or its code**; `--link` is the last argument, and nothing in a link
  becomes an option. `src/link_handler.rs`: the scheme registered for the current user (the
  registry's values and the `.desktop` entry are plain functions; the Windows write is tested in
  CI), not on the Steam Frame. `src/link_open.rs`: a run started from a link, through the login
  screen's probe, its questions, and the first run's offer to open links (`LinkSetting`, a row of
  *Settings*). The code is traded by `Session::trade_link_code`, with no bearer; a guest key it replaces is
  set aside in `keys.toml` (`set_aside`), never dropped or sent, and the login screen takes it back.
  `src/link_channel.rs`: a link clicked while a copy runs, handed to it by the copy it started
  (`hands_over`, `hand_over`: bounded, and on any failure that copy starts on its own) over a
  channel only the same user can reach (a Unix socket in a 0700 directory of the client's own
  in `$XDG_RUNTIME_DIR`; a named pipe granting only the user on Windows), never a TCP port.
  Only a link's text crosses it; the running copy (`listens`: a player's start, never a
  script's) reads once, bounded, and puts it through `Link::parse` and `link_open`'s questions
  (`take_handed`: a game being played is asked about before it is left).
- `src/front.rs`: what stands behind the main screen, the login screen and the lobby: a plain
  background, one node (`Front::shown`), and not the place the table is in. The scene (the place,
  its light and sounds, the cameras' effects, what is kept warm) waits for a game to be opened, or
  for the main screen to have its games, their pictures and a second of calm (`Front::scene`). **A system
  that builds or warms something of the scene runs under `front::scene_wanted`**, and one that
  waits for a resource to change under `front::changed_in_scene` (stacked `run_if`s each see the
  change and lose it). The window's camera rests while the background covers it. Not where a run shows
  the scene with no game (`--showcase`, `--view` and the like). In a headset the scene waits for a game
  however calm the main screen is, and there is no background but `src/front_room.rs`.
- `src/loading.rs`, `src/stock.rs`: the loading screen, and what is done behind it (plan, decision 51). A game
  opened is held (`Stock`, `Held`) until every file its look names is read, each once
  (`Appearance::files`, and `textures` for which are read as a material's); then its table is laid, what may be
  shown later is rehearsed, and the table is seen once nothing loads, no pipeline is waited for and the
  frames are calm (`Loading::covers`), or nothing has gone on for `STUCK`. `Stock` has the models of the
  cards' pictures too, in the run that draws those, and the few of the client's own that any game may be drawn
  with (`OWN`). **A model is asked for in parts only once it is here whole**: Bevy reads the file again for each
  part asked for before that. `RUST_LOG=bingle_3d::assets=debug` says how many times each was read, which is to
  be once. **Whoever adds something that is
  first seen in the middle of a game** (a material of its own, a scene, a kind of mesh) **lays one out in the
  `Rehearse` schedule**, marked `Rehearsal` or under `loading::speck`, or it is not there for its first tenth of
  a second. `RUST_LOG=bingle_3d::loading=debug` names each pipeline that is made with the table in sight: play
  the thing once and look (not with `--view` or `--no-panels`: they have no loading screen, and nothing is rehearsed). Behind the picture all there is is drawn, wherever the camera looks (`draw_all`). What a rehearsal lays out is on no position, makes no sound and is gone before the
  table is seen. A headset's front room waits for the same. `--loading-screen` keeps the screen up for a
  picture of it; a frame it covers does not count for `--frames`.
- `src/front_room.rs`: the plain room a headset's player is in while no game is open, and until the table of
  the one opened is ready (plan, decision 47): one unlit mesh on a render layer of its own (`LAYER`), all the
  eyes see while it covers (`FrontRoom::covers`). Meanwhile a small camera whose picture nobody sees
  (`Scout`) looks at the table, so that it is loaded and its pipelines are made. **They are an eye's only if
  the scout is one in all a pipeline's key says of a view** (format, samples, depth prepass, light, fog, a
  projection of the custom kind: `AsAnEye`): what is changed of an eye (`vr.rs`, `scene.rs`) is changed of it
  too, or the table is black for half a second as it is come to. When the table is shown is
  `loading.rs`'s to say. **What is to be seen in both the room and the table (a
  hung panel, a hand, a beam) is on both layers: `in_both`.** Whatever waits for the table to be looked at
  waits through `moment.rs`. `Loading::after` has no Bevy systems in it.
- `src/browser.rs`: the main screen: the server's status, the web page's tabs (only *Games* built),
  and in *Games* the cards of the games to start (*New*, with a game's setup when one is picked)
  or the games being played (*Active*). Its `Action` is what every panel's buttons do. The
  interface is blended in linear light: prefer opaque colors to faint see-through ones.
  **In a headset it is laid out by `src/browser/large.rs`**, by the same actions: a head of one line with
  *Resume* and the menu, cards and games by the page (`Pages`, `MainScreen::page`, `Action::ShowPage`) in
  place of a list that scrolls, and *Play* the largest thing of a game picked. **What is added to the window's
  lists is added there too.** A page that both share is written larger with `UiFonts::larger`, which the
  buttons' padding follows.
  The cards' pictures are `CardPictures`: the files the looks name (`[card.pictures]`), each read once a card
  shows it (`load_card_pictures`: of a family the member chosen), and those of the looks a server offers.
  **Nothing is drawn, asked for or waited for to fill the main screen** (plan, decision 60).
  `src/card_pictures.rs` is what those files are made with, in a run of its own (`--card-pictures`,
  `assets-src/card_pictures.py`; `src/picture_record.rs` below says when): each game in play, one at a
  time, from the server's sample (`sample`: a card game's `sample_view`,
  else `preview`, else `start`; none made up), laid as the table lays it
  (`board::lay_picture`, `card_table::lay_picture`: a root that is no `BoardRoot` or
  `CardRoot`), once `Stock` has the models its look names (`models_are_here`), on a render layer of its own,
  framed from the player's side (`frame`: the whole board, or only its
  pieces where the look says `[card] frame = "pieces"`) into an image, which is read back and written once it
  has settled. **A change to how one is drawn, or to what is read of a definition, raises `DRAWN`**. Two
  drawings of a game are never the same bytes, so the script compares them by how they look. What of it every
  run has: `Waiting` (whether the renderer is at work) and `UPLOADS` (how much a frame hands it with no game open).
  `src/families.rs`: the games to start grouped by family (a withdrawn one in none, API 1.42), the names of a family and its
  members, and a card's marks and players, with no Bevy in it. `src/game_panel.rs`: the panel
  beside a watched game: what the seat on impulse is asked, in the server's words when its
  view says (`Position::impulse_words`), else generic hints, as also once the player has
  chosen something (`hint`). A choice the view says is drawn on the table
  (`Position::panel_actions`: a patience's cards) is no button. A game whose look names a
  score sheet in the view (`[cards] sheet`) has it drawn there, a box for each frame; one
  whose look names counters of the view (`[panel] counters`) has them under each seat's
  name; a choice is labelled in the view's words where it has them (`Position::choice_words`).
  Under each seat, after its counters, its details of the kinds the client knows
  (`Position::view_details`, Bingle's ADR 0172): a `seat` detail as "Target: ● South"; a detail
  of any other kind is left out whole, so a new kind breaks nothing. A game whose look has a
  status board has none of its seats' lines here: the board shows them (`status_board::shows`).
  **There the panel stands aside while the game is played** (`Aside`, `stands_aside`): it
  shows while the game opens, in its lobby, at its end and with a problem reaching the server
  (then only the way back), and what it said of a turn is the action panel's
  (`turn_words`, `offered`). Its moves (*Show again*, *Since your move*) and its call are the
  board's tabs' even then: the panel has none of them for such a game.
- `src/banners.rs`: a banner that fades in at the top of the window as the turn passes to
  another seat (its label beside its paint, "Your turn" for the player's), centred in the room
  the panels beside the game leave and its words wrapped within it, never under them
  (`camera::Room`: left of a status board's column; `edges`, `widest`), and a larger one as
  the round's phase changes, for a game whose look names the view's phase (`[banner]`: its key,
  the round's, the words for each phase), before the turn's. **Every move of another seat is
  told**: its banner says what each selection did in the game's words (`moves::told`), the
  turn's banner taking them as the seat's first selection shows, and the next move waits until
  it is read (`Paced::hold`). **What another seat is asked is said on its banner**
  where that has the seat's name on it, a plain plate's (`Says::Asked`: the server's words quoted after "is asked:", with the turn and whenever they
  change; a selection it then makes answers them, `Banner::tell`): never over the action bar,
  which is the player's alone. Only a change the table shows: after the pace releases it, never
  while an earlier position is shown, nor when the table was read rather than told by a move
  (`Table::played`); no turn or move banners at a table of one seat or of several of this
  client's. A move's banner replaces one showing; a turn's or a phase's follows it; under a
  battle's card while it shows, which a look may have drawn in the banners' art under a phase's
  scene, in place of that phase's banner (`[battle] banner`, format 71, `banners/fight.rs`). **One selection at a time** (`last_step`, `Banner::tell`): its
  words take the place of the last one's, so a turn's last stands over the button; one that says
  nothing leaves them. Where the look's art has the seat's emblem (`by_emblem`) no label stands over the
  words, and there is no banner until something is done; the actions a look names `silent`
  (`[banner]`, format 67: a turn passed) have none at all. **A turn's banner is its seat's** (`Turn`, `turn_of`, `head`): where the look
  names the view's key for whose turn it is (`[banner] turn`, format 56), what others do and are
  asked in another seat's turn is told on that seat's banner (`Line::by`, `Banner::asked_of`), and **that
  banner stays as it was drawn until the turn is over** (`stays`, `let_go`): a reaction declined, or anything
  else that says nothing, neither draws it again nor takes it away. It makes way for a banner behind it, and
  for what the player is asked, once it has been read.
  **Each turn confirmed** (`ConfirmTurns`, *Game Options*' row, `confirm_turns` in `config.toml`,
  off when nothing is kept): another seat's banner holds until its turn is over, then has a button
  (`OkButton`, `end_turn`, `on_ok`), and `Paced::looked` keeps the next move back until it is
  clicked. A phase's banner has the button as soon as it is there, and so has the card of a battle
  that is over (`battle::Reads`, `Paced::fought`). `Watcher`, `Fade`, `alpha`, `glance`, `dwell` and `turn_of` have no Bevy systems in
  them.
  `BannersOn` (*Settings*' row, `banners` in `config.toml`; on in a scripted run). In a headset,
  a panel of its own over the table (`vr_panels.rs`).
  **A look may have them in its own art** (`[banner.art]`, format 55, `src/banners/art.rs`; any
  other game's are on a plain plate, `plate`, and say the same): the seat's emblem in the status
  board's medallion, a border reaching out of it both ways, a picture in greys drawn in five
  tones of the seat's paint and moved by a shader of ours (`banners/limb.wesl`, `tones`), and the
  words on a see-through dark that runs out softly (`banners/ground.wesl`). A selection's first
  line has the icon of what was done, found among what the look already has (`icon`: the action
  panel's, a book's cover, a piece's portrait). `src/banners/nouns.rs` finds what a line names
  (seats, pieces, books, places, the words the look has a picture for), only from what the server
  and the look name, and whose a piece is, to write it in bold in that seat's paint; a seat's name
  is its emblem and a word that is counted its picture (`Picture::Instead`), and no other word is
  changed. The lines are the log's short forms where it has them (`moves::brief`). A line is a node a word, so a picture is never parted from its
  word. **What the game's log has a heading for has a banner of its own** (`[banner] opens`,
  `opened`, format 64; a heading that only starts so, `BannerLook::opened_by`, format 70), with a
  scene in place of the border (`[banner.art.scenes]`, `banners/scene.wesl`), which may name the
  banner by the round (`title`, format 73). **A heading the player's own pending move brings is told
  then** (`brings`, `Watcher::foretell`: the first seat has chosen the order, so the round has begun),
  not again as the move is played; and a table read once the others began it opens with its first round
  (`begins`). **How a game ended is its last banner**
  (`[banner.end]`, format 73, `src/banners/standings.rs`): who won, and every seat in the order it
  finished (`order`: the winner, those that could have won, the others, each by what they are
  ranked by), with its counters and its tokens; it stands until it is clicked away. The shaders are kept warm from the game's opening (`warm.rs`). `tones`, `scale`, `icon`,
  `Motion` and all of `nouns.rs` have no Bevy systems in them.
- `src/stages.rs`: what one selection brought about shown a stage at a time, where the view says what
  the position was like on the way (`ext.view.stages`): `Table::stage` is the one shown, `Table::state`
  the position as it was then, and `Table::tick` (the selection and its stage) what whoever tells of
  what the table shows goes by, never the event's `seq` alone. The banners add its lines to the
  phase's (`Says::More`), `battle.rs` throws its dice, `follow.rs` goes where it is; the next
  selection waits until the last (`net::release_moves`). `read`, `Stage` and `Staged` have no Bevy
  systems in them.
- `src/moment.rs`: what the table is showing that nothing is laid over (`Moment`): a battle being
  fought and read (`battle::Follow::fight`), a piece awakening (`sea::Rising::sleeps`), a selection
  shown in stages, a move shown this instant. **Whoever would ask the player something or tell them something waits for
  it** (`Waits`): the banners, what a choice is spread as (`slates.rs`, `wheels.rs`,
  `action_tray.rs`), the action panel and its plaque. What the log tells under a heading waits only
  while something moves (`banner_waits`). A battle that is over is something shown until its card
  and dice are off the table, which they are once read, without another move (`Follow::leave`). A new scene on the table, or a new thing
  laid over it, is told of here. A move shown this instant keeps back what would open, and not what is open
  already (`only_fresh`). `of`, which decides, has no Bevy in it.
- `src/quick_row.rs`: a row of small buttons under the status board while it shows: the map's
  layers (`board::MapLayers`; the button brings out one for each label, with the look's `icon` for
  it, format 61, or its first letters; the pieces are one where the look calls them so,
  `[board.areas.pieces]`, format 80, and what badges put on the map stays), the camera's following (`follow::CameraFollows`) and the
  confirming of others' turns (`banners::ConfirmTurns`), turned on and off and kept as the escape
  menu does. The status board leaves it its height (`TALL`). Its icons are drawn by
  `assets-src/icons/quick.py`. `buttons` and `letters` have no Bevy systems in them.
- `src/status_board.rs`: the seats at the table and what each has, in a panel of its own at
  the head of the column on the right (`side.rs`), for a game whose look has `[status]`
  (format 46); the game's panel then leaves its seats' lines out (`shows`). The look names the
  view's counters it shows (`[[status.values]]`: a figure, a slot for each up to its most, or
  a meter towards it), numbers of the view's own maps for its heading (`globals`; the round and
  the phase are `[banner]`'s) or a track of the view's under them on its plate (`track`, format 71:
  `track_line`), under that what all the seats hold of a kind (`[[status.holdings]]`, format 85:
  `holdings_line`: an icon, and an emblem for each that a seat holds, in a list of the view's the look
  names; its words are the one thing here that shows under the pointer), the view's key for the first seat (`first`), the pieces of a
  seat's detail shown as portraits, lit while some are on the table (`portraits`), its
  lettering (`face`: the interface's, or the serif compiled in) and its pictures (a frame, a
  heading's plate and plaques cut in nine, a crest over the frame, a plaque's paint and a
  medallion's glow drawn in the seat's paint, an emblem for each color, a meter's trough and
  fill, slots, a ring round each portrait); something plain stands in for a picture it leaves
  out. The board's lettering is its own (bone, gold, ink). The plaque of
  the seat on impulse has a light running round it in its paint (`panel_art::RunningLight`)
  and its medallion's glow breathes, the others a touch dimmer; the
  winner's is crowned with light. A value that changes pops and what it gained rises beside it
  within its own line, never into the seat's name over it (`Watcher`: only within one watch;
  `rise_span`), a meter slides: all from `WatchStatus::shown`, so at the
  table's pace and never ahead of the banners. **Nothing else on it, nor on a seat's card, says more
  under the pointer** (no card of words): a click on a plaque opens the seat's card beside the
  board (below). **Its sizes are at a window 1080
  pixels tall** and follow the window's height (`fit`: compact where the seats do not fit, then
  smaller: `Lines`, `FULL` and `COMPACT`; values closer and their icons smaller where many
  share a line, by the digits they have and the labels that stand for icons, those cut shorter next, and
  where that is not enough all of the line smaller, so that none runs out of its plaque, `figures_spacing`; the heading's type smaller where its words would reach its
  plate's ends, `heading_type`); its pictures are made at twice that. While it shows, the
  camera frames the game's board in the room between the game's panel and the column, and a
  battle's card, the banners and what is spread over the window keep to that room
  (`camera::Room`, which only it sets: `leave_room`). **Its tabs** (format 48, `[status.tabs]`, `[status.chat]`,
  `[status.history]`): a row under the heading, the seats' plaques, the game's chat and its
  history each a page of the board (`Tab`), one at a time; **the board keeps its size
  as they change** (the page is as tall as the plaques, never less than `PAGE_LEAST`), but for the
  history's, which takes all the room there is under it down to the quick row (`page_tall`, `stretch`;
  on a slate, down to the slate's foot). The tab
  chosen is what `chat.rs` and `history.rs` say is open (`tabs::follow`; T and H open them),
  and for such a game they are those tabs only (`OnBoard`: no panels of their own in the
  column, no buttons on the game's panel). `status_board/tabs.rs` (the plates at rest, under
  the pointer and chosen, each tab's icon, the chat's unread lines counted on its badge: a line
  arriving changes no tab), `chat_page.rs` (the chat's lines drawn in the board's art by
  `chat.rs` through `line`, the field, which takes the keyboard as the tab is chosen,
  `focus_field`, and the voice chat's head: who is in the call, a ring round whoever speaks,
  *Join*, *Mute*, *Leave*, and the rest in a panel that comes out beside the board,
  `voice_options.rs`) and `history_page.rs` (*Show
  again* and *Since your move* at its head, which tells the very moves *Show again* counts, in
  the game's words from the position's log, `moves::told_by`, as many as fit, `SINCE_MOST`,
  saying how many of how many where it leaves some out; the moves as rows in the board's art, drawn by
  `history.rs` through `row`, each in the game's words where `GET …/history` tells them,
  `LookBack::tell`, and the steps; words cut off unfold, `Unfolded`, and a move with a piece's
  awakening in it is played again alone, `Table::begin_replay`, format 71; leaving the page goes back to the game now, `back_to_now`).
  While another tab is chosen, the seats' tab's icon is the emblem of the seat on impulse. The
  tabs' words are one size, made smaller together where the widest would not fit
  (`tabs::word_fit`); the pages' lists stand at their foot until they fill it (`FromBottom`).
  A look with `[status]` and none of the new keys has plain tabs.
  `sheet`, `Watcher`, `fit`, `plaque_height`, `page_height`, `page_tall`, `board_height`, `player_shown`,
  `shortened`, `figures_spacing`, `heading_type`, `pop`, `rise`, `slide`, `from_bottom`,
  `tabs::badge_words`, `tabs::word_fit`, `chat_page::press_look` and
  `history_page::steps_words` have no Bevy systems in them.
  **A seat's card** (format 51, `[status.card]`; `SeatCards` is whose is open, one at a time):
  everything there is to know of the seat's faction, from the game's codex (`src/codex.rs`) and
  the position shown. `status_board/card_sheet.rs` says what is on it (`Reader::card`, its first
  page, and `Reader::page`, the page of a `Place`: an entry of the codex, a section it sets apart,
  every ruling), plain data with no Bevy systems in it; `status_board/card.rs` draws it in the
  look's art, something plain standing in for a picture left out. A click on a part of the card
  slides a **leaf** out beside it with that thing's page, which leads on to others (`Reading`: the
  trail, how far each was scrolled, the rulings unfolded); the card stays, the part read of with
  the light running round it. Its size is the window's height's (`stands`), above what the panels
  cover along the bottom (`camera::Floor`); the leaf lies over the card where there is no room for
  both. Each of the two is **drawn again only when what it says changes**: whatever comes to be
  shown goes into the `Card` or the `Page`, never read from the position while drawing. Without a
  codex it shows the seat's details alone. `--card SEAT[,PAGE]` opens one at start (`OpenAtStart`).
  **A page read alone**: the board's heading is a button where the look has a `page` for it
  (format 68, `Opens`; under the pointer its plate is `heading_hover`), and the line under it
  (format 52, `[status.line]`: an entry the view names with its picture, numbers of the view's by
  kind) is two; each opens its page in the card's place with no card beside it, whichever tab is chosen (`SeatCards::alone`, `card::read_alone`,
  `card::place_named`, the one lookup of a page by name, which `--card` uses too).
  `stands`, `columns`, `Reading`, `rest`, `tile_type`, `abreast` and `brief` have no Bevy systems
  in them.
- `src/codex.rs`: a game's book of reference, its **codex** (docs/codex.md is its format, which a
  game's server follows): one file of the game's assets, named by the look, read once by the
  network thread as a game of that kind opens (`Library`, `Request::Codex`, `Session::codex`),
  hostile input as anything of a server's (bounded, cleaned by `tidy`). It has the words; the
  position has what moves, and the codex names the keys it is under (`Section`'s `view`, `table`
  and `detail`, `Fact`, `Lines`; `Position::view_seat_items`, `view_items`). **Nothing here reads
  a key of any game's view by name, and no rule's words are ever the client's own.** `Codex`,
  `figure` (a number the view gives in words) and the lookups have no Bevy in them.
- `src/action_panel.rs`: the panel along the window's bottom of a game whose look has
  `[action_panel]`, between the game's panel and the column on the right: an icon for each
  of the look's (`[[action_panel.icons]]`: the actions it stands for by a selection's `action`,
  its picture, the piece a choice of it stands for), opening a row of its choices where it has
  several (more than the bar's room across holds go on lines about as long as each other,
  `bar::wrapped`, by the tiles' own widths as laid out). **An icon may be a menu** (its `menu`,
  format 59, with `choices` where the `action` does not tell its choices apart): it has words of
  its own, is there only while one of its choices is open, and always opens a row, even of one.
  One that `folds` (format 108) is a menu only while its choices are of several pieces; while they
  are of one, they stand on the panel themselves.
  **What is done with a piece where it stands** (an icon's `stays`, format 70) is a choice of that
  row: the pieces it may be done with glow (`picks::kept`), and a click on one is the whole of it
  (`Turn::in_place`); faint where nothing allows it.
  A tile for each other choice the game's panel would offer (a picture where the look
  gives the choice one, `[action_panel.pictures]`, format 47), and *Submit* last once the move
  may be sent (the look's `submit`, the choice that ends a turn: Done). **A turn may be ended by a
  tile of its own** (`[action_panel.end]`, format 79), last, beside *Submit*, in a game where a seat
  that has made its move may go on: the view says what a choice of `submit` does (`Turn::ending`),
  *Submit* sends what does not end the turn or ends a part of it (`Turn::may_submit`), and *End
  Turn* ends it, the part under way first (`Turn::may_end_turn`, `Turn::end_turn`); Enter is the
  one that may be pressed, *Submit* before the other. The icon pointed at or
  chosen lights its positions (`PanelAim`), and the turn prefers its actions for a click on the
  board (`Turn::prefer`); a cost on each where the view says (`costs`), what the view says of a
  piece on its card (`facts`). `shown` (`Shown`, `Slot`) has no Bevy in it; `read` puts what
  shows in `Now`, which both drawings draw from: the plain card (`rebuild`), or **a bar in the
  look's own art** (`[action_panel.bar]`, format 47, `src/action_panel/bar.rs`): a frame cut in
  nine with a crest whose eye opens in the player's paint on their turn, each choice a tile of
  the look's with a paint layer in the seat's paint, a cost on a coin, a piece's picture in a
  ring, a mark beside a tile's words (`[action_panel.marks]`), the row of choices on a ledge
  over the tile that opened it (`place_ledge`), the move sent by a seal whose glow breathes once
  it may be; something plain stands in for a picture the look leaves out. The bar rises on the
  player's turn and settles while another plays (`BarMotion`). **A tile is kept by its key and
  changed in place** (`Tile`, `order`), so its motion goes on: it arrives and leaves, staggered,
  the bar opening and closing up for one among others (a bar or row new as a whole is laid out
  at once: `Motion::in_place`; `room_margins`); it lights as it may be chosen, lifts and glows
  under the pointer, sinks pressed, pops chosen and has the light running round it while it is
  (`Motion`, `step`, `drawn`, `tone`). Nothing waits on a motion. Its sizes are at a window 1080
  pixels tall and follow the window's height as the status board's, smaller where its tiles
  would not fit in one line (`fit`). `width`, `fit`, `order`, `step`, `drawn`, `tone`,
  `ledge_left`, `seal_type`, `room_margins` and `glow_reach` have no Bevy systems in them. A
  `BoxShadow`'s blur is Bevy's Gaussian sigma, not a blur radius: its light goes on about twice
  that past its spread (`glow_reach`), so a tile's glow is tuned to be gone before the next.
  **Each piece in the row an icon opens has a pip for each of it the seat has** (`stocked`, drawn over
  the tile's foot: `PipsOn`): lit for those out, red for those lost, dim for those left, the very
  pips of the seat's card (`card_sheet::Pips::of`, `card::spawn_pips`), so counted as the look's
  codex says (`[status.card] codex`, its `stock` and `lost` facts) from the units the view lists
  (`[action_panel.facts] view`); none where the look has not both. **A choice of the order of play**
  (one of `[wheels.choices]`, offered here once the wheels are put aside) has the seats in the
  order it gives on its card, left to right, by their emblems (`ordered`, `[status.emblems]`).
  **Where the game's panel stands aside** (`game_panel::Aside`) the action panel is all there
  is of it in play, centred in the room the status board leaves (`strip`): a tile for every
  choice the game's panel would have offered (`with_the_rest`; a piece's in its picture, a
  seat's with its dot), *Try again* after a failure, and *Back* (the look's `back`, format 49),
  a tile standing apart before the seal, dim while nothing may be taken back (Backspace and a
  right-click still do it). `src/action_panel/plaque.rs` says what the game's panel said of
  the player's turn on a plaque over the bar (`Asked`: a problem with the move, what is asked,
  the move so far), **and nothing else**: what another seat is asked is that seat's banner's
  (`banners.rs`), so a spectator has no plaque. Over the crest or the ledge (`lift`), in the look's art
  where the bar's look has `plaque` (`plaque_cut`, `plaque_inset`, `plaque_ink`, format 49),
  else a plain box; it fades in rising, and only shows. What the bar and a plaque of one line
  cover is `floor`, at the window's scale, which the camera frames the board above
  (`camera::Floor`): it never changes with the turn. `scale`, `lift`, `floor` and `strip` have
  no Bevy systems in them.
  **A piece the seat gives up** (`[action_panel.gives]`, format 59) is chosen on the board alone
  while every one that may be stands there (`picks::given_on_board`: the panel then has no tile
  for it): each glows pale gold, a click turns that very figure red (`board::Given`,
  `LastPicked`) and it stands there until *Submit*, a click on another taking its place
  (`Turn::given`, `enter_picked`). A click on a piece that no click chooses by reaches the
  nearest behind it that one does (`board::piece_aim`).
  The ledge is placed by the **unrounded** sizes of its tiles (`place_ledge`): what a node is
  rounded to follows from where it stands, so a node placed by the rounded size of what is in it
  shifts by a pixel at every frame.
- `src/panel_art.rs`: what the status board and the action bar draw alike: a picture cut in
  nine over a node's border box (`sliced`), a seat's paint made light, the lettering's bone,
  gold and ink, and a light running round something in a seat's paint (`RunningLight`,
  `panel_art/light.wesl`, a `UiMaterial` of ours; `light` says where its edge is and how it
  runs).
- `src/escape_menu.rs`: the menu Esc opens over a game or the main screen (resume, back to the
  main screen, settings, game options, profile, resign, logout to the login screen, quit), the home
  of every setting and of what used to stand on the screen beside the table. In a game it is headed
  by the game's name and its room code (`Table::room_code`), which *Copy* puts on the clipboard
  (Bevy's `Clipboard`, never in a test); *Resign* (a seat in a game being played: `may_resign`)
  asks first, as the game panel's does (`net::Resign`), and the menu closes once the game has ended.
  While it is open, play's keys and the camera stand aside (`escape_menu::closed`). Before it
  opens, Esc leaves a past position, then closes a seat's card a step at a time
  (`status_board::card::Reading::escape`). **Esc in a
  field that takes typing gives the field up and does nothing else**, on any screen, the next
  Esc opening the menu or going back a page: `escape_gives_up_field` takes the key from the
  keys in `PreUpdate` before the field is told of it (`take_escape_first`), since Bevy's field
  lets go of the keyboard by itself and passes the key on; the field is still told (it collapses
  its selection), and one that keeps the keyboard is let go of after (`let_go_after_escape`). A
  headset's menu button lets go the same way (`let_go_of_field`). A field that takes typing is
  `sign_in::TakesTyping`, which the pointer and a headset's keyboard read too. **Its pages
  are `Page`s, each going back to the one it came from (`Page::back`: Esc, and *Back*)**: *Settings*
  (the display, the chess clock and more), leading to *Graphics* (`Page::Graphics`, a row for each
  effect that steps to its next value, and the frame limit), *Key Bindings* (`key_bindings.rs`) and,
  in the window, *Controller* (`gamepad.rs`);
  *Game Options* (in a game with reactions, when the player is asked about each of theirs,
  `reactions.rs`; the place, the board's wood, whether the camera follows the other seats
  (`follow.rs`), whether each of their turns is confirmed (`banners.rs`), whether a stage is set for what
  awakens (`awakening.rs`), the coordinates and the legal moves lit: of the wood and those three, only what
  the board watched has a use for, `board::TableOptions`; and *The map*, a
  picture board's layers shown or hidden by label, for the run, `board::MapLayers`); *Profile*
  (the account or a guest), leading to *Friends* (an account's). A page is as wide as `Page::width`
  says, never wider than the window, and scrolls where the window is too low, its *Back* in
  `MenuFoot` under what scrolls; the key bindings stand in two columns where the window has room
  (`BINDINGS_COLUMN`, `key_bindings::FIRST_COLUMN`), so they fit a 1280×720 window. The friends'
  panels stand in the menu's `FriendsPage`, drawn by their own modules, not rebuilt with the page.
- `src/key_bindings.rs`: what every key, button and gesture does (`GROUPS`, and in a headset the
  controllers', `CONTROLLERS`), for the *Key Bindings* page. **A key or button read anywhere is
  listed there**: a test reads `src/` for every `KeyCode::`, `MouseButton::` and picking's primary
  button outside a test module and fails on one not listed, or listed and read nowhere.
- `src/display.rs`: fullscreen (the default: borderless at the desktop's resolution) or a
  window, and the resolution (`DisplaySettings`; `offered`, `mode_for` and `window_mode` have no
  Bevy systems in them), kept as `fullscreen` and `resolution` in `config.toml`. A run limited
  by `--frames` or `--screenshot` is a 1280×720 window unless `--fullscreen`; a headset leaves
  the window alone.
- `src/graphics.rs`: which effects the flat cameras and the sun have (`Graphics`: ambient
  occlusion, anti-aliasing, depth of field, bloom, shadows, contact shadows), the *Graphics*
  page's to change (`Graphics::cycle`; MSAA turns ambient occlusion off, since neither it nor TAA
  goes with MSAA), kept in `config.toml` as `ambient_occlusion`, `anti_aliasing`, `depth_of_field`,
  `bloom`, `shadows` and `contact_shadows`. `scene::set_effects` puts them on a camera and takes
  them off, `scene::retune` and `tune_sun` again at once on a change, and bloom's flips
  `scene::BloomOn`. A run limited by `--frames` or `--screenshot` has the defaults whatever is
  kept, and `--no-bloom` bloom off and `--no-dof` depth of field (`HeldOff`: for the run, never
  written to `config.toml` until its own row is clicked); a headset's eyes are never touched (`HeadsetRun`: the page is
  greyed there). **A new effect is a field, a row of the page and an arm in `set_effects`.**
- `src/new_game.rs`: the form that sets up a new game (seats, bots, time, whether it waits for the
  player's start), drawn on the list panel in place of the lists while it is open; `Form` has no
  Bevy in it. `src/setup_picks.rs`: what of a game's setup catalog is picked and what goes with
  what, where a thing that lies on the board is put among it (`lies`, `put`), with no Bevy either.
- `src/test_room.rs`: the test room: a table with no game being played, where the player puts anything
  anywhere, has a battle fought and sees what a piece does, and keeps positions. **The server lays each
  change** (`Request::Arrange`, Bingle's ADR 0187, only for a game that `arranges`), one asked at a time, and
  says what may be put, set and fought (`ArrangeKit`); it keeps none of it, so the position is `TestRoom`'s,
  with those before it. It is watched as a game is (`Target::TestRoom`, `Table::test_room`, a room code no
  game has: **no request that names a room is made for one**), and what happens in it is told to the table as a
  game's moves (`net::tell`, `Table::counted`), which `Beat`s put one after another, each once the table is
  still; the table is always left at the position as it is (`Table::lay`). `test_room/scenes.rs` is what a
  piece can be seen doing, read off its look: **a moment new in a look (a clip, a kind of awakening) is given
  its scene there**. `test_room/panel.rs` is its panel, plain buttons whatever the look, in the game panel's
  place; `test_room/saved.rs` the positions kept, a file each in `positions` beside `config.toml`, **hostile
  input** as any file handed on is. `TestRoom`, `sheet`, `scenes::of`, `scenes::play` and `saved.rs` have no
  Bevy systems in them. **To try something of the table by hand, use it** (`--test-room GAME`, or a file).
- `src/lobby.rs`: a game not yet started that this client has a seat in, on the game's panel:
  sit, put a bot in a seat, remove, leave, start; a seat kept for a friend waits for them. `offers` has no Bevy in it; the server decides
  who may do what.
- `src/friends.rs`: the signed-in account's friends panel, on the escape menu's *Profile*, *Friends*
  page (`--friends` opens the menu there; `Friends::open` is whether it shows: `follow_menu`), and
  its direct messages (`src/direct_messages.rs`, under it on the page; kept per friend address,
  unread counted here: the server keeps no record of it). On the screen only its notices
  (`Notices`), small, in the corner at the window's bottom right under the side column, as wide as
  it (`place_notices`): **nothing else stands there**, so they cover nothing to click (a battle's
  card, the banners and what is spread stand at the window's top middle; the panel of actions, its
  plaque and a hand of cards keep left of the column). A call with *Answer* and *Decline*, or its
  own controls while it is on (`src/call.rs`), over the menu's dimming too (at the column's head
  while the menu is open: the menu's widest page reaches the bottom corners, its *Back* along its
  foot), and one quiet button saying what waits (`waiting_words`) that opens the page, hidden while
  the menu is open, whose *Profile* says it. The list is filled by the network thread, which also
  keeps the account's own socket (`/ws-dm`) open and says it is here every minute (`AccountLink` in
  `net/mod.rs`).
- `src/side.rs`: the column on the right of the window (`SideColumn`), whose children are the
  status board at its head while one shows (`status_board.rs`, which widens it), the chat's and
  the moves': one open at a time, the lower pushed down by the upper. A panel beside a game goes in
  it. While a status board shows, the chat and the moves are its tabs instead, one at a time
  (`one_at_a_time`). What stands along the window's bottom (the panel of actions, the hand) keeps
  clear of it (`side::clear_of`), and the corner under it is the friends' notices' (`friends.rs`).
- `src/status_board/collapse.rs`: that whole column put away to the window's edge and brought back, while a
  status board heads it in the window: by a button on the middle of the board's left frame, which stays at the
  edge, and by M. `Collapsed` says whether it is away and how far it is slid, for whatever gives way to the
  column: the camera's room (`leave_room`), `side::clear_of`, the notices, which stand at the column's head
  meanwhile. Anything the column shows that is opened while it is away brings it back (T, H, a seat's card);
  a seat's card closes as it goes, and what is said in the chat meanwhile stays unread
  (`GameChat::put_out_of_sight`). Kept in `config.toml` (`panel_collapsed`).
- `src/global_chat.rs`: the main screen's *Global Chat* tab, `Area` in the browser panel (apart
  from `ListArea`, which is rebuilt as the lists change, so that typing is not lost). The network
  thread's `GlobalLink` keeps `/ws-chat` open only while `Request::GlobalChatSocket(true)` stands
  (the main screen shows, no game), reads `GET /api/chat?limit=200` on every opening, and replies
  `GlobalChat`/`GlobalLine`; `Log` merges by id. Who may write is `caps` of `/auth/me`
  (`Request::MaySayGlobal`). How far it was read is `Config::chat_seen` per origin (not a secret,
  so not `keys.toml`), written a second after it changes. Never log a line.
- `src/chat.rs`: the chat of the game watched. `Log` (no Bevy) holds a chat's lines, read or
  pushed, each once, and what is unread; `clean` is what other people's names and words go
  through; `list`, `draw_line`, `field` and `Following` (a list that stays at its end until
  scrolled up) draw one, for any chat. A pushed line comes as a reply of its own
  (`Reply::ChatLine`): it waits for no pace and never marks `WatchStatus` changed, and the game's
  panel is drawn again only when `ChatButton` is. For a game with a status board the chat is
  the board's chat tab (`status_board::chat_page`): the same `LineList`, `Notice` and
  `WriteField`, the lines drawn in its art (`LineArt`), and no panel or button here. Esc in a
  chat's field gives it up and does nothing else, as in every field
  (`escape_menu::escape_gives_up_field`); the keyboard on the window, where Bevy puts it at the
  start, is on nothing (`let_window_focus_go`), so the keys work before a click. Never log a
  line.
- `src/history.rs`: the list of the game's moves and the steps through them; `window` (the rows
  drawn) has no Bevy in it. For a game with a status board, the list is the board's history tab
  (`status_board::history_page`: the same `RowList`, its rows in the board's art, `RowArt`) and
  the steps are its, not the game's panel's (`Steps::on_board`). `src/net/past.rs`: `LookBack`,
  a move of it shown as the position after it: `Table::begin_look`, `look_at` and `end_look`,
  with `Table::live` the game's own
  position (events change that; `Table::looked_at` says an old one is shown). Positions are read
  as the player sees them and forgotten when the eyes change (`Eyes`): **never keep one across a
  change of seat or account**. Whatever animates a change of position checks `looked_at`.
- `src/login.rs`: the login screen at start (`Screen::Login`; `Screen::Main` is the rest): the
  server's address, checked by `Request::Probe` with a light (green, yellow for an API that does
  not go together, red), the sign-in's fields, *Continue as guest* with an optional guest key
  (checked with the server before it is kept), and auto-login (`config.toml`'s `auto_login`:
  what is kept is used, never a password). What only stands beside the main screen is marked
  `MainOnly`. The game list's reading and a lost server's retry run only on the main screen.
- `src/sign_in.rs`: signing in and out. `Form` has no Bevy in it, and its fields are drawn on
  the login screen; the password has a masked
  field of its own, since Bevy's `TextInput` cannot hide what is typed. While signed in,
  `session.rs` sends the session's token wherever it would send the guest key. **Never log a
  password or a token.**
- `src/clock.rs`: time in a timed game: the server's RFC 3339 timestamps, the time each seat has
  left (counted down between the server's reports) and how it reads.
- `src/chess_clock.rs`: a chess clock beside the board in a game of two seats with a game clock
  (`stands_for`), at the first seat's right hand clear of what lies there (`place`, from
  `board::BesideBoard`, which the board fills with what it lays beside itself), each face at its
  seat's end (`End::of_seat`). A face shows twelve less the time left (`hands`); the lamp under
  the face whose time runs is lit, tuned by `scene::BloomOn`; it only shows. Its model is the one
  of several nodes (`assets::model_nodes`): the case, and each hand, flag and button turned about
  its own. `ChessClockOn` (*Settings*' row, `chess_clock` in `config.toml`; on in a scripted run).
- `src/fonts.rs`: Fira Sans, compiled in, and Noto Serif Condensed Bold for the lettering of a
  status board whose look asks for it (`UiFonts::serif`). Use `UiFonts` for every text; Bevy's
  built-in font is ASCII only. A look cannot carry a font of its own: a server sends none.
- `src/environment.rs`: where the table stands, as data (`assets/environments/<id>.toml`): the
  plain table in a dim room (`room`), and places modelled by the pipeline (`garden`, `sanctum`).
  Its sun, its sky's light, mist, exposure, the camera's reach, cushions, lamps beside the sun
  (`Lamp`: a flame, or a spot whose pool the board lies in, `flicker` and `flames`), its
  `ambience` (a loop of the place's sound, `src/ambience.rs`), its `music` (`src/music.rs`), and the
  materials its model's parts are named for. A place may have a pedestal and a seat to go with it
  (`Pedestal`), drawn in place of its table for a look with `[environment] pedestal`: the board
  says how large its slab is and where the players sit (`BoardStand`, `Stand`). **Where the seats of many players have
  no room round it, how they are given some depends on who looks** (`Measure::to_life`, `TableSize::measure`): in the
  window all of the place is drawn smaller (`Stand::larger`), in a headset the place and its seats are always as large
  as life and the seats drawn up round the table's corners instead (`Stand::drawn_up`, `Round`), or the player is a
  giant among them. What of a seat is
  alive (`[pedestal.alive]`) is `src/limbs.rs`'s. A look's own piece in the floor (`[pedestal.inlay]`) is built
  into it: the place draws a floor with an opening for it (`brings`) in place of its own, and stands so much
  higher about the table that the two are level (`raises`), so a seat may stand on either. **Until it is known what the board stands on,
  neither is drawn** (`environment_choice::await_table`, `NoTableYet`): the wooden table was seen for a
  moment before the pedestal took its place. The place the table is in (`Chosen`), and the
  player's own choice (`Own`; the escape menu's *Game Options*, through
  `environment_choice::choose`, kept as `environment` in `config.toml`), which the server knows
  nothing of. Until the player chooses, or once they leave it to the game again (*As the game
  suggests*), the watched game's look may suggest a place (`[environment] suggests`, `place_for`,
  `environment_choice::follow_look`). No Bevy systems in it.
- `src/limbs.rs`: the living parts of the seats beside a pedestal (`environment::Pedestal::alive`):
  the limb at each one's back, its roots, its suckers and the slime about them. The model says of
  each vertex how far along which limb it is (its second texture coordinates); `Anatomy` finds the
  joints from that and binds the mesh to them as it is laid, so shadows, the depth prepass and
  motion vectors are Bevy's own for a skinned mesh. `pose` (what every joint does at a moment, and
  the `Act`s it does now and then, each seat in its own time) and `drop_at` (a drop that gathers,
  stretches its thread and falls) have no Bevy systems in them. `limbs/wet.wesl` draws them wet: a
  film creeping down, and hard glints of the nearest lamps on it (`shine` says where they are).
  Still while the pieces are (`Graphics::still_pieces`).
- `src/scene.rs`: builds the environment chosen and takes the last one down: a sun for shadows
  and the sky's light (`EnvironmentMapLight`), and on every 3D camera SSAO, TAA (both need
  `Msaa::Off`), bloom on highlights only (`BloomOn`), depth of field focused by the orbit
  camera, and fog.
  A model is drawn node by node from a glTF file with no materials: **a part's material is a
  name the environment's file gives a look**, so textures go through `textures.rs`. **No two of
  its faces may lie in one plane over each other, looking the same way**: they flicker (a test
  of the sanctum's model says which do). Its lamps
  are point and spot lights, their shadows as *Graphics* chooses (`tune_sun`), a flame's
  wavering (`flicker`); what lies apart from the table is lit by the strongest light on it
  (`Environment::key_light`), so a card's picture is lit as the board is. A cushion is
  laid for each seat of the game. In the room the key light (and the room's window, turned to
  it) is beyond the board: what faces the player reflects the dim room, so dark polish stays
  dark. **One unit is one metre, and the table top is at y = 0 with its middle at the origin,
  whatever the environment**, so boards are their real size (this is what makes VR work later)
  and nothing on the table knows where it stands.
- `src/bowls.rs`: a bowl of each color a seat plays beside the board (one at its right hand,
  or one at each hand), for games whose appearance has `[bowls]`, placed by the board's own
  outline; `places` and `width_at` have no Bevy in them. A click on a bowl makes its choice (a
  stone of its color: `play::Choice`); the stone waits over the bowl and is carried to the cell
  it is placed on (`board::bowl_stones`).
- `src/supply.rs`: what each seat has left to place (the definition's `reserves` and each
  piece's `pool`; the position's counts; or, for a game whose rules are written in Go, the
  view's counter its look names, `[supply]`, taken with the choice it names), in a line along the board's side at the seat's right
  hand: a flat piece on its edge (or face up, where its look says `[supply] lie = "flat"`), a
  tall one upright. `pools`, `Stance` and `line` have no Bevy in them. A click on the player's
  own, found on a box of its model's size (`SimplifiedMesh`: Bevy's ray cast passes through a
  model's smallest triangles, in metres), takes its plain piece (`board::show_supply`); it waits
  over its place and is carried where it goes, as from a bowl (`board::bowl_stones`, whose
  sources are both). In an opening where seats place each other's pieces (`opening.owner`), the
  piece is shown in the other's color.
- `src/fences.rs`: the walls the view says stand between positions (`Position::walls`; Fendo's
  fences), drawn on the side two squares share; where one stands has no Bevy in it. A game whose
  look has `[fences]` has a bowl of them both seats take from, just off the board's side to the
  first seat's left where its supply leaves room (`bowl_place`) (`play::TakeUp`: a click takes
  one up, `Turn::take_up`; or it is taken up by itself once nothing else may follow,
  `Turn::auto_take`). It waits lifted over the bowl, the sides it may go on lit;
  the side nearest the pointer, or turned to with the wheel, is aimed at (`play::SideAim`,
  `board::fence_aim`: a see-through fence there), and a click on the board makes the choice
  that builds it there, and it is carried there (`board::show_fences`). Which choice builds on which side is the look's (`sides`): the API
  does not say.
- `src/tints.rs`: the positions the view tints with a key of the game's legend
  (`Position::tints`; Courtfall's terrain and its Eye), drawn as the look's `[tints]` say: a
  piece of the look laid there (a tile, `Stands::Fitted`, which what stands there stands on:
  `Kit::floor`), or a stamp of a material printed there; a key the look does not name is not
  drawn. And what both seats have still to place, counted in the view (`[stock]`, a draft's
  tiles: `Position::view_counts`), in a column of each kind beside the board to the first
  seat's left; a click on one takes it to place (`play::TakeToPlace`, `Turn::take_to_place`:
  lifted over its place in the stock, the hexes it may go on lit, the one under the pointer showing it
  see-through in place of its light (`board::TileGhost`), and a click on one makes the click and
  the tile's choice that follows it), and it is carried where it goes (`board::FromStock`).
  `Tinted`, `shown`, `stock` and `takes` have no Bevy in them; `board::show_tints` draws them.
  A tint whose look has a `glow` (format 29) glows the piece standing there in that paint, as
  a piece a click picks glows red (`board::glow_tinted`, `aura::Aura`'s `color`): the piece the
  move leads on, such as a line's head.
- `src/shifts.rs`, no Bevy: what the server's preview of the move being built has moved that no
  selection moves (a line of stones following its head), by pairing each piece gone with the
  nearest like piece new, each selection's preview from where the one before left them
  (`shifts::moved`). `board::show_turn` carries the position's own there, solid
  (`board::MovedOn`), or hides one taken off where it went (`board::SweptOff`);
  `board::bowl_stones` carries on one placed from a bowl (`board::ShownOn`). So what the player
  places next is placed on the board as it now stands.
- `src/badges.rs`: the badges the view marks positions with, keys of the game's legend
  (`Position::badges`: a structure the rules put on a position, and whose it is), drawn as the
  look's `[badges]` say: a piece of the look, nobody's; a key the look does not name is not
  drawn. Where a position's pieces stand side by side it is the first of their crowd
  (`Kit::crowded`: in the middle, the pieces round it, all as small together); where they are
  a stack it lies on the position, on a tint's tile, and the stack stands on it (`Kit::floor`).
  One with a place of its own there (`at` in the look, by position: a slot of the picture's) is
  neither: it lies in it at its full size, and the crowd is as without it (`badges::placed`).
  **One badge may be another piece on some positions** (`pieces` in the look, by position, format 85:
  `BadgeKit::piece_at`, the one place that says which): what only tells one structure from another, a
  number on its foot, is the look's.
  `laid` and `apart` have no Bevy in them; `board::show_badges` draws them (`BadgeAt`), each
  carried to where it stands as its crowd changes. **A badge's piece may carry one piece of
  its position** (the look's `carries`: whoever holds the structure): the one of the look's
  color whose kind the view names for the position, in a map of the view's that the look
  names (`Kit::carried_by`, `badges::carried`), stands on it in a crowd (`PieceAt::on_badge`:
  a model of its own, the one beside it standing for one fewer, `badges::without`). **Which
  piece that is is the game's, so the look says where the view says it**: nothing here reads
  a key of any game's view by name. **What the view marks a position with is
  one value** (`board::Marks`, tints and badges): `Kit::floor`, `Kit::put_on` and
  `Kit::crowded` take it, so nothing puts a piece down by the tints alone. **Kinds of one
  model** may differ only in what a part after the first is made of (one structure, lit for
  one seat or another): `dress_parts` goes by a piece's kind (`PieceAt`, `board::OfKind`), not
  by its mesh, wherever one says it.
- `src/move_tiles.rs`: a game played with move cards, for a game whose look has `[move_tiles]`:
  each card the view lists (`view`: those each seat holds and the one at the side, each its
  id, name, moves as its holder sees them, and its stamp's seat) is a tile of wood beside the
  board (`models/move_tile.glb`), the grid cut into it, its squares stamped in ink
  (`textures/stamp/square_albedo.png`), its name engraved (`coordinates::glyph_mesh`) and a
  seal in its stamp's seat's color. A seat's tiles in front of it, the side's at the right
  hand of the seat on impulse; a click on one makes the look's `choice` and its id
  (`play::Choice`), those that may be chosen glow, the one chosen is lifted, and they travel
  over the board as the cards change hands. `dealt`, `reach`, `stamps`, `grid`, `places` and
  `reaches` (what the camera frames, `board.rs`) have no Bevy in them; no card is named.
- `src/bag_tray.rs`: a tray the bag stands on, for a game whose look's `[bag]` has a `tray`
  (format 31): a model of the look's own beside the board where the bag would stand alone, the
  bag in its middle at the look's `bag_size`, a piece of each kind the bag holds lying in its
  socket (the look's `sockets`, in the model's metres), and how many of it the bag holds
  engraved beside it (`Position::view_supply_of`, the view's `supply`; `TrayCount`, cut again
  as it changes). `board.rs` lays it (`lay_tray`, `Kit::bag` the bag's mouth on it); `centred`
  has no Bevy systems in it. Which kinds, where, and what is carved between them, are the
  look's.
- `src/trays.rs`: a tray in front of each seat for a game that counts what each captures
  (`GameInfo.counters` with a `max`: a square for each capture wanted; the counts are the
  position's `reserves`). `grid`, `places` and `fill` have no Bevy in them: `fill` says which
  pieces that left the board each seat's rising count took (the server does not say). A game
  whose look has `[score]` keeps a seat's score the same way with its own pieces instead: a
  dot on the board's margin at its right hand for each point (`marks`; the view's counter and
  its `max`), each taking one of its pieces of the look's kind as they leave the board.
  `board::fill_trays` carries them there (`hand::Route`: a wait, straight up, across, and a
  sound of their own as they land: a point scored on a dot is cheered as a win is).
- `src/assets.rs`: every file of `assets/` (but the fonts), compiled in and loaded as
  `embedded://<path>`; a test checks the list against the folder. The private folder's files
  (`read_private`) are read at start-up and found by the same paths (`all`), never in place
  of ours. **No more than six threads run the systems** (`threads`): Bevy's transform workers never rest,
  and more of them filled every fast core (plan, decision 50). It also reads a model's
  height and its parts' names from the file's own JSON, and counts how many times each model is read (`ModelReads`). `src/textures.rs`: mipmaps for
  our JPEG textures when they load (Bevy 0.20 makes none), on the thread that reads each and never
  the main one (its `Loader` takes the place of Bevy's for PNG and JPEG). The files are made by the asset pipeline: **Blender 5.3 headless, run from scripts in
  `assets-src/`** (its README), on the host, never by hand; CC0 sources only, listed with their
  hashes. Look at its Cycles previews (`bash scripts/assets.sh previews`) and at the client's
  screenshot before calling an asset done. A face is seen from one side in the client and
  from both in Cycles: only the client's screenshot shows a card or a fence wound the wrong way.
- `src/appearance.rs`: per-game appearance files (`assets/appearance/*.toml`, by game id): each
  kind of piece's model, how it stands (`Stands`: a stone lies loose, a block square to the
  board but never quite, a piece with a face looks across it, a figure that says `front`
  (format 50) at the seat in front, whoever's it is), how large it is drawn against
  its model (`size`) and a material of its own if it
  has one, or two sides (`sides`, `up`: a disc light on one side and dark on the other, each
  seat's its own side up; `src/sides.rs`, no Bevy systems, which half is which and how one
  changing hands is turned over, `board::dress_sides` and `flip_pieces` drawing it); what a
  seat's pieces and goal edges are made of, a seat's paint in the panels (`seats.<color>.paint`), the picture on its
  card in the main screen (`[card.pictures]`), sounds of its own as it is played in place of every game's
  (`[sounds]`), parts of its model in materials of their own (`parts`: an engraving's paint,
  every seat's alike; or a seat's own for a part, `seats.<word>.parts`: a ring's trim, gold on
  one seat's and silver on another's; a part given neither is of the piece's own material;
  `board::dress_parts`), the piece a move of it leaves where it started
  (`leaves`: a disc dropped in a ring that moves on as the ring is picked up, and shown
  see-through in a ring the pointer is over; the server does not say), a wider margin (`[board] margin`, up to `MARGIN_MOST`), what the board itself is made of in place of its wood (`[board] material`: a slab of stone, `board::slab_material`), a chessboard's two
  materials (`[board] squares`), its inlaid
  border (`[board] border`), a material for the cells of a region the board names
  (`[board.regions]`: Fist's keep), and the piece
  what a move aims is shown as while it is built (`aimed`: the server does not say; without it nothing is shown where a move aims), the
  actions whose selections' positions are always lit, whatever the player's setting (`[play] lit`),
  and a mark of `[board.marks]` with a material and a thin ring of its own; and a board that is a picture with an
  area for each position (`[board] on = "areas"`, `[board.areas]`, format 7; `areas.rs`), lying sunk in a hollow of
  the slab where the look says (`[board.areas] sunk`, format 33: the picture, its areas and their pieces lower, a
  position with no area still on the top, `Kit::raised`), and how wide the picture's line between
  two areas is (`[board.areas] line`, format 45, in the canvas's units: the last move's band lies
  on it, as wide), and pictures over the picture (`[[board.areas.layers]]`, format 53: its names,
  its marks, each a material of the look's, see-through where its picture is, never picked,
  shown or hidden by label from *Game Options*, `board::LayerOf`), and areas that ice over
  (`[board.areas.ice]`, format 54, `ice.rs`: the view's badge that ices an area over, and the
  areas frosted along their rims until it does), and areas hung with spiders' webs
  (`[board.areas.webs]`, format 107, `webs.rs`: the view's badge for one that is), and areas that stand
  higher than the picture (`[board.areas.relief]`, format 86, `relief.rs`: by how much, and what their
  sides are made of), with a material seen between them in place of the picture where all of them do
  (`[board.areas] under`, format 88) and layers that lie on that, `between` the areas and not on them
  (format 107: a map's words beside its areas), and wormholes between those that touch though they lie apart
  (`[board.areas.links]`, format 88, `wormholes.rs`), and the same areas laid otherwise for a player who
  asks (`[board.other]`, format 89, `other_layout.rs`), and what stands on it that is no piece
  (`[board.areas.landmarks]`, format 91, `landmarks.rs`), and an area of it as a globe over it
  (`[board.areas.globe]`, format 95, `globe.rs`); and the pieces at one
  position side by side in place of a stack (`[board] gather = "crowd"`, `crowd_least`, format 8;
  `BoardLook::crowd`, `crowd.rs`); and a board of words before each seat (`[seat_boards]`,
  format 9; `seat_boards.rs`); and a status board of the seats (`[status]`, format 46;
  `status_board.rs`). A file is for the games that mean the same by a piece's id.
  **A look for a game holds for the games made from it with setup options** (`g~x`, Bingle's ADR 0028): an id nothing names
  whole is read as its base's, by `appearance::said_of`, the one place a look's game id is matched to a game's
  (`for_game`, a table of a look keyed by game id, a server's look, `session::hides`); never compare a game's id with a look's yourself.
  A game's name appears only there, never in shared code. The private folder's files are
  read the same way (`Appearances::all`), and say which private games are shown
  (`private_games`); with `BINGLE3D_PRIVATE_DIR` set, `cargo test` checks them too.
- `src/areas.rs`: a board that is a picture with areas of any outline (a map), as geometry with
  no systems and no game in it: how the picture's own units lie on the table (`Canvas`: the
  look's `size` and `canvas`, y towards the first seat), whether an area holds a point
  (`holds`), an outline cut into triangles (`triangles`, ear clipping, so a hollow one is cut
  as it is; `sound` says whether one can be), the flat mesh a click on an area is found on
  (`flat`), the picture's own mesh (`picture`), an outline drawn in for its light (`inset`),
  the room round a point (`room`), and where positions with no area go (`spare`). **A click on
  an area is a click on its mesh**: keep `flat` and `holds` saying the same (a test does).
- `src/crowd.rs`: several pieces at one position standing side by side, for a game whose look
  says `[board] gather = "crowd"`, as arithmetic with no systems and no game in it: the pieces
  of one kind and color as one model (`groups`: one color's together in the seats' order, the
  largest first, the same however the server lists them) and where each stands in the room
  the position has (`stand`: a coil centred on the middle, full size while it fits, then all
  smaller together down to the look's least, then beyond the room, never overlapping).
  `src/counts.rs`: a number floating over something that stands for several (`Counted`, which
  the board puts on such a model): a plate and figures of the engraving atlas
  (`coordinates::upright`), kept over it wherever it is carried, turned to the camera that
  draws it (by render layer; a headset's eye first), unlit, never picked. It knows nothing
  of boards.
- `src/tags.rs`: a few figures floating before the foot of something (`Tagged`, which the board puts on
  a badge's piece whose look has `labels` for the position, format 81: `Kit::tagged`): pale with a dark
  line round them, on the side of whoever looks (`towards`), turned to them and never picked. It knows
  nothing of boards. A dash, which the glyph atlas lacks, is a bar of its own (`coordinates::range`
  sets the line). `sound`, `towards` and `range` have no Bevy systems in them.
- `src/seat_boards.rs`: a board of words lying before each seat (a player board), for a game
  whose look has `[seat_boards]`: a band in the seat's paint, the seat's label (the server's)
  and the look's own lines, engraved (`coordinates::words`, `lying`). Where they lie
  (`places`: beyond the game's board and what lies beside it, no two meeting), how far they
  reach for the camera (`reach`) and what one says where (`sheet`) have no Bevy systems and
  no game in them; `spawn` draws them for `board.rs`, which adds them to `BesideBoard`. It
  only shows: nothing of it is `Pickable`.
- `src/seating.rs`: who sits where round a board (`Seating`, no Bevy): the first seat in
  front, on the player's side, or, where the look says `[board] front = "viewer"` (format 41),
  the seat this client plays (of several, the first; a spectator's, the first seat), the others
  round the table from it in the order of play, the way the clock goes (`clockwise`), so that they sit as
  a wheel that turns with the clock names them (with the first seat in front, the other way, as the board
  has their sides); the board itself does not turn. **Whatever lays
  something for a seat lays it at the seat's place** (`Seating::place`, `sat`: the seats as they
  sit), never at its index among the game's seats; the board is built again when the seat in
  front changes.
- `src/emblems.rs`: a seat's emblem set into the board's margin on its side, for a game whose
  look has `[emblems]` (format 21): a piece of the look sunk into the board (`base`, `sunk`),
  the seat's own piece in the middle of it (`piece`, at the base's `rests_at`), both `size`
  times what they are on the board; `board.rs` lays them (an `Emblem` node that is not scaled,
  its pieces under it with `OfKind`, so `dress_parts` and the outlines reach them). **Each
  seat's group lies square to a side of the margin** (`places`: its emblem and what lies
  beside it, the box `board::emblem_group` makes of its base, the look's `reach` and the slab
  and tallies whose middle is in the margin), read from outside that side, wholly within
  the margin there and clear of the side's ends, never askew across a corner or off the slab.
  The seats are shared among the sides in the order they sit (`share`: each to the side whose
  way out is nearest its own, of two as near the longer, then the one further round; a side
  too short for its seats passes the one at an end on to the next side, and one too short for
  any at full size, a corner cut off a board or a narrow board's end, holds none), several on
  one side spread along it in that order, and where no side has room every seat's group is
  smaller alike (`Place::scale`, which `board::Beside` carries). While it
  is a seat's impulse and the game is played (`lit_seat`), `light` gives its emblem a
  `highlight::Beacon` in the seat's paint and takes it off the others: whose turn it is, read
  off the board's edge. `places`, `share`, `stand` and `lit_seat` have no Bevy systems in
  them. They only show: nothing of them is `Pickable`.
- `src/wheels.rs`: a choice among orders the seats may play in, shown as wheels, for a game
  whose look has `[wheels]` (format 22): while every choice the turn offers is one of the
  look's and no click on the board is, the window is darkened and a wheel for each stands side
  by side over it, a piece of the look with each seat's piece lying on it in the order the view
  lists for that choice (`Position::view_seats`), the first at the top, the way round the look
  says. A choice of one of the seats (`[wheels.picks]`, format 61: which color each choice names)
  is shown the same way, as the piece of each such seat's emblem, lit in its paint.
  A click on one makes its choice, and sends the move where that is the whole of it
  (`Turn::end_with`); *Look at the table first* takes them away for the turn. The wheels are
  pieces of the board's kit, laid by `board::show_spread`, and shown by `spread.rs`. `read`,
  `places` and `fit` have no Bevy systems in them. **Which way a wheel runs, and what shows
  it, is the look's**: nothing here reads a choice's name. **In a headset nothing is spread for them**
  (`OnSlate`): `src/wheel_slate.rs` has each as a round button of stone (`models/wheel_button.glb`) on a slate
  in the air over the action buttons, in the place of `slab_tooltip.rs`'s, which keeps away meanwhile, as the
  choice does from the panel. It lays the buttons and a `Dish` in each, `board::fill_dishes` the wheel's pieces
  in that, and a press is a `spread::Picked`, which `wheels.rs` hears as ever. `lay` has no Bevy systems in it.
- `src/action_tray.rs`: choices shown as pieces floating in a row along the window's bottom,
  for a game whose look has `[action_tray]` (format 30): each of the look's choices the turn
  offers, left to right in the look's order, as `count` of its `piece` in the seat's color,
  grouped (side by side, a triangle, a square: `board::tray_group`). The table is not darkened
  and stays free to turn, pan and click: only the pieces take the pointer. The one pointed at
  glows in the seat's paint (round its body: `aura::Aura`'s `inlays`) and grows; a click makes
  its choice and sends the move where that is the whole of it (`Turn::end_with`). The game's
  panel offers no button for a choice the tray shows (`shows`). A spread of `spread.rs` in its
  tray style (`Spread::tray`), laid by `board::lay_action_tray`; `read` has no Bevy in it.
  **What a choice means is the server's, and what shows it the look's**: nothing here reads one.
- `src/spread.rs`: things of the table shown large over the darkened window, side by side,
  to be looked at or chosen among: the wheels, a pile of `tallies.rs`, a slab of `slates.rs`,
  the tablets a choice offers, or the action tray (`tray`: along the bottom, not darkened, the
  root letting the pointer through to the table, the one pointed at glowing: `Glow`). **It knows none of them**:
  whoever has something to show says so in `Open` (its words, how many, the paint the one
  pointed at is lit in, a button to leave by or `any_click_ends`), the board lays the things
  on a `Stage` under itself on a render layer of their own (`LAYER`; a `Model` for each; the
  stage's `wide` makes each share wider than deep, for a slab;
  `board::show_spread`), a camera here draws that into a see-through picture
  (`scene::light_overlay`) shown over the scrim, and the pointer over one lifts it and lights
  the ground under it. An item whose label is already on it (`on_it`) has no words under it;
  the card of words still says them. What the player did comes back as `Picked` and `Left`,
  with the opener's name. One at a time: whoever opens one runs in `Waited` or after it, before
  `Draw`, and the wheels come first. `centre` and `tile` have no Bevy systems in them.
- `src/first.rs`: a piece on the board's rim beside the emblem of the seat that plays first, pointing to whoever
  plays next, for a game whose look has `[first]` (format 105) and `[emblems]`: the seat and the way round are the
  view's (`FirstLook::view`, `way`; `said`), its place beside each emblem the board's (`Marker::beside`,
  `board::beside_first`), and as either changes it is carried over the board or turned where it stands
  (`carried`). Which hand of a seat the next one sits at is `Seating::clockwise`'s. It is laid with the board, unseen
  until the view names a seat. `said`, `Marker::stands` and `carried` have no Bevy systems in them.
- `src/tallies.rs`: what each seat has, counted on the table beside its emblem, for a game
  whose look has `[tallies]` (format 23) and `[emblems]`: a counter of the view
  (`Position::view_count`) as a piece and its number engraved in the board beside it (the
  coordinates' cut, `coordinates::lying`, tinted by the look's `cut`; `figures` sets a number
  from where it begins, and `count` cuts it again as it changes: `Cut`; with the look's
  `rim`, a line round it in the seat's paint made light, the same mesh drawn under the cut
  in the glyphs' rims: `Rim`, `coordinates::rim_image`), or as a pile, that many of a piece in stacks side by side, each piece a
  little askew (`lies`). Where they lie is said from the emblem's middle as its seat sees it
  (`board::Beside`), on the board or, past its edge, on the table. **A pile whose pieces the
  view says the worth of** (`[[tallies.piles]] values`: `Position::view_seat_numbers`, which
  a server lists only for the seat that may know) is looked at with a click on it: its
  pieces spread over the darkened window (`spread.rs`), each the piece the look gives its
  worth (`faces`, else the pile's own with the number under it), and any click puts them
  back; in a headset they are brought through the air instead (`Aloft`, `tokens_aloft.rs`), those that
  still count alone (`Heap::brought`). **Pieces a seat has turned face up** (`shown`: a list the view gives everybody) lie
  in the pile as their worths' pieces, first and in stacks of their own (`Heap`, `heap`,
  `Heap::laid`), and anybody's click looks at them; a seat's own look has those it still
  holds first, and each says which it is (`Heap::lies`: the look's `turned` for one face up), the
  heading what those still face down come to (`sum`, format 78). The board lays the pieces (`board::lay_tallies`, `show_tallies`, `lay_looked`);
  `figures`, `lies`, `heap`, `worths`, `faces`, `Heap` and `within` have no Bevy systems in them. **Which counters,
  and what stands for them, is the look's**: nothing here reads a counter's name.
- `src/slates.rs`: a slab beside each seat's emblem with places cut in it, for a game whose
  look has `[slates]` (format 25) and `[emblems]`: in each place the view's words for it
  (`Position::view_sockets`), and where the view says, a tablet lying in it, its rim in the
  paint of the color the view gives it and its title and words on its face. A click on a slab
  shows it large to anybody (`spread.rs`, any click puts it back). **What lies on a tablet** (the view's `on`: a piece and its color, format 105) stands on it, as large as the
  tablet has room for (`board::on_a_tablet`), on the table and wherever the slab is looked at. **A place that makes a
  choice**: where the view names the choices a place stands for (`Socket::choices`: a
  requirement taken as an action, the ability of the tablet lying in it) and the turn offers
  one next (`choosable`), the place of the player's own slab is lit (`Lamp`, `highlight::Lit`,
  on the table and on the slab looked at), and a click within it (`within` its outline; on the
  slab looked at, through `spread::ray`) makes that choice, or offers several as tablets
  (`Among`); anywhere else on a slab it looks. **In a headset a slab is picked up instead** (`ByHand`,
  `src/slates/in_hand.rs`): all of it is a `grasp::Handhold`, the grip has it from beside it or from afar, it turns to
  the player in the hand, the other hand draws it larger by its edges and corners (`Pull`, `sizes`), and let go of
  anywhere it goes back to where it lies, as large as it was. Off the table its words are shown from a larger
  picture, once that is written (`sharpen`, `Inscriptions::sharper`). It is moved only as it is drawn (`carry` in
  `PostUpdate`, `put_back` in `First`), so whatever reads where a slab lies in `Update` reads that; a click there
  makes a place's choice and shows nothing. `Hold`, `reads`, `corner`, `way`, `sizes` and `between` have no Bevy
  systems in them. **A tablet clicked sends the move once it is
  whole** (`Turn::send_with`): at once where its choice is all of it, else once the player has
  made the rest (where, whom); and a place's choices are never taken for the player because
  they are all the turn offers (the turn's `keep`, `slates::choices`). **Tablets a choice offers**
  (the look's `offered`: `Position::view_tablets`, by the value of the action each is chosen
  with), while they are all the turn offers and no click on the board is, stand large over the
  window; a click on one makes its choice and sends the move once it is whole
  (`play::send_with`), and *Look at the table first* takes them away for the turn. The board
  lays the slab and its places (`board::lay_slate`, `show_slates`, which lays a place again
  only when what it holds changes: `Holds`) and what is spread (`lay_slates`, each turned
  about x by `spread::TILT` to face the camera). `offers` and `words_mesh` have no Bevy
  systems in them. **What a place or a tablet means is the view's**: nothing here reads one.
- `src/captives.rs`: what each seat has captured, as lights round its emblem, for a game whose look
  has `[captives]` (format 28; its `lights`, format 94) and `[emblems]`: one for each piece that one
  of the seat's details of kind `pieces` holds (`Position::view_detail_pieces`, by its id), in the
  paint of the color it was taken from, on the places the look says stand round the emblem's base (the
  studs of a dais), then between them (`place`). One that comes kindles, one that goes dies down, and
  the others stay where they are (`settled`). The board hangs the node they stand on over the base, in
  its model's own metres (`board::hang_lamps`, `Lamps`); they only show. **On a seat's card each of its
  own pieces has the emblem of whoever holds one, for each held** (`captors`, `card_sheet::Captor`,
  `card::draw_captors`), by the same detail. The pen that lay beside the emblem before (`pen`, `at`,
  `floor`, `room`) is still read in a look, and nothing is made of it. `held`, `captors`, `settled`,
  `place` and `kindled` have no Bevy systems in them.
- `src/reactions.rs`: when the player's seat is asked about what it may do on another's turn
  (`GET` and `PUT …/reactions`), read as *Game Options* opens and changed there. A change shows at
  once; an answer that does not know of one still on its way is set aside (`Reactions::arrived`).
- `src/crest_wait.rs`: what moves in the crests of the status board and the action panel while a
  move is on its way to the server, for a look with `[waiting]` (format 71).
- `src/track.rs`: a track cut into the board's margin, for a game whose look has `[track]`
  (format 35): a round space sunk into the slab for each number of a view's list
  (`Position::view_numbers`), the number engraved on its floor (with a rim, `tallies::Rim`),
  and one more past them with the look's `end` piece lying in it. `row` finds where: along a
  side of the margin, in the longest stretch what lies round the seats' emblems leaves free
  (each seat's group, `emblems::places`), the far side first, the first space at the left as
  the player's side sees it, smaller where it must be; with the
  look's `corner` (format 39), round the corner with the most room, in an arc about it, each
  space as far from the last (`round_corner`), along a side where no corner is free. With the look's
  `zigzag` (format 104) the spaces lie in two lanes by turns, as far apart as the flat of the margin has
  room for (`lanes`), each the gap from every other (`Bend::staggered`), so the row is much shorter. The board
  lays it (`board::lay_track`) last, then the slab's top, cut round its spaces and the
  picture's hollow (`slab::top_with_holes`, ear clipping); `mark` puts the marker, a dark
  `highlight::Beacon` in the look's paint, on the `Space` the view says. Nothing of it is
  `Pickable`; `row` has no Bevy systems in it.
- `src/inscriptions.rs`: words written on things on the table, in the interface's typeface,
  any length and any letters (the engraved glyphs of `coordinates.rs` are figures and small
  letters): a camera draws a node of the words into an image for a few frames and goes, a few
  a frame (`AT_ONCE`), and the image is kept (`Inscriptions::picture`), with the material that
  shows it, by the inscription (`Inscriptions::material`). `fit` reckons the title's size and
  the words' from how many characters there are, and once laid out they are made as large
  again as the room they took allows (`refit`, `REFITS`), so long words fill the face too.
  **Shown by a material of ours** (`WordsMaterial`, `inscriptions/words.wesl`: a
  `StandardMaterial` in the ink, matt, lit as what it lies on), whose shader takes the mean of
  a grid of samples of the picture across each pixel: the picture has no mipmaps (it is drawn
  into), and one sample of it, drawn smaller than it is, broke the letters into grey specks.
  So the words looked at are written larger than they are seen (`board::WORDS_LOOKED_AT`).
  `fit` and `refit` have no Bevy systems in them.
- `src/board.rs`: the watched game's board and pieces, from the game definition's board kind and
  layout coordinates and the position's cells; names no game. Each kind of piece is its
  appearance's model, or the generic stone: stood by the model's foot, and what is on it in a
  stack raised by the model's height (`assets::model_span` reads both from the file, so nothing
  else says how tall a model is), or by its look's `rests_at` where that is less (a cup a ball
  sits in: `PieceKit::rests`, which every stack, pile and piece put on another reads). A look
  may say how large a piece is against its model (`size`, 0.3 to 3: `PieceLook::scale`, the one
  reading of it): **every number `PieceKit` keeps is the piece's as drawn, its size in it, and
  whatever puts a piece somewhere scales it by `Kit::drawn`**; never read a model's own
  numbers for a piece, or scale by `Kit::scale` alone. **The way a piece looks is
  `Kit::facing_of`'s**: across the board from its seat's side, or, one whose look says
  `stands = "front"`, towards the player's side of the table (`FRONT`, +z, where the seat in
  front sits whoever it is: every such piece the same way, not turned to a point), give or
  take a little; so wherever it stands (a stack, a crowd, a badge, a tray, a supply, an emblem) and as it is carried, rises or leaves. What is spread over
  the window faces the camera, whatever its look says. The board is one slab
  (`src/slab.rs`: its outline, rounded rim, a hollow cut into its top (`top_around`, `hollow`; its lip rounded, `rounded_hollow`, as round as the rim, which a look's `[board] round` sets (format 36); several, `top_with_holes`), grid lines, and the shading of a goal's cells,
  geometry with no systems) with the cells cut into it (a slab for each board of a game on
  several side by side, the API's `boards`: Alice chess's two, set apart by `Layout::of`, all
  else keeping clear of the whole), or, for a game whose appearance says
  `on = "points"` (`Surface`), lines cut into it and the pieces on their crossings, or for
  `on = "table"` no board at all: the cells unseen on the table, raised to the top of what
  stands on them (`raise_cells`), the camera and the supply kept to the middle (`table_frame`), or for
  `on = "areas"` a picture on the slab and an area of any outline for each position (`Surface::Areas`:
  as large as the look lays it, its pieces their models' size, each polygon of an area an entity with
  the position's id, a position with no area a round space beyond the picture). **Where a position
  is on the table is `Layout::of`'s to say, with the game's look**; the board keeps the layout it
  was built with (`Kit::layout`), which its systems read: never lay a board's positions out
  without its look. Where the look gathers a position's pieces as a crowd (`Kit::crowd`), a
  `PieceAt` is a model that stands for those of its kind and color there (`many`, its `layer`
  the last of them, `aside` and `small` where and how large it stands), `Kit::rest_of` is where
  it rests, one that is still there after a change is moved, not made again
  (`stays_in_crowd`), and **whatever the move being built puts on what is at a position goes
  through `Kit::put_on`**, which stands it on a stack: never add `stack_height` to a floor
  yourself. On a crowd it stands where it will once the move is played: the position is laid
  out with it among its pieces (`crowd_cells`, `Kit::crowd_coming`), so those there make room
  as the pointer comes over it (`make_room`) and nothing moves when the move is sent. `BoardWood` is its wood, chosen on the escape menu's
  *Game Options* (`src/wood_choice.rs`, for the run), and the materials made of it are built again
  when it changes.
  `src/look.rs`: generic defaults for how things look (a seat's paint in the standard look, the woods, the stone),
  and `MaterialSpec`, a material as data (its `wood` may be `board`, the board's, or `contrast`,
  one that stands out against it: an inlay; `metallic` makes it a metal; `shading` draws it toon, unlit, as a flame, as an engine at work, or as a rift, `toon.rs`, `flame.rs`, `engine.rs` and `rift.rs`; `waves` has its water swell, shine and break on its shores, `waves.rs`; `space` makes it a window on outer space, `space.rs`; `wind` has a light wind blow over it now and then, `wind.rs`); a wooden mesh needs texture coordinates in metres
  (`world_uvs`). Do not read `shape`, `style` or other fields ADR 0124 moves to `web.yaml`: they
  are leaving the API. Each seat's `connect` goals are found along their regions' outer sides
  (`goal_strips`): the rim there is stained, and the cells shaded, in its color; a goal every
  seat shares (Tak's roads) is nobody's to color, and is not marked. The board also
  marks the positions a click would be taken on `highlight::Lit` (always while a piece is in
  hand, and where the look says `[play] asked`, whenever a click on a position is all the turn
  can go on by: `Turn::asks_for_a_position`), each with its `Outline`, and shows the
  move being built: what it places as see-through pieces (solid once the move is sent), and a
  piece it moves held over its space or carried to where it goes. Under the pointer it shows only
  what a click there would put there (`Turn::arriving_by_click`), never what could move there
  from elsewhere; nothing at all for an action the look says is `unseen` (`[action_panel]`, format
  78). A piece that goes onto a badge's piece where it stands, or steps off it
  (`LegalSelection::stays`), is drawn so at once, solid, by the preview's badges
  (`Marks::during`); and one that takes a badge's piece by coming to its position, moved or put
  there, is drawn on it, as see-through as it is anywhere until the move is sent. **Anything in hand is lifted
  over where it came from and bobs there, and the pointer stays as it is; a click never puts
  anything under the pointer** (plan, 2026-11-27): what a move aims (Amazons' arrow) is only
  shown see-through where it would land. `src/hand.rs` moves them every frame (a piece held
  bobs; one put down goes across, then is lowered: `travel`); `hand::Held`, something under the
  pointer in place of the pointer itself, waiting over the board's edge where the pointer is
  beyond it (`hand::within`, `BoardEdge`), is what a drag holds (`board::hold_dragged`: the
  piece in hand, out of picking's way while it is held). Where every click
  places one stone (Go, Hex, Othello: `Turn::auto_hand`), the stone waits over its bowl by
  itself and is carried from there to where it is placed; with no bowl, nothing is held. The pointer's place is read
  from a board's `Spot`s and from anything marked `hand::Surface` (a card, the cloth).
- `src/cursor.rs`: the pointer, which is the client's own: the system's cursor is never shown
  over the window. An arrowhead of brushed metal, a picture the pipeline makes
  (`assets-src/blender/pointer.py`, its shape Sculta's), shown at the pointer over every panel with
  its tip the hot spot (`HOT`, tested against the picture). **It is the same whatever it is over
  and in every game** (plan, decision 38): it does not change with what a click would do, not even
  over a field that takes typing, and a look has no say in it. Whether a click on the table would
  do something is still the table's to say, for the free camera and a controller's ring: a system
  in `cursor::Sense` reads `Under` and writes `Takes` (`play::click_takes` for the board,
  `card_table`'s for cards), deciding as its click would. Hidden while anything is held under the
  pointer (`hand::Held`: only what a drag holds), but over the interface (never by whether the
  pointer is on the board, which flickers from cell to cell), and not added in a headset.
- `src/patience.rs`: a patience (Bingle's ADR 0122), which any game may declare
  (`patience::plays`: it has cards and actions of the kind `patience`): the vocabulary's piles
  by their zones (`t1`…, `f1`…, `c1`…, `stock`, `waste`, `done`), its gestures (`from-t3-2`,
  `to-t5`, `to-f`; the waste is `w`), where each pile lies on the table (`Layout`: a row of
  the stock, waste and free cells left and the foundations right, beyond the columns, which
  fan towards the player), which gesture a click makes (`click`), and the foundation a card
  goes home to when the view lists the suits (`home`). No Bevy systems in it.
  `src/card_layout.rs`: where a card game's piles lie and each card of a pile (`Layout`:
  squared, fanned, or down towards the player); a patience's from its vocabulary, any other
  game's where its look puts them (`Layout::placed`), and a game of several seats' round the
  table (`Layout::seated`): a zone each seat has in front of its seat, on the seat's own
  terms (`seat_turn`, `from_seat`: the viewer's seat on the player's side, play going left),
  a hand `Held` (the viewer's fanned up to them, another's standing in the air, its back to
  the table), a trick `Played` (each card towards who played it) and a `Row`.
  `src/hand_strip.rs`: the player's own hand drawn flat along the bottom of the window
  instead (not in a headset), between the game's panel and the column on the right
  (`side::clear_of`), from `HandStrip`, which `card_table` fills with the cards that have
  come to rest at the near edge of the table (`Layout::lay_strip`), unseen there; a card that
  may be played is a button. `src/test_hand.rs`: `--test-hand N`, a made-up game of three
  seats with N cards in the player's hand and no server, to look at it; with `--test-deal`
  the same game at its start, dealt from frame 60, time going on a thirtieth of a second a
  frame in a scripted run. `src/deal.rs`: a deck shuffled and dealt, for any card game, with
  no Bevy systems in it: the riffle (`Deck::riffle`, every card face down), the order of a
  deal round the piles (`rank`, `order`) and its pace (`step`: two seconds at the most), and
  `Dealing`, the one under way. `card_table` shows them at a start seen (`deal_start`: the
  deck at the look's `[dealing] deck`, the stock, an empty pile or the middle, `deck_of`) and
  where one move carries several cards from one pile to several (`dealt_from`); `run_deal`
  moves the cards of the shuffle (after the hand's carrying) and sets each off; a press, or
  the next position, ends it at once (`cut_deal`), and that press's click is nobody's
  (`Dealing::holds_clicks`).
  `src/card_table.rs`: a card game's cards on a cloth in place of its board (`warm_cards` keeps a
  card too small to see in the scene so the pipelines a card draws with are compiled before a table
  is laid: Bevy compiles on first use, and until it is done the depth prepass's cards leave the clear
  color showing, black; the board stands
  aside: `sync_board`), for a patience or a game whose look has `[cards]` (`on_table`), from
  the position's card zones (`Position::card_zones`: a declared game's own, else the view's
  `table`) and the faces of the usual deck (`props::standard_face`). A game laid by its look
  plays by the choice its look gives each pile (`look_click`), or, round a table of several seats, by a click on a card of the
  player's hand (`[cards] play`, `card_choice`: the cards that may be played stand out of the
  fan, `stand_out`), the trick's cards laid towards who played them by the view's captions
  (`caption_seat`), a pile shown `unless` another has cards (`piles`), seen from the seat
  this client plays (`viewer`). Choices made `together` (a
  rack's pins) are chosen in any order, kept by the client (`Together`) and hover; the piles
  that would play exactly them (the balls) glow, and a click there sends the move's gestures
  in the server's order (`throw`, `Turn::enter_all`). In a patience, a click on a card a move starts with lifts it and
  those on it: they hover over their pile, the pointer staying as it is (an anchor they would
  follow under the pointer is `hand::Held` only for a drag); the piles they may go on glow, the one under the
  pointer shows them see-through where they would land, and a click there plays the move at
  once (`Turn::clicks_only`). Or they are dragged, by `drag.rs`'s mechanism: a press on a
  card or a pile's place is a `drag::CardPress` (`on_press`, `follow_cards`), the pointer
  leaving it lifts what a click would and holds the anchor under the pointer (`hold_cards`),
  let go over a pile a click would put them on it is that click (`click_pile`, the one
  function for a click there, which every click on a patience's cards is), anywhere else the
  turn is as it was. **A headset's hand takes hold of the same cards** (`offer_to_hands`, `pick_up`: a `CardPress` that is
  `grasped`, so a drag from the start; `seen_of` is the strip of one a hand reaches for, `Rim` what the one it would take
  has round it): in a patience as a drag, and of the player's own hand one that may be played now, which is played by
  being put down well out of the fan and over the cloth (`puts_down`; `LandingMark` glows where it will lie, and
  `PlayedByHand` keeps it there while the move is sent). A card's root has a `grasp::Ground` in place of a board's
  `Footing`. Cards go where the position puts them by `hand::Carry::Put`,
  one after another, turned over on the way when they were face down where they came from.
  **A finished trick is held** (`Holding`, `hold_trick`, `keep_trick`; Bingle's ADR 0182, API 1.45):
  when the position one move on has a view zone with `from` whose cards differ from the zone's in the
  position before (`Position::finished_tricks`, `finished_now`), `with_hold` draws them in `from`'s
  place, nowhere else, the card that took them (`taken_by`, found by its caption: `taker_card`)
  lifted with a glow (`TakenMark`). It ends when the next move is shown, after the pace's impulse
  gap (`net::hold_gap`), or on a click or a key; never with *At once*, at a table the pace does not
  govern, on a table just opened or read again (anything but one move on), or where the layout has
  no place for `from`. No zone's name and no caption's mark is read.
- `src/choice_grid.rs`: the view's board of choices (lines of boxes), for a game whose look
  has `[grid]`: a board of wood on the table, a tile for each box with the look's picture for
  it; a click on a box makes its choice, a box a seat crossed has that seat's small marker on
  it (carried there from the seat's own), a box out of the game is covered, the one left on a
  line is rimmed. A box that may be crossed is lit while the pointer is over it
  (`light`); the pointer over a box or a line's head shows the card of
  words, what the view says it means (`explain`: its `label` and `hint`). `read`,
  `places` and `words` have no Bevy in them.
- `src/words_card.rs`: the card of words beside the pointer, one for whoever knows what the pointer
  is over: a system in `Say` puts its words in `Saying` each frame they are to be shown. Never
  picked; kept inside the window (`card_at`), and clear of what `Words::over` says it stands over
  (`card_over`: the action panel's words, over the whole panel). Drawn on a plate of the look's
  while one is given (`WordsPlate`, which a status board's card lends it). `Words::order` is a row of
  marks under the heading, pictures or dots of paint (`Mark`).
- `src/piece_words.rs`: a piece's words on that card, once the pointer has rested half a second on
  a piece on the board or on the player's own supply (`board::Supplies`), in a game where two kinds
  of piece or more have `rules`: the label, the height of a stack (what is in it, when the pieces
  differ, each color with its dot), the rules, the position's tint (`GameInfo::display`). **The
  page's words and order (Bingle's `docs/ui.md`), kept the same.** It describes the position drawn
  (`Table::state`, also while looking back), the top piece only, and nothing of a position the
  move being built has to do with (`Turn::concerns`), of a board of areas or of crowds. Not while a
  button is down, nor in a headset. `on_board`, `in_supply` and `Rested` have no Bevy systems in them.
- `src/seat_markers.rs`: a piece that stands for each seat in front of it, for a game whose
  look has `[markers]` (`Marker`, dressed by `dress` wherever one is put): of its side's
  material once the view puts seats on sides, the look's `seat_parts` in its seat's color, a
  ring round the one the view names. Clicks on them make the choices that name seats (a team
  picked by its members: `choices`, `click`, no Bevy in them; those chosen so far are
  `Picked`, kept by the client).
- `src/sounds.rs`: the sounds a seat makes as it plays (a piece picked up, set down or
  captured, the move sent, the game won or lost) and the game's big moments (a piece taken off
  the board where no tray keeps it, a battle's die landing, a piece rising out of a portal), the
  same for every game (`Cue::default_file`) unless its
  appearance gives others (`[sounds]`). `cues`, `taken`, `captured` and `ended`
  read them from the turn's and the table's changes, with no Bevy in them; a carried piece sounds as it lands (`hand.rs`), a die as it lands (`battle.rs`), a piece as it starts up out of a portal (`board::rise_pieces`). **A piece that
  went from one position to another** is heard where the look has `moves` (format 105), whoever moved it and however
  it is shown, once for a move: the turn's own as it is put there, another seat's as it sets out (`travel.rs`),
  and those nothing carries (several at once) as the position shows them there (`went`). **A piece its captor keeps**
  (`[captives]`) is heard as `capture`, not as `taken`. A piece's own `sounds`
  (format 105) are heard as it plays the clip of the same moment (`board::play_moments`, `Own`), once however many
  play it. The files are synthesised
  by `assets-src/sounds/sounds.py` (Python's standard library and ffmpeg, on the host), never
  recorded. `--no-audio-devices` leaves Bevy's audio out, so no speaker is opened; **which sounds a run would
  have made is in its log** (`RUST_LOG=bingle_3d::sounds=debug`), the way to check one without listening.
- `src/ambience.rs`: a place's ambience, the environment's `ambience`: a quiet loop played
  for as long as the table stands there, crossfaded as the place changes (`step`, `FADE`), at
  the player's level (*Settings*' *Ambience*, `Level`: off, quiet, on; `ambience` in
  `config.toml`, quiet by default). The loops are cut by `assets-src/sounds/ambience.py` from
  CC0 recordings listed in `assets-src/sources.toml` (fetched and checked by SHA-256 as the
  scanned textures are), each crossfaded into its own start so it has no seam, about -35 dBFS
  RMS with its peaks under -20: well under the effects. A test decodes each as the client does
  and checks its seam and its level. **An agent cannot listen: measure, and ask for a listen.**
- `src/music.rs`: a place's music, the environment's `music`: a piece played over and over for as
  long as the table stands there, faded as the ambience is (`ambience::step`), unless the player has it
  off (*Settings*' *Music*, `MusicOn`, `music` in `config.toml`, on by default), at their volume
  (`MusicVolume`, `music_volume`, 0 to 100, 50 by default), which is heard at once and never faded. **A
  piece is minutes long, so it is decoded as it is played** (`Track`, `Endless`): never play one with
  `PlaybackSettings::LOOP`, which keeps all it has decoded. The pieces are composed and synthesised by
  `assets-src/sounds/music.py` (numpy), on a buffer whose end runs on into its start; a test
  decodes each as the client does and checks its level and its seam. A place's music is held to no
  limit of a downloaded sound's (`downloads/check.rs`): no server sends one.
  `src/escape_menu/volume.rs` is the volume's row, a slider between two buttons. **What a page's
  slider changes must not draw that page again** (`SettingsShown` leaves the volume out, `redraw`
  waits while it is dragged): the one being dragged would be gone. It changes its row in place
  instead (`draw`), and the volume is written to `config.toml` once let go of (`keep`).
- `src/props.rs`: a playing card, a die, and a two-sided disc and its ring, as the pipeline
  makes them: a model's parts by name (a card's `face`, `back` and `edge`; a disc's `light` and
  `dark`; a ring's `piece` and `trim`), a card turned over, a die turned to show a number (and
  the blank die, `DIE_BLANK`, where a battle's look pictures its sides: `die_picture`, the
  picture of a side on its flat, `[battle] pictures` drawn by `battle.rs`), a disc showing either side,
  and the picture on the face of a card of the usual deck, found by its suit's symbol and its
  rank's label (`standard_face`; the usual 52, and `1`, `11`, `12` and `13` for a deck
  numbered to thirteen, are the pipeline's, `card_faces.py`).
  A patience's cards are drawn with them (`card_table.rs`); no game's dice, discs or rings yet. `src/showcase.rs`: `--showcase`, every
  piece model the appearance files name, with discs and rings, cards and dice, a knight in each way light may
  fall on a material (lit, toon, unlit, and toon with a line round it), the rigged pawn standing
  and arriving (the arriving one lined), a look's piece
  with `clips` standing as it would on a board, laid out to look at, and the
  tallest piece passing between two portals over and over (`pass_on`; in a run a script limits, time goes on a
  thirtieth of a second a frame); it names no game either.
- `src/play.rs`: playing a seat (Enter plays, Backspace or a right-click goes back; Esc is the
  escape menu's).
  `Turn` is the move being built from the server's legal selections, narrowed by gestures, with no Bevy in it
  (`in_hand` is a piece taken to place; `may_end` a move a one-seat game may send part of;
  `stack_moves` a stack picked up, by its gestures: a position, a count, a position for each
  piece dropped; a stack clicked is taken whole; `lifted` the piece every click moves, where
  its selections do not have it clicked (Courtfall's activated unit), picked up by a click on
  it and lifted over its hex; `clicks_only` a turn where nothing is chosen for the player
  and a whole move plays itself, a card game's; `choose_alone` (a look's `[play]
  choose_alone`) a turn where a selection that is the only one is still the player's to make,
  only a prefix they choose after being taken for them (`take_forced`, `start_selection`); `enter_all` a whole selection's gestures at
  once, put together by the player in an order of their own; `preview` the position after the
  selections made, as the server's answer has it (`Selections.state`): what its view asks next
  is the panel's words, what it stamps is stamped, and a piece of two sides it turns over is
  shown turned, until the move is played or taken back, and one it then takes away as the
  last preview to have it had it: `previews`; `lines` the selections chosen by what they take,
  each clicked only where it takes and taking more (a line of discs removed, named by its
  ends): the one through the piece under the pointer whose middle is nearest it is aimed at
  (`nearest_line`, `LineAim`, set by `board::line_aim`), its pieces lit, and a click there
  makes all its clicks at once); its systems turn clicks on a `Spot` (a board cell or a
  piece on it, a press and a release that `drag.rs` reads), keys, the wheel (`Turn::wheel`: how many of a stack are carried, or another
  kind of piece of the same pool in hand; the camera leaves it alone then, `camera::WheelTaken`)
  and the panel's buttons into gestures and commands. Picking is Bevy's mesh
  picking with markers: only what is `Pickable` is picked, through a `MeshPickingCamera`.
- `src/kinds.rs`: what a selection puts down, a kind of piece the client can draw or nothing (`Kinds`, held by the
  turn and by the board's kit). **The one place that says**: a selection's `piece` may name a card or an ability, so
  **nothing else takes it for a kind of piece**; ask `Turn::piece_put_down` (or `Kinds::put_down`), and show nothing
  where it says none. It goes by what the server says arrives (`LegalSelection::puts`, API 1.56), whose color may be
  another seat's (`color_put_down`), and by the name only where that is not said. The generic stone stands for a
  piece only in a game whose look has no models; where it has some, a name without one is logged once a run
  (`Kinds::unknown`), and only a piece that is on the board is drawn as a stone. No Bevy systems in it.
- `src/picture_record.rs`: what each game's card picture was drawn from (`digests`: the parts of its look a picture
  can show, and the bytes of every file those name), against the record of the files made
  (`assets-src/card_pictures.json`). **When its test fails, run `assets-src/card_pictures.py`** (its README, *The
  pictures on the games' cards*): it draws them with this client (`--card-pictures`, `card_pictures::Making`), on a
  machine with a graphics card. A part of a look that no picture shows goes into `UNSEEN`; **a change to how a picture
  is drawn raises `card_pictures::DRAWN`**. No Bevy in it.
- `src/played.rs` (tests only): whether all that Bingle's games offer to put down is drawn with their looks.
  Bingle's `scripts/selections` plays them at random; what they offered is kept in
  `tests/fixtures/played/selections.json`, which `scripts/played.sh` makes again when a game with a look is added or
  its selections change, and `names.toml` there has the names that show nothing (a card, a tile) where the server
  does not say what arrives. The overlay runs the same test on its own games (`BINGLE3D_PLAYED_DIR`, with
  `BINGLE3D_PRIVATE_DIR`).
- `src/alike.rs`: like pieces of a store, one another's stand-ins (`stand_ins`, no Bevy in it): a
  region whose pieces are all alike and that no selection offered goes into, of which the
  server names one position (a pool of marbles); a click or a press on another of them is the
  click named (`play::counts_as`, `Turn::take_alike`), they are lit with it, and the piece
  taken is the one drawn moving (`Turn::stand_in`, `board::show_turn`). A board's own cells
  never are.
- `src/drag.rs`: a piece on the board dragged: pressed, carried under the pointer while the
  button is down, let go where it goes; and what lies beside it (a `drag::Source`: a bowl, a
  supply, the bowl of fences, the stock, what waits in hand over them), taken up as the pointer
  leaves it and let go as the click on the board there (`let_go_beside`). **The one place that knows a drag is under way**
  (`Drag`: the press, the turn as it was before it, whether the pointer has left the space
  pressed, what is carried). Every click on the board's spaces is a press and a release here
  too, made by `play::click_at`, the one function for what a click there does; `on_click` in
  `play.rs` keeps what lies beside the board. A press becomes a drag when the pointer leaves
  the space pressed (`Turn::grabs`: what a press there may carry); let go over a space the
  piece goes to (`Turn::carries_to`) it is the click there, on its own space it stays lifted,
  anywhere else (or a right-click, Backspace, the escape menu: `cancel`) the turn is as it was.
  Bevy's `PointerPress` and the pointer's own `PointerInput`, so a headset's ray drags as the
  mouse does. Where a piece stands part-way through a chain is `Turn::legs` and
  `Turn::stands_at` (each selection's `path`), the piece in hand on the board `Turn::held_at`,
  a Tak stack carried `Turn::stack_at`.
- `src/coordinates.rs`: the board's coordinates along its edges (each board's own, for a game
  on several), toggled with C, from position names that are letters then a number
  (`edge_labels`, no Bevy); none for any other naming.
  Engraved in the board's margin, from the glyph atlas the pipeline renders (`engraving.py`;
  its order and grid are in both places). The atlas is also the client's type for words on
  the table: `upright` (a number, its glyphs a fixed step apart) and `words` with `lying` (a
  line set as type is, each glyph as wide as its ink, `WIDTHS`, which a test measures from
  the atlas: **make the atlas again and that test says which widths to change**). Small
  letters and figures only: what it lacks is left out. `rim_image` is the atlas again with
  each glyph grown all round (`grown`), white, made from the atlas's own cover when it is
  first wanted: drawn in a paint under a cut, a line of that paint round it (`rim`). `crisp_image` is for figures seen from
  near and not cut into anything: the atlas's edges are soft.
- `src/highlight.rs`: how a lit position looks, which the board does not know: today a glow
  (`Effect::Glow`), a line of light traced round the outline and short streaks rising from it,
  drawn by a shader of our own (`src/highlight/cell_glow.wesl`, compiled in as
  `embedded://shaders/cell_glow.wesl`; Bevy 0.20's shaders are WESL), its light added to the
  picture; a point gets a ring small enough to read as a dot, or, with a piece on it, a ring
  round the piece at its top (`board::point_outline`); an area of any outline (`Trace::Area`) a
  band drawn in from its own sides, as wide whatever its size. A lit position's `Tone` (the
  board's to say) is plain, or red where a click takes the piece standing there
  (`Turn::takes_at`, from API 1.10's `captures`: Fist's pin). What the move being built takes
  (`Turn::taking`: a pin chosen, a jump's pieces captured) is see-through until the move is
  played (`board::show_taken`), and so is what the whole move takes off that no selection
  captures, from the position after it that the server sends (`Turn::leaves_off`, API 1.37). Tuned twice, for a camera that
  blooms and one that does not (`scene::BloomOn`: off in a headset, and with `--no-bloom`). **Another effect is
  another `Effect` and its arm in `light`**, nothing else. The outline's geometry (`walk`, `ring`, `ribbon`) has no Bevy systems in it.
  A seat's light (`Beacon`: a paint, a radius, a top) is the same shader's, on whatever entity
  is given one, in that entity's own space (which must not be scaled): a line round the circle
  spilling outward (`Glow::beacon`, the ring) and tall streaks rising from it (the shader's
  beam, part 3), its paint made light by hue alone (`Beacon::light`), one pair of materials a
  paint, drawn by `light_beacons` and taken away by `dim_beacons`. A dark one (`Beacon::dark`)
  is the same shapes as a shadow (`Glow::shadow`, the uniform's `part.z`): `AlphaMode::Multiply`,
  what is behind it darkened towards its paint, which may then be black (a track's marker).
- `src/portal.rs`: a portal that opens on a flat surface and closes again (`Portal`: an outline,
  when it opens and how long it stays; this module draws it, by a shader of our own,
  `src/portal/portal.wesl`, the surface inside darkened and a line of light round it, tuned by
  `scene::BloomOn`, and takes it away once closed; it knows nothing of boards), and a piece's
  passage from one to another (`Passage`, `pose`: it arrives, sinks into the first, rises out of
  the second). Nothing is cut out of a piece going in: the surface is opaque, so the depth test
  hides what is under it. The board uses it for a game on several boards whose look says
  `[board] passage = "portal"` (Alice chess's): a piece new on one board where its color left
  another (`board::passes_from`) sinks on the same position of the board it moved on
  (`board::twin`) and rises where it now stands (`board::Passing`, `pass_pieces`), finished at once
  when another move is played.
- `src/toon.rs`: a material drawn flat, as a cel is inked (`shading = "toon"`), by a shader of
  our own (`src/toon/toon.wesl`, an `ExtendedMaterial` of a `StandardMaterial`): the sun's light
  in hard bands over the sky's, its shadows, no shine. **The rest of the client keeps its
  `Handle<StandardMaterial>`**: a material made from a toon look is registered by its id
  (`Toons::add`; the board's `Tools::material` does it), its twin is made and kept the same, and
  in the render world each mesh in it is pointed at the twin (`point_at_toons`). Build a look's
  material through `Toons::add` wherever toon should reach; a see-through copy is not toon.
  **A material that many different pieces are drawn in must be bindless**, as this is (`#[bindless]`, its
  settings in an array): otherwise each of them is a batch of its own in every eye, in its depth prepass
  and in each map of the shadows, and is readied anew every frame there. The shader has both ways
  (`@if(BINDLESS)`), for a graphics card that cannot.
  **Every material drawn by a shader of ours goes through that registry** (`Kind`): a look's
  material that burns has a `flame::FlameMaterial` for its twin instead, and one whose water
  moves a `waves::WavesMaterial`. The shaders' files are all kept in one folder by their names
  (`shaders/<name>.wesl`), so no two may be called alike: the later one takes the other's place, and
  nothing says so but a test (`assets.rs`).
- `src/leaves.rs`: a place's leaves and wood in the wind (`sway` in its file), moved in the vertex shader alike
  for the picture, its depths and its shadow. Its mesh says how each point moves (`assets-src/blender/foliage.py`).
  Fewer than half of the sprays cast a shadow (`CASTS`): the rest cannot be told from it, and cost a millisecond.
- `src/pond.rs`: a place's still water (`[[waters]]`, `[reflection]`): the surface, the stones and the bed under it,
  the carp and a falling thread are four parts of one shader (`Part`), told apart by shader defs. **It is told how
  high the water stands and does not read it from the mesh**: a test compares the two.
- `src/clouds.rs`: a sky of clouds that have a body (`[sky.clouds]`), made by a compute shader into a cubemap a few
  texels of each square a frame, before any camera draws, and once however many eyes there are.
- `src/backdrop.rs`: a camera's `Skybox` drawn toned, for a camera with no high dynamic range target (a headset's
  eyes, or bloom off). **Look at a sky with bloom off too**: Bevy's own is cut off at white there.
- `src/flame.rs`: a material that burns (`shading = "flame"`, format 23), by a shader of our
  own (`src/flame/flame.wesl`): a flame's mesh in the look's two paints, its `tint` the dark
  body and its `glow` the light licking up it and along its outline, cut into flat paints as
  a cel is, and **moved in the vertex shader** every frame, each tongue at a pace of its own.
  The mesh says where on the flame a vertex is in its texture coordinates (the first: how
  high, and the way round; the second, where it has them: which tongue, and how far up it);
  one with neither is drawn still. No light falls on it, it casts no shadow, has no depth
  prepass, and no line is drawn round it (`PartKit::burns`: an outline's shell would not
  move with it). **How strong it burns is each mesh's own** (`MeshTag`, read by the shader;
  `Burning`): untagged it burns full; a tally whose look says `burns` (format 36) has
  `tallies::burn` tag its piece's burning parts by the count against that fullest and
  scale them about their root (smaller and dimmer with less, and with none a thin grey wisp
  of smoke that breaks into puffs, discarded in the fragment shader). **A place's fire is not
  inked** (`airy`; `scene.rs` builds a place's materials through `Toons::add_to_place`): the same
  mesh and motion, drawn as light that is seen through, its `glow` the fire and its `tint` the
  color its tongues go out in (the sanctum's hearth, `assets-src/blender/sanctum_hearth.py`).
- `src/waves.rs`: moving water (a material's `waves`, format 34: a picture over the mesh's own
  texture coordinates, red how near a shore, green how much is water, blue how open it is; a grey
  one has water only near its shores). A `StandardMaterial` lit as any other, extended by a shader
  of our own (`src/waves/waves.wesl`): a swell that bends what is painted under it by a line's
  width, a web of light, pale crests and surf on the shores, and glints. What is painted there must
  stay readable: it is lightened and darkened, never covered.
- `src/map_zoom.rs`: a map drawn larger in its hollow, zoomed and moved by the player, neither the camera
  nor the board moving (plan, decisions 39 and 41): Ctrl with the wheel or the middle button (`mouse`), with
  a controller the button of the panel before held (`gamepad::have_map`), and in a headset both grips held
  (`vr::hold_map`; what the two hands do is `map_zoom/hands.rs`, tested without a headset). For a picture board whose every position has an area (`Zooms`, on the board's root). **The root
  is what is scaled, so a place on the board is no longer a place in the world**: take one to the other by
  the root's `GlobalTransform` or `MapZoom::to_map` and `on_table`, and measure a thing on the board by its
  own `Transform`; `board::Places` says where things are on the map as it lies whole. **What is spawned on
  the root is one of three things, and says so**: `Kit::off_map` is the parent of what is not on the map
  (`Beside`: it keeps its size); `Ground` marks what lies on the map like paint, which is cut off at the
  hollow's edge with all that hangs from it (`map_zoom/cut.rs`; a block's mesh has a `Solid`, to be closed
  there); anything else is a figure, drawn smaller at the edge and gone past it, what goes with it by
  `GoesWith`. **Only the plane grows: an area is as high on the table as ever** (so none stands over the
  slab's lip), and what stands on it is as much larger as the map from there up. `fit` sees to both just
  before the transforms go down the tree, `Ground` made as much thinner and figures let down by the height
  under them (`map_zoom/raised.rs`: `Raised` on `Zooms`; what comes to rest on no position, as a die does, says
  that height itself: `RestsOn`), and `unfit` takes it off again before anything
  else runs. What of the ground is not simply larger with the map has a `Shaped`, its mesh made anew for
  each size: a layer's patches (names and signs, each as large on the table as ever), an area's lip and
  crag, and what is `Aloft` over the ground (wormholes, arcs), which `fit` leaves alone.
  **Where the map goes on past its window it runs out into mist** (`map_zoom/veil.rs`, `veil.wesl`: sheets
  over one another along the hollow's sides), and what is in the air there fades by the same `Edge`, which
  its own shader is given (`wormhole.wesl`). **Past the map's own edge is the void**: a darker mist over the
  hollow's bare stone, by the same shader. Only a stage's view goes there (`View::staged`; `View::beyond` says
  how far); the player's own always covers the window (`View::covering`).
  A shader of something on the map reads its local position where it wants a pattern to stay in place.
  A scene (`sea::Rising`) has the whole map while it plays, or its stage's (`awakening.rs`); what the camera follows is brought into the
  window (`MapZoom::brings`). A place a controller may choose is where it is drawn (`on_table`), if it is
  (`is_seen`). `View`, `Raised`, `cut`, `Pull` and `drawn` have no Bevy systems in them.
- `src/area_view.rs`: a double-click on an area of a map carries the camera to it (`Glide::asked`: the
  player's own hand, so `follow.rs` does not take it home), and with Ctrl zooms the map into it
  (`MapZoom::zoom_to_part`) with the camera still; the same again goes back. **`drag.rs` tells a double-click
  from two clicks** (`Clicks`, the mouse's alone, and only on a board with `Outlines`): the first click is
  made at once, as ever, and taken back by the second, unless it sent the move. In a headset `src/grip_taps.rs`
  asks for the same with a grip tapped twice (`Grip` on a controller's pointer, `Taps`): where the beam meets
  the map, or under a hand that is out; and pointed at a globe that sends it home (`globe::in_hand::SentBack`). **There the first tap is held back only where it does something of its
  own**: the left grip that shows the HUD (`vr::HudPress`).
- `src/awakening.rs`: the stage set for a piece that awakens (*Game Options*' *Atmospheric Awakening*,
  `Atmospheric`, `atmospheric_awakening` in `config.toml`, on when nothing is kept; plan, decision 42).
  `sync_board` has the `Director` set one (`Awakening`, `Stage`) as it lays a piece that awakens
  (`Kit::awakens`: one with a scene, or that comes by an action by which one with a scene does), and is told
  by a `Staged` how much later the scene begins (`LEAD`) and how the map lies by then. What there is to a
  stage is done by whoever has the thing: `scene::darken` the lights (`Awakening::light`), `map_zoom` the
  map (`Awakening::view`), `follow::attend` the camera, there and back; on a globe the map stays and the
  camera goes to that (`Globe::seen_from`). It ends by itself or as another
  move is played. **The area is in the middle of the window though it lies at the map's edge**
  (`View::staged`; plan, decision 48). **A scene on a stage is made as large as the map is drawn** (`sea::Rising::on`: its
  reach, height, eyes and area), and its own entity is as much smaller, so in the world it is in the
  table's metres, as its lamps, its fog and its shaders take it to be: **a place on the map is taken to the
  table by `Rising::on_table`, and a length of a scene's own that is a constant is right as it is**, unless
  it is to grow with the map as the storm's clouds do (`clouds.wesl`, `keeps.w`).
- `src/clearing.rs`: the area cleared for a piece that awakens, stage or no stage: all else in it (pieces,
  badges' pieces, one just taken off) goes down through a portal before the scene (`awakening::LEAD`), the
  piece and its scene are in the middle of the area (`middle`: with room round it, off a wormhole's mouth),
  and then the piece goes to its own place and the rest comes up through a portal (`RETURNS`; plan, decision
  43). `place_pieces` makes the `Clearing` and marks the piece `OnStage`. **Nothing is moved but as it is
  drawn**: `Rest` and `Transform` are what they were for whoever reads them in `Update`, `sink` draws each
  elsewhere in `PostUpdate` and `unsink` puts it back in `First`, as `breach::shake` does. So a thing that
  follows a piece must do so after `sink` (as `counts` and `tags` do) and be `GoesWith` it to be hidden with
  it, and another move played needs nothing restored. With still pieces there is none of it. `down`, `off`,
  `middle` and `mouth` have no Bevy systems in them.
- `src/space.rs`: outer space, as a material (`space`, format 88): a window with the stars behind it.
  Clouds of the look's two colors, stars at three depths, a shooting star now and then, and the look's
  worlds, which turn. It is one sheet with a shader of our own (`src/space/space.wesl`) that follows the
  line of sight on beyond it, so all of it lies as deep as it looks from anywhere and to each eye of a
  headset. No light and no shadow falls on it. It is for a picture board's `under`: a sheet over the
  picture and its layers (`Under the areas`, never picked), so every area of such a board must have a
  height. The picture stays under it, for what is cut out of that (the blocks, a breach).
- `src/wind.rs`: a light wind over a surface (a material's `wind`, format 107): a `StandardMaterial` lit as any
  other, extended by a shader of our own (`src/wind/wind.wesl`). Gusts go over it now and then, each in a lane
  of its own along lines that all bend alike: a soft haze with threads streaming in it and dust between them,
  thin at its head and its tail. It is for a picture board's `under`, and its lengths are the board's own, so
  the wind is as large whatever the picture's size and goes with the map as that is zoomed. The ground must
  still be read through it, and nothing in it flashes. **A layer said to lie `between` the areas is laid over
  the `under`**, which covers every other layer there, and is not printed on the areas (`board::raise_areas`).
- `src/landmarks.rs`: what stands on a picture board and is nobody's piece (`[board.areas.landmarks.<name>]`,
  format 91): a building, by its model, the material of each of its parts, and where in which area. The game
  knows nothing of it and it is never picked. To the map's zoom it is a figure (`Landmark` is among what
  `map_zoom::fit` asks the position of), a scene's air stays over it (`plot.rs`), and it goes down with all
  else in its area while a piece awakens there (`clearing.rs`). **What moves or hides what stands on the
  map must ask for `Landmark` too.** Its `light` follows its engine's pulse, if a part of it is one.
- `src/engine.rs`: an engine at work, as a material (`shading = "engine"`, format 91): plasma that streams up
  a flask, coils lit in turn as a pulse goes by, a globe with a net of light over it that takes the pulse in,
  lamps, and the light all of it throws on the ground, in one mesh whose second texture coordinates say what
  each corner is of (`src/engine/engine.wesl`). It writes the depth buffer though it is seen through, so the
  mesh lists its triangles from the inside out. **`globe` and the shader's `globe_light` are the same sums**,
  for the lamp beside it. No line is drawn round it, nor round a flame (`MaterialSpec::alight`).
- `src/rift.rs`: a hole torn in the air, as a material (`shading = "rift"`, format 97): clouds winding down a
  throat, stars and a far light, each point drawn along its own line of sight (`src/rift/rift.wesl`), so that
  it is deep from every side and in a headset. **It asks more of a mesh than others do**: where on the rift
  each corner is (first texture coordinates), how far in from its edge (second), and tangents. It is opaque,
  casts no shadow, and no line is drawn round it (`MaterialSpec::alight`), nor round any part that is light in
  every seat's look (`PartKit::alight`).
- `src/other_layout.rs`: another arrangement of a picture board's areas (`[board.other]`, format 89: a label,
  and all that `[board.areas]` says over again, with a picture of its own; plan, decision 45). *Game Options*
  has a row of that label while the game watched has one, off until asked for, and `config.toml` keeps the
  labels asked for (`other_layouts`). `lay` says to each look which of the two it lays
  (`BoardLook::other_laid`, no key of the file's) and whether its globe hangs (`AreasLook::hang`, `globe.rs`),
  before `board::Laid`, and the board is built again (`BoardRoot::other`, `BoardRoot::globe`). **What reads a board's areas asks `BoardLook::areas()`, never the field**: that is
  the printed one whatever the player chose. No game is named here: the label is the look's.
- `src/globe.rs`: an area as a globe that hangs over the board (`[board.areas.globe]`, format 95; plan,
  decision 49), for a player who asks for it: a row of *Game Options* by the look's name for it, kept with the
  other layouts' (`other_layout.rs`). A drag turns it, from just beside it too (`GRABBED`), a click on it is a click
  on its position (**who keeps a press of its own asks `Hold::turns_with`**). **To whoever
  lays, carries or lights a piece the area is flat** (`AreasLook::hang`): a round place in the air (`Hung::flat`),
  always as high (`GLOBE_LAID`) and not where the ball is, and only as it is drawn is what is there wrapped round
  the ball (`wrap` after `map_zoom::fit`, `unwrap` before `unfit`). **Where the ball is, how it is turned and how
  large it is, is `MapZoom::globe`'s to say** (`Globe`: `Hung`, how it is made, and `Hangs`, how it is now). So **a
  place in the world near it is taken to the board, and back,
  by `MapZoom` alone** (`to_map`, `on_table`, `is_on_globe`), never by the root's transform. The ball is
  `Beside` the map: no zoom moves it. Neither it nor what stands on it casts a shadow on the board (`shade`).
  What is flat and wider than a piece does not go round it: a clearing opens a portal under each piece there
  (`clearing::mouths`). `Hung`, `Globe`, `places` and `met` have no Bevy systems in them.
  **In a headset it is taken in the hand** (`src/globe/in_hand.rs`): a `grasp::Handhold` (`Kind::Ball`), carried and
  turned with one, made larger between two (`SIZES`), and it hangs where it is let go of (`Placed`, `vr_globe` in
  `config.toml`; near its own place it goes home). For a scene or dice on it (`Shows`) it is nobody's to take, stands
  upright and is as large as it is made. `Place`, `Rests` and `Between` have no Bevy systems in them.
- `src/wormholes.rs`: wormholes between areas that touch though they lie apart (`[board.areas.links]`,
  format 88), as at the two edges of a map that goes round: a throat of light bent over from the one to
  the other (`Wormhole::mesh`), a mouth on each area's own top, light streaming both ways through it
  (`src/wormholes/wormhole.wesl`). It rises no higher than `HIGHEST`, or than the look says (`highest`,
  format 89), for one that goes from side to side of the map. `board::join_areas` makes one for each link whose areas the game has.
  It closes while the view marks one of them burnt away (`[board.areas.pit]`'s badge), its light stands
  still with the pieces (`Graphics::still_pieces`), and it is never picked. **In both shaders a cell's
  own number is made of whole numbers** (`hash`): one made of fractions comes out a little other from
  two sides of a cell's edge, and shows as a straight cut through a cloud.
- `src/ice.rs`: a picture board's areas icing over (`[board.areas.ice]`, format 54): a sheet of
  ice over each polygon of an area the look says the ice may come to, frost along the inside of
  its edges, and over each the view marks with the look's badge, ice over the whole of it, which
  creeps in from the rim as the badge comes (`CREEP`; on a board just built, as the position has
  it) and back out as it goes. Drawn by a shader of our own (`src/ice/ice.wesl`, a
  `StandardMaterial` extended), told how far each point lies from the outline by a picture of the
  distances made once a sheet (`field`, a Euclidean distance transform) and how far in the ice
  reaches now (`Ice::reach`). It lies just over what the area shows, under the last move's line,
  and is sorted a metre back among see-through things (`SORTED_BACK`), so the picture's layers
  (its names, its marks) are always over it; it leaves the picture's ink between areas clear, and
  is never picked. `field`, `reach` and `Sheet` have no Bevy systems in them.
- `src/webs.rs`: a picture board's areas hung with spiders' webs (`[board.areas.webs]`, format 107): over a part
  of each area the view marks with the look's badge, up to four wheels of silk (`MOST`) with threads from one
  to the next, spun over three seconds as the badge comes (`SPINS`; on a board just built they hang there) and
  gone in less than one. `hubs` says where the wheels are and how large: far from one another, by the area's
  edges and away from where its pieces stand, so that it goes on being read, and always the same for an area.
  `src/webs/webs.wesl` draws them on one sheet over the area's top (its `crown`, where it stands high), under
  the names and marks as ice is, and round the ball where the area hangs as a globe (`cap`). A thread is never
  thinner than a pixel, only fainter. `hubs`, `spun` and `cap` have no Bevy systems in them.
- `src/strike.rs`: an area that burns away (`[board.areas.pit]`, `pit.rs`) struck from above first, by a short thick
  beam of charged lava, and a burst where it lands, for a look with `[board.areas.pit.strike]` (format 111). It is
  no element of `Rising`. **The table waits for it**: as a stage of a move is over whose next has the pit's badge
  somewhere new, `stages::run` asks `Strikes::holds`, which keeps the stage before until the beam is down (`LANDS`),
  so what stands there stands until it is hit, and all that follows (the pieces gone, the pit, its sound) is the next
  stage's own, as it is without a strike. Where there is nothing to wait for (no stage before, a player who will not
  wait) the beam is falling as the pit opens (`ABOUT_TO_FALL`). Not over an area that hangs as a globe, nor while the
  pieces are kept still. `Now::at` says how strong each part is at a moment, `burns` which areas are struck, `large`
  how large it is in an area; none has Bevy systems in it. Three shaders told of one uniform (`Blow`):
  `src/strike/beam.wesl` the beam, a tube bent in its vertex shader that writes the depth buffer; `blast.wesl` the
  fire and smoke of the burst, found along each line of sight through a ball; `motes.wesl` glows, arcs, sparks, gobs
  and embers. Nothing in it flashes (tested).
- `src/relief.rs`: a picture board's areas at heights of their own (`[board.areas.relief]`, format 86):
  each is a block standing on the picture (`board::raise_areas`), its top (`skin`) dressed in what the
  picture and each layer over it have there (`dressed`), a lip round it for the picture's line to run
  down, and its sides a crag of the look's material (`sides`). **How high a position's ground is, is
  `Kit::top`'s to say** (`Kit::raised`; to other modules `board::Heights`, on the board's root), never
  the board's `surface` alone: a piece, a portal, a scene, a die or an arc that is put somewhere is put
  on that. An area's own entity is at its height, so what is laid under it (its light, the last move's
  line) is with it, and has walls (`walled`), so a click on its side is a click on it. What covers an area
  whole, its ice or its pit, lies on its `crown`, the flat top within the lip. An area round another has a
  slit in its outline, which is closed first (`mended`): no lip and no cliff down it. A height for an area
  the game has no position for raises nothing. The ground a breach breaks
  is cut to the area it is in (`breach::ground`'s `edge`). `skin`, `dressed`, `sides`, `crown` and
  `walled` have no Bevy systems in them.
- `src/plot.rs`: the ground a scene a piece awakens in (`sea::Rising`) may change: **the area it awakens
  in, and nothing of the board beside it**, whichever scene. `Plots::of` measures it once, as the scene
  begins (`Plot`: the outline, a picture of how far inside it each place is, and `clear`, how high over the
  board the air is free of what stands beside it), and of an area that goes on past the map's window only
  what is in it. Every shader of a scene has an `inside_area` that reads
  that, a model that stands in one is cut there (`cast::Cut::within`), and only what is higher than `clear`
  may go past the outline, so nothing goes through a piece next to it. **Nothing is stood up behind a piece
  to be looked at from the front**, no wall, sky or picture: whoever looks may be across the room, straight
  above, or in a headset with their head round the back of it. A part added to a scene must do the same,
  and is to be looked at from all of those. Only `Plots` has Bevy systems in it.
- `src/air.rs`: the air about such a piece, which is what there is behind it: smoke, mist, a cloud,
  driven snow, with up to three lights in it. `src/air/air.wesl` draws a pile of slices square to the way
  from the camera, each hidden by what stands before it in the depth buffer (a headset's eyes have no
  picture of the depth to read, and fewer slices), low down only in the area, and thin on the way to
  the piece (`Air::piece`). A scene makes one (`Airs::make`) and says each frame what it is like
  (`Airs::now`). **A mesh seen through whose corners are numbers for its shader and not places goes
  through `sea::about_its_foot`** (this one's slices, any scene's): Bevy draws what is seen through in the
  order of the middles of the meshes' boxes, and the box of such numbers is metres off to one side.
- `src/icebound.rs`: a piece that breaks out of a glacier as it is awakened (a piece's `icebound`,
  format 69), one of the elements of `src/sea.rs`'s `Rising`, which has its clock, its sounds, its
  light and its camera. The position's outline is cut into solid blocks (`blocks`), each a mesh of
  its own, moved by a rule with no systems in it (`Block::placed`): grown from the outline in,
  cracked, thrown off or sunk. Two shaders of ours: `src/icebound/floe.wesl` paints the ice, opaque
  and in the depth prepass (out of it, it would take what lies behind it for its own surface), and
  `src/icebound/frost.wesl` the flakes; the mist is `air.rs`'s. What is thrown off is gone before it
  would come down beside the area (`Room`). Nothing in it flashes (tested).
- `src/umbra.rs`: a piece that is drawn up out of the dark as it is awakened (a piece's `umbra`,
  format 74), another of `Rising`'s elements. `Gloom::at` says how strong each part of it is at a
  moment and `great_eye` where the great eye is and how large; neither has Bevy systems in it. Every
  part is a mesh spawned as the scene starts and moved by its shader from one uniform (`Umbra`):
  `pool.wesl` the shadow that creeps over the area and the pool, `arms.wesl` the arms (tubes, opaque and
  depth-written, whose curve is worked out in the vertex shader; each is told how far the area goes its
  way), `eyes.wesl` the eyes that watch and the great one, which opens over the piece's head,
  `motes.wesl` motes and embers. They are drawn in that order by their depth bias; the smoke is
  `air.rs`'s. Nothing in it flashes (tested).
- `src/mire.rs`: a piece that heaves itself up out of a mire as it is awakened (a piece's `mire`,
  format 76), another of `Rising`'s elements. `Night::at` says how strong each part of it is at a
  moment, `moon` where the moon is and `places` where what stands round the piece stands (in the area,
  clear of the pieces on the board, never between it and the camera); none has Bevy systems in it. **What stands
  round it is a model of the look's** (`cast.rs`), playing one clip made to this module's times
  (`YOUNG_AT`, `WAKES`, `STAMPS`, `DRAINS`): **a time changed here is changed in the clips and the
  sounds made to it too**, the look's own. The rest is three shaders told of one
  uniform (`Mire`): `src/mire/moon.wesl` the moon, a ball in the air over all that stands there;
  `water.wesl` the water, raised in its vertex shader and written to the depth buffer, with what is
  reflected on it worked out and not drawn again; `motes.wesl` fireflies, bubbles, spray and the piece's
  breath. The mist, with the moon's shaft in it, is `air.rs`'s. Nothing in it flashes (tested).
- `src/cast.rs`: what stands in such a scene beside the piece (`ActorLook`: a mire's trees, a masque's
  stage, an abyss's wreckage, a moon's cats), registered with `rig.rs` as a piece's model is as soon as the
  look is known (`make_ready`, so nothing is waited for), found by its look (`Cast::of`), spawned at once and
  drawn too small to see until it is wanted (`Actor::spawn`, `UNSEEN`), its one clip started when the
  scene says (`Actor::plays`), and a second after it where the look has one (`then`, `Actor::goes_on`). A
  scene with a front is turned once, as it begins, to where it is to be
  looked at from (`Looker::faces`, `Faces`). `front` has no Bevy systems in it. **What
  is cut off** (`spawn_cut`, `Cut`, `src/cast/kept.wesl`) is told where in the world as it moves (`tell`), and
  **is cut in the depth prepass too** (`kept_prepass.wesl`): left out of that it has no motion vectors, and
  the smoothing over time washes it out.
- `src/masque.rs`: a piece that is wound up through the boards of a stage as it is awakened (a piece's
  `masque`, format 77), another of `Rising`'s elements. `Play::at` says how strong each part of it is at
  a moment, with no Bevy systems in it. The stage and its sign are a model of the look's, made for a
  piece 40 mm tall (`MADE_FOR`) round an opening `OPENING` says. **The stage is as large as its area has
  room for** (`stands`: how large, and turned how far aside), **and the board draws the piece as small as
  that** (`Rising::sized`) until the stage is gone and it grows (`GROWS`). The country behind the curtain
  is a mesh of towers and two suns (`country`) in golden air (`air.rs`). Three shaders told of one uniform
  (`Masque`): `src/masque/boards.wesl` the floor and the trap, `curtain.wesl` the curtain, bent in its
  vertex shader, and `motes.wesl` beams, dust, smoke, scraps, black stars and glows. All of it is said in
  the stage's own frame (`placed`). Nothing in it flashes (tested).
- `src/abyss.rs`: a piece that hauls itself up out of a hole in the world as it is awakened (a piece's
  `abyss`, format 77), another of `Rising`'s elements. `Fall::at` says how strong each part of it is at a
  moment, with no Bevy systems in it. Two shaders told of one uniform (`Abyss`): `src/abyss/well.wesl`
  the board falling in and what is under it, on a flat sheet just over the board, the well found along
  the line of sight in the fragment shader; `motes.wesl` dust, embers, the two waves and the light of
  the eyes. What hangs over the well is `air.rs`'s. What wheels round it is a model of the look's, drawn by
  `kept.wesl` (`KeptMaterial`), which cuts it off where the area ends. Nothing in it flashes (tested). The
  look's `within` (format 83) once said whether it kept to its area; every scene does now.
- `src/pyramid.rs`: a piece that awakens within a pyramid of light (a piece's `pyramid`, format 92), another
  of `Rising`'s elements. `Vigil::at` says how strong each part of it is at a moment and `looks` how far
  aside the piece looks then, with no Bevy systems in either: **its `rises` clip turns its head by the same
  times** (`LOOKS`, `ASIDE`), and the beam of its eye goes with it. Three shaders told of one uniform
  (`Pyramid`): `src/pyramid/ground.wesl` the lines on the ground; `blocks.wesl` the walls, one mesh of blocks
  cut into the shards they burst into (`blocks`, each corner told its block's and its shard's middle), moved
  in the vertex shader; `motes.wesl` dust, embers, the beam and the light of the eye. The mist is `air.rs`'s.
  Nothing in it flashes (tested).
- `src/gateway.rs`: a piece that comes through a gateway as it awakens (a piece's `gateway`, format 98),
  another of `Rising`'s elements. `Hinge::at` says how strong each part of it is at a moment, `ring` and `key`
  where each ring of the lock and its key are, and `Size::of` how large all of it is in its area; none has
  Bevy systems in it. Four shaders told of one uniform (`Gateway`): `src/gateway/ground.wesl` the lock's lines
  and keyhole; `works.wesl` the rings and the key, solid, bent and laid in the vertex shader; `sky.wesl` the
  ball, **a sphere drawn twice, from within and then from without**, whose sky is found along the line of
  sight; `globes.wesl` globes, dust and the light about the ball. The mist is `air.rs`'s. The piece is raised
  within the ball, which hides it until that bursts, so its `rises` clip may do as it likes till then. **A
  shader's clock goes on as a scene cut short fades**, so it is told of a moment that never came by `comes`.
  Nothing in it flashes (tested).
- `src/slumber.rs`: a piece that is found asleep under a heap of rock and yawns as it awakens (a piece's
  `slumber`, format 99), another of `Rising`'s elements. `Sleep::at` says how strong each part of it is at a
  moment, `Ooze::at` what each of those that well up round it does, `spots` where they stand and `columns` the
  ground broken up; none has Bevy systems in it. Three shaders told of one uniform (`Slumber`):
  `src/slumber/stones.wesl` the columns, one mesh of them cut out of the area's outline, each moved in the
  vertex shader and lit as anything on the table is, and the light under them; `ooze.wesl` what wells up;
  `motes.wesl` sparks, steam, what is drawn in to its mouth, its breath and the light of its eyes. The haze is
  `air.rs`'s. **A column has no hollow in it** (`hollowless`), or its top is drawn over what is not the area. The
  piece sits on a seat of the columns, `LIFT` over the board, and **its `rises` clip stands it so high and lets
  it down again** as they go (`DOWN`). It asks for more than a storm's dark as it yawns (`scene::Weather`).
  Nothing in it flashes (tested).
- `src/genesis.rs`: a piece that is born of the first slime as it awakens (a piece's `genesis`, format 100),
  another of `Rising`'s elements. `Dawn::at` says how strong each part of it is at a moment, `Brood` where each
  cell is (the egg, all it divides into, and where each creeps to), and `stone` where each of the stones round
  it is; none has Bevy systems in it. Four shaders told of one uniform (`Genesis`): `src/genesis/slime.wesl`
  the slime, a sheet raised in the vertex shader; `cells.wesl` the cells, **each a ball whose every corner is
  drawn in to the wall between it and any other it is pressed to**, so one that divides is two balls in the
  same place that move apart, and the eye in each is found along the line of sight; `signs.wesl` the signs on the
  stones, on faces that lie where the stone's model has them (`FACE`); `motes.wesl` bubbles, gobs and
  specks. The stones are a model of the look's (`cast.rs`) at places `mire.rs`'s `stood` finds, moved by the
  scene and not by a clip. The mist is `air.rs`'s. The piece is raised under the egg, which hides it until the
  heap is torn open (`WAKES`). Nothing in it flashes (tested).
- `src/moonlit.rs`: a piece that comes down with the moon as it awakens (a piece's `moonlit`, format 101),
  another of `Rising`'s elements. `Night::at` says how strong each part of it is at a moment, `Orb::at` where the
  moon is, `looks` which way its eye looks, and `places` where the cats that leap out of it sit; none has Bevy
  systems in it. **Its eye looks at whoever looks at it**, from however high (`cast::Looker::above`): one that
  looked level was seen from the table as a lid. The piece is raised within the moon, which hides it until that
  draws back off it into the one it bears on its model (`Orb::at`'s `borne`: the look's `moon` and `round`). Three
  shaders told of one uniform (`Moonlit`): `src/moonlit/moon.wesl` the moon and its eye; `ground.wesl` the dust
  the area turns to, its craters, the cats' shadows and the ring of light; `motes.wesl` all that glitters and
  shines. The haze is `air.rs`'s. **The cats are a model of the look's of two clips** (`cast.rs`), made to this
  module's times; this module carries each along its way, and they are smaller in a small area (`sits`). Nothing
  in it flashes (tested).
- `src/nova.rs`: a piece that awakens out of a star (a piece's `nova`, format 102), another of `Rising`'s elements,
  in one of three acts (`Act`: `burst`, a star that is flung open; `collapse`, a black one that falls in; `union`,
  the two at once, and much the longest). `Act::times` says when each thing of an act happens (`Times`), `Now::at`
  how strong each part of it is at a moment, `wheel` how the two of a union go round one another, and `Lay` where
  each ball is and how large; none has Bevy systems in it. The piece is raised within a ball that covers it
  (`Lay::covers`, tested). **Its eyes are lit where they are at rest**, so the piece's `emerge` is to be still
  while they are, and `gleams` puts them out before it moves to wake. Three shaders told of one uniform (`Nova`):
  `src/nova/orb.wesl` the balls, each one from every side; `ground.wesl` what breaks open, runs in or creeps over
  the area; `motes.wesl` all that is in the air, the galaxy among it: sheets of gas laid over one another, not
  puffs, which looked like wool, thinned where they would hide the piece from whoever looks (`aside`). It has the
  numbers of `wheel`, for the trails (tested). The haze is `air.rs`'s. Nothing in it flashes (tested).
- `src/hellmouth.rs`: a piece that is raised out of a burning shaft (a piece's `hellmouth`, format 110), another of
  `Rising`'s elements: a star of five points is cut in the ground with fire, what it has cut falls in as six stones,
  and the middle one brings the piece up. **Nothing is cut out of the board**, which hides all that is under it: what is
  in the shaft is where it is, as deep as it looks from everywhere and to each eye, but its depth is squeezed to just
  over the board (`over_board` in all three shaders, `LIES` and `SQUEEZED` in each, tested to agree) and it is drawn
  only where the line of sight to it goes in at the mouth (`goes_in`). **So the piece is drawn a second time while any
  of it is under the ground** (`Shade`: its own meshes and skeleton, `Raises` says which piece), and a third, larger,
  as its shadow in the smoke. It is raised from farther down than the others (`Rising::deep`), and its `rises` clip
  starts only once it is where that is seen (`Rising::stirs`). `torch` is a place on the model at rest, and goes with
  the joint that carries the model there (`carries`). The stones have the board's picture on them (`breach::Printed`).
  `Burning::at` says how strong each part is, `tip`, `corner` and `slab` where the star and its stones are, `moves` and
  `placed` how a stone falls and comes up, and `Size::of` how large it all is in an area; none has Bevy systems in it.
  The star lies the right way up for whoever looks, from straight overhead too (`cast::Looker::lies`).
  Three shaders told of one uniform (`Mouth`): `src/hellmouth/stone.wesl` the ground, the stones and the shaft, one
  solid mesh, drawn after the mist over a map's edge, which would lie over the shaft; it lies no higher over the board
  than `breach.rs`'s, or it hides the foot a piece stands on. `shade.wesl` is the piece under the ground and its shadow,
  `fire.wesl` all that burns. The haze is `air.rs`'s. Nothing in it flashes (tested).
- `src/rite.rs`: a rite a seat performs, shown over the whole map (`[rite]`, the view's `rite`, format 93). **It
  is no element of `Rising`**, since no piece comes of it: a component of its own (`Rite`), a child of the
  board's root, which `sea.rs`'s weather, `map_zoom.rs`, `moment.rs` and `follow.rs` ask beside `Rising`.
  `Hour::at` says how strong each part of it is at a moment, with no Bevy systems in it. Three shaders told of
  one uniform (`Rites`), in the map's metres from its middle: `src/rite/ground.wesl` the sign, the lines, the
  wave and the cracks, on a mesh of the areas each as high as it stands (`ground`); `sky.wesl` the heart;
  `motes.wesl` streams, stars, the shaft and embers. It keeps the next move back until `HOLDS`; one played
  meanwhile cuts it short. Nothing in it flashes (tested).
- `src/scourge.rs`: an area a seat scourges: the air over it is torn open and a beam comes down that is drawn over
  the ground (`[scourge]`, the view's `scourge`, format 103). An element of `Rising` though no piece comes of it, for
  the stage, the plot, the haze and the waiting; its system `begin` starts it, on a selection the view says it of,
  about the middle of the area by that name. **What stands there stays** (`plot.rs` keeps the tear clear over it) and
  trembles (`shiver`, put back by `breach::unshake`). **A stage is over in the middle of it** (`goes_on`, as
  `breach.rs`'s), so whom the game kills with nothing asked falls in the light (`TAKES`), and `follow.rs` leaves the
  camera with it until it is over (`burns`). Its dice are the stage's, thrown by `battle.rs` (`For::Scourge`), which has
  them lie there as long. `Now::at` says how strong
  each part is, `path` where the beam goes and when: 32 places the shaders are told, evenly apart in time, and
  `motes.wesl` finds where it was by the time alone (`lands`, tested to agree). Three shaders told of one uniform
  (`Scourge`): `src/scourge/ground.wesl` what melts, burns, cracks and heals, `tear.wesl` the tear, one quad turned to
  whoever looks, and `motes.wesl` the beam and all else in the air. Nothing in it flashes (tested).
- `src/breach.rs`: a piece that breaks up through the ground where it goes and destroys what stands there
  (a piece's `breach`, format 82), another of `Rising`'s elements, though nothing awakens: **the board
  begins it where a stage moves such a piece to a position and the next has fewer standing there**
  (`Staged::next`, `board::breach_of`, `begin_breach`), in place of carrying it. The piece goes down where
  it was (its clip `dives`), the ground there trembles, heaves and cracks, and it bursts out (`breaches`).
  **The next stage is shown as it does** (`goes_on`, which `stages::run` obeys), so the table's own change
  is what destroys: the board has the look's `wreck` (a model of `cast.rs`'s, one clip) fly in place of the
  badge that went, and gives each piece taken off there a `Swallowed` in place of its fall
  (`board::take_in`): thrown up, and down into the `maw`. The ground is the board's own: `plates` cuts it,
  each plate with what is printed there (`Printed`: the picture and its layers) in the same mesh
  attributes, so it is drawn with a pipeline already made. All that stands there trembles by an offset put
  on before the transforms go down the tree and taken off again each frame (`shake`, `unshake`), so
  nothing that carries a piece knows of it. Two shaders of ours: `breach/pit.wesl` the pit under the
  plates, `breach/dust.wesl` dust and clods (**its `FALLS` is `breach.rs`'s**). `Quake`, `ground`,
  `plates`, `Plate::placed`, `lifted`, `risen` and `swallowed` have no Bevy systems in them. Nothing in it
  flashes. Not while the pieces are kept still: the piece is then carried as any is.
  **It has three acts** (`Act`, each its `Times`, and which moments of the piece's it plays): `Takes`, that
  one; `Comes`, the same in 3.9 s where the next stage has nothing fewer (the clip `surfaces`, one sound,
  `stirs`; format 84); and `Springs`, 2 s, a small piece's (a piece's `spring`, format 84, its clip
  `springs`) that comes to a position from nowhere: **as many as came, one after another**
  (`board::SPRINGS_APART`), each hidden until its own is out, and none that stood there already
  (`breach_of` counts them against the stage before, `Staged::before`).
- `src/depths.rs`: a piece that takes others down under its area with it, and later comes up with them in
  another (a piece's `depths`, format 109), another of `Rising`'s elements, in two acts (`Act`): `Sinks`
  and `Surges`. **The look says by the choices' actions when** (`sinks`, `with`, `surges`), and who went is
  read from what stood there before each selection of the move (`Table::move_told`, `Told::before`): the
  board has taken them off already, so `board::begin_depths` lays them out as they stood, models of the
  scene's own (`Sinker`), and holds those left behind and what is built there where they stood (`Stays`);
  coming up, it is the board's own models that are kept out of sight until they burst out (`Surfacer`).
  A move takes each by a selection of its own, so the scene asks for the rest of the move at once
  (`Paced::together`), and one that comes later still gets an eddy of its own (`Sinking::joined`). A
  seat's pool shows who is under only once they are (`Afloat`, `pools::without`), and their going is heard
  as the scene's, not as pieces taken (`board::takes_under`). Three shaders told by uniforms:
  `src/depths/water.wesl` the water, its whirl and what passes under it, `column.wesl` what it breaks out
  of, `spray.wesl` what flies. `Act::times`, `Now::at`, `gone_round` (how far the whirl has turned: added
  up, for its speed changes), `round`, `order`, `sunk`, `risen` and `Flung` have no Bevy systems in them.
  Nothing in it flashes (tested). Not while the pieces are kept still.
- `src/daze.rs`: stars wheeling in a ring of light round the head of a piece another's power sent where it
  is, for 3.2 s once it has landed (the view's `ext.view.dazed`, a list of `{ piece, color, at }`; the
  look's `[dazed]`, format 84). The next move waits for the first of it (`Paced::hold`), and **the camera
  goes to the piece itself** where another seat sent it (`follow::sent_to`): framed with where it came
  from, it was under the battle's banner. The stars are drawn with what is seen through, though they hide
  what is behind them: **a solid thing drawn for the first time is black until the driver has made its
  pipeline**, one seen through is not there yet.
- `src/verdict.rs`: whether dice did it. A stage of the view's whose dice were for something says so
  (`stages.rs`, `Stage::passes`), and once they lie still a green tick or a red cross stands up from them,
  turned to whoever looks and clear of the dice (`clear_of`), a ring of its light runs out over the board,
  and the look's `[sounds] passes` or `fails` is heard (format 84). It is made as the dice are thrown, too
  small to see, for the reason above. The stage is read 1.2 s longer.
- `src/refused_frames.rs`: a frame the graphics card's driver refuses (wgpu's checks) is let go and the
  next drawn, in place of Bevy's ending the program for it. Not for more than a second, nor more than
  three times in ten, nor where the card is lost.
- `src/rig.rs`: a piece with a skeleton (`clips` in a look; the model's contract is
  `assets-src/README.md`, *A rigged piece*). **Built by hand, not by spawning the file's
  scene**: a kind is registered by its mesh (`Rigs::register`, in `board::Tools::piece_kit`),
  and every entity drawing that mesh is dressed with joints as its children (aimed at by
  `AnimationTargetId::from_names` along the file's node names), a `SkinnedMesh` (on its parts
  too) and an `AnimationPlayer`, so the board's dressing, picking and ghosts by mesh and material
  are untouched. `Stand` loops `stands`; `Play` plays a moment once, back to standing or the
  rest pose after. **Pieces of a kind stand apart** (#191): each starts `stands` at a place of
  its own in the clip (`rig::phase`: the nth of its kind to stand, n steps of the golden ratio
  round it), moved there once the clip is read; a moment played once starts at its first frame. A piece of two sides may be rigged: its lower half is a part of the rig, and
  `flip_pieces` plays `turns` as it lands; a die may not (`clip_problems`). **Every change of clip fades** over `FADE` (Bevy's `AnimationTransitions`);
  the rest pose is a clip the client makes per kind (`rest_clip`), so coming to hold still is playing
  it, and **once a piece has faded into it, it is stopped** (`at_rest`): a clip that plays has every joint
  written again each frame. **Any entity drawing a skinned model's part is skinned** (a loose part, as
  a rehearsal or `props::spawn` lays them, gets a rest skeleton of its own, and a model with a
  skin is registered even with no clips): Bevy draws a mesh with joints in its skinned pipeline,
  and one drawn without a `SkinnedMesh` fails the GPU's validation and quits the client. **An asset's
  id is only as good as a handle held to it**: a part nobody holds is let go and loaded again under
  another, so a kind already known takes its parts' ids again each time it is registered. **A skin
  whose binding matrices change is marked changed** (`rebind`: Bevy says they changed many times over
  while the models load): Bevy moves its joints in the GPU's buffer then but sends a still
  mesh again only when its `SkinnedMesh` changes, and drew it with another skin's joints (long
  black streaks). The
  board chooses: `choose_standing` (the nearest `MOST_STANDING` on top of
  their stacks; none with *Still pieces*; **among a table's pieces only**, those on the board or
  in a supply, so the showcase's keep the `Stand` it gave them), `play_moments` (a move's `Table::played`, through
  `rig::moments`: a placement's `arrives` on the piece it put down, the last of those alike
  there), `taken_moments` (one carried to a tray). **A piece taken off the table whose look
  has `taken` plays it where it stood and then shrinks away as that left it** (`board::Leaving`,
  no longer a `PieceAt`, `leave_pieces`; `rig::Final`: any other moment goes back to standing): one that only moved, passed or stands elsewhere in its crowd is
  not taken (`fewer_on_table`). The pieces where a battle's dice are thrown play `fights`
  (`fight_moments`, from `battle::Follow`), both sides'.
- `src/outline.rs`: a dark line round a piece (`outline` in a look, `outline/outline.wesl`): the
  piece's mesh drawn again by a child (`Shell`), a copy whose normals are averaged where faces
  meet (`shell_of`), pushed out along them in the vertex shader (skinned as Bevy's own
  `mesh.wesl` is, so it bends with a rigged piece and shares its `SkinnedMesh`; a part its bone draws larger than
  the piece, as a tool that is small in a figure's hand until it is used, has no thicker line for it), front faces
  culled, one flat color, no prepass, no shadow, never picked. Registered by mesh
  (`Outlines::register`, in `Tools::piece_kit`) and given to every entity drawing it, as
  `rig.rs` dresses; `Line` lines one entity alone. Hidden while its part is see-through. A piece that is
  `Marked` has another line outside its own, for as long as something singles it out (`mark`, `unmark`: the
  figure a hand would take, `grasp.rs`).
- `src/toggles.rs`: the keys and the *Game Options* rows that turn the table's settings on and
  off, for the run: coordinates (C) and lighting the legal moves (L, `board::ShowLegalMoves`, off
  by default; `--legal-moves` starts with it on; nothing where the look says what is lit,
  `[play] asked`).
- `src/camera.rs`: the orbit camera, which also pans (middle-drag, Shift with right-drag, W A S D). The left mouse button is kept for picking; nothing else reads
  the mouse directly, and nothing assumes there is exactly one camera. How far back it goes is
  the environment's (`Reach`); `--view` puts it somewhere for a picture (`StartView`), looking at
  the table's middle or at a place on it. A board is framed in the whole window, or where a
  status board says panels cover its sides (`Room`) or the action panel says what it covers
  along the bottom (`Floor`), back far enough for its near corners to lie between them and
  above it (`OrbitCamera::framing`), and what hangs over the board in the window too
  (`BoardBuilt::over`); a camera still where it was put follows the room as it
  changes, and once the player moves it, it is theirs. **The board is drawn in the middle of
  that room by shifting the lens** (`Lens`, `sub_view`: a `SubCameraView`), never by turning
  or moving the camera, so it still turns about the board's middle; Bevy culls by the
  projection alone, so `fit_frustum` finds the frustum again from the shifted one. The board
  and where a camera framing it was put are `Framed`. A camera may be carried somewhere by
  itself (`Glide`, `glide_step`: eased, the shorter way round), and anything the player does
  with it stops that where it is; carried home to the board's framing, it follows the room again.
- `src/free_camera.rs`: the free camera (G, or a controller's button; Esc ends it): the player
  flies anywhere within the place's bounds (`environment::Roam`, `[camera] roam`) and looks any
  way. **It is laid over the orbit camera, which goes on unseen**: it writes the camera's
  transform after everything of `camera.rs` (`camera::Orbited`), and `FreeCamera::flies` is why
  the orbit camera takes nothing from the player then. The nearer the table, the slower
  (`slowed`); the depth of field is focused on what is looked at. `Flight`, `slowed`, `landed` and
  `far_off` have no Bevy systems in them.
- `src/gamepad.rs`: a controller (an Xbox one, a Steam Controller), read by `gamepad/driver.rs`
  on gilrs, **in place of Bevy's plugin, which panics over a controller that has gone**. **Its
  gilrs-core is our copy, `vendor/gilrs-core`**: the published one loses presses, and keeps buttons
  down, as Steam passes a controller on in Windows (its README says why, and when to drop it).
  **A device like the mouse, not another way to play**: it becomes what the mouse and the keys send
  (`Device`: Bevy reads each from the window's events and from its own, so both are written),
  and what has no such event is asked for where it is done (`camera::Steer`, `FreeCamera`,
  `EscapeMenu`). Nothing else reads a gamepad. **`Plays` is what the player has in hand**, the
  controller or the mouse and keys, whichever was used last (`whose`; `Sent` tells the client's own
  events, and their echo from the window, from the player's): with the controller the pointer is
  hidden (`cursor.rs`) and a ring marks what is chosen (`gamepad/mark.rs`), or, of a map's area,
  its whole border (`gamepad/border.rs`, `border.wesl`: dashes of light running round each of its
  parts on a dark seat, and a curtain on its edge; a new light on a map must not look so). `Pad` listens to one
  controller at a time (`leads`), since Steam shows two of one, and counts the presses it hears
  (`Pad::steps`), never a button found down in a frame. `gamepad/bindings.rs` is what each button
  does and how the sticks feel (`Controller`: `[controller]` in `config.toml`, the *Controller*
  page under *Settings*; **a new action is an `Action` and its arm in `act`**), with no Bevy
  systems in it. `gamepad/jump.rs` is what is chosen (`Chosen`) and where the directional pad goes
  from there: to the next `Button` or field of the interface that way, or the next place on the
  table a click does something to, which **each module of the table says for its own things** in
  `cursor::Locate`, beside its `cursor::Sense`: a new thing to click on the table needs both.
  `follow` keeps the pointer on what is chosen, and finds what is there in its place when it is
  gone. `score`, `toward`, `nearest` and `first` have no Bevy systems in them. A test of it needs
  no controller: insert a `Gamepad`. **A virtual one (uinput) reaches the maintainer's whole
  desktop**, where Steam may turn it into clicks: send Bevy's `RawGamepadEvent`s inside the client
  instead, or make it in a virtual machine.
- `src/follow.rs`: the camera follows what the other seats play (*Game Options*' *Camera
  Follows Opponents*, `CameraFollows`, `camera_follows` in `config.toml`, on when nothing is
  kept). As each selection of another seat is shown (`Table::played`, after the pace), `aim`
  (no Bevy) says where from the selection and the positions before and after it: the positions
  it names, a battle under way (`[battle]`), the positions whose pieces changed, the track whose
  marker moved (`[track]`), where it is for what has to do with a seat's slab alone (`[slates]`)
  or within a move already followed, else the board as it is framed; the
  camera glides there from the player's angle (`camera::Glide`). **A slab is never shown large
  for what another seat does** (it was, and was too distracting): only a click does that. As the player's own turn comes the camera
  goes back to the board as framed (`Homeward`, no Bevy systems: once the last move has been
  seen, or its turn confirmed; not for a reaction asked in another's turn, nor once they have
  moved the camera). To a piece that awakens on a stage it goes whoever played it and whether it follows
  or not, and back to where it was (`attend`, `Attending::Stage`). A move between the board and what hangs
  over it is seen from where the whole board is (`far_over`), and of a globe all is seen (`Globe::all`, `room`). Not for the player's own moves,
  while an earlier position is shown, or in a run a script frames (`--view`, `--center-on`).
- `src/hud.rs`: text over the scene: the frame rate, in a debug build. Nothing else stands along
  the window's bottom: what the keys do is the menu's *Key Bindings*. Text that is only words is
  `Pickable::IGNORE`, so the wheel and clicks reach the table through it; the camera leaves the
  wheel to any UI node under the pointer.
- `src/call.rs`: calls between friends. `Call` is where one stands (the page's `js/dm-call.js`,
  with no Bevy and no sound), returning the `Effect`s to carry out; `DirectCalling` holds it and
  the voice engine, and turns them into requests. Its default opens no devices; only the plugin
  chooses them (`--no-audio-devices` keeps them off, for runs like an agent's).
- `src/voice_chat.rs`: a game's voice chat, on the game's panel (for a game with a status board,
  at the head of the board's chat tab, `status_board::chat_page`, and the rest of it,
  `status_board::voice_options`, beside the board when asked): one connection per seat in the
  call, the higher seat offering. Joining, the heartbeat and the call's own socket
  (`only=voice`) are the network thread's (`VoiceLink` in `net/mod.rs`); `changes` and `role`
  have no Bevy in them. Its default opens no devices, as `DirectCalling`'s.
- `src/voice/`: calls (stage 8), with no Bingle in it. `Engine` is a call: **a thread of its own**,
  the one exception to all network I/O being on the network thread (a frame of sound must leave
  every 20 ms; plan, decision 7). It is told who is in the call, who offers, and what the other
  ends signal (`Command`), and says what to signal back (`Event`); carrying those through the
  server is the network thread's. `peer.rs` is one person: a UDP socket and rtc's peer
  connection, following what Bingle's page does (`docs/voice.md` there), so a browser can be on
  the other end. `signal.rs` is the messages in a browser's form; `audio.rs` the microphone's
  buffer, the mix (keeping a copy of what it played) and a resampler, with no devices; `echo.rs`
  the microphone's sound cleaned as a browser cleans it (echo cancellation, noise suppression,
  gain), with what was played as the reference; `devices.rs` cpal's microphone and speaker;
  `relay.rs` a TURN relay
  for one connection, on its socket (rtc's TURN client), `fake_turn.rs` a TURN server for the
  tests; `check.rs` `--voice-check`. Tests connect two engines over loopback with no devices: **never
  open a real microphone or speaker from a test or an agent's run** (the build container reaches
  the host's sound): run clients with `--no-audio-devices`.
- `src/vr_trades.rs`: what a headset's picture gives up for speed (`--vr-trade LIST`, `vr_trade` in
  `config.toml`), nothing unless asked; what each saves is in `docs/vr-performance.md`, and measured
  again there when one changes. `src/simplify.rs` (no Bevy systems) takes corners from a model and never
  moves one, so a thinned model keeps its asset, skeleton and textures. **A model read from a file is put
  back whole whenever Bevy reads that file again** (a part of it nobody held is asked for): what changes
  a loaded mesh has to look at `AssetEvent::Modified` as well.
- `src/vr.rs`: the table in a headset (`--vr`, only in a build with the `vr` feature: OpenXR
  through `bevy_mod_openxr`). The plugin makes a camera for each eye under its tracking root;
  `seat_root` (no Bevy systems, tested without the feature) puts the root so the head is at a
  sitter's eye point. An eye is marked `scene::Headset`: lit, with none of the flat camera's
  effects. **The window's camera rests while a session runs** (`src/window_rests.rs`: `Shows`, what the
  window has instead: what the player sees, `src/eye_mirror.rs`: the first eye's picture (`MirroredEye`)
  copied in the render world once it is finished, never drawn again, and shown through
  `eye_mirror/picture.wesl`; a few words with `vr_mirror = false` in `config.toml`; or the table all the same
  with `vr_window` there or `--vr-window`), and **the second eye draws no shadows of the sun**
  (`src/eye_shadows.rs`: `ShadowsOf` the first; `shared`, no Bevy systems, fits one set of cascades
  round what both see). All cameras' cascades are the same layers of one texture, so no other
  camera that sees the sun may be drawn between the two eyes. The second eye's maps are taken out of the
  views as well (`draw_once`): Bevy gathers what is to be drawn for every view there is. A controller is a `RayPointer` at its aim; the four things asked of one (`Input`)
  and what is suggested for each kind of controller (`BINDINGS`) are data.
  `src/ray_pointer.rs`: a pointer that is a ray in the world, as one of Bevy's pointers: its
  own ray cast against what is `Pickable`, its trigger the primary button, so clicks reach
  `play.rs` as the mouse's do, and points at a `Panel`, a UI drawn into an image and hung in
  the world (compiled and tested without the feature). **The ray is not drawn** (plan, VR step 10): it says what
  it `Meets`, and what is of the interface (a panel, a handle, anything under an `OfInterface`: **a new thing to
  press that lies in the world as the table's do needs that**) lights up by itself. Only where it meets something
  else of the table is there a `bead`, and not where a figure has a strand to it (`shown_otherwise`). "The beam",
  here and in the code, is that ray. `Clickables` says which button or field of a panel a pointer is on (one that
  is turned off is none). `src/world_panel.rs` hangs one: a
  camera drawing UI into an image, and the quad showing it, which `hang` hangs in the air and `hang_in` on
  something; a hand has a strand to what may be clicked on any (`grasp.rs`). `src/vr_panels.rs`: the headset's
  menu, opened by `vr.rs` in front of the player; the game's panel, given to a panel beside
  the table while a session runs (`InHeadset`) and it is not on the slate in the player's hand, with a bar over its top edge that carries it
  and a corner that sizes it (`src/panel_grip.rs`: each a `ray_pointer::Grip`, held while the
  trigger is down and never a click; `carry` and `size` have no Bevy systems in them); and
  every other UI root of the window's, given to a screen across the table then; the escape
  menu has a panel of its own, and so has what is spread (`spread::Overlay`), opened in front
  of the player while it shows (`Open::shown`). **A new window UI root goes to that screen in a
  headset by itself**; one with a `UiTargetCamera` of its own does not. `src/vr_keyboard.rs`:
  a keyboard in the world while a field that takes typing has the focus, sending
  `KeyboardInput` as the real one does. **Run `cargo clippy --all-targets
  --features vr -- -D warnings` too when touching it**: CI does not build the feature. **A
  build with it starts in the headset by itself when a VR runtime is running**
  (`vr::runtime_running`), except in a run `--frames` or `--screenshot` limits: pass
  `--desktop` to any other run. An agent cannot see into the headset: starting `--vr` with
  SteamVR running draws in the headset the maintainer may be wearing, so say so first; with
  `XR_RUNTIME_JSON` pointing at a manifest of a runtime that is not there, it only tries the
  fallback.
  **A hand feels what its pointer is told to** (`ray_pointer::Pulse`, a message anything may write;
  `vr.rs` shakes the controller).
- `src/slab_buttons.rs`: the action panel's icons as buttons lying on the margin of the board on the
  player's side, for a headset (`ButtonsOnSlab`, on and off from a controller's button or the headset's
  menu; `--vr-ui` has them in the window for the mouse): one or the other lies there, they or what the
  seats have there (`make_way`), changed by whose impulse it is (`Follows`) and by hand. They draw from `action_panel::Now` and press through
  `action_panel::press`, so **what the panel shows and does is said once, there**; an icon's choices
  take the icons' place, after a button back. A button is a block (`models/slab_button.glb`) with the
  look's own picture raised in it (`relief`), or its words (`longer`), its band in the seat's paint; the
  one pointed at (`Pointed`) is lit by `highlight.rs` (`Lit`) and felt. **The row is as large and as near to
  the player whatever the table's size** (`table_size.rs`): `lay` lays it as on a table of its own size, and
  its node is drawn as much smaller as their room is (`rests`, `keep_size`); what hovers over it goes by what
  `Under` says (`Ground`: where, how deep, and the table's size) and is drawn as much smaller. One whose choice
  puts a new piece on the board (`Turn::brings`, a new kind of choice needs nothing more) has `grasp::Brings`. `room`, `row`,
  `lay`, `rests`, `length`, `lines`, `relief`, `over`, `longer` and `moved` have no Bevy systems in them.
- `src/slab_tooltip.rs`: what the button pointed at does (the action panel's card: its `Slot`'s words), on a
  slate of stone over the row's middle, leaning back to the eyes (`hovers`); read only, a beam goes through
  it. Its words are as large as fit (`fit`), never smaller than is read in a headset. **Where it is told is the
  player's to choose** (`ActionTips`: over the row, across the board, `hovers_across`, or nowhere; a row of the
  headset's menu and of *Settings* there, `vr_action_tips` in `config.toml`): whatever else is told a player at
  the row goes by that too, as the tokens of a pile do.
  `src/tokens_aloft.rs`: a pile looked at in a headset (`tallies.rs`), its tokens brought through the air to
  where that is told, growing and turning over as they come, and over them one more with what they come to, in
  the seat's paint (the look's `[[tallies.piles]] total`, format 96). Any press sends them back. A `Coin` for
  each, one unit wide, which the board fills (`board::fill_coins`) with the piece it is looked at as and, at its
  back, the one it lies as; a token of the pile is hidden while its coin is out. `lay`, `share`, `between` and
  `cell` have no Bevy systems in them.
  `src/stone_slate.rs`: such a slate, for whoever tells a player in a headset something: the look's own slab
  (`slates.rs`), taken from the board as it lies there (`wear_stone`; a plain one where the look has none), a
  dark tablet laid over its places (`models/slate_tablet.glb`, made as large as asked by `stretched`) and an
  interface drawn on that (`world_panel::hang_in`). **`make` one, fill its face with nodes given its camera,
  and `show` it** (`make_over`: a second tablet in the same stone). **What is on the screen is not given
  another look's material in its place**: one whose pictures are still on their way to the graphics card then
  leaves it undrawn for good, so `wear_stone` makes a new part each time. `Eyes` is where the player's eyes are, in a headset or a window. `hovers`, `fit`,
  `Showing`, `Shape`, `Coming`, `facing`, `stretched`, `spans` and `laid` have no Bevy systems in them.
- `src/grasp.rs`: the player's hands in a headset, there for as long as the controllers are tracked
  (`GraspHand`), and pieces moved by them, in every game, while the board offers some (`Graspable`, `Hands`).
  **What a hand may take is what a press may drag**, and nothing here says it: `board::offer_to_hands` offers the
  pieces on the board (`Lifts::Piece`, by `play::may_carry`; where a look has pieces chosen by a click,
  `Lifts::Picked`, by `picks::lifts`) and `board::offer_beside` what lies beside it (`Lifts::Beside`, every
  `drag::Source`, by `drag::takes_up`), so **a new thing to drag is one to grasp once it is a `Source`**. What is
  taken from beside the board is what the board then has wait in hand (`Waits`, `take_over`), and what is under the
  piece on top of a stack goes along (`GoesAlong`). A piece that a click only takes off the board is lifted off it
  (`Lifts::Off`, `play::may_take_off`) and put down anywhere but where it stood, and one that is placed with no bowl
  or supply to come from waits beside the board while there are `Hands` (`board::Kit::hand`). **A grip closed on a
  button that brings a piece (`Brings`) makes its choice and begins the same drag** (`drag::Beside::button` is where
  the button is, since it is gone by the next frame): `board::bowl_stones` lays the piece there as one of the source
  `BUTTON`, which goes to the hand (`Waits`), to its place on the board, or back. Cards are
  `card_table::offer_to_hands`'s (`Lifts::Card`). **A new kind of thing offered is to be left alone by the others' offers**
  (`board::NoLongerAnything`): one that did not know the cards took every one back in the same frame. **A hand with nothing near it points** (`GraspHand::points`, `skeleton::Pointing`): its first finger
  lies along the controller's aim and the pointer's ray comes out of its tip (`RayPointer::comes_from`), so
  **whoever wants a controller's ray asks `RayPointer::ray`, never its entity's transform**. A hand on a figure,
  with one or the slate in it, or closed about nothing (`TAPPED`) has no beam; one whose trigger is pulled
  points on until it is let go, though it comes by a figure. **A free hand is the player's own about the
  controller**, as large and turned as that is: `palm`, from where the headset says the controller is held
  (OpenXR's grip pose, `vr::Input::Palm`; `usual_grip` where it does not), or from the joints of their own hand
  (`grip_for`). **Its fingers are the player's own where they are known** (`GraspHand::fingers`,
  `grasp/fingers.rs`): by the joints the runtime tells of (`Joints`, `vr::Skeletons`: only where they are is read,
  never how they are turned), else by what they touch (`Touched`, `vr::Input::ThumbOn` and those after it: **a
  path a kind of controller does not have has all of its bindings refused**). In a hand that has something, or is
  drawn onto something, they are as made (`GraspHand::follows` eases between the two). **The ray starts where the
  finger would be held out** (`Pose::as_made`), whatever the player's does, or a trigger pulled would turn the aim
  aside. It gets smaller towards a figure
  (`large_near`, `large_on`), and what it holds grows with it as it is lifted (`grown`, by how high it is over
  what is under it). **The figure a hand would take has a line round it** (`nearest`, `mark_out`,
  `outline::Marked`), and the hand stays where the player has it: drawn onto the figure it was near, it stuck
  among many. Only as it takes hold does it go to it, and lies beside it, out of the player's line of sight
  (`beside`). **A figure in a hand is a drag
  as any other** (`drag::Press::grasped`, ended by `drag::Opened`, told of by `drag::LetGoOf`): what may go
  where is `Turn::carries_to`'s, and what is under it is found by the controller's own pointer looking
  straight down (`ray_pointer::Aims`). **It is moved only as it is drawn** (`hold` in `PostUpdate`, `unhold` in
  `First`), as `breach::shake` does, so whatever reads a piece's place in `Update` reads where it stands. On a
  crowded board the last of those alike is the one that leaves, so `board::yield_place` makes the one held that
  one, and `board::set_down` has the new one start from the hand. `grasp/skeleton.rs` binds the model
  (`models/grab_hand.glb`, which has no skeleton of its own) to its joints and bends them; `hand.wesl` draws it,
  `ground.wesl` the light over an area. **While the board waits for nothing any figure is `Graspable` with no
  gestures** (`looks_free`): picked up to be looked at, no drag, and back where it stands wherever the grip
  opens. A hand takes hold only near a figure then (`GraspHand::out`, `comes_near`; `full`
  where it has something else in it), while `Hands::out` is all of them out to move figures: the two are never
  at once. **What a hand takes hold of that is no figure is a `Handhold`** (`grasp/handhold.rs`: a corner of the
  table or the slate, an edge of the slate, all of a seat's slab, `Kind::Flat`, a globe, `Kind::Ball`), an entity with nothing drawn at it whose owner says whether it is
  `there`, and asks each hand what its grip is on (`takes`, after `grasp::Gripped`): a hand very near one is
  drawn onto it, and near an edge the grip alone takes that. A slab or a globe is a thing of its own (`Kind::is_whole`), so it is had from afar
  too, as a figure is, and comes to the hand (`GraspHand::carries`): its owner brings it. A grip closed so, or closed by a hand that is `full`
  (which lets go of what it has), is `uses_grip`: **whoever else goes by a grip lets that one be**, as the taps
  and the HUD's button do, and the map held with both (`has_use_for_grip`, known before it closes). One in the hand, to be moved or looked at, holds the moment `rig::HELD`. **What a hand has hold of is `InHand`'s to say, never `Graspable`'s**: the board takes that off every figure in the frame one is picked up to be moved. `palm`, `stretched`,
  `nearest`, `beside`, `large_near`, `grown`, `comes_near`, `looks_free`, `Hold`
  `grip_for` and all of `skeleton.rs` and `fingers.rs` have no Bevy systems in them. `--vr-hand` has one in the window, the mouse's.
  **A figure pointed at from afar is yanked over**: `far` is the one a pointing hand is on (`yank::pointed_at`:
  the nearest to the ray by the angle, and it stays that one until another is clearly nearer; else the one the ray
  meets, the rim of a bowl; of cards, `Figure::flat`, only ever the one the ray meets), with the line round
  it that one beside a hand has; the grip closed (`squeezed`, never the trigger, which is a click there) makes a `Pull` of it, and
  **nothing is asked of the turn until the `Yank`**, which is measured in the hand's own `Transform`, in the room
  the player is tracked in, so that walking about with a stick is none. Then it is picked up as one beside the
  hand is, with a `Flight` in its `InHand`: drawn on its way, over nothing it could be put on (`Aims::Nothing`),
  and in the hand like any other once that is over. `grasp/strand.rs` draws the hand's `Line` (`strand.wesl`, a
  band bent and turned to each eye in the vertex shader) along the `Bend` the figure then flies by, and to the
  place on a panel's button the beam is on (it is on the front room's layer too). `yank.rs` has
  no Bevy systems in it. `--vr-pull` has a hand in the window that points from afar, and a trigger's hold of a
  figure beside a hand is as it was.
  What a hand has put down has an arc from where it was to where it is (`src/arcs.rs`, `Turn::ways`), one for
  all that went the same way, for as long as the move is being built: only for a game whose look has
  `[action_panel]`, and only once a hand has put something down in it (`ByHand`, by `drag::LetGoOf`).
- `src/battle/flag.rs`: a flag planted where a battle is fought (`[battle.flag]`, format 105), with the emblems of
  both sides on parts of its model, in the window and in a headset: it falls into the battle's position as the
  battle begins, is heard as it strikes, stands there while the battle's card is up and is drawn up and away after.
  `board::plant_flag` plants it, behind what stands there and clear of it (`spot`), for the dice fall before
  that; a battle that was not seen to begin (`Follow::seen_to_begin`) has it standing. Its emblems have light of their
  own (`board::borne`), and every seat's is rehearsed. `spot` and `pose` have no Bevy systems in them.
- `src/battle/assign.rs`: a battle's dice given out by hand (`[battle.assign]`, format 104), in the window and in a
  headset: while the turn's next choice is the look's `action`, the other side's dice that show what the part
  under way gives out are lit (`showing`), picked up (`DiePress` in `drag::Drag`, `grasp::Lifts::Die`) and put
  down on one of the units a click would choose (`Falls`, the nearest within reach), which **is the click on
  that unit** (`play::click_at`): no rule is here. As many lie there as the view's field `left` says are still
  to be given out (`spend`), so a unit clicked takes a die off the table too, and a choice taken back puts it
  there again. `showing`, `spend` and `falls_to` have no Bevy systems in them.
- `src/table_size.rs`: how large the table is in a headset, whatever the board stands on, by any corner of the slab
  (a `grasp::Handhold`) that the player draws out or in, kept as `vr_table_size`. **The board is
  never scaled: the player's room is** (`XrTrackingRoot`'s scale, `vr::measure_room`), and the place with it
  (`environment::Stand::room`, `scene::move_out`: the seats keep their size to the player and stand further
  out). In a headset the place is as large as life at every size and with any number of seats (`TableSize::to_life`). So all that lies on a board goes on being measured in its own metres and knows nothing of it, and
  **what is the player's own is measured by their room**: a length from their eyes or hand (how far off a
  panel opens, how large a hand is, how far a stick goes) is multiplied by that transform's scale
  (`HudHead`, `HandsAt`, a pointer's `GlobalTransform`), never a constant in the world. How large it may be
  is `Stand::largest`: every seat within the place's `within` and clear of its `round`, which **a thing put
  on such a place's floor is to be added to**; on a place's own table it is `Seating::largest`, and that place says
  which of its nodes are the table (`[seating.table]`), which is made wider only once what lies on it no longer
  fits (`TableTop::wide`), its cushions going out with its edge; or, where the place says how small it may be (`least`),
  is always as wide as that needs, in the window too (so `TableSizePlugin` is in every run), the player sat again where
  its edge has moved (`TableSize::seat`). **What lies on the table that the board does not lay says how much of it that
  takes** (`Takes`: the chess clock, a card game's cloth). **The slab gets no thicker** (`table_size/slab.rs`): the root
  of a board with a `Slab` is let down into the table (`TableSize::sunk`), and what stands beside the slab lifted by as
  much, only as it is drawn, so a place in the world is taken to such a board's by that too. `AtTheEdge` is on what stands before the player at the
  table's edge. `--table-size` with `--vr-ui` shows a size in the window. `along`, `drawn`, `corner`, `measured`,
  `with_the_edge` and `TableSize` have no Bevy systems in them.
- `src/hand_slate.rs`: a slate in a headset player's left hand with the game's menu on it: **the column of
  the window's right itself** (`SideColumn`, and a seat's card), given to the slate's face while a game is watched
  there (`lay`), and for a game whose look has no status board the game's panel under it
  (`game_panel::PanelOnSlate`), which the chat or the moves cover while open. Such a slate comes up by itself as the
  game begins (`bring_up`); put away before and after play, the panel stands beside the table as `vr_panels.rs` has
  it. What is written on the face is larger (`side::written`). `side::OnFace` says how large that face is, and **whatever
  of the column goes by the window's size goes by that instead** (`status_board::fit_face`,
  `card::stands_on`: the card and its leaf over the board, one at a time; the voice chat's options over the
  chat's page): a new part of it that stands beside the board in the window needs a place there. It is
  placed from the hand that has it (`HandsAt`, which `vr.rs` tells it; `held`), brought up by `HandSlate`, its tabs
  turned by `TurnTab`; what the card of words says of what a beam is on is said at its foot (`say`).
  `src/hand_slate/prompt.rs`: what the player is asked now, on a second tablet in the same stone
  (`stone_slate::make_over`): the plaque's words (`game_panel::turn_words`) as a player in a headset is told
  them (`in_a_headset`: **a new hint that names a mouse or a key needs its words there**), and whose turn it
  is on another seat's. `src/hand_slate/size.rs`: its four corners, by which either hand
  sizes the slate, out of the hand that has it or the corner across (`way`; `SlateSize`, kept
  as `vr_slate_size`); **whatever is placed on the slate is placed at its own size and grows with it**.
  `src/hand_slate/held.rs`: which hand has it, and by what place on it (`Held`): that hand's grip lets go of it,
  to float where it is, and either hand's takes it again by an edge. Both go by `grasp::Handhold`, and nothing is
  drawn for either. `src/hand_slate/touch.rs`:
  what a beam may click on the slate is lit (`touch.wesl`, a quad over the face, in the scene) and felt once.
  **It goes by `ui_widgets::Button` and `TextInput`**: a new thing to click on the board has one of them, or it
  is neither lit nor felt there. `src/hand_slate/relief.rs`: what is on the slate stands out of it, a block for
  each part, whose front is the face's own picture higher up (three meshes, made again only where something
  moves). **What a part is, whoever draws it says** (`panel_art::Raised`: a `Sheet` with its rim, a `Plate`, a
  `Slip`, a `Boss`, `Flat`); another `Button` is a plate, or a boss where it is round. **A panel drawn over
  another is a `Sheet`**, or what it covers stands up through it. A beam ends on what stands there
  (`ray_pointer::Relief`). `src/hand_slate/back.rs`: B, while the player looks at the slate or points at it
  (`AtSlate`), goes a step back in what is read there (`StepBack`) and never in the move: **a new page or
  panel on the slate has its step there**. `held::{Held, is_near}`, `size::way`, `touch::{is_same, on_face}`,
  `relief::{stand, outline, Meshes}` and `back::is_looked_at` have no Bevy systems in them.
  `--vr-slate` holds it before the window's camera, the mouse its beam. **A node under a beam is `Hovered`
  as one under the mouse is** (`ray_pointer::lend_hover`; Bevy's own goes by the mouse alone).
- `src/run_limit.rs`: `--frames` and `--screenshot`.
- `src/gpu_memory.rs`: what the renderer's allocator is asked (wgpu's `MemoryHints`): blocks
  too large for the 256 MB window a card without a resizable BAR maps for the processor, so
  uploads wait in system memory. In that window, once it is crowded, a write runs hundreds of
  times slower and the client draws 10 frames a second (plan, decision 15). **When the client
  is slow, run it with `--frame-times` on the maintainer's desktop before changing the
  scene**: under gamescope the same build may be fast.
- `src/frame_times.rs`: what `--frame-times` logs: how long the frame took by the wall clock
  (`frame_wall_time`; Bevy's `frame_time` in a debug build is the game's clock's, a fixed step in a run a
  script limits), and each drawing pass on the processor and on the graphics card.
- `src/telemetry.rs`: `--telemetry FILE`, every frame written down: what it took and had, the game's own work and
  each pass on the processor and the graphics card, with the program's memory and each core's use once a second and
  a summary of the slow frames at the end. **The systems only look at clocks and send what they saw**; the file is
  written, and the system asked, on a thread of its own (`Writer`, which `main.rs` starts before the app and ends
  after it). Bevy does not say which frame the passes' times that come back are of, so the drawing records the
  frame's number among them (`stamp`, `collect`). `vr.rs` tells it what the headset's runtime says of each frame
  (`tell_display`). `telemetry/record.rs` is the file's lines and the summary, with no Bevy in it; **no line has a
  name, an address, a room or a game in it**, and a new one keeps to that.
- `src/frame_pace.rs`: the most frames a second the window draws (60 by default; `max_fps` in
  `config.toml`, `--max-fps`; stepped by *Settings, Graphics*, `next_limit`; a run a script limits
  ignores the config's): each frame ends waiting for the next to be due. Not in a headset,
  whose runtime paces it to the headset's display: there `vr_refresh_rate` (`--vr-refresh`) is
  the rate asked of the headset itself (`HeadsetRate`, asked by `vr.rs` as the session starts,
  where the runtime has `XR_FB_display_refresh_rate`), never the PC monitor's.
- `scripts/release-build.sh`: a release for one platform (Linux, Windows, the Steam Frame), as
  `.github/workflows/release.yml` runs it on every merge into main, with the compiled
  dependencies from a cache (plan, decision 11). The Frame's is cross-built against Valve's
  sysroot (`scripts/frame-sysroot.sh`); `scripts/openxr-loader.sh` builds the OpenXR loader a
  Linux build ships in `lib/`. `scripts/release-json.sh` writes the
  release's `release.json` (the version and `API_VERSION`), which a server that offers the
  builds reads. **Every merge is a release**: `scripts/release-version.sh` gives it the next
  patch of `Cargo.toml`'s major and minor (whose version stays `MAJOR.MINOR.0-dev`) and the
  workflow tags the merge with it; `scripts/release-stamp.sh` writes it into the build, never
  into a commit; `scripts/release-latest.sh` keeps an older merge's release, published last,
  from taking GitHub's "latest" from a newer one. Major and minor are raised by hand in `Cargo.toml`, in a pull request, and
  only when the maintainer asks; **never push a tag by hand**.
- `src/version.rs`: the client's version as the player sees it, at the foot of the login
  screen and of the escape menu (`SHOWN`).
- `src/update/`: the client's own update from its server (issue #150; docs/releases.md,
  *Updating in place*). The network thread holds an `Updater` (`mod.rs`): `Request::LookForUpdate`,
  sent once a run by `panel.rs` from a player's start holding the link channel, on the main
  screen, connected; `Request::Update` with the answer; `Reply::Update` with its news.
  `panel.rs` asks the question, shows the download with *Stop*, says what came of it (its words
  in `WORDS`, under keys for the client's catalogs to come), and once the new program is in
  place starts it and quits, only with no game open. `archive.rs` unpacks a release's `.tar.gz` or `.zip` into a new folder, **hostile
  input** read strictly: regular files and folders under the one top folder only, names any
  system can make (no `..`, absolute path, link, device name or two names alike but for case),
  within a count and a size, and anything else refuses the whole archive and removes the folder.
  Modes in the archive are ignored. `offer.rs` decides, as one plain function (`decide`), whether
  `GET /api/client` offers this copy a build: only a release run as `bingle-3d` by a player, on
  Linux or Windows x86_64, from `config.toml`'s server, a newer version compared as numbers, and a
  signature that checks for the client's own platform; to install, or only to be told of where
  the program's folder cannot be written. `download.rs` fetches the build offered on the network
  thread, a range at a time as a look's files are, into `<cache>/update/<sha256>.part` (never
  beside the program), going on from a part already there; `check` reads it through one handle
  (length, SHA-256, signature once more) and returns that handle rewound, to unpack from. A
  build that fails is deleted; one that did not all come is kept. `install.rs` puts a checked
  build in place: staged inside the program's folder (`.update-<version>`), its program tried
  with `--version` and the options it will start with, then the other files and the program
  last, file by file, the old program kept as `bingle-3d.previous` (`PREVIOUS`, which takes no
  game links over). Linux renames over the running program; Windows moves it aside first. Each
  step is stopped short in the tests, and `tidy` (run by `LinkChannelPlugin` at a release's
  start, once it holds the channel) leaves a client that starts. `restart` starts the new
  program with the options `carried` keeps and `--updated-from`, which starts straight in and
  waits for the old copy to let go of the channel. No Bevy in any of them.

## Dependencies and Bevy

- **Keep the dependency list short**, as Bingle does. Say why before adding a crate. No async runtime
  (networking runs on its own thread with blocking clients); `rustls` with *ring*, never OpenSSL or
  aws-lc-rs (which needs cmake and nasm on Windows). Today: `bevy`, `ureq` (pinned to 3.5, for the
  `unversioned` transport API `src/net/tls.rs` uses), `rustls`, `ring`, `webpki-roots`, `serde`,
  `serde_json`, `toml`, `tungstenite` (only its `handshake` feature: TLS is ours), and for voice
  `rtc` (its `crypto-ring` feature only), `rusty-opus`, `cpal` (which Bevy's audio already builds),
  `bytes` (rtc's packets) and `sonora` (WebRTC's audio processing in Rust: echo cancellation);
  on Windows only, `windows-sys` (its registry, to open links here; Bevy already builds it); and, only
  with the `vr` feature, `bevy_mod_openxr` and `bevy_mod_xr` (by git revision until released for
  this Bevy: plan, decision 10) and `openxr`, which they already build.
  `flate2` (which Bevy's PNG reading already builds) inflates a release's archives for the
  client's update; their containers are read by `src/update/archive.rs`, not by a crate.
  `sysinfo` (which Bevy already builds) says the program's memory and each core's use for `--telemetry`.
  Bevy's `jpeg` feature reads the scanned textures.
- **The API's schema**: `schema/` holds the JSON Schema of the API version the client targets
  (`API_VERSION` in `src/net/api.rs`), copied from Bingle's `docs/api.schema.json`, and a test reads
  the smallest and fullest messages it allows with the client's types. When the client starts using
  something a newer minor version added, copy that version's schema and raise `API_VERSION` with it:
  the client then refuses servers older than that. A new major version is a deliberate upgrade.
- **Bevy is pinned to one minor version** (0.20). An upgrade is its own pull request. Bevy's API
  changes every release, so check a type or field in the crate's source under
  `~/.cargo/registry/src/` rather than from memory; the compiler's suggestions are usually right.
- `rust-toolchain.toml` pins the compiler for every machine and CI; `rust-version` in `Cargo.toml`
  is Bevy's minimum.
