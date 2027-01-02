//! Per-game appearance: how this client draws a game, beyond the generic defaults (`look.rs`).
//! Bingle's ADR 0124 leaves how things look to each client; these files are where this one keeps
//! a game's own look, as data (TOML), never code. A game without one is drawn the generic way.
//!
//! The files are `assets/appearance/*.toml`. Each names the games it is for by the server's
//! game id, and may give:
//! - `pieces.<piece id>`: the glTF `model` a piece is drawn as (with no `pieces`, all of them are
//!   the generic stone; a look with any names every kind the game has, since what it does not name
//!   is never shown as what a move would put down, `kinds.rs`), how it `stands` (`Stands`), and a
//!   `material` of its own, when it is not its seat's; `parts` of its model drawn in materials of their own, whoever's it is (a
//!   picture inlaid in a tile); or, for a piece of two sides (`sides.rs`), the material of each of its
//!   model's two parts (`sides`) and which side each seat's are up (`up`); and the piece a move
//!   of it `leaves` where it started (a disc dropped in a ring that then moves), shown while
//!   the move is built, since the server does not say; and how high above its foot what stands
//!   on it is put (`rests_at`), where that is below its top (a cup with a hollow a ball sits in);
//!   and how large it is drawn against its model (`size`: 1.4 is nearly half as large again),
//!   which everything that follows from how large it is follows (`PieceLook::scale`); and a
//!   `picture` of it, an image file shown where the panels show a piece rather than the table
//!   (a seat's card), with `pictures` by the color word where one seat's differs;
//! - `seats.<color>.pieces` and `.goal`: the material a seat's pieces are made of, and that
//!   its goal's edges are stained; `.paint`, what the panels draw the color as (`colour` in a
//!   file of format 1, still read); `.parts`, the material of a part of its pieces' models, by
//!   the part's name, where one seat's differs from another's (a ring's trim, gold on one
//!   seat's and silver on the other's). A color no seat plays may have one too, for the pieces
//!   that are nobody's;
//! - `materials.<name>`: those materials (`look::MaterialSpec`); one may be drawn flat, as a
//!   cel is inked (`shading = "toon"`, with `bands` of light and how much of the sun the darkest
//!   has, its `shade`: `toon.rs`), or be exactly its color whatever the light
//!   (`shading = "unlit"`), or be a flame, an engine at work or a rift (`flame.rs`, `engine.rs`,
//!   `rift.rs`);
//! - `board.on`: `points` for a game played where the board's lines cross, as Go is, rather
//!   than in its spaces (the default, `cells`); `table` for one played on the table itself, with
//!   no board, its positions unseen until lit. The web page's `style: points` and `style: free`
//!   are its own choice of the same; the API does not say it. `board.marks.<game id>`: positions marked on that
//!   game's board, as a Go board's star points are: each a position's id (a dot cut as the lines
//!   are), or `{ at, material, ring }`, a dot of a material of this file's with, if it says, a
//!   thin ring round it of another (where a count that wins is reached). `board.margin`: a wider margin of wood
//!   round the positions, in their spacing (room for a score kept on it, or for the seats'
//!   emblems); `board.material`: what the board itself is made of, a material of this file's
//!   (a slab of stone), in place of the wood the player chose; `board.front = "viewer"`: the
//!   seat this client plays sits in front of the board, the others round it in the order of
//!   play, for a board that is nobody's side's (a map), where the first seat does without
//!   (`seating.rs`);
//! - `board.on = "areas"` and `board.areas`: a board that is a picture, with an area of any
//!   outline for each position (a map): the `picture` (a material of this file's), the `size`
//!   it lies at, the `canvas` its outlines are measured on, and `at.<position id>`, each area's
//!   `outline` (one polygon or several), where its pieces `stand`, the `room` free round there,
//!   and a `plate` it is drawn as, if the picture does not show it, whose material may be a
//!   picture of the area (`pictured`) (`AreasLook`, `areas.rs`);
//!   and how far the picture lies `sunk` below the board's top, in a hollow cut as deep; and
//!   how wide the `line` it draws between two areas is, which a mark round an area of the last
//!   move is drawn over, as wide (`last_move.rs`); and which areas stand higher than the picture, how
//!   much and with sides of what (`relief`: its `heights`, `sides` and `others`, `relief.rs`); and where
//!   webs are spun (`webs`: the view's badge for it, `webs.rs`); and what
//!   stands on it that is no piece (`landmarks.<name>`: a building, `landmarks.rs`), and an area of it that
//!   may be a globe hanging over it (`globe`, `globe.rs`);
//! - `board.gather = "crowd"`: the pieces at one position stand side by side round its middle,
//!   in the room it has, where they are otherwise a stack (the default, `stack`), each a model
//!   of its own, and every piece of the board as small as the fullest position needs to fit
//!   (`crowd.rs`); `board.crowd_least`: how small they may be drawn to fit, against their full
//!   size (0.6 without);
//! - `bowls`: a bowl of its stones for each seat, beside the board: the bowl's model, the heap of
//!   stones in it, and the material the bowl is made of;
//! - `card.pictures.<game id>`: the picture on the game's card in the main screen's list (an
//!   image under `pictures/`), made by `assets-src/card_pictures.py`, which writes this table too,
//!   or by hand; a game of a family with none has the family's, and one with neither a blank space;
//! - `card.frame`: what the picture that script has the client draw frames: the whole `board` (the default),
//!   or only the sample's `pieces`, close, for a game whose sample is a few pieces to show;
//! - `tints.<key>`: how a position the view tints with a key of the game's legend is drawn
//!   (`tints.rs`): a `piece` of this file laid on it (a tile), or a `stamp` of a material
//!   printed on it. A key without one is not drawn;
//! - `badges.<key>`: how a badge the view marks a position with, by a key of the game's legend,
//!   is drawn (`badges.rs`): a `piece` of this file, nobody's, standing among the position's
//!   pieces where they stand side by side, or lying under them where they are a stack. A key
//!   without one is not drawn. It may carry one piece of its position (`carries`): the one of
//!   a `color` whose kind the view names for the position in a map of its own (`kinds`, the
//!   map's name in the view), which stands on it and not among the others. Its piece plays its
//!   `clips`' `arrives` as a move puts it there and `taken` as one takes it off, and may have a
//!   sound for each (`sounds`, `{ arrives, taken }`). One that `covers` another badge goes
//!   over that one's piece, where there is one, and only there; one with a place of its own on
//!   a position's picture (`at`) lies there, and not among the pieces; it may be another piece on some
//!   positions than on the rest (`pieces`); one with a few figures for a position (`labels`) has them
//!   floating before its foot; one `heralded` is told on a banner and followed by the camera as a move
//!   puts it there, whoever plays it;
//! - `supply`: how what each seat has left to place lies beside the board (`lie`: on its
//!   `edge`, the default for a flat piece, or `flat`, its face up to be seen), and, for a game
//!   whose view counts it rather than its reserves, the view's `counter` and the choice that
//!   `take`s one (`supply.rs`); or that it is not laid on the table at all (`off_table`), for
//!   a game whose own choices bring its pieces on (on its action panel);
//! - `score`: a seat's score as the view counts it (`counter`), kept on a row of dots on the
//!   board's margin at the seat's right hand, one for each point its win wants, each with a
//!   `piece` of the seat's own on it once that piece has left the board (`trays.rs`);
//! - `stock.counts`: the view's count of each kind of piece both seats have still to place (a
//!   draft's tiles), shown beside the board.
//! - `bag`: a bag the pieces are drawn from, standing beside the board (`bags.rs`): its `model`
//!   and what its cloth and its `cord` are made of. A seat's reserve is then what it has drawn
//!   and not yet placed, though it starts with none: each kind lies in a pile of its own in the
//!   seat's supply, with room for as many as a seat may `hold`, and a piece that joins a pile
//!   is carried there out of the bag. The game's panel counts what is left in it, as the view
//!   does (`ext.view.supply`);
//! - `move_tiles`: the view's move cards, each a tile of wood beside the board with the squares
//!   a piece may go to stamped on a grid (`move_tiles.rs`): where they are in the view, the
//!   choice a click on one makes, and their wood and inks;
//! - `cards`: a card game's table, laid out here rather than by a vocabulary the client knows
//!   (`card_table.rs`): where each of its zones lies (`piles.<zone>.at`, in metres, the whole
//!   centred on the table by itself) and how its cards lie (`spread`), the choice a click on it
//!   makes (`click`), which choices are made together, several in any order, before the one
//!   that plays them (`together`: the start of their values), and the view's score sheet to
//!   show beside the game (`sheet`, by its name in the view). A game of several seats gives
//!   the zones each seat has (`piles.<zone>.seat`, on the seat's own terms), and is laid round
//!   the table, seen from the seat this client plays: a hand `held` (the player's fanned up
//!   to them, the others' standing in the air), a trick `played` (each card towards who
//!   played it), and the choice a click on a card in hand makes (`play`);
//! - `grid`: the view's board of choices, lines of boxes, as a board on the table
//!   (`choice_grid.rs`): where it lies, the picture of each box and line by the view's name
//!   for it, and the choice a click on a box makes;
//! - `markers`: a piece that stands for each seat, in front of it (`seat_markers.rs`): the
//!   piece by the seat's color word, the materials it is stained when the view puts seats
//!   on sides, and the choices clicks on them make (a team picked by its members);
//! - `seat_boards`: a board of words lying in front of each seat (`seat_boards.rs`), a player
//!   board: its `size`, the `material` it is made of, and the `lines` under the seat's label,
//!   the look's own words, the same on every seat's board;
//! - `emblems`: a piece set into the board's margin on each seat's side (`emblems.rs`): for
//!   each color word its `base`, sunk into the board (`sunk`), and the `piece` standing in the
//!   middle of it, both pieces of this file, drawn `size` times as large as they are; while
//!   it is a seat's impulse, light in its paint rises round its own (`light`: how far out), so
//!   who is to play is read off the board's edge;
//! - `tallies`: what each seat has, counted on the table beside its emblem (`tallies.rs`):
//!   `counters`, each a counter of the view as a piece with its number engraved beside it (`counter`,
//!   `piece`, `at`, `number`); `piles`, each a counter as that many of a piece in stacks
//!   (`counter`, `piece`, `at`, `most` in a stack), which the seat that holds them may look
//!   at when the view says what each is worth (`values`, and `faces`, the piece for each
//!   worth), and those it has turned face up, which anybody may look at (`shown`); `figures`, how large the numbers are, `cut`, a paint their cut is tinted with, and
//!   `rim`, a line round each in its seat's paint.
//! - `slates`: a slab beside each seat's emblem with places cut in it (`slates.rs`), each
//!   with the view's words written in it and, where the view says, a tablet lying in it with
//!   words of its own: the view's list of a seat's places (`sockets`), the pieces the slab and
//!   a tablet are (`slate`, `tablet`), where the slab lies (`at`), where each place is on the
//!   slab's model (`places`, `floor`) and the room words have in a place and on a tablet's
//!   face (`socket_words`, `face`, `tablet_words`), the words' `ink`; and the view's tablets
//!   a choice offers, by the action each is chosen with (`offered`), which are then shown
//!   large to be chosen among. A click on a slab shows it large to anybody.
//! - `captives`: a light round each seat's emblem for each piece one of its details holds
//!   (`captives.rs`), in the paint of its color: the detail (`detail`, by its id) and where the
//!   lights are on the emblem's base (`lights`: how far out, how many places round it, where the
//!   first is, how large each and how high). A seat's card says of each of its pieces who holds
//!   it, by the same detail.
//! - `pool`: a pool of water beside a seat's emblem, there while the pieces of one of its
//!   details (`detail`) stand in it (`pools.rs`): the colors of the seats that may have one
//!   (`seats`), the piece round it (`rim`), where it lies (`at`), the water on the rim's model
//!   (`level`, `water`), how deep and where they stand in it (`deep`, `room`), and its paint
//!   (`color`, `light`).
//! - `track`: a row of round spaces cut into the board's margin, where its sides leave room
//!   (`track.rs`): one for each number of a list in the view (`view`, `spaces`), the number
//!   engraved on its floor in `ink` with a line round it in `rim`, and one more past them with
//!   a piece lying in it (`end`);
//!   a marker, a dark beacon in its `marker` paint rising round the space the view says
//!   (`at`); each space `size` across, `gap` apart and `sunk` deep. What lies beside each seat's
//!   emblem keeps it clear as far along its side as `[emblems] reach` says. With `corner`, the
//!   row turns one of the margin's corners in an arc, where one is free (`true`: the one with
//!   the most room; `"right"`, format 71: the one at the player's right hand). With `zigzag`
//!   (format 104) the spaces lie in two lanes by turns, so the row is shorter. With `lit`, the
//!   number of the space the marker stands in has its line in that paint, made bright.
//! - `banner`: a banner over the table as the round's phase changes (`banners.rs`): the view's
//!   key that says the phase (`phase`), and the one that counts the rounds (`round`), and the
//!   words for each phase, by its value (`phases`); a phase with no words has no banner. And the
//!   one that says whose turn it is while another seat is asked something in it (`turn`, format
//!   56): `{"seat": 2, "n": 7}`, the seat and which of the game's turns it is.
//! - `banner.art`: every banner drawn in the look's own art (`banners/art.rs`, format 55): the
//!   lettering of its heading (`face`), a picture in greys along its top (`border`, its size
//!   `border_size`, the line it runs along `border_line`), drawn in the seat's paint and moving,
//!   the seat's emblem over its middle in the status board's medallion (`medallion_size`), what a
//!   phase's is painted in (`paint`) and its emblem (`phases`), a small picture before a word of
//!   the game's (`marks`), icons for actions the action panel has none for (`icons`), and the
//!   picture of the button that says a turn has been read (`ok`, format 56).
//! - `banner.end`: how the game ended, on a banner of its own (`banners/standings.rs`, format
//!   73): its scene (`scene`), the counters of the view that say who could have won (`qualify`,
//!   at its most) and by what they are placed (`rank`), the words over those that could not have
//!   (`apart`) and for a game everybody lost (`lost`), the counters shown of each seat (`values`)
//!   and its tokens (`tokens`).
//! - `wheels`: a choice among orders the seats may play in, shown as a wheel for each
//!   (`wheels.rs`): `order`, the view's map of the orders, by the choice's value; for each of
//!   the `choices` its `base`, a piece of this file, and the `way` its order runs round it;
//!   and each seat's piece by its color word (`seats`), lying on the wheel `radius` from its
//!   middle, `size` times as large as on the board; and `picks`, the choices that name a seat
//!   (which plays first), each by the seat's color word, shown as the piece of that seat's emblem
//!   (format 61);
//! - `panel.counters`: the view's counters of each seat shown under its name in the game's
//!   panel (a score, tricks taken).
//! - `status`: a board of the seats at the table and what each has, in a panel of its own
//!   (`status_board.rs`), in place of the seats' lines in the game's panel: its pictures (the
//!   `frame` round it and each seat's `plaque`, cut in nine by `frame_cut` and `plaque_cut`, and
//!   the plaque's `plaque_paint`, drawn in the seat's paint; the `medallion` the seat's emblem
//!   sits in and its `medallion_glow`; a `divider` under its heading; the `first_mark`), the
//!   typeface of its headings and figures (`face`), each seat's emblem by its color word
//!   (`emblems`), the view's key that names the first player (`first`), numbers of the view's
//!   own maps in its heading (`globals`), each seat's counters of the view in order (`values`,
//!   each with its `icon`, shown as a figure, a slot for each up to its most, or a meter towards
//!   it: `show`), and the pieces of a seat's detail shown as their portraits, lit while some
//!   are out of it (`portraits`). Its tabs (format 48): the seats, the game's chat and its
//!   history, each a page of the board (`tabs`: a tab's `plate` at rest, under the pointer and
//!   chosen, cut in nine by `plate_cut`, each tab's icon, the `badge` the chat's unread lines are
//!   counted on, and the `page` the chat and the history are drawn on, cut by `page_cut`;
//!   `chat`: the `field` a message is written in, its `send`, the voice chat's head (`voice`)
//!   and its buttons, and the ring round somebody who `speaking`; `history`: a move's `row`,
//!   the row looked at, the steps `first`, `back`, `next` and `live`, and *Show again*'s
//!   `again` and `stop`). A seat's card (format 51, `card`): the game's book of reference it is
//!   drawn from (`codex`, docs/codex.md), and its pictures, for each piece, book, task and page
//!   of it; `card.pictures` are the entries' own, by `folio/entry` or an entry's id alone (a
//!   topic's lies across the head of its page). Under the heading a line may tell a track of the
//!   view's (format 71, `track`): its `icon` and `label`, its numbers in a row, the one the
//!   marker stands at in the paint `lit`, and the picture `end` for the place past the last.
//! - `waiting` (format 71): a picture that moves where the status board's crest and the action
//!   panel's have their middle, while the server is waited for to answer the player's move
//!   (`crest_wait.rs`): its frames in rows on one `picture`, `columns` by `rows` of them, each
//!   drawn `size` across, all of them in `seconds`.
//! - `play.lit`: the actions whose selections' positions are always lit, whether the player
//!   lights the legal moves or not (a ring that may be removed, on a table with no board); and
//!   `play.asked`, the positions lit whenever a click on one is all the turn can go on by (an
//!   area asked for once an action is chosen); and `play.on_badges`, the choices whose position
//!   is shown by a badge's piece glowing there, in place of its being lit.
//! - `action_panel.costs` and `action_panel.facts`: what each choice of the action panel costs
//!   now (`view`: the view's map of it, by the choice's value), drawn on its icon and said on
//!   its card (`words`, `{}` the number), and what the view says of each kind of piece the seat
//!   has (`view`: the seat's list of them, by `id`), on the card of a choice that stands for one
//!   (`words`: each a field and how it is said);
//! - `action_panel.icons`: a card of icons along the window's bottom for the actions a seat may
//!   take (`action_panel.rs`): each the `actions` it stands for (by a selection's `action`), its
//!   `picture`, and the piece a choice of it stands for where its selections name none
//!   (`pieces`); the rest of what may be chosen is a tile with its label. An icon may stand
//!   for choices too (`choices`: a choice's value, or the start of several's, ending in `*`),
//!   and be a `menu` (its `label` and `hint`): it is on the panel only while it has a choice
//!   open, and always shows its choices beside it, even one. A menu that `folds` (format 108) is
//!   one only while its choices are of several pieces: while they are of one, they stand on the
//!   panel themselves. One with `stays` offers, among
//!   them, what a click on one of the seat's own pieces does where it stands (`action`, by a
//!   selection's, one that ends where it began; its `label`, `hint` and `picture`): chosen,
//!   the pieces it may be done with glow, and a click on one does it. Such an icon is on the
//!   panel whether anything of it is open or not, and shows all it has, what is not open faint.
//! - `action_panel.pictures`: a picture for any choice the panel shows as a tile, by the
//!   choice's value, which its tile shows in place of its words; `action_panel.marks`, a small
//!   picture the bar draws beside a tile's words, which it keeps.
//! - `action_panel.bar`: the panel drawn in the look's own art (`action_panel/bar.rs`): a
//!   `frame` round the bar with a `crest` over its middle (raised by `crest_rise`) whose eye
//!   (`crest_eye`) opens in the player's paint on their turn, each choice a `tile` with its `tile_paint` drawn in the
//!   seat's paint (all three cut in nine: `frame_cut`, `tile_cut`), a cost on a `coin`, a
//!   piece's picture in a `ring`, the row of choices on a `ledge` over the tile that opened it
//!   (`ledge_cut`, and the room round the row, `ledge_inset`), the move sent by a `seal` whose
//!   `seal_glow` breathes in the paint once it may be; its lettering (`face`) and each tile's
//!   label under its picture (`labels`).
//! - `action_panel.submit`: the choices that end a seat's turn (Done), each drawn as the panel's
//!   *Submit*, which makes it and sends the move once it is whole.
//! - `action_panel.picks` and `action_panel.against`: the choices that name a color's pieces
//!   (`picks`: the choice's value and the color), each made by a click on one of those pieces
//!   where its selection goes, which glows red; and the kinds of piece each action's selections
//!   are against where they name none (`against`: by a selection's `action`). Without the
//!   action there, any of the color's pieces.
//! - `action_panel.moves`: the selections that move one of the seat's own pieces (by a
//!   selection's `action`). Once the panel's icon for them is chosen, or while the move goes
//!   on after one, each piece one may move glows in the seat's paint, in place of the positions
//!   it moves from, and a click on it picks it up: where it may go is lit.
//! - `action_panel.offer`: a sacrifice. The selections that offer up one of the seat's own
//!   pieces where it stands (`choose`: by a selection's `action`, its piece at its `from`),
//!   each made by a click on one of them, which glows; a piece offered stays on the board and
//!   plays its `offers` moment, then goes round in its `offered` one. The choices that take
//!   every piece offered off the board (`take`), which the player makes even when nothing else
//!   may be chosen (a tile with the choice's label).
//! - `action_panel.gives`: a piece the seat must give up (one captured, one lost), chosen on the
//!   board: the selections that name one where it stands (`choose`: by a selection's `action`,
//!   its piece at its `to` or `from`). Each piece one may name glows pale gold, a click on one
//!   chooses it, and it glows red and stands there until the move is sent; until then a click
//!   on another chooses that instead. `post`: what the name of a piece that stands on a badge
//!   starts with, where the selections tell it from the others of its kind there; `of`: the
//!   view's key that says whose pieces they are where they are not the seat's own (a color).
//! - `action_panel.unseen` (format 78): the selections (by `action`) that put a piece down which
//!   is seen only once the move is played (one that arrives with a scene of its own): nothing
//!   stands see-through where it would go.
//! - `action_panel.end` (format 79): a tile that ends the seat's turn, beside the one that sends
//!   the move, in a game where a seat that has made its move may still go on (`label`, `hint`).
//!   The view's key `says` tells what a choice of `submit` does now: ends the turn (`whole`) or
//!   a part of it (`part`); it is there only while the seat takes such a turn. `ends`: the
//!   selections (by `action`) that end the turn as they are (a pass). The bar's `end_seal` is
//!   its picture.
//! - `battle`: a battle the view describes, shown while it is fought (`battle.rs`): the
//!   view's battle (`view`), the card's heading (`title`), the battle's `parts` in order and
//!   how each is said, the part the dice are rolled in (`roll`), what a die's `faces` mean,
//!   how what each side takes is said (`results`), and the pictures on its dice's sides in
//!   place of pips (`pictures`). `battle.assign` (format 104): what was rolled is given out by
//!   hand too, the enemy's dice picked up and put down on the units they fall to
//!   (`battle/assign.rs`): the `action` whose selections give one out, the view's field of a side
//!   that says how many are `left` to give out to its units, and what each of the `parts` that
//!   give something out does, as `faces` says it. `battle.flag` (format 105): what is planted where the
//!   battle is fought, with both sides' emblems on it (`battle/flag.rs`).
//! - `first` (format 105): a piece lying on the board's rim beside the seat that plays first, pointing the
//!   way the turns go round the table (`first.rs`).
//!
//! - `format`: the format of appearance file it is written in ([`FORMAT`]), which a look a
//!   server offers must say (`downloads.rs`): one written for a later format is left out.
//!
//! A file is for the games its `games` name and for those made from them with setup options
//! (`g~x`, made from `g`: Bingle's ADR 0028), unless another names such a game whole; what a
//! file says by game id is read the same way ([`said_of`]).
//!
//! The private folder (plan, decision 2) adds files of its own, for the games of Bingle's
//! private overlay (ADR 0127), read here as these are; a game the server marks private is
//! shown only when one of them is for it (`Appearances::private_games`), or the server offers
//! a look for it. A look a server offers is read here too, once it is fetched and checked
//! (`Appearance::downloaded`).

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::assets;
use crate::look::{self, MaterialSpec};
use crate::net::api::SeatDef;

/// The format of appearance file this client reads. A file says the format it was written in
/// (`format`, 1 when it does not); one written for a later format is not read. Raise it when a
/// file this client reads would be read otherwise by an older one, and say what changed here:
/// - 1: the first (2026-11-26).
/// - 2: a seat's `colour` is its `paint` (2026-11-27, Bingle's ADR 0154). A file of format 1
///   that says `colour` is still read; a client that reads only 1 leaves a file of 2 out.
/// - 3: `bag` (2026-11-29): a client that reads only 2 would refuse the key, and draw the game
///   with nothing its seats drew.
/// - 4: `[play] lit`, and a mark of `board.marks` that is a table with a `material` and a
///   `ring` of its own (2026-11-29): a client that reads only 3 would refuse both.
/// - 5: a piece's `rests_at` (2026-11-29): a client that reads only 4 would refuse the key.
/// - 6: a piece's `size` (2026-11-29): a client that reads only 5 would refuse the key.
/// - 7: `[board] on = "areas"` and `[board.areas]` (2026-12-01): a client that reads only 6
///   would refuse both.
/// - 8: `[board] gather` and `crowd_least` (2026-12-01): a client that reads only 7 would
///   refuse both.
/// - 9: `[seat_boards]` (2026-12-01): a client that reads only 8 would refuse the key.
/// - 10: a material's `shading`, `bands` and `shade` (2026-12-01, #171): a client that reads only
///   9 would refuse the keys.
/// - 11: a piece's `clips` (2026-12-02, #172): a client that reads only 10 would refuse the key.
/// - 12: a piece's `outline` (2026-12-02, #174): a client that reads only 11 would refuse the
///   key.
/// - 13: `[badges]` (2026-12-02, #187): a client that reads only 12 would refuse the key.
/// - 14: a badge's `carries` (2026-12-02, #189): a client that reads only 13 would refuse the
///   key.
/// - 15: a piece's `picture` and `pictures` (2026-12-04): a client that reads only 14 would
///   refuse the keys.
/// - 16: `[action_panel]` (2026-12-04): a client that reads only 15 would refuse the key.
/// - 17: `[supply] off_table`, and an action panel's `costs` and `facts` (2026-12-04): a client
///   that reads only 16 would refuse the keys.
/// - 18: `[battle]` (2026-12-05): a client that reads only 17 would refuse the key.
/// - 19: a piece's `rises`, and the moments `calls` and `rises` (2026-12-05): a client that
///   reads only 18 would refuse the key.
/// - 20: an action panel's `submit`, `picks` and `against` (2026-12-05): a client that reads
///   only 19 would refuse the keys.
/// - 21: `[board] material`, a margin of up to 6, and `[emblems]` (2026-12-05): a client that
///   reads only 20 would refuse the keys.
/// - 22: `[wheels]` (2026-12-05): a client that reads only 21 would refuse the key.
/// - 23: `[tallies]`, and a material's `shading = "flame"` (2026-12-05): a client that reads
///   only 22 would refuse them.
/// - 24: an action panel's `offer`, and the moments `offers` and `offered` (2026-12-05): a
///   client that reads only 23 would refuse the key.
/// - 25: `[slates]` (2026-12-06): a client that reads only 24 would refuse the key.
/// - 26: `[play] asked` (2026-12-06): a client that reads only 25 would refuse the key.
/// - 27: `[card] frame` (2026-12-06): a client that reads only 26 would refuse the key.
/// - 28: `[captives]` (2026-12-06): a client that reads only 27 would refuse the key.
/// - 29: a tint's `glow` (2026-12-06): a client that reads only 28 would refuse the key.
/// - 30: `[action_tray]` (2026-12-06): a client that reads only 29 would refuse the key.
/// - 31: `[bag.tray]` (2026-12-06): a client that reads only 30 would refuse the key.
/// - 32: an action panel's `moves` (2026-12-06): a client that reads only 31 would refuse the key.
/// - 33: a picture board's `sunk` (2026-12-06): a client that reads only 32 would refuse the key.
/// - 34: a material's `waves` (2026-12-06): a client that reads only 33 would refuse the key.
/// - 35: `[track]` and `[emblems] reach` (2026-12-07): a client that reads only 34 would refuse
///   the keys.
/// - 36: a tally's `burns` and a board's `round` (2026-12-07): a client that reads only 35 would
///   refuse the keys.
/// - 37: `[environment] suggests` (2026-12-12): a client that reads only 36 would refuse the key.
/// - 38: `[sounds] roll`, `rise` and `taken` (2026-12-12): a client that reads only 37 would
///   refuse the keys.
/// - 39: `[track] corner` (2026-12-12): a client that reads only 38 would refuse the key.
/// - 40: `[banner]` (2026-12-12): a client that reads only 39 would refuse the key.
/// - 41: `[board] front` (2026-12-13): a client that reads only 40 would refuse the key.
/// - 42: `[battle] pictures` (2026-12-13): a client that reads only 41 would refuse the key.
/// - 43: `[track] lit` (2026-12-13): a client that reads only 42 would refuse the key.
/// - 44: `[play] choose_alone` (2026-12-13): a client that reads only 43 would refuse the key.
/// - 45: a picture board's `line` (2026-12-13): a client that reads only 44 would refuse the key.
/// - 46: `[status]` (2026-12-13): a client that reads only 45 would refuse the key.
/// - 47: an action panel's `bar`, `pictures` and `marks` (2026-12-13): a client that reads only
///   46 would refuse the keys.
/// - 48: a status board's `tabs`, `chat` and `history` (2026-12-14): a client that reads only 47
///   would refuse the keys.
/// - 49: an action bar's `plaque`, `plaque_cut`, `plaque_inset`, `plaque_ink` and `back`
///   (2026-12-14): a client that reads only 48 would refuse the keys.
/// - 50: a piece's `stands = "front"` (2026-12-14): a client that reads only 49 would refuse the
///   value.
/// - 51: a status board's `card` (2026-12-19): a client that reads only 50 would refuse the key.
/// - 52: a status board's `line` (2026-12-21): a client that reads only 51 would refuse the key.
/// - 53: a picture board's `layers` (2026-12-21): a client that reads only 52 would refuse the
///   key.
/// - 54: a picture board's `ice` (2026-12-21): a client that reads only 53 would refuse the key.
/// - 55: `[banner.art]` (2026-12-21): a client that reads only 54 would refuse the key.
/// - 56: `[banner] turn` and `[banner.art] ok` (2026-12-21): a client that reads only 55 would
///   refuse the keys.
/// - 57: a badge's `sounds` (2026-12-21): a client that reads only 56 would refuse the key.
/// - 58: a piece's `sea` (2026-12-21): a client that reads only 57 would refuse the key.
/// - 59: an action panel icon's `choices` and `menu`, and the panel's `gives` (2026-12-21): a
///   client that reads only 58 would refuse the keys.
/// - 60: an area's `pictured` plate, and the environment's `pedestal` (2026-12-21): a client
///   that reads only 59 would refuse the keys.
/// - 61: a picture board's layer's `icon`, and `[wheels.picks]` (2026-12-22): a client that
///   reads only 60 would refuse the keys.
/// - 62: a badge's `covers` and `heralded`, the `sound` of a picture board's `ice`, and
///   `[play] at_once` (2026-12-22): a client that reads only 61 would refuse the keys.
/// - 63: `[pool]` and `[action_panel] named` (2026-12-22): a client that reads only 62 would
///   refuse the keys.
/// - 64: `[banner] opens`, `[banner.art.scenes]` and a map layer's `sheet` and `patches`
///   (2026-12-22): a client that reads only 63 would refuse the keys.
/// - 65: a piece's `blizzard` (2026-12-22): a client that reads only 64 would refuse the key.
/// - 66: the environment's `inlay` and `sitter` (2026-12-22): a client that reads only 65 would
///   refuse the keys.
/// - 67: `[banner] silent` (2026-12-22): a client that reads only 66 would refuse the key.
/// - 68: `[status] page` and `heading_hover` (2026-12-22): a client that reads only 67 would
///   refuse the keys.
/// - 69: a piece's `icebound`, and a badge's `at` (2026-12-22): a client that reads only 68 would
///   refuse the keys.
/// - 70: an action panel icon's `stays`, `[action_panel] named` for a piece that then goes
///   somewhere, a heading of `[banner] opens` that ends in `*`, a banner scene's `paint` and
///   `[sounds] fight` (2026-12-22): a client that reads only 69 would refuse the keys.
/// - 71: `[waiting]`, `[status.track]`, `[track] corner = "right"`, the pictures of the rest of the
///   voice chat in `[status.chat]`, `[status.history] replay` and `whole`, and `[battle] banner`
///   (2026-12-22): a client that reads only 70 would refuse the keys.
/// - 72: `[status.track] plate` and `plate_hover`, and a track with no `label` (2026-12-22): a
///   client that reads only 71 would refuse the keys, and a track without one.
/// - 73: `[banner.end]` and a banner scene's `title` (2026-12-22): a client that reads only 72
///   would refuse the keys.
/// - 74: a piece's `umbra` (2026-12-22): a client that reads only 73 would refuse the key.
/// - 75: a picture board's `pit` (2026-12-23): a client that reads only 74 would refuse the key.
/// - 76: a piece's `mire` (2026-12-23): a client that reads only 75 would refuse the key.
/// - 77: a piece's `masque` and `abyss` (2026-12-23): a client that reads only 76 would refuse the
///   keys.
/// - 78: `[action_panel] unseen`, and a tallies pile's `turned` and `sum` (2026-12-23): a client
///   that reads only 77 would refuse the keys.
/// - 79: `[action_panel.end]` and an action bar's `end_seal` (2026-12-23): a client that reads
///   only 78 would refuse the keys.
/// - 80: a picture board's `pieces`, its layer of them (2026-12-23): a client that reads only 79
///   would refuse the key.
/// - 81: a badge's `labels` (2026-12-23): a client that reads only 80 would refuse the key.
/// - 82: a piece's `breach`, and the moments `dives` and `breaches` of its `clips` (2026-12-23): a
///   client that reads only 81 would refuse the key.
/// - 83: an abyss's `within` (2026-12-23): a client that reads only 82 would refuse the key.
/// - 84: a piece's `spring`, a breach's sound `stirs`, the moments `surfaces` and `springs` of a piece's
///   `clips`, `[dazed]`, and the sounds `passes` and `fails` (2026-12-24): a client that reads only 83
///   would refuse the keys.
/// - 85: a badge's `pieces` and `[[status.holdings]]` (2026-12-24): a client that reads only 84 would
///   refuse the keys.
/// - 86: `[board.areas.relief]` (2026-12-24): a client that reads only 85 would refuse the key.
/// - 87: areas with heights on a board where some ice over or burn away, and a height for one that not
///   every game of the look has (2026-12-24): a client that reads only 86 would refuse the first, and
///   stand a block where the second is not.
/// - 88: a material's `space`, and a picture board's `under` and `[board.areas.links]` (2026-12-24): a
///   client that reads only 87 would refuse the keys.
/// - 89: `[board.other]`, and how high a picture board's links rise (`[board.areas.links] highest`)
///   (2026-12-25): a client that reads only 88 would refuse the keys.
/// - 90: the moment `held` of a piece's `clips` (2026-12-25): a client that reads only 89 would take it for an
///   action the game does not have.
/// - 91: `[board.areas.landmarks]`, and a material's `shading = "engine"` (2026-12-26): a client that reads
///   only 90 would refuse them.
/// - 92: a piece's `pyramid` (2026-12-26): a client that reads only 91 would refuse the key.
/// - 93: `[rite]` (2026-12-26): a client that reads only 92 would refuse the key.
/// - 94: `[captives] lights` (2026-12-26): a client that reads only 93 would refuse the key. The pen of 28
///   (`pen`, `at`, `floor`, `room`) is no longer laid.
/// - 95: `[board.areas.globe]` (2026-12-26): a client that reads only 94 would refuse the key.
/// - 96: `[[tallies.piles]] total` (2026-12-26): a client that reads only 95 would refuse the key.
/// - 97: a material's `shading = "rift"` (2026-12-26): a client that reads only 96 would refuse it.
/// - 98: a piece's `gateway` (2026-12-27): a client that reads only 97 would refuse the key.
/// - 99: a piece's `slumber` (2026-12-27): a client that reads only 98 would refuse the key.
/// - 100: a piece's `genesis` (2026-12-27): a client that reads only 99 would refuse the key.
/// - 101: a piece's `moonlit`, and the second clip of what stands in a scene (`then`) (2026-12-27): a client
///   that reads only 100 would refuse the keys.
/// - 102: a piece's `nova` (2026-12-27): a client that reads only 101 would refuse the key.
/// - 103: `[scourge]` (2026-12-27): a client that reads only 102 would refuse the key.
/// - 104: `[battle.assign]`, and `[track] zigzag` (2026-12-27): a client that reads only 103 would refuse
///   the keys.
/// - 105: `[first]`, `[battle.flag]`, `[sounds] moves`, and a piece's `sounds` (2026-12-28): a client that
///   reads only 104 would refuse the keys.
/// - 106: a globe over the board (95) may hang lower than 0.4 m (2026-12-28): a client that reads only 105 would
///   refuse the height.
/// - 107: `[board.areas.webs]`, a layer that lies `between` the areas, and a material's `wind` (2026-12-29): a
///   client that reads only 106 would refuse the keys.
/// - 108: an action panel icon's `folds` (2026-12-31): a client that reads only 107 would refuse the key.
/// - 109: a piece's `depths`, and the moments `sinks` and `surges` of its `clips` (2026-12-31): a client that
///   reads only 108 would refuse the key.
/// - 110: a piece's `hellmouth` (2026-12-31): a client that reads only 109 would refuse the key.
/// - 111: `[board.areas.pit.strike]` (2027-01-02): a client that reads only 110 would refuse the key.
/// - 112: `[play.on_badges]` (2027-01-02): a client that reads only 111 would refuse the key.
pub const FORMAT: u32 = 112;

/// The most icons an action panel may have (`ActionPanelLook::icons`).
pub const MOST_ICONS: usize = 16;

/// The smallest and the largest a look may say a piece is, against its model
/// (`PieceLook::size`): beyond them it is another model's work.
pub const SIZES: std::ops::RangeInclusive<f32> = 0.3..=3.0;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    /// The format it is written in ([`FORMAT`]).
    pub format: Option<u32>,
    /// The games this is for, by the id the server gives them. A look a server offers is for
    /// the game it came with, whatever it says.
    #[serde(default)]
    pub games: Vec<String>,
    #[serde(default)]
    pub pieces: BTreeMap<String, PieceLook>,
    #[serde(default)]
    pub seats: BTreeMap<String, SeatLook>,
    #[serde(default)]
    pub materials: BTreeMap<String, MaterialSpec>,
    #[serde(default)]
    pub board: BoardLook,
    #[serde(default)]
    pub card: CardLook,
    /// A bowl of its stones for each seat, beside the board.
    pub bowls: Option<BowlLook>,
    /// The trays a seat keeps what it captures in (`trays.rs`), when the game counts that.
    #[serde(default)]
    pub trays: TrayLook,
    /// A seat's score kept on the board's margin with its own pieces, one on each of a row of
    /// dots, when the view counts it (`trays.rs`).
    pub score: Option<ScoreLook>,
    /// How the pieces a seat has left to place lie, and where they are counted when the view
    /// counts them rather than the reserves (`supply.rs`).
    pub supply: Option<SupplyLook>,
    /// How the walls the view says stand between positions are drawn, and placed (`fences.rs`).
    pub fences: Option<FenceLook>,
    /// The kind of piece what follows a move of two parts is shown as while the move is built
    /// (an arrow shot from where a piece landed), by its id in `pieces`. The server says only
    /// where a move aims, not that it puts anything there; without this nothing is shown there
    /// (a capture aimed at a piece where it stands).
    pub aimed: Option<String>,
    #[serde(default)]
    pub sounds: SoundLook,
    /// (format 71) What moves in the crests of the status board and the action panel while the
    /// server is waited for to answer the player's move (`crest_wait.rs`).
    pub waiting: Option<WaitingLook>,
    /// (format 84) Stars wheel round the head of each piece the view's `dazed` lists: those the last
    /// selection sent where they are by another's power (`daze.rs`). Not for a player whose pieces are
    /// still.
    pub dazed: Option<DazedLook>,
    /// (format 93) A rite a seat performs is shown over the whole map (`rite.rs`): whose and from where, the
    /// view says (`ext.view.rite`).
    pub rite: Option<RiteLook>,
    /// (format 103) An area a seat scourges is seen to be: the air over it is torn open, and a beam comes down
    /// (`scourge.rs`). Whose, where and how hard, the view says (`ext.view.scourge`).
    pub scourge: Option<ScourgeLook>,
    /// How the positions the view tints are drawn, by the legend's key (`tints.rs`).
    #[serde(default)]
    pub tints: BTreeMap<String, TintLook>,
    /// How the badges the view marks positions with are drawn, by the legend's key
    /// (`badges.rs`).
    #[serde(default)]
    pub badges: BTreeMap<String, BadgeLook>,
    /// What both seats have still to place, counted in the view, beside the board.
    pub stock: Option<StockLook>,
    /// A bag the pieces are drawn from, beside the board (`bags.rs`).
    pub bag: Option<BagLook>,
    /// A card game's table, laid out as this file says (`card_table.rs`).
    pub cards: Option<CardsLook>,
    /// How its deck is shuffled and dealt (`deal.rs`), for any card game, a patience too.
    #[serde(default)]
    pub dealing: DealingLook,
    /// The view's move cards, drawn as tiles beside the board (`move_tiles.rs`).
    pub move_tiles: Option<MoveTilesLook>,
    /// The view's board of choices, as a board on the table (`choice_grid.rs`).
    pub grid: Option<GridLook>,
    /// A piece that stands for each seat, in front of it (`seat_markers.rs`).
    pub markers: Option<MarkersLook>,
    /// A board of words lying in front of each seat (`seat_boards.rs`).
    pub seat_boards: Option<SeatBoardsLook>,
    /// A piece set into the board's margin on each seat's side, lit while it is the seat's
    /// impulse (`emblems.rs`).
    pub emblems: Option<EmblemsLook>,
    /// (format 105) A piece on the board's rim beside the seat that plays first, pointing the way the turns go
    /// round (`first.rs`). Only with `[emblems]`.
    pub first: Option<FirstLook>,
    /// A choice among orders the seats may play in, shown as a wheel for each (`wheels.rs`).
    pub wheels: Option<WheelsLook>,
    /// Choices shown as pieces in a row along the window's bottom (`action_tray.rs`).
    pub action_tray: Option<ActionTrayLook>,
    /// What each seat has, counted beside its emblem (`tallies.rs`).
    pub tallies: Option<TalliesLook>,
    /// A slab beside each seat's emblem with places cut in it, and tablets lying in them
    /// (`slates.rs`).
    pub slates: Option<SlatesLook>,
    /// The pieces each seat holds of others', as lights round its emblem (`captives.rs`).
    pub captives: Option<CaptivesLook>,
    /// A pool of water beside a seat's emblem, there while something stands in it (`pools.rs`).
    pub pool: Option<PoolLook>,
    /// A row of round spaces cut into the board's margin, and a marker in one (`track.rs`).
    pub track: Option<TrackLook>,
    /// A card of icons for the actions a seat may take (`action_panel.rs`).
    pub action_panel: Option<ActionPanelLook>,
    /// A banner over the table as the round's phase changes (`banners.rs`).
    pub banner: Option<BannerLook>,
    /// A board of the seats at the table and what each has, in a panel of its own
    /// (`status_board.rs`).
    pub status: Option<StatusLook>,
    /// A battle the view describes, shown while it is fought (`battle.rs`).
    pub battle: Option<BattleLook>,
    /// What the game's panel shows of each seat.
    #[serde(default)]
    pub panel: PanelLook,
    /// How playing a seat is shown.
    #[serde(default)]
    pub play: PlayLook,
    /// Where the table may stand while the game is watched.
    #[serde(default)]
    pub environment: EnvironmentLook,
    /// Read from the private folder (`assets::read_private`): its games are shown when the
    /// server marks them private.
    #[serde(skip)]
    pub private: bool,
    /// Offered by the server, fetched and checked (`downloads.rs`).
    #[serde(skip)]
    pub downloaded: bool,
}

/// The view's board of choices (`ext.view.<view>`: `lines`, each with an `id`, an `icon` and
/// its `boxes`, each with an `id`, an `icon`, a `state` (`open`, `crossed`, `covered` for one
/// out of the game, or `chosen`, the one left) and the seat it was crossed `by`), as a board
/// lying on the table: a tile for each box with its picture on it, a line's own picture at its
/// head, and on a box a seat crossed that seat's marker, small (`markers`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridLook {
    pub view: String,
    /// The choice a click on an open box makes: this, the line's id, `-`, the box's id.
    pub choice: String,
    /// Its middle on the table (x across, z towards the player's side), in metres.
    pub at: [f32; 2],
    /// A box's side, in metres (34 mm when not said).
    #[serde(rename = "box")]
    pub box_size: Option<f32>,
    /// The picture of a box or a line, by the view's name for it (its `icon`): a file of the
    /// client's, square, covering a tile. One with none is a blank tile.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
    /// The picture on a box that is out of the game.
    pub covered: Option<String>,
    /// What the board is made of, and what rims the box left on a line: materials of this
    /// file's. The board's wood, and brass, without.
    pub material: Option<String>,
    pub rim: Option<String>,
}

/// A piece that stands for each seat, in front of it, and wherever else the seat is marked (on
/// a box of the grid it crossed, small).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkersLook {
    /// The piece of each seat, by the seat's color word: its id in `pieces`.
    pub pieces: BTreeMap<String, String>,
    /// Where a seat's stands, on the seat's own terms: to its right, and from the table's
    /// middle towards it, in metres.
    pub seat: [f32; 2],
    /// How big the one in front of a seat is against its model (1 when not said), and how
    /// big a small one (0.4 when not said).
    pub size: Option<f32>,
    pub small: Option<f32>,
    /// What a marker's first part is made of: a material of this file's.
    pub material: String,
    /// The parts of its model drawn in its seat's own material (`seats.<word>.pieces`, or the
    /// seat's color as a lacquer): a plinth, and what else tells whose it is from across the
    /// table (its eyes). One name, or several.
    #[serde(default, alias = "seat_part", deserialize_with = "one_or_several")]
    pub seat_parts: Vec<String>,
    /// The view's list of the seats on one side (`ext.view.<sides>`), once there are sides:
    /// the markers of those seats are made of `on`, the others' of `off`, in place of
    /// `material`, so partners are seen to be.
    pub sides: Option<String>,
    pub on: Option<String>,
    pub off: Option<String>,
    /// The seat the view names (`ext.view.<ringed>`, a seat's number) has a ring round its
    /// marker's foot, of this material (`ring`).
    pub ringed: Option<String>,
    pub ring: Option<String>,
    /// The choices clicks on the markers make: the start of their values, which go on with
    /// the seats they name, joined by `-` (`team-2-3`). A click on a seat's marker chooses
    /// it, or lets it go; the choice is made once no other names more seats than those
    /// chosen, or by a click on the player's own marker.
    #[serde(default)]
    pub choose: Vec<String>,
    /// The choice that names no seat, made by a click on the player's own marker with none
    /// chosen.
    pub alone: Option<String>,
}

/// A name, or a list of them.
fn one_or_several<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        One(String),
        Several(Vec<String>),
    }
    Ok(match Names::deserialize(d)? {
        Names::One(name) => vec![name],
        Names::Several(names) => names,
    })
}

/// A board of words lying in front of each seat, for a game whose seats each keep one (a
/// player board): thin, turned to read from its seat, with a band in the seat's paint, the
/// seat's label in large letters (the server's, so the look names no seat), and under it
/// these lines, the same on every seat's board (`seat_boards.rs`). It only shows. The words
/// are engraved in the client's own glyphs, which are small letters and figures: capitals are
/// drawn as their small letters, and anything else but a space is left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatBoardsLook {
    /// How wide it is and how deep, from its far side to its seat's, in metres
    /// ([`crate::seat_boards::SIZES`]); `seat_boards::SIZE` when not said. Read through
    /// [`SeatBoardsLook::size`].
    pub size: Option<[f32; 2]>,
    /// What it is made of: a material of this file's. A pale wood when not said, which the
    /// engraving reads on.
    pub material: Option<String>,
    /// The look's own words under the label, a line each: `seat_boards::LINES` lines at the
    /// most, each of `seat_boards::LINE_MOST` characters at the most. A line too long for the
    /// board's width is drawn as small as fits.
    #[serde(default)]
    pub lines: Vec<String>,
}

impl SeatBoardsLook {
    /// How wide and how deep a seat's board is: what the look says, kept within what one may
    /// say, or the usual size.
    pub fn size(&self) -> Vec2 {
        use crate::seat_boards::{SIZE, SIZES};
        match self.size {
            Some(size) if size.iter().all(|v| v.is_finite()) => {
                Vec2::from_array(size).clamp(Vec2::splat(*SIZES.start()), Vec2::splat(*SIZES.end()))
            }
            _ => SIZE,
        }
    }
}

/// A seat's emblem set into the board's margin on its side, for a game whose seats each have
/// one (a side's sign): a base sunk into the board, the seat's own piece in the middle of
/// it, and, while it is that seat's impulse, light in the seat's paint rising round it
/// (`emblems.rs`, `highlight::Beacon`), so who is to play is read off the board's edge. They
/// only show. The board's margin must be wide enough to hold them (`board.margin`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmblemsLook {
    /// Each seat's, by its color word. A seat whose color is not named has none.
    #[serde(default)]
    pub seats: BTreeMap<String, EmblemLook>,
    /// How large they are drawn, against what their pieces are drawn at on the board (a
    /// number in [`SIZES`]; 1 without): a piece that is also a badge on the map may be a seat's
    /// emblem several times as large. Read through [`EmblemsLook::scale`].
    pub size: Option<f32>,
    /// How deep a base is set into the board, in metres at its model's size, as a piece's
    /// `rests_at` is said: that much of it, from its foot up, is under the board's top. None of
    /// it without; never more than its height.
    pub sunk: Option<f32>,
    /// How far out from a base's middle its light rises, in metres at its model's size: its
    /// rim. Half its model's width without.
    pub light: Option<f32>,
    /// How far along its side what lies beside an emblem reaches, to its seat's left and to
    /// its right of its middle, as what lies beside it is placed (`at`): what else the margin
    /// holds (`[track]`, the other seats' emblems) keeps clear of that. Without, as far as its
    /// base and the pieces beside it reach (`board::emblem_group`), which it never cuts short.
    pub reach: Option<[f32; 2]>,
}

/// A piece on the board's rim beside the seat that plays first, pointing the way the turns go round the table
/// (`first.rs`), for a game whose look has `[emblems]`. Its model points to its own left (-x) as it is read from
/// its +z side.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirstLook {
    /// The view's key whose value is the first player's seat, or a list of seats whose first it is
    /// (`ext.view.<view>`).
    pub view: String,
    /// The view's key that says which way play goes round: 1 or more in the game's own order of its seats,
    /// less than nothing against it. Always in their order without.
    pub way: Option<String>,
    /// The piece: its id in `pieces`. Nobody's: it wears its own material.
    pub piece: String,
    /// Where it stands from the middle of the seat's emblem, to the seat's right and towards the seat, as a
    /// tally's place is said.
    pub at: [f32; 2],
}

impl FirstLook {
    fn problems(&self, pieces: &BTreeMap<String, PieceLook>, emblems: bool) -> Vec<String> {
        let mut out = Vec::new();
        if !pieces.contains_key(&self.piece) {
            out.push(format!("first: no piece {}", self.piece));
        }
        if self.view.trim().is_empty() || self.way.as_ref().is_some_and(|w| w.trim().is_empty()) {
            out.push("first: a key of the view with no name".into());
        }
        if !self.at.iter().all(|m| m.is_finite() && m.abs() <= 1.0) {
            out.push("first: at is within a metre of the emblem's middle".into());
        }
        if !emblems {
            out.push("first: stands beside [emblems], which there are none of".into());
        }
        out
    }
}

/// One seat's emblem (`EmblemsLook::seats`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmblemLook {
    /// The piece set into the board's margin: its id in `pieces`.
    pub base: String,
    /// The piece standing in the middle of the base, where the base's look says what is on it
    /// rests (`rests_at`): its id in `pieces`. The base alone without. Its own `size` says how
    /// large it is against the base (a sign that fills the base's floor).
    pub piece: Option<String>,
}

impl EmblemsLook {
    /// How large the emblems are drawn against their pieces: the look's `size` kept within
    /// [`SIZES`], or 1.
    pub fn scale(&self) -> f32 {
        match self.size {
            Some(size) if size.is_finite() => size.clamp(*SIZES.start(), *SIZES.end()),
            _ => 1.0,
        }
    }

    fn problems(&self, pieces: &BTreeMap<String, PieceLook>) -> Vec<String> {
        let mut out = Vec::new();
        if self
            .size
            .is_some_and(|s| !(s.is_finite() && SIZES.contains(&s)))
        {
            out.push(format!(
                "emblems: a size from {} to {}",
                SIZES.start(),
                SIZES.end()
            ));
        }
        if self.light.is_some_and(|l| !(l.is_finite() && l > 0.0)) {
            out.push("emblems: light is how far out it rises, above nothing".into());
        }
        if self.reach.is_some_and(|[left, right]| {
            !(left.is_finite() && right.is_finite() && (-1.0..=0.0).contains(&left))
                || !(0.0..=1.0).contains(&right)
        }) {
            out.push("emblems: reach is to the left (no more than 0) and the right (no less), within a metre".into());
        }
        if self.seats.is_empty() {
            out.push("emblems: for no seat".into());
        }
        for (word, emblem) in &self.seats {
            let Some(base) = pieces.get(&emblem.base) else {
                out.push(format!("emblems: no piece {} for {word}", emblem.base));
                continue;
            };
            if let Some(id) = &emblem.piece
                && !pieces.contains_key(id)
            {
                out.push(format!("emblems: no piece {id} for {word}"));
            }
            if let Some(sunk) = self.sunk {
                let height = assets::model_span(&base.model).map(|(low, high)| high - low);
                if !(sunk >= 0.0 && height.is_none_or(|h| sunk <= h)) {
                    out.push(format!(
                        "emblems: sunk {sunk} is not between the foot and the top of {}",
                        emblem.base
                    ));
                }
            }
        }
        out
    }
}

/// A choice among orders the seats may play in, shown as a wheel for each of them over the
/// darkened table (`wheels.rs`): a piece of the look, each seat's own piece lying on it in the
/// order the choice gives, the first at the top, and a click on a wheel makes its choice and
/// sends the move. Which way round a wheel its order runs is the look's to say, as is whatever
/// its piece shows of that (an arrow carved in it).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelsLook {
    /// Where the view lists the orders: `ext.view.<order>.<choice>` is the seats in the order
    /// the choice of that value gives, as their numbers.
    pub order: String,
    /// Each choice that is shown as a wheel, by its value.
    #[serde(default)]
    pub choices: BTreeMap<String, WheelLook>,
    /// Each seat's piece on a wheel, by its color word: its id in `pieces`. A seat whose color
    /// is not named has its place left empty.
    #[serde(default)]
    pub seats: BTreeMap<String, String>,
    /// A choice of one of the seats, shown the same way: each choice of the turn's that names a
    /// seat, by its value, and the color word of the seat it names. While every choice the turn
    /// offers is one of these, each is that seat's emblem (`[emblems]`), large.
    #[serde(default)]
    pub picks: BTreeMap<String, String>,
    /// How far from a wheel's middle the seats' pieces lie, in metres at its model's size, as
    /// a piece's `rests_at` is said (which says how high on it they lie).
    pub radius: f32,
    /// How large the seats' pieces are drawn on a wheel, against what they are drawn at on
    /// the board (a number in [`WHEEL_SIZES`]; 1 without): a piece that fills the middle of an
    /// emblem is one of several round a wheel. Read through [`WheelsLook::scale`].
    pub size: Option<f32>,
}

/// One choice's wheel (`WheelsLook::choices`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WheelLook {
    /// The piece the wheel is: its id in `pieces`.
    pub base: String,
    /// Which way round it the seats lie in the choice's order, seen from above.
    #[serde(default)]
    pub way: Way,
}

/// A way round a wheel, seen from above.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    #[default]
    Clockwise,
    CounterClockwise,
}

/// The smallest and the largest a look may say the seats' pieces are on a wheel, against what
/// they are on the board (`WheelsLook::size`).
pub const WHEEL_SIZES: std::ops::RangeInclusive<f32> = 0.1..=3.0;

/// The most wheels shown side by side (`WheelsLook::choices`).
pub const MOST_WHEELS: usize = 4;

impl WheelsLook {
    /// How large the seats' pieces are drawn on a wheel against on the board: the look's
    /// `size` kept within [`WHEEL_SIZES`], or 1.
    pub fn scale(&self) -> f32 {
        match self.size {
            Some(size) if size.is_finite() => size.clamp(*WHEEL_SIZES.start(), *WHEEL_SIZES.end()),
            _ => 1.0,
        }
    }

    fn problems(
        &self,
        pieces: &BTreeMap<String, PieceLook>,
        emblems: Option<&EmblemsLook>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        for (choice, color) in &self.picks {
            if !emblems.is_some_and(|e| e.seats.contains_key(color)) {
                out.push(format!(
                    "wheels: no emblem for {color}, which {choice} picks"
                ));
            }
        }
        if self.order.is_empty() {
            out.push("wheels: order names the view's map of the orders".into());
        }
        if !(self.radius.is_finite() && self.radius > 0.0) {
            out.push("wheels: radius is how far out the seats' pieces lie, above nothing".into());
        }
        if self
            .size
            .is_some_and(|s| !(s.is_finite() && WHEEL_SIZES.contains(&s)))
        {
            out.push(format!(
                "wheels: a size from {} to {}",
                WHEEL_SIZES.start(),
                WHEEL_SIZES.end()
            ));
        }
        if self.choices.is_empty() || self.choices.len() > MOST_WHEELS {
            out.push(format!("wheels: from 1 to {MOST_WHEELS} choices"));
        }
        for (choice, wheel) in &self.choices {
            if !pieces.contains_key(&wheel.base) {
                out.push(format!("wheels: no piece {} for {choice}", wheel.base));
            }
        }
        for (word, id) in &self.seats {
            if !pieces.contains_key(id) {
                out.push(format!("wheels: no piece {id} for {word}"));
            }
        }
        out
    }
}

/// Choices shown as pieces of the look floating in a row along the window's bottom, over the
/// table, while the turn offers any of them (`action_tray.rs`): a choice of how many to draw as that
/// many stones. Each is that many of a piece, in the seat's own color, grouped; the pointer over
/// one glows it in the seat's paint, and a click makes its choice. The table may be looked
/// around and clicked as ever beside them.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionTrayLook {
    /// The choices shown, left to right.
    #[serde(default)]
    pub choices: Vec<ActionTrayChoice>,
}

/// One choice in the tray (`ActionTrayLook::choices`): its value (an action's id), the piece it is
/// shown as (its id in `pieces`), and how many of it (1 without).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionTrayChoice {
    pub choice: String,
    pub piece: String,
    pub count: Option<usize>,
}

/// The most choices in a tray, and the most pieces one is shown as.
pub const MOST_IN_TRAY: usize = 8;
pub const MOST_IN_TRAY_CHOICE: usize = 4;

impl ActionTrayChoice {
    /// How many of its piece it is shown as: the look's `count`, or 1.
    pub fn count(&self) -> usize {
        self.count.unwrap_or(1).clamp(1, MOST_IN_TRAY_CHOICE)
    }
}

impl ActionTrayLook {
    /// The choice of this value, if the tray shows it.
    pub fn choice(&self, value: &str) -> Option<&ActionTrayChoice> {
        self.choices.iter().find(|c| c.choice == value)
    }

    fn problems(&self, pieces: &BTreeMap<String, PieceLook>) -> Vec<String> {
        let mut out = Vec::new();
        if self.choices.is_empty() || self.choices.len() > MOST_IN_TRAY {
            out.push(format!("action_tray: from 1 to {MOST_IN_TRAY} choices"));
        }
        let mut seen = BTreeSet::new();
        for c in &self.choices {
            if !seen.insert(&c.choice) {
                out.push(format!("action_tray: {} twice", c.choice));
            }
            if !pieces.contains_key(&c.piece) {
                out.push(format!(
                    "action_tray: no piece {} for {}",
                    c.piece, c.choice
                ));
            }
            if c.count
                .is_some_and(|n| !(1..=MOST_IN_TRAY_CHOICE).contains(&n))
            {
                out.push(format!(
                    "action_tray: {}: a count from 1 to {MOST_IN_TRAY_CHOICE}",
                    c.choice
                ));
            }
        }
        out
    }
}

/// What each seat has, counted on the table beside its emblem (`tallies.rs`), for a game whose
/// look has `[emblems]`: counters of the view (`ext.view.seats.<seat>.counters`), each as a
/// piece of the look with its number beside it, or as that many of a piece in stacks. Where
/// each lies is said from the emblem's middle as its seat sees it, in metres at the size of
/// the emblem's base's model (as an emblem's `light` is): how far to the seat's right, and how
/// far towards the seat. What lies beyond the board's edge lies on the table.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TalliesLook {
    /// The counters shown as a piece and a number.
    #[serde(default)]
    pub counters: Vec<TallyLook>,
    /// The counters shown as that many of a piece, in stacks.
    #[serde(default)]
    pub piles: Vec<StacksLook>,
    /// How large a number's figures are: the side of a figure's cell (a figure about four
    /// tenths of that high and three tenths wide), in the same metres. [`FIGURES`] without.
    pub figures: Option<f32>,
    /// The paint the numbers' cut is tinted with, sRGB: the engraving's own is cut wood's (a
    /// dark bottom, brown walls), and this is multiplied into it, so a board of stone may have
    /// a cut of stone. As it is without.
    pub cut: Option<[f32; 3]>,
    /// Whether each number has a line round it in its seat's paint, so that a dark cut reads
    /// on a dark board and says whose it is. None without.
    #[serde(default)]
    pub rim: bool,
}

/// The most a tally's `burns` may be (`TallyLook::burns`).
pub const BURNS_MOST: u32 = 1000;

/// A counter shown as a piece and its number (`TalliesLook::counters`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TallyLook {
    /// The view's counter of the seat, by its id.
    pub counter: String,
    /// The piece that stands for it: its id in `pieces`. Nobody's: it wears its own material.
    pub piece: String,
    /// Where the piece stands, from the emblem's middle: to the seat's right, towards the seat.
    pub at: [f32; 2],
    /// Where its number begins, from the piece, the same way: the left side of its first
    /// figure, and the middle of its figures' cells. Just clear of the piece's right side
    /// without.
    pub number: Option<[f32; 2]>,
    /// The count at which a part of its piece that burns (`flame.rs`) burns its fullest: with
    /// less it is smaller and dimmer, with none a wisp of smoke, and with more no fuller. It
    /// burns as its model has it without. From 1 to [`BURNS_MOST`].
    pub burns: Option<u32>,
}

/// A counter shown as that many of a piece, in stacks side by side (`TalliesLook::piles`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StacksLook {
    /// The view's counter of the seat, by its id: how many the seat has lying as `piece`
    /// (face down, where they have faces). May be left out where `shown` is said: then none do.
    #[serde(default)]
    pub counter: String,
    /// The piece each is, as it lies there: its id in `pieces`.
    pub piece: String,
    /// Where the first stack lies, from the emblem's middle: to the seat's right, towards the
    /// seat. The next is to its right.
    pub at: [f32; 2],
    /// The most in one stack ([`STACK`] without; from 1 to [`STACK_MOST`]).
    pub most: Option<u32>,
    /// Where the view says what each is worth, for the seat that may know
    /// (`ext.view.seats.<seat>.<values>`, a list of numbers, one for each): a seat's own are
    /// then looked at with a click on them, each shown as the piece `faces` gives its worth.
    pub values: Option<String>,
    /// Where the view says what each of those the seat has turned face up is worth
    /// (`ext.view.seats.<seat>.<shown>`, a list of numbers, which everybody is told): they are
    /// besides the counter's, lie first in stacks of their own, each as the piece `faces`
    /// gives its worth, and anybody looks at them with a click.
    pub shown: Option<String>,
    /// The piece one of each worth is shown as when looked at or lying face up, by the worth:
    /// its id in `pieces`. One whose worth is not named is shown as it lies face down.
    #[serde(default)]
    pub faces: BTreeMap<String, String>,
    /// (format 78) What each of `shown` is said to be when looked at ("Counted already"): "Face
    /// up", beside others that are not, without.
    pub turned: Option<String>,
    /// (format 78) What is said of what those of `values` are worth together, in the heading of
    /// a look at them, `{}` the number ("{} still to count"). Nothing without.
    pub sum: Option<String>,
    /// (format 96) The piece what they are worth together is written on, over them as they are looked at in a
    /// headset (`tokens_aloft.rs`): its id in `pieces`, worn as the seat's pieces are. It is written at the
    /// height its look says things rest on it (`rests_at`), within a third of its width. The pile's own without.
    pub total: Option<String>,
}

/// How large a number of a tally is when its look does not say, and what a look may say
/// (`TalliesLook::figures`), in metres at the size of the emblem's base's model.
pub const FIGURES: f32 = 0.02;
pub const FIGURES_SIZES: std::ops::RangeInclusive<f32> = 0.002..=0.1;

/// The most of a pile in one stack when its look does not say, and the most it may say.
pub const STACK: u32 = 3;
pub const STACK_MOST: u32 = 12;

impl TalliesLook {
    /// How large a number's cell is, in metres at the size of the emblem's base's model.
    pub fn figures(&self) -> f32 {
        match self.figures {
            Some(size) if size.is_finite() => {
                size.clamp(*FIGURES_SIZES.start(), *FIGURES_SIZES.end())
            }
            _ => FIGURES,
        }
    }

    fn problems(&self, pieces: &BTreeMap<String, PieceLook>, emblems: bool) -> Vec<String> {
        let mut out = Vec::new();
        if !emblems {
            out.push("tallies: they lie beside the seats' emblems, and there are none".into());
        }
        if self.counters.is_empty() && self.piles.is_empty() {
            out.push("tallies: nothing to count".into());
        }
        if self
            .figures
            .is_some_and(|s| !(s.is_finite() && FIGURES_SIZES.contains(&s)))
        {
            out.push(format!(
                "tallies: figures from {} to {}",
                FIGURES_SIZES.start(),
                FIGURES_SIZES.end()
            ));
        }
        if self
            .cut
            .is_some_and(|c| !c.iter().all(|x| (0.0..=1.0).contains(x)))
        {
            out.push("tallies: cut is an sRGB paint, each part from 0 to 1".into());
        }
        let placed = |at: &[f32; 2]| at.iter().all(|x| x.is_finite() && x.abs() <= 1.0);
        for tally in &self.counters {
            let counter = &tally.counter;
            if counter.is_empty() {
                out.push("tallies: a counter has no id".into());
            }
            if tally.burns.is_some_and(|n| !(1..=BURNS_MOST).contains(&n)) {
                out.push(format!("tallies: {counter}'s burns from 1 to {BURNS_MOST}"));
            }
            if !pieces.contains_key(&tally.piece) {
                out.push(format!("tallies: no piece {} for {counter}", tally.piece));
            }
            if !placed(&tally.at) || tally.number.as_ref().is_some_and(|n| !placed(n)) {
                out.push(format!("tallies: {counter} is placed within a metre"));
            }
        }
        for pile in &self.piles {
            let counter = &pile.counter;
            if counter.is_empty() && pile.shown.is_none() {
                out.push("tallies: a pile has no counter".into());
            }
            if pile.shown.as_ref().is_some_and(String::is_empty) {
                out.push(format!(
                    "tallies: shown names the view's list for {counter}"
                ));
            }
            if !pieces.contains_key(&pile.piece) {
                out.push(format!("tallies: no piece {} for {counter}", pile.piece));
            }
            if !placed(&pile.at) {
                out.push(format!("tallies: {counter} is placed within a metre"));
            }
            if pile.most.is_some_and(|m| !(1..=STACK_MOST).contains(&m)) {
                out.push(format!(
                    "tallies: from 1 to {STACK_MOST} of {counter} in a stack"
                ));
            }
            if pile.values.as_ref().is_some_and(String::is_empty) {
                out.push(format!(
                    "tallies: values names the view's list for {counter}"
                ));
            }
            if pile.values.is_none() && pile.shown.is_none() && !pile.faces.is_empty() {
                out.push(format!("tallies: faces for {counter} need values"));
            }
            if let Some(id) = pile.total.as_ref().filter(|id| !pieces.contains_key(*id)) {
                out.push(format!("tallies: no piece {id} for what {counter} come to"));
            }
            for (worth, id) in &pile.faces {
                if !pieces.contains_key(id) {
                    out.push(format!(
                        "tallies: no piece {id} for {counter} worth {worth}"
                    ));
                }
            }
        }
        out
    }
}

/// A slab beside each seat's emblem with places cut in it (`slates.rs`), for a game whose look
/// has `[emblems]`: in each place the view's words for it, and where the view says, a tablet
/// lying there with words of its own. Where the slab lies is said from the emblem's middle as
/// its seat sees it, as a tally's is; where its places are, in metres of the slab's model, as
/// it lies (to its right, towards whoever reads it), and how high, from its foot.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlatesLook {
    /// The view's list of a seat's places (`ext.view.seats.<seat>.<sockets>`): each one's
    /// `words`, whether it is `done`, and the `tablet` lying in it (its `title`, its `words`,
    /// and the color word whose paint its rim is).
    pub sockets: String,
    /// The view's tablets a choice offers (`ext.view.<offered>`), by the value of the action
    /// each is chosen with: while they are all the turn offers, they are shown large to be
    /// chosen among. None without.
    pub offered: Option<String>,
    /// The slab: its id in `pieces`. Nobody's: it wears its own material.
    pub slate: String,
    /// A tablet: its id in `pieces`, worn as the color word's its rim is, drawn in a place as
    /// large as the slab is drawn.
    pub tablet: String,
    /// Where the slab's middle lies, from the emblem's middle: to the seat's right, towards
    /// the seat.
    pub at: [f32; 2],
    /// Each place's middle on the slab's model, in the view's order: to the right of the
    /// model's middle, and towards whoever reads it.
    pub places: Vec<[f32; 2]>,
    /// How high the places' floors are on the slab's model, from its foot.
    pub floor: f32,
    /// The room words have on a place's floor: across, and from top to bottom.
    pub socket_words: [f32; 2],
    /// How high a tablet's face is on its model, from its foot.
    pub face: f32,
    /// The room words have on a tablet's face: across, and from top to bottom.
    pub tablet_words: [f32; 2],
    /// The paint the words are written in, sRGB. Nearly black without.
    pub ink: Option<[f32; 3]>,
}

/// The most places a slab may have.
pub const MOST_PLACES: usize = 12;

/// What each seat holds of the others' pieces (`captives.rs`): the pieces of one of its details.
/// Each is a light round its emblem in the paint of the color it was taken from, for a look
/// with `[emblems]`, and on a seat's card each of its own pieces says who holds it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptivesLook {
    /// The seat's detail of kind `pieces` (`ext.view.seats.<seat>.details`, by its `id`): each
    /// kind in its own color, as many as it counts.
    pub detail: String,
    /// (format 94) The lights on each emblem's base. None without.
    pub lights: Option<LightsLook>,
    /// The pen the pieces stood in beside the emblem, before format 94: read, and set aside.
    #[serde(default)]
    pub pen: IgnoredAny,
    #[serde(default)]
    pub at: IgnoredAny,
    #[serde(default)]
    pub floor: IgnoredAny,
    #[serde(default)]
    pub room: IgnoredAny,
}

/// Where the lights are on an emblem's base (`CaptivesLook::lights`): places evenly round it,
/// as studs on its rim are, all in metres of the base's model.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightsLook {
    /// How far out from the base's middle they are.
    pub ring: f32,
    /// How many places there are round it. More lights than that stand between them.
    pub places: u32,
    /// Where the first is, in degrees from the side away from the seat, the way a clock goes.
    pub first: f32,
    /// How large each is: its radius.
    pub radius: f32,
    /// How high its foot is, from the model's.
    pub high: f32,
}

/// The most places a look may have round an emblem for its lights.
pub const MOST_LIGHTS: u32 = 24;

impl LightsLook {
    /// How many lights there may be: one on each place and one between each and the next.
    pub fn most(&self) -> usize {
        2 * self.places.min(MOST_LIGHTS) as usize
    }
}

impl CaptivesLook {
    fn problems(&self, emblems: bool) -> Vec<String> {
        let mut out = Vec::new();
        if self.detail.is_empty() {
            out.push("captives: detail names a seat's detail".into());
        }
        let Some(lights) = &self.lights else {
            return out;
        };
        if !emblems {
            out.push("captives: the lights are on the seats' emblems, and there are none".into());
        }
        if !(1..=MOST_LIGHTS).contains(&lights.places) {
            out.push(format!(
                "captives: from 1 to {MOST_LIGHTS} places for lights"
            ));
        }
        let small = |x: f32| x.is_finite() && x > 0.0 && x <= 1.0;
        if !(small(lights.ring) && small(lights.radius)) {
            out.push(
                "captives: the lights are out from the middle, and of a size, within a metre"
                    .into(),
            );
        }
        if !(lights.high.is_finite() && lights.high.abs() <= 1.0 && lights.first.is_finite()) {
            out.push(
                "captives: the lights are at a height within a metre, the first at an angle".into(),
            );
        }
        out
    }
}

/// A pool of water beside a seat's emblem (`pools.rs`), for a game whose look has `[emblems]`:
/// there only while one of the seat's details holds pieces, which stand in it to their feet,
/// each a model of its own. Where it lies is said from the emblem's middle as its seat sees it,
/// as a tally's is; the rest in metres of the rim's model.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolLook {
    /// The seat's detail of kind `pieces` (`ext.view.seats.<seat>.details`, by its `id`) whose
    /// pieces stand in the pool: each kind in its own color, as many as it counts.
    pub detail: String,
    /// The colors of the seats that may have one: room is kept for it beside their emblems.
    pub seats: Vec<String>,
    /// What lies round the water: its id in `pieces`. Nobody's: it wears its own material.
    pub rim: String,
    /// Where the pool's middle lies, from the emblem's middle: to the seat's right, towards
    /// the seat.
    pub at: [f32; 2],
    /// The water: how high its surface is on the rim's model, and how far it reaches across and
    /// from the side away from the seat to the side towards it, a level oval about the middle
    /// whose edge the rim hides.
    pub level: f32,
    pub water: [f32; 2],
    /// How deep the pieces stand in it, and the oval they stand in.
    pub deep: f32,
    pub room: [f32; 2],
    /// The water's paint and that of the light on it (sRGB).
    pub color: [f32; 3],
    pub light: [f32; 3],
}

impl PoolLook {
    fn problems(&self, pieces: &BTreeMap<String, PieceLook>, emblems: bool) -> Vec<String> {
        let mut out = Vec::new();
        if !emblems {
            out.push("pool: it lies beside a seat's emblem, and there are none".into());
        }
        if self.detail.is_empty() || self.seats.is_empty() {
            out.push("pool: detail names a seat's detail, and seats whose it may be".into());
        }
        if !pieces.contains_key(&self.rim) {
            out.push(format!("pool: no piece {}", self.rim));
        }
        let near = |x: &f32| x.is_finite() && x.abs() <= 1.0;
        if !self.at.iter().all(near) || !near(&self.level) {
            out.push("pool: it is placed, and its water, within a metre".into());
        }
        if !(self.deep >= 0.0 && self.deep <= 1.0) {
            out.push("pool: the pieces stand in it no more than a metre deep".into());
        }
        if !(self.water.iter().chain(&self.room)).all(|x| near(x) && *x > 0.0) {
            out.push("pool: its water and its room are more than nothing, within a metre".into());
        }
        if !(self.color.iter().chain(&self.light)).all(|x| (0.0..=1.0).contains(x)) {
            out.push("pool: a color is three numbers from 0 to 1".into());
        }
        out
    }
}

/// A row of round spaces cut into the board's margin (`track.rs`), where its sides leave room:
/// one for each number of a list the view keeps, the number engraved on the space's floor, and
/// one more past the last with a piece lying in it; a marker rising round the space the view
/// says. Sizes are metres at the board's full pitch.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackLook {
    /// The view's map the track is read from (`ext.view.<view>`).
    pub view: String,
    /// Its list of numbers, a space for each, in order.
    pub spaces: String,
    /// Its number saying which space the marker stands in, from 0; as many as there are
    /// numbers is the space past them.
    pub at: String,
    /// The piece lying in the space past the last number: its id in `pieces`. Bare without.
    pub end: Option<String>,
    /// How wide a space is, how far apart two are, and how deep each is cut.
    pub size: f32,
    pub gap: f32,
    pub sunk: f32,
    /// The paint the numbers are cut in. The engraving's own without.
    pub ink: Option<[f32; 3]>,
    /// A line round each number in this paint, so that a dark cut reads on a dark floor (as a
    /// tally's `rim`). None without.
    pub rim: Option<[f32; 3]>,
    /// The marker's paint: a shadow of a seat's light in it (a dark `highlight::Beacon`), round
    /// the space and rising from it.
    pub marker: [f32; 3],
    /// Whether the row turns one of the margin's corners (format 39): some spaces along one
    /// side, on round the corner in an arc, the rest along the next, where a corner is free;
    /// along one side where none is, as without.
    #[serde(default)]
    pub corner: CornerLook,
    /// (format 104) Whether the spaces lie in two lanes by turns, either side of the margin's middle
    /// (`track::lanes`), so that the row is shorter.
    #[serde(default)]
    pub zigzag: bool,
    /// The paint the number of the space the marker stands in is lit in (format 43): its line
    /// (as `rim`'s, there with or without `rim`) in this paint, brighter than the others', so
    /// what the next step costs stands out. As the others without.
    pub lit: Option<[f32; 3]>,
}

/// Which corner of the margin a track turns: `false`, none; `true`, the one with the most room;
/// (format 71) `"right"`, the one at the player's right hand, wherever there is more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum CornerLook {
    Turns(bool),
    At(CornerAt),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CornerAt {
    Right,
}

impl Default for CornerLook {
    fn default() -> Self {
        CornerLook::Turns(false)
    }
}

/// What moves in a crest while the server is waited for (`[waiting]`, format 71): a sheet of
/// frames, `columns` by `rows`, read along the rows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingLook {
    pub picture: String,
    pub columns: u32,
    pub rows: u32,
    /// How large a frame is drawn, in pixels on a window 1080 pixels tall.
    pub size: f32,
    /// How long all the frames take.
    pub seconds: f32,
}

impl WaitingLook {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !assets::exists(&self.picture) {
            out.push(format!("waiting: no picture {}", self.picture));
        }
        if self.columns == 0 || self.rows == 0 || self.columns.saturating_mul(self.rows) > 256 {
            out.push("waiting: from 1 to 256 frames".into());
        }
        if !(8.0..=120.0).contains(&self.size) {
            out.push("waiting: a frame from 8 to 120 across".into());
        }
        // Never so fast that it flickers.
        if !(0.5..=30.0).contains(&self.seconds) {
            out.push("waiting: from half a second to 30".into());
        }
        out
    }
}

/// The largest a track's space may be, and the deepest.
pub const TRACK_SIZE_MOST: f32 = 0.1;
pub const TRACK_SUNK_MOST: f32 = 0.02;
const _: () = assert!(TRACK_SUNK_MOST < crate::board::BOARD_HEIGHT);

impl TrackLook {
    fn problems(&self, pieces: &BTreeMap<String, PieceLook>) -> Vec<String> {
        let mut out = Vec::new();
        for (key, said) in [
            ("view", &self.view),
            ("spaces", &self.spaces),
            ("at", &self.at),
        ] {
            if said.is_empty() {
                out.push(format!("track: {key} names a part of the view"));
            }
        }
        if let Some(end) = &self.end
            && !pieces.contains_key(end)
        {
            out.push(format!("track: no piece {end}"));
        }
        if !(self.size > 0.0 && self.size <= TRACK_SIZE_MOST) {
            out.push(format!(
                "track: a size above nothing, at most {TRACK_SIZE_MOST}"
            ));
        }
        if !(self.gap >= 0.0 && self.gap <= TRACK_SIZE_MOST) {
            out.push(format!("track: a gap from nothing to {TRACK_SIZE_MOST}"));
        }
        if !(self.sunk > 0.0 && self.sunk <= TRACK_SUNK_MOST) {
            out.push(format!(
                "track: sunk above nothing, at most {TRACK_SUNK_MOST}"
            ));
        }
        let paint = |p: &[f32; 3]| p.iter().all(|v| (0.0..=1.0).contains(v));
        if !paint(&self.marker)
            || !self.ink.as_ref().is_none_or(paint)
            || !self.rim.as_ref().is_none_or(paint)
            || !self.lit.as_ref().is_none_or(paint)
        {
            out.push("track: a paint's parts from 0 to 1".into());
        }
        out
    }
}

/// The words' paint when a slab's look does not say.
pub const INK: [f32; 3] = [0.06, 0.055, 0.05];

impl SlatesLook {
    /// The paint the words are written in.
    pub fn ink(&self) -> Color {
        let [r, g, b] = self.ink.unwrap_or(INK);
        Color::srgb(r, g, b)
    }

    fn problems(&self, pieces: &BTreeMap<String, PieceLook>, emblems: bool) -> Vec<String> {
        let mut out = Vec::new();
        if !emblems {
            out.push("slates: they lie beside the seats' emblems, and there are none".into());
        }
        if self.sockets.is_empty() {
            out.push("slates: sockets names the view's list of places".into());
        }
        if self.offered.as_ref().is_some_and(String::is_empty) {
            out.push("slates: offered names the view's map of tablets".into());
        }
        for id in [&self.slate, &self.tablet] {
            if !pieces.contains_key(id) {
                out.push(format!("slates: no piece {id}"));
            }
        }
        let near = |x: &f32| x.is_finite() && x.abs() <= 1.0;
        if !self.at.iter().all(near) {
            out.push("slates: the slab is placed within a metre".into());
        }
        if self.places.is_empty() || self.places.len() > MOST_PLACES {
            out.push(format!("slates: from 1 to {MOST_PLACES} places"));
        }
        if !self.places.iter().flatten().all(near) || ![self.floor, self.face].iter().all(near) {
            out.push("slates: places and heights within a metre".into());
        }
        let room = |r: &[f32; 2]| r.iter().all(|x| x.is_finite() && *x > 0.0 && *x <= 1.0);
        if !room(&self.socket_words) || !room(&self.tablet_words) {
            out.push("slates: room for words is more than nothing, within a metre".into());
        }
        if self
            .ink
            .is_some_and(|c| !c.iter().all(|x| (0.0..=1.0).contains(x)))
        {
            out.push("slates: ink is an sRGB paint, each part from 0 to 1".into());
        }
        out
    }
}

impl StacksLook {
    /// The most in one stack.
    pub fn stack(&self) -> usize {
        self.most.unwrap_or(STACK).clamp(1, STACK_MOST) as usize
    }
}

/// What the game's panel shows of each seat beyond its name: the view's counters of the seat
/// (`ext.view.seats.<seat>.counters`), by id, in this order, each with the view's label.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelLook {
    #[serde(default)]
    pub counters: Vec<String>,
}

/// The action panel (`action_panel.rs`): a card along the window's bottom with an icon for each
/// of these, in this order. An icon stands for the selections of some of the game's actions (by
/// a selection's `action`, as `[play] lit`), which the server lists: the look says only which
/// picture shows them, and nothing of what they do. What the panel offers that no icon stands for
/// is a tile with the action's label.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionPanelLook {
    #[serde(default)]
    pub icons: Vec<ActionIcon>,
    /// What each choice costs now, where the view says.
    pub costs: Option<CostsLook>,
    /// What the view says of each kind of piece a seat has, on the card of a choice that
    /// stands for one.
    pub facts: Option<FactsLook>,
    /// The choices that end a seat's turn (Done): each drawn as the panel's *Submit*, which
    /// makes it and sends the move once it is whole.
    #[serde(default)]
    pub submit: Vec<String>,
    /// (format 79) The seat's turn ended by a tile of its own.
    pub end: Option<EndingLook>,
    /// The choices that name a color's pieces (an enemy captured or fought), by their value:
    /// each made by a click on one of that color's pieces where its selection goes
    /// (`targets.rs`).
    #[serde(default)]
    pub picks: BTreeMap<String, String>,
    /// The kinds of piece each action's selections are against, by a selection's `action`,
    /// where a selection names none (a Cultist captured): which of a color's pieces a click on
    /// makes a choice of `picks`. Without the action here, any of them.
    #[serde(default)]
    pub against: BTreeMap<String, Vec<String>>,
    /// A sacrifice: the seat's own pieces offered up, then taken off the board together.
    pub offer: Option<OfferLook>,
    /// (format 59) A piece the seat must give up, chosen on the board.
    pub gives: Option<GivesLook>,
    /// (format 78) The selections that put a piece down which is seen only once the move is
    /// played, by a selection's `action`: nothing stands see-through where it would go, neither
    /// under the pointer nor once it is chosen.
    #[serde(default)]
    pub unseen: Vec<String>,
    /// The selections that move one of the seat's own pieces from where it stands to another
    /// position, by a selection's `action`: once the panel's icon for them is chosen, or while
    /// the move goes on after one, each piece one may move glows, and a click on it picks it up
    /// (`picks.rs`).
    #[serde(default)]
    pub moves: Vec<String>,
    /// (format 63) The selections, by their `action`, whose piece is chosen on the board alone:
    /// each names one of the seat's own by its kind and where it stands, which glows, and the
    /// panel has no tile for it while one stands there to be clicked (`picks::named_on_board`).
    /// (format 70) One that must then go somewhere (a unit that flees) too: a click on it
    /// chooses it, and lights where it may go. One whose selection has where it stands clicked as
    /// well is chosen whole by the one click on it.
    #[serde(default)]
    pub named: Vec<String>,
    /// A picture for any choice the panel shows as a tile of its own, by the choice's value
    /// (the id its label is read by): its tile shows the picture in place of its words.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
    /// A small picture beside a tile's words, by the choice's value: the tile keeps its words
    /// (the actions of one kind, each named by its words, all marked by one picture). Only the
    /// bar draws them; a choice in `pictures` too is its picture.
    #[serde(default)]
    pub marks: BTreeMap<String, String>,
    /// The panel drawn in the look's own art; without it, the plain card.
    pub bar: Option<BarLook>,
}

/// The action panel drawn in a look's own art (`action_panel/bar.rs`): a frame round the bar
/// with a crest over its middle, each choice a tile of the look's, a cost on a coin, a piece's
/// picture in a ring, the row of choices an icon opens on a ledge over the bar, and the move
/// sent by a seal. The look says only what each is drawn with: the client lays them out and
/// moves them, and draws something plain for a picture left out. The pictures are made at
/// twice the size they are drawn at in a window 1080 pixels tall, and one cut in nine has its
/// corners drawn at half its pixels.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarLook {
    /// The typeface of its labels, figures and the seal's word (`Face`).
    #[serde(default)]
    pub face: Face,
    /// Whether a tile with a picture has its label lettered under it (else the label is on
    /// the card of words only).
    #[serde(default)]
    pub labels: bool,
    /// The bar's frame, cut in nine (`frame_cut`: left, top, right, bottom, in its pixels).
    pub frame: Option<String>,
    #[serde(default)]
    pub frame_cut: [f32; 4],
    /// A picture over the middle of the bar's top edge, its eye shut; and the eye open, of the
    /// same size, white or grey: drawn over it in the seat's paint made light, opening about
    /// its middle as the player's turn begins and shutting as it ends.
    pub crest: Option<String>,
    pub crest_eye: Option<String>,
    /// How far the crest's middle stands above the frame's top edge (in pixels as drawn in a
    /// window 1080 pixels tall, up to the crest's height, [`BarLook::CREST_RISE_MOST`]): a
    /// crest that stands on the bar rather than across its edge.
    #[serde(default)]
    pub crest_rise: f32,
    /// Each choice's tile, cut in nine (`tile_cut`), and its paint: a picture of the same size
    /// and cut, white or grey where the seat's paint shows, drawn over it in that paint.
    pub tile: Option<String>,
    pub tile_paint: Option<String>,
    #[serde(default)]
    pub tile_cut: [f32; 4],
    /// The coin a choice's cost is lettered on.
    pub coin: Option<String>,
    /// A ring round a piece's picture, square, open in the middle.
    pub ring: Option<String>,
    /// What the row of choices an icon opens stands on, over the bar, cut in nine
    /// (`ledge_cut`).
    pub ledge: Option<String>,
    #[serde(default)]
    pub ledge_cut: [f32; 4],
    /// The room between the ledge's edges and its row (left, top, right, bottom, in pixels as
    /// drawn in a window 1080 pixels tall): a shelf the row stands on has a deep bottom.
    #[serde(default = "BarLook::ledge_inset")]
    pub ledge_inset: [f32; 4],
    /// The seal that sends the move (*Submit*, or the choice that ends the turn), and the light
    /// behind it, white or grey, drawn in the seat's paint: it breathes once the move may be
    /// sent.
    pub seal: Option<String>,
    pub seal_glow: Option<String>,
    /// (format 79) The seal that ends the seat's turn (`[action_panel.end]`), its light
    /// `seal_glow` too; `seal` without it.
    pub end_seal: Option<String>,
    /// (format 49) The plaque over the bar that the turn's words are lettered on (what the
    /// player is asked, what the seat on impulse is), cut in nine (`plaque_cut`), its words
    /// `plaque_inset` in from its edges (left, top, right, bottom, in pixels as drawn in a
    /// window 1080 pixels tall) and lettered in `plaque_ink` (sRGB; bone by default).
    pub plaque: Option<String>,
    #[serde(default)]
    pub plaque_cut: [f32; 4],
    #[serde(default = "BarLook::plaque_inset")]
    pub plaque_inset: [f32; 4],
    pub plaque_ink: Option<[f32; 3]>,
    /// (format 49) Back's picture, on a tile of the bar beside the seal: it takes back what
    /// the player chose last.
    pub back: Option<String>,
}

impl BarLook {
    /// The most a crest stands above the frame's top edge: its height, as drawn.
    pub const CREST_RISE_MOST: f32 = 40.0;

    fn ledge_inset() -> [f32; 4] {
        [16.0, 12.0, 16.0, 12.0]
    }

    fn plaque_inset() -> [f32; 4] {
        [24.0, 10.0, 24.0, 10.0]
    }

    /// The paint the plaque's words are lettered in: the look's, else bone.
    pub fn plaque_ink(&self) -> Color {
        self.plaque_ink
            .map_or(crate::panel_art::BONE, |[r, g, b]| Color::srgb(r, g, b))
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (what, file) in [
            ("frame", &self.frame),
            ("crest", &self.crest),
            ("crest's eye", &self.crest_eye),
            ("tile", &self.tile),
            ("tile's paint", &self.tile_paint),
            ("coin", &self.coin),
            ("ring", &self.ring),
            ("ledge", &self.ledge),
            ("seal", &self.seal),
            ("seal's glow", &self.seal_glow),
            ("seal that ends the turn", &self.end_seal),
            ("plaque", &self.plaque),
            ("Back", &self.back),
        ] {
            if let Some(file) = file
                && !assets::exists(file)
            {
                out.push(format!(
                    "action_panel: no picture {file} for the bar's {what}"
                ));
            }
        }
        for (what, cut) in [
            ("frame_cut", self.frame_cut),
            ("tile_cut", self.tile_cut),
            ("ledge_cut", self.ledge_cut),
            ("ledge_inset", self.ledge_inset),
            ("plaque_cut", self.plaque_cut),
            ("plaque_inset", self.plaque_inset),
        ] {
            if cut.iter().any(|c| !c.is_finite() || *c < 0.0) {
                out.push(format!("action_panel: a {what} below nothing"));
            }
        }
        if self.tile_paint.is_some() && self.tile.is_none() {
            out.push("action_panel: a tile's paint with no tile".into());
        }
        if self.crest_eye.is_some() && self.crest.is_none() {
            out.push("action_panel: a crest's eye with no crest".into());
        }
        if !(0.0..=Self::CREST_RISE_MOST).contains(&self.crest_rise) {
            out.push(format!(
                "action_panel: a crest_rise of {} (0 to {})",
                self.crest_rise,
                Self::CREST_RISE_MOST
            ));
        }
        if let Some(ink) = self.plaque_ink
            && ink.iter().any(|c| !(0.0..=1.0).contains(c))
        {
            out.push(format!(
                "action_panel: a plaque_ink of {ink:?} (each from 0 to 1)"
            ));
        }
        out
    }

    /// Every file it names: its pictures.
    fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        [
            &mut self.frame,
            &mut self.crest,
            &mut self.crest_eye,
            &mut self.tile,
            &mut self.tile_paint,
            &mut self.coin,
            &mut self.ring,
            &mut self.ledge,
            &mut self.seal,
            &mut self.seal_glow,
            &mut self.end_seal,
            &mut self.plaque,
            &mut self.back,
        ]
        .into_iter()
        .flatten()
    }
}

/// A sacrifice (`picks.rs`, `play::Turn::offered`): the selections that offer up one of the
/// seat's own pieces, by a selection's `action` (`choose`: its piece where it stands, its
/// `from`), and the choices that take every piece offered so far off the board, by their value
/// (`take`). A piece offered is chosen by a click on it, and stays on the board, playing its
/// `offers` moment and then its `offered` one, until a choice of `take` is made: the player
/// makes that choice, never the client for them, even when nothing else may be chosen.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferLook {
    #[serde(default)]
    pub choose: Vec<String>,
    #[serde(default)]
    pub take: Vec<String>,
}

/// A piece the seat must give up (`picks.rs`, `play::Turn::given`): the selections that name
/// one where it stands, by a selection's `action` (`choose`: its piece at its `to`, or its
/// `from`). Each is chosen by a click on the piece, which then glows red and stands there until
/// the move is sent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GivesLook {
    pub choose: Vec<String>,
    /// What the name of the piece that stands on a badge starts with, where the selections tell
    /// it from the others of its kind at its position ("post:" of "post:guard").
    pub post: Option<String>,
    /// The view's key (`ext.view.<of>`) that says the color of the pieces given up where they
    /// are another seat's; the seat's own while the view does not say.
    pub of: Option<String>,
}

/// (format 79) `[action_panel.end]`: a tile that ends the seat's turn, beside the one that sends
/// the move, in a game where a seat that has made its move may go on in the same turn. *Submit*
/// then sends what is chosen and leaves the turn to the seat; this ends it, and sends what is
/// chosen with it (`Turn::may_submit`, `Turn::may_end_turn`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndingLook {
    pub label: String,
    #[serde(default)]
    pub hint: String,
    /// The view's key (`ext.view.<says>`) that says what a choice of `submit` does now. The view
    /// has it only while the seat takes a turn that it ends itself.
    pub says: String,
    /// What the view says there where that choice ends the turn.
    pub whole: String,
    /// What it says where the choice ends only a part of the turn, which may be ended next.
    pub part: String,
    /// The selections, by their `action`, that end the turn as they are (a pass).
    #[serde(default)]
    pub ends: Vec<String>,
}

/// What each choice of the panel costs now: the view's map of it (`ext.view.<view>`), a number
/// by the choice's value, drawn on the choice's icon and said on its card in `words`, where
/// `{}` stands for the number ("Cost: {}"). A choice the map leaves out costs nothing said.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CostsLook {
    pub view: String,
    pub words: String,
}

/// What the view says of each kind of piece a seat has: its list of them
/// (`ext.view.seats.<seat>.<view>`), each by its `id`, a piece type. On the card of a choice
/// that stands for a piece of the seat being played, each of `words` is said in turn: a field
/// of the piece's entry, and how, where `{}` stands for its value (`["strength", "Strength: {}"]`).
/// A field the entry does not have is left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactsLook {
    pub view: String,
    #[serde(default)]
    pub words: Vec<(String, String)>,
}

/// A battle the view describes, shown while it is fought (`battle.rs`): a card over the board
/// with the battle's parts in order, the one under way lit, and each side's dice, which are
/// thrown on its position as the card comes to the part they are rolled in. Nothing here says
/// what a battle is: the view's battle (`ext.view.<view>`) says where it is (`area`, a
/// position, and its `area_name`), the part under way (`part`; none once `resolved`), its two
/// `sides` (each its `seat`, the `dice` it rolled and the fields `results` names), and the
/// `abilities` of the part under way that ask for a choice (each its `name`, the `seat` it
/// belongs to, and whether the game waits on it now, `current`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleLook {
    pub view: String,
    /// The card's heading, where `{}` stands for the area's name ("Battle at {}").
    pub title: String,
    /// The battle's parts in order: each the view's `part` and how it is said.
    pub parts: Vec<(String, String)>,
    /// The part the dice are rolled in.
    pub roll: String,
    /// What a die's face means, the best first: the least face that gives it, and how it is
    /// said ("Hit"). A face below them all gives nothing.
    #[serde(default)]
    pub faces: Vec<(u8, String)>,
    /// What each side takes, as the view counts it: a field of its side, and how it is said,
    /// where `{}` stands for the number ("Hits: {}"). One of none is left out.
    #[serde(default)]
    pub results: Vec<(String, String)>,
    /// The battle's dice drawn with pictures on their sides in place of pips: a picture (PNG)
    /// by the number of its side, `"1"` to `"6"`, square, its colors times the ink's paint (the
    /// pips', dark on a light die and light on a dark one) and its alpha the ink's cover. A side
    /// with none is blank. Only a battle's dice: any other die the client draws keeps its pips.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
    /// (format 71) The phase (`[banner.art] scenes`) whose scene the battle's card is drawn under,
    /// in the banners' art in place of a plain panel. A phase of that name has no banner of its
    /// own then: what the log says under its heading (`[banner] opens`) is on the card.
    pub banner: Option<String>,
    /// (format 104) How what was rolled is given out to the units it falls to.
    pub assign: Option<AssignLook>,
    /// (format 105) What is planted where it is fought.
    pub flag: Option<FlagLook>,
}

/// What is planted where a battle is fought (`battle/flag.rs`): it drops into the battle's position as the battle
/// begins, stands there until it is over, and bears the emblems of the seats that fight it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlagLook {
    /// Its piece, by its id in `pieces`.
    pub piece: String,
    /// The parts of its model that bear an emblem, by their names: the side's that began the battle, and the
    /// other's. Each is laid out over the whole of a square picture.
    pub emblems: [String; 2],
    /// What each seat's emblem is, by its color word: a square picture, drawn as it is.
    pub pictures: BTreeMap<String, String>,
    /// As it strikes the ground.
    pub sound: Option<String>,
}

impl FlagLook {
    fn problems(&self, pieces: &BTreeMap<String, PieceLook>) -> Vec<String> {
        let mut out = Vec::new();
        match pieces.get(&self.piece) {
            None => out.push(format!("battle.flag: no piece {}", self.piece)),
            Some(piece) => {
                let parts = assets::model_parts(&piece.model);
                for part in &self.emblems {
                    if !parts.iter().skip(1).any(|p| p == part) {
                        out.push(format!(
                            "battle.flag: {part} is none of the model's parts after its first: {parts:?}"
                        ));
                    }
                }
            }
        }
        if self.emblems[0] == self.emblems[1] {
            out.push("battle.flag: both emblems on one part".into());
        }
        for file in self.pictures.values().chain(&self.sound) {
            if !assets::exists(file) {
                out.push(format!("battle.flag: no file {file}"));
            }
        }
        out
    }
}

/// What of a battle's dice is given out by hand (`battle/assign.rs`): while the player's selection is one of
/// `action`, the other side's dice that show what the part under way gives out are picked up and put down on
/// the units a click on would choose.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignLook {
    /// The action whose selections give one out, each to a unit.
    pub action: String,
    /// The field of a side, in the view, that says how many are still to be given out to its units.
    pub left: String,
    /// What each part of the battle that gives something out does: one of `faces`, as it is said there.
    pub parts: BTreeMap<String, String>,
}

impl BattleLook {
    /// What is wrong with it.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.title.contains("{}") {
            out.push(format!("battle: no {{}} in \"{}\"", self.title));
        }
        if !self.parts.iter().any(|(part, _)| *part == self.roll) {
            out.push(format!(
                "battle: the dice are rolled in {}, not a part",
                self.roll
            ));
        }
        for (field, words) in &self.results {
            if !words.contains("{}") {
                out.push(format!("battle: {field}: no {{}} in \"{words}\""));
            }
        }
        for (part, gives) in self.assign.iter().flat_map(|a| &a.parts) {
            if !self.parts.iter().any(|(p, _)| p == part) {
                out.push(format!("battle: assign: {part}, not a part"));
            }
            if !self.faces.iter().any(|(_, said)| said == gives) {
                out.push(format!("battle: assign: {gives}, not what a face gives"));
            }
        }
        for (side, file) in &self.pictures {
            if !matches!(side.parse::<u8>(), Ok(1..=6)) {
                out.push(format!("battle: a picture of side {side}, not 1 to 6"));
            }
            if !assets::exists(file) {
                out.push(format!("battle: no picture {file}"));
            }
        }
        out
    }

    /// The pictures on the dice's sides, by the side's number (`pictures`).
    pub fn picture_numbers(&self) -> impl Iterator<Item = (u8, &str)> {
        self.pictures.iter().filter_map(|(side, file)| {
            let n: u8 = side.parse().ok()?;
            (1..=6).contains(&n).then_some((n, file.as_str()))
        })
    }

    /// How a die's face is said, and its place among the faces (the best is 0); none for a
    /// face that gives nothing.
    pub fn face(&self, face: u8) -> Option<(usize, &str)> {
        self.faces
            .iter()
            .enumerate()
            .find(|(_, (least, _))| face >= *least)
            .map(|(n, (_, words))| (n, words.as_str()))
    }
}

/// One icon of the action panel.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionIcon {
    /// The actions whose selections it stands for (a selection's `action`).
    #[serde(default)]
    pub actions: Vec<String>,
    /// (format 59) The choices it stands for, by their value, or by the start of it where one
    /// ends in `*`: for what the selections' `action` does not tell apart.
    #[serde(default)]
    pub choices: Vec<String>,
    /// (format 59) Its own words, for one that stands for actions of several names. It is on
    /// the panel only while one of its choices is open, and always shows them beside it, even
    /// where there is one.
    pub menu: Option<MenuWords>,
    /// (format 108) For one with a `menu`: it is one only while its choices are of several pieces.
    /// While they are all of one, they stand side by side on the panel, as those of an icon with
    /// no picture do.
    #[serde(default)]
    pub folds: bool,
    /// Its picture (PNG, JPEG or KTX2). Without one, each choice its selections start with is
    /// an icon of its own on the panel, showing the piece it stands for; with one, a click shows
    /// those choices beside it, when there are several.
    pub picture: Option<String>,
    /// The piece a choice stands for, by the choice's value, where its selections do not name
    /// one: its picture (`PieceLook::picture`) is the choice's.
    #[serde(default)]
    pub pieces: BTreeMap<String, String>,
    /// (format 70) What its menu offers that is done with one of the seat's own pieces where it
    /// stands, by a click on it.
    #[serde(default)]
    pub stays: Vec<StaysLook>,
}

/// (format 70) Something done with a piece where it stands (it goes onto a post there, or steps
/// off it): the selections of an action that click where the piece stands, the piece, and the
/// same place again (`LegalSelection::stays`). Chosen in the menu, the pieces it may be done
/// with glow, and a click on one does it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaysLook {
    /// The selections' `action`.
    pub action: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    pub picture: Option<String>,
}

/// What a menu on the action panel is called, and what its card says.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuWords {
    pub label: String,
    #[serde(default)]
    pub hint: String,
}

impl ActionIcon {
    /// Whether it stands for the choice of this value by its `choices`.
    pub fn stands_for(&self, choice: &str) -> bool {
        self.choices.iter().any(|c| match c.strip_suffix('*') {
            Some(start) => choice.starts_with(start),
            None => c == choice,
        })
    }
}

impl ActionPanelLook {
    /// What is wrong with it.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.icons.len() > MOST_ICONS {
            out.push(format!(
                "action_panel: {} icons, more than {MOST_ICONS}",
                self.icons.len()
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (n, icon) in self.icons.iter().enumerate() {
            if icon.actions.is_empty() && icon.choices.is_empty() {
                out.push(format!("action_panel: icon {} stands for no action", n + 1));
            }
            if let Some(menu) = &icon.menu
                && icon.picture.is_none()
            {
                out.push(format!("action_panel: {} has no picture", menu.label));
            }
            if !icon.stays.is_empty() && icon.menu.is_none() {
                out.push(format!("action_panel: icon {} stays but is no menu", n + 1));
            }
            if icon.folds && (icon.menu.is_none() || !icon.stays.is_empty()) {
                out.push(format!(
                    "action_panel: icon {} folds but is no menu, or has `stays`",
                    n + 1
                ));
            }
            for file in icon.stays.iter().filter_map(|s| s.picture.as_ref()) {
                if !assets::exists(file) {
                    out.push(format!("action_panel: no picture {file}"));
                }
            }
            for action in &icon.actions {
                if !seen.insert(action) {
                    out.push(format!("action_panel: {action} has two icons"));
                }
            }
            if let Some(file) = &icon.picture
                && !assets::exists(file)
            {
                out.push(format!("action_panel: no picture {file}"));
            }
        }
        for (choice, file) in &self.pictures {
            if !assets::exists(file) {
                out.push(format!("action_panel: no picture {file} for {choice}"));
            }
        }
        for (choice, file) in &self.marks {
            if !assets::exists(file) {
                out.push(format!(
                    "action_panel: no picture {file} for the mark of {choice}"
                ));
            }
        }
        if let Some(bar) = &self.bar {
            out.extend(bar.problems());
        }
        let said = self.costs.iter().map(|c| ("costs", &c.words));
        let facts = self.facts.iter().flat_map(|f| &f.words);
        for (what, words) in said.chain(facts.map(|(field, words)| (field.as_str(), words))) {
            if !words.contains("{}") {
                out.push(format!("action_panel: {what}: no {{}} in \"{words}\""));
            }
        }
        out
    }
}

/// A banner over the table as the round's phase changes (`banners.rs`): where the view says
/// the phase and counts the rounds, and what each phase is called.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BannerLook {
    /// The view's key whose value is the phase (`ext.view.<phase>`): a word, or a number.
    pub phase: String,
    /// The view's key whose value is the round, a number, where the game counts them: the
    /// banner says it over the phase's words.
    pub round: Option<String>,
    /// (format 56) The view's key that says whose turn it is, whoever is asked something in it,
    /// and which of the game's turns: `{"seat": 2, "n": 7}`, none where it is nobody's. What the
    /// other seats do in a turn is then told on its own seat's banner. Without it, a turn is the
    /// seat's on impulse.
    pub turn: Option<String>,
    /// What each phase is called, by its value in the view ("Second phase"). A phase with no
    /// words has no banner (a game's end, which the panel says).
    #[serde(default)]
    pub phases: BTreeMap<String, String>,
    /// (format 64) The heading in the game's log that opens a phase, by the phase, without its
    /// dashes ("Second phase" for "— Second phase —"): the lines under it are told on the
    /// phase's banner, not on that of the seat whose move brought it. A phase the view never
    /// says, over as it begins, has its banner by this alone. (format 70) One that ends in `*`
    /// opens at any heading that starts so, and its banner is called what the heading says, no
    /// round over it: something that happens within a phase, not one ("Joust: *" for
    /// "— Joust: the long meadow —"). It needs no words in `phases`.
    #[serde(default)]
    pub opens: BTreeMap<String, String>,
    /// (format 67) The game's actions that are nothing to tell (a turn passed): no banner says
    /// that another seat chose one.
    #[serde(default)]
    pub silent: Vec<String>,
    /// (format 55) Every banner drawn in the look's own art, a seat's too; without it, on a
    /// plain dark plate.
    pub art: Option<BannerArt>,
    /// (format 73) How the game ended, on a banner of its own; it needs `art`.
    pub end: Option<EndLook>,
}

/// (format 73) The banner that says how a game ended (`banners/standings.rs`): who won, and every
/// seat in the order it finished: the winner, then the seats that could have won, then the others,
/// each by what they are ranked by.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndLook {
    /// The scene along its top. Without a paint of its own its lights are the winner's.
    pub scene: SceneLook,
    /// The view's counter that says who could have won: a seat whose number is at its most.
    pub qualify: String,
    /// The view's counter the seats are ranked by, the most first.
    pub rank: String,
    /// What is said over the seats that could not have won.
    #[serde(default)]
    pub apart: String,
    /// What is said where everybody lost, in place of the client's own words.
    pub lost: Option<String>,
    /// The counters shown of each seat, a column each.
    #[serde(default)]
    pub values: Vec<EndValue>,
    /// The tokens shown of each seat, in this order.
    #[serde(default)]
    pub tokens: Vec<TokenLook>,
}

/// A counter of each seat on the banner of a game's end.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndValue {
    pub counter: String,
    pub icon: Option<String>,
    /// Whether it says the most there is as well ("4/6").
    #[serde(default)]
    pub of_most: bool,
}

/// A kind of token on the banner of a game's end: one for each number the view says of the seat
/// under `worth` (`ext.view.seats.<seat>.<worth>`, a list), that number on it; or, by a
/// `counter`, its picture and how many there are, where there are any.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenLook {
    pub picture: String,
    pub worth: Option<String>,
    pub counter: Option<String>,
}

impl EndLook {
    /// Every file it names: its pictures.
    fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let scene = std::iter::once(&mut self.scene.picture).chain(&mut self.scene.lights);
        let icons = self.values.iter_mut().filter_map(|v| v.icon.as_mut());
        scene
            .chain(icons)
            .chain(self.tokens.iter_mut().map(|t| &mut t.picture))
    }

    /// Every file it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        let scene = std::iter::once(&self.scene.picture).chain(&self.scene.lights);
        let icons = self.values.iter().filter_map(|v| v.icon.as_ref());
        scene
            .chain(icons)
            .chain(self.tokens.iter().map(|t| &t.picture))
    }

    /// What is wrong with it.
    fn problems(&self) -> Vec<String> {
        let mut out = self.scene.problems("of the game's end");
        for file in self.files().filter(|f| !assets::exists(f)) {
            out.push(format!("banner: no picture {file} for the game's end"));
        }
        let ids = [&self.qualify, &self.rank].into_iter();
        if (ids.chain(self.values.iter().map(|v| &v.counter))).any(|id| id.trim().is_empty()) {
            out.push("banner: the game's end names no counter".into());
        }
        if self.values.len() > 3 {
            out.push("banner: more than 3 values at the game's end".into());
        }
        if (self.tokens.iter()).any(|t| t.worth.is_some() == t.counter.is_some()) {
            out.push("banner: a token at the game's end has its worth, or a counter".into());
        }
        out
    }
}

/// The banners over the table drawn in a look's own art (`banners/art.rs`, format 55): along the
/// top a picture that reaches out both ways from the seat's emblem, and under it the words on a
/// see-through dark, what they name in bold in its seat's paint, what was done beside its icon.
///
/// It takes from the rest of the look what that has already: a seat's emblem, the medallion it
/// lies in and the light behind that are the status board's (`[status] emblems`, `medallion`,
/// `medallion_glow`), the ring round a piece's portrait its `portrait_ring`, a book's picture the
/// seat's card's (`[status.card.pictures]`), and an action's icon the action panel's
/// (`[[action_panel.icons]]`, `[action_panel.pictures]`, `[action_panel.marks]`). Whatever is left
/// out is drawn plainly or not at all. Its sizes are at a window 1080 pixels tall, its pictures
/// made at twice that.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BannerArt {
    /// The typeface of its heading (`Face`).
    #[serde(default)]
    pub face: Face,
    /// The banner's top edge: a picture in greys, black for ink and white for shine, which the
    /// client draws in the seat's paint, a step of it for each grey, and moves. What it shows
    /// comes out of its middle each way.
    pub border: Option<String>,
    /// How wide and how tall the border is drawn, which is how wide the banner is; and how far
    /// down it the line lies that it runs along: the emblem's middle, and where the dark begins.
    #[serde(default = "BannerArt::border_size")]
    pub border_size: [f32; 2],
    #[serde(default = "BannerArt::border_line")]
    pub border_line: f32,
    /// How large the emblem's medallion is drawn over the border's middle.
    #[serde(default = "BannerArt::medallion_size")]
    pub medallion_size: f32,
    /// What a phase's banner, which is no seat's, is painted in; and each phase's emblem, by its
    /// value in the view.
    pub paint: Option<[f32; 3]>,
    #[serde(default)]
    pub phases: BTreeMap<String, String>,
    /// (format 64) A scene along the top of a phase's banner, by the phase, in place of the
    /// border and the emblem.
    #[serde(default)]
    pub scenes: BTreeMap<String, SceneLook>,
    /// A small picture before a word of the game's, by the word, in the singular as the game
    /// writes it ("Gold"): what a banner's lines count or take, which is written in bold.
    #[serde(default)]
    pub marks: BTreeMap<String, String>,
    /// An icon for an action (a selection's `action`) that the action panel has none for, or
    /// another than its.
    #[serde(default)]
    pub icons: BTreeMap<String, String>,
    /// (format 56) The button under another seat's turn that is over, where the player confirms
    /// each (`banners::ConfirmTurns`): a square picture. Without it, the button is its word.
    pub ok: Option<String>,
}

/// (format 64) A phase's scene along the top of its banner (`banners/scene.wesl`): a picture in
/// its own paints, see-through where nothing is drawn, twice as large as `size`, which is at a
/// window 1080 pixels tall. The dark under the words begins `line` down it. Where `lights` is
/// given, a second picture as large, black where nothing shines, is added over it and moves: its
/// red is what glows and breathes, its green what streams along, its blue which way (black to
/// the left, white to the right).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneLook {
    pub picture: String,
    pub lights: Option<String>,
    pub size: [f32; 2],
    pub line: f32,
    /// (format 70) What this one's lights, its heading and its line are painted in, sRGB, in
    /// place of `[banner.art] paint`.
    pub paint: Option<[f32; 3]>,
    /// (format 73) What this phase's banner is called, large, `{}` the round ("Round {}"): the
    /// phase's own words then stand under it, between two rules.
    pub title: Option<String>,
}

impl SceneLook {
    /// What is wrong with it, `which` it is.
    fn problems(&self, which: &str) -> Vec<String> {
        let mut out = Vec::new();
        let [wide, tall] = self.size;
        if !(200.0..=1600.0).contains(&wide)
            || !(1.0..=500.0).contains(&tall)
            || !(0.0..=tall).contains(&self.line)
        {
            out.push(format!(
                "banner: the scene {which} from 200 to 1600 wide, up to 500 tall, its line on it"
            ));
        }
        if (self.paint.iter().flatten()).any(|v| !(0.0..=1.0).contains(v)) {
            out.push(format!(
                "banner: the paint of the scene {which} is three numbers from 0 to 1"
            ));
        }
        if (self.title.as_ref()).is_some_and(|t| t.trim().is_empty()) {
            out.push(format!("banner: the scene {which} is called nothing"));
        }
        out
    }
}

impl BannerArt {
    fn border_size() -> [f32; 2] {
        [780.0, 112.0]
    }

    fn border_line() -> f32 {
        46.0
    }

    fn medallion_size() -> f32 {
        84.0
    }

    /// Every file it names: its pictures.
    fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let by_name = [&mut self.phases, &mut self.marks, &mut self.icons];
        let by_name = by_name.into_iter().flat_map(|all| all.values_mut());
        let scenes = self.scenes.values_mut();
        let scenes = scenes.flat_map(|s| std::iter::once(&mut s.picture).chain(&mut s.lights));
        let own = self.border.iter_mut().chain(&mut self.ok);
        own.chain(by_name).chain(scenes)
    }

    /// What is wrong with it.
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let own = [("border", &self.border), ("button", &self.ok)];
        let own = own
            .into_iter()
            .filter_map(|(what, file)| Some((what.to_string(), file.as_ref()?)));
        let by_name = [
            ("phase", &self.phases),
            ("word", &self.marks),
            ("action", &self.icons),
        ];
        let by_name = by_name
            .into_iter()
            .flat_map(|(what, all)| all.iter().map(move |(k, f)| (format!("{what} {k}"), f)));
        let scenes = self.scenes.iter().flat_map(|(k, s)| {
            let lights = s.lights.iter().map(move |f| (format!("lights {k}"), f));
            std::iter::once((format!("scene {k}"), &s.picture)).chain(lights)
        });
        for (what, file) in own.chain(by_name).chain(scenes) {
            if !assets::exists(file) {
                out.push(format!("banner: no picture {file} for its {what}"));
            }
        }
        for (phase, scene) in &self.scenes {
            out.extend(scene.problems(phase));
        }
        let [width, height] = self.border_size;
        if !(200.0..=1600.0).contains(&width) || !(1.0..=400.0).contains(&height) {
            out.push("banner: a border from 200 to 1600 wide and up to 400 tall".into());
        }
        if !(0.0..=height).contains(&self.border_line) {
            out.push("banner: the border's line is not on it".into());
        }
        if !(0.0..=200.0).contains(&self.medallion_size) {
            out.push("banner: a medallion larger than 200".into());
        }
        if self.marks.keys().any(|word| word.trim().is_empty()) {
            out.push("banner: a picture for no word".into());
        }
        out
    }
}

impl BannerLook {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.phase.trim().is_empty() {
            out.push("banner: no view key for the phase".into());
        }
        if self.round.as_deref().is_some_and(|r| r.trim().is_empty()) {
            out.push("banner: an empty view key for the round".into());
        }
        if self.turn.as_deref().is_some_and(|t| t.trim().is_empty()) {
            out.push("banner: an empty view key for the turn".into());
        }
        if self.phases.is_empty() {
            out.push("banner: no words for any phase".into());
        }
        for (phase, words) in &self.phases {
            if words.trim().is_empty() {
                out.push(format!("banner: no words for the phase {phase}"));
            }
        }
        if let Some(art) = &self.art {
            out.extend(art.problems());
            let unsaid = |p: &&String| !self.phases.contains_key(*p) && !self.starts(p);
            for phase in art.phases.keys().filter(unsaid) {
                out.push(format!(
                    "banner: an emblem for the phase {phase}, which has no words"
                ));
            }
            for phase in art.scenes.keys().filter(unsaid) {
                out.push(format!(
                    "banner: a scene for the phase {phase}, which has no words"
                ));
            }
        }
        if let Some(end) = &self.end {
            if self.art.is_none() {
                out.push("banner: a game's end needs the banners' art".into());
            }
            out.extend(end.problems());
        }
        for (phase, heading) in &self.opens {
            if heading.trim_end_matches('*').trim().is_empty()
                || self.words(phase).is_none() && !self.starts(phase)
            {
                out.push(format!(
                    "banner: {phase} opens at a heading, and has words of its own"
                ));
            }
        }
        out
    }

    /// Whether what this opens at is only how a heading starts (`opens`, one that ends in `*`).
    fn starts(&self, phase: &str) -> bool {
        self.opens
            .get(phase)
            .is_some_and(|h| h.trim().ends_with('*'))
    }

    /// What a heading of the game's log opens, if the look says it opens anything: its name in
    /// `opens`, what its banner is called, and whether it is a phase, which its round is said of.
    pub fn opened_by<'a>(&'a self, heading: &'a str) -> Option<(&'a str, &'a str, bool)> {
        self.opens
            .iter()
            .find_map(|(value, h)| match h.trim().strip_suffix('*') {
                Some(start) => {
                    heading
                        .starts_with(start)
                        .then_some((value.as_str(), heading, false))
                }
                None if h.trim() == heading => Some((value.as_str(), self.words(value)?, true)),
                None => None,
            })
    }

    /// The words for a phase, if the look has any.
    pub fn words(&self, phase: &str) -> Option<&str> {
        self.phases
            .get(phase)
            .map(|w| w.trim())
            .filter(|w| !w.is_empty())
    }
}

/// A board of the seats at the table and what each has, in a panel of its own beside the table
/// (`status_board.rs`): the look says which of the view's numbers it shows and with which
/// pictures, and the client how they are laid out and how they move (Bingle's ADR 0124). Every
/// picture may be left out, and something plain is drawn in its place.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusLook {
    /// The typeface of its headings, seat labels and figures (`Face`).
    #[serde(default)]
    pub face: Face,
    /// The frame round the whole board: a picture cut in nine (`frame_cut`), its corners kept
    /// and its sides and middle stretched.
    pub frame: Option<String>,
    /// How far in from the picture's sides each cut of a picture cut in nine lies, in its
    /// pixels: left, top, right, bottom. Its corners are drawn at half their pixels: the
    /// pictures are made at twice the size they are drawn at in a window 1080 pixels tall.
    #[serde(default)]
    pub frame_cut: [f32; 4],
    /// A picture over the middle of the frame's top edge, standing out above it: a crest.
    pub crest: Option<String>,
    /// The id of the section the card's book sets apart (`[status.card] codex`) that a click on
    /// the heading opens, on its own beside the board (format 68). Without one the heading only
    /// says the round and the phase.
    pub page: Option<String>,
    /// A plate behind the heading's line, cut in nine (`heading_cut`).
    pub heading: Option<String>,
    #[serde(default)]
    pub heading_cut: [f32; 4],
    /// The same plate under the pointer, of its size and cut, where the heading opens a `page`
    /// (format 68); lit a little without one.
    pub heading_hover: Option<String>,
    /// A picture under the heading, as wide as the plaques and as tall as its shape says.
    pub divider: Option<String>,
    /// Each seat's plaque, cut in nine (`plaque_cut`).
    pub plaque: Option<String>,
    /// The plaque's paint: a picture of the same size and cut, white or grey where the seat's
    /// paint shows, drawn over the plaque in that paint.
    pub plaque_paint: Option<String>,
    #[serde(default)]
    pub plaque_cut: [f32; 4],
    /// The medallion a seat's emblem sits in, square.
    pub medallion: Option<String>,
    /// The light behind the medallion, white or grey, drawn in the seat's paint: it breathes
    /// while the seat is on impulse.
    pub medallion_glow: Option<String>,
    /// The view's key whose value is the first player's seat, or a list of seats whose first
    /// it is (`ext.view.<first>`): that seat's plaque has the `first_mark`.
    pub first: Option<String>,
    pub first_mark: Option<String>,
    /// Each seat's emblem in its medallion, by the seat's color word: a picture, drawn as it is.
    #[serde(default)]
    pub emblems: BTreeMap<String, String>,
    /// Numbers of the view's own maps the heading shows beside the round and the phase (which
    /// are `[banner]`'s).
    #[serde(default)]
    pub globals: Vec<StatusGlobal>,
    /// Each seat's counters of the view the board shows, in this order.
    #[serde(default)]
    pub values: Vec<StatusValue>,
    /// The pieces of a seat shown as their portraits.
    pub portraits: Option<StatusPortraits>,
    /// A ring over each portrait, square and a little larger than it, open in the middle.
    pub portrait_ring: Option<String>,
    /// The row of tabs between the heading and the page (the seats, the chat, the history),
    /// and the backdrop of the chat's page and the history's (format 48).
    #[serde(default)]
    pub tabs: StatusTabs,
    /// The chat's page: its field, its buttons, and the voice chat at its head (format 48).
    #[serde(default)]
    pub chat: StatusChat,
    /// The history's page: a move's row and the steps through them (format 48).
    #[serde(default)]
    pub history: StatusHistory,
    /// A seat's card, opened from its plaque, and the book it is drawn from (format 51).
    #[serde(default)]
    pub card: StatusCard,
    /// A line under the heading, in two halves: what the game is played on, and how many of
    /// what else it is played with (format 52).
    pub line: Option<StatusLine>,
    /// A line of the heading, under its words, that tells a track of the view's (format 71).
    pub track: Option<StatusTrack>,
    /// Under the heading, side by side: things of the view's that seats hold, and whose each is
    /// (format 85).
    #[serde(default)]
    pub holdings: Vec<StatusHolding>,
}

/// A kind of thing the view lists that seats may hold, told under a status board's heading
/// (`status_board.rs`, format 85): its icon, and after it the emblem of whoever holds one, once for each
/// held. What nobody holds has none.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusHolding {
    pub label: String,
    pub icon: Option<String>,
    /// What holding them is for, in the look's words: on the card of words, under who holds how many.
    pub words: Option<String>,
    /// The path in the view to the list of them (`a.b` is `ext.view.a.b`), which of the list these are (those
    /// whose keys have these values), and the key of each whose value is the list of the seats that hold it.
    pub list: String,
    #[serde(default)]
    pub only: BTreeMap<String, String>,
    pub seats: String,
}

/// A status board's line that tells a track (`status_board.rs`, format 71): the numbers of a
/// list of one of the view's maps in a row, the one the marker stands at lit and those it has
/// passed dim, and a picture for the place past the last.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusTrack {
    /// The view's map, its list of numbers, and its number that says which of them the marker
    /// stands at, from 0; as many as there are numbers is the place past them.
    pub view: String,
    pub spaces: String,
    pub at: String,
    /// The words before the numbers, if any (needed until format 72), and the icon before those.
    pub label: Option<String>,
    pub icon: Option<String>,
    /// The heading's plate as tall as its words and the track, and the same under the pointer,
    /// both cut as the heading's own (`heading_cut`), for a plate whose ornament would not bear
    /// stretching (format 72). The heading's own, stretched, without.
    pub plate: Option<String>,
    pub plate_hover: Option<String>,
    /// The picture of the place past the last number; no place is shown there without one.
    pub end: Option<String>,
    /// The paint of the place the marker stands at, sRGB.
    pub lit: [f32; 3],
}

/// A status board's line under its heading (`status_board.rs`, format 52), in two halves on the
/// heading's plate, each opening a page of the card's book on its own (`[status.card] codex`):
/// at the left an entry of the book the view names (the map) with its picture and its name, at
/// the right numbers of one of the view's maps, each with its icon (what the game is played with
/// besides, by kind), opening a section the book sets apart.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusLine {
    /// The path in the view to the id of the entry the left half opens (`map.0.id` is the `id`
    /// of the first item of `ext.view.map`), and to the words it shows.
    pub entry: String,
    pub name: String,
    /// The picture beside the words, by the entry's id.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
    /// The numbers the right half shows, in this order.
    #[serde(default)]
    pub counts: Vec<StatusGlobal>,
    /// The id of the section set apart the right half opens.
    pub page: Option<String>,
}

/// A seat's card, opened from its plaque on a status board (`status_board/card.rs`, format 51):
/// the game's book of reference it is drawn from, and its pictures. Its frame, its crest, its
/// medallion and its buttons are the board's. Every picture may be left out, and something plain
/// is drawn in its place.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusCard {
    /// The game's book of reference (`codex.rs`, docs/codex.md): a file of the game's assets on
    /// its server, by its path there. Without one, the card shows the seat's details alone.
    pub codex: Option<String>,
    /// Behind the card's heading, drawn over the whole of it, and over that the same in the
    /// seat's paint, white or grey.
    pub head: Option<String>,
    pub head_paint: Option<String>,
    /// The line after a part's title, drawn out to the card's edge: its two ends, each as long as
    /// the picture is tall, keep their shape.
    pub rule: Option<String>,
    /// The plate behind an ability, a fact or advice, cut in nine (`plate_cut`).
    pub plate: Option<String>,
    #[serde(default)]
    pub plate_cut: [f32; 4],
    /// The frame over a piece's portrait, open in the middle and cut in nine (`tile_cut`), and
    /// the same under the pointer and while the piece is read of.
    pub tile: Option<String>,
    pub tile_hover: Option<String>,
    pub tile_chosen: Option<String>,
    #[serde(default)]
    pub tile_cut: [f32; 4],
    /// Laid over a piece's portrait, under its frame, and drawn in the seat's paint, white or
    /// grey: mist round it, a light on the ground behind it.
    pub tile_paint: Option<String>,
    /// A book's cover, drawn whole, 86 wide for 124 tall: bound shut until the seat has it, open
    /// after; and over the open one the same in the seat's paint, white or grey.
    pub cover: Option<String>,
    pub cover_open: Option<String>,
    pub cover_paint: Option<String>,
    /// The slip behind a task and behind a way on to another page, cut in nine (`row_cut`), and
    /// the same behind a task that is done.
    pub row: Option<String>,
    pub row_done: Option<String>,
    #[serde(default)]
    pub row_cut: [f32; 4],
    /// A task's mark while it is to be done and once it is, square.
    pub mark: Option<String>,
    pub mark_done: Option<String>,
    /// What a piece costs is lettered on this coin, and how strong it is beside this icon, both
    /// square.
    pub cost: Option<String>,
    pub strength: Option<String>,
    /// The page a book's rules are lettered on, cut in nine (`page_cut`), its words `page_inset`
    /// in from its edges (left, top, right, bottom, in pixels as drawn in a window 1080 pixels
    /// tall) and lettered in `page_ink` (sRGB; a dark ink by default).
    pub page: Option<String>,
    #[serde(default)]
    pub page_cut: [f32; 4],
    #[serde(default = "StatusCard::page_inset")]
    pub page_inset: [f32; 4],
    pub page_ink: Option<[f32; 3]>,
    /// The bar the rulings unfold from, cut in nine (`fold_cut`), and the same unfolded.
    pub fold: Option<String>,
    pub fold_open: Option<String>,
    #[serde(default)]
    pub fold_cut: [f32; 4],
    /// The same bar on the card, which opens the page of all its rulings, cut as they are.
    pub strap: Option<String>,
    /// The buttons that close a page and go back to the one before, square.
    pub close: Option<String>,
    pub back: Option<String>,
    /// An entry's own picture by its id as the book writes it, `folio/entry`, or an entry's id
    /// alone wherever it stands: square, a book's on its cover and a task's or an ability's beside
    /// its name; a topic's across the head of its page, as wide as that and as tall as it is.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
}

impl StatusCard {
    fn page_inset() -> [f32; 4] {
        [18.0, 14.0, 18.0, 14.0]
    }

    /// The paint the page's words are lettered in: the look's; else a dark ink where the page is
    /// a picture, and bone on a plain dark plate.
    pub fn page_ink(&self) -> Color {
        match (self.page_ink, &self.page) {
            (Some([r, g, b]), _) => Color::srgb(r, g, b),
            (None, Some(_)) => Color::srgb(0.17, 0.11, 0.07),
            (None, None) => crate::panel_art::BONE,
        }
    }

    /// An entry's own picture, by the folio it stands in and its id there.
    pub fn picture(&self, folio: Option<&str>, entry: &str) -> Option<&String> {
        folio
            .and_then(|f| self.pictures.get(&format!("{f}/{entry}")))
            .or_else(|| self.pictures.get(entry))
    }

    /// Its pictures but the entries' own, each with what it is called in a problem.
    fn parts(&self) -> [(&'static str, &Option<String>); 23] {
        [
            ("card's head", &self.head),
            ("card's head's paint", &self.head_paint),
            ("card's rule", &self.rule),
            ("card's plate", &self.plate),
            ("card's tile", &self.tile),
            ("card's tile under the pointer", &self.tile_hover),
            ("card's chosen tile", &self.tile_chosen),
            ("card's tile's paint", &self.tile_paint),
            ("card's row", &self.row),
            ("card's row of what is done", &self.row_done),
            ("card's cover", &self.cover),
            ("card's open cover", &self.cover_open),
            ("card's cover's paint", &self.cover_paint),
            ("card's mark", &self.mark),
            ("card's mark of what is done", &self.mark_done),
            ("card's cost", &self.cost),
            ("card's strength", &self.strength),
            ("card's page", &self.page),
            ("card's fold", &self.fold),
            ("card's open fold", &self.fold_open),
            ("card's strap", &self.strap),
            ("card's close", &self.close),
            ("card's back", &self.back),
        ]
    }

    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(book) = &self.codex
            && !crate::downloads::check::named(book)
        {
            out.push(format!("status: {book:?} is no path to the card's codex"));
        }
        for (what, cut) in [
            ("plate_cut", self.plate_cut),
            ("tile_cut", self.tile_cut),
            ("page_cut", self.page_cut),
            ("page_inset", self.page_inset),
            ("row_cut", self.row_cut),
            ("fold_cut", self.fold_cut),
        ] {
            if cut.iter().any(|c| !c.is_finite() || *c < 0.0) {
                out.push(format!("status: the card's {what} below nothing"));
            }
        }
        for (part, of, what) in [
            (&self.head_paint, &self.head, "head"),
            (&self.cover_paint, &self.cover_open, "open cover"),
        ] {
            if part.is_some() && of.is_none() {
                out.push(format!("status: the card's {what}'s paint with no {what}"));
            }
        }
        if let Some(ink) = self.page_ink
            && ink.iter().any(|c| !(0.0..=1.0).contains(c))
        {
            out.push(format!(
                "status: the card's page_ink of {ink:?} (each from 0 to 1)"
            ));
        }
        out
    }

    /// Every file it names: its pictures.
    fn files_mut(&mut self) -> Vec<&mut String> {
        let mut out: Vec<&mut String> = [
            &mut self.head,
            &mut self.head_paint,
            &mut self.rule,
            &mut self.plate,
            &mut self.tile,
            &mut self.tile_hover,
            &mut self.tile_chosen,
            &mut self.tile_paint,
            &mut self.row,
            &mut self.row_done,
            &mut self.cover,
            &mut self.cover_open,
            &mut self.cover_paint,
            &mut self.mark,
            &mut self.mark_done,
            &mut self.cost,
            &mut self.strength,
            &mut self.page,
            &mut self.fold,
            &mut self.fold_open,
            &mut self.strap,
            &mut self.close,
            &mut self.back,
        ]
        .into_iter()
        .flatten()
        .collect();
        out.extend(self.pictures.values_mut());
        out
    }
}

/// A status board's tabs (`status_board/tabs.rs`): a tab's plate, cut in nine (`plate_cut`),
/// at rest, under the pointer and chosen; each tab's icon; the badge the chat's unread lines are
/// counted on; and the backdrop of the chat's page and the history's, cut in nine
/// (`page_cut`). Every picture may be left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusTabs {
    pub plate: Option<String>,
    pub plate_hover: Option<String>,
    pub plate_chosen: Option<String>,
    #[serde(default)]
    pub plate_cut: [f32; 4],
    pub seats: Option<String>,
    pub chat: Option<String>,
    pub history: Option<String>,
    pub badge: Option<String>,
    pub page: Option<String>,
    #[serde(default)]
    pub page_cut: [f32; 4],
}

/// A status board's chat (`status_board/chat_page.rs`): the field a message is written in, cut
/// in nine (`field_cut`), and the same while it has the keyboard; the button that sends; the
/// voice chat's head, a plate cut in nine (`voice_cut`), and its buttons (join, leave, mute
/// while the microphone is open, unmute while it is shut, and the rest of it); and the ring
/// round the emblem of somebody who speaks, white or grey, drawn in their paint made light.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusChat {
    pub field: Option<String>,
    pub field_focus: Option<String>,
    #[serde(default)]
    pub field_cut: [f32; 4],
    pub send: Option<String>,
    pub voice: Option<String>,
    #[serde(default)]
    pub voice_cut: [f32; 4],
    pub join: Option<String>,
    pub leave: Option<String>,
    pub mute: Option<String>,
    pub unmute: Option<String>,
    pub more: Option<String>,
    pub speaking: Option<String>,
    /// The rest of the voice chat, which `more` opens beside the board (format 71): shutting out
    /// everybody and hearing them again, a key held to talk (off, and on), the headings of the
    /// microphones and of the speakers, and somebody made quieter and louder.
    pub deafen: Option<String>,
    pub undeafen: Option<String>,
    pub talk: Option<String>,
    pub talk_on: Option<String>,
    pub microphone: Option<String>,
    pub speaker: Option<String>,
    pub quieter: Option<String>,
    pub louder: Option<String>,
}

/// A status board's history (`status_board/history_page.rs`): a move's row, cut in nine
/// (`row_cut`), and the row of the move looked at; the steps (to the start, a move back, a move
/// on, the game now); and *Show again*'s button, and the same while it runs.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusHistory {
    pub row: Option<String>,
    pub row_chosen: Option<String>,
    #[serde(default)]
    pub row_cut: [f32; 4],
    pub first: Option<String>,
    pub back: Option<String>,
    pub next: Option<String>,
    pub live: Option<String>,
    pub again: Option<String>,
    pub stop: Option<String>,
    /// (format 71) The button on a row whose move put a piece on the board in a scene of its own
    /// (a sea, a blizzard, the ice, the dark, a mire, a masque, an abyss, a pyramid, a gateway, a heap it slept
    /// under, the first slime, the moon, a star, a burning shaft), which plays it again; and the one on a row whose words are
    /// longer than it shows, which shows all of them.
    pub replay: Option<String>,
    pub whole: Option<String>,
}

/// The typeface of a look's own panels' lettering (a status board's headings, seat labels and
/// figures; an action bar's labels, costs and seal): both are the client's own, compiled in
/// (`fonts.rs`); every other word is Fira Sans.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    /// Fira Sans SemiBold, the interface's own.
    #[default]
    Sans,
    /// Noto Serif Condensed Bold: lettering, as a map's names are.
    Serif,
}

/// A number of one of the view's own maps (`ext.view.<map>.<key>`: what the next of something
/// costs), shown in a status board's heading with its icon, and said with the look's words.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusGlobal {
    pub map: String,
    pub key: String,
    pub label: String,
    pub icon: Option<String>,
}

/// One of a seat's counters of the view (`ext.view.seats.<seat>.counters`, by its id) on its
/// plaque: its icon, and how it shows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusValue {
    pub counter: String,
    /// A picture, square; the counter's label stands in its place without one.
    pub icon: Option<String>,
    #[serde(default)]
    pub show: Shows,
    /// With `show = "slots"`: an empty slot and a full one, each a picture.
    pub slot: Option<String>,
    pub slot_full: Option<String>,
    /// With `show = "meter"`: the meter's trough, a picture cut in nine (`meter_cut`).
    pub meter: Option<String>,
    /// And what fills it, white or grey, cut the same, drawn in the seat's paint made light as
    /// far along as the value says.
    pub meter_fill: Option<String>,
    #[serde(default)]
    pub meter_cut: [f32; 4],
}

/// How a counter shows on a seat's plaque. One with no most in the view shows its figure,
/// whatever the look says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shows {
    /// Its icon and its figure.
    #[default]
    Number,
    /// A slot for each up to its most, the first so many full.
    Slots,
    /// A meter towards its most, with its figure.
    Meter,
}

/// The pieces of a seat's detail of kind `pieces` (`detail`, by its id: a pool) shown as their
/// portraits (`PieceLook::picture`), those of these kinds: each lit while fewer than all of it
/// are in the detail (some are on the table), dim while all are.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusPortraits {
    pub detail: String,
    pub pieces: Vec<String>,
}

/// The most slots a counter shows as slots: past it, its figure.
pub const MOST_SLOTS: u32 = 12;

impl StatusLook {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut picture = |what: &str, file: &Option<String>| {
            if let Some(file) = file
                && !assets::exists(file)
            {
                out.push(format!("status: no picture {file} for its {what}"));
            }
        };
        picture("frame", &self.frame);
        picture("crest", &self.crest);
        picture("heading", &self.heading);
        picture("heading under the pointer", &self.heading_hover);
        picture("divider", &self.divider);
        picture("plaque", &self.plaque);
        picture("plaque's paint", &self.plaque_paint);
        picture("medallion", &self.medallion);
        picture("medallion's glow", &self.medallion_glow);
        picture("first player's mark", &self.first_mark);
        picture("portraits' ring", &self.portrait_ring);
        let (tabs, chat, history) = (&self.tabs, &self.chat, &self.history);
        for (what, file) in [
            ("tab's plate", &tabs.plate),
            ("tab's plate under the pointer", &tabs.plate_hover),
            ("chosen tab's plate", &tabs.plate_chosen),
            ("seats' tab", &tabs.seats),
            ("chat's tab", &tabs.chat),
            ("history's tab", &tabs.history),
            ("badge", &tabs.badge),
            ("page", &tabs.page),
            ("chat's field", &chat.field),
            ("chat's field with the keyboard", &chat.field_focus),
            ("chat's send", &chat.send),
            ("voice chat's head", &chat.voice),
            ("voice chat's join", &chat.join),
            ("voice chat's leave", &chat.leave),
            ("voice chat's mute", &chat.mute),
            ("voice chat's unmute", &chat.unmute),
            ("voice chat's more", &chat.more),
            ("ring round a speaker", &chat.speaking),
            ("voice chat's deafen", &chat.deafen),
            ("voice chat's undeafen", &chat.undeafen),
            ("voice chat's talk", &chat.talk),
            ("voice chat's talk, on", &chat.talk_on),
            ("voice chat's microphones", &chat.microphone),
            ("voice chat's speakers", &chat.speaker),
            ("voice chat's quieter", &chat.quieter),
            ("voice chat's louder", &chat.louder),
            ("history's row", &history.row),
            ("history's chosen row", &history.row_chosen),
            ("history's first", &history.first),
            ("history's back", &history.back),
            ("history's next", &history.next),
            ("history's live", &history.live),
            ("history's again", &history.again),
            ("history's stop", &history.stop),
            ("history's replay", &history.replay),
            ("history's whole", &history.whole),
            (
                "track's icon",
                self.track.as_ref().map_or(&None, |t| &t.icon),
            ),
            ("track's end", self.track.as_ref().map_or(&None, |t| &t.end)),
            (
                "track's plate",
                self.track.as_ref().map_or(&None, |t| &t.plate),
            ),
            (
                "track's plate under the pointer",
                self.track.as_ref().map_or(&None, |t| &t.plate_hover),
            ),
        ] {
            picture(what, file);
        }
        for (what, file) in self.card.parts() {
            picture(what, file);
        }
        for (entry, file) in &self.card.pictures {
            picture(&format!("card's {entry}"), &Some(file.clone()));
        }
        for (color, file) in &self.emblems {
            picture(&format!("emblem of {color}"), &Some(file.clone()));
        }
        for global in &self.globals {
            picture(&format!("{}'s icon", global.label), &global.icon);
        }
        for holding in &self.holdings {
            picture(&format!("{}'s icon", holding.label), &holding.icon);
        }
        for value in &self.values {
            let counter = &value.counter;
            picture(&format!("{counter}'s icon"), &value.icon);
            picture(&format!("{counter}'s empty slot"), &value.slot);
            picture(&format!("{counter}'s full slot"), &value.slot_full);
            picture(&format!("{counter}'s meter"), &value.meter);
            picture(&format!("{counter}'s meter's fill"), &value.meter_fill);
        }
        for (what, cut) in [
            ("frame_cut", self.frame_cut),
            ("heading_cut", self.heading_cut),
            ("plaque_cut", self.plaque_cut),
            ("plate_cut", self.tabs.plate_cut),
            ("page_cut", self.tabs.page_cut),
            ("field_cut", self.chat.field_cut),
            ("voice_cut", self.chat.voice_cut),
            ("row_cut", self.history.row_cut),
        ]
        .into_iter()
        .chain(self.values.iter().map(|v| ("meter_cut", v.meter_cut)))
        {
            if cut.iter().any(|c| !c.is_finite() || *c < 0.0) {
                out.push(format!("status: a {what} below nothing"));
            }
        }
        if let Some(track) = &self.track {
            let named = [&track.view, &track.spaces, &track.at];
            if named
                .into_iter()
                .chain(&track.label)
                .any(|s| s.trim().is_empty())
            {
                out.push("status: a track of no part of the view, or with no words".into());
            }
            if !track.lit.iter().all(|c| (0.0..=1.0).contains(c)) {
                out.push("status: the track's paint is three numbers from 0 to 1".into());
            }
        }
        for holding in &self.holdings {
            if [&holding.label, &holding.list, &holding.seats]
                .iter()
                .any(|s| s.trim().is_empty())
            {
                out.push(
                    "status: a holding with no label, or of no list of the view or its seats"
                        .into(),
                );
            }
        }
        out.extend(self.card.problems());
        if self.plaque_paint.is_some() && self.plaque.is_none() {
            out.push("status: a plaque's paint with no plaque".into());
        }
        // A picture of a state with none for the thing at rest.
        for (what, state, rest) in [
            (
                "a heading under the pointer, with none at rest",
                &self.heading_hover,
                &self.heading,
            ),
            (
                "a tab's plate under the pointer, with none at rest",
                &tabs.plate_hover,
                &tabs.plate,
            ),
            (
                "a chosen tab's plate, with none at rest",
                &tabs.plate_chosen,
                &tabs.plate,
            ),
            (
                "a field with the keyboard, with no field",
                &chat.field_focus,
                &chat.field,
            ),
            (
                "a chosen row, with no row",
                &history.row_chosen,
                &history.row,
            ),
            ("a stop, with no again", &history.stop, &history.again),
            (
                "a card's tile under the pointer, with none at rest",
                &self.card.tile_hover,
                &self.card.tile,
            ),
            (
                "a card's chosen tile, with none at rest",
                &self.card.tile_chosen,
                &self.card.tile,
            ),
            (
                "a card's open cover, with none shut",
                &self.card.cover_open,
                &self.card.cover,
            ),
            (
                "a card's mark of what is done, with none to do",
                &self.card.mark_done,
                &self.card.mark,
            ),
            (
                "a card's row of what is done, with none to do",
                &self.card.row_done,
                &self.card.row,
            ),
            (
                "a card's open fold, with none shut",
                &self.card.fold_open,
                &self.card.fold,
            ),
        ] {
            if state.is_some() && rest.is_none() {
                out.push(format!("status: {what}"));
            }
        }
        if self.first_mark.is_some() != self.first.is_some() {
            out.push("status: the first player's key and mark, or neither".into());
        }
        if self.first.as_deref().is_some_and(|f| f.trim().is_empty()) {
            out.push("status: an empty view key for the first player".into());
        }
        for global in &self.globals {
            if global.map.trim().is_empty() || global.key.trim().is_empty() {
                out.push("status: a global value with no map or key of the view".into());
            }
            if global.label.trim().is_empty() {
                out.push(format!(
                    "status: no words for the global value {}.{}",
                    global.map, global.key
                ));
            }
        }
        let mut seen = BTreeSet::new();
        for value in &self.values {
            let counter = &value.counter;
            if counter.trim().is_empty() {
                out.push("status: a value with no counter".into());
            } else if !seen.insert(counter.as_str()) {
                out.push(format!("status: the counter {counter} twice"));
            }
            if value.show != Shows::Slots && (value.slot.is_some() || value.slot_full.is_some()) {
                out.push(format!("status: {counter}'s slots, but it shows no slots"));
            }
            if value.show != Shows::Meter && (value.meter.is_some() || value.meter_fill.is_some()) {
                out.push(format!("status: {counter}'s meter, but it shows no meter"));
            }
        }
        if let Some(portraits) = &self.portraits {
            if portraits.detail.trim().is_empty() {
                out.push("status: portraits of no detail".into());
            }
            if portraits.pieces.is_empty() {
                out.push("status: portraits of no pieces".into());
            }
        }
        out
    }

    /// Every file it names: its pictures.
    fn files_mut(&mut self) -> Vec<&mut String> {
        let mut out: Vec<&mut String> = Vec::new();
        out.extend(
            [
                &mut self.frame,
                &mut self.crest,
                &mut self.heading,
                &mut self.heading_hover,
                &mut self.divider,
                &mut self.plaque,
                &mut self.plaque_paint,
                &mut self.medallion,
                &mut self.medallion_glow,
                &mut self.first_mark,
                &mut self.portrait_ring,
            ]
            .into_iter()
            .flatten(),
        );
        let (tabs, chat, history) = (&mut self.tabs, &mut self.chat, &mut self.history);
        out.extend(
            [
                &mut tabs.plate,
                &mut tabs.plate_hover,
                &mut tabs.plate_chosen,
                &mut tabs.seats,
                &mut tabs.chat,
                &mut tabs.history,
                &mut tabs.badge,
                &mut tabs.page,
                &mut chat.field,
                &mut chat.field_focus,
                &mut chat.send,
                &mut chat.voice,
                &mut chat.join,
                &mut chat.leave,
                &mut chat.mute,
                &mut chat.unmute,
                &mut chat.more,
                &mut chat.speaking,
                &mut chat.deafen,
                &mut chat.undeafen,
                &mut chat.talk,
                &mut chat.talk_on,
                &mut chat.microphone,
                &mut chat.speaker,
                &mut chat.quieter,
                &mut chat.louder,
                &mut history.replay,
                &mut history.whole,
                &mut history.row,
                &mut history.row_chosen,
                &mut history.first,
                &mut history.back,
                &mut history.next,
                &mut history.live,
                &mut history.again,
                &mut history.stop,
            ]
            .into_iter()
            .flatten(),
        );
        if let Some(track) = &mut self.track {
            let StatusTrack {
                icon,
                end,
                plate,
                plate_hover,
                ..
            } = track;
            out.extend([icon, end, plate, plate_hover].into_iter().flatten());
        }
        out.extend(self.card.files_mut());
        out.extend(self.emblems.values_mut());
        out.extend(self.globals.iter_mut().filter_map(|g| g.icon.as_mut()));
        out.extend(self.holdings.iter_mut().filter_map(|h| h.icon.as_mut()));
        for value in &mut self.values {
            out.extend(
                [
                    &mut value.icon,
                    &mut value.slot,
                    &mut value.slot_full,
                    &mut value.meter,
                    &mut value.meter_fill,
                ]
                .into_iter()
                .flatten(),
            );
        }
        out
    }

    /// The look of a counter on the plaques, if it shows one.
    pub fn value(&self, counter: &str) -> Option<&StatusValue> {
        self.values.iter().find(|v| v.counter == counter)
    }
}

/// Where the table may stand while the game is watched (`environment_choice.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentLook {
    /// A place, by the id of its file (`assets/environments/`): the table stands there while the
    /// game is watched, for a player who has never chosen one (`environment::Own`). Never in place
    /// of the player's own choice; one this client does not have is passed over.
    pub suggests: Option<String>,
    /// (format 60) Whether the board stands on a pedestal as large as its slab, with a seat at
    /// each player's side of it, where the place has them (`environment::Pedestal`), and not on
    /// the place's table: for a game that lays nothing beside its board.
    #[serde(default)]
    pub pedestal: bool,
    /// (format 66) With `pedestal`: a piece laid in the floor under it, where the place has room
    /// for one (`environment::Pedestal::inlay`).
    pub inlay: Option<InlayLook>,
    /// (format 66) With `pedestal`: who sits in the seats of everyone but the player.
    pub sitter: Option<SitterLook>,
}

/// A piece of the game's drawn as large as the floor round a pedestal and sunk in it
/// (`sitters.rs`): the dais the board and its players are on.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlayLook {
    /// The piece (`[pieces]`) while nobody is to play. What rests on it, rests where its
    /// `rests_at` says, which is laid level with the floor there.
    pub piece: String,
    /// For the seat to play, by its color word, the piece whose parts after the first it then
    /// has the look of: a light in it turns to the seat's color. Pieces of the same model.
    #[serde(default)]
    pub seats: BTreeMap<String, String>,
}

/// A figure in each seat but the player's own (`sitters.rs`): a piece with a skeleton, made
/// sitting, drawn as its seat's are (`SeatLook::parts`) and as large as a person.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitterLook {
    /// The piece (`[pieces]`). It goes round in its `stands` clip.
    pub piece: String,
    /// How many times larger than its model it is drawn.
    pub scale: f32,
    /// The height in its model (in metres) of what it sits on.
    pub sits_at: f32,
    /// The clips of it (by their names in the piece's `clips`) it plays now and then, one at a
    /// time, in no order: each from where `stands` begins and back to there.
    #[serde(default)]
    pub gestures: Vec<String>,
}

impl EnvironmentLook {
    /// What is wrong with what it puts in the room, against the look's pieces.
    fn problems(&self, pieces: &BTreeMap<String, PieceLook>) -> Vec<String> {
        let mut out = Vec::new();
        if !self.pedestal && (self.inlay.is_some() || self.sitter.is_some()) {
            out.push("environment: an inlay or a sitter, and no pedestal".into());
        }
        if let Some(inlay) = &self.inlay {
            let model = |name: &String| pieces.get(name).map(|p| &p.model);
            let own = model(&inlay.piece);
            if own.is_none() {
                out.push(format!("environment inlay: no piece {}", inlay.piece));
            }
            for (word, piece) in &inlay.seats {
                if model(piece).is_none() || model(piece) != own {
                    out.push(format!(
                        "environment inlay: {word}'s piece {piece} is none of its model"
                    ));
                }
            }
        }
        if let Some(sitter) = &self.sitter {
            match pieces.get(&sitter.piece) {
                None => out.push(format!("environment sitter: no piece {}", sitter.piece)),
                Some(piece) => out.extend(
                    sitter
                        .gestures
                        .iter()
                        .filter(|g| !piece.clips.contains_key(*g))
                        .map(|g| format!("environment sitter: no clip {g} on {}", sitter.piece)),
                ),
            }
            if !(sitter.scale.is_finite() && sitter.scale > 0.0) || !sitter.sits_at.is_finite() {
                out.push("environment sitter: a scale over 0, and a height to sit at".into());
            }
        }
        out
    }
}

/// How playing a seat is shown: the actions whose selections' positions are always lit (by
/// the selection's `action`), as they are when the player lights the legal moves (`L`); and
/// whether the positions are lit whenever a click on one is all the turn can go on by
/// (`asked`: a game that asks for an area after an action, never one whose every turn is a
/// click on the board); and the first choices of the selections that are sent as soon as they
/// make a whole move (`at_once`, format 62: a click on a position whose effect is to be seen
/// before the next is chosen; *Play* is not asked for); and the choices whose position is shown
/// by what stands there (`on_badges`, format 112): by the choice's value, the keys of the
/// badges whose pieces glow in the seat's paint in place of the position being lit (a key that
/// ends in `*` stands for all that begin so). `choose_alone` (format 44) is read and does
/// nothing: every selection is the player's to make in every game (Bingle's ADR 0190).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayLook {
    #[serde(default)]
    pub lit: Vec<String>,
    #[serde(default)]
    pub asked: bool,
    #[serde(default)]
    pub choose_alone: bool,
    #[serde(default)]
    pub at_once: Vec<String>,
    #[serde(default)]
    pub on_badges: BTreeMap<String, Vec<String>>,
}

impl PlayLook {
    /// Whether the choice `value` is of a position shown by a badge of this key there.
    pub fn is_on_badge(&self, value: &str, key: &str) -> bool {
        let fits = |said: &String| match said.strip_suffix('*') {
            Some(start) => key.starts_with(start),
            None => key == said,
        };
        self.on_badges
            .get(value)
            .is_some_and(|keys| keys.iter().any(fits))
    }

    fn problems(&self, badges: &BTreeMap<String, BadgeLook>) -> Vec<String> {
        let drawn = |choice: &str| badges.keys().any(|key| self.is_on_badge(choice, key));
        self.on_badges
            .keys()
            .filter(|choice| !drawn(choice))
            .map(|choice| format!("play: no badge for {choice}"))
            .collect()
    }
}

/// A card game's table as this file lays it out: its piles, the choices clicks on them make,
/// and its score sheet.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardsLook {
    /// Choices made together, several in any order, before the one that plays them: the start
    /// of their values (a set of pins, then the ball that knocks them down). The server lists
    /// a move's in its own order; the client sends them so.
    pub together: Option<String>,
    /// The view's score sheet, by its name in the view: frames, each with its marks and, once
    /// scored, its total.
    pub sheet: Option<String>,
    /// The choice a click on a card the player sees makes: this, then the card's kind (a card
    /// of their hand played, discarded or passed, whichever the game is asking for).
    pub play: Option<String>,
    /// How far the cloth reaches from the table's middle, for a table laid round its seats,
    /// when that is farther than its piles (room for what else stands on it).
    pub radius: Option<f32>,
    /// Each zone's pile, by the zone's id.
    pub piles: BTreeMap<String, PileLook>,
}

impl CardsLook {
    /// Whether the table is laid round its seats: some pile is each seat's own.
    pub fn seated(&self) -> bool {
        self.piles.values().any(|p| p.seat.is_some())
    }

    /// The pile a zone of the position is drawn as: a seat's own (`hand:2`) by the zone's id.
    pub fn pile(&self, zone: &str) -> Option<&PileLook> {
        self.piles.get(zone.split(':').next().unwrap_or(zone))
    }
}

/// Which pile a card game's deck is, and whether its shuffle and its deals are shown: every
/// card game has both unless its look turns one off.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct DealingLook {
    /// The zone whose pile is the deck, when the stock or an empty pile is not the one.
    pub deck: Option<String>,
    pub shuffle: bool,
    pub deal: bool,
}

impl Default for DealingLook {
    fn default() -> Self {
        DealingLook {
            deck: None,
            shuffle: true,
            deal: true,
        }
    }
}

/// Where a zone's pile lies (its first card's middle, x and z in metres: any origin, the whole
/// is centred), how its cards lie, and the choice a click on it makes. Or, for a zone each
/// seat has one of (`seat`), where each lies on its seat's own terms: to the seat's right, and
/// from the table's middle towards it; the table is then laid round its seats, the middle the
/// origin of every `at`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PileLook {
    #[serde(default)]
    pub at: [f32; 2],
    pub seat: Option<[f32; 2]>,
    #[serde(default)]
    pub spread: crate::card_layout::Spread,
    pub click: Option<String>,
    /// Shown only while this other zone is empty (the trick before, until the next is led);
    /// a card it shows is not also drawn where else the position has it.
    pub unless: Option<String>,
}

/// How a position the view tints with one key is drawn: a piece of the file's laid on it (a
/// tile, nobody's), or a stamp of a material on it, `size` of the pitch across; and whether the
/// piece standing there glows, in `glow` (sRGB, as a material's `tint`), as a piece a click
/// picks glows red (format 29: the piece that leads the others the move carries along).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TintLook {
    pub piece: Option<String>,
    pub stamp: Option<String>,
    pub size: Option<f32>,
    pub glow: Option<[f32; 3]>,
}

/// How a badge the view marks a position with is drawn: a piece of the file's, nobody's (a
/// structure standing there).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BadgeLook {
    pub piece: String,
    /// The piece it is instead on a position that has one of its own, by the position's id (format
    /// 85): the same structure as it was built there, or with that position's own marks on it.
    #[serde(default)]
    pub pieces: BTreeMap<String, String>,
    /// The piece of its position that stands on it, where one does.
    pub carries: Option<CarriesLook>,
    /// What is heard as a move puts one on the board, and as one takes it off (format 57).
    #[serde(default)]
    pub sounds: BadgeSounds,
    /// The key of another badge whose piece this one's goes over (what buries a structure):
    /// it stands where that one does, on the same floor, taking no room of its own, and is not
    /// drawn where that one is not (format 62).
    pub covers: Option<String>,
    /// Where its piece lies on a position that has a place for it, by the position's id: a point
    /// of the picture's canvas, as an area's `stand` is (format 69). It lies there at its full
    /// size, taking no room of the position's pieces.
    #[serde(default)]
    pub at: BTreeMap<String, [f32; 2]>,
    /// What is written before its piece's foot, small, by the position's id (format 81): a few
    /// figures, small letters and dashes, such as what a die must show to mean it (`tags.rs`).
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    /// A move that puts this badge on the board is told on a banner and followed by the camera
    /// whoever plays it, the player's own too (format 62): what the rules do to the board then
    /// is more than the piece they clicked.
    #[serde(default)]
    pub heralded: bool,
}

/// The sounds of a badge's piece, each a file of the client's, by the moment of the piece's
/// `clips` it goes with. One not given is silent: a mark that comes and goes is no moment
/// every game has, so there is no sound of every game's for it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BadgeSounds {
    pub arrives: Option<String>,
    pub taken: Option<String>,
}

impl BadgeSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.arrives, &self.taken].into_iter().flatten()
    }
}

/// How the sea a piece rises out of looks and sounds (`PieceLook::sea`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeaLook {
    /// The water's color and that of the light that comes up from under it, sRGB as a
    /// material's `tint`; the client's own (a deep teal, a pale green) where not given.
    pub water: Option<[f32; 3]>,
    pub glow: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: SeaSounds,
}

/// The sounds of a piece rising out of a sea, each a file of the client's: as the storm gathers
/// (the rain and the wind, as long as they last), as the piece starts to rise, as it wakes, and
/// as the sea drains. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeaSounds {
    pub gathers: Option<String>,
    pub rises: Option<String>,
    pub wakes: Option<String>,
    pub ebbs: Option<String>,
}

impl SeaSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.rises, &self.wakes, &self.ebbs]
            .into_iter()
            .flatten()
    }
}

/// What is wrong with the sea a piece rises out of, if its look gives it one.
fn sea_problems(piece: &PieceLook) -> Vec<String> {
    let Some(sea) = &piece.sea else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if piece.rises.is_empty() {
        out.push("a sea, but no action it rises by".to_string());
    }
    for (what, color) in [("water", sea.water), ("glow", sea.glow)] {
        if color.is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v))) {
            out.push(format!("sea: {what} is three numbers from 0 to 1"));
        }
    }
    for file in sea.sounds.files().filter(|f| !assets::exists(f)) {
        out.push(format!("sea: no sound {file}"));
    }
    out
}

/// The blizzard a piece awakens in (`PieceLook::blizzard`, `blizzard.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlizzardLook {
    /// Where the piece's eyes are on its model, in its own metres: what is seen of it first,
    /// burning in the snow. At most two.
    #[serde(default)]
    pub eyes: Vec<[f32; 3]>,
    /// Their light, sRGB as a material's `tint`; the client's own (an ember's red) without.
    pub glow: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: BlizzardSounds,
}

/// The sounds of a piece awakening in a blizzard, each a file of the client's: the wind and the
/// snow, as long as they last, and what laughs in it. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlizzardSounds {
    pub gathers: Option<String>,
    pub laughs: Option<String>,
}

impl BlizzardSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.laughs].into_iter().flatten()
    }
}

/// What is wrong with the blizzard a piece awakens in, if its look gives it one.
fn blizzard_problems(piece: &PieceLook) -> Vec<String> {
    let Some(look) = &piece.blizzard else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if piece.rises.is_empty() {
        out.push("a blizzard, but no action it rises by".to_string());
    }
    if piece.sea.is_some() {
        out.push("a sea and a blizzard: it awakens in one of them".to_string());
    }
    if look.eyes.len() > 2 {
        out.push("blizzard: eyes are two at most".to_string());
    }
    if look
        .eyes
        .iter()
        .flatten()
        .any(|v| !v.is_finite() || v.abs() > 0.5)
    {
        out.push("blizzard: an eye is not on the model".to_string());
    }
    if look
        .glow
        .is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v)))
    {
        out.push("blizzard: glow is three numbers from 0 to 1".to_string());
    }
    for file in look.sounds.files().filter(|f| !assets::exists(f)) {
        out.push(format!("blizzard: no sound {file}"));
    }
    out
}

/// The ice a piece awakens out of (`PieceLook::icebound`, `icebound.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IceboundLook {
    /// The light in its cracks, sRGB as a material's `tint`; the client's own (a cold blue)
    /// without.
    pub glow: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: IceboundSounds,
}

/// The sounds of a piece awakening out of the ice, each a file of the client's: as the ice forms,
/// at each of its three cracks, as it bursts, and as what is left of it goes. One not given is
/// silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IceboundSounds {
    pub forms: Option<String>,
    pub cracks: Option<String>,
    pub bursts: Option<String>,
    pub thaws: Option<String>,
}

impl IceboundSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.forms, &self.cracks, &self.bursts, &self.thaws]
            .into_iter()
            .flatten()
    }
}

/// What is wrong with the ice a piece awakens out of, if its look gives it any.
fn icebound_problems(piece: &PieceLook) -> Vec<String> {
    let Some(look) = &piece.icebound else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if piece.rises.is_empty() {
        out.push("icebound, but no action it rises by".to_string());
    }
    if piece.sea.is_some() || piece.blizzard.is_some() {
        out.push("icebound, and a sea or a blizzard: it awakens in one of them".to_string());
    }
    if look
        .glow
        .is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v)))
    {
        out.push("icebound: glow is three numbers from 0 to 1".to_string());
    }
    for file in look.sounds.files().filter(|f| !assets::exists(f)) {
        out.push(format!("icebound: no sound {file}"));
    }
    out
}

/// The dark a piece awakens out of (`PieceLook::umbra`, `umbra.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UmbraLook {
    /// Where the piece's own eye is on its model, in its own metres: what the great eye sinks into
    /// at the last. Halfway up it and more without.
    pub eye: Option<[f32; 3]>,
    /// The great eye's fire, sRGB as a material's `tint`; the client's own (an orange) without.
    pub fire: Option<[f32; 3]>,
    /// The light along the edges of the shadow, and on the piece before the eye opens; the
    /// client's own (a cold violet blue) without.
    pub rim: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: UmbraSounds,
}

/// The sounds of a piece awakening out of the dark, each a file of the client's: as the dark
/// gathers, as the piece is drawn up out of it, as the great eye opens, and as the dark drains
/// away. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UmbraSounds {
    pub gathers: Option<String>,
    pub rises: Option<String>,
    pub wakes: Option<String>,
    pub drains: Option<String>,
}

impl UmbraSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.rises, &self.wakes, &self.drains]
            .into_iter()
            .flatten()
    }
}

/// What is wrong with the dark a piece awakens out of, if its look gives it any.
fn umbra_problems(piece: &PieceLook) -> Vec<String> {
    let Some(look) = &piece.umbra else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if piece.rises.is_empty() {
        out.push("an umbra, but no action it rises by".to_string());
    }
    if piece.sea.is_some() || piece.blizzard.is_some() || piece.icebound.is_some() {
        out.push(
            "an umbra, and a sea, a blizzard or the ice: it awakens in one of them".to_string(),
        );
    }
    if look
        .eye
        .is_some_and(|e| e.iter().any(|v| !v.is_finite() || v.abs() > 0.5))
    {
        out.push("umbra: the eye is not on the model".to_string());
    }
    for (what, color) in [("fire", look.fire), ("rim", look.rim)] {
        if color.is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v))) {
            out.push(format!("umbra: {what} is three numbers from 0 to 1"));
        }
    }
    for file in look.sounds.files().filter(|f| !assets::exists(f)) {
        out.push(format!("umbra: no sound {file}"));
    }
    out
}

/// The mire a piece awakens out of (`PieceLook::mire`, `mire.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MireLook {
    /// Where the piece's maw is on its model, in its own metres: where the light in its throat
    /// burns and its breath comes from as it bellows. Halfway up it, toward its front, without.
    pub maw: Option<[f32; 3]>,
    /// The moon's light, sRGB as a material's `tint`; the client's own (a sickly green) without.
    pub moon: Option<[f32; 3]>,
    /// The light in its throat, and what the moon turns to as it bellows; the client's own (a deep
    /// red) without.
    pub glow: Option<[f32; 3]>,
    /// What stands round the mire: dead trees, until it bellows. None without: a bare mire.
    pub young: Option<ActorLook>,
    #[serde(default)]
    pub sounds: MireSounds,
}

/// What stands in a scene a piece awakens in, beside the piece (`cast.rs`): a model with a
/// skeleton, looking out of the picture's front as a piece does, and the one clip it plays through
/// the scene, made to that scene's times: what stands round a mire (`MireLook::young`), a masque's
/// stage (`MasqueLook::stage`), an abyss's wreckage (`AbyssLook::wrack`), what was built where one
/// breaks up through the ground (`BreachLook::wreck`), the cats that come out of a moon
/// (`MoonlitLook::cats`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorLook {
    pub model: String,
    /// The look's name for what it is made of, and for what the parts of its model after the
    /// first are, by their names in it (`PieceLook::parts`).
    pub material: Option<String>,
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
    /// Its clip, by its name in the model.
    pub clip: String,
    /// (format 101) The clip that follows that one, for a scene that has two.
    pub then: Option<String>,
}

/// The sounds of a piece awakening out of a mire, each a file of the client's: as the mire
/// gathers, as the piece heaves itself out of it, as it bellows and what stands round it wakes,
/// and as the mire drains away. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MireSounds {
    pub gathers: Option<String>,
    pub rises: Option<String>,
    pub wakes: Option<String>,
    pub drains: Option<String>,
}

impl MireSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.rises, &self.wakes, &self.drains]
            .into_iter()
            .flatten()
    }
}

/// What is wrong with the mire a piece awakens out of, if its look gives it any.
fn mire_problems(piece: &PieceLook, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
    let Some(look) = &piece.mire else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if piece.rises.is_empty() {
        out.push("a mire, but no action it rises by".to_string());
    }
    if piece.sea.is_some()
        || piece.blizzard.is_some()
        || piece.icebound.is_some()
        || piece.umbra.is_some()
    {
        out.push(
            "a mire, and a sea, a blizzard, the ice or an umbra: it awakens in one of them"
                .to_string(),
        );
    }
    if look
        .maw
        .is_some_and(|e| e.iter().any(|v| !v.is_finite() || v.abs() > 0.5))
    {
        out.push("mire: the maw is not on the model".to_string());
    }
    for (what, color) in [("moon", look.moon), ("glow", look.glow)] {
        if color.is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v))) {
            out.push(format!("mire: {what} is three numbers from 0 to 1"));
        }
    }
    if let Some(young) = &look.young {
        out.extend(actor_problems("mire", young, materials));
    }
    for file in look.sounds.files().filter(|f| !assets::exists(f)) {
        out.push(format!("mire: no sound {file}"));
    }
    out
}

/// What is wrong with what stands in a scene (`scene`, the look's key for it).
fn actor_problems(
    scene: &str,
    actor: &ActorLook,
    materials: &BTreeMap<String, MaterialSpec>,
) -> Vec<String> {
    let model = &actor.model;
    let mut out: Vec<String> = actor
        .material
        .iter()
        .chain(actor.parts.values())
        .filter(|name| !materials.contains_key(*name))
        .map(|name| format!("{scene}: no material {name}"))
        .collect();
    if !assets::exists(model) {
        out.push(format!("{scene}: no model {model}"));
        return out;
    }
    let parts = assets::model_parts(model);
    for part in actor.parts.keys().filter(|p| !parts.contains(p)) {
        out.push(format!("{scene}: {model} has no part {part}"));
    }
    if assets::model_skin(model).is_none() {
        out.push(format!("{scene}: {model} has no skeleton"));
    }
    let clips = assets::model_animations(model);
    let asked = [&actor.clip].into_iter().chain(&actor.then);
    for clip in asked.filter(|c| !clips.contains(c)) {
        out.push(format!("{scene}: {model} has no clip {clip}"));
    }
    out
}

/// What is wrong with what is heard as a piece plays its clips (`PieceLook::sounds`).
fn heard_problems(piece: &PieceLook) -> Vec<String> {
    let mut out = Vec::new();
    for (moment, file) in &piece.sounds {
        if !piece.clips.contains_key(moment) {
            out.push(format!("a sound for {moment}, which it has no clip for"));
        }
        if !assets::exists(file) {
            out.push(format!("no sound {file}"));
        }
    }
    out
}

/// The masque a piece awakens in (`PieceLook::masque`, `masque.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasqueLook {
    /// Where the piece's eyes are on its model, in its own metres, as it stands there awake: they
    /// light as the sign does. Two at the most; none without.
    #[serde(default)]
    pub eyes: Vec<[f32; 3]>,
    /// The curtain's cloth, sRGB as a material's `tint`; the client's own (a tarnished ochre)
    /// without.
    pub cloth: Option<[f32; 3]>,
    /// The light of the sign that burns behind it, and of its eyes; the client's own (a yellow)
    /// without.
    pub sign: Option<[f32; 3]>,
    /// The stage: what the curtain hangs in, the footlights and the sign. None without: a curtain
    /// that hangs from nothing, and no more behind the piece than a glow.
    pub stage: Option<ActorLook>,
    #[serde(default)]
    pub sounds: MasqueSounds,
}

/// The sounds of a piece awakening in a masque, each a file of the client's: as the house goes
/// dark and the curtain parts, as the piece is raised through the trap, as the sign burns, and as
/// the curtain closes. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasqueSounds {
    pub gathers: Option<String>,
    pub rises: Option<String>,
    pub wakes: Option<String>,
    pub closes: Option<String>,
}

impl MasqueSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.rises, &self.wakes, &self.closes]
            .into_iter()
            .flatten()
    }
}

/// The abyss a piece awakens out of (`PieceLook::abyss`, `abyss.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbyssLook {
    /// Where the piece's eyes are on its model, in its own metres, as it stands there awake: they
    /// are seen far down before it is, and burn as it wakes. Three at the most; none without.
    #[serde(default)]
    pub eyes: Vec<[f32; 3]>,
    /// The light of what is drawn into the abyss, near it and far off, sRGB as a material's `tint`;
    /// the client's own (a gold, and a violet) without.
    pub hot: Option<[f32; 3]>,
    pub cold: Option<[f32; 3]>,
    /// The light of its eyes; the client's own (a green) without.
    pub gaze: Option<[f32; 3]>,
    /// What wheels round it: the wreckage of somewhere else. None without.
    pub wrack: Option<ActorLook>,
    /// (format 83) Once, that all of it was kept inside the area the piece rises in; without, it took
    /// the whole board. **Every scene is kept in its area now** (`plot.rs`), so this says nothing more; it
    /// is read, so that a look that says it is not refused.
    #[serde(default)]
    pub within: bool,
    #[serde(default)]
    pub sounds: AbyssSounds,
}

/// The sounds of a piece awakening out of an abyss, each a file of the client's: as the board falls
/// away, as the piece hauls itself up over the edge, as it wakes, and as the abyss closes. One not
/// given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbyssSounds {
    pub gathers: Option<String>,
    pub rises: Option<String>,
    pub wakes: Option<String>,
    pub closes: Option<String>,
}

impl AbyssSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.rises, &self.wakes, &self.closes]
            .into_iter()
            .flatten()
    }
}

/// The ground a piece breaks up through where it goes (`PieceLook::breach`, `breach.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreachLook {
    /// Where the piece's maw is on its model, in its own metres, as what it threw up comes down into
    /// it (`breach::GULPS`): near its top without.
    pub maw: Option<[f32; 3]>,
    /// The paint of the earth it breaks up and of the dust, and the light from under it, sRGB as a
    /// material's `tint`; the client's own without.
    pub earth: Option<[f32; 3]>,
    pub dust: Option<[f32; 3]>,
    pub glow: Option<[f32; 3]>,
    /// What was built there flying to pieces, drawn where it stood, turned and as large as it: made in
    /// its model's own frame. It goes as any piece taken off the table does without.
    pub wreck: Option<ActorLook>,
    #[serde(default)]
    pub sounds: BreachSounds,
}

/// The sounds of a piece breaking up through the ground, each a file of the client's: as the ground
/// trembles, as the piece bursts out of it, as what it threw up goes into its maw (only where something
/// does), and as the ground closes; and, in place of the first three where there is nothing for it to
/// destroy, one for all of it until the ground closes (`stirs`, format 84). One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreachSounds {
    pub rumbles: Option<String>,
    pub stirs: Option<String>,
    pub bursts: Option<String>,
    pub swallows: Option<String>,
    pub closes: Option<String>,
}

impl BreachSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [
            &self.rumbles,
            &self.stirs,
            &self.bursts,
            &self.swallows,
            &self.closes,
        ]
        .into_iter()
        .flatten()
    }
}

/// The water a piece takes others down into, and comes up out of with them (`PieceLook::depths`,
/// `depths.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepthsLook {
    /// The actions that take it off the board and under; and those of the selections after one, in the same
    /// move, that send others of its color down with it from where it stood. An action may be named with one
    /// choice of it, as in `PieceLook::rises`.
    #[serde(default)]
    pub sinks: Vec<String>,
    #[serde(default)]
    pub with: Vec<String>,
    /// The actions that put it on the board again, and with it whatever of its color comes onto the board
    /// where it does.
    #[serde(default)]
    pub surges: Vec<String>,
    /// The paint of the water, and the light from under it, sRGB as a material's `tint`; the client's own (all
    /// but black, and a green) without.
    pub water: Option<[f32; 3]>,
    pub glow: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: DepthsSounds,
}

/// The sounds of a piece going under and coming up, each a file of the client's: as the water darkens and
/// turns, as each of the others is dragged under, as the piece itself sinks, and as the water closes over it;
/// and as something passes under the area, as the piece breaks out of the water, and as that falls back and
/// drains. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepthsSounds {
    pub turns: Option<String>,
    pub drags: Option<String>,
    pub sinks: Option<String>,
    pub closes: Option<String>,
    pub passes: Option<String>,
    pub bursts: Option<String>,
    pub falls: Option<String>,
}

impl DepthsSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [
            &self.turns,
            &self.drags,
            &self.sinks,
            &self.closes,
            &self.passes,
            &self.bursts,
            &self.falls,
        ]
        .into_iter()
        .flatten()
    }

    fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        [
            &mut self.turns,
            &mut self.drags,
            &mut self.sinks,
            &mut self.closes,
            &mut self.passes,
            &mut self.bursts,
            &mut self.falls,
        ]
        .into_iter()
        .flatten()
    }
}

/// What is wrong with the water a piece goes under, if its look has it do so.
fn depths_problems(piece: &PieceLook) -> Vec<String> {
    let Some(look) = &piece.depths else {
        return Vec::new();
    };
    let mut out = scene_problems(
        "depths",
        (&[], 0),
        &[("water", look.water), ("glow", look.glow)],
        None,
        look.sounds.files().cloned(),
        &BTreeMap::new(),
    );
    if look.sinks.is_empty() && look.surges.is_empty() {
        out.push("depths: no action takes it under or brings it up".into());
    }
    if look.sinks.is_empty() && !look.with.is_empty() {
        out.push("depths: others go with it, and no action takes it under".into());
    }
    out
}

/// The ground a small piece springs up out of as it comes onto the board (`PieceLook::spring`,
/// `breach.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpringLook {
    /// The paint of the earth it throws up and of the dust, sRGB; the client's own without.
    pub earth: Option<[f32; 3]>,
    pub dust: Option<[f32; 3]>,
    /// From the first stir of the ground until it has landed: one for each that springs up.
    pub sound: Option<String>,
}

impl SpringLook {
    /// It as the ground a larger piece breaks up through.
    pub fn breach(&self) -> BreachLook {
        BreachLook {
            earth: self.earth,
            dust: self.dust,
            sounds: BreachSounds {
                bursts: self.sound.clone(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

/// What is wrong with the ground a small piece springs up out of, if its look has it do so.
fn spring_problems(piece: &PieceLook) -> Vec<String> {
    let Some(look) = &piece.spring else {
        return Vec::new();
    };
    scene_problems(
        "spring",
        (&[], 0),
        &[("earth", look.earth), ("dust", look.dust)],
        None,
        look.sound.iter().cloned(),
        &BTreeMap::new(),
    )
}

/// What is wrong with the ground a piece breaks up through, if its look has it do so.
fn breach_problems(piece: &PieceLook, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
    let Some(look) = &piece.breach else {
        return Vec::new();
    };
    scene_problems(
        "breach",
        (look.maw.as_slice(), 1),
        &[
            ("earth", look.earth),
            ("dust", look.dust),
            ("glow", look.glow),
        ],
        look.wreck.as_ref(),
        look.sounds.files().cloned(),
        materials,
    )
}

/// What is wrong with a scene's eyes, colors, model and sounds, for the scenes that have them alike.
fn scene_problems(
    scene: &str,
    (eyes, most): (&[[f32; 3]], usize),
    colors: &[(&str, Option<[f32; 3]>)],
    actor: Option<&ActorLook>,
    sounds: impl Iterator<Item = String>,
    materials: &BTreeMap<String, MaterialSpec>,
) -> Vec<String> {
    let mut out = Vec::new();
    if eyes.len() > most {
        out.push(format!("{scene}: more than {most} eyes"));
    }
    if eyes
        .iter()
        .flatten()
        .any(|v| !v.is_finite() || v.abs() > 0.5)
    {
        out.push(format!("{scene}: its eyes are not on the model"));
    }
    for (what, color) in colors {
        if color.is_some_and(|c| c.iter().any(|v| !(0.0..=1.0).contains(v))) {
            out.push(format!("{scene}: {what} is three numbers from 0 to 1"));
        }
    }
    if let Some(actor) = actor {
        out.extend(actor_problems(scene, actor, materials));
    }
    for file in sounds.filter(|f| !assets::exists(f)) {
        out.push(format!("{scene}: no sound {file}"));
    }
    out
}

/// The pyramid of light a piece awakens within (`PieceLook::pyramid`, `pyramid.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PyramidLook {
    /// Where the piece's eye is on its model, in its own metres, as it stands there awake: the beam comes
    /// out of it, and the way it is from the model's middle is the way the piece looks. Near its top, toward
    /// its front, without.
    pub eye: Option<[f32; 3]>,
    /// The light of the stones and of the lines on the ground, sRGB as a material's `tint`; the client's own
    /// (a green) without.
    pub stone: Option<[f32; 3]>,
    /// The light of its eye; the client's own (a pale green) without.
    pub gaze: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: PyramidSounds,
}

/// The sounds of a piece awakening within a pyramid, each a file of the client's: as the lines run in and
/// the blocks lock together, as the piece is raised, as its eye opens, and as the walls burst. One not given
/// is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PyramidSounds {
    pub gathers: Option<String>,
    pub rises: Option<String>,
    pub opens: Option<String>,
    pub bursts: Option<String>,
}

impl PyramidSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.rises, &self.opens, &self.bursts]
            .into_iter()
            .flatten()
    }
}

/// The gateway a piece comes through as it awakens (`PieceLook::gateway`, `gateway.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayLook {
    /// The light of the lock's lines and signs, sRGB as a material's `tint`; the client's own (a gold)
    /// without.
    pub light: Option<[f32; 3]>,
    /// The color of the sky that is seen through it; the client's own (a violet) without.
    pub sky: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: GatewaySounds,
}

/// The sounds of a piece coming through a gateway, each a file of the client's: as the lock draws itself
/// and the key comes down, as that turns, as the gateway opens, and as it bursts. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewaySounds {
    pub gathers: Option<String>,
    pub turns: Option<String>,
    pub opens: Option<String>,
    pub bursts: Option<String>,
}

impl GatewaySounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.turns, &self.opens, &self.bursts]
            .into_iter()
            .flatten()
    }
}

/// The heap of stone a piece has slept under until it awakens (`PieceLook::slumber`, `slumber.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlumberLook {
    /// Where the piece's eyes are on its model, in its own metres, as it stands there awake: they light as it
    /// opens them. Two at the most; none, and no light is seen in them.
    #[serde(default)]
    pub eyes: Vec<[f32; 3]>,
    /// Where its mouth is, wide open, the same: all there is about it is drawn in there as it yawns, and
    /// blown out again. Half way up its front without.
    pub mouth: Option<[f32; 3]>,
    /// The light in the cracks of the stone, sRGB as a material's `tint`; the client's own (an ember's)
    /// without.
    pub light: Option<[f32; 3]>,
    /// The light of its eyes, and of those of what wells up round it; the client's own (a yellow) without.
    pub gaze: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: SlumberSounds,
}

impl SlumberLook {
    /// Its eyes, and its mouth after them.
    fn features(&self) -> impl Iterator<Item = &[f32; 3]> {
        self.eyes.iter().chain(&self.mouth)
    }
}

/// The sounds of a piece awakening from under a heap of stone, each a file of the client's: as the stones
/// come up and the heap breathes, as that opens, as the piece draws its breath, and as it lets that go. One
/// not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlumberSounds {
    pub gathers: Option<String>,
    pub opens: Option<String>,
    pub yawns: Option<String>,
    pub wakes: Option<String>,
}

impl SlumberSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.opens, &self.yawns, &self.wakes]
            .into_iter()
            .flatten()
    }
}

/// The first slime a piece is born of as it awakens (`PieceLook::genesis`, `genesis.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenesisLook {
    /// The color of its flesh, which is that of the egg and the cells, sRGB as a material's `tint`; the
    /// client's own (a rose) without.
    pub flesh: Option<[f32; 3]>,
    /// The light of their eyes and of the signs on the stones; the client's own (a yellow green) without.
    pub glow: Option<[f32; 3]>,
    /// The color of the slime; the client's own (a grey green) without.
    pub slime: Option<[f32; 3]>,
    /// The stone that stands round it, seven times, its faces as `genesis::FACE` says; none without.
    pub stones: Option<ActorLook>,
    #[serde(default)]
    pub sounds: GenesisSounds,
}

/// The sounds of a piece born of the first slime, each a file of the client's: as the slime wells up, as
/// the stones are thrust up out of it, from when the egg swells until all that came of it look up, as the
/// heap is torn open, and as all of it is called back. One not given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenesisSounds {
    pub wells: Option<String>,
    pub stones: Option<String>,
    pub divides: Option<String>,
    pub wakes: Option<String>,
    pub returns: Option<String>,
}

impl GenesisSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [
            &self.wells,
            &self.stones,
            &self.divides,
            &self.wakes,
            &self.returns,
        ]
        .into_iter()
        .flatten()
    }
}

/// The moon a piece comes down with as it awakens (`PieceLook::moonlit`, `moonlit.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoonlitLook {
    /// Where the piece's eyes are on its model, in its own metres, as it stands there awake: they light as it
    /// wakes, and the way they are from the moon it bears is the way it looks. Two at the most; none, and no light
    /// is seen in them.
    #[serde(default)]
    pub eyes: Vec<[f32; 3]>,
    /// Where the middle is of the moon it bears on its model (a disc behind its head), the same: the moon it came
    /// down with draws back into that. Without, it goes where most have their head.
    pub moon: Option<[f32; 3]>,
    /// And how far that reaches from there, in metres; a centimetre without.
    pub round: Option<f32>,
    /// The moon's light, sRGB as a material's `tint`; the client's own (a cold white) without.
    pub pale: Option<[f32; 3]>,
    /// The light of its eyes, of the moon's and of what is woken; the client's own (a green) without.
    pub gaze: Option<[f32; 3]>,
    /// What leaps out of the moon and sits round the piece: cats. Its `clip` begins `moonlit::LEAD` before it
    /// springs, its `then` at `moonlit::ATTENDS`, both to that module's times. None without.
    pub cats: Option<ActorLook>,
    #[serde(default)]
    pub sounds: MoonlitSounds,
}

impl MoonlitLook {
    /// Its eyes, and after them the middle of the moon it bears and a place on the edge of that.
    fn features(&self) -> impl Iterator<Item = [f32; 3]> {
        let round = self.round.unwrap_or(0.01);
        let moon = self.moon.into_iter();
        let moon = moon.flat_map(move |[x, y, z]| [[x, y, z], [x + round, y, z]]);
        self.eyes.iter().copied().chain(moon)
    }
}

/// The sounds of a piece coming down with the moon, each a file of the client's: as that comes up, as the cats leap
/// out of it, as it opens, comes down and draws back, and as the piece wakes, until they have gone again. One not
/// given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoonlitSounds {
    pub gathers: Option<String>,
    pub leaps: Option<String>,
    pub opens: Option<String>,
    pub wakes: Option<String>,
}

impl MoonlitSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.leaps, &self.opens, &self.wakes]
            .into_iter()
            .flatten()
    }
}

/// The star a piece awakens out of (`PieceLook::nova`, `nova.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NovaLook {
    /// Which of the three it is: a star that bursts, a dark one that falls in, or both, that become one.
    #[serde(default)]
    pub act: crate::nova::Act,
    /// Where the piece's eyes are on its model, in its own metres, as it stands there awake: they light one after
    /// another, in this order, as it wakes. `nova::EYES` at the most; none, and no light is seen in them.
    #[serde(default)]
    pub eyes: Vec<[f32; 3]>,
    /// Where what burns in it is on its model, the same: a dark star falls into it, and a galaxy is wound up into it.
    /// Without, where most have theirs.
    pub heart: Option<[f32; 3]>,
    /// The light of the star and of the piece's eyes, and that about the dark one, sRGB as a material's `tint`; the
    /// client's own (a gold and a violet) without.
    pub hot: Option<[f32; 3]>,
    pub cold: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: NovaSounds,
}

impl NovaLook {
    /// Its eyes, and after them its heart.
    fn features(&self) -> impl Iterator<Item = &[f32; 3]> {
        self.eyes.iter().chain(&self.heart)
    }
}

/// The sounds of a piece awakening out of a star, each a file of the client's: as that is lit, as the two meet, as the
/// piece is laid bare, as its eyes light (or as it wakes, where they do at once), and as all of it goes. One not given
/// is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NovaSounds {
    pub gathers: Option<String>,
    pub meets: Option<String>,
    pub bursts: Option<String>,
    pub opens: Option<String>,
    pub closes: Option<String>,
}

impl NovaSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [
            &self.gathers,
            &self.meets,
            &self.bursts,
            &self.opens,
            &self.closes,
        ]
        .into_iter()
        .flatten()
    }
}

/// The burning shaft a piece is raised out of as it awakens (`PieceLook::hellmouth`, `hellmouth.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HellmouthLook {
    /// Where the piece's torch burns on its model, in its own metres, as it stands there: it is lit as the piece
    /// wakes, and goes where that place of it does. Without, none is.
    pub torch: Option<[f32; 3]>,
    /// The paint of the fire, and of the glow in the depth, sRGB as a material's `tint`; the client's own (an
    /// orange and a red) without.
    pub light: Option<[f32; 3]>,
    pub deep: Option<[f32; 3]>,
    #[serde(default)]
    pub sounds: HellmouthSounds,
}

/// The sounds of a piece awakening out of a burning shaft, each a file of the client's: as the fires catch and the
/// star is drawn, as its stones give way, as the piece is raised, as it wakes, and as the stones come up again. One not
/// given is silent.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HellmouthSounds {
    pub kindles: Option<String>,
    pub falls: Option<String>,
    pub rises: Option<String>,
    pub wakes: Option<String>,
    pub closes: Option<String>,
}

impl HellmouthSounds {
    /// The files it names.
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [
            &self.kindles,
            &self.falls,
            &self.rises,
            &self.wakes,
            &self.closes,
        ]
        .into_iter()
        .flatten()
    }
}

/// What is wrong with the masque, the abyss, the pyramid, the gateway, the heap of stone, the first slime, the moon,
/// the star or the burning shaft a piece awakens in, if its look gives it one.
fn masque_or_abyss_problems(
    piece: &PieceLook,
    materials: &BTreeMap<String, MaterialSpec>,
) -> Vec<String> {
    let mut out = Vec::new();
    let others = piece.sea.is_some()
        || piece.blizzard.is_some()
        || piece.icebound.is_some()
        || piece.umbra.is_some()
        || piece.mire.is_some();
    let scenes = [
        (piece.masque.is_some(), "a masque"),
        (piece.abyss.is_some(), "an abyss"),
        (piece.pyramid.is_some(), "a pyramid"),
        (piece.gateway.is_some(), "a gateway"),
        (piece.slumber.is_some(), "a slumber"),
        (piece.genesis.is_some(), "a genesis"),
        (piece.moonlit.is_some(), "a moon"),
        (piece.nova.is_some(), "a star"),
        (piece.hellmouth.is_some(), "a hellmouth"),
    ];
    for (i, (there, what)) in scenes.into_iter().enumerate() {
        let more = scenes[i + 1..].iter().any(|(there, _)| *there);
        if there && piece.rises.is_empty() {
            out.push(format!("{what}, but no action it rises by"));
        }
        if there && (others || more) {
            out.push(format!(
                "{what}, and another scene: it awakens in one of them"
            ));
        }
    }
    if let Some(look) = &piece.masque {
        out.extend(scene_problems(
            "masque",
            (&look.eyes, crate::masque::EYES),
            &[("cloth", look.cloth), ("sign", look.sign)],
            look.stage.as_ref(),
            look.sounds.files().cloned(),
            materials,
        ));
    }
    if let Some(look) = &piece.abyss {
        out.extend(scene_problems(
            "abyss",
            (&look.eyes, crate::abyss::EYES),
            &[("hot", look.hot), ("cold", look.cold), ("gaze", look.gaze)],
            look.wrack.as_ref(),
            look.sounds.files().cloned(),
            materials,
        ));
    }
    if let Some(look) = &piece.pyramid {
        out.extend(scene_problems(
            "pyramid",
            (look.eye.as_slice(), 1),
            &[("stone", look.stone), ("gaze", look.gaze)],
            None,
            look.sounds.files().cloned(),
            materials,
        ));
    }
    if let Some(look) = &piece.gateway {
        out.extend(scene_problems(
            "gateway",
            (&[], 0),
            &[("light", look.light), ("sky", look.sky)],
            None,
            look.sounds.files().cloned(),
            materials,
        ));
    }
    if let Some(look) = &piece.slumber {
        out.extend(scene_problems(
            "slumber",
            (&look.eyes, crate::slumber::EYES),
            &[("light", look.light), ("gaze", look.gaze)],
            None,
            look.sounds.files().cloned(),
            materials,
        ));
        let mouth = look.mouth.iter().flatten();
        if mouth.into_iter().any(|v| !v.is_finite() || v.abs() > 0.5) {
            out.push("slumber: its mouth is not on the model".to_string());
        }
    }
    if let Some(look) = &piece.genesis {
        out.extend(scene_problems(
            "genesis",
            (&[], 0),
            &[
                ("flesh", look.flesh),
                ("glow", look.glow),
                ("slime", look.slime),
            ],
            look.stones.as_ref(),
            look.sounds.files().cloned(),
            materials,
        ));
    }
    if let Some(look) = &piece.moonlit {
        out.extend(scene_problems(
            "moonlit",
            (&look.eyes, crate::moonlit::EYES),
            &[("pale", look.pale), ("gaze", look.gaze)],
            look.cats.as_ref(),
            look.sounds.files().cloned(),
            materials,
        ));
        let moon = look.moon.iter().flatten();
        if moon.into_iter().any(|v| !v.is_finite() || v.abs() > 0.5) {
            out.push("moonlit: the moon it bears is not on the model".to_string());
        }
        if look.round.is_some_and(|r| !(0.001..=0.1).contains(&r)) {
            out.push("moonlit: round is from 0.001 to 0.1".to_string());
        }
        if look.cats.as_ref().is_some_and(|cats| cats.then.is_none()) {
            out.push("moonlit: its cats have no second clip (then)".to_string());
        }
    }
    if let Some(look) = &piece.nova {
        out.extend(scene_problems(
            "nova",
            (&look.eyes, crate::nova::EYES),
            &[("hot", look.hot), ("cold", look.cold)],
            None,
            look.sounds.files().cloned(),
            materials,
        ));
        let heart = look.heart.iter().flatten();
        if heart.into_iter().any(|v| !v.is_finite() || v.abs() > 0.5) {
            out.push("nova: its heart is not on the model".to_string());
        }
    }
    if let Some(look) = &piece.hellmouth {
        out.extend(scene_problems(
            "hellmouth",
            (&[], 0),
            &[("light", look.light), ("deep", look.deep)],
            None,
            look.sounds.files().cloned(),
            materials,
        ));
        let torch = look.torch.iter().flatten();
        if torch.into_iter().any(|v| !v.is_finite() || v.abs() > 0.5) {
            out.push("hellmouth: its torch is not on the model".to_string());
        }
    }
    out
}

/// The piece of a position that stands on the piece a badge there is drawn as (whoever holds
/// the structure), and not among the position's others: which one is the game's to say, in
/// its view.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarriesLook {
    /// The name of the view's map (`ext.view.<kinds>`) that says, for a position, the kind of
    /// piece that stands on its structure. A position it does not name has none on it.
    pub kinds: String,
    /// Whose piece it is, by the color word.
    pub color: String,
}

/// Move tiles: tiles that show, as squares stamped on a grid, where a piece may go, one for
/// each card of the view's (a game played with move cards), in front of the seat that holds it
/// and one at the side; a click on one makes its choice (`move_tiles.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveTilesLook {
    /// The view's cards, by their name in it: `{ hands: { <seat>: [card] }, side: card }`, a
    /// card `{ id, name, moves: [[right, forward]], stamp }`: each move from where the piece
    /// stands, as its holder sees it, and the color word of the seat its stamp is.
    pub view: String,
    /// The choice a click on a tile makes: this, then the card's id.
    pub choice: String,
    /// What the tiles are made of, by a material of this file's; a pale wood without one.
    pub material: Option<String>,
    /// The ink the squares a piece may go to are stamped in, and the ink of the square it
    /// stands on; a red and a black ink without them.
    pub ink: Option<String>,
    pub piece_ink: Option<String>,
}

/// What both seats have still to place, shared (a draft's tiles): the view's map of each kind of
/// piece to how many are left (`ext.view.<counts>`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StockLook {
    pub counts: String,
}

/// Sounds of its own for playing a seat, each a file of the client's, in place of every game's
/// (`sounds.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundLook {
    /// A piece picked up.
    pub lift: Option<String>,
    /// A piece set down where it goes, or one placed.
    pub put: Option<String>,
    /// The move sent.
    pub play: Option<String>,
    /// The game over, the player having won, or lost.
    pub win: Option<String>,
    pub lose: Option<String>,
    /// A piece captured, set down in its captor's tray, or kept as a light round its captor's emblem
    /// (`[captives]`), where it is heard in place of `taken`.
    pub capture: Option<String>,
    /// A die thrown, landing (a battle's): several land together.
    pub roll: Option<String>,
    /// A piece starting up out of a portal (a piece's `rises`).
    pub rise: Option<String>,
    /// A piece taken off the board by a move shown, where no tray keeps it.
    pub taken: Option<String>,
    /// (format 70) A battle beginning (`[battle]`). One not given is silent.
    pub fight: Option<String>,
    /// (format 84) Dice thrown for something lying still, having done it or failed (`verdict.rs`). One not
    /// given is silent.
    pub passes: Option<String>,
    pub fails: Option<String>,
    /// (format 105) A piece that goes from one position to another: another seat's as it sets out
    /// (`travel.rs`), and the player's own as their move puts it there, on a board where pieces gather as a
    /// crowd (on any other their own is set down with `put`). One not given is silent.
    pub moves: Option<String>,
}

/// The stars round the head of a piece that another's power sent where it is (`[dazed]`, `daze.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DazedLook {
    /// Their paint, sRGB: blue without.
    pub paint: Option<[f32; 3]>,
    /// As they come: one for each piece.
    pub sound: Option<String>,
}

/// `[rite]`: a rite the view says a seat performed is shown over the map (`rite.rs`), in the seat's paint.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RiteLook {
    /// The light of its heart, of the stars round it and of the wave, sRGB: a cold white without.
    pub light: Option<[f32; 3]>,
    pub sounds: RiteSounds,
}

/// What is heard of it: as it gathers, and as its heart falls in and breaks.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RiteSounds {
    pub gathers: Option<String>,
    pub breaks: Option<String>,
}

impl RiteLook {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if (self.light.iter().flatten()).any(|c| !(0.0..=1.0).contains(c)) {
            out.push("rite: light is three numbers from 0 to 1".into());
        }
        let sounds = [&self.sounds.gathers, &self.sounds.breaks];
        for file in sounds.into_iter().flatten().filter(|f| !assets::exists(f)) {
            out.push(format!("rite: no sound {file}"));
        }
        out
    }
}

/// `[scourge]`: an area the view says a seat scourged is burnt by a beam out of a tear in the air (`scourge.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScourgeLook {
    /// The light of the beam and of all that it burns, sRGB: the seat's paint without.
    pub light: Option<[f32; 3]>,
    pub sounds: ScourgeSounds,
}

/// What is heard of it: as the air is torn open, as the beam comes down, and as it is cut off and the tear shuts.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScourgeSounds {
    pub tears: Option<String>,
    pub burns: Option<String>,
    pub shuts: Option<String>,
}

impl ScourgeLook {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if (self.light.iter().flatten()).any(|c| !(0.0..=1.0).contains(c)) {
            out.push("scourge: light is three numbers from 0 to 1".into());
        }
        let s = &self.sounds;
        let sounds = [&s.tears, &s.burns, &s.shuts].into_iter().flatten();
        for file in sounds.filter(|f| !assets::exists(f)) {
            out.push(format!("scourge: no sound {file}"));
        }
        out
    }
}

impl DazedLook {
    fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if (self.paint.iter().flatten()).any(|c| !(0.0..=1.0).contains(c)) {
            out.push("dazed: paint is three numbers from 0 to 1".into());
        }
        for file in self.sound.iter().filter(|f| !assets::exists(f)) {
            out.push(format!("dazed: no sound {file}"));
        }
        out
    }
}

/// The bowls the seats keep their stones in (`bowls.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BowlLook {
    /// The bowl, and the heap of stones in it: glTF files, the first mesh of each.
    pub model: String,
    pub stones: String,
    /// What the bowl is made of. The stones are their seat's.
    pub material: String,
    /// How big the bowl is against its model (1 when not said): smaller where a seat has a
    /// bowl for each of several colors.
    pub size: Option<f32>,
}

/// A seat's pieces left to place: how they lie beside the board, and, when the view counts
/// them (a game whose rules are written in Go), the counter that says how many and the choice
/// (an action's id) that places one, both or neither; or that they are not laid on the table
/// at all (`off_table`), where the game's own choices bring them on (its action panel's).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyLook {
    pub counter: Option<String>,
    pub take: Option<String>,
    #[serde(default)]
    pub lie: Lie,
    #[serde(default)]
    pub off_table: bool,
}

impl SupplyLook {
    /// The view's counter and the choice that takes one, when the view counts the pieces.
    pub fn counted(&self) -> Option<(&str, &str)> {
        Some((self.counter.as_deref()?, self.take.as_deref()?))
    }
}

/// How a flat piece lies in a seat's supply (`supply::Stance`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lie {
    /// On its edge, its faces along the line: a low wall, taking little room.
    #[default]
    Edge,
    /// Face up, as it lies on the board, so what is on its face is seen.
    Flat,
}

/// The walls the view says stand between positions, drawn as fences: the model and material of
/// one, the bowl both seats take them from (its model, the heap in it, what the bowl is made of,
/// its size against its model) and the side of a square each action that builds one puts it on,
/// as the step to the neighbour beyond (layout units, y towards the near side).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FenceLook {
    pub model: String,
    pub material: String,
    pub bowl: String,
    pub heap: String,
    pub bowl_material: String,
    pub size: Option<f32>,
    #[serde(default)]
    pub sides: BTreeMap<String, [f32; 2]>,
}

/// A bag the pieces are drawn from, standing beside the board: its model, whose first part is
/// the cloth and second the drawstring, what each is made of (materials of this file's), and
/// the most pieces of a kind a seat holds at once out of it, the room each pile of its supply
/// has ([`BagLook::HOLD`] when not said).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagLook {
    #[serde(default = "BagLook::model")]
    pub model: String,
    pub material: String,
    pub cord: String,
    pub hold: Option<u32>,
    /// A tray the bag stands on, smaller than the board (`bag_tray.rs`).
    pub tray: Option<BagTrayLook>,
}

/// A tray the bag stands in the middle of, beside the board where the bag would stand alone
/// (`bag_tray.rs`): a model of the look's own (sockets cut in it, and whatever else is carved
/// there), what each of its parts is made of, in their order (materials of this file's), how
/// large the bag is on it against its own size, and a socket for each kind of piece the bag
/// holds. Where each is, is said in the model's own metres: `x` across, `z` towards the first
/// seat.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BagTrayLook {
    pub model: String,
    pub parts: Vec<String>,
    #[serde(default = "BagTrayLook::bag_size")]
    pub bag_size: f32,
    /// How high a socket's floor is over the tray's foot, which a piece in it lies on.
    pub floor: f32,
    /// How tall the figures of a count are, and what they are cut in (the engraving's dark,
    /// where not said).
    #[serde(default = "BagTrayLook::figures")]
    pub figures: f32,
    pub cut: Option<[f32; 3]>,
    pub sockets: Vec<SocketLook>,
}

/// A socket of a tray: the kind of piece lying in it, where its middle is, and where the
/// middle of the count of that kind the bag holds is engraved.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocketLook {
    pub piece: String,
    pub at: [f32; 2],
    pub count: [f32; 2],
}

impl BagTrayLook {
    fn bag_size() -> f32 {
        0.5
    }

    fn figures() -> f32 {
        0.012
    }

    fn problems(&self, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
        let mut out = vec![];
        if !assets::exists(&self.model) {
            out.push(format!("bag.tray: no model {}", self.model));
        }
        if self.parts.is_empty() {
            out.push("bag.tray: no parts".into());
        }
        for name in &self.parts {
            if !materials.contains_key(name) {
                out.push(format!("bag.tray: no material {name}"));
            }
        }
        if !(0.2..=1.0).contains(&self.bag_size) {
            out.push("bag.tray: a bag_size from 0.2 to 1".into());
        }
        if !(0.003..=0.05).contains(&self.figures) {
            out.push("bag.tray: figures from 0.003 to 0.05 tall".into());
        }
        if self.sockets.is_empty() {
            out.push("bag.tray: no sockets".into());
        }
        out
    }
}

impl BagLook {
    /// The client's own bag.
    pub const MODEL: &'static str = "models/bag.glb";
    pub const HOLD: u32 = 4;

    fn model() -> String {
        Self::MODEL.into()
    }

    /// The room each pile has.
    pub fn hold(&self) -> u32 {
        self.hold.unwrap_or(Self::HOLD)
    }
}

/// The trays in front of the seats, for a game that counts what each captures (`trays.rs`):
/// every such game has them; this says how they look.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrayLook {
    /// What a tray is made of: a material of this file's. The board's wood when not said.
    pub material: Option<String>,
    /// How big its pieces, and so its squares, are against the board's (`trays::SIZE` when not
    /// said).
    pub size: Option<f32>,
}

/// A seat's score as the view counts it, kept with pieces of its own that left the board: a
/// dot on the board's margin at the seat's right hand for each point its win wants (the
/// counter's `max`), and on each dot one of those pieces, as the count rises.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreLook {
    /// The view's counter of each seat that is its score.
    pub counter: String,
    /// The kind of piece, by its id in `pieces`, that goes on a dot: one of the seat's own
    /// that leaves the board as its score rises.
    pub piece: String,
}

/// How a game shows on its card in the list of games to start.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardLook {
    /// The card's picture, by game id: a file of the client's (`card_pictures.rs`).
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
    /// What the picture frames as it is drawn (`board::lay_picture`).
    #[serde(default)]
    pub frame: CardFrame,
}

/// What a game's card picture frames: the whole board, or only the pieces of its sample.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardFrame {
    #[default]
    Board,
    Pieces,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardLook {
    /// Where the pieces go: in the spaces, or on the points where the lines cross.
    #[serde(default)]
    pub on: PlayOn,
    /// Positions marked on the board with a dot, by game id (a file may be for several games,
    /// each its own size).
    #[serde(default)]
    pub marks: BTreeMap<String, Vec<Mark>>,
    /// The cells in two materials by turns, as a chessboard's: the first for the corner nearest
    /// the player on the left and every other cell from there, the second for the rest.
    pub squares: Option<[String; 2]>,
    /// A border inlaid round the cells, as a chessboard's, in this material.
    pub border: Option<String>,
    /// The cells of a region the board names (Fist's keep), each in a material of its own, by
    /// the region's name: over the squares' materials, or the board's wood.
    #[serde(default)]
    pub regions: BTreeMap<String, String>,
    /// How far the wood reaches beyond the outermost spaces or points, in the spacing of the
    /// positions, when it is wider than the usual (room for a score kept on it, or for the
    /// seats' emblems): from 0.5 to [`MARGIN_MOST`].
    pub margin: Option<f32>,
    /// How round the slab's top edges are, in metres: its outer edge, and the lip of the
    /// hollow a sunk picture lies in. A few millimetres without; from that to [`ROUND_MOST`].
    pub round: Option<f32>,
    /// What the board itself is made of, its top, its rim and its sides: a material of this
    /// file's, mapped in metres as a wood is (give it `metres` if it has textures), in place
    /// of the board's wood, which the player's choice of wood then does not change. A slab of
    /// stone.
    pub material: Option<String>,
    /// How a piece goes from one of the game's boards to another, for a game on several (the
    /// API's `boards`): put down there as any piece moved is, or by portal (`portal.rs`).
    #[serde(default)]
    pub passage: Passage,
    /// The picture the board is, and its areas, for a board played on areas (`on = "areas"`).
    pub areas: Option<AreasLook>,
    /// (format 89) The same areas laid otherwise, which a player may have in place of those
    /// (`other_layout.rs`).
    pub other: Option<OtherAreas>,
    /// Whether it is the other that is laid: the player's choice, no key of the file's. Read through
    /// [`BoardLook::areas`].
    #[serde(skip)]
    pub other_laid: bool,
    /// How several pieces at one position are drawn: one on another, or side by side.
    #[serde(default)]
    pub gather: Gather,
    /// How small the pieces of a crowd may be drawn to fit their position's room, against
    /// their full size ([`crate::crowd::LEASTS`]; `crowd::LEAST` without). Only with
    /// `gather = "crowd"`. Read through [`BoardLook::crowd`].
    pub crowd_least: Option<f32>,
    /// Which seat sits in front of the board, on the player's side: the first (the default),
    /// or the one this client plays (`seating.rs`).
    #[serde(default)]
    pub front: Front,
}

/// The widest margin a look may give its board, in the spacing of its positions
/// (`BoardLook::margin`).
pub const MARGIN_MOST: f32 = 6.0;

/// The roundest a look may make its board's top edges, in metres (`BoardLook::round`): no
/// more than half the slab's height.
pub const ROUND_MOST: f32 = 0.015;

/// How several pieces at one position are drawn (`BoardLook::gather`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gather {
    /// One on another, bottom first, as the server lists them: a stack that is built.
    #[default]
    Stack,
    /// Side by side round the position's middle, in the room it has (`crowd.rs`): a position
    /// that holds what stands in it. Those of one kind and one color are one model, with how
    /// many they are floating over it.
    Crowd,
}

/// A board that is a picture, with an area of any outline for each position (a map), for a
/// game whose look says `[board] on = "areas"`: the picture lies on a slab of the board's wood,
/// a click anywhere inside an area's outline is a click on its position, and its pieces stand
/// where the area says. The server says which positions there are and how they touch; where
/// each is on a picture is this client's (Bingle's ADR 0124).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreasLook {
    /// The picture: a material of this file's, with an `albedo`, drawn once across the whole
    /// of `canvas`.
    pub picture: String,
    /// How wide and how deep the picture lies on the table, in metres ([`AREA_SIZES`]). It may
    /// be wider than a board of cells is ever made.
    pub size: [f32; 2],
    /// The picture's width and height in the units the areas are measured in (its pixels,
    /// say), of the same shape as `size`: x to the right, y towards the first seat, from the
    /// picture's far left corner.
    pub canvas: [f32; 2],
    /// Each position's area, by the position's id. An area for a position the game does not
    /// have is not drawn; a position with no area is a round space beyond the picture.
    #[serde(default)]
    pub at: BTreeMap<String, AreaLook>,
    /// How far below the board's top the picture lies, in metres ([`SUNK_MOST`] at the most):
    /// in a hollow of its size cut into the slab, its walls of the board's material, and the
    /// pieces on it as much lower. A position with no area stays on the top beside it.
    #[serde(default)]
    pub sunk: f32,
    /// How wide the line the picture draws between two areas is, in the canvas's units (its
    /// ink along their outlines, as it lies across them): a mark round an area of the last move
    /// is drawn as wide, over that line (`last_move.rs`), where without it the mark has a width
    /// of its own. Above nothing, and at most [`LINE_MOST`] metres as the picture lies.
    pub line: Option<f32>,
    /// Pictures over the picture, each a material of this file's drawn across the whole of
    /// `canvas` (see-through where its picture is: `opacity`), in order, the last on top. The
    /// escape menu's *Game Options* shows or hides each `label`'s together, for the run
    /// (format 53).
    #[serde(default)]
    pub layers: Vec<AreaLayer>,
    /// (format 80) The pieces that stand on it are a layer the player may hide as well, to see
    /// what they cover; what the view's badges put there (a building, a token) stays.
    pub pieces: Option<PiecesLayer>,
    /// Areas that ice over (`ice.rs`, format 54): frost along the inside of the edges of those
    /// where the ice may come, and the whole of one the view marks iced over.
    pub ice: Option<AreaIce>,
    /// Areas that burn away (`pit.rs`, format 75): each the view marks so is a pit eaten through
    /// the board, seen into, its edge charred.
    pub pit: Option<AreaPit>,
    /// (format 107) Areas hung with spiders' webs (`webs.rs`): each the view marks so, over a part of it.
    pub webs: Option<AreaWebs>,
    /// Areas that stand higher than the picture lies (`relief.rs`, format 86): each a block cut out
    /// of it, and what stands there on that; its ice or its pit in the block's top (format 87).
    pub relief: Option<AreaRelief>,
    /// (format 88) What is seen between the areas in place of the picture, a material of this file's,
    /// where every one of them stands higher than the picture: outer space, say (`space.rs`), that they
    /// are adrift in.
    pub under: Option<String>,
    /// (format 88) Areas that touch though they lie apart, joined by wormholes (`wormholes.rs`).
    pub links: Option<AreaLinks>,
    /// (format 91) What stands on the map and is no piece, by a name of the look's own: a building
    /// (`landmarks.rs`).
    #[serde(default)]
    pub landmarks: BTreeMap<String, LandmarkLook>,
    /// (format 95) An area that is a globe hanging over the board for a player who asks for it, in place of
    /// a flat one (`globe.rs`).
    #[serde(default)]
    pub globe: Option<GlobeLook>,
    /// That area as it lies flat, while it is a globe (`AreasLook::hang`); no key of the file's.
    #[serde(skip)]
    pub flat: Option<AreaLook>,
}

/// An area as a globe that hangs over the board, which the player turns (`AreasLook::globe`, `globe.rs`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobeLook {
    /// The area it is.
    pub at: String,
    /// What *Game Options* calls it, which `config.toml` keeps while it is asked for.
    pub label: String,
    /// Its model, round its own middle, and a material of this file's.
    pub model: String,
    pub material: String,
    /// How far from its middle its pieces stand, in metres ([`GLOBES`]): the ball its model is, but for what
    /// stands out of it.
    pub radius: f32,
    /// The place of the picture it hangs over, in the canvas's units, and how high over the board's top its
    /// middle is, in metres ([`GLOBE_CLEAR`], [`GLOBE_HIGH`]).
    pub over: [f32; 2],
    pub high: f32,
}

/// The sizes a globe may have, in metres; how much there is at the least between its ground and the board's top, for
/// what stands on either; and how high its middle may hang at the most, within reach of whoever sits at it.
pub const GLOBES: std::ops::RangeInclusive<f32> = 0.02..=0.15;
pub const GLOBE_CLEAR: f32 = 0.08;
pub const GLOBE_HIGH: f32 = 1.0;
/// How high over the board's top the area of a globe is laid flat, in metres, however high the ball hangs: so far
/// over all that stands on the board that nothing is taken to be on both (`globe::Hung::holds`).
pub const GLOBE_LAID: f32 = 0.52;
/// How many corners the round area under a globe's top has, and how much of its radius its pieces have for
/// room: more than an area as wide, since they stand all over it.
const GLOBE_CORNERS: usize = 48;
const GLOBE_ROOM: f32 = 1.6;

/// Something that stands on a picture board and is no piece (`AreasLook::landmarks`): never picked, and
/// nothing the game knows of.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandmarkLook {
    /// The area it stands in, by its position's id: as high as that is, and not there in a game without it.
    pub area: String,
    /// Where in it, in the canvas's units.
    pub at: [f32; 2],
    /// A glTF file; its first mesh is the landmark, its foot at the origin.
    pub model: String,
    /// What each part of the model is made of, by the part's name: materials of this file's.
    pub parts: BTreeMap<String, String>,
    /// How large it is drawn against its model ([`SIZES`]), and how far it is turned, in degrees, to the
    /// left as seen from above.
    pub size: Option<f32>,
    #[serde(default)]
    pub turn: f32,
    /// A line round it, as a piece's (`PieceLook::outline`): round every part but one that is light.
    pub outline: Option<crate::outline::OutlineLook>,
    pub light: Option<LandmarkLight>,
}

/// The light a landmark throws on what is near.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandmarkLight {
    /// Its color, sRGB, and how bright it is at its brightest.
    pub color: [f32; 3],
    pub lumens: f32,
    /// How high over the landmark's foot it hangs, on its model, and how far it reaches, in metres.
    pub high: f32,
    pub reach: f32,
}

/// The brightest a landmark's light may be, in lumens, and the farthest it may reach, in metres: it lights
/// what is near it, not the room.
pub const LANDMARK_LUMENS: f32 = 500.0;
pub const LANDMARK_REACH: f32 = 0.5;

impl AreasLook {
    /// The globe one of its areas is now, if the player asked for it.
    pub fn hung(&self) -> Option<&GlobeLook> {
        self.globe.as_ref().filter(|_| self.flat.is_some())
    }

    /// Hangs its globe over the board, or lays that area flat again. Hung, the area is a round place high over
    /// the board, wherever the ball is: where its pieces stand is said there, as anywhere, and `globe.rs` draws
    /// them round the ball.
    pub fn hang(&mut self, on: bool) {
        let Some(globe) = self.globe.as_ref().filter(|_| on != self.flat.is_some()) else {
            return;
        };
        if let Some(flat) = self.flat.take() {
            self.at.insert(globe.at.clone(), flat);
            return;
        }
        let units = globe.radius * self.canvas[0] / self.size[0];
        let [x, y] = globe.over;
        let corner = |i: usize| {
            let (up, along) = (std::f32::consts::TAU * i as f32 / GLOBE_CORNERS as f32).sin_cos();
            [x + units * along, y + units * up]
        };
        let round = AreaLook {
            outline: vec![(0..GLOBE_CORNERS).map(corner).collect()],
            stand: globe.over,
            room: Some(units * GLOBE_ROOM),
            plate: None,
            pictured: false,
        };
        if let Some(area) = self.at.get_mut(&globe.at) {
            self.flat = Some(std::mem::replace(area, round));
        }
    }

    /// How much higher than the picture an area stands, in metres: nothing for one that lies in it.
    pub fn height(&self, id: &str) -> f32 {
        if self.hung().is_some_and(|g| g.at == id) {
            return self.sunk + GLOBE_LAID;
        }
        self.relief
            .as_ref()
            .and_then(|r| r.heights.get(id))
            .copied()
            .unwrap_or(0.0)
    }

    /// What the player may show and hide: each label once, the layers' in their order and then
    /// the pieces', with the first icon any of its layers has.
    pub fn hideable(&self) -> Vec<(String, Option<String>)> {
        let layers = self.layers.iter().map(|l| (&l.label, &l.icon));
        let pieces = self.pieces.iter().map(|p| (&p.label, &p.icon));
        let mut out: Vec<(String, Option<String>)> = Vec::new();
        for (label, icon) in layers.chain(pieces) {
            match out.iter_mut().find(|(l, _)| l == label) {
                Some((_, had)) => *had = had.take().or_else(|| icon.clone()),
                None => out.push((label.clone(), icon.clone())),
            }
        }
        out
    }
}

/// Which of a picture board's areas stand higher than the picture, and what of (`AreasLook::relief`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaRelief {
    /// How much higher each stands, in metres (at most [`RELIEF_MOST`]); one it does not name lies in
    /// the picture, the lowest there is.
    pub heights: BTreeMap<String, f32>,
    /// What their sides are made of: a material of this file's, its texture coordinates in metres.
    pub sides: String,
    /// Another for the sides of some, by the area.
    #[serde(default)]
    pub others: BTreeMap<String, String>,
}

/// Areas of a picture board that touch though they lie apart, as at two edges of a map that goes round
/// (`AreasLook::links`): between each two a wormhole, a throat of light with a mouth on each.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaLinks {
    /// How wide a mouth is and how wide the throat between, their radius in the canvas's units: the
    /// mouth's within [`MOUTHS`] metres as the picture lies, the throat narrower.
    pub mouth: f32,
    pub neck: f32,
    /// (format 89) How high a throat rises at the most, in metres ([`HIGHEST_LINKS`]): one between two
    /// areas far apart, over all that stands between. Without, only over the pieces that stand by it.
    pub highest: Option<f32>,
    /// The colors of the light that streams through, one each way, sRGB.
    pub colors: [[f32; 3]; 2],
    pub between: Vec<AreaLink>,
}

/// One of them: the two areas, and where in each its mouth lies, in the canvas's units.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaLink {
    pub areas: [String; 2],
    pub at: [[f32; 2]; 2],
}

/// The areas of a picture board laid otherwise (`BoardLook::other`): what *Game Options* calls it, and all
/// that `[board.areas]` says of the first, for a picture of its own. A material may be in both.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherAreas {
    pub label: String,
    pub areas: AreasLook,
}

/// How wide a wormhole's mouth may be, its radius in metres (`AreaLinks::mouth`): enough to be seen for
/// what it is, and not so much that it hides the area.
pub const MOUTHS: std::ops::RangeInclusive<f32> = 0.002..=0.02;

/// How high a look may have its wormholes rise, in metres (`AreaLinks::highest`).
pub const HIGHEST_LINKS: std::ops::RangeInclusive<f32> = 0.02..=0.3;

/// The highest an area may stand over the picture, in metres.
pub const RELIEF_MOST: f32 = 0.025;

/// The pieces on a picture board as a layer the player may hide (`AreasLook::pieces`): what it
/// is called and the picture on its button, as an [`AreaLayer`]'s. One of a picture layer's
/// label is hidden with it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PiecesLayer {
    pub label: String,
    pub icon: Option<String>,
}

/// Where a picture board's areas ice over (`AreasLook::ice`). Which areas are iced over is the
/// server's (a badge of the view's); how ice looks is this client's (Bingle's ADR 0124).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaIce {
    /// The view's badge of an area iced over: the whole of it is ice while the view marks it,
    /// creeping in from its edges as it comes.
    pub badge: String,
    /// The areas the ice may still come to, by position: frost along the inside of their edges
    /// until it does, the rest of them clear.
    #[serde(default)]
    pub areas: Vec<String>,
    /// How far in from an area's outline its frost reaches, in the canvas's units: [`RIM`]
    /// metres as the picture lies where it does not say, and at most [`RIM_MOST`].
    pub rim: Option<f32>,
    /// What is heard as a move ices an area over (format 62); silent without.
    pub sound: Option<String>,
}

impl AreaIce {
    /// How far in the frost reaches, in metres on the table, for a picture `scale` metres to a
    /// unit of its canvas: what the look says, else [`RIM`].
    pub fn rim_metres(&self, scale: f32) -> f32 {
        self.rim.map_or(RIM, |r| r * scale)
    }
}

/// Where a picture board's areas burn away (`AreasLook::pit`). Which have is the server's (a
/// badge of the view's); how that looks is this client's (Bingle's ADR 0124).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaPit {
    /// The view's badge of an area burnt away: a pit opens from its middle to its rim as it
    /// comes, and is there while the view marks it.
    pub badge: String,
    /// How deep the pit is to where its walls end, in the canvas's units: [`PIT`] metres as the
    /// picture lies where it does not say, and within [`PITS`].
    pub deep: Option<f32>,
    /// What is heard as a move burns an area away; silent without.
    pub sound: Option<String>,
    /// (format 111) An area burnt away while it is played is struck from above first (`strike.rs`): a
    /// short, thick beam of molten rock comes down on it and bursts, and the pit opens from there.
    /// Without it a pit only opens. Not for a player whose pieces are still.
    pub strike: Option<AreaStrike>,
}

/// What an area that burns away is struck with (`AreaPit::strike`): what is heard of it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AreaStrike {
    pub sounds: StrikeSounds,
}

/// What is heard as an area is struck: as the ground glows and the heat gathers over it, and as the beam
/// comes down, a fifth of a second before it bursts (`strike::FALLS`); silent without.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StrikeSounds {
    pub gathers: Option<String>,
    pub falls: Option<String>,
}

impl StrikeSounds {
    pub fn files(&self) -> impl Iterator<Item = &String> {
        [&self.gathers, &self.falls].into_iter().flatten()
    }

    fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        [&mut self.gathers, &mut self.falls].into_iter().flatten()
    }
}

impl AreaPit {
    /// How deep the pit is, in metres on the table, for a picture `scale` metres to a unit of
    /// its canvas: what the look says, else [`PIT`].
    pub fn deep_metres(&self, scale: f32) -> f32 {
        self.deep.map_or(PIT, |d| d * scale)
    }
}

/// Where a picture board's areas are hung with spiders' webs (`AreasLook::webs`). Which are is the server's
/// (a badge of the view's); how those look is this client's (Bingle's ADR 0124).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaWebs {
    /// The view's badge of an area with webs in it: they are spun over a part of it as it comes, and hang
    /// there while the view marks it.
    pub badge: String,
}

/// How deep a pit is where the look does not say, and how deep it may be, in metres on the
/// table (`AreaPit::deep`): enough to see into, and not so much that its walls hide the rest
/// from wherever a player sits.
pub const PIT: f32 = 0.055;
pub const PITS: std::ops::RangeInclusive<f32> = 0.01..=0.2;

/// How far in from an area's outline its frost reaches where the look does not say, and the
/// most it may, in metres on the table (`AreaIce::rim`): a rim, not the area.
pub const RIM: f32 = 0.008;
pub const RIM_MOST: f32 = 0.03;

/// A picture over a picture board's (`AreasLook::layers`): what it lays over the map (the
/// areas' names, say), which the player may hide.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaLayer {
    /// A material of the file's, with an `albedo`.
    pub material: String,
    /// (format 64) Where on the map each part of the picture lies, where the picture is a sheet of
    /// parts and not the whole map: names and marks drawn finer than the map could be, a sheet
    /// of them alone. `sheet` is how large that is, in the units of each patch's `from`.
    #[serde(default)]
    pub patches: Vec<LayerPatch>,
    pub sheet: Option<[f32; 2]>,
    /// What *Game Options* calls it: the layers of one label are shown and hidden together.
    pub label: String,
    /// (format 107) It lies between the areas, on what is seen there (`AreasLook::under`), which covers every
    /// other layer, and on none of the areas.
    #[serde(default)]
    pub between: bool,
    /// The picture on the button that shows and hides the layers of its label (`quick_row.rs`):
    /// the first of them that has one says. Without, the label's first letters.
    pub icon: Option<String>,
}

/// A part of a layer's sheet and where it lies (`AreaLayer::patches`): each a box's left, top,
/// width and height, `from` on the sheet, in its pixels, and `to` on the map, in the canvas's
/// units.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerPatch {
    pub from: [f32; 4],
    pub to: [f32; 4],
}

impl LayerPatch {
    /// Whether it is a part of a sheet this large, laid somewhere.
    fn sound(&self, [wide, high]: [f32; 2]) -> bool {
        let [x, y, w, h] = self.from;
        let sized = [w, h, self.to[2], self.to[3]].iter().all(|v| *v > 0.0);
        let on = x >= 0.0 && y >= 0.0 && x + w <= wide && y + h <= high;
        sized && on && self.to.iter().all(|v| v.is_finite())
    }
}

/// The least and the most a picture board may measure either way on the table, in metres.
pub const AREA_SIZES: std::ops::RangeInclusive<f32> = 0.05..=1.5;

/// The widest a picture's line between two areas may be said to be, in metres on the table
/// (`AreasLook::line`): beyond it, it is a band of the picture's own, not its ink.
pub const LINE_MOST: f32 = 0.01;

/// The deepest a picture may lie below the board's top, in metres: a floor of the slab is left
/// under it (`board::BOARD_HEIGHT`).
pub const SUNK_MOST: f32 = 0.026;
const _: () = assert!(SUNK_MOST < crate::board::BOARD_HEIGHT);

/// One position's area on a picture board, in the picture's units (`AreasLook::canvas`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaLook {
    /// Its outline: one polygon or several (a sea the picture's edge cuts in two), each a list
    /// of corners (`areas::MOST_CORNERS` at the most), either way round, hollows and all, that
    /// does not cross itself.
    pub outline: Vec<Vec<[f32; 2]>>,
    /// Where its pieces stand: a point inside it.
    pub stand: [f32; 2],
    /// How far it is from there to the area's nearest side: the radius of the room its pieces
    /// have round where they stand.
    pub room: Option<f32>,
    /// A material of this file's the area is drawn in, as a thin plate lying on the board:
    /// for an area the picture does not show. Without it only the picture is seen there.
    pub plate: Option<String>,
    /// (format 60) Whether the plate's material is a picture of the area, laid once over the
    /// whole of its outline (its box, the far side at the picture's top), and not a stuff laid
    /// by the metre.
    #[serde(default)]
    pub pictured: bool,
}

impl BoardLook {
    /// The picture and areas the board is, when it is played on areas and says what they are
    /// and how large: without a size and a canvas to lay them by (a problem of the look), the
    /// board is drawn as any other.
    pub fn areas(&self) -> Option<&AreasLook> {
        let other = self.other.as_ref().filter(|_| self.other_laid);
        other
            .map(|o| &o.areas)
            .or(self.areas.as_ref())
            .filter(|areas| self.on == PlayOn::Areas && areas.measured())
    }
}

impl BoardLook {
    /// How small the pieces of a crowd may be drawn, if the pieces at one position stand side
    /// by side (`gather = "crowd"`): what the look says, kept within what one may say, or
    /// `crowd::LEAST`. None where they are a stack.
    pub fn crowd(&self) -> Option<f32> {
        let least = match self.crowd_least {
            Some(least) if least.is_finite() => {
                least.clamp(*crate::crowd::LEASTS.start(), *crate::crowd::LEASTS.end())
            }
            _ => crate::crowd::LEAST,
        };
        (self.gather == Gather::Crowd).then_some(least)
    }
}

impl AreasLook {
    /// Whether its size and its canvas are lengths: numbers above nothing.
    pub fn measured(&self) -> bool {
        self.size
            .iter()
            .chain(&self.canvas)
            .all(|v| v.is_finite() && *v > 0.0)
    }

    /// How wide the picture's line between two areas is on the table, in metres, where the look
    /// says so and it is a width one may say (otherwise a problem of the look, and as unsaid).
    pub fn line_width(&self) -> Option<f32> {
        let metres = self.line? * self.size[0] / self.canvas[0];
        (metres > 0.0 && metres <= LINE_MOST).then_some(metres)
    }

    /// Where a position's pieces stand on the picture, if it has an area that says where: one
    /// that says nowhere (no number, a problem of the look) is as none.
    pub fn stand_of(&self, id: &str) -> Option<[f32; 2]> {
        let stand = self.at.get(id)?.stand;
        stand.iter().all(|v| v.is_finite()).then_some(stand)
    }
}

/// Which seat sits in front of the board, on the player's side, the others round the table
/// from it in the order of play (`BoardLook::front`, `seating.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Front {
    /// The first seat, whoever plays: a board whose own orientation is a seat's (a
    /// chessboard's first rank is the first seat's).
    #[default]
    First,
    /// The seat this client plays (of several, the first; a spectator's, the first seat): a
    /// board that is nobody's side's (a map that stays the right way up), the seats' places
    /// turning round it so each player sits in front.
    Viewer,
}

/// How a piece passes from one of a game's boards to another (`BoardLook::passage`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Passage {
    /// Put down where it goes, as any piece moved is.
    #[default]
    Put,
    /// It sinks into a portal on the position of its own board it moved to, and rises out of
    /// another on the same position of the board it goes to.
    Portal,
}

impl BoardLook {
    /// The positions marked on this game's board.
    pub fn marks(&self, game: &str) -> &[Mark] {
        said_of(game, |id| self.marks.get(id)).map_or(&[], Vec::as_slice)
    }
}

/// A position marked on the board with a dot: in the groove's material, as the lines are cut,
/// unless it has a material of its own, and with a thin ring round it if it says, of another.
/// Written as the position's id alone, or as a table, `{ at, material, ring }`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "MarkForm")]
pub struct Mark {
    pub at: String,
    pub material: Option<String>,
    pub ring: Option<String>,
}

/// A mark as a file writes it.
#[derive(Deserialize)]
#[serde(untagged)]
enum MarkForm {
    At(String),
    Own(OwnMark),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnMark {
    at: String,
    material: Option<String>,
    ring: Option<String>,
}

impl From<MarkForm> for Mark {
    fn from(form: MarkForm) -> Self {
        match form {
            MarkForm::At(at) => Mark {
                at,
                material: None,
                ring: None,
            },
            MarkForm::Own(m) => Mark {
                at: m.at,
                material: m.material,
                ring: m.ring,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayOn {
    #[default]
    Cells,
    Points,
    /// On the table itself: no board is drawn, and a position is seen only when it is lit.
    Table,
    /// On the areas of a picture (`BoardLook::areas`): a map.
    Areas,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceLook {
    /// A glTF file; its first mesh is the piece. The client stands it by its foot, and what is
    /// on it in a stack by its height (`assets::model_span`), or by `rests_at`.
    pub model: String,
    /// How high above its foot what stands on it is put, in metres at its model's size, where
    /// that is below its top: a cup with a hollow in its top that a ball rests in. Its height
    /// without; never more than that (`Appearance::problems`). Said of the model as made: a
    /// piece drawn larger (`size`) has it as much higher, so the look stays right.
    pub rests_at: Option<f32>,
    /// How large it is drawn, against its model: a number in [`SIZES`]; as its model is
    /// without. Read through [`PieceLook::scale`], never by itself.
    pub size: Option<f32>,
    /// How it is set down.
    #[serde(default)]
    pub stands: Stands,
    /// What it is made of, whoever it belongs to; its seat's material without.
    pub material: Option<String>,
    /// For a piece of two sides (a disc light on one side and dark on the other, `sides.rs`):
    /// the material of each of its model's two parts, by the part's name. Not with `material`.
    #[serde(default)]
    pub sides: BTreeMap<String, String>,
    /// Which part's side is up on each seat's pieces, by the seat's color word; the model's
    /// first part's for a seat not named.
    #[serde(default)]
    pub up: BTreeMap<String, String>,
    /// Parts of its model after the first drawn in a material of their own, by the part's name:
    /// the same on every seat's piece (a picture inlaid in a tile), the first part being its
    /// seat's material. Not with `sides`. A part not named here is of its seat's material for
    /// that part (`SeatLook::parts`), or else of the piece's own.
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
    /// The kind of piece, by its id in `pieces`, that a move of this one leaves where it
    /// started, in the mover's color (a disc dropped in a ring before the ring moves). The
    /// server says only where the move goes; this shows the rest while it is built.
    pub leaves: Option<String>,
    /// A stack of this piece, all of one color, is drawn as one die turned to show how many
    /// it is (`props::DIE`, which its model must be): a game whose stacks are counted, not
    /// built. A stack taller than a die has sides, or of mixed pieces, is drawn as a pile.
    #[serde(default)]
    pub die: bool,
    /// For a piece whose model has a skeleton (`rig.rs`): which of its model's animations plays
    /// at which moment, by the animation's name in the file. The client's own moments are
    /// `stands` (goes round while it stands), `arrives` (once, when it is put on the board),
    /// `moves` (once, when it moves), `taken` (once, as it is carried off, or taken off the
    /// table, before it goes), `rises` (once, as it rises out of a portal: `rises` below),
    /// `calls` (once, when a piece of its color rises out of a portal where it stands),
    /// `fights` (once, where a battle's dice are thrown, `[battle]`), `dives`, `breaches` and
    /// `surfaces` (once each, as it goes into the ground and bursts out of it: `breach` below), and
    /// `springs` (once, as it springs up out of it: `spring` below), `sinks` and `surges` (once each, as it
    /// goes under and comes up again: `depths` below); any other is an action of
    /// the game, by its id, played once when a move does it (a "devour").
    #[serde(default)]
    pub clips: BTreeMap<String, String>,
    /// (format 105) What is heard as one of its `clips` is played once for a move shown, by the clip's moment:
    /// an action of the game's, `arrives` or `moves`. Once, however many pieces play it.
    #[serde(default)]
    pub sounds: BTreeMap<String, String>,
    /// The actions, by id, that put this piece on the board by a portal (`board::Rising`): a
    /// portal opens where it arrives and it rises out of it, in place of being set down.
    /// One whose move names no position (an answer to a question) raises the piece wherever it
    /// arrives by it. An action the game lists by its choices (`card-call.beast`, a move's action
    /// and what it names) raises it by that choice alone.
    #[serde(default)]
    pub rises: Vec<String>,
    /// It rises out of a sea that floods its area under a storm (`sea.rs`), in place of the
    /// portal, by the actions `rises` names: `{ water = [r, g, b], glow = [r, g, b],
    /// sounds = { gathers = <file>, rises = <file>, wakes = <file>, ebbs = <file> } }`, all of
    /// it to be left out. Its `rises` clip then plays for as long as the sea has it
    /// (`sea::RISE` seconds being raised, and it wakes `sea::WAKES` - `sea::RISE_AT` in).
    /// Format 58.
    #[serde(default)]
    pub sea: Option<SeaLook>,
    /// (format 65) It awakens in a blizzard (`blizzard.rs`), in place of the portal and of a sea:
    /// snow hides the board, its eyes burn in it, it laughs, and the snow blows away from it. As
    /// with a sea, not for a player whose pieces are still.
    pub blizzard: Option<BlizzardLook>,
    /// (format 69) It awakens out of the ice (`icebound.rs`), in place of the portal, a sea and a
    /// blizzard: a glacier grows over its area and heaps up where it is to stand, cracks, and
    /// bursts, and it comes up out of the opening before what is left of the ice goes:
    /// `{ glow = [r, g, b], sounds = { forms = <file>, cracks = <file>, bursts = <file>,
    /// thaws = <file> } }`, all of it to be left out. Its `rises` clip begins as the ice bursts.
    /// As with a sea, not for a player whose pieces are still.
    pub icebound: Option<IceboundLook>,
    /// (format 74) It awakens out of the dark (`umbra.rs`), in place of the portal and of the
    /// others: shadow creeps in over the board, eyes open in it, and the piece is drawn up out of a
    /// black pool among arms of it before a great burning eye of three lobes opens behind it, which
    /// sinks into the piece's own as the dark drains away: `{ eye = [x, y, z], fire = [r, g, b],
    /// rim = [r, g, b], sounds = { gathers = <file>, rises = <file>, wakes = <file>,
    /// drains = <file> } }`, all of it to be left out. Its `rises` clip begins as it is drawn up
    /// (`umbra::RISE` seconds of it), and the eye opens `umbra::WAKES` - `umbra::RISE_AT` in. As
    /// with a sea, not for a player whose pieces are still.
    pub umbra: Option<UmbraLook>,
    /// (format 76) It awakens out of a mire (`mire.rs`), in place of the portal and of the others:
    /// under a great moon black water wells up over the board and dead trees grow out of it, the
    /// piece heaves itself up in their midst, and as it bellows the moon turns and the trees wake:
    /// `{ maw = [x, y, z], moon = [r, g, b], glow = [r, g, b], young = { model = <file>,
    /// material = <name>, parts = { <part> = <name> }, clip = <name> }, sounds = { gathers =
    /// <file>, rises = <file>, wakes = <file>, drains = <file> } }`, all of it to be left out. Its
    /// `rises` clip begins as it heaves itself up (`mire::RISE` seconds of it, in three heaves,
    /// `mire::HEAVES`), it bellows `mire::WAKES` - `mire::RISE_AT` in, and its hooves come down
    /// `mire::STAMPS` - `mire::RISE_AT` in. As with a sea, not for a player whose pieces are
    /// still.
    pub mire: Option<MireLook>,
    /// (format 77) It awakens in a masque (`masque.rs`), in place of the portal and of the others: a
    /// rotting stage comes up out of the dark, its footlights catch, its curtain parts on another
    /// country, and the piece is raised through the trap; as it stands there a sign burns behind it
    /// and the house looks up; and the curtain closes: `{ eyes = [[x, y, z], ...], cloth = [r, g,
    /// b], sign = [r, g, b], stage = { model = <file>, material = <name>, parts = { <part> = <name>
    /// }, clip = <name> }, sounds = { gathers = <file>, rises = <file>, wakes = <file>, closes =
    /// <file> } }`, all of it to be left out. Its `rises` clip begins as it is raised
    /// (`masque::RISE` seconds of it), and the sign burns `masque::WAKES` - `masque::RISE_AT` in. The
    /// stage is made for a piece 40 mm tall (`masque::OPENING` says where its curtain hangs). As with
    /// a sea, not for a player whose pieces are still.
    pub masque: Option<MasqueLook>,
    /// (format 77) It awakens out of an abyss (`abyss.rs`), in place of the portal and of the others:
    /// the board falls away into a well among the stars, what there is wheels down into it, eyes come
    /// up from very far down, and the piece hauls itself over the edge and wakes; and it closes:
    /// `{ eyes = [[x, y, z], ...], hot = [r, g, b], cold = [r, g, b], gaze = [r, g, b], wrack = {
    /// model = <file>, material = <name>, parts = { <part> = <name> }, clip = <name> }, sounds = {
    /// gathers = <file>, rises = <file>, wakes = <file>, closes = <file> } }`, all of it to be left
    /// out. Its `rises` clip begins as it comes over the edge (`abyss::RISE` seconds of it), and it
    /// wakes `abyss::WAKES` - `abyss::RISE_AT` in. The wreckage is made for a piece 40 mm tall. As
    /// with a sea, not for a player whose pieces are still.
    pub abyss: Option<AbyssLook>,
    /// (format 92) It awakens within a pyramid of light (`pyramid.rs`), in place of the portal and of the
    /// others: lines of light run in over its area, blocks rise out of them and lock into a pyramid, the piece
    /// is raised within, its eye opens and looks from side to side, and the walls burst: `{ eye = [x, y, z],
    /// stone = [r, g, b], gaze = [r, g, b], sounds = { gathers = <file>, rises = <file>, opens = <file>,
    /// bursts = <file> } }`, all of it to be left out. Its `rises` clip begins as it is raised
    /// (`pyramid::RISE` seconds of it): it is to stay folded within the walls until they burst,
    /// `pyramid::WAKES` - `pyramid::RISE_AT` in, and turn its head meanwhile as `pyramid::looks` says. As
    /// with a sea, not for a player whose pieces are still.
    pub pyramid: Option<PyramidLook>,
    /// (format 98) It comes through a gateway as it awakens (`gateway.rs`), in place of the portal and of the
    /// others: a lock of rings draws itself on the ground, a key comes down and turns in it, the rings leave
    /// the ground and whirl, a ball of another sky swells up between them, and its skin bursts, the piece
    /// within it: `{ light = [r, g, b], sky = [r, g, b], sounds = { gathers = <file>, turns = <file>, opens =
    /// <file>, bursts = <file> } }`, all of it to be left out. Its `rises` clip begins as it is raised
    /// (`gateway::RISE` seconds of it): it is to stay folded within the ball until that bursts,
    /// `gateway::WAKES` - `gateway::RISE_AT` in. As with a sea, not for a player whose pieces are still.
    pub gateway: Option<GatewayLook>,
    /// (format 99) It has slept under a heap of stone until it awakens (`slumber.rs`), in place of the portal
    /// and of the others: columns of black rock come up out of the ground and heap themselves up, the heap
    /// breathes, something wells up out of the cracks round it and opens its eyes, the heap opens and the
    /// piece is carried up on it asleep, yawns the light out of the air and breathes it out again: `{ eyes =
    /// [[x, y, z], ...], mouth = [x, y, z], light = [r, g, b], gaze = [r, g, b], sounds = { gathers = <file>,
    /// opens = <file>, yawns = <file>, wakes = <file> } }`, all of it to be left out. Its `rises` clip begins
    /// as it is raised (`slumber::RISE` seconds of it): it is to stand `slumber::LIFT` of its height higher
    /// from its first moment, on the columns, and be let down again over `slumber::DOWN` seconds from
    /// `slumber::CLOSES` - `slumber::RISE_AT` in; to be asleep, start to draw breath at `slumber::YAWNS` and
    /// let it go, its eyes opening, at `slumber::WAKES`, both less `slumber::RISE_AT`. As with a sea, not for
    /// a player whose pieces are still.
    pub slumber: Option<SlumberLook>,
    /// (format 100) It is born of the first slime as it awakens (`genesis.rs`), in place of the portal and of
    /// the others: slime wells up over its area, great stones are thrust up out of it all round and the signs
    /// on them burn, an egg with one eye swells up and divides, to the beat of a heart, into a heap of cells,
    /// which look at whoever looks; the heap is torn open, the piece within it; the cells creep away, and are
    /// called back: `{ flesh = [r, g, b], glow = [r, g, b], slime = [r, g, b], stones = { model = <file>,
    /// material = <name>, parts = { <part> = <name> }, clip = <name> }, sounds = { wells = <file>, stones =
    /// <file>, divides = <file>, wakes = <file>, returns = <file> } }`, all of it to be left out. Its `rises`
    /// clip begins as it is raised (`genesis::RISE` seconds of it): it is to stay folded within the heap
    /// until that is torn open, `genesis::WAKES` - `genesis::RISE_AT` in. The stone is drawn as tall as its
    /// place asks, whatever its model's height. As with a sea, not for a player whose pieces are still.
    pub genesis: Option<GenesisLook>,
    /// (format 101) It comes down with the moon as it awakens (`moonlit.rs`), in place of the portal and of the
    /// others: a moon waxes over its area, cats leap down out of it and sit round, it opens as an eye, looks
    /// about, comes down and closes, the piece raised within it; and it draws back into the moon the piece bears
    /// behind its head, into which the cats leap in their turn: `{ eyes = [[x, y, z], ...], moon = [x, y, z],
    /// round = <metres>, pale = [r, g, b], gaze = [r, g, b], cats = { model = <file>, material = <name>,
    /// parts = { <part> = <name> }, clip = <name>, then = <name> }, sounds = { gathers = <file>, leaps =
    /// <file>, opens = <file>, wakes = <file> } }`, all of it to be left out. Its `rises` clip begins as it is
    /// raised (`moonlit::RISE` seconds of it): it is to stay folded within the moon until that has drawn back off
    /// it (from `moonlit::DRAWS`), and wake at `moonlit::WAKES`, both less `moonlit::RISE_AT`. As with a sea, not
    /// for a player whose pieces are still.
    pub moonlit: Option<MoonlitLook>,
    /// (format 102) It awakens out of a star (`nova.rs`), in place of the portal and of the others: `{ act =
    /// "burst" | "collapse" | "union", eyes = [[x, y, z], ...], heart = [x, y, z], hot = [r, g, b], cold =
    /// [r, g, b], sounds = { gathers = <file>, meets = <file>, bursts = <file>, opens = <file>, closes =
    /// <file> } }`, all of it to be left out. A star that is lit over its area and bursts; a dark one that all
    /// there is runs into, and that falls in on itself, into the piece's heart; or both, which wheel about one
    /// another until they are one, and that opens and is a galaxy about the piece, whose eyes light one after
    /// another. Its `rises` clip begins as it is raised (`nova::Times::rise_at`, for its `rise`): it is to stay
    /// folded until what hides it goes (`bursts`), and wake at `wakes`, both less `rise_at`. As with a sea, not for a
    /// player whose pieces are still.
    pub nova: Option<NovaLook>,
    /// (format 110) It is raised out of a burning shaft as it awakens (`hellmouth.rs`), in place of the portal and
    /// of the others: a star of five points burns itself into its area in lines of fire, what it has cut falls in,
    /// stone by stone, and the piece comes up out of the fire below on the middle one, its torch is lit, a ring of
    /// fire rolls out, and the stones come up into their places: `{ torch = [x, y, z], light = [r, g, b], deep =
    /// [r, g, b], sounds = { kindles = <file>, falls = <file>, rises = <file>, wakes = <file>, closes = <file> }
    /// }`, all of it to be left out. Its `rises` clip begins `hellmouth::STIRS` after it is first raised, when it
    /// is all but up: it is to stay bowed for the first of it, and have risen to its height by `hellmouth::WAKES`,
    /// less `hellmouth::RISE_AT` and that. As with a sea, not for a player whose pieces are still.
    pub hellmouth: Option<HellmouthLook>,
    /// (format 82) It breaks up through the ground where it goes and destroys what stands there
    /// (`breach.rs`): where a selection is shown in stages (`stages.rs`) and one moves it to a position
    /// that has something fewer standing there in the next, it goes down into the ground where it was,
    /// the ground trembles and cracks where it goes, and it bursts out of it, what was built there flying
    /// to pieces and what stood on that thrown up and into its maw: `{ maw = [x, y, z], earth = [r, g,
    /// b], dust = [r, g, b], glow = [r, g, b], wreck = { model = <file>, material = <name>, parts = {
    /// <part> = <name> }, clip = <name> }, sounds = { rumbles = <file>, bursts = <file>, swallows =
    /// <file>, closes = <file> } }`, all of it to be left out. Its `dives` clip plays as it goes down
    /// (`breach::DIVES` seconds of it); its `breaches` clip begins `breach::LEAD` before it bursts out,
    /// and its maw is to be at `maw`, open, `breach::GULPS` - `breach::BURSTS` after. The wreck's clip
    /// begins as that one does. Where nothing there goes (format 84) the scene is about half as long and
    /// its maw shuts on nothing: its `surfaces` clip plays in place of `breaches`, if it has one, and
    /// `stirs` is heard until the ground closes. Beside any scene it awakens in. As with a sea, not for a
    /// player whose pieces are still.
    pub breach: Option<BreachLook>,
    /// (format 84) It springs up out of the ground as a stage of a selection puts it on the board
    /// (`breach.rs`): `{ earth = [r, g, b], dust = [r, g, b], sound = <file> }`, all of it to be left out.
    /// Of several, one after another. Its `springs` clip begins `breach::LEAD` before it is out. As with a
    /// sea, not for a player whose pieces are still.
    pub spring: Option<SpringLook>,
    /// (format 109) It goes under with others of its color, and comes up with them again (`depths.rs`): where a
    /// move takes it off the board by one of the actions `sinks`, and its next selections others that stood
    /// there by one of `with`, the area floods with black water that turns, they are dragged round and under
    /// one after another, and it goes last; and where one of `surges` puts it on the board, something passes
    /// under the area, and it breaks up out of the water with whatever else of its color comes there: `{ sinks
    /// = [<action>…], with = [<action>…], surges = [<action>…], water = [r, g, b], glow = [r, g, b], sounds =
    /// { turns = <file>, drags = <file>, sinks = <file>, closes = <file>, passes = <file>, bursts = <file>,
    /// falls = <file> } }`, all but `sinks` or `surges` to be left out. Its `sinks` clip begins as it goes
    /// down (`depths::SINKS` seconds of it, and `depths::LEAD` before), and it stays as that leaves it; its
    /// `surges` clip begins `depths::LEAD` before it breaks out, and it is all out of the water
    /// `depths::RAISE` after. Beside any scene it awakens in. As with a sea, not for a player whose pieces are
    /// still.
    pub depths: Option<DepthsLook>,
    /// A dark line round it, as a comic or a cel inks one, drawn by the client (`outline.rs`):
    /// `{ width = <metres>, color = [r, g, b] }`, the width at the model's own size (so a piece
    /// drawn larger has a line in proportion), above 0 and at most 5 mm, the color sRGB as a
    /// material's `tint`. A model need not carry a line of its own.
    #[serde(default)]
    pub outline: Option<crate::outline::OutlineLook>,
    /// A picture of it, where a panel shows a piece rather than the table (a seat's card in the
    /// game's panel, `game_panel.rs`): an image of the client's files, square, drawn small on a
    /// dark panel. Every seat's piece, but for those `pictures` names.
    pub picture: Option<String>,
    /// The picture of a seat's piece where it differs from `picture`, by the color word.
    #[serde(default)]
    pub pictures: BTreeMap<String, String>,
}

impl PieceLook {
    /// How large it is drawn against its model: its `size`, or 1. **The one reading of a
    /// piece's size**: whatever draws a piece or makes room for one multiplies its model's
    /// numbers (its box, its foot, its height, its `rests_at`) by this, so none of them is
    /// left at the model's own. A size that is a problem of the look (`Appearance::problems`)
    /// is kept within [`SIZES`], or is 1 where it is no finite number.
    pub fn scale(&self) -> f32 {
        match self.size {
            Some(size) if size.is_finite() => size.clamp(*SIZES.start(), *SIZES.end()),
            _ => 1.0,
        }
    }

    /// Where its eyes are on its model, in its own metres, for the scene it awakens in: a
    /// blizzard they burn in, the dark whose great eye sinks into one, a masque, an abyss or a pyramid they
    /// light in; its maw, for a mire it bellows out of; its eyes and then its mouth, for a heap it slept
    /// under; its eyes and then the moon it bears, for one it comes down with; its eyes and then its heart, for a
    /// star; and its torch, for a burning shaft.
    pub fn eyes(&self) -> Vec<Vec3> {
        let snow = self.blizzard.iter().flat_map(|b| b.eyes.iter());
        let dark = self.umbra.iter().flat_map(|u| u.eye.iter());
        let mire = self.mire.iter().flat_map(|m| m.maw.iter());
        let masque = self.masque.iter().flat_map(|m| m.eyes.iter());
        let abyss = self.abyss.iter().flat_map(|a| a.eyes.iter());
        let pyramid = self.pyramid.iter().flat_map(|p| p.eye.iter());
        let slumber = self.slumber.iter().flat_map(SlumberLook::features);
        snow.chain(dark)
            .chain(mire)
            .chain(masque)
            .chain(abyss)
            .chain(pyramid)
            .chain(slumber)
            .copied()
            .chain(self.moonlit.iter().flat_map(MoonlitLook::features))
            .chain(self.nova.iter().flat_map(NovaLook::features).copied())
            .chain(self.hellmouth.iter().filter_map(|h| h.torch))
            .map(Vec3::from_array)
            .collect()
    }

    /// The models that stand in the scene it awakens in beside it (`cast.rs`).
    pub fn actors(&self) -> impl Iterator<Item = &ActorLook> {
        let young = self.mire.iter().filter_map(|m| m.young.as_ref());
        let stage = self.masque.iter().filter_map(|m| m.stage.as_ref());
        let wrack = self.abyss.iter().filter_map(|a| a.wrack.as_ref());
        let wreck = self.breach.iter().filter_map(|b| b.wreck.as_ref());
        let stones = self.genesis.iter().filter_map(|g| g.stones.as_ref());
        let cats = self.moonlit.iter().filter_map(|m| m.cats.as_ref());
        let first = young.chain(stage).chain(wrack).chain(wreck);
        first.chain(stones).chain(cats)
    }
}

/// How a piece is set down on its position.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    /// As a stone put down by hand: turned any way, leaning a degree or so, no two quite the
    /// same size.
    #[default]
    Loose,
    /// Upright, turned any way: a turned piece, which looks the same from every side.
    Upright,
    /// Upright and square to the board, as a block is set down by hand: a quarter turn any way,
    /// never quite true and never quite in the middle, so the blocks of a stack do not line up.
    Square,
    /// Upright, looking across the board from its seat's side: a piece with a face.
    Forward,
    /// Upright, looking at the seat in front, the player's (`seating.rs`), whoever's piece it
    /// is and wherever on the table it stands (`board::FRONT`): a figure every player sees the
    /// face of. Format 50.
    Front,
    /// True to the board, as a tile fitted to its space: never turned, never aside.
    Fitted,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatLook {
    /// The material of this seat's pieces.
    pub pieces: Option<String>,
    /// The material of the edges of this seat's goal.
    pub goal: Option<String>,
    /// What this client draws the color as wherever the interface shows the seat (the dot by
    /// its name), in sRGB: what its pieces look like, rather than what its color's name says.
    /// Format 1 called it `colour`.
    #[serde(alias = "colour")]
    pub paint: Option<[f32; 3]>,
    /// The material of a part of this seat's pieces' models after the first, by the part's
    /// name, on every piece whose model has such a part and whose look gives it nothing of its
    /// own (`PieceLook::parts`): a trim that is gold on one seat's pieces and silver on
    /// another's.
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
}

/// What is wrong with a piece's parts of their own, if it has them: each must be one of its
/// model's parts after the first, of a material the file defines, and not on a piece of two
/// sides.
fn parts_problems(piece: &PieceLook, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
    let mut out = Vec::new();
    if piece.parts.is_empty() {
        return out;
    }
    if !piece.sides.is_empty() {
        out.push("parts and sides".into());
    }
    let parts = assets::model_parts(&piece.model);
    for (part, name) in &piece.parts {
        if !parts.iter().skip(1).any(|p| p == part) {
            out.push(format!(
                "part {part} is none of the model's after its first: {parts:?}"
            ));
        }
        if !materials.contains_key(name) {
            out.push(format!("no material {name}"));
        }
    }
    out
}

/// What is wrong with a piece's two sides, if it has them: they must be its model's two parts,
/// each of a material the file defines, and each side a seat has up one of them.
fn sides_problems(piece: &PieceLook, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
    let mut out = Vec::new();
    if piece.sides.is_empty() {
        if !piece.up.is_empty() {
            out.push("a side up, and no sides".into());
        }
        return out;
    }
    if piece.material.is_some() {
        out.push("a material and sides".into());
    }
    let mut parts = assets::model_parts(&piece.model);
    parts.sort();
    let named: Vec<&String> = piece.sides.keys().collect();
    if parts.len() != 2 || parts.iter().collect::<Vec<_>>() != named {
        out.push(format!(
            "sides {named:?}, but the model's parts are {parts:?}"
        ));
    }
    for name in piece.sides.values() {
        if !materials.contains_key(name) {
            out.push(format!("no material {name}"));
        }
    }
    for (word, side) in &piece.up {
        if !piece.sides.contains_key(side) {
            out.push(format!("seat {word}'s side up is no side: {side}"));
        }
    }
    out
}

/// What is wrong with a board played on areas: the picture, how large it lies, and each area's
/// outline, standing point and room.
fn areas_problems(board: &BoardLook, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
    let areas = match (&board.areas, board.on) {
        (Some(areas), PlayOn::Areas) => areas,
        (None, PlayOn::Areas) => return vec!["board: on areas, and no [board.areas]".into()],
        (Some(_), _) => return vec!["board: areas, and not on = \"areas\"".into()],
        (None, _) if board.other.is_some() => {
            return vec!["board: another layout, and no [board.areas]".into()];
        }
        (None, _) => return Vec::new(),
    };
    let mut out = laid_problems(areas, materials);
    let Some(other) = &board.other else {
        return out;
    };
    if other.label.trim().is_empty() {
        out.push("board: another layout of no name".into());
    }
    for id in areas
        .at
        .keys()
        .filter(|id| !other.areas.at.contains_key(*id))
    {
        out.push(format!("board: {} has no area {id}", other.label));
    }
    let its = laid_problems(&other.areas, materials);
    out.extend(its.into_iter().map(|p| format!("{}: {p}", other.label)));
    out
}

/// What is wrong with one layout of a picture board's areas.
fn laid_problems(areas: &AreasLook, materials: &BTreeMap<String, MaterialSpec>) -> Vec<String> {
    let mut out = Vec::new();
    match materials.get(&areas.picture) {
        None => out.push(format!("board: no material {}", areas.picture)),
        Some(m) if m.albedo.is_none() => {
            out.push(format!(
                "board: the picture {} has no albedo",
                areas.picture
            ));
        }
        Some(_) => {}
    }
    if (areas.pieces.as_ref()).is_some_and(|p| p.label.trim().is_empty()) {
        out.push("board: the layer of the pieces has no label".into());
    }
    for layer in &areas.layers {
        match materials.get(&layer.material) {
            None => out.push(format!("board: no material {} for a layer", layer.material)),
            Some(m) if m.albedo.is_none() => {
                out.push(format!("board: the layer {} has no albedo", layer.material));
            }
            Some(_) if layer.label.trim().is_empty() => {
                out.push(format!("board: the layer {} has no label", layer.material));
            }
            Some(_) => {}
        }
        let sheet = layer.sheet.unwrap_or_default();
        if layer.sheet.is_some() == layer.patches.is_empty()
            || !layer.patches.iter().all(|p| p.sound(sheet))
        {
            out.push(format!(
                "board: the layer {} has patches of a sheet, each on it, or neither",
                layer.material
            ));
        }
        if layer.between && areas.under.is_none() {
            out.push(format!(
                "board: the layer {} lies between the areas, and there is nothing under them",
                layer.material
            ));
        }
        if let Some(icon) = layer.icon.as_ref().filter(|i| !assets::exists(i)) {
            out.push(format!(
                "board: no icon {icon} for the layer {}",
                layer.label
            ));
        }
    }
    if let Some(ice) = &areas.ice {
        out.extend(ice_problems(ice, areas));
    }
    if let Some(pit) = &areas.pit {
        out.extend(pit_problems(pit, areas));
    }
    if areas
        .webs
        .as_ref()
        .is_some_and(|w| w.badge.trim().is_empty())
    {
        out.push("board: webs with no badge".into());
    }
    if let Some(relief) = &areas.relief {
        out.extend(relief_problems(relief, areas, materials));
    }
    if let Some(name) = &areas.under {
        if !materials.contains_key(name) {
            out.push(format!("board: no material {name} under the areas"));
        }
        for id in areas.at.keys().filter(|id| areas.height(id) <= 0.0) {
            out.push(format!(
                "board: {name} under the areas would cover {id}, which has no height"
            ));
        }
    }
    if let Some(links) = &areas.links {
        out.extend(links_problems(links, areas));
    }
    if let Some(globe) = &areas.globe {
        out.extend(globe_problems(globe, areas, materials));
    }
    for (name, landmark) in &areas.landmarks {
        let wrong = landmark_problems(landmark, areas, materials);
        out.extend(wrong.into_iter().map(|p| format!("landmark {name}: {p}")));
    }
    let [wide, deep] = areas.size;
    let [across, down] = areas.canvas;
    let sized = AREA_SIZES.contains(&wide) && AREA_SIZES.contains(&deep);
    if !sized {
        out.push(format!(
            "board: a picture from {} to {} metres each way",
            AREA_SIZES.start(),
            AREA_SIZES.end()
        ));
    }
    if !(0.0..=SUNK_MOST).contains(&areas.sunk) {
        out.push(format!(
            "board: a picture sunk from 0 to {SUNK_MOST} metres"
        ));
    }
    let measured = areas.measured();
    if !measured {
        out.push("board: a canvas of some width and height".into());
    }
    if measured && areas.line.is_some() && areas.line_width().is_none() {
        out.push(format!(
            "board: a line between areas above nothing and at most {LINE_MOST} metres wide as \
             the picture lies"
        ));
    }
    if sized && measured && (wide / deep - across / down).abs() > 0.01 * (wide / deep) {
        out.push("board: the size and the canvas are not the same shape".into());
    }
    let on_canvas = |[x, y]: [f32; 2]| (0.0..=across).contains(&x) && (0.0..=down).contains(&y);
    for (id, area) in &areas.at {
        let polygons: Vec<Vec<Vec2>> = area
            .outline
            .iter()
            .map(|p| p.iter().map(|c| Vec2::from_array(*c)).collect())
            .collect();
        if polygons.is_empty() {
            out.push(format!("area {id}: no outline"));
        }
        if measured && !area.outline.iter().flatten().all(|c| on_canvas(*c)) {
            out.push(format!("area {id}: its outline leaves the canvas"));
        }
        if !polygons.iter().all(|p| crate::areas::sound(p)) {
            out.push(format!(
                "area {id}: an outline of fewer than three corners or more than {}, or one \
                 that crosses itself",
                crate::areas::MOST_CORNERS
            ));
        }
        let stand = Vec2::from_array(area.stand);
        if !crate::areas::holds(&polygons, stand) {
            out.push(format!("area {id}: its pieces stand outside it"));
        } else if let Some(room) = area.room
            && !(room > 0.0 && room <= crate::areas::room(&polygons, stand) * 1.01)
        {
            out.push(format!(
                "area {id}: room {room} is more than there is round where its pieces stand"
            ));
        }
        if let Some(name) = &area.plate
            && !materials.contains_key(name)
        {
            out.push(format!("area {id}: no material {name}"));
        }
        if area.pictured && area.plate.is_none() {
            out.push(format!(
                "area {id}: a picture of it, but no plate to lay it on"
            ));
        }
    }
    out
}

/// What is wrong with where a picture board's areas ice over: a badge, areas it has, and a rim
/// of a width.
fn ice_problems(ice: &AreaIce, areas: &AreasLook) -> Vec<String> {
    let mut out = Vec::new();
    if ice.badge.trim().is_empty() {
        out.push("board: ice with no badge".into());
    }
    if let Some(file) = ice.sound.as_ref().filter(|f| !assets::exists(f)) {
        out.push(format!("board: ice: no sound {file}"));
    }
    for id in &ice.areas {
        if !areas.at.contains_key(id) {
            out.push(format!("board: ice may come to {id}, which has no area"));
        }
    }
    if let Some(rim) = ice.rim {
        let scale = areas.size[0] / areas.canvas[0];
        let metres = rim * scale;
        if !(rim > 0.0 && metres.is_finite() && metres <= RIM_MOST) {
            out.push(format!(
                "board: ice's rim above nothing and at most {RIM_MOST} metres as the picture lies"
            ));
        }
    }
    out
}

/// What is wrong with the wormholes between a picture board's areas: how wide they are, and for each two
/// areas there are, its mouths on them.
fn links_problems(links: &AreaLinks, areas: &AreasLook) -> Vec<String> {
    let mut out = Vec::new();
    let scale = areas.size[0] / areas.canvas[0];
    if !MOUTHS.contains(&(links.mouth * scale)) || !(links.neck > 0.0 && links.neck < links.mouth) {
        out.push(format!(
            "board: links with mouths from {} to {} metres in radius as the picture lies, and a \
             narrower neck",
            MOUTHS.start(),
            MOUTHS.end()
        ));
    }
    if links.highest.is_some_and(|h| !HIGHEST_LINKS.contains(&h)) {
        out.push(format!(
            "board: links that rise from {} to {} metres at the most",
            HIGHEST_LINKS.start(),
            HIGHEST_LINKS.end()
        ));
    }
    for link in &links.between {
        let [a, b] = &link.areas;
        if a == b {
            out.push(format!("board: a link from {a} to itself"));
        }
        for (id, at) in link.areas.iter().zip(link.at) {
            let Some(area) = areas.at.get(id) else {
                out.push(format!("board: a link to {id}, which has no area"));
                continue;
            };
            let polygons: Vec<Vec<Vec2>> = (area.outline.iter())
                .map(|p| p.iter().map(|c| Vec2::from_array(*c)).collect())
                .collect();
            let at = Vec2::from_array(at);
            if !crate::areas::holds(&polygons, at)
                || crate::areas::room(&polygons, at) < links.mouth
            {
                out.push(format!("board: a link's mouth is not wholly on {id}"));
            }
        }
    }
    out
}

/// What is wrong with how a picture board's areas burn away: a badge, a sound there is, and a
/// pit of a depth.
fn pit_problems(pit: &AreaPit, areas: &AreasLook) -> Vec<String> {
    let mut out = Vec::new();
    if pit.badge.trim().is_empty() {
        out.push("board: a pit with no badge".into());
    }
    if let Some(file) = pit.sound.as_ref().filter(|f| !assets::exists(f)) {
        out.push(format!("board: a pit: no sound {file}"));
    }
    let struck = pit.strike.iter().flat_map(|s| s.sounds.files());
    for file in struck.filter(|f| !assets::exists(f)) {
        out.push(format!("board: a pit's strike: no sound {file}"));
    }
    let metres = pit.deep_metres(areas.size[0] / areas.canvas[0]);
    if !PITS.contains(&metres) {
        out.push(format!(
            "board: a pit from {} to {} metres deep as the picture lies",
            PITS.start(),
            PITS.end()
        ));
    }
    out
}

/// What is wrong with the heights of a picture board's areas: areas it has, of some height, and
/// materials for their sides.
fn relief_problems(
    relief: &AreaRelief,
    areas: &AreasLook,
    materials: &BTreeMap<String, MaterialSpec>,
) -> Vec<String> {
    let mut out = Vec::new();
    for (id, height) in &relief.heights {
        if !areas.at.contains_key(id) {
            out.push(format!("board: a height for {id}, which has no area"));
        }
        if !(*height > 0.0 && *height <= RELIEF_MOST) {
            out.push(format!(
                "board: area {id} stands higher than 0 and at most {RELIEF_MOST} metres"
            ));
        }
    }
    for id in relief.others.keys() {
        if !relief.heights.contains_key(id) {
            out.push(format!("board: sides for {id}, which has no height"));
        }
    }
    for name in std::iter::once(&relief.sides).chain(relief.others.values()) {
        if !materials.contains_key(name) {
            out.push(format!("board: the sides of areas: no material {name}"));
        }
    }
    out
}

/// What is wrong with an area that may be a globe: an area it has, a name, a model the client has and a
/// material, of a size and at a height that leave the board free, over the picture.
fn globe_problems(
    globe: &GlobeLook,
    areas: &AreasLook,
    materials: &BTreeMap<String, MaterialSpec>,
) -> Vec<String> {
    let mut out = Vec::new();
    if !areas.at.contains_key(&globe.at) {
        out.push(format!(
            "board: a globe for {}, which has no area",
            globe.at
        ));
    }
    if globe.label.trim().is_empty() {
        out.push("board: a globe with no name for the player to ask for it by".into());
    }
    if !assets::exists(&globe.model) {
        out.push(format!("board: no model {} for a globe", globe.model));
    }
    if !materials.contains_key(&globe.material) {
        out.push(format!("board: no material {} for a globe", globe.material));
    }
    if !(GLOBES.contains(&globe.radius)
        && (globe.radius + GLOBE_CLEAR..=GLOBE_HIGH).contains(&globe.high))
    {
        out.push(format!(
            "board: a globe is {} to {} metres from its middle to its top, and hangs at least {GLOBE_CLEAR} clear of \
             the board and at most {GLOBE_HIGH} high",
            GLOBES.start(),
            GLOBES.end(),
        ));
    }
    let ([x, y], [across, down]) = (globe.over, areas.canvas);
    if !((0.0..=across).contains(&x) && (0.0..=down).contains(&y)) {
        out.push("board: a globe hangs over the picture".into());
    }
    out
}

/// What is wrong with something that stands on a picture board: a model the client has, a material for
/// each of its parts, and a place in an area the look has.
fn landmark_problems(
    landmark: &LandmarkLook,
    areas: &AreasLook,
    materials: &BTreeMap<String, MaterialSpec>,
) -> Vec<String> {
    let mut out = Vec::new();
    match areas.at.get(&landmark.area) {
        None => out.push(format!("no area {}", landmark.area)),
        Some(area) => {
            let point = |p: &[f32; 2]| Vec2::from_array(*p);
            let of = |p: &Vec<[f32; 2]>| -> Vec<Vec2> { p.iter().map(point).collect() };
            let polygons: Vec<Vec<Vec2>> = area.outline.iter().map(of).collect();
            if !crate::areas::holds(&polygons, point(&landmark.at)) {
                out.push(format!("it does not stand in {}", landmark.area));
            }
        }
    }
    if !assets::exists(&landmark.model) {
        out.push(format!("no model {}", landmark.model));
        return out;
    }
    let parts = assets::model_parts(&landmark.model);
    for part in parts.iter().filter(|p| !landmark.parts.contains_key(*p)) {
        out.push(format!("no material for its part {part}"));
    }
    for (part, name) in &landmark.parts {
        if !parts.contains(part) {
            out.push(format!("part {part} is none of the model's: {parts:?}"));
        }
        if !materials.contains_key(name) {
            out.push(format!("no material {name}"));
        }
    }
    if let Some(size) = landmark.size.filter(|s| !SIZES.contains(s)) {
        out.push(format!(
            "size {size} is not a number from {} to {}",
            SIZES.start(),
            SIZES.end()
        ));
    }
    if !landmark.turn.is_finite() {
        out.push("a turn that is no number".into());
    }
    out.extend(landmark.outline.iter().flat_map(|o| o.problems()));
    if let Some(light) = &landmark.light {
        let bright = light.lumens > 0.0 && light.lumens <= LANDMARK_LUMENS;
        let far = light.reach > 0.0 && light.reach <= LANDMARK_REACH;
        if !(bright && far && light.high.is_finite()) {
            out.push(format!(
                "a light of at most {LANDMARK_LUMENS} lumens that reaches at most {LANDMARK_REACH} metres"
            ));
        }
    }
    out
}

/// Only the format an appearance file says it is written in: read before the rest, since a
/// file of a later format may say what this client cannot read.
#[derive(Deserialize)]
struct Format {
    format: Option<toml::Value>,
}

impl Appearance {
    pub fn parse(text: &str) -> Result<Self, String> {
        let said = toml::from_str::<Format>(text)
            .map_err(|e| e.to_string())?
            .format;
        if let Some(format) = said {
            match format.as_integer() {
                Some(n) if (1..=i64::from(FORMAT)).contains(&n) => {}
                Some(n) if n > i64::from(FORMAT) => {
                    return Err(format!(
                        "written for format {n} of the appearance file; this client reads {FORMAT}"
                    ));
                }
                _ => return Err(format!("format {format} is not a format")),
            }
        }
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// A look a server offers for this game: read from its appearance files (by their paths),
    /// for this game alone, with every file it names renamed by `file`, which gives where the
    /// client keeps one fetched (None for a file the look's folder does not have, or that was
    /// refused). It must say its format, and name only files it brought and the client's own
    /// (not its private folder's), and materials it has: a look that does not is left out, as
    /// a whole, and the game is drawn from the defaults.
    pub fn downloaded(
        game: &str,
        looks: &[(String, String)],
        file: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let (path, text) = Self::choose(game, looks)?;
        let mut look = Self::parse(text).map_err(|e| format!("{path}: {e}"))?;
        if look.format.is_none() {
            return Err(format!(
                "{path}: a look from a server says the format it is written in (format = {FORMAT})"
            ));
        }
        look.retarget(game);
        for name in look.files_mut() {
            *name = match file(name) {
                Some(kept) => kept,
                None if assets::FILES.iter().any(|(f, _)| f == name) => continue,
                // Nothing the client has: the look's problems say so.
                None => format!("{}missing/{name}", assets::DOWNLOADED),
            };
        }
        let problems = look.problems();
        if !problems.is_empty() {
            return Err(format!("{path}: {}", problems.join("; ")));
        }
        look.downloaded = true;
        Ok(look)
    }

    /// The path of the picture on this game's card that its look from a server names, if any.
    pub fn downloaded_picture(game: &str, looks: &[(String, String)]) -> Option<String> {
        let (_, text) = Self::choose(game, looks).ok()?;
        let mut look = Self::parse(text).ok()?;
        look.retarget(game);
        look.card.pictures.remove(game)
    }

    /// The appearance file of a server's look for this game: the one that names it (or, when
    /// none does, the game it was made from: `said_of`), else the only one.
    fn choose<'a>(game: &str, looks: &'a [(String, String)]) -> Result<(&'a str, &'a str), String> {
        let games: Vec<Vec<String>> = looks
            .iter()
            .map(|(_, text)| toml::from_str::<Games>(text).map_or_else(|_| Vec::new(), |g| g.games))
            .collect();
        let named = said_of(game, |id| {
            let at = games.iter().position(|g| g.iter().any(|g| g == id))?;
            looks.get(at)
        });
        match (named, looks) {
            (Some((path, text)), _) | (None, [(path, text)]) => Ok((path, text)),
            (None, []) => Err("the server's look has no appearance file".into()),
            (None, _) => Err(
                "the server's look has several appearance files, and none names the game".into(),
            ),
        }
    }

    /// For this game alone: what is said of a game by its id is said of this one, when it is
    /// said of this one (or, when not, of the game it was made from: `said_of`) or of one game
    /// only (a pack's look need not know the id its game is given, with its version in it).
    fn retarget(&mut self, game: &str) {
        fn only<T>(map: &mut BTreeMap<String, T>, game: &str) {
            let key = said_of(game, |id| map.contains_key(id).then(|| id.to_string()));
            let mine = key
                .and_then(|k| map.remove(&k))
                .or_else(|| match map.len() {
                    1 => map.pop_first().map(|(_, v)| v),
                    _ => None,
                });
            map.clear();
            if let Some(v) = mine {
                map.insert(game.to_string(), v);
            }
        }
        self.games = vec![game.to_string()];
        only(&mut self.card.pictures, game);
        only(&mut self.board.marks, game);
    }

    /// Whether anything of it is shown large over the table (`spread.rs`): wheels to choose among, a tray of
    /// actions, or what lies in a seat's piles.
    pub fn spreads(&self) -> bool {
        self.wheels.is_some() || self.action_tray.is_some() || self.tallies.is_some()
    }

    /// Whether anything of it comes or goes through a portal (`portal.rs`).
    pub fn opens_portals(&self) -> bool {
        self.board.passage == Passage::Portal || self.pieces.values().any(|p| !p.rises.is_empty())
    }

    /// Every file it names, as often as it does.
    pub fn files(&self) -> Vec<String> {
        // Which they are is said once, where they may be renamed.
        let mut all = self.clone();
        all.files_mut().into_iter().map(std::mem::take).collect()
    }

    /// Those of them that are laid on something on the table, and so are read as `textures::load` reads
    /// them: what its materials are made of, the pictures on a battle's dice, and a grid's tiles. The
    /// other pictures are the interface's.
    pub fn textures(&self) -> std::collections::HashSet<String> {
        let materials = self
            .materials
            .values()
            .flat_map(|m| [&m.albedo, &m.normal, &m.arm, &m.waves])
            .flatten();
        let dice = self.battle.iter().flat_map(|b| b.pictures.values());
        let grid = self.grid.iter();
        let tiles = grid.flat_map(|g| g.pictures.values().chain(&g.covered));
        materials.chain(dice).chain(tiles).cloned().collect()
    }

    /// Every file it names: models, pictures, textures and sounds.
    pub fn files_mut(&mut self) -> Vec<&mut String> {
        let mut out: Vec<&mut String> = Vec::new();
        for piece in self.pieces.values_mut() {
            out.push(&mut piece.model);
            out.extend(piece.picture.iter_mut());
            out.extend(piece.pictures.values_mut());
            out.extend(piece.sounds.values_mut());
            if let Some(b) = &mut piece.blizzard {
                let s = &mut b.sounds;
                out.extend([&mut s.gathers, &mut s.laughs].into_iter().flatten());
            }
            if let Some(ice) = &mut piece.icebound {
                let s = &mut ice.sounds;
                out.extend(
                    [&mut s.forms, &mut s.cracks, &mut s.bursts, &mut s.thaws]
                        .into_iter()
                        .flatten(),
                );
            }
            if let Some(umbra) = &mut piece.umbra {
                let s = &mut umbra.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.rises, &mut s.wakes, &mut s.drains]
                        .into_iter()
                        .flatten(),
                );
            }
            if let Some(mire) = &mut piece.mire {
                let s = &mut mire.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.rises, &mut s.wakes, &mut s.drains]
                        .into_iter()
                        .flatten(),
                );
                out.extend(mire.young.iter_mut().map(|y| &mut y.model));
            }
            if let Some(masque) = &mut piece.masque {
                let s = &mut masque.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.rises, &mut s.wakes, &mut s.closes]
                        .into_iter()
                        .flatten(),
                );
                out.extend(masque.stage.iter_mut().map(|a| &mut a.model));
            }
            if let Some(abyss) = &mut piece.abyss {
                let s = &mut abyss.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.rises, &mut s.wakes, &mut s.closes]
                        .into_iter()
                        .flatten(),
                );
                out.extend(abyss.wrack.iter_mut().map(|a| &mut a.model));
            }
            if let Some(pyramid) = &mut piece.pyramid {
                let s = &mut pyramid.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.rises, &mut s.opens, &mut s.bursts]
                        .into_iter()
                        .flatten(),
                );
            }
            if let Some(gateway) = &mut piece.gateway {
                let s = &mut gateway.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.turns, &mut s.opens, &mut s.bursts]
                        .into_iter()
                        .flatten(),
                );
            }
            if let Some(slumber) = &mut piece.slumber {
                let s = &mut slumber.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.opens, &mut s.yawns, &mut s.wakes]
                        .into_iter()
                        .flatten(),
                );
            }
            if let Some(genesis) = &mut piece.genesis {
                let s = &mut genesis.sounds;
                out.extend(
                    [
                        &mut s.wells,
                        &mut s.stones,
                        &mut s.divides,
                        &mut s.wakes,
                        &mut s.returns,
                    ]
                    .into_iter()
                    .flatten(),
                );
                out.extend(genesis.stones.iter_mut().map(|a| &mut a.model));
            }
            if let Some(moonlit) = &mut piece.moonlit {
                let s = &mut moonlit.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.leaps, &mut s.opens, &mut s.wakes]
                        .into_iter()
                        .flatten(),
                );
                out.extend(moonlit.cats.iter_mut().map(|a| &mut a.model));
            }
            if let Some(nova) = &mut piece.nova {
                let s = &mut nova.sounds;
                out.extend(
                    [
                        &mut s.gathers,
                        &mut s.meets,
                        &mut s.bursts,
                        &mut s.opens,
                        &mut s.closes,
                    ]
                    .into_iter()
                    .flatten(),
                );
            }
            if let Some(hellmouth) = &mut piece.hellmouth {
                let s = &mut hellmouth.sounds;
                out.extend(
                    [
                        &mut s.kindles,
                        &mut s.falls,
                        &mut s.rises,
                        &mut s.wakes,
                        &mut s.closes,
                    ]
                    .into_iter()
                    .flatten(),
                );
            }
            if let Some(breach) = &mut piece.breach {
                let s = &mut breach.sounds;
                out.extend(
                    [
                        &mut s.rumbles,
                        &mut s.stirs,
                        &mut s.bursts,
                        &mut s.swallows,
                        &mut s.closes,
                    ]
                    .into_iter()
                    .flatten(),
                );
                out.extend(breach.wreck.iter_mut().map(|a| &mut a.model));
            }
            if let Some(spring) = &mut piece.spring {
                out.extend(spring.sound.iter_mut());
            }
            if let Some(depths) = &mut piece.depths {
                out.extend(depths.sounds.files_mut());
            }
            if let Some(sea) = &mut piece.sea {
                let s = &mut sea.sounds;
                out.extend(
                    [&mut s.gathers, &mut s.rises, &mut s.wakes, &mut s.ebbs]
                        .into_iter()
                        .flatten(),
                );
            }
        }
        out.extend(self.card.pictures.values_mut());
        if let Some(b) = &mut self.bowls {
            out.extend([&mut b.model, &mut b.stones]);
        }
        if let Some(f) = &mut self.fences {
            out.extend([&mut f.model, &mut f.bowl, &mut f.heap]);
        }
        if let Some(b) = &mut self.bag {
            out.push(&mut b.model);
            if let Some(t) = &mut b.tray {
                out.push(&mut t.model);
            }
        }
        let s = &mut self.sounds;
        out.extend(
            [
                &mut s.lift,
                &mut s.put,
                &mut s.play,
                &mut s.win,
                &mut s.lose,
                &mut s.capture,
                &mut s.roll,
                &mut s.rise,
                &mut s.taken,
                &mut s.fight,
                &mut s.passes,
                &mut s.fails,
                &mut s.moves,
            ]
            .into_iter()
            .flatten(),
        );
        for badge in self.badges.values_mut() {
            let s = &mut badge.sounds;
            out.extend([&mut s.arrives, &mut s.taken].into_iter().flatten());
        }
        if let Some(g) = &mut self.grid {
            out.extend(g.pictures.values_mut());
            out.extend(&mut g.covered);
        }
        if let Some(p) = &mut self.action_panel {
            for i in &mut p.icons {
                out.extend(&mut i.picture);
                out.extend(i.stays.iter_mut().filter_map(|s| s.picture.as_mut()));
            }
            out.extend(p.pictures.values_mut());
            out.extend(p.marks.values_mut());
            if let Some(bar) = &mut p.bar {
                out.extend(bar.files_mut());
            }
        }
        if let Some(b) = &mut self.battle {
            out.extend(b.pictures.values_mut());
            if let Some(flag) = &mut b.flag {
                out.extend(flag.pictures.values_mut().chain(&mut flag.sound));
            }
        }
        out.extend(self.waiting.iter_mut().map(|w| &mut w.picture));
        out.extend(self.dazed.iter_mut().filter_map(|d| d.sound.as_mut()));
        if let Some(rite) = &mut self.rite {
            let sounds = [&mut rite.sounds.gathers, &mut rite.sounds.breaks];
            out.extend(sounds.into_iter().flatten());
        }
        if let Some(scourge) = &mut self.scourge {
            let s = &mut scourge.sounds;
            let sounds = [&mut s.tears, &mut s.burns, &mut s.shuts];
            out.extend(sounds.into_iter().flatten());
        }
        if let Some(b) = &mut self.banner {
            out.extend(b.art.iter_mut().flat_map(|a| a.files_mut()));
            out.extend(b.end.iter_mut().flat_map(|e| e.files_mut()));
        }
        if let Some(s) = &mut self.status {
            out.extend(s.files_mut());
        }
        let other = self.board.other.as_mut().map(|o| &mut o.areas);
        for areas in self.board.areas.iter_mut().chain(other) {
            out.extend(areas.layers.iter_mut().filter_map(|l| l.icon.as_mut()));
            out.extend(areas.pieces.iter_mut().filter_map(|p| p.icon.as_mut()));
            out.extend(areas.ice.as_mut().and_then(|i| i.sound.as_mut()));
            if let Some(pit) = &mut areas.pit {
                out.extend(pit.sound.as_mut());
                out.extend(pit.strike.iter_mut().flat_map(|s| s.sounds.files_mut()));
            }
            out.extend(areas.landmarks.values_mut().map(|l| &mut l.model));
            out.extend(areas.globe.as_mut().map(|g| &mut g.model));
        }
        for m in self.materials.values_mut() {
            out.extend(
                [&mut m.albedo, &mut m.normal, &mut m.arm, &mut m.waves]
                    .into_iter()
                    .flatten(),
            );
        }
        out
    }

    /// What is wrong with it: names of materials it does not define, and files the client does
    /// not have.
    pub fn problems(&self) -> Vec<String> {
        let mut out = self.environment.problems(&self.pieces);
        out.extend(self.play.problems(&self.badges));
        if let Some(panel) = &self.action_panel {
            out.extend(panel.problems());
        }
        if let Some(battle) = &self.battle {
            out.extend(battle.problems());
            if let Some(flag) = &battle.flag {
                out.extend(flag.problems(&self.pieces));
            }
            if let Some(phase) = &battle.banner {
                let art = self.banner.as_ref().and_then(|b| b.art.as_ref());
                if !art.is_some_and(|a| a.scenes.contains_key(phase)) {
                    out.push(format!("battle: no banner's scene \"{phase}\""));
                }
            }
        }
        if let Some(dazed) = &self.dazed {
            out.extend(dazed.problems());
        }
        if let Some(rite) = &self.rite {
            out.extend(rite.problems());
        }
        if let Some(scourge) = &self.scourge {
            out.extend(scourge.problems());
        }
        if let Some(waiting) = &self.waiting {
            out.extend(waiting.problems());
        }
        if let Some(banner) = &self.banner {
            out.extend(banner.problems());
        }
        if let Some(status) = &self.status {
            out.extend(status.problems());
        }
        if let Some(supply) = &self.supply
            && supply.counter.is_some() != supply.take.is_some()
        {
            out.push("supply: a counter and the choice that takes one, or neither".into());
        }
        for (word, seat) in &self.seats {
            for name in [&seat.pieces, &seat.goal]
                .into_iter()
                .flatten()
                .chain(seat.parts.values())
            {
                if !self.materials.contains_key(name) {
                    out.push(format!("seat {word}: no material {name}"));
                }
            }
            for part in seat.parts.keys() {
                let has = |piece: &PieceLook| {
                    piece.sides.is_empty()
                        && assets::model_parts(&piece.model)
                            .iter()
                            .skip(1)
                            .any(|p| p == part)
                };
                if !self.pieces.values().any(has) {
                    out.push(format!("seat {word}: no piece's model has a part {part}"));
                }
            }
        }
        for (name, material) in &self.materials {
            out.extend(
                material
                    .problems()
                    .into_iter()
                    .map(|p| format!("{name}: {p}")),
            );
        }
        for (id, piece) in &self.pieces {
            if !assets::exists(&piece.model) {
                out.push(format!("piece {id}: no model {}", piece.model));
            }
            if let Some(name) = &piece.material
                && !self.materials.contains_key(name)
            {
                out.push(format!("piece {id}: no material {name}"));
            }
            if piece.die && piece.model != crate::props::DIE {
                out.push(format!(
                    "piece {id}: a die, but its model is not {}",
                    crate::props::DIE
                ));
            }
            if piece.die && !piece.sides.is_empty() {
                out.push(format!("piece {id}: a die and sides"));
            }
            if let Some(rests) = piece.rests_at {
                let height = assets::model_span(&piece.model).map(|(low, high)| high - low);
                if !(rests >= 0.0 && height.is_none_or(|h| rests <= h)) {
                    out.push(format!(
                        "piece {id}: rests_at {rests} is not between its foot and its top"
                    ));
                }
            }
            if let Some(size) = piece.size
                && !(size.is_finite() && SIZES.contains(&size))
            {
                out.push(format!(
                    "piece {id}: size {size} is not a number from {} to {}",
                    SIZES.start(),
                    SIZES.end()
                ));
            }
            out.extend(
                sides_problems(piece, &self.materials)
                    .into_iter()
                    .chain(parts_problems(piece, &self.materials))
                    .chain(crate::rig::clip_problems(
                        &piece.model,
                        &piece.clips,
                        piece.die,
                    ))
                    .chain(piece.outline.iter().flat_map(|o| o.problems()))
                    .chain(sea_problems(piece))
                    .chain(blizzard_problems(piece))
                    .chain(icebound_problems(piece))
                    .chain(umbra_problems(piece))
                    .chain(mire_problems(piece, &self.materials))
                    .chain(masque_or_abyss_problems(piece, &self.materials))
                    .chain(breach_problems(piece, &self.materials))
                    .chain(spring_problems(piece))
                    .chain(depths_problems(piece))
                    .chain(heard_problems(piece))
                    .map(|p| format!("piece {id}: {p}")),
            );
        }
        for (id, picture) in &self.card.pictures {
            if !assets::exists(picture) {
                out.push(format!("card of {id}: no picture {picture}"));
            }
            if !holds_for(id, |id| self.games.iter().any(|g| g == id)) {
                out.push(format!("card of {id}: not one of this file's games"));
            }
        }
        if let Some(bowls) = &self.bowls {
            for file in [&bowls.model, &bowls.stones] {
                if !assets::exists(file) {
                    out.push(format!("bowls: no model {file}"));
                }
            }
            if !self.materials.contains_key(&bowls.material) {
                out.push(format!("bowls: no material {}", bowls.material));
            }
        }
        for name in self
            .board
            .squares
            .iter()
            .flatten()
            .chain(&self.board.border)
            .chain(&self.board.material)
            .chain(self.board.regions.values())
        {
            if !self.materials.contains_key(name) {
                out.push(format!("board: no material {name}"));
            }
        }
        if let Some(f) = &self.fences {
            for file in [&f.model, &f.bowl, &f.heap] {
                if !assets::exists(file) {
                    out.push(format!("fences: no model {file}"));
                }
            }
            for name in [&f.material, &f.bowl_material] {
                if !self.materials.contains_key(name) {
                    out.push(format!("fences: no material {name}"));
                }
            }
        }
        if let Some(b) = &self.bag {
            if !assets::exists(&b.model) {
                out.push(format!("bag: no model {}", b.model));
            }
            for name in [&b.material, &b.cord] {
                if !self.materials.contains_key(name) {
                    out.push(format!("bag: no material {name}"));
                }
            }
            if !(1..=8).contains(&b.hold()) {
                out.push("bag: a seat holds from 1 to 8 of a kind".into());
            }
            if let Some(t) = &b.tray {
                out.extend(t.problems(&self.materials));
            }
        }
        if let Some(name) = &self.trays.material
            && !self.materials.contains_key(name)
        {
            out.push(format!("trays: no material {name}"));
        }
        if self.trays.size.is_some_and(|s| !(0.2..=1.5).contains(&s)) {
            out.push("trays: a size from 0.2 to 1.5".into());
        }
        let sounds = &self.sounds;
        for file in [
            &sounds.lift,
            &sounds.put,
            &sounds.play,
            &sounds.win,
            &sounds.lose,
            &sounds.capture,
            &sounds.roll,
            &sounds.rise,
            &sounds.taken,
            &sounds.fight,
            &sounds.passes,
            &sounds.fails,
            &sounds.moves,
        ]
        .into_iter()
        .flatten()
        {
            if !assets::exists(file) {
                out.push(format!("sounds: no file {file}"));
            }
        }
        if let Some(id) = &self.aimed
            && !self.pieces.contains_key(id)
        {
            out.push(format!("aimed: no piece {id}"));
        }
        for (id, piece) in &self.pieces {
            if let Some(left) = &piece.leaves
                && (!self.pieces.contains_key(left) || left == id)
            {
                out.push(format!("piece {id}: leaves no other piece {left}"));
            }
        }
        if let Some(score) = &self.score
            && !self.pieces.contains_key(&score.piece)
        {
            out.push(format!("score: no piece {}", score.piece));
        }
        for (game, marks) in &self.board.marks {
            for name in marks.iter().flat_map(|m| m.material.iter().chain(&m.ring)) {
                if !self.materials.contains_key(name) {
                    out.push(format!("board: a mark of {game}: no material {name}"));
                }
            }
        }
        if self
            .board
            .margin
            .is_some_and(|m| !(0.5..=MARGIN_MOST).contains(&m))
        {
            out.push(format!("board: a margin from 0.5 to {MARGIN_MOST}"));
        }
        if self
            .board
            .round
            .is_some_and(|r| !(0.0..=ROUND_MOST).contains(&r))
        {
            out.push(format!("board: round from 0 to {ROUND_MOST}"));
        }
        if let Some(emblems) = &self.emblems {
            out.extend(emblems.problems(&self.pieces));
        }
        if let Some(first) = &self.first {
            out.extend(first.problems(&self.pieces, self.emblems.is_some()));
        }
        if let Some(tallies) = &self.tallies {
            out.extend(tallies.problems(&self.pieces, self.emblems.is_some()));
        }
        if let Some(wheels) = &self.wheels {
            out.extend(wheels.problems(&self.pieces, self.emblems.as_ref()));
        }
        if let Some(tray) = &self.action_tray {
            out.extend(tray.problems(&self.pieces));
        }
        if let Some(slates) = &self.slates {
            out.extend(slates.problems(&self.pieces, self.emblems.is_some()));
        }
        if let Some(captives) = &self.captives {
            out.extend(captives.problems(self.emblems.is_some()));
        }
        if let Some(pool) = &self.pool {
            out.extend(pool.problems(&self.pieces, self.emblems.is_some()));
        }
        if let Some(track) = &self.track {
            out.extend(track.problems(&self.pieces));
        }
        out.extend(areas_problems(&self.board, &self.materials));
        match self.board.crowd_least {
            Some(_) if self.board.gather != Gather::Crowd => {
                out.push("board: crowd_least, and not gather = \"crowd\"".into());
            }
            Some(least) if !crate::crowd::LEASTS.contains(&least) => {
                out.push(format!(
                    "board: crowd_least from {} to {}",
                    crate::crowd::LEASTS.start(),
                    crate::crowd::LEASTS.end()
                ));
            }
            _ => {}
        }
        if let Some(boards) = &self.seat_boards {
            use crate::seat_boards::{LINE_MOST, LINES, SIZES};
            if boards
                .size
                .is_some_and(|size| !size.iter().all(|v| SIZES.contains(v)))
            {
                out.push(format!(
                    "seat_boards: a size from {} to {} metres each way",
                    SIZES.start(),
                    SIZES.end()
                ));
            }
            if let Some(name) = &boards.material
                && !self.materials.contains_key(name)
            {
                out.push(format!("seat_boards: no material {name}"));
            }
            if boards.lines.len() > LINES
                || boards.lines.iter().any(|l| l.chars().count() > LINE_MOST)
            {
                out.push(format!(
                    "seat_boards: {LINES} lines at the most, each of {LINE_MOST} characters at \
                     the most"
                ));
            }
        }
        for (key, tint) in &self.tints {
            match (&tint.piece, &tint.stamp) {
                (Some(id), None) if !self.pieces.contains_key(id) => {
                    out.push(format!("tint {key}: no piece {id}"));
                }
                (None, Some(name)) if !self.materials.contains_key(name) => {
                    out.push(format!("tint {key}: no material {name}"));
                }
                (Some(_), Some(_)) => {
                    out.push(format!("tint {key}: a piece or a stamp"));
                }
                (None, None) if tint.glow.is_none() => {
                    out.push(format!("tint {key}: a piece, a stamp or a glow"));
                }
                _ => {}
            }
            if tint.size.is_some_and(|s| !(0.05..=1.0).contains(&s)) {
                out.push(format!("tint {key}: a size from 0.05 to 1"));
            }
            if tint
                .glow
                .is_some_and(|g| g.iter().any(|c| !(0.0..=1.0).contains(c)) || g == [0.0; 3])
            {
                out.push(format!(
                    "tint {key}: a glow of three numbers from 0 to 1, not black"
                ));
            }
        }
        for (key, badge) in &self.badges {
            for piece in std::iter::once(&badge.piece).chain(badge.pieces.values()) {
                if !self.pieces.contains_key(piece) {
                    out.push(format!("badge {key}: no piece {piece}"));
                }
            }
            if let Some(under) = &badge.covers
                && (under == key || self.badges.get(under).is_none_or(|b| b.covers.is_some()))
            {
                out.push(format!(
                    "badge {key}: covers {under}, which is no badge it can cover"
                ));
            }
            for (cell, place) in &badge.at {
                let on = self.board.areas().is_some_and(|a| {
                    a.at.contains_key(cell)
                        && place
                            .iter()
                            .zip(&a.canvas)
                            .all(|(v, most)| (0.0..=*most).contains(v))
                });
                if !on || badge.covers.is_some() {
                    out.push(format!(
                        "badge {key}: at a point of {cell}, which is no area of the picture's \
                         with room for it"
                    ));
                }
            }
            for (cell, says) in badge.labels.iter().filter(|(_, s)| !crate::tags::sound(s)) {
                out.push(format!(
                    "badge {key}: the label of {cell} is not a few figures, small letters and \
                     dashes: {says}"
                ));
            }
            for file in badge.sounds.files().filter(|f| !assets::exists(f)) {
                out.push(format!("badge {key}: no sound {file}"));
            }
        }
        if let Some(tiles) = &self.move_tiles {
            for name in [&tiles.material, &tiles.ink, &tiles.piece_ink]
                .into_iter()
                .flatten()
            {
                if !self.materials.contains_key(name) {
                    out.push(format!("move tiles: no material {name}"));
                }
            }
        }
        if let Some(grid) = &self.grid {
            for (icon, file) in grid
                .pictures
                .iter()
                .map(|(i, f)| (i.as_str(), f))
                .chain(grid.covered.iter().map(|f| ("a covered box", f)))
            {
                if !assets::exists(file) {
                    out.push(format!("grid: no picture {file} for {icon}"));
                }
            }
            for name in [&grid.material, &grid.rim].into_iter().flatten() {
                if !self.materials.contains_key(name) {
                    out.push(format!("grid: no material {name}"));
                }
            }
            if grid.box_size.is_some_and(|b| !(0.01..=0.1).contains(&b)) {
                out.push("grid: a box from 0.01 to 0.1".into());
            }
        }
        if let Some(markers) = &self.markers {
            for (word, id) in &markers.pieces {
                if !self.pieces.contains_key(id) {
                    out.push(format!("markers: no piece {id} for {word}"));
                }
            }
            for name in [
                Some(&markers.material),
                markers.on.as_ref(),
                markers.off.as_ref(),
                markers.ring.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if !self.materials.contains_key(name) {
                    out.push(format!("markers: no material {name}"));
                }
            }
            if markers.sides.is_some() && (markers.on.is_none() || markers.off.is_none()) {
                out.push("markers: sides, and not what each side's are made of".into());
            }
            if markers.ringed.is_some() != markers.ring.is_some() {
                out.push("markers: a ring's seat and its material, or neither".into());
            }
            if markers.small.is_some_and(|s| !(0.1..=1.0).contains(&s)) {
                out.push("markers: a small size from 0.1 to 1".into());
            }
            if markers.size.is_some_and(|s| !(0.5..=3.0).contains(&s)) {
                out.push("markers: a size from 0.5 to 3".into());
            }
        }
        if let Some(cards) = &self.cards {
            for (zone, pile) in &cards.piles {
                if let Some(other) = &pile.unless
                    && !cards.piles.contains_key(other)
                {
                    out.push(format!("cards: pile {zone} waits for no pile {other}"));
                }
            }
        }
        if self.games.is_empty() {
            out.push("for no game".into());
        }
        out
    }

    pub fn material(&self, name: Option<&String>) -> Option<&MaterialSpec> {
        name.and_then(|n| self.materials.get(n))
    }

    /// What a part of a piece's model after its first is made of, on the piece of the seat
    /// with this color word: the piece's own for it (`PieceLook::parts`), else the seat's
    /// (`SeatLook::parts`). None when neither says: it is of the piece's own material.
    pub fn part_material(
        &self,
        piece: &PieceLook,
        word: &str,
        part: &str,
    ) -> Option<&MaterialSpec> {
        let seats = || self.seats.get(word)?.parts.get(part);
        self.material(piece.parts.get(part).or_else(seats))
    }
}

/// The game this one was made from with setup options, when its id says it was. Such a game's
/// id is its base's, `~`, and a word for what was chosen (`g~x`; Bingle's ADR 0028), cut where
/// the server cuts it, at the first `~`, with something on both sides. The id is all that says
/// so: the game's `family` is its base's own family where the base has one.
pub fn made_from(id: &str) -> Option<&str> {
    let (base, choice) = id.split_once('~')?;
    (!base.is_empty() && !choice.is_empty()).then_some(base)
}

/// What is said of a game by its id: of the id whole, else of the game it was made from with
/// setup options (`made_from`). **The one place a look's game id is matched to a game's**:
/// which look is a game's, what a table of a look keyed by game id gives it, and whether a
/// private game's look is on hand, all ask here, so a look for `g` holds for `g~x` unless
/// something names `g~x` whole.
pub fn said_of<T>(id: &str, said: impl Fn(&str) -> Option<T>) -> Option<T> {
    said(id).or_else(|| said(made_from(id)?))
}

/// Whether something holds for a game by its id, or else for the game it was made from
/// (`said_of`).
pub fn holds_for(id: &str, holds: impl Fn(&str) -> bool) -> bool {
    said_of(id, |id| holds(id).then_some(())).is_some()
}

/// Only the games an appearance file is for.
#[derive(Deserialize)]
struct Games {
    #[serde(default)]
    games: Vec<String>,
}

/// Every appearance the client has.
#[derive(Resource, Debug, Default)]
pub struct Appearances(pub Vec<Appearance>);

impl Appearances {
    /// The files compiled into the client.
    #[cfg(test)]
    pub fn built_in() -> Self {
        Self::read(assets::FILES.iter().copied(), |_| false)
    }

    /// The files compiled into the client and the private folder's.
    pub fn all() -> Self {
        Self::read(assets::all(), assets::is_private)
    }

    /// The appearance files of these. One that cannot be read is left out, and logged.
    fn read<'a>(
        files: impl Iterator<Item = (&'a str, &'a [u8])>,
        private: impl Fn(&str) -> bool,
    ) -> Self {
        let mut out = Vec::new();
        for (file, bytes) in files {
            if !file.starts_with("appearance/") {
                continue;
            }
            let parsed = std::str::from_utf8(bytes)
                .map_err(|_| "not UTF-8".to_string())
                .and_then(Appearance::parse);
            match parsed {
                Ok(mut a) => {
                    for problem in a.problems() {
                        warn!("{file}: {problem}");
                    }
                    a.private = private(file);
                    out.push(a);
                }
                Err(e) => error!("{file}: {e}"),
            }
        }
        Appearances(out)
    }

    /// The games the private folder has a look for, by id, as its files name them: whether
    /// one is for a game is `holds_for`'s to say, as `session::hides` asks.
    pub fn private_games(&self) -> std::collections::HashSet<String> {
        self.0
            .iter()
            .filter(|a| a.private)
            .flat_map(|a| a.games.iter().cloned())
            .collect()
    }

    /// A game's look: the one that names its id, else the one that names the game it was made
    /// from with setup options (`said_of`).
    pub fn for_game(&self, id: &str) -> Option<&Appearance> {
        said_of(id, |id| {
            self.0.iter().find(|a| a.games.iter().any(|g| g == id))
        })
    }

    /// The file of the picture of a game's piece of a color (`PieceLook::picture`), if its look
    /// has one.
    pub fn piece_picture(&self, game: &str, piece: &str, color: &str) -> Option<&str> {
        let look = self.for_game(game)?.pieces.get(piece)?;
        look.pictures
            .get(color)
            .or(look.picture.as_ref())
            .map(String::as_str)
    }

    /// The file of the picture on this game's card, if it has one.
    pub fn card_picture(&self, id: &str) -> Option<&str> {
        let pictures = &self.for_game(id)?.card.pictures;
        said_of(id, |id| pictures.get(id)).map(String::as_str)
    }

    /// The paint a seat of a game is shown in: its appearance's, or the standard look's.
    pub fn seat_paint(&self, game: &str, color: &str, seat: u32) -> Color {
        seat_paint(self.for_game(game), color, seat)
    }

    /// The paint of each color a seat of a game plays, in the order it plays them: what is
    /// shown beside the seat's name, a dot for each (Bingle's ADR 0154).
    pub fn seat_paints(&self, game: &str, seat: &SeatDef) -> Vec<Color> {
        seat.played()
            .map(|color| self.seat_paint(game, color, seat.seat))
            .collect()
    }
}

/// The paint a seat whose color is `color` is shown in, with this look (if the game has one):
/// the look's, or the standard look's (`look::seat_paint`). With `look.rs`, the one place a
/// color becomes paint (Bingle's ADR 0154).
pub fn seat_paint(look: Option<&Appearance>, color: &str, seat: u32) -> Color {
    look.and_then(|a| a.seats.get(color)?.paint).map_or_else(
        || look::seat_paint(color, seat),
        |[r, g, b]| Color::srgb(r, g, b),
    )
}

pub struct AppearancePlugin;

impl Plugin for AppearancePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Appearances::all());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_picture_frames_the_board_unless_the_look_says_its_pieces() {
        let card = |text: &str| Appearance::parse(text).unwrap().card.frame;
        assert_eq!(card("games = [\"t\"]"), CardFrame::Board);
        assert_eq!(
            card("format = 27\ngames = [\"t\"]\n[card]\nframe = \"pieces\"\n"),
            CardFrame::Pieces
        );
        assert!(Appearance::parse("games = [\"t\"]\n[card]\nframe = \"stones\"\n").is_err());
    }

    #[test]
    fn every_built_in_appearance_reads_and_names_only_what_it_has() {
        let mut count = 0;
        for (file, _) in assets::FILES
            .iter()
            .filter(|(f, _)| f.starts_with("appearance/"))
        {
            let a = Appearance::parse(assets::text(file).unwrap())
                .unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(a.problems().is_empty(), "{file}: {:?}", a.problems());
            count += 1;
        }
        assert_eq!(Appearances::built_in().0.len(), count);
    }

    #[test]
    fn every_card_game_is_shuffled_and_dealt_unless_its_look_turns_one_off() {
        let plain = Appearance::parse("games = [\"t\"]").unwrap().dealing;
        assert_eq!((plain.deck, plain.shuffle, plain.deal), (None, true, true));
        let own =
            Appearance::parse("games = [\"t\"]\n[dealing]\ndeck = \"gone\"\nshuffle = false\n")
                .unwrap()
                .dealing;
        assert_eq!(
            (own.deck.as_deref(), own.shuffle, own.deal),
            (Some("gone"), false, true)
        );
        assert!(Appearance::parse("[dealing]\ncut = true\n").is_err());
    }

    #[test]
    fn a_part_of_a_pieces_own_is_one_of_its_models_after_the_first_in_a_material_it_has() {
        let look = |parts: &str| {
            Appearance::parse(&format!(
                "games = [\"t\"]\n[pieces.die]\nmodel = \"models/die.glb\"\nparts = {{ {parts} }}\n\
                 [materials.ink]\ntint = [0.1, 0.1, 0.1]\n"
            ))
            .unwrap()
            .problems()
        };
        assert!(
            look("pips = \"ink\"").is_empty(),
            "{:?}",
            look("pips = \"ink\"")
        );
        let first = look("body = \"ink\"");
        assert!(first.iter().any(|p| p.contains("part body")), "{first:?}");
        let none = look("handle = \"ink\"");
        assert!(none.iter().any(|p| p.contains("part handle")), "{none:?}");
        let unmade = look("pips = \"paint\"");
        assert!(
            unmade.iter().any(|p| p.contains("no material paint")),
            "{unmade:?}"
        );
    }

    #[test]
    fn a_seats_part_is_one_some_pieces_model_has_and_a_pieces_own_comes_before_it() {
        let look = |seats: &str, own: &str| {
            Appearance::parse(&format!(
                "games = [\"t\"]\n[pieces.ring]\nmodel = \"models/ring.glb\"\n{own}\n\
                 [pieces.disc]\nmodel = \"models/disc.glb\"\n\
                 sides = {{ light = \"gold\", dark = \"silver\" }}\n\
                 [seats.black]\npieces = \"silver\"\n{seats}\n\
                 [seats.white]\npieces = \"gold\"\n\
                 [materials.gold]\ntint = [1.0, 0.8, 0.4]\nmetallic = 1.0\n\
                 [materials.silver]\ntint = [0.9, 0.9, 0.9]\nmetallic = 1.0\n"
            ))
            .unwrap()
        };
        let a = look("parts = { trim = \"gold\" }", "");
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        assert_eq!(a.materials["gold"].metallic, Some(1.0));
        let ring = &a.pieces["ring"];
        // The seat's own for the part; a seat that gives none has the piece's own material.
        assert_eq!(
            a.part_material(ring, "black", "trim"),
            a.materials.get("gold")
        );
        assert_eq!(a.part_material(ring, "white", "trim"), None);
        // What the piece's look gives a part is every seat's.
        let b = look(
            "parts = { trim = \"gold\" }",
            "parts = { trim = \"silver\" }",
        );
        assert!(b.problems().is_empty(), "{:?}", b.problems());
        let ring = &b.pieces["ring"];
        for word in ["black", "white"] {
            assert_eq!(
                b.part_material(ring, word, "trim"),
                b.materials.get("silver")
            );
        }
        // A part no piece's model has after its first (a piece of two sides has none to give),
        // and a material the file does not have.
        for (part, said) in [
            ("rim", "a part rim"),
            ("piece", "a part piece"),
            ("dark", "a part dark"),
        ] {
            let problems = look(&format!("parts = {{ {part} = \"gold\" }}"), "").problems();
            assert!(problems.iter().any(|p| p.contains(said)), "{problems:?}");
        }
        let unmade = look("parts = { trim = \"brass\" }", "").problems();
        assert!(
            unmade.iter().any(|p| p.contains("no material brass")),
            "{unmade:?}"
        );
    }

    /// The private folder's looks, when the variable names one (as the private overlay's CI
    /// does): each reads, and names only what the client and the folder have.
    #[test]
    fn the_private_folders_appearances_read_and_name_only_what_they_have() {
        let Some(dir) = std::env::var_os(assets::PRIVATE_DIR_VAR).filter(|v| !v.is_empty()) else {
            return;
        };
        let (files, problems) = assets::read_private(std::path::Path::new(&dir)).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        assets::use_private(files);
        let mut count = 0;
        for (file, bytes) in assets::all() {
            if !(assets::is_private(file) && file.starts_with("appearance/")) {
                continue;
            }
            let a = Appearance::parse(std::str::from_utf8(bytes).unwrap())
                .unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(a.problems().is_empty(), "{file}: {:?}", a.problems());
            count += 1;
        }
        assert!(count > 0, "the private folder has no appearance files");
    }

    #[test]
    fn what_stands_on_a_piece_rests_between_its_foot_and_its_top() {
        let (low, high) = assets::model_span("models/ring.glb").unwrap();
        let look = |rests: f32| {
            Appearance::parse(&format!(
                "format = {FORMAT}\ngames = [\"t\"]\n[pieces.cup]\n\
                 model = \"models/ring.glb\"\nrests_at = {rests}"
            ))
            .unwrap()
        };
        let half = (high - low) / 2.0;
        assert_eq!(look(half).pieces["cup"].rests_at, Some(half));
        assert!(look(half).problems().is_empty());
        assert!(look(0.0).problems().is_empty(), "on its foot");
        for wrong in [-0.001, high - low + 0.001] {
            let problems = look(wrong).problems();
            assert!(
                problems.len() == 1 && problems[0].contains("rests_at"),
                "{wrong}: {problems:?}"
            );
        }
    }

    #[test]
    fn a_piece_is_as_large_as_its_look_says_within_what_a_look_may_say() {
        let look = |size: &str| {
            Appearance::parse(&format!(
                "format = {FORMAT}\ngames = [\"t\"]\n[pieces.big]\n\
                 model = \"models/ring.glb\"\n{size}"
            ))
            .unwrap()
        };
        let plain = look("");
        assert_eq!(plain.pieces["big"].size, None);
        assert_eq!(plain.pieces["big"].scale(), 1.0, "as its model is");
        for right in [0.3, 1.0, 1.4, 3.0] {
            let said = look(&format!("size = {right}"));
            assert_eq!(said.pieces["big"].scale(), right);
            assert!(said.problems().is_empty(), "{right}: {:?}", said.problems());
        }
        // Out of range, or no number: a problem of the look, and never drawn so.
        for (wrong, drawn) in [
            ("0.29", 0.3),
            ("0.0", 0.3),
            ("-1.0", 0.3),
            ("3.01", 3.0),
            ("inf", 1.0),
            ("-inf", 1.0),
            ("nan", 1.0),
        ] {
            let said = look(&format!("size = {wrong}"));
            let problems = said.problems();
            assert!(
                problems.len() == 1 && problems[0].contains("piece big: size"),
                "{wrong}: {problems:?}"
            );
            assert_eq!(said.pieces["big"].scale(), drawn, "{wrong}");
        }
        // A whole number is a number too.
        assert_eq!(look("size = 2").pieces["big"].scale(), 2.0);
        // Where what stands on it rests is said of the model, whatever its size.
        let cup = look("size = 2.0\nrests_at = 0.001");
        assert!(cup.problems().is_empty(), "{:?}", cup.problems());
    }

    #[test]
    fn a_piece_may_ask_for_a_line_round_it_from_format_12() {
        let look = |line: &str| {
            Appearance::parse(&format!(
                "format = 12\ngames = [\"chess\"]\n[pieces.knight]\nmodel = \"models/chess/knight.glb\"\n{line}"
            ))
        };
        let inked = look("outline = { width = 0.0004, color = [0.02, 0.02, 0.025] }").unwrap();
        assert!(inked.problems().is_empty(), "{:?}", inked.problems());
        let line = inked.pieces["knight"].outline.expect("its line");
        assert_eq!((line.width, line.color), (0.0004, [0.02, 0.02, 0.025]));
        // None without the key, as every look before format 12.
        assert!(look("").unwrap().pieces["knight"].outline.is_none());
        // Too wide, and a color out of range: said of the piece.
        let wrong = look("outline = { width = 0.02, color = [2.0, 0.0, 0.0] }").unwrap();
        let problems = wrong.problems();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems
                .iter()
                .all(|p| p.starts_with("piece knight: outline"))
        );
        // A key the line has not is refused, as anywhere in the file.
        assert!(look("outline = { width = 0.0004, color = [0, 0, 0], glow = 1 }").is_err());
    }

    #[test]
    fn a_picture_may_lie_sunk_below_the_boards_top_as_far_as_leaves_a_floor() {
        let flat = Appearance::parse(crate::areas::MADE_UP).unwrap();
        assert_eq!(flat.board.areas().unwrap().sunk, 0.0);
        let sunk = |depth: &str| {
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "canvas = [8, 8]",
                &format!("canvas = [8, 8]\nsunk = {depth}"),
            ))
            .unwrap()
        };
        let inch = sunk("0.025");
        assert_eq!(inch.board.areas().unwrap().sunk, 0.025);
        assert!(inch.problems().is_empty(), "{:?}", inch.problems());
        for wrong in ["0.03", "-0.001"] {
            assert_eq!(
                sunk(wrong).problems(),
                [format!(
                    "board: a picture sunk from 0 to {SUNK_MOST} metres"
                )]
            );
        }
    }

    #[test]
    fn a_picture_boards_areas_may_have_heights_of_their_own_and_sides_of_a_material_of_the_looks() {
        let raised = |said: &str| {
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                &format!("[board.areas.relief]\n{said}\n\n[board.areas.at.hook]"),
            ))
            .unwrap()
        };
        let look = raised(
            "sides = \"slate\"\nheights = { hook = 0.01, isles = 0.004 }\nothers = { isles = \"map\" }",
        );
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let areas = look.board.areas().unwrap();
        assert_eq!(
            ["hook", "isles", "nowhere"].map(|id| areas.height(id)),
            [0.01, 0.004, 0.0]
        );
        assert_eq!(
            raised("sides = \"rock\"\nheights = { hook = 0.03, shoal = 0.01 }\nothers = { isles = \"map\" }")
                .problems(),
            [
                format!("board: area hook stands higher than 0 and at most {RELIEF_MOST} metres"),
                "board: a height for shoal, which has no area".into(),
                "board: sides for isles, which has no height".into(),
                "board: the sides of areas: no material rock".into(),
            ]
        );
        // One that may ice over or burn away has its height too (format 87).
        let iced = raised(
            "sides = \"slate\"\nheights = { hook = 0.01 }\n\n[board.areas.ice]\nbadge = \"frozen\"\n\
             areas = [\"hook\"]\n\n[board.areas.pit]\nbadge = \"burnt\"",
        );
        assert!(iced.problems().is_empty(), "{:?}", iced.problems());
    }

    #[test]
    fn a_picture_board_may_have_a_building_on_it_in_an_area_its_parts_of_the_looks_materials() {
        let with = |said: &str| {
            Appearance::parse(&format!(
                "{}\n[materials.heart]\nshading = \"engine\"\nglow = [0.4, 0.1, 1.2]\n\
                 [board.areas.landmarks.tower]\n{said}",
                crate::areas::MADE_UP
            ))
            .unwrap()
        };
        let parts = assets::model_parts("models/card.glb");
        let made = |of: &str| -> String {
            let each = parts.iter().map(|p| format!("{p} = \"{of}\""));
            format!("parts = {{ {} }}", each.collect::<Vec<_>>().join(", "))
        };
        let look = with(&format!(
            "area = \"hook\"\nat = [1, 3]\nmodel = \"models/card.glb\"\n{}\nturn = 30\n\
             light = {{ color = [0.6, 0.3, 1.0], lumens = 40, high = 0.03, reach = 0.15 }}",
            made("heart")
        ));
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert!(look.materials["heart"].runs() && look.materials["heart"].alight());
        let mut look = look;
        assert!(look.files_mut().iter().any(|f| *f == "models/card.glb"));
        // In the notch of the L, of a stuff the look does not have, as large as the table, blinding.
        let wrong = with(&format!(
            "area = \"hook\"\nat = [3, 3]\nmodel = \"models/card.glb\"\n{}\nsize = 9\n\
             light = {{ color = [1, 1, 1], lumens = 9000, high = 0.03, reach = 0.15 }}",
            made("brick")
        ));
        let problems = wrong.problems();
        for want in [
            "it does not stand in hook",
            "no material brick",
            "size 9 is not",
            "a light of at most",
        ] {
            let said = format!("landmark tower: {want}");
            assert!(
                problems.iter().any(|p| p.starts_with(&said)),
                "{want}: {problems:?}"
            );
        }
        let nowhere =
            with("area = \"shoal\"\nat = [1, 1]\nmodel = \"models/none.glb\"\nparts = {}");
        assert_eq!(
            nowhere.problems(),
            [
                "landmark tower: no area shoal",
                "landmark tower: no model models/none.glb"
            ]
        );
    }

    #[test]
    fn a_picture_board_may_lay_its_areas_otherwise_on_a_picture_of_its_own() {
        let laid = |label: &str, areas: &str| {
            let text = format!(
                "{}\n[board.other]\nlabel = \"{label}\"\n[board.other.areas]\npicture = \"map\"\n\
                 size = [0.8, 0.4]\ncanvas = [8, 4]\nlayers = [{{ material = \"slate\", \
                 label = \"Words\", icon = \"words.png\" }}]\n{areas}",
                crate::areas::MADE_UP
            );
            Appearance::parse(&text).unwrap()
        };
        let at = |id: &str, x: f32| {
            let (left, right) = (x - 1.0, x + 1.0);
            format!(
                "[board.other.areas.at.{id}]\nstand = [{x}, 2]\n\
                 outline = [[[{left}, 1], [{right}, 1], [{right}, 3], [{left}, 3]]]\n"
            )
        };
        let all = [at("hook", 1.0), at("isles", 4.0), at("nowhere", 7.0)].concat();
        let mut look = laid("Hook First", &all);
        assert_eq!(
            look.board.areas().unwrap().canvas,
            [8.0, 8.0],
            "as it is printed, until the player asks"
        );
        assert!(!look.board.other_laid);
        look.board.other_laid = true;
        assert_eq!(look.board.areas().unwrap().canvas, [8.0, 4.0]);
        assert_eq!(look.board.areas().unwrap().at["isles"].stand, [4.0, 2.0]);
        // Its files are the look's.
        let files: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        assert!(files.contains(&"words.png".to_string()), "{files:?}");
        // It has a name, and every area of the first; what is wrong with it is said as its own.
        let wrong = laid(" ", &at("hook", 1.0)).problems();
        for said in [
            "board: another layout of no name",
            "board:   has no area isles",
            "board:   has no area nowhere",
        ] {
            assert!(wrong.contains(&said.to_string()), "{said}: {wrong:?}");
        }
        let alone = Appearance::parse(
            "format = 89\ngames = [\"t-map\"]\n[board.other]\nlabel = \"Hook First\"\n\
             [board.other.areas]\npicture = \"map\"\nsize = [1, 1]\ncanvas = [1, 1]\nat = {}\n",
        );
        assert_eq!(
            alone.unwrap().problems(),
            ["board: another layout, and no [board.areas]"]
        );
        let off = laid(
            "Hook First",
            &all.replace("stand = [4, 2]", "stand = [6, 2]"),
        );
        let wrong = off.problems();
        assert!(
            wrong
                .iter()
                .any(|p| p.starts_with("Hook First: area isles")),
            "{wrong:?}"
        );
    }

    #[test]
    fn a_picture_board_may_say_how_wide_its_lines_between_areas_are_in_its_own_units() {
        let unsaid = Appearance::parse(crate::areas::MADE_UP).unwrap();
        let areas = unsaid.board.areas().unwrap();
        assert_eq!((areas.line, areas.line_width()), (None, None));
        let line = |width: &str| {
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "canvas = [8, 8]",
                &format!("canvas = [8, 8]\nline = {width}"),
            ))
            .unwrap()
        };
        // The made-up picture lies 0.8 m across a canvas 8 wide: a line 0.015 of its units
        // wide is 1.5 mm on the table.
        let inked = line("0.015");
        assert!(inked.problems().is_empty(), "{:?}", inked.problems());
        let areas = inked.board.areas().unwrap();
        assert_eq!(areas.line, Some(0.015));
        assert!((areas.line_width().unwrap() - 0.0015).abs() < 1e-7);
        // Up to LINE_MOST (a tenth of the canvas's units here), and no wider; above nothing.
        assert!(line("0.09").problems().is_empty());
        for wrong in ["0.11", "0", "-0.015"] {
            let look = line(wrong);
            assert_eq!(look.board.areas().unwrap().line_width(), None, "{wrong}");
            assert_eq!(
                look.problems(),
                [format!(
                    "board: a line between areas above nothing and at most {LINE_MOST} metres \
                     wide as the picture lies"
                )],
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_picture_boards_areas_may_ice_over_where_the_look_says_and_by_a_badge_of_the_view() {
        let unsaid = Appearance::parse(crate::areas::MADE_UP).unwrap();
        assert_eq!(unsaid.board.areas().unwrap().ice, None);
        let iced = |said: &str| {
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                &format!("[board.areas.ice]\n{said}\n\n[board.areas.at.hook]"),
            ))
            .unwrap()
        };
        let look = iced("badge = \"frozen\"\nareas = [\"hook\", \"isles\"]");
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let ice = look.board.areas().unwrap().ice.clone().unwrap();
        assert_eq!((ice.badge.as_str(), ice.areas.len()), ("frozen", 2));
        // The made-up picture lies 0.8 m across a canvas 8 wide: 0.1 m to a unit.
        assert_eq!(ice.rim_metres(0.1), RIM);
        // It may be heard as it comes: a file of the client's, fetched as every other is.
        let mut heard = iced("badge = \"frozen\"\nsound = \"sounds/none.ogg\"");
        assert_eq!(heard.problems(), ["board: ice: no sound sounds/none.ogg"]);
        assert!(heard.files_mut().iter().any(|f| *f == "sounds/none.ogg"));
        let rimmed = iced("badge = \"frozen\"\nrim = 0.12");
        assert!(rimmed.problems().is_empty(), "{:?}", rimmed.problems());
        let ice = rimmed.board.areas().unwrap().ice.clone().unwrap();
        assert!((ice.rim_metres(0.1) - 0.012).abs() < 1e-7);
        assert!(ice.areas.is_empty(), "only those the view marks");
        // A badge, areas it has, a rim above nothing and at most RIM_MOST.
        assert_eq!(
            iced("badge = \" \"\nareas = [\"hook\", \"shoal\"]").problems(),
            [
                "board: ice with no badge".to_string(),
                "board: ice may come to shoal, which has no area".to_string()
            ]
        );
        for wrong in ["0", "-0.1", "0.31"] {
            assert_eq!(
                iced(&format!("badge = \"frozen\"\nrim = {wrong}")).problems(),
                [format!(
                    "board: ice's rim above nothing and at most {RIM_MOST} metres as the \
                     picture lies"
                )],
                "{wrong}"
            );
        }
        // A key it has not is refused, as anywhere in the file.
        assert!(
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                "[board.areas.ice]\nbadge = \"frozen\"\ncolor = \"blue\"\n\n[board.areas.at.hook]",
            ))
            .is_err()
        );
    }

    #[test]
    fn a_picture_boards_areas_may_be_hung_with_webs_by_a_badge_of_the_view() {
        let hung = |said: &str| {
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                &format!("[board.areas.webs]\n{said}\n\n[board.areas.at.hook]"),
            ))
        };
        let unsaid = Appearance::parse(crate::areas::MADE_UP).unwrap();
        assert_eq!(unsaid.board.areas().unwrap().webs, None);
        let look = hung("badge = \"spun\"").unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let webs = look.board.areas().unwrap().webs.clone().unwrap();
        assert_eq!(webs.badge, "spun");
        assert_eq!(
            hung("badge = \" \"").unwrap().problems(),
            ["board: webs with no badge"]
        );
        assert!(hung("badge = \"spun\"\nthreads = 3").is_err());
    }

    #[test]
    fn a_layer_between_the_areas_lies_on_what_is_under_them() {
        let layered = |under: &str| {
            let made_up = crate::areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                &format!(
                    "{under}\n[[board.areas.layers]]\nmaterial = \"map\"\nlabel = \"Words\"\n\
                     between = true\n\n[board.areas.relief]\nsides = \"slate\"\n\
                     heights = {{ hook = 0.01, isles = 0.01, nowhere = 0.01 }}\n\n\
                     [board.areas.at.hook]"
                ),
            );
            Appearance::parse(&made_up).unwrap().problems()
        };
        assert_eq!(layered("under = \"slate\"\n"), Vec::<String>::new());
        assert_eq!(
            layered(""),
            ["board: the layer map lies between the areas, and there is nothing under them"]
        );
    }

    #[test]
    fn an_area_of_a_picture_board_may_be_a_globe_over_it() {
        let made_up =
            |globe: &str| Appearance::parse(&format!("{}{globe}", crate::areas::MADE_UP)).unwrap();
        let mut look = made_up(crate::areas::GLOBE);
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert!(look.files_mut().iter().any(|f| *f == "models/stone.glb"));
        // It lies flat as printed until it is hung, and again after.
        let printed = look.board.areas().unwrap().clone();
        assert_eq!(printed.hung(), None);
        look.board.areas.as_mut().unwrap().hang(true);
        let areas = look.board.areas().unwrap();
        assert_eq!(areas.hung().unwrap().label, "Round Nowhere");
        // The picture lies 0.1 m to a unit: a round place as wide as the ball, far over all that stands there.
        let at = &areas.at["nowhere"];
        assert_eq!((at.stand, at.plate.as_deref()), ([6.0, 4.0], None));
        let far = |p: &[f32; 2]| Vec2::from(*p).distance(Vec2::new(6.0, 4.0));
        assert!(at.outline[0].iter().all(|p| (far(p) - 0.5).abs() < 1e-5));
        assert!((areas.height("nowhere") - GLOBE_LAID).abs() < 1e-6);
        assert_eq!(areas.at["hook"], printed.at["hook"]);
        for on in [true, false, false] {
            look.board.areas.as_mut().unwrap().hang(on);
        }
        assert_eq!(*look.board.areas().unwrap(), printed);

        for (from, to, problem) in [
            (
                "\"nowhere\"",
                "\"moor\"",
                "board: a globe for moor, which has no area",
            ),
            (
                "\"Round Nowhere\"",
                "\" \"",
                "board: a globe with no name for the player to ask for it by",
            ),
            (
                "models/stone.glb",
                "models/none.glb",
                "board: no model models/none.glb for a globe",
            ),
            (
                "\"slate\"",
                "\"cheese\"",
                "board: no material cheese for a globe",
            ),
            ("[6, 4]", "[9, 4]", "board: a globe hangs over the picture"),
            (
                "0.2",
                "0.12",
                "board: a globe is 0.02 to 0.15 metres from its middle to its top, and hangs at least 0.08 clear of \
                 the board and at most 1 high",
            ),
            (
                "0.05",
                "0.5",
                "board: a globe is 0.02 to 0.15 metres from its middle to its top, and hangs at least 0.08 clear of \
                 the board and at most 1 high",
            ),
        ] {
            let globe = crate::areas::GLOBE.replace(from, to);
            assert_ne!(globe, crate::areas::GLOBE);
            assert_eq!(made_up(&globe).problems(), [problem], "{to}");
        }
    }

    #[test]
    fn a_picture_boards_areas_may_burn_away_by_a_badge_of_the_view() {
        let unsaid = Appearance::parse(crate::areas::MADE_UP).unwrap();
        assert_eq!(unsaid.board.areas().unwrap().pit, None);
        let burnt = |said: &str| {
            Appearance::parse(&crate::areas::MADE_UP.replace(
                "[board.areas.at.hook]",
                &format!("[board.areas.pit]\n{said}\n\n[board.areas.at.hook]"),
            ))
        };
        let look = burnt("badge = \"burnt\"").unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        // The made-up picture lies 0.8 m across a canvas 8 wide: 0.1 m to a unit.
        let pit = look.board.areas().unwrap().pit.clone().unwrap();
        assert_eq!((pit.badge.as_str(), pit.deep_metres(0.1)), ("burnt", PIT));
        let deeper = burnt("badge = \"burnt\"\ndeep = 0.8").unwrap();
        assert!(deeper.problems().is_empty(), "{:?}", deeper.problems());
        let pit = deeper.board.areas().unwrap().pit.clone().unwrap();
        assert!((pit.deep_metres(0.1) - 0.08).abs() < 1e-7);
        // It may be heard as it opens: a file of the client's, fetched as every other is.
        let mut heard = burnt("badge = \"burnt\"\nsound = \"sounds/none.ogg\"").unwrap();
        assert_eq!(heard.problems(), ["board: a pit: no sound sounds/none.ogg"]);
        assert!(heard.files_mut().iter().any(|f| *f == "sounds/none.ogg"));
        // And struck from above first, which is heard as well.
        assert_eq!(pit.strike, None);
        let struck = |said: &str| {
            burnt(&format!(
                "badge = \"burnt\"\n\n[board.areas.pit.strike]\n{said}"
            ))
        };
        let silent = struck("").unwrap();
        assert!(silent.problems().is_empty(), "{:?}", silent.problems());
        let pit = silent.board.areas().unwrap().pit.clone().unwrap();
        assert_eq!(pit.strike, Some(AreaStrike::default()));
        let mut heard =
            struck("sounds = { gathers = \"sounds/thump.ogg\", falls = \"sounds/none.ogg\" }")
                .unwrap();
        assert_eq!(
            heard.problems(),
            ["board: a pit's strike: no sound sounds/none.ogg"]
        );
        let files: Vec<String> = heard.files_mut().into_iter().map(|f| f.clone()).collect();
        for file in ["sounds/thump.ogg", "sounds/none.ogg"] {
            assert!(files.iter().any(|f| f == file), "{file}");
        }
        assert!(struck("color = \"red\"").is_err());
        assert_eq!(
            burnt("badge = \" \"").unwrap().problems(),
            ["board: a pit with no badge"]
        );
        for wrong in ["0", "-0.5", "0.05", "2.1", "nan"] {
            assert_eq!(
                burnt(&format!("badge = \"burnt\"\ndeep = {wrong}"))
                    .unwrap()
                    .problems(),
                [format!(
                    "board: a pit from {} to {} metres deep as the picture lies",
                    PITS.start(),
                    PITS.end()
                )],
                "{wrong}"
            );
        }
        // A key it has not is refused, as anywhere in the file.
        assert!(burnt("badge = \"burnt\"\ncolor = \"red\"").is_err());
    }

    /// The made-up board with every area at a height, and more said of them.
    fn adrift(said: &str, heights: &str) -> Result<Appearance, String> {
        let text = crate::areas::MADE_UP.replace(
            "[board.areas.at.hook]",
            &format!(
                "{said}\n\n[board.areas.relief]\nsides = \"slate\"\nheights = {{ {heights} }}\n\n\
                 [board.areas.at.hook]"
            ),
        );
        Appearance::parse(&format!("{text}\n[materials.sky]\n[materials.sky.space]\n"))
    }

    #[test]
    fn a_picture_boards_areas_may_be_adrift_in_a_material_where_all_have_a_height() {
        const ALL: &str = "hook = 0.01, isles = 0.006, nowhere = 0.01";
        let look = adrift("under = \"sky\"", ALL).unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let areas = look.board.areas().unwrap();
        assert_eq!(areas.under.as_deref(), Some("sky"));
        assert!(look.materials["sky"].space.is_some());
        assert_eq!(
            adrift("under = \"void\"", ALL).unwrap().problems(),
            ["board: no material void under the areas"]
        );
        // It lies over the picture, so one as low as that would never be seen.
        assert_eq!(
            adrift("under = \"sky\"", "hook = 0.01, nowhere = 0.01")
                .unwrap()
                .problems(),
            ["board: sky under the areas would cover isles, which has no height"]
        );
    }

    #[test]
    fn a_picture_boards_areas_that_lie_apart_may_be_linked() {
        const ALL: &str = "hook = 0.01, isles = 0.006, nowhere = 0.01";
        let linked = |mouth: f32, neck: f32, between: &str| {
            adrift(
                &format!(
                    "[board.areas.links]\nmouth = {mouth}\nneck = {neck}\n\
                     colors = [[0, 0.5, 1], [1, 0, 1]]\nbetween = [{between}]"
                ),
                ALL,
            )
        };
        let good = "{ areas = [\"hook\", \"isles\"], at = [[1, 1], [6.5, 1]] }";
        let look = linked(0.05, 0.02, good).unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let links = look.board.areas().unwrap().links.clone().unwrap();
        assert_eq!(links.between[0].areas, ["hook", "isles"]);
        assert_eq!(links.between[0].at, [[1.0, 1.0], [6.5, 1.0]]);
        // A mouth is as wide as can be seen and hides no area, and its neck is narrower.
        for (mouth, neck) in [(0.01, 0.005), (0.3, 0.1), (0.05, 0.05), (0.05, 0.0)] {
            let problems = linked(mouth, neck, good).unwrap().problems();
            assert_eq!(problems.len(), 1, "{mouth} and {neck}: {problems:?}");
            assert!(problems[0].starts_with("board: links with mouths from 0.002 to 0.02 metres"));
        }
        for (between, wrong) in [
            (
                "{ areas = [\"hook\", \"hook\"], at = [[1, 1], [3, 1]] }",
                "board: a link from hook to itself",
            ),
            (
                "{ areas = [\"hook\", \"moat\"], at = [[1, 1], [3, 1]] }",
                "board: a link to moat, which has no area",
            ),
            // Beside the area, and over its edge.
            (
                "{ areas = [\"hook\", \"isles\"], at = [[3, 3], [6.5, 1]] }",
                "board: a link's mouth is not wholly on hook",
            ),
            (
                "{ areas = [\"hook\", \"isles\"], at = [[1, 1], [5.02, 1]] }",
                "board: a link's mouth is not wholly on isles",
            ),
        ] {
            assert_eq!(linked(0.05, 0.02, between).unwrap().problems(), [wrong]);
        }
    }

    #[test]
    fn a_board_may_be_a_picture_with_an_area_of_any_outline_for_each_position() {
        let look = Appearance::parse(crate::areas::MADE_UP).unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert_eq!(look.board.on, PlayOn::Areas);
        let areas = look.board.areas().expect("its picture and areas");
        assert_eq!((areas.size, areas.canvas), ([0.8, 0.8], [8.0, 8.0]));
        assert_eq!(areas.at.len(), 3);
        // One polygon or several, whole numbers or not; room and a plate only where said.
        let (hook, isles) = (&areas.at["hook"], &areas.at["isles"]);
        assert_eq!((hook.outline.len(), hook.outline[0].len()), (1, 6));
        assert_eq!(
            (hook.stand, hook.room, &hook.plate),
            ([1.0, 1.0], Some(1.0), &None)
        );
        assert_eq!((isles.outline.len(), isles.stand), (2, [6.5, 1.0]));
        assert_eq!((isles.room, &isles.plate), (None, &None));
        assert_eq!(areas.at["nowhere"].plate.as_deref(), Some("slate"));
        // The picture is a file the look names, as any material's texture is.
        let mut named = look.clone();
        assert!(
            named
                .files_mut()
                .iter()
                .any(|f| f.as_str() == "textures/cards/back_albedo.jpg")
        );
        // Without `on = "areas"` the areas are not the board, and that is a problem of the look;
        // so is saying it with no areas.
        let off = Appearance::parse(&crate::areas::MADE_UP.replace("on = \"areas\"", "")).unwrap();
        assert!(off.board.areas().is_none());
        assert_eq!(off.problems(), ["board: areas, and not on = \"areas\""]);
        let none = Appearance::parse("games = [\"t\"]\n[board]\non = \"areas\"").unwrap();
        assert!(none.board.areas().is_none());
        assert_eq!(none.problems(), ["board: on areas, and no [board.areas]"]);
    }

    #[test]
    fn what_is_wrong_with_a_picture_board_is_a_problem_of_the_look() {
        let wrong = |from: &str, to: &str| {
            assert!(crate::areas::MADE_UP.contains(from), "{from}");
            let look = Appearance::parse(&crate::areas::MADE_UP.replace(from, to)).unwrap();
            look.problems()
        };
        // Each a change to the made-up look, and the one problem it then has.
        let said = [
            // The picture: a material of the file's, with something to show.
            (
                "picture = \"map\"",
                "picture = \"chart\"",
                "no material chart",
            ),
            (
                "picture = \"map\"",
                "picture = \"slate\"",
                "slate has no albedo",
            ),
            // How large it lies, and that its canvas is the same shape.
            (
                "size = [0.8, 0.8]",
                "size = [0.8, 2.0]",
                "from 0.05 to 1.5 metres",
            ),
            (
                "size = [0.8, 0.8]",
                "size = [0.01, 0.01]",
                "from 0.05 to 1.5 metres",
            ),
            (
                "size = [0.8, 0.8]",
                "size = [0.8, 0.4]",
                "not the same shape",
            ),
            (
                "canvas = [8, 8]",
                "canvas = [8, 0]",
                "a canvas of some width",
            ),
            // An area: an outline on the canvas that does not cross itself, its pieces
            // standing inside it with no more room than there is, a plate of a material.
            (
                "[0, 8], [4, 8], [0, 5]",
                "[0, 9], [4, 8], [0, 5]",
                "leaves the canvas",
            ),
            (
                "[5, 0], [8, 0], [8, 2]",
                "[5, 0], [8, 2], [8, 0]",
                "crosses itself",
            ),
            (
                "stand = [1, 1]\nroom = 1",
                "stand = [3, 3]",
                "hook: its pieces stand outside",
            ),
            (
                "room = 1",
                "room = 1.2",
                "hook: room 1.2 is more than there is",
            ),
            ("room = 1", "room = 0", "hook: room 0"),
            (
                "plate = \"slate\"",
                "plate = \"tin\"",
                "nowhere: no material tin",
            ),
        ];
        for (from, to, says) in said {
            let problems = wrong(from, to);
            assert!(
                problems.len() == 1 && problems[0].contains(says),
                "{from} -> {to}: {problems:?}"
            );
        }
        // No outline, or one of two corners, holds nothing: nowhere for its pieces to stand.
        let none = wrong("outline = [[[0, 8], [4, 8], [0, 5]]]", "outline = []");
        assert!(none.contains(&"area nowhere: no outline".to_string()));
        let two = wrong("[[0, 8], [4, 8], [0, 5]]", "[[0, 8], [4, 8]]");
        assert!(two[0].contains("fewer than three corners"), "{two:?}");
        assert!(two[1].contains("stand outside it") && two.len() == 2);
        // A picture of no size, or measured in nothing, is no board to lay: the game is drawn
        // as any other.
        for (from, to) in [
            ("canvas = [8, 8]", "canvas = [8, 0]"),
            ("[0.8, 0.8]", "[0.8, nan]"),
        ] {
            let look = Appearance::parse(&crate::areas::MADE_UP.replace(from, to)).unwrap();
            assert!(look.board.areas.is_some() && look.board.areas().is_none());
            assert!(!look.problems().is_empty());
        }
        // The largest and the smallest a picture may lie are not problems.
        for size in ["[1.5, 1.5]", "[0.05, 0.05]"] {
            assert!(wrong("size = [0.8, 0.8]", &format!("size = {size}")).is_empty());
        }
    }

    #[test]
    fn a_look_may_say_the_pieces_at_a_position_stand_side_by_side() {
        // Without it they are a stack, as they always were.
        let plain = Appearance::parse("games = [\"t\"]").unwrap();
        assert_eq!(plain.board.gather, Gather::Stack);
        assert_eq!(plain.board.crowd(), None);
        let stack = Appearance::parse("games = [\"t\"]\n[board]\ngather = \"stack\"").unwrap();
        assert_eq!(stack.board.crowd(), None);
        // A crowd, as small as the usual least, or as the look says.
        let crowd = Appearance::parse("games = [\"t\"]\n[board]\ngather = \"crowd\"").unwrap();
        assert_eq!(crowd.board.gather, Gather::Crowd);
        assert_eq!(crowd.board.crowd(), Some(crate::crowd::LEAST));
        assert!(crowd.problems().is_empty(), "{:?}", crowd.problems());
        let said = |least: &str| {
            Appearance::parse(&format!(
                "games = [\"t\"]\n[board]\ngather = \"crowd\"\ncrowd_least = {least}"
            ))
            .unwrap()
        };
        assert_eq!(said("0.8").board.crowd(), Some(0.8));
        assert!(said("0.8").problems().is_empty());
        assert!(said("1").problems().is_empty() && said("0.2").problems().is_empty());
        // Out of range, it is a problem of the look, and kept within what one may say.
        for (least, kept) in [("0.1", 0.2), ("1.5", 1.0), ("nan", crate::crowd::LEAST)] {
            let look = said(least);
            assert_eq!(look.board.crowd(), Some(kept), "{least}");
            assert_eq!(look.problems(), ["board: crowd_least from 0.2 to 1"]);
        }
        // Said of a stack, it means nothing.
        let off = Appearance::parse("games = [\"t\"]\n[board]\ncrowd_least = 0.8").unwrap();
        assert_eq!(off.board.crowd(), None);
        assert_eq!(
            off.problems(),
            ["board: crowd_least, and not gather = \"crowd\""]
        );
        // Any other way to gather them is no look this client reads.
        assert!(Appearance::parse("games = [\"t\"]\n[board]\ngather = \"heap\"").is_err());
    }

    #[test]
    fn a_look_may_lay_a_board_of_words_before_each_seat() {
        use crate::seat_boards::{LINE_MOST, LINES, SIZE};
        // Without it a game has none, as it always had.
        let plain = Appearance::parse("games = [\"t\"]").unwrap();
        assert_eq!(plain.seat_boards, None);
        // Asked for and nothing more: the usual size, a pale wood, no lines of its own.
        let bare = Appearance::parse("games = [\"t\"]\n[seat_boards]").unwrap();
        let boards = bare.seat_boards.as_ref().expect("asked for");
        assert_eq!(boards.size(), SIZE);
        assert_eq!((boards.material.as_ref(), boards.lines.len()), (None, 0));
        assert!(bare.problems().is_empty(), "{:?}", bare.problems());
        // Its size, what it is made of and its own words.
        let said = |keys: &str| {
            Appearance::parse(&format!(
                "format = {FORMAT}\ngames = [\"t\"]\n[seat_boards]\n{keys}\n\
                 [materials.card]\ntint = [0.9, 0.9, 0.85]"
            ))
            .unwrap()
        };
        let full = said("size = [0.3, 0.2]\nmaterial = \"card\"\nlines = [\"Player board\"]");
        let boards = full.seat_boards.as_ref().unwrap();
        assert_eq!(boards.size(), Vec2::new(0.3, 0.2));
        assert_eq!(boards.lines, ["Player board"]);
        assert!(full.problems().is_empty(), "{:?}", full.problems());
        assert!(said("size = [0.5, 0.05]").problems().is_empty());
        // What is wrong with one is a problem of the look, and its size is kept within what
        // one may say.
        let sizes = "seat_boards: a size from 0.05 to 0.5 metres each way";
        for (size, kept) in [
            ("[0.6, 0.13]", Vec2::new(0.5, 0.13)),
            ("[0.2, 0.01]", Vec2::new(0.2, 0.05)),
            ("[nan, 0.13]", SIZE),
        ] {
            let look = said(&format!("size = {size}"));
            assert_eq!(look.seat_boards.as_ref().unwrap().size(), kept, "{size}");
            assert_eq!(look.problems(), [sizes], "{size}");
        }
        assert_eq!(
            said("material = \"slate\"").problems(),
            ["seat_boards: no material slate"]
        );
        let lines = [format!(
            "seat_boards: {LINES} lines at the most, each of {LINE_MOST} characters at the most"
        )];
        let many = ["\"a\""; LINES + 1].join(", ");
        assert_eq!(said(&format!("lines = [{many}]")).problems(), lines);
        let long = "a".repeat(LINE_MOST + 1);
        assert_eq!(said(&format!("lines = [\"{long}\"]")).problems(), lines);
        let most = [(); LINES]
            .map(|()| format!("\"{}\"", "a".repeat(LINE_MOST)))
            .join(", ");
        assert!(said(&format!("lines = [{most}]")).problems().is_empty());
        // A key it does not have is no look this client reads.
        assert!(Appearance::parse("games = [\"t\"]\n[seat_boards]\ntitle = \"x\"").is_err());
    }

    #[test]
    fn a_material_may_be_drawn_toon_or_unlit_and_has_bands_only_when_toon() {
        let look = |keys: &str| {
            Appearance::parse(&format!(
                "format = {FORMAT}\ngames = [\"t\"]\n[materials.paint]\ntint = [0.8, 0.2, 0.1]\n{keys}"
            ))
        };
        let problems = |keys: &str| look(keys).unwrap().problems();
        let toon = look("shading = \"toon\"\nbands = 4\nshade = 0.2").unwrap();
        assert!(toon.problems().is_empty(), "{:?}", toon.problems());
        let paint = &toon.materials["paint"];
        assert_eq!(paint.shading, Some(look::Shading::Toon));
        assert_eq!(paint.toon(), Some(crate::toon::Toon::new(4, 0.2)));
        // Its bands and shade, when it does not say.
        let plain = look("shading = \"toon\"").unwrap();
        assert_eq!(
            plain.materials["paint"].toon(),
            Some(crate::toon::Toon::new(
                crate::toon::BANDS,
                crate::toon::SHADE
            ))
        );
        let unlit = look("shading = \"unlit\"").unwrap();
        assert!(unlit.problems().is_empty());
        assert_eq!(unlit.materials["paint"].toon(), None);
        // A rift is light of its own, so no line is drawn round it.
        let rift = look("shading = \"rift\"\nglow = [0.2, 1.0, 0.3]").unwrap();
        assert!(rift.problems().is_empty(), "{:?}", rift.problems());
        assert!(rift.materials["paint"].torn() && rift.materials["paint"].alight());
        // A way light falls that the client does not have is no look it reads.
        assert!(look("shading = \"pencil\"").is_err());
        for (keys, says) in [
            ("bands = 3", "bands, but not"),
            ("shading = \"unlit\"\nshade = 0.5", "shade, but not"),
            ("shading = \"toon\"\nbands = 1", "1 bands"),
            ("shading = \"toon\"\nbands = 9", "9 bands"),
            ("shading = \"toon\"\nshade = 1.5", "shade 1.5"),
            ("shading = \"toon\"\nopacity = 0.5", "shading and opacity"),
        ] {
            let found = problems(keys);
            assert!(
                found
                    .iter()
                    .any(|p| p.starts_with("paint: ") && p.contains(says)),
                "{keys}: {found:?}"
            );
        }
    }

    /// A look written before a material could say how light falls on it reads as it did: each
    /// material lit as anything is.
    #[test]
    fn a_look_of_format_9_draws_its_materials_lit() {
        let old = Appearance::parse(
            "format = 9\ngames = [\"t\"]\n[materials.paint]\ntint = [0.8, 0.2, 0.1]\n",
        )
        .unwrap();
        assert!(old.problems().is_empty());
        let paint = &old.materials["paint"];
        assert_eq!((paint.shading, paint.toon()), (None, None));
    }

    #[test]
    fn a_file_says_its_format_and_one_for_a_later_format_is_not_read() {
        assert_eq!(Appearance::parse("games = [\"a\"]").unwrap().format, None);
        assert_eq!(
            Appearance::parse(&format!("format = {FORMAT}\ngames = [\"a\"]"))
                .unwrap()
                .format,
            Some(FORMAT)
        );
        assert_eq!(
            Appearance::parse("format = 1\ngames = [\"a\"]")
                .unwrap()
                .format,
            Some(1),
            "an earlier format is read"
        );
        let next = FORMAT + 1;
        let later = Appearance::parse(&format!("format = {next}\ngames = [\"a\"]\nhovers = true"))
            .unwrap_err();
        assert!(
            later.contains(&format!("written for format {next}")),
            "{later}"
        );
        assert!(Appearance::parse("format = \"one\"").is_err());
        assert!(Appearance::parse("format = 0").is_err());
    }

    /// Format 1 called a seat's paint `colour`: a look a server offers may be written so, and
    /// still gives its seat that paint.
    #[test]
    fn a_seats_paint_is_read_from_format_1s_colour_too() {
        let seat = "[seats.white]\npieces = \"m\"\n";
        let mine = "\n[materials.m]\ntint = [1, 1, 1]";
        for text in [
            format!("format = 1\ngames = [\"g\"]\n{seat}colour = [0.75, 0.3, 0.16]{mine}"),
            format!("format = {FORMAT}\ngames = [\"g\"]\n{seat}paint = [0.75, 0.3, 0.16]{mine}"),
            format!("games = [\"g\"]\n{seat}colour = [0.75, 0.3, 0.16]{mine}"),
        ] {
            let look = Appearance::parse(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!(look.problems().is_empty(), "{:?}", look.problems());
            assert_eq!(look.seats["white"].paint, Some([0.75, 0.3, 0.16]));
            assert_eq!(
                seat_paint(Some(&look), "white", 1),
                Color::srgb(0.75, 0.3, 0.16),
                "{text}"
            );
            assert_eq!(
                seat_paint(Some(&look), "black", 2),
                look::seat_paint("black", 2),
                "a color the look leaves out has the standard look's paint"
            );
        }
        let both = format!("games = [\"g\"]\n{seat}colour = [1, 0, 0]\npaint = [0, 1, 0]{mine}");
        assert!(Appearance::parse(&both).is_err(), "one or the other");
    }

    #[test]
    fn a_look_from_a_server_is_for_its_game_and_names_only_what_it_brought_and_ours() {
        let (man, _) = assets::add_downloaded("downloads/test-look-man.glb", b"x".to_vec());
        assert_eq!(man, b"x");
        assets::add_downloaded("downloads/test-look-card.png", b"x".to_vec());
        let kept = |path: &str| {
            let name = match path {
                "models/man.glb" => "man.glb",
                "pictures/card.png" => "card.png",
                _ => return None,
            };
            Some(format!("downloads/test-look-{name}"))
        };
        let text = |extra: &str| {
            format!(
                "format = 1\ngames = [\"other\"]\n[pieces.man]\nmodel = \"models/man.glb\"\n\
                 [pieces.king]\nmodel = \"models/checkers/king.glb\"\n\
                 [card.pictures]\n\"x-1.0.0\" = \"pictures/card.png\"\n{extra}"
            )
        };
        let one = |text: String| vec![("appearance/x.toml".to_string(), text)];
        let look = Appearance::downloaded("x-2.0.0", &one(text("")), kept).unwrap();
        assert!(look.downloaded);
        assert_eq!(look.games, ["x-2.0.0"], "for the game it came with alone");
        assert_eq!(
            look.card.pictures,
            BTreeMap::from([("x-2.0.0".into(), "downloads/test-look-card.png".into())]),
            "the only picture it has is this game's"
        );
        assert_eq!(look.pieces["man"].model, "downloads/test-look-man.glb");
        assert_eq!(
            look.pieces["king"].model, "models/checkers/king.glb",
            "ours"
        );
        assert_eq!(
            Appearance::downloaded_picture("x-2.0.0", &one(text(""))).as_deref(),
            Some("pictures/card.png")
        );

        // Something it did not bring, nor the client has, and it is left out.
        let lacking = text("[pieces.queen]\nmodel = \"models/queen.glb\"\n");
        let e = Appearance::downloaded("x-2.0.0", &one(lacking), kept).unwrap_err();
        assert!(
            e.contains("no model downloads/missing/models/queen.glb"),
            "{e}"
        );
        // A look that does not say its format, or says a later one.
        let e = Appearance::downloaded("x", &one(text("").replace("format = 1", "")), kept);
        assert!(e.unwrap_err().contains("says the format"));
        let next = FORMAT + 1;
        let e = Appearance::downloaded(
            "x",
            &one(text("").replace("format = 1", &format!("format = {next}"))),
            kept,
        );
        assert!(e.unwrap_err().contains(&format!("format {next}")));

        // Of several files, the one that names the game; none naming it is no look.
        let several = vec![
            (
                "appearance/a.toml".to_string(),
                "format = 1\ngames = [\"a\"]".to_string(),
            ),
            (
                "appearance/b.toml".to_string(),
                "format = 1\ngames = [\"b\"]".to_string(),
            ),
        ];
        assert_eq!(
            Appearance::downloaded("b", &several, kept).unwrap().games,
            ["b"]
        );
        assert!(Appearance::downloaded("c", &several, kept).is_err());
        assert!(Appearance::downloaded("c", &[], kept).is_err());
    }

    #[test]
    fn a_bag_names_its_model_and_what_it_is_made_of() {
        let look = |bag: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[bag]\n{bag}\n[materials.cloth]\ntint = [0.7, 0.6, 0.4]\n"
            ))
        };
        // The client's own bag when it names none, and room for four of a kind.
        let plain = look("material = \"cloth\"\ncord = \"cloth\"").unwrap();
        let bag = plain.bag.as_ref().unwrap();
        assert_eq!((bag.model.as_str(), bag.hold()), (BagLook::MODEL, 4));
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        let said =
            look("material = \"cloth\"\ncord = \"rope\"\nmodel = \"models/sack.glb\"\nhold = 0")
                .unwrap();
        let problems = said.problems().join("; ");
        for wanted in [
            "no model models/sack.glb",
            "no material rope",
            "from 1 to 8",
        ] {
            assert!(problems.contains(wanted), "{problems}");
        }
        assert!(look("material = \"cloth\"").is_err(), "a bag has a cord");
        assert!(look("material = \"cloth\"\ncord = \"cloth\"\nsize = 2").is_err());
    }

    #[test]
    fn a_bag_may_stand_on_a_tray_with_a_socket_for_each_kind() {
        let look = |tray: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[bag]\nmaterial = \"cloth\"\ncord = \"cloth\"\n[bag.tray]\n{tray}\n[materials.cloth]\ntint = [0.7, 0.6, 0.4]\n"
            ))
        };
        let said = look(
            "model = \"models/bag.glb\"\nparts = [\"cloth\"]\nfloor = 0.004\n\
             sockets = [{ piece = \"ember\", at = [0.0, -0.05], count = [0.0, -0.075] }]",
        )
        .unwrap();
        let tray = said.bag.as_ref().unwrap().tray.as_ref().unwrap();
        assert_eq!((tray.bag_size, tray.figures, tray.cut), (0.5, 0.012, None));
        assert_eq!(tray.sockets[0].piece, "ember");
        assert_eq!(tray.sockets[0].count, [0.0, -0.075]);
        assert!(said.problems().is_empty(), "{:?}", said.problems());
        let wrong = look(
            "model = \"models/tray.glb\"\nparts = [\"wood\"]\nfloor = 0.0\nbag_size = 2.0\n\
             figures = 0.5\nsockets = []",
        )
        .unwrap();
        let problems = wrong.problems().join("; ");
        for wanted in [
            "no model models/tray.glb",
            "no material wood",
            "bag_size from 0.2 to 1",
            "figures from",
            "no sockets",
        ] {
            assert!(problems.contains(wanted), "{problems}");
        }
        assert!(look("model = \"m\"\nparts = []\nfloor = 0.0\nsockets = []\nsize = 1").is_err());
    }

    #[test]
    fn every_file_a_look_names_is_among_its_files() {
        let mut look = Appearance::parse(
            r#"games = ["g"]
            [pieces.p]
            model = "a"
            picture = "u"
            pictures = { green = "v" }
            [card.pictures]
            g = "b"
            [bowls]
            model = "c"
            stones = "d"
            material = "m"
            [fences]
            model = "e"
            bowl = "f"
            heap = "g"
            material = "m"
            bowl_material = "m"
            [bag]
            model = "t"
            material = "m"
            cord = "m"
            [bag.tray]
            model = "x"
            parts = ["m"]
            floor = 0.0
            sockets = []
            [sounds]
            lift = "h"
            put = "i"
            play = "j"
            win = "k"
            lose = "l"
            capture = "n"
            roll = "z1"
            rise = "z2"
            taken = "z3"
            [grid]
            view = "v"
            choice = "c"
            at = [0, 0]
            pictures = { x = "o" }
            covered = "p"
            [materials.m]
            albedo = "q"
            normal = "r"
            arm = "s"
            waves = "z4"
            [[action_panel.icons]]
            actions = ["x"]
            picture = "w"
            [[action_panel.icons]]
            actions = ["y"]
            "#,
        )
        .unwrap();
        let mut names: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        names.sort();
        let mut all: Vec<String> = "abcdefghijklnopqrstuvwx"
            .chars()
            .map(String::from)
            .collect();
        all.extend(["z1", "z2", "z3", "z4"].map(String::from));
        assert_eq!(names, all);
    }

    /// An action panel's icons, in order, and what is wrong with one.
    #[test]
    fn an_action_panel_may_say_what_its_choices_cost_and_its_pieces_facts() {
        let look = Appearance::parse(
            r#"games = ["g"]
            [[action_panel.icons]]
            actions = ["call"]
            [action_panel.costs]
            view = "prices"
            words = "Cost: {} gold"
            [action_panel.facts]
            view = "beasts"
            words = [["strength", "Strength: {}"], ["speed", "Speed: {}"]]"#,
        )
        .unwrap();
        let panel = look.action_panel.as_ref().unwrap();
        let costs = panel.costs.as_ref().unwrap();
        assert_eq!(
            (costs.view.as_str(), costs.words.as_str()),
            ("prices", "Cost: {} gold")
        );
        let facts = panel.facts.as_ref().unwrap();
        assert_eq!(facts.view, "beasts");
        assert_eq!(facts.words[1], ("speed".into(), "Speed: {}".into()));
        assert!(look.problems().is_empty(), "{:?}", look.problems());

        // Words with nowhere for the number.
        let bad = Appearance::parse(
            r#"games = ["g"]
            [action_panel.costs]
            view = "prices"
            words = "Cost"
            [action_panel.facts]
            view = "beasts"
            words = [["strength", "Strong"]]"#,
        )
        .unwrap();
        assert_eq!(
            bad.problems(),
            [
                "action_panel: costs: no {} in \"Cost\"",
                "action_panel: strength: no {} in \"Strong\""
            ]
        );
    }

    /// A battle's dice may have pictures on their sides, by number; a side with none is blank.
    #[test]
    fn a_battles_dice_may_have_pictures_on_their_sides() {
        let look = |pictures: &str| {
            Appearance::parse(&format!(
                r#"games = ["g"]
                [battle]
                view = "fight"
                title = "Fight at {{}}"
                parts = [["throw", "Throw"]]
                roll = "throw"
                pictures = {{ {pictures} }}"#
            ))
            .unwrap()
        };
        let good = look(
            r#"4 = "textures/stamp/square_albedo.png", "6" = "textures/stamp/square_albedo.png""#,
        );
        assert!(good.problems().is_empty(), "{:?}", good.problems());
        let battle = good.battle.as_ref().unwrap();
        assert_eq!(
            battle.picture_numbers().collect::<Vec<_>>(),
            [
                (4, "textures/stamp/square_albedo.png"),
                (6, "textures/stamp/square_albedo.png")
            ]
        );
        // A server's look names the files it sends.
        let mut good = good;
        assert_eq!(good.files_mut().len(), 2);

        let bad = look(r#"7 = "textures/stamp/square_albedo.png", 1 = "textures/no-such.png""#);
        assert_eq!(
            bad.problems(),
            [
                "battle: no picture textures/no-such.png",
                "battle: a picture of side 7, not 1 to 6"
            ]
        );
        assert_eq!(bad.battle.unwrap().picture_numbers().count(), 1);
    }

    /// A battle's card may be drawn under a banner's scene, which the look must have.
    #[test]
    fn a_battles_card_names_the_banner_whose_scene_it_is_under() {
        let look = |phase: &str| {
            Appearance::parse(&format!(
                r#"games = ["g"]
                [battle]
                view = "fight"
                title = "Fight at {{}}"
                parts = [["throw", "Throw"]]
                roll = "throw"
                banner = "{phase}"
                [banner]
                phase = "step"
                [banner.phases]
                [banner.art.scenes.fought]
                picture = "icon/layers.png"
                size = [10, 5]
                line = 4"#,
            ))
            .unwrap()
        };
        let about = |look: Appearance| {
            let all = look.problems().into_iter();
            all.filter(|p| p.starts_with("battle")).collect::<Vec<_>>()
        };
        assert!(about(look("fought")).is_empty());
        assert_eq!(about(look("won")), ["battle: no banner's scene \"won\""]);
    }

    /// What lies beside whoever plays first, what is planted where a battle is fought and what a piece is heard
    /// with are each of the look's own pieces, files and moments.
    #[test]
    fn a_look_has_the_piece_the_parts_and_the_moments_it_names() {
        let look = |first: &str, flag: &str, sounds: &str| {
            Appearance::parse(&format!(
                r#"games = ["g"]
                [pieces.card]
                model = "models/card.glb"
                [pieces.pawn]
                model = "models/rigged_pawn.glb"
                clips = {{ build = "spin" }}
                sounds = {{ {sounds} }}
                [first]
                view = "starts"
                at = [-0.05, 0.0]
                {first}
                [battle]
                view = "fight"
                title = "Fight at {{}}"
                parts = [["throw", "Throw"]]
                roll = "throw"
                [battle.flag]
                {flag}"#,
            ))
            .unwrap()
        };
        let about = |look: Appearance| {
            let all = look.problems().into_iter();
            let own = |p: &String| {
                ["first", "battle.flag", "piece pawn: "]
                    .iter()
                    .any(|k| p.starts_with(k))
            };
            all.filter(own).collect::<Vec<_>>()
        };
        let emblems = ["first: stands beside [emblems], which there are none of"];
        let mut good = look(
            "piece = \"card\"",
            "piece = \"card\"\nemblems = [\"back\", \"edge\"]\nsound = \"sounds/thump.ogg\"\n\
             pictures = { red = \"textures/stamp/square_albedo.png\" }",
            "build = \"sounds/cheer.ogg\"",
        );
        // Its files are looked for in what the server sent, as every other is.
        let files: Vec<String> = good.files_mut().into_iter().map(|f| f.clone()).collect();
        for file in [
            "sounds/thump.ogg",
            "sounds/cheer.ogg",
            "textures/stamp/square_albedo.png",
        ] {
            assert!(files.iter().any(|f| f == file), "{file} in {files:?}");
        }
        assert_eq!(about(good), emblems);
        let bad = look(
            "piece = \"arrow\"",
            "piece = \"card\"\nemblems = [\"face\", \"face\"]\nsound = \"sounds/none.ogg\"\npictures = {}",
            "dig = \"sounds/none.ogg\"",
        );
        let said = about(bad);
        let front = "battle.flag: face is none of the model's parts after its first: [\"face\", \"back\", \"edge\"]";
        for one in [
            "first: no piece arrow",
            front,
            "battle.flag: both emblems on one part",
            "battle.flag: no file sounds/none.ogg",
            "piece pawn: a sound for dig, which it has no clip for",
            "piece pawn: no sound sounds/none.ogg",
        ] {
            assert!(said.iter().any(|p| p == one), "{one} in {said:?}");
        }
        assert_eq!(said.len(), 8, "{said:?}");
    }

    /// How a game ended is said in the banners' art, by counters, each token by its worth or its
    /// count.
    #[test]
    fn a_games_end_names_its_counters_and_its_tokens() {
        let look = |art: &str, end: &str| {
            let look = Appearance::parse(&format!(
                r#"games = ["g"]
                [banner]
                phase = "step"
                [banner.phases]
                sow = "Sowing"
                {art}
                [banner.end]
                {end}
                [banner.end.scene]
                picture = "end.png"
                size = [780, 200]
                line = 180"#,
            ))
            .unwrap();
            let all = look.problems().into_iter();
            // Its pictures are not there.
            let about = all.filter(|p| p.starts_with("banner") && !p.contains("no picture"));
            about.collect::<Vec<_>>()
        };
        let fine = "qualify = \"sheaves\"\nrank = \"grain\"\n\
                    values = [{ counter = \"grain\", icon = \"icon/layers.png\" }]\n\
                    tokens = [{ picture = \"icon/layers.png\", worth = \"coins\" }]";
        assert_eq!(look("[banner.art]", fine), [""; 0]);
        let unsaid = look("", fine);
        assert_eq!(unsaid, ["banner: a game's end needs the banners' art"]);
        let both = fine.replace("worth =", "counter = \"coins\", worth =");
        assert_eq!(look("[banner.art]", &both).len(), 1);
        let none = fine.replace("\"sheaves\"", "\"\"");
        assert_eq!(look("[banner.art]", &none).len(), 1);
    }

    /// A battle's look: its parts, what its dice's faces mean, and what is wrong with one.
    #[test]
    fn a_battle_says_its_parts_its_dice_and_what_each_side_takes() {
        let look = Appearance::parse(
            r#"games = ["g"]
            [battle]
            view = "fight"
            title = "Fight at {}"
            parts = [["before", "Before"], ["throw", "Throw"], ["after", "After"]]
            roll = "throw"
            faces = [[5, "Hit"], [3, "Graze"]]
            results = [["hits", "Hits: {}"]]
            [battle.assign]
            action = "give"
            left = "left"
            parts = { after = "Graze" }"#,
        )
        .unwrap();
        let battle = look.battle.as_ref().unwrap();
        assert_eq!(battle.parts[2], ("after".into(), "After".into()));
        assert_eq!(battle.face(6), Some((0, "Hit")));
        assert_eq!(battle.face(5), Some((0, "Hit")));
        assert_eq!(battle.face(4), Some((1, "Graze")));
        assert_eq!(battle.face(2), None);
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        // Its dice have pips.
        assert_eq!(battle.picture_numbers().count(), 0);

        let bad = Appearance::parse(
            r#"games = ["g"]
            [battle]
            view = "fight"
            title = "Fight"
            parts = [["before", "Before"]]
            roll = "throw"
            results = [["hits", "Hits"]]
            [battle.assign]
            action = "give"
            left = "left"
            parts = { after = "Hit" }"#,
        )
        .unwrap();
        assert_eq!(
            bad.problems(),
            [
                "battle: no {} in \"Fight\"",
                "battle: the dice are rolled in throw, not a part",
                "battle: hits: no {} in \"Hits\"",
                "battle: assign: after, not a part",
                "battle: assign: Hit, not what a face gives"
            ]
        );
        assert!(Appearance::parse("[battle]\nview = \"f\"\nsides = 2").is_err());
    }

    #[test]
    fn an_action_panel_is_icons_for_actions() {
        let look = Appearance::parse(
            r#"games = ["g"]
            [[action_panel.icons]]
            actions = ["go"]
            picture = "pictures/badges/no-such.png"
            [[action_panel.icons]]
            actions = ["recruit"]
            pieces = { recruit = "worker" }"#,
        )
        .unwrap();
        let panel = look.action_panel.as_ref().unwrap();
        assert_eq!(panel.icons.len(), 2);
        assert_eq!(panel.icons[0].actions, ["go"]);
        assert_eq!(panel.icons[1].picture, None);
        assert_eq!(panel.icons[1].pieces["recruit"], "worker");
        assert_eq!(
            look.problems(),
            ["action_panel: no picture pictures/badges/no-such.png"]
        );

        let bad = Appearance::parse(
            r#"games = ["g"]
            [[action_panel.icons]]
            actions = []
            [[action_panel.icons]]
            actions = ["a", "b"]
            [[action_panel.icons]]
            actions = ["b"]"#,
        )
        .unwrap();
        assert_eq!(
            bad.problems(),
            [
                "action_panel: icon 1 stands for no action",
                "action_panel: b has two icons"
            ]
        );
        let many = format!(
            "games = [\"g\"]\n{}",
            (0..=MOST_ICONS)
                .map(|n| format!("[[action_panel.icons]]\nactions = [\"a{n}\"]\n"))
                .collect::<String>()
        );
        let many = Appearance::parse(&many).unwrap();
        assert!(
            many.problems()[0].contains("more than 16"),
            "{:?}",
            many.problems()
        );
        assert!(Appearance::parse("[action_panel]\nicon = []").is_err());
    }

    /// An action panel's bar (format 47): its pictures, every one a file of the look's, its
    /// lettering and its cuts; a picture for any choice; and what is wrong with one.
    #[test]
    fn an_action_panel_may_have_menus_and_say_what_is_given_up() {
        let look = Appearance::parse(
            r#"
            games = ["t"]
            [action_panel.gives]
            choose = ["yield"]
            post = "post:"
            [[action_panel.icons]]
            choices = ["hex", "curse-*"]
            menu = { label = "Spells", hint = "What they do." }
            "#,
        )
        .unwrap();
        let panel = look.action_panel.as_ref().unwrap();
        assert_eq!(panel.gives.as_ref().unwrap().choose, ["yield"]);
        let icon = &panel.icons[0];
        assert!(icon.stands_for("hex") && icon.stands_for("curse-red"));
        assert!(!icon.stands_for("hexes") && !icon.stands_for("curse"));
        assert_eq!(panel.problems(), ["action_panel: Spells has no picture"]);
        // Only a menu folds.
        let folds = |more: &str| {
            let icon = "[[action_panel.icons]]\nactions = [\"call\"]\nfolds = true\n";
            let look = Appearance::parse(&format!("{icon}{more}")).unwrap();
            look.action_panel.as_ref().unwrap().problems()
        };
        let no_menu = "action_panel: icon 1 folds but is no menu, or has `stays`";
        assert_eq!(folds(""), [no_menu]);
        assert!(!folds("menu = { label = \"Call\" }").contains(&no_menu.to_string()));
    }

    #[test]
    fn an_action_panel_may_be_drawn_as_a_bar_of_the_looks_own_and_picture_any_choice() {
        let mut look = Appearance::parse(
            r#"
            format = 47
            games = ["g"]
            [action_panel]
            submit = ["end"]
            [[action_panel.icons]]
            actions = ["go"]
            picture = "a"
            [action_panel.pictures]
            rest = "b"
            "hire-captain" = "c"
            [action_panel.marks]
            chant = "n"
            [action_panel.bar]
            face = "serif"
            labels = true
            frame = "d"
            frame_cut = [40, 30, 40, 30]
            crest = "e"
            crest_eye = "f"
            crest_rise = 16
            tile = "g"
            tile_paint = "h"
            tile_cut = [24, 24, 24, 24]
            coin = "i"
            ring = "j"
            ledge = "k"
            ledge_cut = [8, 8, 8, 8]
            ledge_inset = [18, 4, 18, 36]
            seal = "l"
            seal_glow = "m"
            "#,
        )
        .unwrap();
        let panel = look.action_panel.as_ref().unwrap();
        assert_eq!(panel.pictures["rest"], "b");
        assert_eq!(panel.pictures["hire-captain"], "c");
        assert_eq!(panel.marks["chant"], "n");
        let bar = panel.bar.as_ref().unwrap();
        assert_eq!(bar.ledge_inset, [18.0, 4.0, 18.0, 36.0]);
        assert_eq!(bar.crest_rise, 16.0);
        assert_eq!((bar.face, bar.labels), (Face::Serif, true));
        assert_eq!(bar.frame_cut, [40.0, 30.0, 40.0, 30.0]);
        assert_eq!(bar.tile_cut, [24.0; 4]);
        assert_eq!(bar.ledge_cut, [8.0; 4]);
        let problems = look.problems();
        for said in [
            "action_panel: no picture b for rest",
            "action_panel: no picture d for the bar's frame",
            "action_panel: no picture f for the bar's crest's eye",
            "action_panel: no picture m for the bar's seal's glow",
            "action_panel: no picture n for the mark of chant",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        let mut names: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        names.sort();
        let all: Vec<String> = "abcdefghijklmn".chars().map(String::from).collect();
        assert_eq!(names, all, "every picture is a file of the look's");

        // A bar says nothing it need not: the plain lettering, no labels, nothing cut.
        let plain = Appearance::parse("games = [\"g\"]\n[action_panel.bar]").unwrap();
        let bar = plain.action_panel.unwrap().bar.unwrap();
        assert_eq!(
            (bar.face, bar.labels, bar.tile_cut),
            (Face::Sans, false, [0.0; 4])
        );
        assert_eq!(bar.ledge_inset, [16.0, 12.0, 16.0, 12.0]);
        assert_eq!(
            bar.crest_rise, 0.0,
            "the crest's middle on the frame's top edge"
        );

        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [action_panel.bar]
            tile_paint = "x"
            crest_eye = "y"
            frame_cut = [-1, 0, 0, 0]
            ledge_cut = [0, 0, 0, -2]
            ledge_inset = [0, -4, 0, 0]
            crest_rise = 41
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "action_panel: a tile's paint with no tile",
            "action_panel: a crest's eye with no crest",
            "action_panel: a frame_cut below nothing",
            "action_panel: a ledge_cut below nothing",
            "action_panel: a ledge_inset below nothing",
            "action_panel: a crest_rise of 41 (0 to 40)",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        // A key it does not know, or a face it does not, is refused.
        assert!(Appearance::parse("games = [\"g\"]\n[action_panel.bar]\ntiles = \"a\"").is_err());
        assert!(
            Appearance::parse("games = [\"g\"]\n[action_panel.bar]\nface = \"gothic\"").is_err()
        );
        const { assert!(FORMAT >= 47) };
        // Without them, nothing: the plain card.
        let none = Appearance::parse("games = [\"g\"]\n[[action_panel.icons]]\nactions = [\"a\"]")
            .unwrap();
        let panel = none.action_panel.unwrap();
        assert!(panel.bar.is_none() && panel.pictures.is_empty());
    }

    #[test]
    fn an_action_panel_may_say_which_choices_offer_up_pieces_and_which_take_them() {
        let look = Appearance::parse(
            r#"format = 24
            games = ["g"]
            [action_panel.offer]
            choose = ["offer"]
            take = ["burn"]"#,
        )
        .unwrap();
        let offer = look.action_panel.as_ref().unwrap().offer.as_ref().unwrap();
        assert_eq!(
            (&offer.choose[..], &offer.take[..]),
            (&["offer".to_string()][..], &["burn".to_string()][..])
        );
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert!(Appearance::parse("[action_panel.offer]\nchosen = []").is_err());
    }

    #[test]
    fn an_action_panel_may_say_which_selections_move_a_piece() {
        let look = Appearance::parse(
            r#"format = 32
            games = ["g"]
            [action_panel]
            moves = ["step", "hop"]"#,
        )
        .unwrap();
        let panel = look.action_panel.as_ref().unwrap();
        assert_eq!(panel.moves, ["step", "hop"]);
        assert!(look.problems().is_empty(), "{:?}", look.problems());
    }

    /// A piece's picture is its color's where the look names one, and its own for any other.
    #[test]
    fn a_pieces_picture_is_its_colors_or_its_own() {
        let look = Appearance::parse(
            r#"games = ["g"]
            [pieces.p]
            model = "a"
            picture = "p.png"
            pictures = { green = "p-green.png" }
            [pieces.q]
            model = "a""#,
        )
        .unwrap();
        let all = Appearances(vec![look]);
        assert_eq!(all.piece_picture("g", "p", "green"), Some("p-green.png"));
        assert_eq!(all.piece_picture("g", "p", "red"), Some("p.png"));
        assert_eq!(all.piece_picture("g~x", "p", "red"), Some("p.png"));
        assert_eq!(all.piece_picture("g", "q", "red"), None);
        assert_eq!(all.piece_picture("g", "r", "red"), None);
        assert_eq!(all.piece_picture("h", "p", "red"), None);
    }

    #[test]
    fn the_games_the_private_folder_has_looks_for_are_known() {
        let files = [
            ("appearance/ours.toml", &b"games = [\"ours\"]"[..]),
            (
                "appearance/made-up.toml",
                b"games = [\"made-up\", \"made-up-small\"]",
            ),
            ("models/made-up.glb", b"x"),
        ];
        let all = Appearances::read(files.into_iter(), |f| f.contains("made-up"));
        assert_eq!(all.0.len(), 2);
        assert_eq!(
            all.private_games(),
            std::collections::HashSet::from(["made-up", "made-up-small"].map(String::from))
        );
        assert!(Appearances::built_in().private_games().is_empty());
    }

    #[test]
    fn chess_and_its_variants_are_chessmen_on_a_chessboard() {
        let all = Appearances::built_in();
        for id in [
            "chess",
            "chess-960",
            "chess-crazyhouse",
            "chess-antichess",
            "chess-atomic",
            "chess-alice",
        ] {
            let a = all
                .for_game(id)
                .unwrap_or_else(|| panic!("{id} has a look"));
            assert!(a.board.squares.is_some(), "{id}'s board is checkered");
            for piece in ["pawn", "knight", "bishop", "rook", "queen", "king"] {
                let model = &a.pieces.get(piece).expect(piece).model;
                assert_eq!(
                    model,
                    &format!("models/chess/{piece}.glb"),
                    "{id}'s {piece}"
                );
            }
            assert!(a.tints.contains_key("check"), "{id} marks a king in check");
        }
    }

    /// The game played with the pie rule is made from it by the setup, and its file need not
    /// name that one.
    #[test]
    fn the_final_harvest_is_queens_and_stones_on_a_chessboard() {
        let all = Appearances::built_in();
        let named = &all.for_game("chess-harvest").expect("it has a look").games;
        assert_eq!(named, &["chess-harvest"]);
        for id in ["chess-harvest", "chess-harvest~pie"] {
            let a = all
                .for_game(id)
                .unwrap_or_else(|| panic!("{id} has a look"));
            assert!(a.problems().is_empty(), "{id}: {:?}", a.problems());
            assert!(a.board.squares.is_some(), "{id}'s board is checkered");
            assert_eq!(a.pieces["reaper"].model, "models/chess/queen.glb");
            assert_eq!(a.pieces["gravestone"].model, "models/stone.glb");
            for color in ["black", "blue", "grey"] {
                assert!(a.seats.contains_key(color), "{id} paints {color}");
            }
        }
    }

    /// A game made with setup options, by its id: the game it was made from, cut as the
    /// server cuts it.
    #[test]
    fn an_id_says_the_game_it_was_made_from() {
        assert_eq!(made_from("g~x"), Some("g"));
        assert_eq!(made_from("g-1.0.0~a-b-c"), Some("g-1.0.0"));
        assert_eq!(made_from("g"), None);
        // The first `~` is where the server cuts: what follows is all the choice.
        assert_eq!(made_from("g~x~y"), Some("g"));
        // Nothing on one side is no game made from another.
        for id in ["~x", "g~", "~", "", "~~"] {
            assert_eq!(made_from(id), None, "{id:?}");
        }
        // Whole first, then the game it was made from, and nothing else.
        let asked = std::cell::RefCell::new(Vec::new());
        let none = said_of("g~x~y", |id| {
            asked.borrow_mut().push(id.to_string());
            None::<()>
        });
        assert_eq!(none, None);
        assert_eq!(*asked.borrow(), ["g~x~y", "g"]);
        assert_eq!(said_of("g~x", |id| (id == "g~x").then_some(1)), Some(1));
        assert!(holds_for("g~x", |id| id == "g"));
        assert!(!holds_for("g~", |id| id == "g"));
        assert!(!holds_for("g", |id| id == "g~x"));
    }

    /// Made-up looks, the second set the private folder's.
    fn made_up(ours: &[&str], private: &[&str]) -> Appearances {
        let name = |i: usize, private: bool| {
            let folder = if private { "private" } else { "ours" };
            format!("appearance/{folder}-{i}.toml")
        };
        let files: Vec<(String, &str, bool)> = ours
            .iter()
            .enumerate()
            .map(|(i, text)| (name(i, false), *text, false))
            .chain(
                private
                    .iter()
                    .enumerate()
                    .map(|(i, text)| (name(i, true), *text, true)),
            )
            .collect();
        Appearances::read(
            files
                .iter()
                .map(|(f, text, _)| (f.as_str(), text.as_bytes())),
            |file| files.iter().any(|(f, _, private)| f == file && *private),
        )
    }

    #[test]
    fn a_games_look_holds_for_the_games_made_from_it_with_setup_options() {
        let g = "games = [\"g\", \"g-small\"]\n[board]\nmargin = 2.0";
        let all = made_up(&[g, "games = [\"other\"]"], &[]);
        let look = all.for_game("g").expect("g has one");
        assert!(look.board.margin.is_some());
        for id in ["g~x", "g~a-b-c", "g-small~x", "g~x~y"] {
            assert_eq!(all.for_game(id), Some(look), "{id}");
        }
        // No game with a look is what these were made from.
        for id in ["h~x", "g-large~x", "~g", "g~", "~", "x~g", "gg~x"] {
            assert_eq!(all.for_game(id), None, "{id}");
        }
        // The private folder's looks are found the same way.
        let all = made_up(&["games = [\"other\"]"], &[g]);
        let look = all.for_game("g~x").expect("the private folder's");
        assert!(look.private && look.board.margin.is_some());
        assert_eq!(all.for_game("g~x"), all.for_game("g"));
        assert!(all.for_game("h~x").is_none());
    }

    #[test]
    fn a_look_that_names_a_game_made_with_setup_options_whole_is_that_games() {
        let g = "games = [\"g\"]\n[seats.red]\npaint = [0.1, 0.2, 0.3]";
        let gx = "games = [\"g~x\"]\n[board]\nmargin = 2.0\n[seats.red]\npaint = [0.7, 0.8, 0.9]";
        // Whichever is read first, and whichever folder each is in.
        for all in [
            made_up(&[g, gx], &[]),
            made_up(&[gx, g], &[]),
            made_up(&[g], &[gx]),
            made_up(&[gx], &[g]),
        ] {
            assert!(all.for_game("g~x").unwrap().board.margin.is_some());
            assert!(!all.for_game("g").unwrap().board.margin.is_some());
            assert!(
                !all.for_game("g~y").unwrap().board.margin.is_some(),
                "g's, not g~x's"
            );
            assert_eq!(
                all.seat_paint("g~x", "red", 1),
                Color::srgb(0.7, 0.8, 0.9),
                "everything it says is g~x's"
            );
            assert_eq!(all.seat_paint("g~y", "red", 1), Color::srgb(0.1, 0.2, 0.3));
        }
    }

    #[test]
    fn what_a_look_says_by_game_id_holds_for_the_games_made_from_it_too() {
        let all = made_up(
            &["games = [\"g\", \"h\"]\n\
                 [board.marks]\ng = [\"a1\"]\n\"g~x\" = [\"b2\", \"c3\"]\nh = [\"d4\"]\n\
                 [card.pictures]\ng = \"pictures/blank.png\"\n\"h~x\" = \"pictures/other.png\""],
            &[],
        );
        let look = all.for_game("g").unwrap();
        let marks = |id: &str| -> Vec<&str> {
            let look = all
                .for_game(id)
                .unwrap_or_else(|| panic!("{id} has a look"));
            look.board.marks(id).iter().map(|m| m.at.as_str()).collect()
        };
        assert_eq!(marks("g"), ["a1"]);
        assert_eq!(marks("g~y"), ["a1"], "what its base has");
        assert_eq!(marks("g~x"), ["b2", "c3"], "named whole");
        assert_eq!(marks("h~x"), ["d4"]);
        assert!(look.board.marks("i~x").is_empty());
        assert!(look.board.marks("g~").is_empty());
        assert_eq!(all.card_picture("g"), Some("pictures/blank.png"));
        assert_eq!(all.card_picture("g~y"), Some("pictures/blank.png"));
        assert_eq!(all.card_picture("h"), None);
        assert_eq!(all.card_picture("h~y"), None);
        assert_eq!(all.card_picture("h~x"), Some("pictures/other.png"));
        // A picture for a game made from one of the file's games is the file's to give; one
        // for any other game is a mistake.
        let problems = look.problems().join("; ");
        assert!(!problems.contains("card of h~x: not one"), "{problems}");
        let stray =
            Appearance::parse("games = [\"g\"]\n[card.pictures]\n\"i~x\" = \"pictures/blank.png\"")
                .unwrap();
        let problems = stray.problems().join("; ");
        assert!(problems.contains("card of i~x: not one"), "{problems}");
    }

    #[test]
    fn a_servers_look_holds_for_the_games_made_from_its_game_with_setup_options() {
        assets::add_downloaded("downloads/test-option-card.png", b"x".to_vec());
        let kept = |path: &str| {
            (path == "pictures/g.png").then(|| "downloads/test-option-card.png".to_string())
        };
        let file = |name: &str, text: &str| (format!("appearance/{name}.toml"), text.to_string());
        let two = vec![
            file(
                "g",
                "format = 1\ngames = [\"g\"]\n[board]\nmargin = 2.0\n\
                 [board.marks]\ng = [\"a1\"]\nh = [\"d4\"]\n\
                 [card.pictures]\ng = \"pictures/g.png\"",
            ),
            file("h", "format = 1\ngames = [\"h\", \"i\"]"),
        ];
        // Of two files, the one that names the game it was made from.
        let look = Appearance::downloaded("g~x", &two, kept).unwrap();
        assert!(look.board.margin.is_some());
        assert_eq!(look.games, ["g~x"], "for the game it came with alone");
        assert_eq!(look.board.marks("g~x").len(), 1);
        assert_eq!(look.board.marks("g~x")[0].at, "a1");
        assert_eq!(
            look.card.pictures,
            BTreeMap::from([("g~x".into(), "downloads/test-option-card.png".into())])
        );
        assert_eq!(
            Appearance::downloaded_picture("g~x", &two).as_deref(),
            Some("pictures/g.png")
        );
        assert_eq!(Appearance::downloaded_picture("i~x", &two), None);
        assert!(
            !Appearance::downloaded("i~x", &two, kept)
                .unwrap()
                .board
                .margin
                .is_some()
        );
        // None names it or the game it was made from: no look.
        for id in ["j~x", "~g", "g~"] {
            assert!(Appearance::downloaded(id, &two, kept).is_err(), "{id}");
        }
        // A file that names it whole is read before the one that names its base, and what
        // that file says of it by its id before what it says of its base.
        let mut three = two.clone();
        three.push(file(
            "gx",
            "format = 1\ngames = [\"g~x\"]\n\
             [board.marks]\ng = [\"a1\"]\n\"g~x\" = [\"b2\"]\nh = [\"d4\"]",
        ));
        let look = Appearance::downloaded("g~x", &three, kept).unwrap();
        assert!(!look.board.margin.is_some());
        assert_eq!(look.board.marks("g~x")[0].at, "b2");
        assert!(
            Appearance::downloaded("g~y", &three, kept)
                .unwrap()
                .board
                .margin
                .is_some()
        );
        assert!(
            Appearance::downloaded("g", &three, kept)
                .unwrap()
                .board
                .margin
                .is_some()
        );
    }

    #[test]
    fn a_game_finds_its_appearance_by_id() {
        let all = Appearances::built_in();
        let hex = all.for_game("hex-11").expect("Hex has one");
        assert!(hex.games.iter().any(|g| g == "hex-7"));
        assert!(all.for_game("no-such-game").is_none());
        assert_ne!(
            all.seat_paint("hex-11", "red", 1),
            look::seat_paint("red", 1),
            "Hex's red seat is shown as its stones are"
        );
        assert_eq!(
            all.seat_paint("no-such-game", "red", 1),
            look::seat_paint("red", 1)
        );
    }

    #[test]
    fn a_seat_of_several_colors_has_a_paint_for_each_and_each_is_the_looks() {
        let all = Appearances::built_in();
        let seat = |color: &str, colors: &[&str]| SeatDef {
            seat: 1,
            color: color.into(),
            label: "Warm".into(),
            colors: colors.iter().map(|c| c.to_string()).collect(),
        };
        let look = all.for_game("blooms").expect("Blooms has one");
        let paint = |color: &str| {
            let [r, g, b] = look.seats[color].paint.expect("a paint");
            Color::srgb(r, g, b)
        };
        // Two colors, two paints, in the seat's order: the look's own.
        assert_eq!(
            all.seat_paints("blooms", &seat("red", &["red", "yellow"])),
            [paint("red"), paint("yellow")]
        );
        // One color, one paint.
        assert_eq!(
            all.seat_paints("blooms", &seat("blue", &[])),
            [paint("blue")]
        );
        // A game with no look: the standard look's, by seat.
        assert_eq!(
            all.seat_paints("no-such-game", &seat("red", &["red", "yellow"])),
            [look::seat_paint("red", 1), look::seat_paint("yellow", 1)]
        );
    }

    #[test]
    fn games_on_points_say_so_and_others_are_on_cells() {
        let all = Appearances::built_in();
        for id in ["go-9x9", "go-19x19", "pente", "gomoku", "meridians"] {
            let look = all
                .for_game(id)
                .unwrap_or_else(|| panic!("{id} has a look"));
            assert_eq!(look.board.on, PlayOn::Points, "{id}");
        }
        assert_eq!(all.for_game("hex-11").unwrap().board.on, PlayOn::Cells);
    }

    #[test]
    fn a_go_board_has_its_star_points_for_its_size() {
        let all = Appearances::built_in();
        let marks = |id: &str| -> Vec<String> {
            let look = all.for_game(id).unwrap();
            let marks = look.board.marks(id);
            assert!(
                marks
                    .iter()
                    .all(|m| m.material.is_none() && m.ring.is_none())
            );
            marks.iter().map(|m| m.at.clone()).collect()
        };
        assert_eq!(marks("go-9x9").len(), 5);
        assert_eq!(marks("go-13x13").len(), 5);
        assert_eq!(marks("go-19x19").len(), 9);
        assert!(marks("go-19x19").contains(&"j10".to_string()), "the centre");
        assert!(marks("pente").is_empty());
        assert!(
            all.for_game("hex-11")
                .unwrap()
                .board
                .marks("hex-11")
                .is_empty()
        );
    }

    #[test]
    fn a_mark_is_a_position_or_one_with_a_material_and_a_ring_of_the_files() {
        let look = |marks: &str| {
            Appearance::parse(&format!(
                "format = {FORMAT}\ngames = [\"t\"]\n[board.marks]\nt = [{marks}]\n\
                 [materials.chalk]\ntint = [0.9, 0.9, 0.9]\n\
                 [materials.gold]\ntint = [1.0, 0.8, 0.4]\nmetallic = 1.0\n"
            ))
        };
        let a = look(
            "\"a1\", { at = \"b1\", material = \"chalk\" }, \
             { at = \"c1\", material = \"chalk\", ring = \"gold\" }",
        )
        .unwrap();
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        let said: Vec<_> = a
            .board
            .marks("t")
            .iter()
            .map(|m| (m.at.as_str(), m.material.as_deref(), m.ring.as_deref()))
            .collect();
        assert_eq!(
            said,
            [
                ("a1", None, None),
                ("b1", Some("chalk"), None),
                ("c1", Some("chalk"), Some("gold"))
            ]
        );
        let unmade = look("{ at = \"a1\", ring = \"brass\" }")
            .unwrap()
            .problems();
        assert!(
            unmade.iter().any(|p| p.contains("no material brass")),
            "{unmade:?}"
        );
        assert!(
            look("{ at = \"a1\", glow = true }").is_err(),
            "an unknown key"
        );
        assert!(
            look("{ material = \"chalk\" }").is_err(),
            "a mark is somewhere"
        );
    }

    #[test]
    fn an_action_tray_shows_choices_as_that_many_of_a_piece() {
        let a = Appearance::parse(
            "games = [\"t\"]\n[pieces.round]\nmodel = \"models/stone.glb\"\n\
             [pieces.pawn]\nmodel = \"models/chess/pawn.glb\"\n\
             [[action_tray.choices]]\nchoice = \"take0\"\npiece = \"pawn\"\n\
             [[action_tray.choices]]\nchoice = \"take3\"\npiece = \"round\"\ncount = 3\n",
        )
        .unwrap();
        let tray = a.action_tray.as_ref().unwrap();
        assert_eq!(tray.choice("take0").map(ActionTrayChoice::count), Some(1));
        assert_eq!(tray.choice("take3").map(ActionTrayChoice::count), Some(3));
        assert!(tray.choice("take1").is_none());
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        let b = Appearance::parse(
            "games = [\"t\"]\n[[action_tray.choices]]\nchoice = \"x\"\npiece = \"none\"\n\
             count = 9\n[[action_tray.choices]]\nchoice = \"x\"\npiece = \"none\"\n",
        )
        .unwrap();
        let p = b.problems();
        for want in ["no piece none for x", "a count from 1 to 4", "x twice"] {
            assert!(p.iter().any(|p| p.contains(want)), "{want}: {p:?}");
        }
    }

    #[test]
    fn a_tint_may_glow_on_the_piece_standing_there() {
        let a = Appearance::parse(
            "games = [\"t\"]\n[tints.lead]\nstamp = \"wet\"\nglow = [0.2, 0.4, 0.8]\n\
             [materials.wet]\ntint = [0.5, 0.7, 0.9]\n[tints.alone]\nglow = [1.0, 1.0, 0.0]\n",
        )
        .unwrap();
        assert_eq!(a.tints["lead"].glow, Some([0.2, 0.4, 0.8]));
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        for bad in ["[1.2, 0.0, 0.0]", "[0.0, 0.0, 0.0]"] {
            let b =
                Appearance::parse(&format!("games = [\"t\"]\n[tints.x]\nglow = {bad}\n")).unwrap();
            assert!(
                b.problems().iter().any(|p| p.contains("glow")),
                "{bad}: {:?}",
                b.problems()
            );
        }
        let none = Appearance::parse("games = [\"t\"]\n[tints.x]\nsize = 0.5\n").unwrap();
        assert!(
            none.problems()
                .iter()
                .any(|p| p.contains("a piece, a stamp or a glow"))
        );
    }

    #[test]
    fn a_look_may_say_which_actions_are_always_lit() {
        let plain = Appearance::parse("games = [\"t\"]").unwrap();
        assert!(plain.play.lit.is_empty());
        let a = Appearance::parse("games = [\"t\"]\n[play]\nlit = [\"remove\"]\n").unwrap();
        assert_eq!(a.play.lit, ["remove"]);
        assert!(!a.play.asked);
        let asked = Appearance::parse("games = [\"t\"]\n[play]\nasked = true\n").unwrap();
        // A look made before every selection was the player's to make still says so.
        assert!(Appearance::parse("games = [\"t\"]\n[play]\nchoose_alone = true\n").is_ok());
        assert!(plain.play.at_once.is_empty());
        let sent = Appearance::parse("games = [\"t\"]\n[play]\nat_once = [\"flood\"]\n").unwrap();
        assert_eq!(sent.play.at_once, ["flood"]);
        assert!(asked.play.asked && asked.play.lit.is_empty());
        assert!(Appearance::parse("games = [\"t\"]\n[play]\nglow = [\"remove\"]\n").is_err());
        // A choice shown by badges: their keys, whole or by how they begin, of badges there are.
        let on = Appearance::parse(
            "games = [\"t\"]\n[pieces.hut]\nmodel = \"models/ring.glb\"\nstands = \"fitted\"\n\
             [badges.hut-a]\npiece = \"hut\"\n[play.on_badges]\ngo = [\"hut-*\"]\nstay = [\"hut\"]\n",
        )
        .unwrap();
        assert!(on.play.is_on_badge("go", "hut-a") && !on.play.is_on_badge("go", "tent"));
        assert!(!on.play.is_on_badge("stay", "hut-a") && !on.play.is_on_badge("come", "hut-a"));
        assert_eq!(on.problems(), ["play: no badge for stay"]);
    }

    #[test]
    fn the_clients_own_looks_name_their_games_card_pictures() {
        let all = Appearances::built_in();
        for look in &all.0 {
            assert!(!look.card.pictures.is_empty(), "{:?}", look.games);
            for (game, picture) in &look.card.pictures {
                assert!(look.games.contains(game), "{game}");
                assert!(assets::exists(picture), "{picture}");
            }
        }
        let go = Some("pictures/cards/go-9x9.png");
        assert_eq!(all.card_picture("go-9x9"), go);
        assert_eq!(all.card_picture("no-such-game"), None);
    }

    #[test]
    fn games_of_stones_keep_them_in_bowls() {
        let all = Appearances::built_in();
        for id in ["go-9x9", "meridians", "gomoku"] {
            let bowls = all.for_game(id).unwrap().bowls.as_ref();
            assert!(bowls.is_some_and(|b| assets::exists(&b.model)), "{id}");
        }
        let a = Appearance::parse(
            "games = [\"g\"]\n[bowls]\nmodel = \"models/none.glb\"\nstones = \"models/stone.glb\"\nmaterial = \"missing\"",
        )
        .unwrap();
        assert_eq!(a.problems().len(), 2, "{:?}", a.problems());
    }

    #[test]
    fn a_piece_of_two_sides_names_its_models_parts_and_each_seats_side_up() {
        let all = Appearances::built_in();
        let othello = all.for_game("othello").expect("Othello has one");
        assert!(othello.problems().is_empty(), "{:?}", othello.problems());
        assert!(
            all.for_game("reversi")
                .is_some_and(|a| std::ptr::eq(a, othello)),
            "and an older server's id for it finds the same"
        );
        let disc = &othello.pieces["disc"];
        assert_eq!(disc.up["black"], "dark");
        assert_eq!(disc.up["white"], "light");
        assert!(othello.bowls.is_none(), "no bowls of stones for discs");

        let wrong = |piece: &str| {
            let text =
                format!("games = [\"g\"]\n[materials.m]\ntint = [1, 1, 1]\n[pieces.disc]\n{piece}");
            Appearance::parse(&text).unwrap().problems()
        };
        let disc = "model = \"models/disc_large.glb\"\n";
        assert!(wrong(&format!("{disc}sides = {{ light = \"m\", dark = \"m\" }}")).is_empty());
        // Parts the model does not have; a material the file does not; a side up that is none;
        // a material as well as sides; a side up with no sides.
        for (piece, says) in [
            ("sides = { top = \"m\", dark = \"m\" }", "the model's parts"),
            ("sides = { light = \"m\", dark = \"x\" }", "no material x"),
            (
                "sides = { light = \"m\", dark = \"m\" }\nup = { black = \"top\" }",
                "is no side",
            ),
            (
                "sides = { light = \"m\", dark = \"m\" }\nmaterial = \"m\"",
                "a material and sides",
            ),
            ("up = { black = \"dark\" }", "no sides"),
        ] {
            let problems = wrong(&format!("{disc}{piece}"));
            assert!(
                problems.len() == 1 && problems[0].contains(says),
                "{piece}: {problems:?}"
            );
        }
        // A model of one part has no two sides.
        let stone = wrong("model = \"models/stone.glb\"\nsides = { light = \"m\", dark = \"m\" }");
        assert!(
            stone.iter().any(|p| p.contains("the model's parts")),
            "{stone:?}"
        );
    }

    #[test]
    fn a_piece_drawn_as_a_die_is_the_die() {
        let all = Appearances::built_in();
        let tumbleweed = all.for_game("tumbleweed-11").expect("Tumbleweed has one");
        assert!(
            tumbleweed.problems().is_empty(),
            "{:?}",
            tumbleweed.problems()
        );
        assert!(tumbleweed.pieces["token"].die);
        assert!(
            !all.for_game("tak-5x5").unwrap().pieces["flat"].die,
            "not unless it says"
        );

        let problems = |piece: &str| {
            let text = format!("games = [\"g\"]\n[pieces.token]\ndie = true\n{piece}");
            Appearance::parse(&text).unwrap().problems()
        };
        assert!(problems("model = \"models/die.glb\"").is_empty());
        let stone = problems("model = \"models/stone.glb\"");
        assert!(
            stone.len() == 1 && stone[0].contains("its model is not models/die.glb"),
            "{stone:?}"
        );
    }

    #[test]
    fn each_kind_of_piece_has_its_model_and_how_it_stands() {
        let all = Appearances::built_in();
        let piece = |game: &str, id: &str| {
            all.for_game(game)
                .and_then(|a| a.pieces.get(id))
                .unwrap_or_else(|| panic!("{game}: {id}"))
        };
        // A stone lies as it falls; a block is square to the board; a piece with a face looks
        // across it.
        assert_eq!(piece("hex-11", "stone").stands, Stands::Loose);
        assert_eq!(piece("tak-5x5", "flat").stands, Stands::Square);
        assert_eq!(piece("tak-5x5", "cap").stands, Stands::Upright);
        // Tak's capstone is a pawn, as a game of pawns' is.
        assert_eq!(
            piece("tak-5x5", "cap").model,
            piece("breakthrough", "pawn").model
        );
        assert_eq!(piece("fist", "ace").stands, Stands::Forward);
        assert_ne!(
            piece("tak-5x5", "flat").model,
            piece("tak-5x5", "wall").model
        );
        assert_ne!(
            piece("draughts", "man").model,
            piece("draughts", "king").model
        );
        // One piece id, two games, two models: a file is for the games that agree.
        assert_ne!(
            piece("fist", "pawn").model,
            piece("breakthrough", "pawn").model
        );
        // A piece may be made of something of its own, and a color no seat plays have a look.
        let arrow = piece("amazons", "arrow");
        let look = all.for_game("amazons").unwrap();
        assert!(look.material(arrow.material.as_ref()).is_some());
        // A board may be checkered, and what a move aims at shown as a piece of its own.
        assert!(look.board.squares.is_some() && look.board.border.is_some());
        assert_eq!(look.aimed.as_deref(), Some("arrow"));
        // Its sounds are every game's (`sounds.rs`).
        assert_eq!(look.sounds, SoundLook::default());
        assert!(all.for_game("fist").unwrap().seats.contains_key("green"));
    }

    #[test]
    fn a_figure_may_look_at_the_seat_in_front_and_a_knight_across_the_board() {
        let look = Appearance::parse(&format!(
            "format = {FORMAT}\ngames = [\"g\"]\n\
             [pieces.figure]\nmodel = \"models/card.glb\"\nstands = \"front\"\n\
             [pieces.knight]\nmodel = \"models/chess/knight.glb\"\nstands = \"forward\"\n"
        ))
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert_eq!(look.pieces["figure"].stands, Stands::Front);
        assert_eq!(look.pieces["knight"].stands, Stands::Forward);
        // A way the client does not know is refused, not taken for another.
        assert!(Appearance::parse("games = [\"g\"]\n[pieces.figure]\nstands = \"aside\"").is_err());
    }

    #[test]
    fn a_tint_is_a_piece_of_the_files_or_a_stamp_of_one_of_its_materials() {
        let all = Appearances::built_in();
        let look = all.for_game("courtfall-1.0.0").expect("Courtfall has one");
        assert_eq!(look.tints["green"].piece.as_deref(), Some("green"));
        assert_eq!(look.pieces["green"].stands, Stands::Fitted);
        assert!(
            look.materials
                .contains_key(look.tints["eye"].stamp.as_ref().unwrap())
        );
        assert_eq!(
            look.stock.as_ref().map(|s| s.counts.as_str()),
            Some("tiles_left")
        );
        let a = Appearance::parse(
            r#"
            games = ["g"]
            [tints.green]
            piece = "tile"
            [tints.eye]
            stamp = "ink"
            size = 3.0
            [tints.both]
            piece = "tile"
            stamp = "ink"
            [tints.neither]
            "#,
        )
        .unwrap();
        assert_eq!(a.problems().len(), 5, "{:?}", a.problems());
    }

    fn said_sounds<'a>(look: &'a Appearance, badge: &str) -> [Option<&'a str>; 2] {
        let sounds = &look.badges[badge].sounds;
        [sounds.arrives.as_deref(), sounds.taken.as_deref()]
    }

    #[test]
    fn a_look_may_furnish_the_room_with_its_pieces() {
        let with = |environment: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[environment]\n{environment}\n\
                 [pieces.ring]\nmodel = \"models/chess/rook.glb\"\n\
                 [pieces.ring-red]\nmodel = \"models/chess/rook.glb\"\n\
                 [pieces.guest]\nmodel = \"models/card.glb\"\n"
            ))
            .unwrap()
        };
        let plain = with("pedestal = true");
        assert!(plain.environment.inlay.is_none() && plain.environment.sitter.is_none());
        let whole = with(
            "pedestal = true\ninlay = { piece = \"ring\", seats = { red = \"ring-red\" } }\n\
             sitter = { piece = \"guest\", scale = 40.0, sits_at = 0.01 }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(
            with(
                "inlay = { piece = \"ring\", seats = { red = \"guest\" } }\n\
                 sitter = { piece = \"guest\", scale = 0.0, sits_at = 0.01, gestures = [\"nod\"] }"
            )
            .problems(),
            [
                "environment: an inlay or a sitter, and no pedestal",
                "environment inlay: red's piece guest is none of its model",
                "environment sitter: no clip nod on guest",
                "environment sitter: a scale over 0, and a height to sit at",
            ]
        );
    }

    #[test]
    fn a_piece_may_awaken_in_a_blizzard() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let mut whole = with(
            "rises = [\"call\"]\nblizzard = { eyes = [[0.01, 0.1, 0.0], [-0.01, 0.1, 0.0]], \
             glow = [1.0, 0.1, 0.0], sounds = { gathers = \"sounds/cheer.ogg\", \
             laughs = \"sounds/thump.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let look = whole.pieces["beast"].blizzard.clone().unwrap();
        assert_eq!(look.eyes.len(), 2);
        assert_eq!(look.sounds.files().count(), 2);
        let named = whole.files_mut();
        assert!(named.iter().any(|f| *f == "sounds/thump.ogg"));
        assert_eq!(
            with(
                "sea = {}\nblizzard = { eyes = [[0.0, 3.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]], \
                 glow = [2.0, 0.0, 0.0], sounds = { laughs = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: a sea, but no action it rises by",
                "piece beast: a blizzard, but no action it rises by",
                "piece beast: a sea and a blizzard: it awakens in one of them",
                "piece beast: blizzard: eyes are two at most",
                "piece beast: blizzard: an eye is not on the model",
                "piece beast: blizzard: glow is three numbers from 0 to 1",
                "piece beast: blizzard: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_awaken_out_of_the_ice() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let mut whole = with(
            "rises = [\"call\"]\nicebound = { glow = [0.4, 0.8, 1.0], sounds = { \
             forms = \"sounds/cheer.ogg\", cracks = \"sounds/thump.ogg\", \
             bursts = \"sounds/cheer.ogg\", thaws = \"sounds/thump.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(
            whole
                .files_mut()
                .iter()
                .filter(|f| f.starts_with("sounds/"))
                .count(),
            4
        );
        assert_eq!(
            with(
                "blizzard = {}\nicebound = { glow = [2.0, 0.0, 0.0], \
                 sounds = { thaws = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: a blizzard, but no action it rises by",
                "piece beast: icebound, but no action it rises by",
                "piece beast: icebound, and a sea or a blizzard: it awakens in one of them",
                "piece beast: icebound: glow is three numbers from 0 to 1",
                "piece beast: icebound: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_awaken_out_of_the_dark() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let mut whole = with(
            "rises = [\"call\"]\numbra = { eye = [0.0, 0.05, 0.01], fire = [1.0, 0.4, 0.1], \
             rim = [0.3, 0.3, 0.9], sounds = { gathers = \"sounds/cheer.ogg\", \
             rises = \"sounds/thump.ogg\", wakes = \"sounds/cheer.ogg\", \
             drains = \"sounds/thump.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(whole.pieces["beast"].eyes(), [Vec3::new(0.0, 0.05, 0.01)]);
        assert_eq!(
            whole
                .files_mut()
                .iter()
                .filter(|f| f.starts_with("sounds/"))
                .count(),
            4
        );
        assert_eq!(
            with(
                "icebound = {}\numbra = { eye = [0.0, 3.0, 0.0], rim = [2.0, 0.0, 0.0], \
                 sounds = { drains = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: icebound, but no action it rises by",
                "piece beast: an umbra, but no action it rises by",
                "piece beast: an umbra, and a sea, a blizzard or the ice: it awakens in one of them",
                "piece beast: umbra: the eye is not on the model",
                "piece beast: umbra: rim is three numbers from 0 to 1",
                "piece beast: umbra: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_awaken_out_of_a_mire() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[materials.bark]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let mut whole = with(
            "rises = [\"call\"]\nmire = { maw = [0.0, 0.03, 0.02], moon = [0.7, 0.8, 0.5], \
             glow = [1.0, 0.1, 0.05], young = { model = \"models/rigged_pawn.glb\", \
             material = \"bark\", clip = \"spin\" }, sounds = { gathers = \"sounds/cheer.ogg\", \
             rises = \"sounds/thump.ogg\", wakes = \"sounds/cheer.ogg\", \
             drains = \"sounds/thump.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(whole.pieces["beast"].eyes(), [Vec3::new(0.0, 0.03, 0.02)]);
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
        assert!(files.iter().any(|f| *f == "models/rigged_pawn.glb"));
        assert_eq!(
            with(
                "umbra = {}\nmire = { maw = [0.0, 3.0, 0.0], glow = [2.0, 0.0, 0.0], \
                 young = { model = \"models/chess/pawn.glb\", material = \"moss\", \
                 parts = { eyes = \"bark\" }, clip = \"wakes\" }, \
                 sounds = { drains = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: an umbra, but no action it rises by",
                "piece beast: a mire, but no action it rises by",
                "piece beast: a mire, and a sea, a blizzard, the ice or an umbra: it awakens in one of them",
                "piece beast: mire: the maw is not on the model",
                "piece beast: mire: glow is three numbers from 0 to 1",
                "piece beast: mire: no material moss",
                "piece beast: mire: models/chess/pawn.glb has no part eyes",
                "piece beast: mire: models/chess/pawn.glb has no skeleton",
                "piece beast: mire: models/chess/pawn.glb has no clip wakes",
                "piece beast: mire: no sound sounds/none.ogg",
            ]
        );
        assert_eq!(
            with(
                "rises = [\"call\"]\nmire = { young = { model = \"models/none.glb\", clip = \"wakes\" } }"
            )
            .unwrap()
            .problems(),
            ["piece beast: mire: no model models/none.glb"]
        );
    }

    #[test]
    fn a_piece_may_awaken_in_a_masque_or_out_of_an_abyss() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[materials.stone]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let actor = "{ model = \"models/rigged_pawn.glb\", material = \"stone\", clip = \"spin\" }";
        let sounds = "{ gathers = \"sounds/cheer.ogg\", rises = \"sounds/thump.ogg\", \
                      wakes = \"sounds/cheer.ogg\", closes = \"sounds/thump.ogg\" }";
        for scene in [
            format!(
                "masque = {{ eyes = [[0.01, 0.03, 0.02]], cloth = [0.7, 0.5, 0.1], \
                 sign = [1.0, 0.8, 0.2], stage = {actor}, sounds = {sounds} }}"
            ),
            format!(
                "abyss = {{ eyes = [[0.01, 0.03, 0.02]], hot = [1.0, 0.6, 0.2], \
                 cold = [0.3, 0.1, 0.6], gaze = [0.2, 1.0, 0.4], wrack = {actor}, sounds = {sounds} }}"
            ),
            format!(
                "abyss = {{ eyes = [[0.01, 0.03, 0.02]], wrack = {actor}, within = true, sounds = {sounds} }}"
            ),
        ] {
            let mut whole = with(&format!("rises = [\"call\"]\n{scene}")).unwrap();
            assert!(whole.problems().is_empty(), "{:?}", whole.problems());
            let beast = &whole.pieces["beast"];
            assert_eq!(beast.eyes(), [Vec3::new(0.01, 0.03, 0.02)]);
            assert_eq!(beast.actors().count(), 1);
            let within = beast.abyss.as_ref().is_some_and(|a| a.within);
            assert_eq!(within, scene.contains("within = true"), "only as it says");
            let files = whole.files_mut();
            assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
            assert!(files.iter().any(|f| *f == "models/rigged_pawn.glb"));
        }
        // Every part of either may be left out.
        for scene in ["masque", "abyss"] {
            let plain = with(&format!("rises = [\"call\"]\n{scene} = {{}}")).unwrap();
            assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        }
        assert_eq!(
            with(
                "sea = {}\nmasque = { eyes = [[0.0, 0.1, 0.0], [0.0, 0.1, 0.0], [0.0, 3.0, 0.0]], \
                 sign = [2.0, 0.0, 0.0], stage = { model = \"models/chess/pawn.glb\", clip = \"plays\" } }\n\
                 abyss = { gaze = [0.0, -1.0, 0.0], wrack = { model = \"models/none.glb\", clip = \"wheels\" }, \
                 sounds = { closes = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: a sea, but no action it rises by",
                "piece beast: a masque, but no action it rises by",
                "piece beast: a masque, and another scene: it awakens in one of them",
                "piece beast: an abyss, but no action it rises by",
                "piece beast: an abyss, and another scene: it awakens in one of them",
                "piece beast: masque: more than 2 eyes",
                "piece beast: masque: its eyes are not on the model",
                "piece beast: masque: sign is three numbers from 0 to 1",
                "piece beast: masque: models/chess/pawn.glb has no skeleton",
                "piece beast: masque: models/chess/pawn.glb has no clip plays",
                "piece beast: abyss: gaze is three numbers from 0 to 1",
                "piece beast: abyss: no model models/none.glb",
                "piece beast: abyss: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_awaken_within_a_pyramid_of_light() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
            .unwrap()
        };
        let mut whole = with(
            "rises = [\"call\"]\npyramid = { eye = [0.01, 0.03, 0.02], stone = [0.2, 1.0, 0.4], \
             gaze = [0.6, 1.0, 0.5], sounds = { gathers = \"sounds/cheer.ogg\", \
             rises = \"sounds/thump.ogg\", opens = \"sounds/cheer.ogg\", bursts = \"sounds/thump.ogg\" } }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(whole.pieces["beast"].eyes(), [Vec3::new(0.01, 0.03, 0.02)]);
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
        // All of it may be left out.
        let plain = with("rises = [\"call\"]\npyramid = {}");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(
            with(
                "abyss = {}\npyramid = { eye = [0.0, 3.0, 0.0], gaze = [2.0, 0.0, 0.0], \
                 sounds = { opens = \"sounds/none.ogg\" } }"
            )
            .problems(),
            [
                "piece beast: an abyss, but no action it rises by",
                "piece beast: an abyss, and another scene: it awakens in one of them",
                "piece beast: a pyramid, but no action it rises by",
                "piece beast: pyramid: its eyes are not on the model",
                "piece beast: pyramid: gaze is three numbers from 0 to 1",
                "piece beast: pyramid: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_come_through_a_gateway() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
            .unwrap()
        };
        let mut whole = with(
            "rises = [\"call\"]\ngateway = { light = [1.0, 0.8, 0.4], sky = [0.4, 0.2, 1.0], \
             sounds = { gathers = \"sounds/cheer.ogg\", turns = \"sounds/thump.ogg\", \
             opens = \"sounds/cheer.ogg\", bursts = \"sounds/thump.ogg\" } }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
        // All of it may be left out.
        let plain = with("rises = [\"call\"]\ngateway = {}");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(
            with(
                "pyramid = {}\ngateway = { sky = [2.0, 0.0, 0.0], \
                 sounds = { turns = \"sounds/none.ogg\" } }"
            )
            .problems(),
            [
                "piece beast: a pyramid, but no action it rises by",
                "piece beast: a pyramid, and another scene: it awakens in one of them",
                "piece beast: a gateway, but no action it rises by",
                "piece beast: gateway: sky is three numbers from 0 to 1",
                "piece beast: gateway: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_be_born_of_the_first_slime() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
            .unwrap()
        };
        let mut whole = with(
            "rises = [\"call\"]\ngenesis = { flesh = [0.8, 0.4, 0.5], glow = [0.8, 1.0, 0.4], \
             slime = [0.3, 0.4, 0.3], sounds = { wells = \"sounds/cheer.ogg\", \
             stones = \"sounds/thump.ogg\", divides = \"sounds/cheer.ogg\", \
             wakes = \"sounds/thump.ogg\", returns = \"sounds/cheer.ogg\" } }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(whole.pieces["beast"].actors().count(), 0);
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 5);
        // All of it may be left out.
        let plain = with("rises = [\"call\"]\ngenesis = {}");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(
            with(
                "gateway = {}\ngenesis = { slime = [2.0, 0.0, 0.0], \
                 stones = { model = \"models/none.glb\", clip = \"stands\" }, \
                 sounds = { divides = \"sounds/none.ogg\" } }"
            )
            .problems(),
            [
                "piece beast: a gateway, but no action it rises by",
                "piece beast: a gateway, and another scene: it awakens in one of them",
                "piece beast: a genesis, but no action it rises by",
                "piece beast: genesis: slime is three numbers from 0 to 1",
                "piece beast: genesis: no model models/none.glb",
                "piece beast: genesis: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_have_slept_under_a_heap_of_stone() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
            .unwrap()
        };
        let mut whole = with(
            "rises = [\"call\"]\nslumber = { eyes = [[0.01, 0.05, 0.02], [-0.01, 0.05, 0.02]], \
             mouth = [0.0, 0.04, 0.02], light = [1.0, 0.5, 0.1], gaze = [1.0, 0.8, 0.2], \
             sounds = { gathers = \"sounds/cheer.ogg\", opens = \"sounds/thump.ogg\", \
             yawns = \"sounds/cheer.ogg\", wakes = \"sounds/thump.ogg\" } }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
        // The mouth comes after the eyes.
        let eyes = whole.pieces["beast"].eyes();
        assert_eq!((eyes.len(), eyes[2]), (3, Vec3::new(0.0, 0.04, 0.02)));
        // All of it may be left out.
        let plain = with("rises = [\"call\"]\nslumber = {}");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(
            with(
                "gateway = {}\nslumber = { gaze = [2.0, 0.0, 0.0], mouth = [0.0, 3.0, 0.0], \
                 sounds = { yawns = \"sounds/none.ogg\" } }"
            )
            .problems(),
            [
                "piece beast: a gateway, but no action it rises by",
                "piece beast: a gateway, and another scene: it awakens in one of them",
                "piece beast: a slumber, but no action it rises by",
                "piece beast: slumber: gaze is three numbers from 0 to 1",
                "piece beast: slumber: no sound sounds/none.ogg",
                "piece beast: slumber: its mouth is not on the model",
            ]
        );
    }

    #[test]
    fn a_piece_may_come_down_with_the_moon() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
            .unwrap()
        };
        let mut whole = with(
            "rises = [\"call\"]\nmoonlit = { eyes = [[0.01, 0.05, 0.02], [-0.01, 0.05, 0.02]], \
             moon = [0.0, 0.04, 0.0], round = 0.009, pale = [0.8, 0.9, 1.0], gaze = [0.6, 1.0, 0.2], \
             sounds = { gathers = \"sounds/cheer.ogg\", leaps = \"sounds/thump.ogg\", \
             opens = \"sounds/cheer.ogg\", wakes = \"sounds/thump.ogg\" } }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
        // The moon it bears comes after the eyes, and a place on its edge.
        let eyes = whole.pieces["beast"].eyes();
        assert_eq!((eyes.len(), eyes[2]), (4, Vec3::new(0.0, 0.04, 0.0)));
        assert!((eyes[3].distance(eyes[2]) - 0.009).abs() < 1e-6);
        // All of it may be left out.
        let plain = with("rises = [\"call\"]\nmoonlit = {}");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(
            with(
                "slumber = {}\nmoonlit = { gaze = [2.0, 0.0, 0.0], moon = [0.0, 3.0, 0.0], round = 0.2, \
                 sounds = { leaps = \"sounds/none.ogg\" } }"
            )
            .problems(),
            [
                "piece beast: a slumber, but no action it rises by",
                "piece beast: a slumber, and another scene: it awakens in one of them",
                "piece beast: a moon, but no action it rises by",
                "piece beast: moonlit: gaze is three numbers from 0 to 1",
                "piece beast: moonlit: no sound sounds/none.ogg",
                "piece beast: moonlit: the moon it bears is not on the model",
                "piece beast: moonlit: round is from 0.001 to 0.1",
            ]
        );
    }

    #[test]
    fn a_piece_may_awaken_out_of_a_star() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let mut whole = with(
            "rises = [\"call\"]\nnova = { act = \"union\", eyes = [[0.01, 0.05, 0.02], [-0.01, 0.05, 0.02]], \
             heart = [0.0, 0.04, 0.0], hot = [1.0, 0.5, 0.2], cold = [0.4, 0.4, 1.0], \
             sounds = { gathers = \"sounds/cheer.ogg\", meets = \"sounds/thump.ogg\", \
             bursts = \"sounds/cheer.ogg\", opens = \"sounds/thump.ogg\", closes = \"sounds/cheer.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 5);
        // Its heart comes after its eyes.
        let eyes = whole.pieces["beast"].eyes();
        assert_eq!((eyes.len(), eyes[2]), (3, Vec3::new(0.0, 0.04, 0.0)));
        // All of it may be left out, and it bursts then.
        let plain = with("rises = [\"call\"]\nnova = {}").unwrap();
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        let act = plain.pieces["beast"].nova.as_ref().unwrap().act;
        assert_eq!(act, crate::nova::Act::Burst);
        assert!(with("rises = [\"call\"]\nnova = { act = \"fizzle\" }").is_err());
        assert_eq!(
            with(
                "moonlit = {}\nnova = { hot = [2.0, 0.0, 0.0], heart = [0.0, 3.0, 0.0], \
                 sounds = { bursts = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: a moon, but no action it rises by",
                "piece beast: a moon, and another scene: it awakens in one of them",
                "piece beast: a star, but no action it rises by",
                "piece beast: nova: hot is three numbers from 0 to 1",
                "piece beast: nova: no sound sounds/none.ogg",
                "piece beast: nova: its heart is not on the model",
            ]
        );
    }

    #[test]
    fn a_piece_may_be_raised_out_of_a_burning_shaft() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        let mut whole = with(
            "rises = [\"call\"]\nhellmouth = { torch = [0.0, 0.05, 0.01], light = [1.0, 0.5, 0.2], \
             deep = [1.0, 0.2, 0.1], sounds = { kindles = \"sounds/cheer.ogg\", \
             falls = \"sounds/thump.ogg\", rises = \"sounds/cheer.ogg\", wakes = \"sounds/thump.ogg\", \
             closes = \"sounds/cheer.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 5);
        assert_eq!(whole.pieces["beast"].eyes(), [Vec3::new(0.0, 0.05, 0.01)]);
        // All of it may be left out, and no torch is lit then.
        let plain = with("rises = [\"call\"]\nhellmouth = {}").unwrap();
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert!(plain.pieces["beast"].eyes().is_empty());
        assert!(with("rises = [\"call\"]\nhellmouth = { horns = 2 }").is_err());
        assert_eq!(
            with(
                "nova = {}\nhellmouth = { deep = [2.0, 0.0, 0.0], torch = [0.0, 3.0, 0.0], \
                 sounds = { falls = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: a star, but no action it rises by",
                "piece beast: a star, and another scene: it awakens in one of them",
                "piece beast: a hellmouth, but no action it rises by",
                "piece beast: hellmouth: deep is three numbers from 0 to 1",
                "piece beast: hellmouth: no sound sounds/none.ogg",
                "piece beast: hellmouth: its torch is not on the model",
            ]
        );
    }

    #[test]
    fn a_small_piece_may_spring_up_and_one_sent_may_have_stars_round_its_head() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n{rest}\n[pieces.imp]\nmodel = \"models/chess/rook.glb\"\n"
            ))
        };
        let plain = with("[dazed]").unwrap();
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert!(plain.dazed.is_some() && plain.pieces["imp"].spring.is_none());
        let mut whole = Appearance::parse(
            "games = [\"g\"]\n[dazed]\npaint = [0.3, 0.6, 1.0]\nsound = \"sounds/cheer.ogg\"\n\
             [sounds]\npasses = \"sounds/key.ogg\"\nfails = \"sounds/taken.ogg\"\n\
             [pieces.imp]\nmodel = \"models/chess/rook.glb\"\n\
             spring = { earth = [0.2, 0.1, 0.1], dust = [0.6, 0.5, 0.4], sound = \"sounds/tock.ogg\" }\n",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let breach = whole.pieces["imp"].spring.as_ref().unwrap().breach();
        assert_eq!(breach.sounds.bursts.as_deref(), Some("sounds/tock.ogg"));
        assert_eq!(breach.earth, Some([0.2, 0.1, 0.1]));
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 4);
        let wrong = Appearance::parse(
            "games = [\"g\"]\n[dazed]\npaint = [0.3, 0.6, 2.0]\nsound = \"sounds/none.ogg\"\n\
             [sounds]\npasses = \"sounds/none.ogg\"\n\
             [pieces.imp]\nmodel = \"models/chess/rook.glb\"\nspring = { dust = [0.0, 0.0, 2.0] }\n",
        )
        .unwrap();
        assert_eq!(
            wrong.problems(),
            [
                "dazed: paint is three numbers from 0 to 1",
                "dazed: no sound sounds/none.ogg",
                "piece imp: spring: dust is three numbers from 0 to 1",
                "sounds: no file sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_rite_may_be_shown_over_the_whole_map() {
        let with = |rite: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[rite]\n{rite}\n[pieces.imp]\nmodel = \"models/chess/rook.glb\"\n"
            ))
            .unwrap()
        };
        let plain = with("");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(plain.rite, Some(RiteLook::default()));
        let mut whole = with(
            "light = [1.0, 0.8, 0.6]\nsounds = { gathers = \"sounds/cheer.ogg\", breaks = \"sounds/thump.ogg\" }",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 2);
        let wrong = with("light = [1.0, 0.8, 6.0]\nsounds = { breaks = \"sounds/none.ogg\" }");
        assert_eq!(
            wrong.problems(),
            [
                "rite: light is three numbers from 0 to 1",
                "rite: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn an_area_may_be_seen_scourged() {
        let with = |scourge: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[scourge]\n{scourge}\n[pieces.imp]\nmodel = \"models/chess/rook.glb\"\n"
            ))
            .unwrap()
        };
        let plain = with("");
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        assert_eq!(plain.scourge, Some(ScourgeLook::default()));
        let mut whole = with(
            "light = [0.6, 0.2, 1.0]\n[scourge.sounds]\ntears = \"sounds/cheer.ogg\"\n\
             burns = \"sounds/thump.ogg\"\nshuts = \"sounds/thump.ogg\"",
        );
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 3);
        let wrong = with("light = [0.6, -0.2, 1.0]\nsounds = { burns = \"sounds/none.ogg\" }");
        assert_eq!(
            wrong.problems(),
            [
                "scourge: light is three numbers from 0 to 1",
                "scourge: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_break_up_through_the_ground_where_it_goes() {
        let with = |rest: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[materials.stone]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{rest}"
            ))
        };
        // Beside any other scene, and with every part of it left out.
        let plain = with("rises = [\"call\"]\nsea = {}\nbreach = {}").unwrap();
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        let mut whole = with(
            "breach = { maw = [0.0, 0.03, 0.01], earth = [0.2, 0.1, 0.1], dust = [0.6, 0.5, 0.4], \
             glow = [0.4, 0.8, 0.8], wreck = { model = \"models/rigged_pawn.glb\", \
             material = \"stone\", clip = \"spin\" }, sounds = { rumbles = \"sounds/groan.ogg\", \
             bursts = \"sounds/thump.ogg\", swallows = \"sounds/cheer.ogg\", closes = \"sounds/tick.ogg\", \
             stirs = \"sounds/rise.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        assert_eq!(whole.pieces["beast"].actors().count(), 1);
        // Its maw is no eye of a scene it awakens in.
        assert!(whole.pieces["beast"].eyes().is_empty());
        let files = whole.files_mut();
        assert_eq!(files.iter().filter(|f| f.starts_with("sounds/")).count(), 5);
        assert!(files.iter().any(|f| *f == "models/rigged_pawn.glb"));
        assert_eq!(
            with(
                "breach = { maw = [0.0, 3.0, 0.0], glow = [0.0, 0.0, 2.0], \
                 wreck = { model = \"models/none.glb\", material = \"moss\", clip = \"flies\" }, \
                 sounds = { bursts = \"sounds/none.ogg\" } }"
            )
            .unwrap()
            .problems(),
            [
                "piece beast: breach: its eyes are not on the model",
                "piece beast: breach: glow is three numbers from 0 to 1",
                "piece beast: breach: no material moss",
                "piece beast: breach: no model models/none.glb",
                "piece beast: breach: no sound sounds/none.ogg",
            ]
        );
    }

    #[test]
    fn a_piece_may_rise_out_of_a_sea() {
        let with = |sea: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.beast]\nmodel = \"models/chess/rook.glb\"\n{sea}"
            ))
        };
        assert!(with("").unwrap().pieces["beast"].sea.is_none());
        // Every part of it may be left out.
        let plain = with("rises = [\"call\"]\nsea = {}").unwrap();
        assert_eq!(plain.pieces["beast"].sea, Some(SeaLook::default()));
        assert!(plain.problems().is_empty(), "{:?}", plain.problems());
        let whole = with(
            "rises = [\"call\"]\nsea = { water = [0.0, 0.2, 0.3], glow = [0.4, 1.0, 0.7], \
             sounds = { gathers = \"sounds/tick.ogg\", ebbs = \"sounds/tock.ogg\" } }",
        )
        .unwrap();
        assert!(whole.problems().is_empty(), "{:?}", whole.problems());
        let sea = whole.pieces["beast"].sea.as_ref().unwrap();
        assert_eq!(sea.water, Some([0.0, 0.2, 0.3]));
        assert_eq!(
            sea.sounds.files().collect::<Vec<_>>(),
            ["sounds/tick.ogg", "sounds/tock.ogg"]
        );
        // They are among the files it names, as a server's look that brings its own needs.
        let mut brought = whole.clone();
        for file in brought.files_mut() {
            *file = format!("downloads/{file}");
        }
        assert_eq!(
            brought.pieces["beast"]
                .sea
                .as_ref()
                .unwrap()
                .sounds
                .files()
                .collect::<Vec<_>>(),
            ["downloads/sounds/tick.ogg", "downloads/sounds/tock.ogg"]
        );
        let wrong =
            with("sea = { glow = [0.4, 1.5, 0.7], sounds = { wakes = \"sounds/none.ogg\" } }")
                .unwrap();
        assert_eq!(
            wrong.problems(),
            [
                "piece beast: a sea, but no action it rises by",
                "piece beast: sea: glow is three numbers from 0 to 1",
                "piece beast: sea: no sound sounds/none.ogg",
            ]
        );
        assert!(
            with("sea = { waves = 3 }").is_err(),
            "a key it does not have"
        );
    }

    #[test]
    fn a_badge_is_a_piece_of_the_files() {
        let a = Appearance::parse(
            r#"
            games = ["g"]
            [pieces.tower]
            model = "models/chess/rook.glb"
            [badges.tower-red]
            piece = "tower"
            [badges.tower-blue]
            piece = "keep"
            "#,
        )
        .unwrap();
        assert_eq!(a.badges["tower-red"].piece, "tower");
        assert_eq!(a.badges["tower-red"].carries, None);
        assert_eq!(a.problems(), ["badge tower-blue: no piece keep"]);
        // It may go over another badge's piece, and its coming be news to every seat.
        let over = |covers: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.tower]\nmodel = \"models/chess/rook.glb\"\n\
                 [badges.tower-red]\npiece = \"tower\"\n\
                 [badges.snow]\npiece = \"tower\"\ncovers = \"{covers}\"\nheralded = true"
            ))
            .unwrap()
        };
        let snow = over("tower-red");
        assert!(snow.badges["snow"].heralded && !snow.badges["tower-red"].heralded);
        assert!(snow.problems().is_empty(), "{:?}", snow.problems());
        for no in ["snow", "tower-blue"] {
            assert_eq!(
                over(no).problems(),
                [format!(
                    "badge snow: covers {no}, which is no badge it can cover"
                )]
            );
        }
        // It may have a place of its own on an area of a picture board, on the picture.
        let apart = |cell: &str, x: f32| {
            Appearance::parse(&format!(
                "{}\n[pieces.tower]\nmodel = \"models/chess/rook.glb\"\n\
                 [badges.tower-red]\npiece = \"tower\"\nat = {{ {cell} = [{x}, 1] }}",
                crate::areas::MADE_UP
            ))
            .unwrap()
        };
        assert!(apart("hook", 3.5).problems().is_empty());
        for no in [apart("shoal", 3.5), apart("hook", 8.5)] {
            let problems = no.problems();
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].contains("which is no area of the picture's"));
        }
        // It may be numbered, by position: what the client can write.
        let numbered = |says: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[pieces.tower]\nmodel = \"models/chess/rook.glb\"\n\
                 [badges.tower-red]\npiece = \"tower\"\nlabels = {{ hook = \"{says}\" }}"
            ))
            .unwrap()
        };
        assert_eq!(numbered("1-2").badges["tower-red"].labels["hook"], "1-2");
        let built = Appearance::parse(
            "games = [\"g\"]\n[pieces.tower]\nmodel = \"models/ring.glb\"\n\
             [badges.tower-red]\npiece = \"tower\"\npieces = { hook = \"tower\", isles = \"hut\" }",
        )
        .unwrap();
        assert_eq!(built.badges["tower-red"].pieces["hook"], "tower");
        assert!(
            built
                .problems()
                .contains(&"badge tower-red: no piece hut".to_string())
        );
        assert!(numbered("1-2").problems().is_empty());
        assert_eq!(numbered("one or two").problems().len(), 1);
        // It may carry a piece of its position: the kind the view names, of a color.
        let carries = Appearance::parse(
            "games = [\"g\"]\n[pieces.tower]\nmodel = \"models/chess/rook.glb\"\n\
             [badges.tower-red]\npiece = \"tower\"\n\
             carries = { kinds = \"keepers\", color = \"red\" }",
        )
        .unwrap();
        let said = carries.badges["tower-red"].carries.as_ref().unwrap();
        assert_eq!(
            (said.kinds.as_str(), said.color.as_str()),
            ("keepers", "red")
        );
        assert!(carries.problems().is_empty(), "{:?}", carries.problems());
        // It may be heard as it comes and as it goes: files of the client's, fetched as every
        // other the look names is.
        assert_eq!(said_sounds(&a, "tower-red"), [None, None]);
        let mut heard = Appearance::parse(
            "games = [\"g\"]\n[pieces.tower]\nmodel = \"models/chess/rook.glb\"\n\
             [badges.tower-red]\npiece = \"tower\"\n\
             sounds = { arrives = \"sounds/thump.ogg\", taken = \"sounds/none.ogg\" }",
        )
        .unwrap();
        assert_eq!(
            said_sounds(&heard, "tower-red"),
            [Some("sounds/thump.ogg"), Some("sounds/none.ogg")]
        );
        assert_eq!(
            heard.problems(),
            ["badge tower-red: no sound sounds/none.ogg"]
        );
        let files: Vec<String> = heard.files_mut().into_iter().map(|f| f.clone()).collect();
        for file in ["sounds/thump.ogg", "sounds/none.ogg"] {
            assert!(files.iter().any(|f| f == file), "{file} of {files:?}");
        }
        assert!(
            Appearance::parse(
                "games = [\"g\"]\n[badges.x]\npiece = \"p\"\nsounds = { moves = \"a.ogg\" }"
            )
            .is_err()
        );
        for half in [
            "kinds = \"keepers\"",
            "color = \"red\"",
            "kinds = \"k\", color = \"c\", on = 1",
        ] {
            let text =
                format!("games = [\"g\"]\n[badges.x]\npiece = \"p\"\ncarries = {{ {half} }}");
            assert!(Appearance::parse(&text).is_err(), "{half}");
        }
        // A badge says its piece, and nothing this client does not know.
        assert!(Appearance::parse("games = [\"g\"]\n[badges.x]").is_err());
        assert!(
            Appearance::parse("games = [\"g\"]\n[badges.x]\npiece = \"p\"\nstamp = \"ink\"")
                .is_err()
        );
    }

    #[test]
    fn a_supply_may_lie_flat_and_be_counted_in_the_view() {
        let flat = Appearance::parse("games = [\"g\"]\n[supply]\nlie = \"flat\"").unwrap();
        let supply = flat.supply.as_ref().unwrap();
        assert_eq!((supply.lie, supply.counted()), (Lie::Flat, None));
        assert!(flat.problems().is_empty(), "{:?}", flat.problems());
        let counted =
            Appearance::parse("games = [\"g\"]\n[supply]\ncounter = \"stock\"\ntake = \"add\"")
                .unwrap();
        let supply = counted.supply.as_ref().unwrap();
        assert_eq!(supply.lie, Lie::Edge, "on its edge unless the look says");
        assert_eq!(supply.counted(), Some(("stock", "add")));
        let half = Appearance::parse("games = [\"g\"]\n[supply]\ncounter = \"stock\"").unwrap();
        assert_eq!(half.problems().len(), 1, "{:?}", half.problems());
        assert!(Appearance::parse("games = [\"g\"]\n[supply]\nlie = \"askew\"").is_err());
        assert!(!supply.off_table, "laid on the table unless the look says");
        let off = Appearance::parse("games = [\"g\"]\n[supply]\noff_table = true").unwrap();
        assert!(off.supply.as_ref().unwrap().off_table);
        assert!(off.problems().is_empty(), "{:?}", off.problems());
    }

    #[test]
    fn a_piece_may_leave_another_and_a_score_be_kept_on_a_wide_margin() {
        let a = Appearance::parse(
            r#"
            games = ["g"]
            [board]
            margin = 2.2
            [pieces.ring]
            model = "models/ring.glb"
            leaves = "disc"
            [pieces.disc]
            model = "models/disc.glb"
            [score]
            counter = "rings"
            piece = "ring"
            "#,
        )
        .unwrap();
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        assert_eq!(a.board.margin, Some(2.2));
        assert_eq!(a.pieces["ring"].leaves.as_deref(), Some("disc"));
        let score = a.score.as_ref().unwrap();
        assert_eq!(
            (score.counter.as_str(), score.piece.as_str()),
            ("rings", "ring")
        );

        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [board]
            margin = 9.0
            [pieces.ring]
            model = "models/ring.glb"
            leaves = "ring"
            [pieces.disc]
            model = "models/disc.glb"
            leaves = "nothing"
            [score]
            counter = "rings"
            piece = "absent"
            "#,
        )
        .unwrap();
        assert_eq!(wrong.problems().len(), 4, "{:?}", wrong.problems());
    }

    #[test]
    fn a_board_may_be_rounder_and_a_tallys_flame_burn_to_a_count_within_bounds() {
        let look = |board: &str, burns: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[board]\n{board}\n[pieces.brazier]\nmodel = \"models/stone.glb\"\n\
                 [tallies]\n[[tallies.counters]]\ncounter = \"power\"\npiece = \"brazier\"\n\
                 at = [0.0, 0.0]\n{burns}"
            ))
            .unwrap()
        };
        let fine = look("round = 0.009", "burns = 20");
        assert_eq!(fine.board.round, Some(0.009));
        assert_eq!(fine.tallies.as_ref().unwrap().counters[0].burns, Some(20));
        let said = |a: &Appearance, what: &str| a.problems().iter().any(|p| p.contains(what));
        assert!(
            !said(&fine, "round") && !said(&fine, "burns"),
            "{:?}",
            fine.problems()
        );
        let plain = look("", "");
        assert_eq!(
            (plain.board.round, plain.tallies.unwrap().counters[0].burns),
            (None, None)
        );
        for wrong in [
            look("round = 0.02", "burns = 0"),
            look("round = -0.001", "burns = 1001"),
        ] {
            assert!(
                said(&wrong, "board: round from 0 to"),
                "{:?}",
                wrong.problems()
            );
            assert!(
                said(&wrong, "power's burns from 1 to"),
                "{:?}",
                wrong.problems()
            );
        }
    }

    #[test]
    fn a_board_may_be_of_a_material_with_emblems_set_into_a_wide_margin() {
        let a = Appearance::parse(
            r#"
            format = 21
            games = ["g"]
            [board]
            margin = 6.0
            material = "slate"
            [materials.slate]
            tint = [0.1, 0.1, 0.12]
            [pieces.dais]
            model = "models/ring.glb"
            rests_at = 0.003
            [pieces.sign]
            model = "models/stone.glb"
            [emblems]
            size = 2.5
            sunk = 0.0015
            light = 0.0125
            [emblems.seats.green]
            base = "dais"
            piece = "sign"
            [emblems.seats.blue]
            base = "dais"
            "#,
        )
        .unwrap();
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        assert_eq!(a.board.material.as_deref(), Some("slate"));
        assert_eq!(a.board.margin, Some(MARGIN_MOST));
        let emblems = a.emblems.as_ref().unwrap();
        assert_eq!(emblems.scale(), 2.5);
        assert_eq!((emblems.sunk, emblems.light), (Some(0.0015), Some(0.0125)));
        assert_eq!(emblems.seats["green"].base, "dais");
        assert_eq!(emblems.seats["green"].piece.as_deref(), Some("sign"));
        assert_eq!(emblems.seats["blue"].piece, None);
        // As large as their pieces, without a size.
        assert_eq!(EmblemsLook::default().scale(), 1.0);

        // A material and pieces it has not, a size and a light out of range, a base sunk
        // deeper than it is tall (a ring is 4 mm), and a margin wider than the widest.
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [board]
            margin = 6.5
            material = "absent"
            [pieces.dais]
            model = "models/ring.glb"
            [emblems]
            size = 9.0
            sunk = 0.005
            light = 0.0
            [emblems.seats.green]
            base = "dais"
            piece = "nothing"
            [emblems.seats.blue]
            base = "nowhere"
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "board: no material absent",
            "board: a margin from 0.5 to 6",
            "emblems: a size from 0.3 to 3",
            "emblems: light is how far out it rises, above nothing",
            "emblems: no piece nothing for green",
            "emblems: no piece nowhere for blue",
            "emblems: sunk 0.005 is not between the foot and the top of dais",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert_eq!(problems.len(), 7, "{problems:?}");
        // Emblems for no seat are a mistake too.
        let none = Appearance::parse("games = [\"g\"]\n[emblems]\nsize = 2").unwrap();
        assert_eq!(none.problems(), ["emblems: for no seat"]);
    }

    #[test]
    fn a_choice_among_orders_of_the_seats_may_be_shown_as_wheels() {
        let a = Appearance::parse(
            r#"
            format = 22
            games = ["g"]
            [pieces.dial]
            model = "models/ring.glb"
            rests_at = 0.002
            [pieces.back]
            model = "models/ring.glb"
            [pieces.sign]
            model = "models/stone.glb"
            [wheels]
            order = "ways"
            radius = 0.012
            size = 0.4
            [wheels.seats]
            green = "sign"
            blue = "sign"
            [wheels.choices.left]
            base = "dial"
            [wheels.choices.right]
            base = "back"
            way = "counter-clockwise"
            "#,
        )
        .unwrap();
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        let wheels = a.wheels.as_ref().unwrap();
        assert_eq!((wheels.order.as_str(), wheels.radius), ("ways", 0.012));
        assert_eq!(wheels.scale(), 0.4);
        assert_eq!(wheels.seats["green"], "sign");
        assert_eq!(wheels.choices["left"].way, Way::Clockwise);
        assert_eq!(wheels.choices["right"].way, Way::CounterClockwise);
        assert_eq!(wheels.choices["right"].base, "back");
        // As large as on the board, without a size.
        let plain = WheelsLook {
            size: None,
            ..wheels.clone()
        };
        assert_eq!(plain.scale(), 1.0);

        // No map and no radius, a size out of range, pieces it has not.
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [pieces.dial]
            model = "models/ring.glb"
            [wheels]
            order = ""
            radius = 0.0
            size = 0.05
            [wheels.seats]
            green = "nothing"
            [wheels.choices.left]
            base = "nowhere"
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "wheels: order names the view's map of the orders",
            "wheels: radius is how far out the seats' pieces lie, above nothing",
            "wheels: a size from 0.1 to 3",
            "wheels: no piece nowhere for left",
            "wheels: no piece nothing for green",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert_eq!(problems.len(), 5, "{problems:?}");
        // Wheels for no choice are a mistake too, and a way round that is neither.
        let none = Appearance::parse("games = [\"g\"]\n[wheels]\norder = \"o\"\nradius = 0.01");
        assert_eq!(none.unwrap().problems(), ["wheels: from 1 to 4 choices"]);
        assert!(
            Appearance::parse(
                "games = [\"g\"]\n[wheels]\norder = \"o\"\nradius = 0.01\n\
                 [wheels.choices.a]\nbase = \"b\"\nway = \"widdershins\""
            )
            .is_err()
        );
    }

    /// The choices that name a seat are shown by its emblem, and a layer's button by an icon.
    #[test]
    fn a_choice_may_pick_a_seat_and_a_layer_have_an_icon() {
        let parse = |color: &str, icon: &str| {
            Appearance::parse(&format!(
                r#"
                format = 61
                games = ["g"]
                [pieces.dial]
                model = "models/ring.glb"
                [emblems.seats.green]
                base = "dial"
                [wheels]
                order = "ways"
                radius = 0.012
                [wheels.picks]
                first-green = "{color}"
                [wheels.choices.left]
                base = "dial"
                [materials.map]
                albedo = "textures/wood/teak_albedo.jpg"
                [board]
                on = "areas"
                [board.areas]
                picture = "map"
                size = [0.6, 0.4]
                canvas = [600, 400]
                [[board.areas.layers]]
                material = "map"
                label = "Names"
                icon = "{icon}"
                "#
            ))
            .unwrap()
        };
        let mut good = parse("green", "textures/icons/layers_albedo.png");
        assert_eq!(good.wheels.as_ref().unwrap().picks["first-green"], "green");
        let named = good.files_mut();
        assert!(
            named
                .iter()
                .any(|f| *f == "textures/icons/layers_albedo.png")
        );
        let said = parse("blue", "nowhere.png").problems();
        for wrong in [
            "wheels: no emblem for blue, which first-green picks",
            "board: no icon nowhere.png for the layer Names",
        ] {
            assert!(said.iter().any(|p| p == wrong), "{wrong}: {said:?}");
        }
        let good = good.problems();
        assert!(
            !good
                .iter()
                .any(|p| p.contains("wheels") || p.contains("icon")),
            "{good:?}"
        );
    }

    #[test]
    fn what_each_seat_has_may_be_counted_beside_its_emblem() {
        let a = Appearance::parse(
            r#"
            format = 23
            games = ["g"]
            [pieces.dais]
            model = "models/ring.glb"
            [pieces.lamp]
            model = "models/stone.glb"
            [pieces.coin]
            model = "models/stone.glb"
            [materials.fire]
            tint = [0.1, 0.0, 0.2]
            glow = [0.4, 0.1, 0.9]
            shading = "flame"
            [emblems.seats.green]
            base = "dais"
            [tallies]
            figures = 0.01
            cut = [0.3, 0.4, 0.7]
            rim = true
            [[tallies.counters]]
            counter = "gold"
            piece = "lamp"
            at = [0.03, -0.01]
            [[tallies.counters]]
            counter = "salt"
            piece = "lamp"
            at = [0.03, 0.0]
            number = [0.02, 0.0]
            [[tallies.piles]]
            counter = "coins"
            piece = "coin"
            at = [0.03, 0.02]
            most = 2
            values = "worth"
            shown = "open"
            faces = { 2 = "coin" }
            [[tallies.piles]]
            shown = "open"
            piece = "coin"
            at = [0.09, 0.02]
            faces = { 1 = "coin" }
            [[tallies.piles]]
            counter = "shells"
            piece = "coin"
            at = [0.06, 0.02]
            "#,
        )
        .unwrap();
        assert!(a.problems().is_empty(), "{:?}", a.problems());
        assert!(a.materials["fire"].burns());
        let tallies = a.tallies.as_ref().unwrap();
        assert_eq!(tallies.figures(), 0.01);
        assert_eq!(tallies.cut, Some([0.3, 0.4, 0.7]));
        assert!(tallies.rim && !TalliesLook::default().rim);
        let counters: Vec<&str> = tallies
            .counters
            .iter()
            .map(|c| c.counter.as_str())
            .collect();
        assert_eq!(counters, ["gold", "salt"]);
        assert_eq!(tallies.counters[0].at, [0.03, -0.01]);
        assert_eq!(tallies.counters[0].number, None);
        assert_eq!(tallies.counters[1].number, Some([0.02, 0.0]));
        let coins = &tallies.piles[0];
        assert_eq!((coins.stack(), coins.values.as_deref()), (2, Some("worth")));
        assert_eq!(coins.shown.as_deref(), Some("open"));
        // A pile of those face up alone counts nothing face down.
        assert_eq!(tallies.piles[1].counter, "");
        assert_eq!(coins.faces["2"], "coin");
        // What a look does not say: three to a stack, never looked at, figures of our own.
        let shells = &tallies.piles[2];
        assert_eq!(
            (shells.stack(), shells.values.as_deref()),
            (STACK as usize, None)
        );
        assert_eq!(TalliesLook::default().figures(), FIGURES);
        // Mistakes: no emblems to lie beside, nothing counted, pieces the file has not,
        // places a metre off, a stack of none, faces with no list of worths.
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [tallies]
            figures = 5.0
            cut = [0.5, 1.5, 0.0]
            [[tallies.counters]]
            counter = ""
            piece = "nothing"
            at = [3.0, 0.0]
            [[tallies.piles]]
            counter = "coins"
            piece = "nowhere"
            at = [0.0, 0.0]
            most = 0
            faces = { 1 = "absent" }
            total = "missing"
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "tallies: they lie beside the seats' emblems, and there are none",
            "tallies: figures from 0.002 to 0.1",
            "tallies: cut is an sRGB paint, each part from 0 to 1",
            "tallies: a counter has no id",
            "tallies: no piece nothing for ",
            "tallies:  is placed within a metre",
            "tallies: no piece nowhere for coins",
            "tallies: from 1 to 12 of coins in a stack",
            "tallies: faces for coins need values",
            "tallies: no piece absent for coins worth 1",
            "tallies: no piece missing for what coins come to",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert_eq!(problems.len(), 11, "{problems:?}");
        let empty = Appearance::parse(
            "games = [\"g\"]\n[pieces.d]\nmodel = \"models/ring.glb\"\n\
             [emblems.seats.green]\nbase = \"d\"\n[tallies]",
        );
        assert_eq!(empty.unwrap().problems(), ["tallies: nothing to count"]);
        // A look written for a format past this client's is refused.
        assert!(Appearance::parse(&format!("format = {}\ngames = [\"g\"]", FORMAT + 1)).is_err());
    }

    #[test]
    fn a_look_may_lay_a_slab_of_places_beside_each_emblem_with_tablets_in_them() {
        let look = Appearance::parse(
            r#"format = 25
            games = ["g"]
            [pieces.d]
            model = "models/ring.glb"
            [pieces.slab]
            model = "models/ring.glb"
            [pieces.tile]
            model = "models/ring.glb"
            [emblems.seats.green]
            base = "d"
            [slates]
            sockets = "places"
            offered = "tiles"
            slate = "slab"
            tablet = "tile"
            at = [-0.05, 0.0]
            places = [[-0.03, -0.01], [0.0, -0.01], [0.03, -0.01]]
            floor = 0.004
            socket_words = [0.029, 0.019]
            face = 0.0018
            tablet_words = [0.026, 0.016]
            ink = [0.1, 0.1, 0.12]"#,
        )
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let slates = look.slates.as_ref().unwrap();
        assert_eq!(
            (slates.sockets.as_str(), slates.offered.as_deref()),
            ("places", Some("tiles"))
        );
        assert_eq!(
            (slates.slate.as_str(), slates.tablet.as_str()),
            ("slab", "tile")
        );
        assert_eq!(slates.places.len(), 3);
        assert_eq!(slates.places[2], [0.03, -0.01]);
        assert_eq!((slates.floor, slates.face), (0.004, 0.0018));
        assert_eq!(slates.socket_words, [0.029, 0.019]);
        assert_eq!(slates.ink(), Color::srgb(0.1, 0.1, 0.12));
        assert_eq!(SlatesLook::default().ink(), {
            let [r, g, b] = INK;
            Color::srgb(r, g, b)
        });
        // What is wrong with one is said.
        let wrong = Appearance::parse(
            r#"games = ["g"]
            [slates]
            sockets = ""
            offered = ""
            slate = "slab"
            tablet = "tile"
            at = [2.0, 0.0]
            places = []
            floor = 0.0
            socket_words = [0.0, 0.01]
            face = 0.0
            tablet_words = [0.01, 0.01]
            ink = [2.0, 0.0, 0.0]"#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "slates: they lie beside the seats' emblems, and there are none",
            "slates: sockets names the view's list of places",
            "slates: offered names the view's map of tablets",
            "slates: no piece slab",
            "slates: no piece tile",
            "slates: the slab is placed within a metre",
            "slates: from 1 to 12 places",
            "slates: room for words is more than nothing, within a metre",
            "slates: ink is an sRGB paint, each part from 0 to 1",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert!(Appearance::parse("[slates]\nslab = \"x\"").is_err());
    }

    #[test]
    fn a_look_may_light_an_emblem_for_what_a_seat_holds() {
        let look = |captives: &str| {
            Appearance::parse(&format!(
                r#"
                games = ["g"]
                [pieces.dais]
                model = "models/ring.glb"
                [emblems.seats.green]
                base = "dais"
                [captives]
                {captives}
                "#
            ))
            .unwrap()
        };
        let good = look(
            r#"detail = "captured"
            lights = { ring = 0.0167, places = 8, first = 22.5, radius = 0.0017, high = 0.0036 }"#,
        );
        assert!(good.problems().is_empty(), "{:?}", good.problems());
        let lights = good.captives.unwrap().lights.unwrap();
        assert_eq!((lights.places, lights.most()), (8, 16));
        // The pen of an older look is read, and nothing is made of it.
        let old = look(
            r#"detail = "captured"
            pen = "pen"
            at = [-0.05, -0.014]
            floor = 0.0026
            room = [0.092, 0.038]"#,
        );
        assert!(old.problems().is_empty(), "{:?}", old.problems());
        assert!(old.captives.unwrap().lights.is_none());
        let mut wrong = look(
            r#"detail = ""
            lights = { ring = 0.0, places = 0, first = 0.0, radius = 0.001, high = 2.0 }"#,
        );
        wrong.emblems = None;
        let problems = wrong.problems();
        for said in [
            "captives: the lights are on the seats' emblems, and there are none",
            "captives: detail names a seat's detail",
            "captives: from 1 to 24 places for lights",
            "captives: the lights are out from the middle, and of a size, within a metre",
            "captives: the lights are at a height within a metre, the first at an angle",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert!(Appearance::parse("[captives]\ncage = \"x\"").is_err());
    }

    #[test]
    fn a_look_may_lay_a_pool_beside_the_emblems_of_the_seats_it_names() {
        let look = Appearance::parse(
            r#"
            games = ["g"]
            [pieces.dais]
            model = "models/ring.glb"
            [pieces.stones]
            model = "models/ring.glb"
            [emblems.seats.green]
            base = "dais"
            [pool]
            detail = "under"
            seats = ["green"]
            rim = "stones"
            at = [0.09, 0.0]
            level = 0.0034
            water = [0.062, 0.042]
            deep = 0.001
            room = [0.05, 0.03]
            color = [0.0, 0.2, 0.2]
            light = [0.5, 1.0, 0.9]
            "#,
        )
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert_eq!(look.pool.as_ref().unwrap().seats, ["green"]);
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [pool]
            detail = "under"
            seats = []
            rim = "reeds"
            at = [2.0, 0.0]
            level = 0.0
            water = [0.0, 0.042]
            deep = -1.0
            room = [0.05, 0.03]
            color = [0.0, 0.2, 2.0]
            light = [0.5, 1.0, 0.9]
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "pool: it lies beside a seat's emblem, and there are none",
            "pool: detail names a seat's detail, and seats whose it may be",
            "pool: no piece reeds",
            "pool: it is placed, and its water, within a metre",
            "pool: the pieces stand in it no more than a metre deep",
            "pool: its water and its room are more than nothing, within a metre",
            "pool: a color is three numbers from 0 to 1",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
    }

    #[test]
    fn a_look_may_have_something_move_in_the_crests_and_tell_a_track_under_the_heading() {
        let read = |waiting: &str, track: &str| {
            Appearance::parse(&format!(
                "games = [\"g\"]\n[waiting]\npicture = \"icon/layers.png\"\n{waiting}\n\
                 [status]\n[status.track]\nview = \"rite\"\nspaces = \"costs\"\nat = \"now\"\n\
                 {track}"
            ))
            .unwrap()
        };
        let good = "columns = 8\nrows = 5\nsize = 48.0\nseconds = 3.2";
        let mut look = read(
            good,
            "end = \"end.png\"\nplate = \"tall.png\"\nlit = [1.0, 0.7, 0.3]",
        );
        assert!(look.waiting.is_some());
        let problems = look.problems();
        assert!(
            problems.iter().any(|p| p.contains("track's end")),
            "{problems:?}"
        );
        assert!(!problems.iter().any(|p| p.starts_with("waiting: from")));
        let files: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        for file in ["icon/layers.png", "end.png", "tall.png"] {
            assert!(files.iter().any(|f| f == file), "{files:?}");
        }
        let bad = "columns = 0\nrows = 5\nsize = 4.0\nseconds = 0.1";
        let problems = read(bad, "lit = [1.0, 7.0, 0.3]").problems();
        for said in [
            "waiting: from 1 to 256 frames",
            "waiting: a frame from 8 to 120 across",
            "waiting: from half a second to 30",
            "status: the track's paint is three numbers from 0 to 1",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
    }

    #[test]
    fn a_look_may_cut_a_track_into_the_margin_and_say_how_far_an_emblems_things_reach() {
        let look = Appearance::parse(
            r#"
            games = ["g"]
            [pieces.dais]
            model = "models/ring.glb"
            [pieces.end]
            model = "models/ring.glb"
            [emblems]
            reach = [-0.078, 0.066]
            [emblems.seats.green]
            base = "dais"
            [track]
            view = "steps"
            spaces = "costs"
            at = "marker"
            end = "end"
            size = 0.033
            gap = 0.006
            sunk = 0.005
            ink = [0.2, 0.24, 0.42]
            rim = [0.8, 0.77, 0.68]
            marker = [0.0, 0.0, 0.0]
            corner = "right"
            zigzag = true
            lit = [1.0, 0.7, 0.2]
            "#,
        )
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        assert_eq!(
            look.track.as_ref().unwrap().corner,
            CornerLook::At(CornerAt::Right)
        );
        assert_eq!(look.emblems.as_ref().unwrap().reach, Some([-0.078, 0.066]));
        let track = look.track.as_ref().unwrap();
        assert_eq!(
            (
                track.view.as_str(),
                track.spaces.as_str(),
                track.at.as_str()
            ),
            ("steps", "costs", "marker")
        );
        assert_eq!((track.size, track.gap, track.sunk), (0.033, 0.006, 0.005));
        assert_eq!(track.end.as_deref(), Some("end"));
        assert_eq!(track.lit, Some([1.0, 0.7, 0.2]));
        assert!(track.zigzag);
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [pieces.dais]
            model = "models/ring.glb"
            [emblems]
            reach = [0.1, 0.066]
            [emblems.seats.green]
            base = "dais"
            [track]
            view = ""
            spaces = "costs"
            at = "marker"
            end = "crown"
            size = 0.0
            gap = -0.01
            sunk = 0.5
            marker = [0.0, 0.0, 0.0]
            lit = [1.0, 1.5, 0.0]
            "#,
        )
        .unwrap();
        // Along one side unless the look says. The paint that is wrong is the lit number's.
        assert_eq!(
            wrong.track.as_ref().unwrap().corner,
            CornerLook::Turns(false)
        );
        let problems = wrong.problems();
        for said in [
            "emblems: reach is to the left (no more than 0) and the right (no less), within a metre",
            "track: view names a part of the view",
            "track: no piece crown",
            "track: a size above nothing, at most 0.1",
            "track: a gap from nothing to 0.1",
            "track: sunk above nothing, at most 0.02",
            "track: a paint's parts from 0 to 1",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        assert!(
            Appearance::parse(
                "[track]
lane = \"x\""
            )
            .is_err()
        );
    }

    #[test]
    fn mistakes_are_found() {
        let a = Appearance::parse(
            r#"
            games = ["g"]
            [pieces.stone]
            model = "models/none.glb"
            material = "absent"
            [seats.red]
            pieces = "missing"
            [card.pictures]
            other = "pictures/none.jpg"
            [board]
            squares = ["light", "dark"]
            border = "inlay"
            [board.regions]
            keep = "stained"
            [sounds]
            put = "sounds/none.ogg"
            "#,
        )
        .unwrap();
        assert_eq!(a.problems().len(), 10, "{:?}", a.problems());
        let a = Appearance::parse("games = [\"g\"]\naimed = \"arrow\"").unwrap();
        assert_eq!(a.problems(), ["aimed: no piece arrow"]);
        assert!(
            Appearance::parse("games = [\"g\"]\n[pieces.p]\nmodel = \"m\"\nstands = \"askew\"")
                .is_err(),
            "a way of standing the client does not know is refused"
        );
        assert!(
            Appearance::parse("games = []\ncolor = 1").is_err(),
            "unknown keys are refused, so a misspelling is not ignored"
        );
    }

    #[test]
    fn a_table_of_seats_its_grid_and_its_markers_read_and_what_they_name_is_checked() {
        let good = r#"
            games = ["g"]
            [cards]
            play = "card-"
            radius = 0.5
            [cards.piles.hand]
            seat = [0.0, 0.4]
            spread = "held"
            [cards.piles.trick]
            spread = "played"
            [cards.piles.before]
            spread = "played"
            unless = "trick"
            [grid]
            view = "grid"
            choice = "cross-"
            at = [-0.2, 0.0]
            box = 0.03
            [grid.pictures]
            "suit:a" = "textures/cards/faces/hearts_a_albedo.png"
            [pieces.fox]
            model = "models/chess/knight.glb"
            [markers]
            seat = [-0.2, 0.3]
            material = "wood"
            seat_part = "base"
            sides = "team"
            on = "pale"
            off = "dark"
            ringed = "bonus"
            ring = "pale"
            choose = ["side-"]
            alone = "side-alone"
            [markers.pieces]
            red = "fox"
            [materials.wood]
            [materials.pale]
            [materials.dark]
            [panel]
            counters = ["score"]
        "#;
        let a = Appearance::parse(good).unwrap();
        assert_eq!(a.problems(), Vec::<String>::new());
        let cards = a.cards.as_ref().unwrap();
        assert!(cards.seated());
        assert_eq!(cards.pile("hand:3").and_then(|p| p.seat), Some([0.0, 0.4]));
        assert_eq!(
            cards.pile("before").unwrap().unless.as_deref(),
            Some("trick")
        );
        assert_eq!(a.grid.as_ref().unwrap().box_size, Some(0.03));
        assert_eq!(a.panel.counters, ["score"]);
        // A marker's parts in its seat's color: one name, or several.
        assert_eq!(a.markers.as_ref().unwrap().seat_parts, ["base"]);
        let several = good.replace("seat_part = \"base\"", "seat_parts = [\"base\", \"eyes\"]");
        let markers = Appearance::parse(&several).unwrap().markers.unwrap();
        assert_eq!(markers.seat_parts, ["base", "eyes"]);

        let bad = good
            .replace("unless = \"trick\"", "unless = \"nothing\"")
            .replace("hearts_a_albedo", "no_such")
            .replace("red = \"fox\"", "red = \"owl\"")
            .replace("off = \"dark\"", "")
            .replace("ring = \"pale\"", "ring = \"gold\"")
            .replace("box = 0.03", "box = 3.0");
        let problems = Appearance::parse(&bad).unwrap().problems().join("; ");
        for wanted in [
            "pile before waits for no pile nothing",
            "no picture textures/cards/faces/no_such.png for suit:a",
            "no piece owl for red",
            "sides, and not what each side's are made of",
            "no material gold",
            "a box from 0.01 to 0.1",
        ] {
            assert!(problems.contains(wanted), "{wanted}: {problems}");
        }
        // A game for one seat's look is not laid round a table.
        let alone = Appearance::parse("games = [\"g\"]\n[cards.piles.a]\nat = [0.0, 0.0]").unwrap();
        assert!(!alone.cards.unwrap().seated());
    }

    #[test]
    fn a_banner_names_the_view_s_phase_and_round_and_words_for_each_phase() {
        let look = Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            round = "turn"
            [banner.phases]
            sow = "Sowing"
            reap = "  Reaping "
            "#,
        )
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let banner = look.banner.as_ref().unwrap();
        assert_eq!(
            (banner.phase.as_str(), banner.round.as_deref()),
            ("step", Some("turn"))
        );
        assert_eq!(banner.words("reap"), Some("Reaping"));
        assert_eq!(
            banner.words("over"),
            None,
            "a phase with no words has no banner"
        );
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = " "
            round = ""
            [banner.phases]
            sow = ""
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "banner: no view key for the phase",
            "banner: an empty view key for the round",
            "banner: no words for the phase sow",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        let none = Appearance::parse("games = [\"g\"]\n[banner]\nphase = \"step\"").unwrap();
        assert!(
            none.problems()
                .iter()
                .any(|p| p == "banner: no words for any phase"),
            "{:?}",
            none.problems()
        );
    }

    #[test]
    fn a_banner_s_art_names_pictures_there_are_and_sizes_that_can_be_drawn() {
        let look = Appearance::parse(
            r#"
            format = 56
            games = ["g"]
            [banner]
            phase = "step"
            [banner.phases]
            sow = "Sowing"
            [banner.art]
            face = "serif"
            border = "textures/stamp/square_albedo.png"
            ok = "textures/stamp/square_albedo.png"
            paint = [0.4, 0.3, 0.6]
            [banner.art.phases]
            sow = "textures/stamp/square_albedo.png"
            [banner.art.marks]
            "Long Barrow" = "textures/stamp/square_albedo.png"
            [banner.art.icons]
            march = "textures/stamp/square_albedo.png"
            [banner.art.scenes.sow]
            picture = "textures/stamp/square_albedo.png"
            lights = "textures/stamp/square_albedo.png"
            size = [780, 200]
            line = 180
            "#,
        )
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let mut look = look;
        assert_eq!(
            look.files_mut().len(),
            7,
            "a server's look has them fetched and found by these"
        );
        let art = look.banner.unwrap().art.unwrap();
        assert_eq!((art.face, art.border_size), (Face::Serif, [780.0, 112.0]));
        assert!(art.marks.contains_key("Long Barrow"));
        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            [banner.phases]
            sow = "Sowing"
            [banner.art]
            border = "none.png"
            ok = "no-button.png"
            border_size = [100, 50]
            border_line = 60
            medallion_size = 400
            [banner.art.phases]
            reap = "textures/stamp/square_albedo.png"
            [banner.art.marks]
            Gold = "gold.png"
            " " = "textures/stamp/square_albedo.png"
            [banner.art.icons]
            march = "march.png"
            [banner.art.scenes.reap]
            picture = "fields.png"
            size = [780, 200]
            line = 220
            paint = [1.0, 2.0, 0.0]
            [banner.opens]
            reap = "Reaping"
            joust = "*"
            [sounds]
            fight = "none.ogg"
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "banner: no picture none.png for its border",
            "banner: no picture no-button.png for its button",
            "banner: no picture gold.png for its word Gold",
            "banner: no picture march.png for its action march",
            "banner: a border from 200 to 1600 wide and up to 400 tall",
            "banner: the border's line is not on it",
            "banner: a medallion larger than 200",
            "banner: a picture for no word",
            "banner: an emblem for the phase reap, which has no words",
            "banner: a scene for the phase reap, which has no words",
            "banner: no picture fields.png for its scene reap",
            "banner: the scene reap from 200 to 1600 wide, up to 500 tall, its line on it",
            "banner: reap opens at a heading, and has words of its own",
            "banner: joust opens at a heading, and has words of its own",
            "banner: the paint of the scene reap is three numbers from 0 to 1",
            "sounds: no file none.ogg",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
    }

    /// A status board's keys as written, every picture one of the look's files, and what is
    /// wrong with one.
    #[test]
    fn a_status_board_names_the_views_values_and_its_pictures() {
        let mut look = Appearance::parse(
            r#"
            format = 68
            games = ["g"]
            [status]
            face = "serif"
            page = "extras"
            heading_hover = "r"
            frame = "a"
            frame_cut = [8, 8, 8, 8]
            divider = "b"
            plaque = "c"
            plaque_paint = "d"
            plaque_cut = [4, 5, 6, 7]
            medallion = "e"
            medallion_glow = "f"
            first = "lead"
            first_mark = "g"
            crest = "n"
            heading = "o"
            heading_cut = [2, 2, 2, 2]
            portrait_ring = "p"
            [status.emblems]
            red = "h"
            [[status.globals]]
            map = "market"
            key = "price"
            label = "Price"
            icon = "i"
            [[status.values]]
            counter = "score"
            icon = "j"
            [[status.values]]
            counter = "tomes"
            show = "slots"
            slot = "k"
            slot_full = "l"
            [[status.values]]
            counter = "wounds"
            show = "meter"
            meter = "m"
            meter_fill = "q"
            meter_cut = [1, 1, 1, 1]
            [status.portraits]
            detail = "pool"
            pieces = ["king"]
            "#,
        )
        .unwrap();
        let status = look.status.as_ref().unwrap();
        assert_eq!(status.face, Face::Serif);
        assert_eq!(status.plaque_cut, [4.0, 5.0, 6.0, 7.0]);
        assert_eq!(status.first.as_deref(), Some("lead"));
        assert_eq!(status.page.as_deref(), Some("extras"));
        assert_eq!(status.emblems["red"], "h");
        let shows: Vec<(&str, Shows)> = status
            .values
            .iter()
            .map(|v| (v.counter.as_str(), v.show))
            .collect();
        assert_eq!(
            shows,
            [
                ("score", Shows::Number),
                ("tomes", Shows::Slots),
                ("wounds", Shows::Meter)
            ]
        );
        assert_eq!(status.value("wounds").unwrap().meter_cut, [1.0; 4]);
        assert!(status.value("ghost").is_none());
        assert_eq!(
            status.portraits,
            Some(StatusPortraits {
                detail: "pool".into(),
                pieces: vec!["king".into()],
            })
        );
        // Only pictures the client has: here, none.
        let problems = look.problems();
        assert!(
            problems
                .iter()
                .any(|p| p == "status: no picture a for its frame"),
            "{problems:?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p == "status: no picture l for its tomes's full slot"),
            "{problems:?}"
        );
        let mut names: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        names.sort();
        let all: Vec<String> = "abcdefghijklmnopqr".chars().map(String::from).collect();
        assert_eq!(names, all, "every picture is a file of the look's");

        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [status]
            plaque_paint = "x"
            first = " "
            frame_cut = [-1, 0, 0, 0]
            [[status.globals]]
            map = ""
            key = "k"
            label = " "
            [[status.values]]
            counter = "a"
            slot = "s"
            [[status.values]]
            counter = "a"
            [[status.values]]
            counter = "b"
            show = "slots"
            meter = "m"
            [[status.values]]
            counter = "c"
            meter_fill = "f"
            [[status.values]]
            counter = " "
            [status.portraits]
            detail = ""
            pieces = []
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "status: a plaque's paint with no plaque",
            "status: the first player's key and mark, or neither",
            "status: an empty view key for the first player",
            "status: a frame_cut below nothing",
            "status: a global value with no map or key of the view",
            "status: no words for the global value .k",
            "status: a's slots, but it shows no slots",
            "status: the counter a twice",
            "status: b's meter, but it shows no meter",
            "status: c's meter, but it shows no meter",
            "status: a value with no counter",
            "status: portraits of no detail",
            "status: portraits of no pieces",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        // A key it does not know, or a way of showing it does not, is refused.
        assert!(Appearance::parse("games = [\"g\"]\n[status]\nframes = \"a\"").is_err());
        assert!(Appearance::parse("games = [\"g\"]\n[status.tabs]\nplates = \"a\"").is_err());
        assert!(Appearance::parse("games = [\"g\"]\n[status.chat]\nsay = \"a\"").is_err());
        assert!(Appearance::parse("games = [\"g\"]\n[status.history]\nrows = \"a\"").is_err());
        assert!(
            Appearance::parse(
                "games = [\"g\"]\n[[status.values]]\ncounter = \"a\"\nshow = \"dial\""
            )
            .is_err()
        );
        // Without one, nothing.
        assert!(
            Appearance::parse("games = [\"g\"]")
                .unwrap()
                .status
                .is_none()
        );
    }

    /// A seat's card on a status board (format 51): the book it is drawn from and its pictures,
    /// each one of the look's files, an entry's own by its folio or wherever it stands, and what
    /// is wrong with one.
    #[test]
    fn a_seats_card_names_its_book_and_its_pictures() {
        let mut look = Appearance::parse(
            r#"
            format = 51
            games = ["g"]
            [status.card]
            codex = "guide/book.json"
            head = "a"
            head_paint = "b"
            rule = "c"
            plate = "d"
            plate_cut = [24, 24, 24, 24]
            tile = "e"
            tile_hover = "f"
            tile_chosen = "g"
            tile_cut = [20, 20, 20, 20]
            tile_paint = "v"
            row = "w"
            row_done = "x"
            row_cut = [16, 16, 16, 16]
            cover = "h"
            cover_open = "i"
            cover_paint = "j"
            mark = "k"
            mark_done = "l"
            cost = "m"
            strength = "n"
            page = "o"
            page_cut = [40, 40, 40, 40]
            page_inset = [20, 16, 20, 16]
            page_ink = [0.2, 0.1, 0]
            fold = "p"
            fold_open = "q"
            fold_cut = [16, 16, 16, 16]
            strap = "y"
            close = "r"
            back = "s"
            [status.card.pictures]
            "red/embers" = "t"
            embers = "u"
            "#,
        )
        .unwrap();
        let card = &look.status.as_ref().unwrap().card;
        assert_eq!(card.codex.as_deref(), Some("guide/book.json"));
        assert_eq!(card.tile_cut, [20.0; 4]);
        assert_eq!(card.page_inset, [20.0, 16.0, 20.0, 16.0]);
        assert_eq!(card.page_ink(), Color::srgb(0.2, 0.1, 0.0));
        // The folio's own picture first, then the entry's wherever it stands.
        let of = |folio, entry| card.picture(folio, entry).map(String::as_str);
        assert_eq!(of(Some("red"), "embers"), Some("t"));
        assert_eq!(of(Some("blue"), "embers"), Some("u"));
        assert_eq!(of(None, "embers"), Some("u"));
        assert_eq!(of(None, "ash"), None);
        let problems = look.problems();
        for said in [
            "status: no picture a for its card's head",
            "status: no picture s for its card's back",
            "status: no picture t for its card's red/embers",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        let mut names: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        names.sort();
        let all: Vec<String> = ('a'..='y').map(String::from).collect();
        assert_eq!(names, all, "every picture is a file of the look's");

        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [status.card]
            codex = "../keys.toml"
            head_paint = "b"
            tile_hover = "f"
            tile_chosen = "g"
            cover_open = "i"
            row_done = "x"
            mark_done = "l"
            fold_open = "q"
            page_cut = [1, -2, 1, 1]
            page_ink = [2, 0, 0]
            "#,
        )
        .unwrap();
        let problems = wrong.problems().join("\n");
        for said in [
            "\"../keys.toml\" is no path to the card's codex",
            "the card's head's paint with no head",
            "a card's tile under the pointer, with none at rest",
            "a card's chosen tile, with none at rest",
            "a card's open cover, with none shut",
            "a card's mark of what is done, with none to do",
            "a card's row of what is done, with none to do",
            "a card's open fold, with none shut",
            "the card's page_cut below nothing",
            "the card's page_ink of [2.0, 0.0, 0.0]",
        ] {
            assert!(problems.contains(said), "{said}: {problems}");
        }
        assert!(
            Appearance::parse("games = [\"g\"]\n[status.card]\nbook = \"x\"").is_err(),
            "a key the client does not know"
        );

        // With no picture of a page, its words are on a dark plate: light.
        let plain = StatusCard::default();
        assert_eq!(plain.page_ink(), crate::panel_art::BONE);
        assert!(plain.picture(Some("red"), "embers").is_none());
    }

    /// A status board's tabs, its chat's page and its history's (format 48): every picture one
    /// of the look's files, what is wrong with one, and a board without them has none.
    #[test]
    fn a_status_boards_tabs_name_their_pictures() {
        let mut look = Appearance::parse(
            r#"
            format = 48
            games = ["g"]
            [status.tabs]
            plate = "a"
            plate_hover = "b"
            plate_chosen = "c"
            plate_cut = [24, 24, 24, 24]
            seats = "d"
            chat = "e"
            history = "f"
            badge = "g"
            page = "h"
            page_cut = [32, 30, 32, 30]
            [status.chat]
            field = "i"
            field_focus = "j"
            field_cut = [16, 16, 16, 16]
            send = "k"
            voice = "l"
            voice_cut = [20, 20, 20, 20]
            join = "m"
            leave = "n"
            mute = "o"
            unmute = "p"
            more = "q"
            speaking = "r"
            [status.history]
            row = "s"
            row_chosen = "t"
            row_cut = [12, 12, 12, 12]
            first = "u"
            back = "v"
            next = "w"
            live = "x"
            again = "y"
            stop = "z"
            "#,
        )
        .unwrap();
        let status = look.status.as_ref().unwrap();
        assert_eq!(status.tabs.plate_cut, [24.0; 4]);
        assert_eq!(status.tabs.page_cut, [32.0, 30.0, 32.0, 30.0]);
        assert_eq!(status.tabs.badge.as_deref(), Some("g"));
        assert_eq!(status.chat.voice_cut, [20.0; 4]);
        assert_eq!(status.chat.speaking.as_deref(), Some("r"));
        assert_eq!(status.history.row_cut, [12.0; 4]);
        assert_eq!(status.history.live.as_deref(), Some("x"));
        let problems = look.problems();
        for said in [
            "status: no picture a for its tab's plate",
            "status: no picture m for its voice chat's join",
            "status: no picture z for its history's stop",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        let mut names: Vec<String> = look.files_mut().into_iter().map(|f| f.clone()).collect();
        names.sort();
        let all: Vec<String> = ('a'..='z').map(String::from).collect();
        assert_eq!(names, all, "every picture is a file of the look's");

        let wrong = Appearance::parse(
            r#"
            games = ["g"]
            [status.tabs]
            plate_hover = "b"
            plate_chosen = "c"
            page_cut = [1, -2, 1, 1]
            [status.chat]
            field_focus = "j"
            field_cut = [1, 1, 1, -1]
            [status.history]
            row_chosen = "t"
            stop = "z"
            "#,
        )
        .unwrap();
        let problems = wrong.problems();
        for said in [
            "status: a tab's plate under the pointer, with none at rest",
            "status: a chosen tab's plate, with none at rest",
            "status: a field with the keyboard, with no field",
            "status: a chosen row, with no row",
            "status: a stop, with no again",
            "status: a page_cut below nothing",
            "status: a field_cut below nothing",
        ] {
            assert!(problems.iter().any(|p| p == said), "{said}: {problems:?}");
        }
        // A board of format 46 has them all empty: plain tabs.
        let older =
            Appearance::parse("format = 46\ngames = [\"g\"]\n[status]\nface = \"serif\"").unwrap();
        let status = older.status.unwrap();
        assert_eq!(status.tabs, StatusTabs::default());
        assert_eq!(status.chat, StatusChat::default());
        assert_eq!(status.history, StatusHistory::default());
        const { assert!(FORMAT >= 48) };
    }
}
