//! Banners over the table: as the turn passes to another seat, one fades in at the top of the
//! window with the seat's label beside its paint ("Your turn" where it is the player's seat),
//! holds, and fades out; and as the round's phase changes, a larger one says the phase in the
//! look's words, and the round, before the turn's when both change at once.
//!
//! **Every move of another seat is told.** As each of its selections is shown, the seat's
//! banner says what it did in the game's own words, where the game narrates (`moves::brief`:
//! `ext.log`, each line's short form where it has one, or `ext.events`): the turn's banner takes
//! them as the seat's first selection shows, and a seat that has several moves in a row has a banner for each. **One selection at a
//! time**: the next one's words take the place of the last one's, so what stands at the end of a
//! turn is what was done last; one with nothing to say leaves them. While a banner is
//! read, the next move waits for it (`net::Paced::hold`, at the player's *Move pace*): one
//! banner for each turn of a round of bots, never several flashing by at once.
//!
//! **What does nothing has no banner**: the look names the actions that are nothing to tell
//! (`[banner] silent`, look format 67: a turn passed).
//!
//! A banner tells of a change the table *shows*: what `net::release_moves` lets through at the
//! move pace (`pace.rs`), not what arrives; never while an earlier position is shown (*Show
//! again*, the history), and never when the table was read rather than told by a move (opened,
//! read again, changed otherwise). A table of one seat, or one where this client holds several,
//! has no turn or move banners (the turn would change at every move), but its phase's. The
//! player's own moves have none: they made them. But one that puts a badge on the board that its
//! look heralds (`[badges.<key>] heralded`) is told as another seat's is: the rules did that, not
//! the click.
//!
//! **What the log tells under a heading a stage at a time** (`stages.rs`) is added to that phase's
//! banner as each is shown (`Says::More`), which stays until all of it is told; what dice say, once
//! they lie still.
//!
//! **What another seat is asked is said on its banner** (`Says::Asked`), where that has the seat's
//! name on it (a plain plate's, below), in the server's words
//! quoted after "is asked:", for they are written to that seat and its "you" is not the player:
//! with the turn as it passes to that seat, and again whenever the server asks it something
//! else (a piece to give up, in another seat's turn). What the player is asked is the action
//! panel's plaque's (`action_panel/plaque.rs`), never a banner's. A selection the seat then makes
//! takes the words off its banner: they are answered.
//!
//! **A turn's banner is its seat's, whoever is asked something in it.** Where the look names the
//! view's key that says whose turn it is (`[banner] turn`, [`Turn`]), what other seats do in
//! another seat's turn (react to it, defend) and what they are asked is told on that seat's
//! banner, each line by the seat it is of, and the banner does not pass to them. In the player's
//! own turn, and in a game whose look names no such key, a seat asked something has its own.
//! **It stays until that turn is over** ([`stays`]), as the server tells it, and then goes once it
//! has been read: what others are asked in it, and decline, moves nothing on it. Only where the
//! player is asked something it goes sooner, since it is over what they choose from.
//!
//! **A banner in sight stays as it is while a move is fresh** (`Moment::only_fresh`): a move
//! holds back what would open until it is known what it starts, and one that starts nothing
//! must not take the banner away for that moment and have its border come out again.
//!
//! **The player may confirm each turn** (`ConfirmTurns`, *Game Options*' *Confirm Opponents
//! Actions*, `confirm_turns` in `config.toml`; off when nothing is kept): another seat's banner
//! then stays for the whole of its turn, and once that is over has a button, *OK*. Until it is
//! clicked nothing more is shown (`net::Paced::looked`, `net::release_moves`): not the next
//! seat's turn, nor "Your turn", for which the camera waits too (`follow.rs`). A move the player
//! makes before clicking it says as much, and while they are asked something in the turn its
//! banner goes as any other, since it is over what they choose from. Only at a table where this client has one seat, and
//! whatever *Settings* says of the other banners. **A phase's banner waits for its *OK* as well**,
//! whoever's move brought it, and so does the card of a battle that is over (`battle::Reads`).
//!
//! The phase is the look's to name (`[banner]`: the view's key that says it, the one that counts
//! the rounds, and the words for each phase); a game whose look names none has turn banners only.
//!
//! It stands in the room the panels beside the game leave the table (`camera::Room`: left of a
//! status board's column), centred there, and its words wrap within that room: it never runs
//! under them (`edges`, `widest`). Where nothing covers the window's sides, its room is the
//! whole window.
//!
//! A new move's banner replaces one still showing, from as far as that one had faded in; a
//! phase's or a turn's follows the one showing. *Settings* turns them off (`BannersOn`,
//! `banners` in `config.toml`; on in a run a script limits). It only shows: the wheel and clicks
//! pass through to the table. In a headset the banner hangs over the far side of the table on a
//! panel of its own (`vr_panels.rs`).
//!
//! **A look may have banners in its own art** (`[banner.art]`, `banners/art.rs`): under a border
//! that reaches out of the seat's emblem, with an icon for what was done, the pieces and places
//! its lines name in bold, in their paints, and pictures for words: a seat's emblem for its name,
//! a counter's icon for what is counted, a book's cover before its name (`banners/nouns.rs`). Any
//! other game's are drawn on a plain plate (`plate`). Both say the same, but for whose a banner
//! is: the emblem says that ([`by_emblem`]), so there no label or player's name stands over the
//! words, and there is a banner only once something was done: not as a turn passes to another
//! seat, nor for what a seat is asked. What it then answers is told, and what came of it.
//!
//! **How a game ended is its last banner** (`[banner.end]`, look format 73, `banners/standings.rs`):
//! who won, and every seat in the order it finished, until the player clicks its *OK*. It comes
//! after the last battle's card, as every banner does, and once for each time the table is
//! opened. A phase's scene may name its banner itself, by the round (`title`, "Round {}"), for the
//! phase a round begins with.
//!
//! [`Watcher`], [`Fade`], [`alpha`], [`glance`], [`dwell`], [`edges`] and [`widest`] have no
//! Bevy systems in them.

mod art;
pub mod fight;
pub(crate) mod nouns;
mod standings;

use std::collections::{BTreeMap, VecDeque};

use bevy::ecs::system::SystemParam;
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::PrimaryWindow;

use crate::action_panel::Pictures;
use crate::appearance::{Appearance, Appearances, BannerArt, BannerLook, SceneLook};
use crate::browser::{colors, seat_dot};
use crate::camera::Room;
use crate::codex::Library;
use crate::fonts::UiFonts;
use crate::moment::Waits;
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::table::{Table, Tick};
use crate::warm::{self, Warm};

use nouns::Nouns;
use standings::Standings;

/// How long a banner takes to fade in, in seconds.
pub const FADE_IN: f32 = 0.25;
/// How long a turn's banner holds, fully shown.
pub const HOLD: f32 = 1.5;
/// How long a phase's banner holds: it says more, and less often.
pub const PHASE_HOLD: f32 = 2.0;
/// How long a banner takes to fade out.
pub const FADE_OUT: f32 = 0.5;
/// How far under a battle's card a banner stands while the card shows, in pixels.
const UNDER_CARD: f32 = 8.0;
/// How far below the window's top a banner stands, in pixels: clear of the game's panel on the
/// left and of the column on the right, and of the board's middle.
pub const TOP: f32 = 18.0;
/// How long the next move waits once a turn's banner has faded in, at *Normal*: the seat is
/// seen before it plays.
pub const TURN_DWELL: f32 = 0.7;
/// How long a move's banner holds at *Normal*: a moment, and a little more for each line of
/// its words as it is read (`reading`), up to the most; the next move waits for it.
pub const MOVE_HOLD: f32 = 1.0;
pub const LINE_HOLD: f32 = 0.55;
pub const MOVE_HOLD_MOST: f32 = 4.0;
/// The most lines of the game's words a banner says of a selection (the latest), and the longest
/// line.
pub const LINES_MOST: usize = 4;
/// The most lines where each turn is confirmed: it is read at the player's leisure.
pub const LINES_MOST_CONFIRMED: usize = 8;
/// The most lines under a phase's heading, a line for each seat and a few of what follows.
pub const LINES_MOST_PHASE: usize = 10;
pub const LINE_LONGEST: usize = 160;
/// How many characters are reckoned a line, for how long a banner is read (`reading`,
/// `asked_lines`).
pub const ASKED_LINE: usize = 70;

pub struct BannersPlugin {
    /// A run a script limits (`--frames`, `--screenshot`): banners show, whatever is kept.
    pub limited: bool,
}

impl Plugin for BannersPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            art::ArtPlugin,
            BannersSystems {
                limited: self.limited,
            },
        ));
    }
}

/// The systems alone, without the art's shaders and their renderers: what a test with no window
/// adds.
struct BannersSystems {
    limited: bool,
}

impl Plugin for BannersSystems {
    fn build(&self, app: &mut App) {
        let kept = app
            .world()
            .get_resource::<Kept>()
            .copied()
            .unwrap_or_default();
        app.insert_resource(BannersOn(chosen(self.limited, kept.0)))
            .init_resource::<Watcher>()
            .init_resource::<Shown>()
            .init_resource::<BannerShowing>()
            .init_resource::<PhaseTold>()
            .init_resource::<ConfirmTurns>()
            .init_resource::<Pictures>()
            .add_systems(Startup, spawn_root)
            .add_systems(
                Update,
                (notice, load_art, draw, keep_in_room, fade, light_ok)
                    .chain()
                    .after(crate::moment::Looked),
            );
    }
}

/// What `config.toml` keeps (`banners`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct Kept(pub Option<bool>);

/// Whether banners fade in over the table: what *Settings* changes.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BannersOn(pub bool);

/// Whether each turn of another seat waits to be confirmed on its banner before the next is
/// shown: what *Game Options* changes, put here as kept by the network's plugin.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConfirmTurns(pub bool);

/// The row of *Game Options* that turns it on and off.
pub fn confirm_row(on: bool) -> &'static str {
    if on {
        "Confirm Opponents Actions: On"
    } else {
        "Confirm Opponents Actions: Off"
    }
}

/// The run's choice: on in a run a script limits, else as kept, else on.
pub fn chosen(limited: bool, kept: Option<bool>) -> bool {
    limited || kept.unwrap_or(true)
}

/// Whether a banner is showing now: its panel in a headset is shown only then.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BannerShowing(pub bool);

/// Whether a phase's banner shows or is to come: what darkens the table to ask something waits
/// until it has been read (`wheels.rs`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PhaseTold(pub bool);

/// The button under a turn that is over, which the player confirms it with.
#[derive(Component)]
pub struct OkButton;

/// A turn of the game: whose it is, and a number that is another turn's no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    pub seat: u32,
    pub n: u64,
    /// The view says so, by the key the look names. Else it is the seat's on impulse, a turn
    /// for each move.
    pub said: bool,
}

/// Whose turn the table shows (`BannerLook::turn`).
pub fn turn_of(table: &Table, look: Option<&BannerLook>) -> Option<Turn> {
    let view = &table.state.state.ext["view"];
    let said = look.and_then(|l| l.turn.as_deref()).and_then(|key| {
        Some(Turn {
            seat: u32::try_from(view[key]["seat"].as_u64()?).ok()?,
            n: view[key]["n"].as_u64().unwrap_or(0),
            said: true,
        })
    });
    said.or_else(|| {
        table.state.impulse_seat.map(|seat| Turn {
            seat,
            n: table.state.move_seq,
            said: false,
        })
    })
}

/// Whether a seat is this client's.
fn yours(table: &Table, seat: u32) -> bool {
    table.game.seats.iter().any(|s| s.seat == seat && s.yours)
}

/// Whose banner tells what `seat` does or is asked in `turn`: that of the seat whose turn the
/// view says it is, where that is another's; else its own.
fn head(table: &Table, turn: Option<Turn>, seat: u32) -> u32 {
    turn.filter(|t| t.said && !yours(table, t.seat))
        .map_or(seat, |t| t.seat)
}

/// The node banners are drawn in: a window UI root across the top.
#[derive(Component)]
pub struct BannerRoot;

/// What a banner tells of.
#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    /// The turn passed to this seat.
    Turn(u32),
    /// The round's phase changed: its value in the view, the look's words for it, the round, if
    /// counted, and what the game's log says under its heading (`BannerLook::opens`).
    Phase {
        value: String,
        words: String,
        round: Option<i64>,
        lines: Vec<Line>,
    },
    /// More of what the log says under a phase's heading, where a selection is shown in stages
    /// (`stages.rs`).
    More(Opened),
    /// Another seat played a selection of its move (`impulse`): what it did, in the game's
    /// words, where it says.
    Move(Moved),
    /// The server asks this seat, which is not the player's, something: its words, written to
    /// that seat.
    Asked { seat: u32, words: String },
}

/// A selection shown that another seat played: who, the move it is part of, what it did in the
/// game's words, and the turn it was played in, where it was seen beginning.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Moved {
    pub seat: u32,
    pub impulse: u64,
    pub lines: Vec<Line>,
    pub turn: Option<Turn>,
}

/// What a selection was, as its event says (`net::api::Played`): the game's id for the action,
/// and the kind and color of the piece it names, each empty where it says none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deed {
    pub action: String,
    pub piece: String,
    pub color: String,
}

/// A line of the game's words on a banner, and, on the first of those of a selection whose event
/// was shown, what that selection was: of several told at once, only the last is known. `by` is
/// the seat it is of, where that is not the banner's, and `step` the selection, by its number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub words: String,
    pub deed: Option<Deed>,
    pub by: Option<u32>,
    pub step: u64,
}

/// The phase as the view says it: its value, the round, and the look's words for it.
#[derive(Debug, Clone)]
pub struct Phase {
    pub value: String,
    pub round: Option<i64>,
    pub words: Option<String>,
}

impl PartialEq for Phase {
    /// The same phase of the same round: the words follow from the value.
    fn eq(&self, other: &Self) -> bool {
        (&self.value, self.round) == (&other.value, other.round)
    }
}

/// What the table shows that a banner tells of: the seat on impulse, whose turn it is, the phase
/// where the look names it, and what the server asks the seat on impulse where it is not the player's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Glance {
    pub seat: Option<u32>,
    pub phase: Option<Phase>,
    pub asked: Option<String>,
    pub turn: Option<Turn>,
}

impl Glance {
    /// Whose turn it is: the seat on impulse, where nothing says otherwise.
    fn owner(&self) -> Option<u32> {
        self.turn.map(|t| t.seat).or(self.seat)
    }
}

/// The table as the watcher sees it in a frame.
#[derive(Debug, Clone, Default)]
pub struct Sight {
    /// The watch, by its number (`WatchStatus::id`).
    pub watch: u64,
    /// The move event the position shown was told by (`Table::tick`), or none where it was
    /// read rather than told.
    pub told: Option<Tick>,
    pub glance: Glance,
    /// Nothing is told now: an earlier position is shown, or the game is not being played.
    pub quiet: bool,
    /// Whether the table has turn and move banners at all.
    pub turns: bool,
    /// The selection the position was told by, where another seat played it.
    pub moved: Option<Moved>,
    /// What a stage of a selection told of the phase the log had opened before.
    pub more: Option<Opened>,
    /// The phases the game's log opened since the position before, whoever's move brought them.
    pub opened: Vec<Opened>,
    /// The phase a game that has only begun is in, as a table of it is opened (`begins`).
    pub begins: Option<Opened>,
}

/// A phase the game's log opened with a heading (`BannerLook::opens`): its value, what its
/// banner is called, whether its round is said over that, and the lines under the heading.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub value: String,
    pub words: String,
    pub round: bool,
    pub lines: Vec<Line>,
}

/// Takes the phases a look has a heading for out of the lines a move was told with: each is
/// its heading's lines, up to the next heading. What is left is the move's own.
pub fn opened(look: Option<&BannerLook>, lines: &mut Vec<Line>) -> Vec<Opened> {
    let Some(look) = look.filter(|l| !l.opens.is_empty()) else {
        return Vec::new();
    };
    let phase = |line: &Line| {
        let (value, words, round) = look.opened_by(nouns::heading(&line.words)?)?;
        Some(Opened {
            value: value.to_string(),
            words: words.to_string(),
            round,
            lines: Vec::new(),
        })
    };
    let (mut out, mut own): (Vec<Opened>, Vec<Line>) = default();
    let mut within = false;
    for line in lines.drain(..) {
        if nouns::is_heading(&line.words) {
            let opens = phase(&line);
            within = opens.is_some();
            if let Some(opens) = opens {
                out.push(opens);
                continue;
            }
        }
        match out.last_mut().filter(|_| within) {
            Some(opened) => opened.lines.push(line),
            None => own.push(line),
        }
    }
    *lines = own;
    out
}

/// The phases the game's log says a move still being built has opened (`Watcher::foretell`): the
/// first of the seats to play a round chooses something before the round (the order they play
/// in, say), and what they do in it is the same move, sent once it is whole. The round has begun
/// for them as they have chosen. Only while the turn goes on: what the end of a move brings
/// waits for it to be sent. With them, the phase the view says then.
pub fn brings(
    table: &Table,
    turn: &crate::play::Turn,
    look: &BannerLook,
) -> Option<(Vec<Opened>, Option<Phase>)> {
    if turn.stage != crate::play::Stage::Choosing || turn.can_send() {
        return None;
    }
    let ext = &turn.preview()?.ext;
    let ply = |e: &serde_json::Value| e["ply"].as_u64();
    let last = |ext: &serde_json::Value| ext["log"].as_array()?.iter().filter_map(ply).max();
    let to = last(ext)?;
    let from = last(&table.state.state.ext).unwrap_or(0) + 1;
    let mut lines = logged(ext, from..=to);
    let mut opened = opened(Some(look), &mut lines);
    opened.retain(|o| look.words(&o.value).is_some());
    Some((opened, phase_of(&ext["view"], look))).filter(|(opened, _)| !opened.is_empty())
}

/// The phase a game that has only begun is in, by the heading its log has for it, where others
/// have played before the player saw the table: it would be told by no move of theirs. None once
/// a seat of this client's has played, nor after the first round.
pub fn begins(table: &Table, look: &BannerLook) -> Option<Opened> {
    let ext = &table.state.state.ext;
    let log = ext["log"].as_array()?;
    let phase = phase_of(&ext["view"], look).filter(|p| p.round == Some(1))?;
    let mine = |seat: u64| (table.game.seats.iter()).any(|s| s.yours && u64::from(s.seat) == seat);
    if !table.game.seats.iter().any(|s| s.yours)
        || log.iter().filter_map(|e| e["seat"].as_u64()).any(mine)
    {
        return None;
    }
    let mut opened = opened(Some(look), &mut logged(ext, 0..=u64::MAX));
    // What was done since is the log's to tell, not its heading's.
    let begun = opened.drain(..).rfind(|o| o.value == phase.value)?;
    Some(Opened {
        lines: Vec::new(),
        ..begun
    })
}

/// The lines of the selections numbered so in a position's log, as a banner has them.
fn logged(ext: &serde_json::Value, steps: std::ops::RangeInclusive<u64>) -> Vec<Line> {
    let entries = ext["log"].as_array().into_iter().flatten();
    let mut steps: Vec<u64> = (entries.filter_map(|e| e["ply"].as_u64()))
        .filter(|p| steps.contains(p))
        .collect();
    steps.dedup();
    let of = |step: u64| {
        (crate::moves::brief(ext, step, 0).into_iter()).map(move |words| Line {
            words: crate::chat::cut(&words, LINE_LONGEST),
            deed: None,
            by: None,
            step,
        })
    };
    steps.into_iter().flat_map(of).collect()
}

/// What the table last showed, to tell a change seen from one read: the watch, the move event
/// its position was told by, the last seat the turn was seen passing to, the phase, and what
/// another seat was asked (whose, and the words).
#[derive(Resource, Debug, Default)]
pub struct Watcher {
    watch: Option<u64>,
    told: Option<Tick>,
    seat: Option<u32>,
    phase: Option<Phase>,
    asked: Option<(u32, String)>,
    turn: Option<Turn>,
    /// The phases told ahead of the move that brings them (`foretell`), with their rounds.
    foretold: Vec<(String, Option<i64>)>,
}

impl Watcher {
    /// Looks at the table, and says what changed that a banner tells of: the move shown first,
    /// then the phase, then the turn, then what another seat is asked. Only a change the table was told by a move: a watch begun,
    /// a table read again, or the first sight after a quiet time, is taken as it is.
    pub fn look(&mut self, sight: Sight) -> Vec<Says> {
        if sight.quiet {
            self.watch = None;
            return Vec::new();
        }
        let glance = sight.glance;
        let owner = glance.owner();
        let fresh = self.watch != Some(sight.watch);
        if fresh || sight.told.is_none() {
            self.watch = Some(sight.watch);
            self.told = sight.told;
            self.seat = if fresh { owner } else { owner.or(self.seat) };
            self.turn = glance.turn;
            self.phase = glance.phase;
            self.asked = glance.seat.zip(glance.asked);
            if fresh {
                self.foretold.clear();
                let begins = sight.begins.map(|o| vec![o]).unwrap_or_default();
                return self.foretell(sight.watch, begins, self.phase.clone());
            }
            return Vec::new();
        }
        let new_move = sight.told != self.told;
        self.told = sight.told;
        let mut out = Vec::new();
        if let Some(mut moved) = sight.moved.filter(|_| new_move && sight.turns) {
            moved.turn = self.turn;
            // Nothing of its own is left to say where all it brought was a phase's.
            if !moved.lines.is_empty() || sight.opened.is_empty() {
                out.push(Says::Move(moved));
            }
        }
        out.extend(sight.more.filter(|_| new_move).map(Says::More));
        // The phases the log opened, in its order; the one the view says now is said last,
        // whether the log has a heading for it or not.
        let round = glance.phase.as_ref().and_then(|p| p.round);
        let now = glance.phase.as_ref().map(|p| &p.value);
        let foretold = |value: &String| self.foretold.contains(&(value.clone(), round));
        let changed = glance.phase != self.phase;
        let news = changed && !now.is_some_and(foretold);
        let (mut last, before): (Vec<_>, Vec<_>) = (sight.opened.into_iter())
            .filter(|o| new_move && !foretold(&o.value))
            .partition(|o| changed && Some(&o.value) == now);
        out.extend(before.into_iter().map(|opened| Says::Phase {
            value: opened.value,
            words: opened.words,
            round: round.filter(|_| opened.round),
            lines: opened.lines,
        }));
        if changed {
            if let Some(Phase {
                words: Some(words),
                round,
                value,
            }) = glance.phase.as_ref().filter(|_| news)
            {
                out.push(Says::Phase {
                    value: value.clone(),
                    words: words.clone(),
                    round: *round,
                    lines: last.pop().map(|o| o.lines).unwrap_or_default(),
                });
            }
            self.phase = glance.phase;
        }
        // A turn of the same seat's again is one more, where the view says so.
        let again = glance.turn.is_some_and(|t| t.said) && glance.turn != self.turn;
        self.turn = glance.turn;
        if let Some(seat) = owner
            && (self.seat != Some(seat) || again)
        {
            if sight.turns {
                out.push(Says::Turn(seat));
            }
            self.seat = Some(seat);
        }
        let asked = glance.seat.zip(glance.asked);
        if asked != self.asked {
            if let Some((seat, words)) = asked.clone().filter(|_| sight.turns) {
                out.push(Says::Asked { seat, words });
            }
            self.asked = asked;
        }
        out
    }

    /// What a move still being built has brought on already, by the position the server shows of
    /// it: the phases its log opened (`opened`), and the one the view says then. Each is told
    /// once: not again as the choice is taken back and made again, nor by the move as it is
    /// played.
    pub fn foretell(&mut self, watch: u64, opened: Vec<Opened>, phase: Option<Phase>) -> Vec<Says> {
        if self.watch != Some(watch) {
            return Vec::new();
        }
        let round = phase.as_ref().and_then(|p| p.round);
        let mut out = Vec::new();
        for o in opened {
            let told = (o.value.clone(), round);
            if self.foretold.contains(&told) {
                continue;
            }
            self.foretold.push(told);
            // The one the view goes on in is called what its phase is, with its round.
            let now = (phase.as_ref()).filter(|p| p.value == o.value && self.phase != phase);
            let words = now.and_then(|p| p.words.clone());
            out.push(Says::Phase {
                round: round.filter(|_| o.round || words.is_some()),
                words: words.unwrap_or(o.words),
                value: o.value,
                lines: o.lines,
            });
        }
        out
    }

    /// Whether this watch is one it has not looked at.
    pub fn is_new(&self, watch: u64) -> bool {
        self.watch != Some(watch)
    }

    /// The move event the table was last seen told by: the words told since are those of the
    /// selections after it.
    pub fn told(&self) -> Option<Tick> {
        self.told
    }

    /// Forgets the table: the next is taken as it is.
    pub fn forget(&mut self) {
        self.watch = None;
    }
}

/// The selection the table shows was told by, where another seat played it: who, the move it
/// is part of, and the game's words for the selections shown since `after` (the last told).
/// None where it was this client's own, unless what it did is `heralded`, or nobody's.
pub fn moved(table: &Table, after: Option<Tick>, heralded: bool) -> Option<Moved> {
    let (_, played) = table.played.as_ref()?;
    let seat = played.seat?;
    let own = table.game.seats.iter().any(|s| s.seat == seat && s.yours);
    if own && !played.made_for && !heralded {
        return None;
    }
    Some(Moved {
        seat,
        impulse: played.impulse,
        lines: told_lines(table, after),
        turn: None,
    })
}

/// What a stage of a selection (`stages.rs`) told that is under no heading of its own (`lines`):
/// more of the phase the log had opened by then, if it had.
fn goes_on(
    table: &Table,
    look: Option<&BannerLook>,
    after: Option<Tick>,
    lines: Vec<Line>,
) -> Option<Opened> {
    let (tick, after) = (table.tick()?, after?);
    if tick.seq != after.seq || tick.stage == 0 || lines.is_empty() {
        return None;
    }
    let mut before = told_lines(table, None);
    before.truncate(
        before
            .len()
            .saturating_sub(told_lines(table, Some(after)).len()),
    );
    let under = opened(look, &mut before).pop()?;
    Some(Opened { lines, ..under })
}

/// Leaves of what was told only the last selection that says anything, without the one that is
/// nothing to tell (`silent`).
pub fn last_step(lines: &mut Vec<Line>, silent: Option<u64>) {
    lines.retain(|l| Some(l.step) != silent);
    if let Some(last) = lines.last().map(|l| l.step) {
        lines.retain(|l| l.step == last);
    }
}

/// The game's words for the selections shown since `after`, whoever played them, the first of
/// the last selection's with what that was.
fn told_lines(table: &Table, after: Option<Tick>) -> Vec<Line> {
    let Some(((seq, played), tick)) = table.played.as_ref().zip(table.tick()) else {
        return Vec::new();
    };
    let ext = &table.state.state.ext;
    // A game that keeps no log says only what the last selection did.
    let logs = ext["log"].is_array();
    let from = match after {
        Some(a) if a.seq < *seq && logs => a.seq + 1,
        _ => *seq,
    };
    // Of a selection shown in stages, what those before this one told is not told again.
    let had = (after.filter(|a| a.seq == *seq && a.stage < tick.stage && logs))
        .and_then(|a| Some(crate::stages::read(&table.state.state).get(a.stage)?.lines))
        .unwrap_or_default();
    let deed = Deed {
        action: played.action.clone(),
        piece: played.piece.clone(),
        color: played.color.clone(),
    };
    let of = |step: u64| {
        let deed = deed.clone();
        let had = if step == *seq { had } else { 0 };
        (crate::moves::brief(ext, step, had).into_iter().enumerate()).map(move |(n, words)| Line {
            words: crate::chat::cut(&words, LINE_LONGEST),
            deed: (n == 0 && step == *seq).then(|| deed.clone()),
            by: None,
            step,
        })
    };
    (from..=*seq).flat_map(of).collect()
}

/// The phase a position's view says, in the look's words.
fn phase_of(view: &serde_json::Value, look: &BannerLook) -> Option<Phase> {
    let value = match &view[look.phase.as_str()] {
        serde_json::Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let round = look.round.as_deref().and_then(|key| view[key].as_i64());
    Some(Phase {
        words: look.words(&value).map(str::to_string),
        value,
        round,
    })
}

/// What the table shows that a banner tells of, with the game's look (`[banner]`).
pub fn glance(table: &Table, look: Option<&BannerLook>) -> Glance {
    let phase = look.and_then(|look| phase_of(&table.state.state.ext["view"], look));
    let seat = table.state.impulse_seat;
    let others = seat.filter(|n| !table.game.seats.iter().any(|s| s.seat == *n && s.yours));
    let asked = others
        .and_then(|_| table.state.state.impulse_words())
        .map(|words| crate::chat::cut(words, LINE_LONGEST));
    Glance {
        seat,
        phase,
        asked,
        turn: turn_of(table, look),
    }
}

/// Whether a table has turn banners: not one of one seat, nor one where this client holds
/// several (a game against oneself), where the turn changes with every move.
pub fn turns_at(table: &Table) -> bool {
    table.info.seats.len() >= 2 && table.game.seats.iter().filter(|s| s.yours).count() <= 1
}

/// How shown a banner is `t` seconds after it began fading in, holding `hold` seconds: from 0
/// to 1 and back, eased at either end; none once it has faded out.
pub fn alpha(t: f32, hold: f32) -> Option<f32> {
    let out_at = FADE_IN + hold;
    if t < FADE_IN {
        Some(ease(t.max(0.0) / FADE_IN))
    } else if t < out_at {
        Some(1.0)
    } else if t < out_at + FADE_OUT {
        Some(ease(1.0 - (t - out_at) / FADE_OUT))
    } else {
        None
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How far into the fade in a banner is shown `a` (`ease`'s inverse).
fn uneased(a: f32) -> f32 {
    0.5 - ((1.0 - 2.0 * a.clamp(0.0, 1.0)).asin() / 3.0).sin()
}

/// The banners showing and to come: one at a time, each with how long it holds.
#[derive(Debug)]
pub struct Fade<T> {
    now: Option<(T, f32, f32)>,
    queue: VecDeque<(T, f32)>,
    begun: u64,
}

impl<T> Default for Fade<T> {
    fn default() -> Self {
        Fade {
            now: None,
            queue: VecDeque::new(),
            begun: 0,
        }
    }
}

impl<T> Fade<T> {
    /// Shows these in turn, each with its hold, in place of whatever shows or waits: the first
    /// from as far as the one showing had faded in, so that it does not flicker.
    pub fn show(&mut self, banners: Vec<(T, f32)>) {
        let mut banners = VecDeque::from(banners);
        let Some((first, hold)) = banners.pop_front() else {
            return;
        };
        let shown = self
            .now
            .as_ref()
            .and_then(|(_, t, hold)| alpha(*t, *hold))
            .unwrap_or(0.0);
        self.now = Some((first, FADE_IN * uneased(shown), hold));
        self.queue = banners;
        self.begun += 1;
    }

    /// Shows these after whatever shows or waits; at once where nothing does.
    pub fn then(&mut self, banners: Vec<(T, f32)>) {
        if self.now.is_none() {
            return self.show(banners);
        }
        self.queue.extend(banners);
    }

    /// The last banner to show, waiting or showing, and how long it holds.
    pub fn last_mut(&mut self) -> Option<(&mut T, &mut f32)> {
        match self.queue.back_mut() {
            Some((b, hold)) => Some((b, hold)),
            None => self.now.as_mut().map(|(b, _, hold)| (b, hold)),
        }
    }

    /// The last banner changed (`last_mut`): drawn again, and where it is the one showing,
    /// holding anew from now, faded in again from as far as it had faded out.
    pub fn renew(&mut self) {
        if !self.queue.is_empty() {
            return;
        }
        if let Some((_, t, hold)) = &mut self.now {
            let shown = alpha(*t, *hold).unwrap_or(0.0);
            *t = if *t < FADE_IN {
                *t
            } else {
                FADE_IN * uneased(shown)
            };
            self.begun += 1;
        }
    }

    /// Those that wait and are nothing to show any more go; the one showing is left to be read.
    fn forget(&mut self, gone: impl Fn(&T) -> bool) {
        self.queue.retain(|(banner, _)| !gone(banner));
    }

    /// Every banner showing or waiting, and how long it holds.
    fn all_mut(&mut self) -> impl Iterator<Item = (&mut T, &mut f32)> {
        let now = self.now.iter_mut().map(|(b, _, hold)| (b, hold));
        now.chain(self.queue.iter_mut().map(|(b, hold)| (b, hold)))
    }

    /// Those kept with no end that `are` over (each told whether it is the last) hold as long as
    /// any other (`hold`): the one showing no longer than that from when it came, so one read
    /// by now fades out from now.
    fn rest(&mut self, are: impl Fn(&T, bool) -> bool, hold: impl Fn(&T) -> f32) {
        let behind = self.queue.len();
        if let Some((b, t, held)) = &mut self.now
            && held.is_infinite()
            && are(b, behind == 0)
        {
            *held = hold(b).max(*t - FADE_IN);
        }
        for (n, (b, held)) in self.queue.iter_mut().enumerate() {
            if held.is_infinite() && are(b, n + 1 == behind) {
                *held = hold(b);
            }
        }
    }

    /// The banner showing is drawn again as it stands: what it says changed.
    fn redraw(&mut self) {
        self.begun += 1;
    }

    /// The banner showing fades out from now.
    fn end(&mut self) {
        if let Some((_, t, hold)) = &mut self.now {
            *t = t.max(FADE_IN);
            *hold = *t - FADE_IN;
        }
    }

    /// How long until the last banner has been read: those before it shown and faded out, and
    /// it faded in and shown for `dwell` of it.
    pub fn left(&self, dwell: impl Fn(&T, f32) -> f32) -> f32 {
        let Some((now, t, hold)) = &self.now else {
            return 0.0;
        };
        let whole = |hold: f32| FADE_IN + hold + FADE_OUT;
        match self.queue.back() {
            None => (FADE_IN + dwell(now, *hold) - t).max(0.0),
            Some((last, last_hold)) => {
                let before: f32 = self
                    .queue
                    .iter()
                    .take(self.queue.len() - 1)
                    .map(|(_, h)| whole(*h))
                    .sum();
                (whole(*hold) - t).max(0.0) + before + FADE_IN + dwell(last, *last_hold)
            }
        }
    }

    /// Takes away whatever shows or waits.
    pub fn clear(&mut self) {
        self.now = None;
        self.queue.clear();
    }

    /// `dt` seconds on: the banner showing, and how shown it is. One that has faded out gives
    /// way to the next.
    pub fn step(&mut self, dt: f32) -> Option<(&T, f32)> {
        if let Some((_, t, _)) = &mut self.now {
            *t += dt;
        }
        while let Some((_, t, hold)) = &self.now
            && alpha(*t, *hold).is_none()
        {
            self.now = self.queue.pop_front().map(|(b, hold)| (b, 0.0, hold));
            if self.now.is_some() {
                self.begun += 1;
            }
        }
        self.now
            .as_ref()
            .map(|(b, t, hold)| (b, alpha(*t, *hold).unwrap_or(0.0)))
    }

    /// How many banners have begun: a new number is a new banner to draw.
    pub fn begun(&self) -> u64 {
        self.begun
    }
}

/// A banner as it is drawn: a line over its words (the round), its words (none where the seat's
/// emblem says whose it is), a line under them (who sits at the seat), the game's words for what
/// the seat did last, what the server asks it now (another seat's), the paints beside the words, and whether it is a phase's, larger. A seat's
/// says which, and the move it tells of once it tells of one; a phase's, its value in the view.
/// Another seat's says the turn it is of (`turn`), what the server asks somebody else in it
/// (`asked_of`, their label), and whether that turn is over and waits to be confirmed (`ok`).
/// A phase whose scene has a title is called that, large, and its own words are under it (`great`).
/// The last one of a game says how it ended (`ended`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Banner {
    pub over: Option<String>,
    pub words: String,
    pub under: Option<String>,
    pub lines: Vec<Line>,
    pub asked: Option<String>,
    pub paints: Vec<Color>,
    pub large: bool,
    pub seat: Option<u32>,
    pub impulse: Option<u64>,
    pub phase: Option<String>,
    pub turn: Option<Turn>,
    pub asked_of: Option<String>,
    pub ok: bool,
    pub great: bool,
    pub ended: Option<Standings>,
}

impl Banner {
    /// Whether a selection is told on this banner: one of its turn, whoever played it, where
    /// the view says whose turn it is; else one of its seat's turn, or of this move.
    pub fn takes(&self, moved: &Moved) -> bool {
        if self.large {
            return false;
        }
        match (self.turn, moved.turn) {
            (Some(own), Some(turn)) if own.said => own == turn,
            _ => self.seat == Some(moved.seat) && self.impulse.is_none_or(|i| i == moved.impulse),
        }
    }

    /// The selection's words take the place of those said, where it has any; what the seat was
    /// asked is answered. At most `most` lines are kept, the latest, and with them what they are
    /// of.
    pub fn tell(&mut self, moved: &Moved, most: usize) {
        self.impulse = Some(moved.impulse);
        self.asked = None;
        self.asked_of = None;
        if moved.lines.is_empty() {
            return;
        }
        self.lines.clone_from(&moved.lines);
        let over = self.lines.len().saturating_sub(most);
        let deed = self.lines.drain(..over).rev().find_map(|l| l.deed);
        if let Some(first) = self.lines.first_mut()
            && first.deed.is_none()
        {
            first.deed = deed;
        }
    }
}

/// What a seat did as another's banner tells it: each line says of whom it is, by the seat's label
/// where the game's words do not have it.
fn told_by(moved: &Moved, table: &Table) -> Moved {
    let label = table.seat_label(moved.seat);
    let mut moved = moved.clone();
    for (n, line) in moved.lines.iter_mut().enumerate() {
        line.by = Some(moved.seat);
        if n == 0 && !line.words.contains(&label) {
            line.words = format!("{label}: {}", line.words);
        }
    }
    moved
}

/// Whether this seat's banners say whose they are by its emblem: those in a look's own art, where
/// the status board has one for the seat. No label or player's name stands over their words.
pub fn by_emblem(table: &Table, appearances: Option<&Appearances>, seat: u32) -> bool {
    let look = appearances.and_then(|a| a.for_game(&table.info.id));
    let color = (table.info.seats.iter())
        .find(|s| s.seat == seat)
        .map(|s| s.color.as_str());
    look.zip(color).is_some_and(|(look, color)| {
        look.banner.as_ref().is_some_and(|b| b.art.is_some())
            && (look.status.as_ref()).is_some_and(|s| s.emblems.contains_key(color))
    })
}

/// What a banner says, in words and paints, at this table, in the turn shown (`turn`; a move's
/// says its own).
pub fn banner(
    says: &Says,
    table: &Table,
    appearances: Option<&Appearances>,
    turn: Option<Turn>,
    most: usize,
) -> Banner {
    match says {
        Says::Turn(of) | Says::Move(Moved { seat: of, .. }) | Says::Asked { seat: of, .. } => {
            let turn = match says {
                Says::Move(moved) => moved.turn,
                _ => turn,
            };
            let seat = &head(table, turn, *of);
            let yours = yours(table, *seat);
            let label = table.seat_label(*seat);
            let paints = table
                .info
                .seats
                .iter()
                .find(|d| d.seat == *seat)
                .zip(appearances)
                .map(|(d, a)| a.seat_paints(&table.info.id, d))
                .unwrap_or_default();
            let player = table.player(*seat);
            let named = !by_emblem(table, appearances, *seat);
            let (words, under) = if yours && matches!(says, Says::Turn(_)) {
                ("Your turn".to_string(), named.then_some(label))
            } else if !named {
                default()
            } else {
                let under = (player != label).then_some(player);
                (label, under)
            };
            let mut banner = Banner {
                words,
                under,
                paints,
                seat: Some(*seat),
                turn: turn.filter(|t| t.seat == *seat && !yours),
                ..default()
            };
            match says {
                Says::Move(moved) if of == seat => banner.tell(moved, most),
                Says::Move(moved) => banner.tell(&told_by(moved, table), most),
                Says::Asked { words, .. } => {
                    banner.asked = Some(words.clone());
                    banner.asked_of = (of != seat).then(|| table.seat_label(*of));
                }
                _ => {}
            }
            banner
        }
        Says::More(opened) => {
            let phase = Says::Phase {
                value: opened.value.clone(),
                words: opened.words.clone(),
                round: None,
                lines: opened.lines.clone(),
            };
            banner(&phase, table, appearances, turn, most)
        }
        Says::Phase {
            value,
            words,
            round,
            lines,
        } => {
            let look = appearances.and_then(|a| a.for_game(&table.info.id));
            let art = look.and_then(|l| l.banner.as_ref()?.art.as_ref());
            let title = art.and_then(|a| a.scenes.get(value)?.title.as_ref());
            let title = title.filter(|t| round.is_some() || !t.contains("{}"));
            let round = round.map(|r| r.to_string());
            let great = title.map(|t| t.replace("{}", round.as_deref().unwrap_or_default()));
            let (over, words, under, great) = match great {
                Some(title) => (None, title, Some(words.clone()), true),
                None => {
                    let over = round.map(|r| format!("Round {r}"));
                    (over, words.clone(), None, false)
                }
            };
            Banner {
                over,
                words,
                under,
                lines: lines.iter().take(LINES_MOST_PHASE).cloned().collect(),
                large: true,
                phase: Some(value.clone()),
                great,
                ..default()
            }
        }
    }
}

/// Whether a banner stays until its turn is over: another seat's, where the view says whose turn
/// it is.
fn stays(banner: &Banner) -> bool {
    !banner.large && banner.turn.is_some_and(|t| t.said)
}

/// How long a banner of this kind holds, at the player's pace (`scale`, `pace_scale`): longer
/// for what another seat is asked, to be read.
fn hold(banner: &Banner, scale: f32) -> f32 {
    let asked = banner.asked.as_deref().map_or(0, asked_lines);
    match (banner.large, banner.impulse) {
        (true, _) => (PHASE_HOLD + LINE_HOLD * banner.lines.len() as f32) * scale,
        (false, None) => (HOLD + LINE_HOLD * asked as f32).min(MOVE_HOLD_MOST) * scale,
        (false, Some(_)) => move_hold(reading(&banner.lines) + asked) * scale,
    }
}

/// How many lines' reading these are, a long one more than one: the next selection's take their
/// place, so they are to be read by then.
pub fn reading(lines: &[Line]) -> usize {
    let long = |l: &Line| l.words.chars().count().div_ceil(ASKED_LINE).max(1);
    lines.iter().map(long).sum()
}

/// How many lines' reading what another seat is asked is reckoned: one for each `ASKED_LINE`
/// characters begun, and one more.
pub fn asked_lines(words: &str) -> usize {
    words.chars().count().div_ceil(ASKED_LINE) + 1
}

/// What a banner says another seat is asked: the server's words, written to that seat, quoted
/// as its; by its label (`of`) where it is not the banner's.
pub fn asked_words(of: Option<&str>, words: &str) -> String {
    let of = of.map(|label| format!("{label} ")).unwrap_or_default();
    format!("{of}is asked: \u{201c}{words}\u{201d}")
}

/// How long a move's banner holds at *Normal*, with this many lines of the game's words.
pub fn move_hold(lines: usize) -> f32 {
    (MOVE_HOLD + LINE_HOLD * lines as f32).min(MOVE_HOLD_MOST)
}

/// How long the next move waits once a banner has faded in, holding `hold`: a turn's, a moment
/// to see the seat; any other, as long as it holds, to read it.
pub fn dwell(banner: &Banner, hold: f32, scale: f32) -> f32 {
    if !banner.large && banner.impulse.is_none() {
        (TURN_DWELL * scale).min(hold)
    } else {
        hold
    }
}

/// How much longer than at *Normal* banners hold at this pace: at *At once*, as at *Normal*,
/// since nothing waits for them.
pub fn pace_scale(pace: Pace) -> f32 {
    match pace {
        Pace::Off => 1.0,
        other => other.dwell(),
    }
}

/// Tells of a change on the banners: a move on its turn's banner, or that of its move, where
/// that is the last to show; else on one of its own, in place of what shows. What another seat
/// is asked on the last to show where that is the seat's, or the turn's it is asked in, else on
/// one of its own after it; but nothing is said of it where the emblem says whose a banner is
/// ([`by_emblem`]): what came of it is told once it is answered. A phase or a turn follows what
/// shows. Another seat's stays until its turn is over ([`stays`], and wherever turns are
/// confirmed, `Telling::confirm`), and nothing takes the place of one that waits to be confirmed.
/// Where the emblem says whose a banner is, one begins with something done.
fn tell(fade: &mut Fade<Banner>, says: &Says, table: &Table, how: Telling) {
    let holds = |banner: &Banner| {
        if how.goes_on || stays(banner) || how.confirm && (banner.turn.is_some() || banner.large) {
            f32::INFINITY
        } else {
            hold(banner, how.scale)
        }
    };
    let most = if how.confirm {
        LINES_MOST_CONFIRMED
    } else {
        LINES_MOST
    };
    if let Says::Move(moved) = says
        && let Some((last, held)) = fade.last_mut()
        && !last.ok
        && last.takes(moved)
    {
        // The end of a move, say: what was done last is still what stands there.
        if moved.lines.is_empty() && !last.lines.is_empty() && last.asked.is_none() {
            last.impulse = Some(moved.impulse);
            return;
        }
        if last.seat == Some(moved.seat) {
            last.tell(moved, most);
        } else {
            last.tell(&told_by(moved, table), most);
        }
        *held = holds(last);
        fade.renew();
        return;
    }
    if let Says::More(opened) = says
        && let Some((last, held)) = fade.last_mut()
        && last.phase.as_ref() == Some(&opened.value)
        && !last.ok
    {
        last.lines.extend(opened.lines.iter().cloned());
        let over = last.lines.len().saturating_sub(LINES_MOST_PHASE);
        last.lines.drain(..over);
        *held = holds(last);
        if held.is_finite() {
            // The lines before these were read as they came.
            *held = (PHASE_HOLD + LINE_HOLD * opened.lines.len() as f32) * how.scale;
        }
        fade.renew();
        return;
    }
    let whose = match says {
        Says::Turn(seat) => Some(*seat),
        Says::Move(moved) => Some(head(table, moved.turn, moved.seat)),
        Says::Asked { seat, .. } => Some(head(table, how.turn, *seat)),
        Says::Phase { .. } | Says::More(_) => None,
    };
    let unnamed = whose.is_some_and(|seat| by_emblem(table, how.appearances, seat));
    if let Says::Asked { seat, words } = says
        && !unnamed
        && let Some((last, held)) = fade.last_mut()
        && !last.large
        && !last.ok
        && last.seat == Some(head(table, how.turn, *seat))
        && (last.turn.is_none_or(|t| !t.said) || last.turn == how.turn)
    {
        last.asked = Some(words.clone());
        last.asked_of = (last.seat != Some(*seat)).then(|| table.seat_label(*seat));
        *held = holds(last);
        fade.renew();
        return;
    }
    let nothing_to_say = match says {
        Says::Turn(seat) => !yours(table, *seat),
        Says::Move(moved) => moved.lines.is_empty(),
        Says::Asked { .. } => true,
        Says::Phase { .. } | Says::More(_) => false,
    };
    if unnamed && nothing_to_say {
        return;
    }
    let mut banner = banner(says, table, how.appearances, how.turn, most);
    // A phase's is read, and not over anything, as soon as all of it is there.
    banner.ok = how.confirm && banner.large && !how.goes_on;
    let held = holds(&banner);
    let waits = fade.all_mut().any(|(b, _)| b.ok);
    match says {
        Says::Move(_) if !waits => fade.show(vec![(banner, held)]),
        _ => fade.then(vec![(banner, held)]),
    }
}

/// No more is to come on a phase's banner that was kept for it: the player may confirm it.
fn close(fade: &mut Fade<Banner>) {
    let mut closed = false;
    for (banner, held) in fade.all_mut() {
        if banner.large && !banner.ok && held.is_infinite() {
            banner.ok = true;
            closed = true;
        }
    }
    if closed {
        fade.redraw();
    }
}

/// How banners are told: the game's looks, the pace's scale, the turn the table shows, whether
/// the player confirms each of another seat, and whether more is still to come on the banner told
/// (`Says::More`), which stays for it.
#[derive(Clone, Copy, Default)]
struct Telling<'a> {
    appearances: Option<&'a Appearances>,
    scale: f32,
    turn: Option<Turn>,
    confirm: bool,
    goes_on: bool,
}

/// The game is over: how it ended is said after whatever else is to be read, until the player
/// clicks its button. `told` is the watch it was said in, so that it is said once; a game that goes
/// on again (a move taken back) has it no more.
fn end_game(
    fade: &mut Fade<Banner>,
    told: &mut Option<u64>,
    watch: u64,
    table: &Table,
    look: Option<&BannerLook>,
) {
    let end = look.filter(|l| l.art.is_some());
    let ended = end.and_then(|l| Standings::of(table, l.end.as_ref()?));
    let Some(ended) = ended else {
        if told.take().is_some() {
            fade.forget(|b| b.ended.is_some());
            if matches!(&fade.now, Some((b, ..)) if b.ended.is_some()) {
                fade.end();
            }
        }
        return;
    };
    if told.replace(watch) == Some(watch) {
        return;
    }
    let banner = Banner {
        words: ended.title.clone(),
        large: true,
        ok: true,
        ended: Some(ended),
        ..default()
    };
    fade.then(vec![(banner, f32::INFINITY)]);
}

/// The last banner's turn is over, where it is another seat's and not the one the table shows: it
/// waits to be confirmed, if it says what was done in it.
fn end_turn(fade: &mut Fade<Banner>, how: Telling) {
    if let Some((last, held)) = fade.last_mut()
        && !last.ok
        && held.is_infinite()
        && last.turn != how.turn
    {
        if last.impulse.is_some() {
            last.ok = true;
            last.asked = None;
            fade.redraw();
        } else {
            *held = hold(last, how.scale);
        }
    }
}

/// Where turns are not confirmed: none waits for it, and what was kept holds no longer than any
/// other once what it was kept for is over, or another waits behind it. The last is kept while
/// more is to come on it, and another seat's for as long as its turn is the one the table shows.
fn let_go(fade: &mut Fade<Banner>, how: Telling) {
    let mut waited = false;
    for (banner, _) in fade.all_mut().filter(|(b, _)| b.ok && b.ended.is_none()) {
        banner.ok = false;
        waited = true;
    }
    let kept = |b: &Banner| how.goes_on || stays(b) && b.turn == how.turn;
    fade.rest(
        |b, last| b.ended.is_none() && !(last && kept(b)),
        |b| hold(b, how.scale),
    );
    if waited {
        fade.redraw();
    }
}

/// The banners showing and to come, the last one drawn and how large, and how far a look's art
/// has come out round it.
#[derive(Resource, Default)]
struct Shown {
    fade: Fade<Banner>,
    ended: Option<u64>,
    drawn: Option<(u64, f32)>,
    motion: art::Motion,
}

/// A battle's card along the window's top (`battle.rs`), which a banner stands under.
type BattleCard = (With<crate::battle::CardStrip>, Without<BannerRoot>);

/// The colors something was made with: its background, its words', its border's, its picture's
/// and its words' shadow's.
#[derive(Default)]
struct Made {
    background: Option<Color>,
    text: Option<Color>,
    border: Option<BorderColor>,
    image: Option<Color>,
    shadow: Option<Color>,
}

/// Something of a banner whose colors fade: the colors it was made with, taken the first time
/// it is faded.
#[derive(Component, Default)]
struct Faded(Option<Made>);

/// What of a banner fades, and its colors.
type FadedParts<'w> = (
    &'w mut Faded,
    Option<&'w mut BackgroundColor>,
    Option<&'w mut TextColor>,
    Option<&'w mut BorderColor>,
    Option<&'w mut ImageNode>,
    Option<&'w mut TextShadow>,
);

fn spawn_root(mut commands: Commands) {
    commands.spawn((
        BannerRoot,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: px(TOP),
            left: px(0),
            right: px(0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        // Over the table and what is spread over it, under the card of words and the menus.
        GlobalZIndex(35),
        Pickable::IGNORE,
    ));
}

/// The badges of the position last shown, and what it was told by, to see one come that its
/// look heralds.
#[derive(Default)]
struct Marked {
    at: Option<(u64, Option<Tick>, u64)>,
    badges: BTreeMap<String, Vec<String>>,
}

impl Marked {
    /// Whether the position now shown, of the watch, the selection and the moves `at` says, has
    /// a badge `is` holds for where the last of the same watch had none.
    fn step(
        &mut self,
        at: (u64, Option<Tick>, u64),
        table: &Table,
        is: impl Fn(&str) -> bool,
    ) -> bool {
        if self.at == Some(at) {
            return false;
        }
        let now = table.state.state.badges();
        let same = self.at.is_some_and(|(watch, _, _)| watch == at.0);
        let come = same && !crate::badges::come(&self.badges, &now, is).is_empty();
        (self.at, self.badges) = (Some(at), now);
        come
    }
}

/// Looks at the table, and shows a banner for what changed. While banners are read, the next
/// move waits for them.
#[allow(clippy::too_many_arguments)]
fn notice(
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    pace: Option<Res<MovePace>>,
    mut paced: Option<ResMut<Paced>>,
    (time, show): (Res<Time>, Option<Res<crate::stages::Show>>),
    (on, confirms, waits): (Res<BannersOn>, Res<ConfirmTurns>, Waits),
    (mut watcher, mut marked): (ResMut<Watcher>, Local<Marked>),
    mut shown: ResMut<Shown>,
) {
    let Some(table) = watch.table.as_ref() else {
        watcher.forget();
        *marked = Marked::default();
        shown.fade.clear();
        shown.ended = None;
        if let Some(paced) = &mut paced {
            paced.looked(false);
        }
        return;
    };
    let appearances = appearances.as_deref();
    let of_game = appearances.and_then(|a| a.for_game(&table.info.id));
    let look = of_game.and_then(|a| a.banner.as_ref());
    let told = table.tick();
    let before = watcher.told();
    let now = time.elapsed_secs_f64();
    // What dice say is told once they lie still.
    if table.again.is_none() && show.is_some_and(|show| crate::stages::falls(table, &show, now)) {
        return;
    }
    // The game as it stands, not the earlier position looked at meanwhile.
    let heralded = table.again.is_none()
        && marked.step((watch.id(), told, table.state.move_seq), table, |key| {
            of_game.is_some_and(|l| l.badges.get(key).is_some_and(|b| b.heralded))
        });
    let news = (told != before && table.again.is_none()).then_some(());
    let mut moved = news.and_then(|()| moved(table, before, heralded));
    let mut more = None;
    let opened = match &mut moved {
        Some(moved) => opened(look, &mut moved.lines),
        None => news.map_or_else(Vec::new, |()| {
            let mut lines = told_lines(table, before);
            let opens = opened(look, &mut lines);
            more = goes_on(table, look, before, lines);
            opens
        }),
    };
    if let Some(moved) = &mut moved {
        let silent = (table.played.as_ref()).filter(|(_, played)| {
            !heralded && look.is_some_and(|l| l.silent.contains(&played.action))
        });
        last_step(&mut moved.lines, silent.map(|(seq, _)| *seq));
    }
    // How a battle's dice fell is its card's to say, where that is drawn under its banner's scene
    // (`fight.rs`).
    let card = of_game.and_then(|l| l.battle.as_ref()?.banner.as_ref());
    let opened = opened.into_iter().filter(|o| Some(&o.value) != card);
    let opened: Vec<Opened> = opened.collect();
    let glance = glance(table, look);
    let owner = glance.owner();
    let new = look.filter(|_| watcher.is_new(watch.id()));
    let begins = new.and_then(|look| begins(table, look));
    let mut says = watcher.look(Sight {
        begins,
        watch: watch.id(),
        told,
        glance,
        quiet: table.again.is_some() || table.state.status != "active",
        turns: turns_at(table),
        moved,
        more,
        opened,
    });
    // What the player has chosen may have begun a round, though their move is not sent yet.
    if watch.is_changed()
        && table.to_play()
        && let Some((opened, phase)) =
            (look.zip(watch.turn.as_ref())).and_then(|(look, turn)| brings(table, turn, look))
    {
        says.extend(watcher.foretell(watch.id(), opened, phase));
    }
    if table.again.is_some() {
        // An earlier position is shown: what the banners say of the game stands.
        let gated = shown.fade.all_mut().any(|(b, _)| b.ok);
        if let Some(paced) = &mut paced {
            paced.looked(gated);
        }
        return;
    }
    let how = Telling {
        appearances,
        scale: pace_scale(pace.map_or(Pace::Normal, |p| p.0)),
        // Once the game is over, no turn goes on.
        turn: turn_of(table, look).filter(|_| table.state.status == "active"),
        confirm: confirms.0 && crate::net::confirms_at(table),
        goes_on: false,
    };
    // More of what the last of these tells is still to be shown.
    let goes_on = table.staged().is_some_and(crate::stages::Staged::goes_on);
    let Shown { fade, ended, .. } = &mut *shown;
    if !how.confirm {
        let_go(fade, Telling { goes_on, ..how });
    } else if told != before
        && let Some((_, played)) = &table.played
        && !played.made_for
        && played.seat.is_some_and(|s| yours(table, s))
        && fade.all_mut().any(|(b, _)| b.ok)
    {
        // The player went on without a click: the turn before was read.
        fade.clear();
    }
    // Whatever *Settings* says of banners, what is to be confirmed has one: what others do, and
    // the phases.
    let says = says.iter().filter(|s| {
        on.0 || how.confirm
            && match s {
                Says::Turn(seat) => !yours(table, *seat),
                Says::Phase { .. } | Says::More(_) | Says::Move(_) | Says::Asked { .. } => true,
            }
    });
    let (moves, rest): (Vec<_>, Vec<_>) = says.partition(|s| matches!(s, Says::Move(_)));
    let any = !moves.is_empty() || !rest.is_empty();
    for s in moves {
        tell(fade, s, table, how);
    }
    // What was just told may have ended the turn it was played in.
    if how.confirm {
        end_turn(fade, how);
    }
    for (n, s) in rest.iter().enumerate() {
        let goes_on = goes_on && n + 1 == rest.len();
        tell(fade, s, table, Telling { goes_on, ..how });
    }
    if !how.confirm {
        // What was told may have been the last of its turn, or have another behind it now.
        let_go(fade, Telling { goes_on, ..how });
    } else if !goes_on {
        close(fade);
    }
    if on.0 || how.confirm {
        end_game(fade, ended, watch.id(), table, look);
    }
    // "Your turn" that waited behind a phase's banner until the player had played it is late.
    fade.forget(|b| {
        let own = b.seat.filter(|seat| yours(table, *seat));
        b.lines.is_empty() && own.is_some() && own != owner
    });
    // The player is asked something in the turn: its banner goes once read, for it is over what
    // they choose from. To answer is to have read it; what is played after has a banner again.
    if table.to_play() {
        fade.rest(
            |b, last| last && !b.ok && (how.confirm || stays(b)),
            |b| hold(b, how.scale),
        );
    }
    if let Some(paced) = &mut paced {
        // What waits to be told (`moment.rs`) is still to be read once it is.
        if any || waits.now().next_waits() && fade.last_mut().is_some() {
            paced.hold(fade.left(|b, held| dwell(b, hold(b, how.scale).min(held), how.scale)));
        }
        paced.looked(fade.all_mut().any(|(b, _)| b.ok));
    }
}

/// The button under a turn that is over is clicked: its banner goes, and the game goes on once
/// those after it have been read.
fn on_ok(
    _: On<Activate>,
    pace: Option<Res<MovePace>>,
    paced: Option<ResMut<Paced>>,
    mut shown: ResMut<Shown>,
) {
    let fade = &mut shown.fade;
    match &mut fade.now {
        Some((banner, ..)) if banner.ok => banner.ok = false,
        _ => return,
    }
    fade.end();
    if let Some(mut paced) = paced
        && !fade.all_mut().any(|(b, _)| b.ok)
    {
        let scale = pace_scale(pace.map_or(Pace::Normal, |p| p.0));
        let waits = !fade.queue.is_empty();
        let left = fade.left(|b, _| dwell(b, hold(b, scale), scale));
        paced.go_on(if waits { left } else { 0.0 });
    }
}

/// What the button is made of beside what shows it: it is clicked, by the mouse or a headset's ray.
fn ok_button() -> impl Bundle {
    (button_ok(), observe(on_ok))
}

/// A button that says something has been read, without what a click on it does.
pub fn button_ok() -> impl Bundle {
    (
        OkButton,
        Name::new("OK"),
        Button,
        Hovered::default(),
        UiTransform::default(),
    )
}

/// The button grows a little under the pointer.
fn light_ok(mut buttons: Query<(&Hovered, &mut UiTransform), With<OkButton>>) {
    for (hovered, mut transform) in &mut buttons {
        let scale = Vec2::splat(if hovered.get() { OK_LIFT } else { 1.0 });
        if transform.scale != scale {
            transform.scale = scale;
        }
    }
}

/// How much larger the button is under the pointer.
const OK_LIFT: f32 = 1.1;

/// What a banner in a look's art is made with, besides the banner: the table and what names
/// things there, the pictures, and the room it has.
#[derive(SystemParam)]
pub struct Makings<'w, 's> {
    watch: Res<'w, WatchStatus>,
    appearances: Option<Res<'w, Appearances>>,
    library: Option<Res<'w, Library>>,
    server: Option<Res<'w, AssetServer>>,
    pictures: ResMut<'w, Pictures>,
    limbs: Option<ResMut<'w, Assets<art::Limb>>>,
    grounds: Option<ResMut<'w, Assets<art::Ground>>>,
    scenes: Option<ResMut<'w, Assets<art::Scene>>>,
    room: Option<Res<'w, Room>>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
}

impl Makings<'_, '_> {
    /// The game's look and its banners' art, where it has any.
    fn art(&self) -> Option<(&Table, &Appearances, &Appearance, &BannerArt)> {
        let table = self.watch.table.as_ref()?;
        let appearances = self.appearances.as_deref()?;
        let look = appearances.for_game(&table.info.id)?;
        Some((
            table,
            appearances,
            look,
            look.banner.as_ref()?.art.as_ref()?,
        ))
    }

    /// How large a banner in the look's art is drawn; 1 on a plain plate. In a headset the
    /// banner's panel is its room (`hung`).
    pub fn scale(&self, hung: bool) -> f32 {
        let Some((.., art)) = self.art() else {
            return 1.0;
        };
        if hung {
            return 1.0;
        }
        let window = self.windows.single();
        let (width, height) = window.map_or((1920.0, 1080.0), |w| (w.width(), w.height()));
        let sides = edges(self.room.as_deref().copied().unwrap_or_default());
        art::scale(height, widest(width, sides), art)
    }

    /// The scene a battle's card is drawn under, where the look has it so.
    pub fn fight_scene(&self) -> Option<&SceneLook> {
        let (_, _, look, art) = self.art()?;
        art.scenes.get(look.battle.as_ref()?.banner.as_ref()?)
    }

    /// Draws a battle's card in the look's art (`fight.rs`), `shown` large and come so far, in a
    /// window where a banner is `s` large: whether the look has one.
    pub fn fight(
        &mut self,
        root: &mut ChildSpawnerCommands,
        fonts: &UiFonts,
        fight: &fight::Fight,
        shown: &fight::Shown,
        s: f32,
    ) -> bool {
        let Some(scene) = self.fight_scene().cloned() else {
            return false;
        };
        self.with_kit(fonts, None, s, |kit| {
            fight::draw(root, kit, fight, &scene, shown.size.at, shown.reach());
        })
    }

    /// Draws a banner in the look's art, `s` large: whether the look has any.
    fn draw(
        &mut self,
        root: &mut ChildSpawnerCommands,
        fonts: &UiFonts,
        banner: &Banner,
        s: f32,
    ) -> bool {
        let Some(ended) = &banner.ended else {
            return self.with_kit(fonts, Some(banner), s, |kit| art::draw(root, kit, banner));
        };
        let Some(end) = (self.art()).and_then(|(_, _, look, _)| look.banner.as_ref()?.end.clone())
        else {
            return false;
        };
        let window = self.windows.single();
        let (width, height) = window.map_or((1920.0, 1080.0), |w| (w.width(), w.height()));
        let sides = edges(self.room.as_deref().copied().unwrap_or_default());
        let room = vec2(widest(width, sides), height - 2.0 * TOP);
        let s = ended.scale(s, end.scene.line, room);
        self.with_kit(fonts, Some(banner), s, |kit| {
            standings::draw(root, kit, ended, &end, banner.ok);
        })
    }

    /// Has `draw` draw something in the look's art, `s` large, with the icons and the emblem of
    /// `banner` if it is one: whether the look has any.
    fn with_kit(
        &mut self,
        fonts: &UiFonts,
        banner: Option<&Banner>,
        s: f32,
        draw: impl FnOnce(&mut art::Kit),
    ) -> bool {
        // The look is read while the pictures are written: borrowed apart.
        let Makings {
            watch,
            appearances,
            library,
            server,
            pictures,
            limbs,
            grounds,
            scenes,
            ..
        } = self;
        let (Some(table), Some(appearances)) = (&watch.table, appearances.as_deref()) else {
            return false;
        };
        let game = &table.info.id;
        let Some(look) = appearances.for_game(game) else {
            return false;
        };
        let Some(art) = look.banner.as_ref().and_then(|b| b.art.as_ref()) else {
            return false;
        };
        let position = &table.state.state;
        let codex = look
            .status
            .as_ref()
            .and_then(|status| status.card.codex.as_ref())
            .zip(library.as_deref())
            .and_then(|(file, library)| library.of(game, file));
        let seat_of = |seat: u32| table.info.seats.iter().find(|d| d.seat == seat);
        let whose = banner.and_then(|b| b.seat);
        let icons = banner.into_iter().flat_map(|b| &b.lines).map(|line| {
            let deed = line.deed.as_ref()?;
            let seat = line.by.or(whose);
            let folio = seat.and_then(|seat| Some(codex?.folio_of(position, seat)?.0));
            let color = match (deed.color.as_str(), seat.and_then(seat_of)) {
                ("", Some(seat)) => &seat.color,
                _ => &deed.color,
            };
            art::icon(look, deed, folio, |piece| {
                let file = appearances.piece_picture(game, piece, color);
                file.map(str::to_string)
            })
        });
        let status = look.status.as_ref();
        let nouns = Nouns::of(
            &table.info,
            position,
            codex.map(|c| &**c),
            &nouns::Pictures {
                emblem: &|seat| status?.emblems.get(&seat_of(seat)?.color).cloned(),
                entry: &|folio, id| status?.card.picture(Some(folio), id).cloned(),
                marks: &art.marks,
            },
        );
        let mut kit = art::Kit {
            look,
            art,
            fonts,
            server: server.as_deref(),
            pictures,
            limbs: limbs.as_deref_mut(),
            grounds: grounds.as_deref_mut(),
            scenes: scenes.as_deref_mut(),
            nouns: &nouns,
            paint: &|seat| {
                seat_of(seat)
                    .and_then(|def| appearances.seat_paints(game, def).first().copied())
                    .unwrap_or(Color::WHITE)
            },
            icons: icons.collect(),
            color: whose.and_then(seat_of).map(|def| def.color.clone()),
            s,
        };
        draw(&mut kit);
        true
    }
}

/// Loads the pictures most banners in a look's art have as its game opens, and has its shaders
/// made ready, so that the first one comes whole.
fn load_art(
    mut commands: Commands,
    mut makings: Makings,
    mut loaded: Local<Option<String>>,
    warm: Query<&Warm>,
) {
    let Some((table, _, look, art)) = makings.art() else {
        return;
    };
    if loaded.as_ref() == Some(&table.info.id) {
        return;
    }
    let status = look.status.as_ref();
    let emblems = table
        .info
        .seats
        .iter()
        .filter_map(|seat| status?.emblems.get(&seat.color));
    let medallion = status.into_iter().flat_map(|s| {
        [&s.medallion, &s.medallion_glow, &s.portrait_ring]
            .into_iter()
            .flatten()
    });
    let actions = look.action_panel.iter().flat_map(|panel| &panel.icons);
    let files: Vec<String> = emblems
        .chain(medallion)
        .chain(&art.border)
        .chain(&art.ok)
        .chain(art.phases.values())
        .chain(
            art.scenes
                .values()
                .flat_map(|s| std::iter::once(&s.picture).chain(&s.lights)),
        )
        .chain(art.marks.values())
        .chain(art.icons.values())
        .chain((look.banner.iter()).flat_map(|b| b.end.iter().flat_map(|e| e.files())))
        .chain(actions.filter_map(|icon| icon.picture.as_ref()))
        .cloned()
        .collect();
    let border = art.border.clone();
    *loaded = Some(table.info.id.clone());
    let Makings {
        server,
        pictures,
        limbs,
        grounds,
        scenes,
        ..
    } = &mut makings;
    for file in &files {
        pictures.get(server.as_deref(), file);
    }
    if let (Some(border), Some(limbs), Some(grounds), Some(scenes)) =
        (border, limbs, grounds, scenes)
        && !warm::has(&warm, Warm::Banners)
    {
        let border = pictures.get(server.as_deref(), &border);
        art::warm(&mut commands, border, limbs, grounds, scenes);
    }
}

/// Draws the banner showing, made again when a new one begins.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    fonts: Res<UiFonts>,
    (on, confirms, waits): (Res<BannersOn>, Res<ConfirmTurns>, Waits),
    mut shown: ResMut<Shown>,
    (mut showing, mut phase): (ResMut<BannerShowing>, ResMut<PhaseTold>),
    mut makings: Makings,
    root: Single<(Entity, &mut Node, Has<UiTargetCamera>), With<BannerRoot>>,
    card: Query<(&Node, &ComputedNode), BattleCard>,
) {
    if !on.0 && !confirms.0 {
        shown.fade.clear();
    }
    let (root, mut node, hung) = root.into_inner();
    // Under a battle's card while one shows, so that neither covers the other; in a headset
    // the banner has a panel of its own.
    if !hung {
        let top = card
            .iter()
            .find(|(n, _)| n.display != Display::None)
            .map_or(TOP, |(_, c)| {
                let height = c.size().y * c.inverse_scale_factor();
                TOP.max(crate::game_panel::MARGIN + height + UNDER_CARD)
            });
        if node.top != px(top) {
            node.top = px(top);
        }
    }
    // None is over a battle as it is fought, or a piece as it awakens: it waits where it is.
    let told = shown.fade.all_mut().any(|(b, _)| b.large);
    if showing.0 && shown.fade.now.is_some() && waits.now().only_fresh(told) {
        // What the move starts is known in a moment: until then what is in sight stays as it is.
        return;
    }
    let now = if waits.now().banner_waits(told) {
        None
    } else {
        shown.fade.step(time.delta_secs()).map(|(b, _)| b.clone())
    };
    let display = if now.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    showing.set_if_neq(BannerShowing(now.is_some()));
    phase.set_if_neq(PhaseTold(shown.fade.all_mut().any(|(b, _)| b.large)));
    let whose = now.as_ref().map(|b| b.seat);
    shown.motion.step(time.delta_secs(), whose);
    let Some(banner) = now else {
        return;
    };
    let drawing = Some((shown.fade.begun(), makings.scale(hung)));
    if shown.drawn == drawing {
        return;
    }
    shown.drawn = drawing;
    let s = drawing.map_or(1.0, |(_, s)| s);
    commands
        .entity(root)
        .despawn_related::<Children>()
        .with_children(|root| {
            if !makings.draw(root, &fonts, &banner, s) {
                plate(root, &fonts, &banner);
            }
        });
}

/// A banner's plate: a dark panel, its edge underneath in the seat's paint, and its lines.
fn plate(root: &mut ChildSpawnerCommands, f: &UiFonts, banner: &Banner) {
    let edge = banner
        .paints
        .first()
        .copied()
        .unwrap_or(colors::BORDER_HOVER);
    let (size, side) = if banner.large {
        (34.0, 44.0)
    } else {
        (26.0, 30.0)
    };
    let pad = UiRect::axes(px(side), px(if banner.large { 12.0 } else { 9.0 }));
    // What stands inside the plate wraps within the room less the plate's sides.
    let inside = Within {
        inset: 2.0 * side,
        most: f32::INFINITY,
    };
    root.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(1),
            padding: pad,
            border: UiRect::bottom(px(3)),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        Within {
            inset: 0.0,
            most: f32::INFINITY,
        },
        BackgroundColor(colors::PANEL),
        BorderColor::all(edge),
        Faded::default(),
        Pickable::IGNORE,
    ))
    .with_children(|plate| {
        let words = |plate: &mut ChildSpawnerCommands, text: &str, font: TextFont, color| {
            plate.spawn((
                Text::new(text),
                font,
                TextColor(color),
                TextLayout::justify(Justify::Center),
                inside,
                Faded::default(),
                Pickable::IGNORE,
            ));
        };
        if let Some(over) = &banner.over {
            words(plate, over, f.regular(15.0), colors::MUTED);
        }
        plate
            .spawn((
                Node {
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    ..default()
                },
                inside,
                Pickable::IGNORE,
            ))
            .with_children(|line| {
                for paint in &banner.paints {
                    line.spawn((seat_dot(*paint, 18.0), Faded::default(), Pickable::IGNORE));
                }
                words(line, &banner.words, f.semibold(size), colors::TEXT);
            });
        if let Some(under) = &banner.under {
            words(plate, under, f.regular(15.0), colors::MUTED);
        }
        if !banner.lines.is_empty() {
            plate
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(2),
                        margin: UiRect::top(px(5)),
                        max_width: px(LINES_WIDTH),
                        ..default()
                    },
                    Within {
                        most: LINES_WIDTH,
                        ..inside
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|told| {
                    for line in &banner.lines {
                        told.spawn((
                            Text::new(&line.words),
                            f.regular(17.0),
                            TextColor(colors::TEXT),
                            TextLayout::justify(Justify::Center),
                            Faded::default(),
                            Pickable::IGNORE,
                        ));
                    }
                });
        }
        if let Some(asked) = &banner.asked {
            plate.spawn((
                Text::new(asked_words(banner.asked_of.as_deref(), asked)),
                f.regular(17.0),
                TextColor(colors::TEXT),
                TextLayout::justify(Justify::Center),
                Node {
                    margin: UiRect::top(px(5)),
                    max_width: px(LINES_WIDTH),
                    ..default()
                },
                Within {
                    most: LINES_WIDTH,
                    ..inside
                },
                Faded::default(),
                Pickable::IGNORE,
            ));
        }
        if banner.ok {
            plate
                .spawn((
                    ok_button(),
                    Node {
                        margin: UiRect::top(px(8)),
                        padding: UiRect::axes(px(22), px(5)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(colors::BUTTON),
                    BorderColor::all(edge),
                    Faded::default(),
                ))
                .with_children(|button| {
                    button.spawn((
                        Text::new("OK"),
                        f.semibold(17.0),
                        TextColor(colors::TEXT),
                        Faded::default(),
                        Pickable::IGNORE,
                    ));
                });
        }
    });
}

/// How wide the game's words on a banner may be, in pixels, before they wrap.
const LINES_WIDTH: f32 = 620.0;
/// How far a banner keeps from a panel beside the game, and how narrow its room may be at the
/// least (a window too narrow for that has it run under them).
pub const ROOM_MARGIN: f32 = crate::game_panel::MARGIN;
pub const LEAST: f32 = 160.0;

/// How far in from the window's left and right edges a banner's room runs: clear of what the
/// panels beside the game cover (`camera::Room`: a status board's column on the right, the
/// game's panel on the left where it does not stand aside), by a margin. A side nothing covers
/// is the window's own edge, as it has always been.
pub fn edges(room: Room) -> (f32, f32) {
    let clear = |covered: f32| {
        if covered > 0.0 {
            covered + ROOM_MARGIN
        } else {
            0.0
        }
    };
    (clear(room.left), clear(room.right))
}

/// How wide a banner may be in a window `width` wide, in its room between those edges: its
/// words wrap there rather than running out of it.
pub fn widest(width: f32, (left, right): (f32, f32)) -> f32 {
    (width - left - right).max(LEAST)
}

/// A part of a banner whose words wrap within its room: no wider than the room less its own
/// `inset` (the plate's sides), nor than its `most`. In pixels, not a percentage of the plate,
/// whose width is not known yet while its height is found: its words would be reckoned on one
/// line there, and the plate stay one line tall as they wrap.
#[derive(Component, Debug, Clone, Copy)]
struct Within {
    inset: f32,
    most: f32,
}

/// Keeps the banner in its room: centred between the edges the panels beside the game leave
/// (`edges`), its parts no wider than the room (`widest`). In a headset the banner's panel is
/// its room, as it was.
fn keep_in_room(
    room: Option<Res<Room>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    root: Single<(&mut Node, Has<UiTargetCamera>), With<BannerRoot>>,
    mut parts: Query<(&Within, &mut Node), Without<BannerRoot>>,
) {
    let (mut node, hung) = root.into_inner();
    let (left, right, room_width) = if hung {
        (0.0, 0.0, f32::INFINITY)
    } else {
        let sides = edges(room.map_or_else(Room::default, |r| *r));
        let width = windows.single().map_or(1920.0, |w| w.width());
        (sides.0, sides.1, widest(width, sides))
    };
    if node.left != px(left) {
        node.left = px(left);
    }
    if node.right != px(right) {
        node.right = px(right);
    }
    for (within, mut part) in &mut parts {
        let most = within.most.min(room_width - within.inset);
        let max = if most.is_finite() {
            px(most.max(0.0))
        } else {
            Val::Auto
        };
        if part.max_width != max {
            part.max_width = max;
        }
    }
}

/// The banner's art as it is drawn: the materials of its border, its dark and its scene.
#[derive(SystemParam)]
struct Drawn<'w, 's> {
    borders: art::Drawn<'w, 's, art::Limb>,
    limbs: Option<ResMut<'w, Assets<art::Limb>>>,
    darks: art::Drawn<'w, 's, art::Ground>,
    grounds: Option<ResMut<'w, Assets<art::Ground>>>,
    views: art::Drawn<'w, 's, art::Scene>,
    scenes: Option<ResMut<'w, Assets<art::Scene>>>,
}

/// Fades what the banner showing is made of, and moves its art.
fn fade(mut shown: ResMut<Shown>, mut parts: Query<FadedParts>, mut drawn: Drawn) {
    let reach = shown.motion.reach();
    let Some((_, a)) = shown.fade.step(0.0) else {
        return;
    };
    let faded = |c: Color| c.with_alpha(c.alpha() * a);
    for (mut base, background, text, border, image, shadow) in &mut parts {
        let made = base.0.get_or_insert_with(|| Made {
            background: background.as_deref().map(|b| b.0),
            text: text.as_deref().map(|t| t.0),
            border: border.as_deref().copied(),
            image: image.as_deref().map(|i| i.color),
            shadow: shadow.as_deref().map(|s| s.color),
        });
        if let (Some(mut background), Some(c)) = (background, made.background) {
            background.0 = faded(c);
        }
        if let (Some(mut text), Some(c)) = (text, made.text) {
            text.0 = faded(c);
        }
        if let (Some(mut border), Some(c)) = (border, made.border) {
            *border = BorderColor {
                top: faded(c.top),
                right: faded(c.right),
                bottom: faded(c.bottom),
                left: faded(c.left),
            };
        }
        if let (Some(mut image), Some(c)) = (image, made.image)
            && image.color != faded(c)
        {
            image.color = faded(c);
        }
        if let (Some(mut shadow), Some(c)) = (shadow, made.shadow) {
            shadow.color = faded(c);
        }
    }
    art::paint(&drawn.borders, drawn.limbs.as_deref_mut(), |limb| {
        limb.limb.motion.x = reach;
        limb.limb.motion.y = a;
    });
    art::paint(&drawn.darks, drawn.grounds.as_deref_mut(), |ground| {
        ground.ground.shape.z = ease(reach);
        ground.ground.shape.w = a;
    });
    art::paint(&drawn.views, drawn.scenes.as_deref_mut(), |scene| {
        scene.scene.motion.x = ease(reach);
        scene.scene.motion.y = a;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moment::Moment;
    use crate::net::api::{Event, GameState, Played, SeatDef};
    use crate::net::tests::opened;

    fn phase(value: &str, round: i64, words: Option<&str>) -> Option<Phase> {
        Some(Phase {
            value: value.into(),
            round: Some(round),
            words: words.map(str::to_string),
        })
    }

    /// A selection of seat 2's move `impulse`, told in these lines.
    fn told(impulse: u64, words: &[&str]) -> Moved {
        Moved {
            seat: 2,
            impulse,
            lines: lines(words),
            turn: None,
        }
    }

    /// A selection of `seat`'s move `impulse`, with nothing told.
    fn by(seat: u32, impulse: u64) -> Moved {
        Moved {
            seat,
            impulse,
            ..default()
        }
    }

    fn lines(words: &[&str]) -> Vec<Line> {
        let line = |words: &&str| Line {
            words: words.to_string(),
            ..default()
        };
        words.iter().map(line).collect()
    }

    fn sight(told: Option<u64>, seat: u32, phase: Option<Phase>) -> Sight {
        Sight {
            watch: 1,
            told: told.map(Tick::from),
            glance: Glance {
                seat: Some(seat),
                phase,
                asked: None,
                turn: None,
            },
            turns: true,
            ..default()
        }
    }

    #[test]
    fn a_turn_passing_is_told_only_when_a_move_shows_it() {
        let mut w = Watcher::default();
        assert!(w.look(sight(None, 1, None)).is_empty(), "the table opened");
        assert!(
            w.look(sight(Some(3), 1, None)).is_empty(),
            "still the same seat"
        );
        assert_eq!(w.look(sight(Some(4), 2, None)), vec![Says::Turn(2)]);
        assert!(w.look(sight(Some(4), 2, None)).is_empty(), "told once");
        assert!(
            w.look(sight(None, 3, None)).is_empty(),
            "read again, not told by a move"
        );
        assert!(w.look(sight(Some(9), 3, None)).is_empty());
        // An earlier position looked at, then the game's own again: what changed meanwhile was
        // not seen happen.
        let quiet = Sight {
            quiet: true,
            ..sight(Some(9), 1, None)
        };
        assert!(w.look(quiet).is_empty());
        assert!(w.look(sight(Some(12), 4, None)).is_empty());
        assert_eq!(w.look(sight(Some(13), 1, None)), vec![Says::Turn(1)]);
        // Another watch is taken as it is.
        let other = Sight {
            watch: 2,
            ..sight(Some(14), 2, None)
        };
        assert!(w.look(other).is_empty());
    }

    #[test]
    fn every_turn_and_every_move_of_another_seat_is_told_as_it_shows() {
        let mut w = Watcher::default();
        w.look(sight(None, 1, None));
        let by = |told, seat, moved: u32, impulse, words: &[&str]| Sight {
            moved: Some(Moved {
                seat: moved,
                impulse,
                lines: lines(words),
                turn: None,
            }),
            ..sight(Some(told), seat, None)
        };
        let says_move = |seat, impulse, words: &[&str]| {
            Says::Move(Moved {
                seat,
                impulse,
                lines: lines(words),
                turn: None,
            })
        };
        // Each seat of a round in turn, however quickly they came: none waits for the last.
        assert_eq!(w.look(sight(Some(2), 2, None)), vec![Says::Turn(2)]);
        assert_eq!(
            w.look(by(3, 3, 2, 3, &["Two moves."])),
            vec![says_move(2, 3, &["Two moves."]), Says::Turn(3)],
            "the move, then the turn it passes the turn on to"
        );
        assert!(
            w.look(by(3, 3, 2, 3, &["Two moves."])).is_empty(),
            "told once"
        );
        // A seat that moves again, its turn not passing: a move of its own.
        assert_eq!(w.look(by(4, 3, 3, 4, &[])), vec![says_move(3, 4, &[])]);
        assert_eq!(
            w.look(by(5, 3, 3, 5, &["Three again."])),
            vec![says_move(3, 5, &["Three again."])]
        );
        // The player's own moves are not told (`moved` says none), only the turn.
        assert_eq!(w.look(sight(Some(6), 1, None)), vec![Says::Turn(1)]);
        // A table of no turn banners tells no moves either.
        let alone = Sight {
            turns: false,
            ..by(7, 2, 1, 7, &["One."])
        };
        assert!(w.look(alone).is_empty());
    }

    /// What another seat is asked is told with its turn, and again whenever the server asks it
    /// something else; the player's own never (the glance has none for it).
    #[test]
    fn what_another_seat_is_asked_is_told_as_it_changes() {
        let mut w = Watcher::default();
        let asked = |told, seat, words: Option<&str>| Sight {
            glance: Glance {
                seat: Some(seat),
                phase: None,
                asked: words.map(str::to_string),
                turn: None,
            },
            ..sight(Some(told), seat, None)
        };
        let says = |seat, words: &str| Says::Asked {
            seat,
            words: words.into(),
        };
        // Taken as it is at the opening: nothing told.
        assert!(w.look(asked(1, 2, Some("Choose an action."))).is_empty());
        assert!(
            w.look(asked(2, 2, Some("Choose an action."))).is_empty(),
            "the same seat asked the same"
        );
        // Another seat asked something in that seat's turn: the turn, then what it is asked.
        assert_eq!(
            w.look(asked(3, 3, Some("Choose a stone to give up."))),
            vec![Says::Turn(3), says(3, "Choose a stone to give up.")]
        );
        // Back to the seat whose turn it is, asked the same as before: still told, as it is
        // that seat's again.
        assert_eq!(
            w.look(asked(4, 2, Some("Choose an action."))),
            vec![Says::Turn(2), says(2, "Choose an action.")]
        );
        // The same seat asked something else.
        assert_eq!(
            w.look(asked(5, 2, Some("Choose an area to move to."))),
            vec![says(2, "Choose an area to move to.")]
        );
        // The player's turn: nothing asked of another, and nothing told but the turn.
        assert_eq!(w.look(asked(6, 1, None)), vec![Says::Turn(1)]);
        // A table of no turn banners tells none of it.
        let alone = Sight {
            turns: false,
            ..asked(7, 3, Some("Choose."))
        };
        assert!(w.look(alone).is_empty());
    }

    #[test]
    fn what_a_seat_is_asked_holds_its_banner_longer_and_a_move_answers_it() {
        let table = table();
        let mut b = banner(
            &Says::Asked {
                seat: 2,
                words: "Choose a stone to give up.".into(),
            },
            &table,
            None,
            None,
            LINES_MOST,
        );
        assert_eq!(b.words, "Seat 2");
        assert_eq!(b.asked.as_deref(), Some("Choose a stone to give up."));
        let plain = Banner {
            asked: None,
            ..b.clone()
        };
        assert!(hold(&b, 1.0) > hold(&plain, 1.0));
        assert!(hold(&b, 1.0) <= MOVE_HOLD_MOST);
        assert_eq!(asked_lines("Short."), 2);
        assert!(asked_lines(&"x".repeat(150)) > asked_lines("Short."));
        b.tell(&told(9, &["Seat 2 gives up a stone."]), LINES_MOST);
        assert_eq!(b.asked, None, "answered");
    }

    #[test]
    fn a_phase_is_told_before_the_turn_and_only_with_the_look_s_words() {
        let mut w = Watcher::default();
        w.look(sight(None, 1, phase("sow", 1, Some("Sowing"))));
        assert_eq!(
            w.look(sight(Some(2), 2, phase("reap", 1, Some("Reaping")))),
            vec![
                Says::Phase {
                    value: "reap".into(),
                    words: "Reaping".into(),
                    round: Some(1),
                    lines: vec![],
                },
                Says::Turn(2)
            ]
        );
        // The same phase of the next round is a change too.
        assert_eq!(
            w.look(sight(Some(3), 2, phase("reap", 2, Some("Reaping")))),
            vec![Says::Phase {
                value: "reap".into(),
                words: "Reaping".into(),
                round: Some(2),
                lines: vec![],
            }]
        );
        assert!(
            w.look(sight(Some(4), 2, phase("over", 2, None))).is_empty(),
            "a phase with no words has no banner"
        );
        // A table with no turn banners still tells its phases.
        let alone = |told, seat, phase| Sight {
            turns: false,
            ..sight(Some(told), seat, phase)
        };
        assert_eq!(
            w.look(alone(5, 1, phase("sow", 3, Some("Sowing")))),
            vec![Says::Phase {
                value: "sow".into(),
                words: "Sowing".into(),
                round: Some(3),
                lines: vec![],
            }]
        );
        assert!(
            w.look(alone(6, 2, phase("sow", 3, Some("Sowing"))))
                .is_empty()
        );
    }

    #[test]
    fn a_banner_fades_in_holds_and_fades_out() {
        assert_eq!(alpha(0.0, HOLD), Some(0.0));
        assert_eq!(alpha(FADE_IN / 2.0, HOLD), Some(0.5));
        assert_eq!(alpha(FADE_IN + HOLD / 2.0, HOLD), Some(1.0));
        let out = alpha(FADE_IN + HOLD + FADE_OUT / 4.0, HOLD).unwrap();
        assert!(out > 0.5 && out < 1.0, "{out}");
        assert_eq!(alpha(FADE_IN + HOLD + FADE_OUT, HOLD), None);
        for a in [0.0, 0.2, 0.5, 0.9, 1.0] {
            assert!((ease(uneased(a)) - a).abs() < 1e-4, "{a}");
        }
    }

    #[test]
    fn a_phase_the_log_opens_has_a_banner_of_its_own_with_the_lines_under_its_heading() {
        let look: BannerLook = toml::from_str(
            r#"
            phase = "step"
            [phases]
            sow = "Sowing"
            rest = "Rest"
            reap = "Reaping"
            [opens]
            rest = "Rest"
            reap = "The Reaping"
            "#,
        )
        .unwrap();
        let words = [
            "Red ends the turn.",
            "— Rest —",
            "Red rests 3.",
            "Blue rests 2.",
            "— The Reaping —",
            "Red reaps.",
            "— Turn 2 —",
            "Blue begins.",
        ];
        let mut own = lines(&words);
        let opened = super::opened(Some(&look), &mut own);
        assert_eq!(own, lines(&[words[0], words[6], words[7]]));
        let said: Vec<_> = opened.iter().map(|o| (&*o.value, o.lines.len())).collect();
        assert_eq!(said, [("rest", 2), ("reap", 1)]);
        assert_eq!(opened[0].words, "Rest");
        // Told after the move's own words, in the log's order: the one the view is in now is
        // told once, with its lines.
        let mut watcher = Watcher::default();
        let sow = || phase("sow", 1, Some("Sowing"));
        assert_eq!(watcher.look(sight(Some(1), 1, sow())), []);
        let brought = |moved| Sight {
            moved,
            opened: opened.clone(),
            ..sight(Some(2), 1, phase("reap", 1, Some("Reaping")))
        };
        let says = watcher.look(brought(Some(told(4, &words[..1]))));
        let told_of = |says: &[Says]| -> Vec<String> {
            says.iter()
                .map(|s| match s {
                    Says::Move(m) => format!("move {}", m.lines.len()),
                    Says::Phase { value, lines, .. } => format!("{value} {}", lines.len()),
                    other => format!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(told_of(&says), ["move 1", "rest 2", "reap 1"]);
        // The player's own move, which has no banner, brings them all the same; and seen once,
        // they are told once.
        let mut watcher = Watcher::default();
        watcher.look(sight(Some(1), 1, sow()));
        assert_eq!(told_of(&watcher.look(brought(None))), ["rest 2", "reap 1"]);
        assert!(watcher.look(brought(None)).is_empty());
        // A look with no headings leaves the words where they were.
        let mut own = lines(&words);
        assert!(super::opened(Some(&BannerLook::default()), &mut own).is_empty());
        assert_eq!(own.len(), words.len());
    }

    /// The look of a game whose seats choose an order before each round, and its position as it is
    /// then (`said` of the choice, by its number) or before it.
    fn rounds() -> BannerLook {
        toml::from_str(
            r#"
            phase = "step"
            round = "round"
            [phases]
            order = "Order"
            sow = "Sowing"
            [opens]
            order = "Order"
            sow = "Round *"
            "#,
        )
        .unwrap()
    }

    fn round_view(step: &str, round: i64, log: serde_json::Value) -> serde_json::Value {
        serde_json::json!({"log": log, "view": {"step": step, "round": round}})
    }

    /// The player's turn once they have chosen the order, which the server's preview tells of:
    /// `more` where they have still to play in the round.
    fn order_chosen(ext: serde_json::Value, more: bool) -> crate::play::Turn {
        use crate::net::api::{Gesture, LegalSelection, Position, Selections};
        let sel = |name: &str| LegalSelection {
            notation: name.into(),
            action: name.into(),
            gestures: vec![Gesture {
                kind: "action".into(),
                value: name.into(),
            }],
            ..default()
        };
        let answer = |made: &[&str], options: &[&str], state| Selections {
            seat: 1,
            ply: 4,
            made: made.iter().map(ToString::to_string).collect(),
            options: options.iter().map(|o| sel(o)).collect(),
            complete: options.is_empty(),
            may_end: false,
            state,
        };
        let mut turn = crate::play::Turn::new(1);
        turn.answered(answer(&[], &["left", "right"], None));
        turn.end_with(&sel("left").gestures[0]);
        let after = Position { ext, ..default() };
        let options: &[&str] = if more { &["dig", "sow"] } else { &[] };
        turn.answered(answer(&["left"], options, Some(after)));
        turn
    }

    #[test]
    fn a_round_begins_as_its_first_seat_has_chosen_the_order_not_once_its_move_is_sent() {
        let look = rounds();
        let mut table = table();
        table.state.state.ext = round_view(
            "order",
            2,
            serde_json::json!([{"ply": 6, "seat": 2, "lines": ["— Order —"]}]),
        );
        let after = || {
            round_view(
                "sow",
                2,
                serde_json::json!([
                    {"ply": 6, "seat": 2, "lines": ["— Order —"]},
                    {"ply": 7, "seat": 1, "lines": ["Red goes left.", "— Round 2 —", "Red begins."]},
                ]),
            )
        };
        let (opened, phase) = brings(&table, &order_chosen(after(), true), &look).unwrap();
        assert_eq!(opened.len(), 1, "what was told before is not told again");
        assert!(
            brings(&table, &order_chosen(after(), false), &look).is_none(),
            "what the end of a move brings waits for it to be sent"
        );
        let order = || phase_of(&table.state.state.ext["view"], &look);
        let mut w = Watcher::default();
        w.look(sight(Some(6), 1, order()));
        let says = w.foretell(1, opened.clone(), phase.clone());
        assert_eq!(
            says,
            [Says::Phase {
                value: "sow".into(),
                words: "Sowing".into(),
                round: Some(2),
                lines: opened[0].lines.clone(),
            }]
        );
        assert_eq!(opened[0].lines[0].words, "Red begins.");
        // Taken back and chosen again, or as the move is played: it has been said.
        assert_eq!(w.look(sight(Some(6), 1, order())), []);
        assert_eq!(w.foretell(1, opened.clone(), phase.clone()), []);
        let sent = Sight {
            opened,
            ..sight(Some(7), 1, phase)
        };
        assert_eq!(w.look(sent), []);
        // The next round is another.
        let next = w.look(sight(Some(9), 1, self::phase("order", 3, Some("Order"))));
        assert_eq!(next.len(), 1);
    }

    #[test]
    fn a_game_the_others_began_opens_with_its_first_round() {
        let look = rounds();
        let mut table = table();
        let begun = |round, last: u64| {
            serde_json::json!({
                "log": [
                    {"ply": 1, "seat": 2, "lines": ["— Order —", "Blue goes left.", "— Round 1 —"]},
                    {"ply": 2, "seat": last, "lines": ["It digs."]},
                ],
                "view": {"step": "sow", "round": round},
            })
        };
        table.state.state.ext = begun(1, 3);
        let opens = begins(&table, &look).unwrap();
        assert_eq!((&*opens.words, opens.lines.len()), ("Round 1", 0));
        let mut w = Watcher::default();
        let first = Sight {
            begins: Some(opens),
            ..sight(None, 1, phase("sow", 1, Some("Sowing")))
        };
        assert!(
            matches!(&w.look(first.clone())[..], [Says::Phase { words, .. }] if words == "Round 1")
        );
        assert_eq!(w.look(first), [], "once");
        // Not a game the player has played in, nor one further on.
        table.state.state.ext = begun(1, 1);
        assert_eq!(begins(&table, &look), None);
        table.state.state.ext = begun(2, 3);
        assert_eq!(begins(&table, &look), None);
    }

    #[test]
    fn a_heading_that_only_starts_as_the_look_says_is_what_its_banner_is_called() {
        let look: BannerLook = toml::from_str(
            r#"
            phase = "step"
            [phases]
            sow = "Sowing"
            rest = "Rest"
            [opens]
            rest = "Rest"
            joust = "Joust: *"
            "#,
        )
        .unwrap();
        let mut own = lines(&[
            "— Joust: the long meadow —",
            "Red unseats Blue.",
            "— Rest —",
            "Red rests 3.",
        ]);
        let opened = super::opened(Some(&look), &mut own);
        assert!(own.is_empty());
        let mut watcher = Watcher::default();
        let sow = || phase("sow", 4, Some("Sowing"));
        watcher.look(sight(Some(1), 1, sow()));
        let says = watcher.look(Sight {
            opened,
            ..sight(Some(2), 1, sow())
        });
        // It is no phase, so no round is said over it, as over one.
        let told: Vec<_> = says
            .iter()
            .map(|s| match s {
                Says::Phase {
                    value,
                    words,
                    round,
                    lines,
                } => (&**value, &**words, *round, lines.len()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            told,
            [
                ("joust", "Joust: the long meadow", None, 1),
                ("rest", "Rest", Some(4), 1)
            ]
        );
    }

    #[test]
    fn banners_show_in_turn_and_a_new_one_takes_over_from_where_the_last_had_come() {
        let mut fade = Fade::default();
        fade.show(vec![("phase", PHASE_HOLD), ("turn", HOLD)]);
        assert_eq!(fade.step(0.0), Some((&"phase", 0.0)));
        assert_eq!(
            fade.step(FADE_IN).map(|(b, a)| (*b, a)),
            Some(("phase", 1.0))
        );
        // Faded out, the next follows, never both at once.
        let (b, a) = fade.step(PHASE_HOLD + FADE_OUT).unwrap();
        assert_eq!((*b, a), ("turn", 0.0));
        assert_eq!(fade.begun(), 2);
        fade.step(FADE_IN / 2.0);
        // Half faded in, another replaces it, half shown from the start.
        fade.show(vec![("other", HOLD)]);
        let (b, a) = fade.step(0.0).unwrap();
        assert_eq!(*b, "other");
        assert!((a - 0.5).abs() < 1e-3, "{a}");
        assert!(fade.step(FADE_IN + HOLD + FADE_OUT).is_none());
    }

    #[test]
    fn a_turn_follows_what_shows_and_a_move_renews_its_turn_s_banner() {
        let mut fade = Fade::default();
        fade.show(vec![("move", 2.0)]);
        fade.step(FADE_IN + 0.5);
        fade.then(vec![("turn", HOLD)]);
        assert_eq!(fade.step(0.0).map(|(b, _)| *b), Some("move"), "it waits");
        // Read once the move is done and the turn has faded in and been seen.
        let dwell = |b: &&str, h: f32| if *b == "turn" { TURN_DWELL } else { h };
        let left = fade.left(dwell);
        assert!(
            (left - (1.5 + FADE_OUT + FADE_IN + TURN_DWELL)).abs() < 1e-4,
            "{left}"
        );
        // The turn's seat moves: its banner takes it, held anew.
        let (last, hold) = fade.last_mut().unwrap();
        assert_eq!(*last, "turn");
        *last = "turn, told";
        *hold = 3.0;
        fade.renew();
        let (b, _) = fade.step(1.5 + FADE_OUT).unwrap();
        assert_eq!(*b, "turn, told");
        // Showing, it is held anew from where it is, and drawn again.
        fade.step(FADE_IN + 2.9);
        let begun = fade.begun();
        if let Some((_, hold)) = fade.last_mut() {
            *hold = 3.0;
        }
        fade.renew();
        assert_eq!(fade.begun(), begun + 1);
        let (_, a) = fade.step(0.0).unwrap();
        assert!((a - 1.0).abs() < 1e-3, "{a}");
        assert!((fade.left(dwell) - 3.0).abs() < 1e-3);
        // Fading out, it comes back from as far as it had gone.
        fade.step(3.0 + FADE_OUT / 2.0);
        let (_, before) = fade.step(0.0).unwrap();
        fade.renew();
        let (_, after) = fade.step(0.0).unwrap();
        assert!((before - after).abs() < 1e-3, "{before} {after}");
        assert!(fade.step(FADE_IN + 3.0 + FADE_OUT).is_none());
        assert_eq!(fade.left(dwell), 0.0);
    }

    #[test]
    fn a_move_s_banner_holds_longer_for_more_words_within_bounds() {
        assert!(move_hold(0) < move_hold(1));
        assert!(move_hold(1) < move_hold(2));
        assert_eq!(move_hold(40), MOVE_HOLD_MOST);
        assert!(pace_scale(Pace::Fast) < pace_scale(Pace::Normal));
        assert_eq!(pace_scale(Pace::Off), 1.0);
        let mut b = Banner {
            words: "Seat 2".into(),
            seat: Some(2),
            ..default()
        };
        assert!(b.takes(&by(2, 7)), "its turn's banner");
        assert!(!b.takes(&by(3, 7)));
        b.tell(&told(7, &["0", "1", "2", "3", "4", "5"]), LINES_MOST);
        assert_eq!(b.lines.len(), LINES_MOST, "the latest kept");
        assert_eq!(b.lines.last().unwrap().words, "5");
        // What a selection was stays with the first of its lines still said.
        let mut long = told(7, &["6", "7", "8", "9", "10"]);
        long.lines[0].deed = Some(Deed::default());
        b.tell(&long, LINES_MOST);
        assert_eq!(b.lines[0].words, "7");
        assert_eq!(b.lines[0].deed, Some(Deed::default()));
        assert!(b.takes(&by(2, 7)), "its move's");
        assert!(
            !b.takes(&by(2, 8)),
            "another move of the same seat has its own"
        );
        assert_eq!(dwell(&b, 2.5, 1.0), 2.5, "a move is read whole");
        b.impulse = None;
        assert_eq!(dwell(&b, HOLD, 1.0), TURN_DWELL, "a turn is seen, not read");
    }

    /// A table of four seats, the first this client's, with the turn at seat 1.
    fn table() -> Table {
        let mut o = opened();
        o.info.seats = (1..=4)
            .map(|seat| SeatDef {
                seat,
                color: format!("c{seat}"),
                label: format!("Seat {seat}"),
                colors: vec![],
            })
            .collect();
        o.game.seats.truncate(1);
        Table::new(o)
    }

    fn moved(table: &mut Table, seq: u64, seat: u32) {
        moved_by(table, seq, seat, None, &[]);
    }

    /// A move event: the turn passes to `seat`, the selection played by `by`, which the game
    /// tells in `lines`.
    fn moved_by(table: &mut Table, seq: u64, seat: u32, by: Option<u32>, lines: &[&str]) {
        let mut state = GameState {
            impulse_seat: Some(seat),
            move_seq: table.state.move_seq + 1,
            ..table.state.clone()
        };
        state.state.ext = serde_json::json!({"log": [{"ply": seq, "seat": by, "lines": lines}]});
        table.apply(&Event::Move {
            seq,
            state,
            by,
            impulse: seq,
            made_for: false,
            played: Played::default(),
        });
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(UiFonts::for_test())
            .insert_resource(Appearances::default())
            .init_resource::<WatchStatus>()
            .add_plugins(BannersSystems { limited: false });
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table());
        app
    }

    fn words(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        let mut all: Vec<String> = texts.iter(app.world()).map(|t| t.0.clone()).collect();
        all.sort();
        all
    }

    #[test]
    fn the_players_own_move_has_a_banner_only_where_it_brings_a_heralded_badge() {
        let mut app = app();
        let game = app
            .world()
            .resource::<WatchStatus>()
            .table
            .as_ref()
            .unwrap()
            .info
            .id
            .clone();
        let look = Appearance::parse(&format!(
            "games = [\"{game}\"]\n[pieces.p]\nmodel = \"models/ring.glb\"\n\
             [badges.flood]\npiece = \"p\"\nheralded = true\n[badges.flag]\npiece = \"p\""
        ))
        .unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        app.insert_resource(Appearances(vec![look]));
        app.update();
        let mut play = |seq: u64, badges: serde_json::Value, line: &str| {
            let mut status = app.world_mut().resource_mut::<WatchStatus>();
            let table = status.table.as_mut().unwrap();
            moved_by(table, seq, 1, Some(1), &[line]);
            table.state.state.ext["view"] = serde_json::json!({"badges": badges});
            app.update();
            words(&mut app)
        };
        let flag = serde_json::json!({"a": ["flag"]});
        assert!(
            play(3, flag, "A flag goes up.").is_empty(),
            "their own move"
        );
        let flood = serde_json::json!({"a": ["flag", "flood"]});
        let said = play(4, flood.clone(), "A floods.");
        assert!(said.contains(&"A floods.".to_string()), "{said:?}");
        // It is there already: nothing of it is told again.
        let said = play(5, flood, "A boat goes by.");
        assert!(!said.contains(&"A boat goes by.".to_string()), "{said:?}");
    }

    #[test]
    fn a_seat_s_banner_shows_its_label_or_your_turn_and_clicks_pass_through() {
        let mut app = app();
        app.update();
        assert!(words(&mut app).is_empty(), "nothing at the opening");
        fn watch(app: &mut App) -> Mut<'_, WatchStatus> {
            app.world_mut().resource_mut::<WatchStatus>()
        }
        moved(watch(&mut app).table.as_mut().unwrap(), 3, 2);
        app.update();
        assert_eq!(words(&mut app), vec!["Seat 2".to_string()]);
        assert!(app.world().resource::<BannerShowing>().0);
        moved(watch(&mut app).table.as_mut().unwrap(), 4, 1);
        app.update();
        assert_eq!(
            words(&mut app),
            vec!["Seat 2".to_string()],
            "the turn follows the banner showing"
        );
        app.world_mut().resource_mut::<Shown>().fade.step(30.0);
        app.update();
        assert_eq!(
            words(&mut app),
            vec!["Seat 1".to_string(), "Your turn".to_string()]
        );
        let mut pickable = app.world_mut().query::<(&Node, Option<&Pickable>)>();
        assert!(
            pickable
                .iter(app.world())
                .all(|(_, p)| p.is_some_and(|p| !p.should_block_lower && !p.is_hoverable)),
            "only words: the wheel and clicks go through"
        );
        // Another seat's move: its banner says what it did, in the game's words.
        moved_by(
            watch(&mut app).table.as_mut().unwrap(),
            5,
            3,
            Some(2),
            &["Seat 2 moves a stone from a1 to a2."],
        );
        app.update();
        assert_eq!(
            words(&mut app),
            vec![
                "Seat 2".to_string(),
                "Seat 2 moves a stone from a1 to a2.".to_string()
            ]
        );
        // The player's turn comes behind a banner still showing, and is played before it is
        // over: they are not told of it afterwards.
        moved(watch(&mut app).table.as_mut().unwrap(), 6, 1);
        app.update();
        moved(watch(&mut app).table.as_mut().unwrap(), 7, 2);
        app.update();
        app.world_mut().resource_mut::<Shown>().fade.step(30.0);
        app.update();
        assert!(!words(&mut app).contains(&"Your turn".to_string()));
        // Turned off, it goes at once, and none shows.
        app.world_mut().resource_mut::<BannersOn>().0 = false;
        moved(watch(&mut app).table.as_mut().unwrap(), 8, 3);
        app.update();
        assert!(!app.world().resource::<BannerShowing>().0);
    }

    /// A game whose look has banners in its own art: the same words, the seat's label in
    /// capitals, the game's a node for each, what they name in the seats' paints, and the icon
    /// beside the selection it is of, the last of those told at once.
    #[test]
    fn a_look_s_art_says_the_same_in_its_own_lettering() {
        let mut app = app();
        let look = crate::appearance::Appearance::parse(
            r#"
            games = ["g"]
            [seats.c2]
            paint = [0.1, 0.2, 0.9]
            [banner]
            phase = "step"
            [banner.phases]
            sow = "Sowing"
            [banner.art]
            [banner.art.marks]
            stone = "stone.png"
            [banner.art.icons]
            march = "march.png"
            "#,
        )
        .unwrap();
        app.insert_resource(Appearances(vec![look]));
        app.update();
        let told = |table: &mut Table, seq: u64, log: serde_json::Value| {
            let mut state = GameState {
                impulse_seat: Some(2),
                move_seq: table.state.move_seq + 1,
                ..table.state.clone()
            };
            state.state.ext = serde_json::json!({ "log": log });
            table.apply(&Event::Move {
                seq,
                state,
                by: Some(2),
                impulse: 3,
                made_for: false,
                played: Played {
                    action: "march".into(),
                    ..Default::default()
                },
            });
        };
        let log = serde_json::json!([
            {"ply": 3, "seat": 2, "lines": ["Seat 2 waits."]},
            {"ply": 4, "seat": 2, "lines": ["Seat 2 moves a stone.", "It rests."]},
        ]);
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let table = watch.table.as_mut().unwrap();
        moved(table, 3, 1);
        told(table, 4, log);
        // Of two selections told at once, the icon is the last's, whose event was shown.
        let both = super::moved(table, Some(2.into()), false).unwrap();
        let deeds: Vec<bool> = both.lines.iter().map(|l| l.deed.is_some()).collect();
        assert_eq!(deeds, [false, true, false]);
        app.update();
        let said = words(&mut app);
        assert!(said.contains(&"SEAT 2".to_string()), "{said:?}");
        for word in ["moves", "stone", "rests."] {
            assert!(said.iter().any(|w| w == word), "{word}: {said:?}");
        }
        // One picture for what was done, one before the word that has one.
        let mut pictures = app.world_mut().query::<&ImageNode>();
        assert_eq!(pictures.iter(app.world()).count(), 2);
        // The seat's name in its own paint, made light.
        let paint = crate::panel_art::made_light_color(Color::srgb(0.1, 0.2, 0.9));
        let mut seat = app.world_mut().query::<(&Text, &Faded)>();
        let named = seat
            .iter(app.world())
            .find(|(t, _)| t.0 == "Seat")
            .and_then(|(_, f)| f.0.as_ref()?.text);
        assert_eq!(named, Some(paint));
        let mut pickable = app.world_mut().query::<(&Node, Option<&Pickable>)>();
        assert!(
            pickable
                .iter(app.world())
                .all(|(_, p)| p.is_some_and(|p| !p.should_block_lower && !p.is_hoverable)),
            "it only shows: the wheel and clicks go through"
        );
    }

    /// Another seat's turn: its banner says what the server asks it, quoted as its; and when
    /// it is asked something else on the same banner, that, drawn again.
    #[test]
    fn another_seat_s_banner_says_what_it_is_asked() {
        let mut app = app();
        app.update();
        fn table(app: &mut App) -> &mut Table {
            app.world_mut()
                .resource_mut::<WatchStatus>()
                .into_inner()
                .table
                .as_mut()
                .unwrap()
        }
        let asked = |table: &mut Table, seq, seat, words: &str| {
            moved(table, seq, seat);
            table.state.state.ext["view"] = serde_json::json!({ "impulse": words });
        };
        asked(table(&mut app), 3, 2, "Choose an action.");
        app.update();
        assert_eq!(
            words(&mut app),
            vec![
                "Seat 2".to_string(),
                "is asked: \u{201c}Choose an action.\u{201d}".to_string()
            ]
        );
        asked(table(&mut app), 4, 2, "Choose a stone to give up.");
        app.update();
        app.update();
        assert_eq!(
            words(&mut app),
            vec![
                "Seat 2".to_string(),
                "is asked: \u{201c}Choose a stone to give up.\u{201d}".to_string()
            ]
        );
        // The player's turn: "Your turn" follows, and says nothing of what is asked.
        asked(table(&mut app), 5, 1, "Choose an action.");
        app.update();
        app.world_mut().resource_mut::<Shown>().fade.step(30.0);
        app.update();
        assert_eq!(
            words(&mut app),
            vec!["Seat 1".to_string(), "Your turn".to_string()]
        );
    }

    /// A banner keeps to the room the panels beside the game leave it, centred there, its words
    /// wrapping within it; with nothing beside the game, the whole window, as it was.
    #[test]
    fn a_banner_keeps_to_the_room_left_of_the_column() {
        assert_eq!(edges(Room::default()), (0.0, 0.0), "no status board");
        assert_eq!(widest(1280.0, (0.0, 0.0)), 1280.0);
        // A status board's column at 720p, its left edge 965 pixels in.
        let room = Room {
            left: 0.0,
            right: 315.0,
        };
        let (left, right) = edges(room);
        assert_eq!((left, right), (0.0, 315.0 + ROOM_MARGIN));
        let width = 1280.0;
        let most = widest(width, (left, right));
        // The widest the game's words make a banner, centred in that room, ends clear of the
        // column; and so does any wider, its words wrapping.
        for words in [LINES_WIDTH, 2000.0] {
            let plate = (words + 2.0 * 30.0).min(most);
            let middle = left + (width - left - right) / 2.0;
            assert!(middle + plate / 2.0 <= width - room.right - ROOM_MARGIN + 1e-3);
            assert!(middle - plate / 2.0 >= -1e-3);
        }
        // The game's panel on the left, where it does not stand aside.
        let (left, _) = edges(Room {
            left: 336.0,
            right: 315.0,
        });
        assert_eq!(left, 336.0 + ROOM_MARGIN);
        assert_eq!(
            widest(300.0, (0.0, 400.0)),
            LEAST,
            "never narrower than the least"
        );
    }

    #[test]
    fn a_banner_s_words_wrap_within_its_room() {
        let mut app = app();
        app.insert_resource(Room {
            left: 0.0,
            right: 1400.0,
        });
        app.update();
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        moved_by(
            watch.table.as_mut().unwrap(),
            3,
            3,
            Some(2),
            &["Seat 2 moves a stone from a1 to a2, and then a long way round the board."],
        );
        app.update();
        app.update();
        let mut root = app.world_mut().query_filtered::<&Node, With<BannerRoot>>();
        let root = root.single(app.world()).unwrap();
        assert_eq!((root.left, root.right), (px(0), px(1400.0 + ROOM_MARGIN)));
        // A window 1920 wide, as a run without one reckons: 504 pixels of room.
        let room = 1920.0 - 1400.0 - ROOM_MARGIN;
        let mut parts = app.world_mut().query::<(&Within, &Node)>();
        let widths: Vec<(f32, Val)> = parts
            .iter(app.world())
            .map(|(w, n)| (w.most, n.max_width))
            .collect();
        assert!(
            widths.contains(&(f32::INFINITY, px(room))),
            "the plate: {widths:?}"
        );
        assert!(
            widths.contains(&(LINES_WIDTH, px(room - 60.0))),
            "the game's words, within the plate's sides: {widths:?}"
        );
    }

    /// A game whose look names the view's key for whose turn it is, at a table of four seats, the
    /// first this client's; watched since before the first turn seen.
    fn turns_app(confirm: bool) -> App {
        let mut app = app();
        let look = crate::appearance::Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            turn = "turn"
            [banner.phases]
            sow = "Sowing"
            "#,
        )
        .unwrap();
        app.insert_resource(Appearances(vec![look]))
            .insert_resource(ConfirmTurns(confirm))
            .init_resource::<Paced>();
        play(&mut app, 3, 1, (1, 1), 1, "");
        app
    }

    /// `by` plays the selection `seq`, told in `line`; then it is `turn` (its seat, its number)
    /// and `asked` is on impulse.
    fn play(app: &mut App, seq: u64, by: u32, turn: (u32, u64), asked: u32, line: &str) {
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let table = watch.table.as_mut().unwrap();
        let mut state = GameState {
            impulse_seat: Some(asked),
            move_seq: table.state.move_seq + 1,
            ..table.state.clone()
        };
        let lines: Vec<&str> = [line].into_iter().filter(|l| !l.is_empty()).collect();
        state.state.ext = serde_json::json!({
            "log": [{"ply": seq, "seat": by, "lines": lines}],
            "view": {"turn": {"seat": turn.0, "n": turn.1}, "impulse": "Choose a stone."},
        });
        table.apply(&Event::Move {
            seq,
            state,
            by: Some(by),
            impulse: seq,
            made_for: false,
            played: Played::default(),
        });
        app.update();
    }

    fn the_button(app: &mut App) -> Option<Entity> {
        let mut buttons = app.world_mut().query_filtered::<Entity, With<OkButton>>();
        buttons.iter(app.world()).next()
    }

    /// While others are asked something in a seat's turn, and answer, the banner stays that
    /// seat's, and says whose each is.
    #[test]
    fn a_turn_s_banner_stays_its_seat_s_while_others_react() {
        let mut app = turns_app(false);
        play(&mut app, 4, 1, (2, 2), 2, "");
        play(&mut app, 5, 2, (2, 2), 3, "Seat 2 marches.");
        let said = words(&mut app);
        assert!(said.contains(&"Seat 2".to_string()), "{said:?}");
        assert!(
            said.contains(&"Seat 3 is asked: \u{201c}Choose a stone.\u{201d}".to_string()),
            "{said:?}"
        );
        assert!(!said.contains(&"Seat 3".to_string()), "{said:?}");
        play(&mut app, 6, 3, (2, 2), 2, "Gives up a stone.");
        let said = words(&mut app);
        assert!(said.contains(&"Seat 2".to_string()), "{said:?}");
        assert!(
            said.contains(&"Seat 3: Gives up a stone.".to_string()),
            "{said:?}"
        );
        // One selection at a time.
        assert!(!said.contains(&"Seat 2 marches.".to_string()), "{said:?}");
        // The player asked in it: the banner is still that seat's, and never "Your turn".
        play(&mut app, 7, 2, (2, 2), 1, "Seat 2 goes on.");
        let said = words(&mut app);
        assert!(said.contains(&"Seat 2".to_string()), "{said:?}");
        assert!(!said.contains(&"Your turn".to_string()), "{said:?}");
        assert_eq!(the_button(&mut app), None, "turns are not confirmed");
    }

    /// The tables of `turns_app` with an emblem for each seat, by which its banners say whose they
    /// are, nothing shown yet.
    fn by_emblem_app(confirm: bool) -> App {
        let mut app = turns_app(confirm);
        let look = Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            turn = "turn"
            silent = ["yield"]
            [banner.phases]
            sow = "Sowing"
            [banner.art]
            [status]
            [status.emblems]
            c1 = "one.png"
            c2 = "two.png"
            c3 = "three.png"
            "#,
        )
        .unwrap();
        app.insert_resource(Appearances(vec![look]));
        app.world_mut().resource_mut::<Shown>().fade.clear();
        app.update();
        app
    }

    /// Other seats asked in a seat's turn, and declining, move nothing on its banner: it is the
    /// one first drawn until the table shows another turn, however long that takes, and then goes.
    #[test]
    fn a_turn_s_banner_stays_as_drawn_until_the_turn_is_over() {
        let mut app = by_emblem_app(false);
        let shows = |app: &App| app.world().resource::<BannerShowing>().0;
        let drawn = |app: &App| {
            let shown = app.world().resource::<Shown>();
            (shown.drawn, shown.motion)
        };
        let step = |app: &mut App, dt: f32| {
            app.world_mut().resource_mut::<Shown>().fade.step(dt);
            app.world_mut().insert_resource(Moment::default());
            app.update();
        };
        play(&mut app, 4, 1, (2, 2), 2, "");
        play(&mut app, 5, 2, (2, 2), 3, "Marches north.");
        assert!(shows(&app));
        step(&mut app, 60.0);
        assert!(shows(&app), "its turn goes on");
        let (first, _) = drawn(&app);
        // Each declines: a move of its own, fresh as it is shown.
        for (seq, by, next) in [(6, 3, 4), (7, 4, 2)] {
            let (_, motion) = drawn(&app);
            app.insert_resource(Moment {
                fresh: true,
                ..default()
            });
            play(&mut app, seq, by, (2, 2), next, "");
            assert!(shows(&app));
            assert_eq!(drawn(&app), (first, motion), "nothing moves on it");
            step(&mut app, 0.0);
            assert_eq!(drawn(&app).0, first, "nor is it drawn again");
            assert!(shows(&app));
        }
        step(&mut app, 60.0);
        assert!(shows(&app));
        // The seat's own end of its turn: the banner was read long ago, and fades out from now.
        play(&mut app, 8, 2, (3, 3), 3, "");
        assert!(shows(&app));
        assert_eq!(drawn(&app).0, first);
        step(&mut app, FADE_OUT / 2.0);
        assert!(shows(&app), "it fades");
        step(&mut app, FADE_OUT);
        assert!(!shows(&app));
        // One not read yet is read first.
        play(&mut app, 9, 3, (3, 3), 3, "Digs south.");
        play(&mut app, 10, 3, (2, 4), 2, "");
        step(&mut app, FADE_IN + MOVE_HOLD);
        assert!(shows(&app));
        step(&mut app, LINE_HOLD + FADE_OUT + 0.1);
        assert!(!shows(&app));
    }

    /// The player asked something in another seat's turn has its banner out of the way, once
    /// read.
    #[test]
    fn a_turn_s_banner_is_not_kept_over_what_the_player_is_asked() {
        let mut app = by_emblem_app(false);
        play(&mut app, 4, 1, (2, 2), 2, "");
        play(&mut app, 5, 2, (2, 2), 1, "Marches north.");
        assert!(app.world().resource::<BannerShowing>().0);
        app.world_mut().resource_mut::<Shown>().fade.step(60.0);
        app.update();
        assert!(!app.world().resource::<BannerShowing>().0);
    }

    /// A phase told in the middle of a turn comes once the turn's banner has been read.
    #[test]
    fn a_turn_s_banner_makes_way_for_one_behind_it() {
        let turn = Some(Turn {
            seat: 2,
            n: 2,
            said: true,
        });
        let banner = |large| Banner {
            large,
            turn: turn.filter(|_| !large),
            impulse: Some(5),
            ..default()
        };
        let how = Telling {
            scale: 1.0,
            turn,
            ..default()
        };
        let mut fade = Fade::default();
        fade.show(vec![(banner(false), f32::INFINITY)]);
        let_go(&mut fade, how);
        fade.step(60.0);
        assert!(fade.now.as_ref().is_some_and(|(_, _, h)| h.is_infinite()));
        fade.then(vec![(banner(true), PHASE_HOLD)]);
        let_go(&mut fade, how);
        assert!(fade.left(|_, held| held).is_finite());
        fade.step(FADE_OUT + 0.1);
        assert!(fade.now.as_ref().is_some_and(|(b, ..)| b.large));
    }

    /// In the player's own turn a seat asked something has a banner of its own.
    #[test]
    fn a_seat_asked_in_the_player_s_turn_has_its_own_banner() {
        let mut app = turns_app(false);
        play(&mut app, 4, 1, (1, 1), 3, "");
        let said = words(&mut app);
        assert!(said.contains(&"Seat 3".to_string()), "{said:?}");
        assert!(
            said.contains(&"is asked: \u{201c}Choose a stone.\u{201d}".to_string()),
            "{said:?}"
        );
    }

    /// Where turns are confirmed, another seat's banner has its button once the turn is over, not
    /// before, and holds the game until it is clicked; the next turn's banner is then shown.
    #[test]
    fn a_turn_over_waits_to_be_confirmed() {
        let mut app = turns_app(true);
        let gated = |app: &App| !app.world().resource::<Paced>().confirmed();
        play(&mut app, 4, 1, (2, 2), 2, "");
        play(&mut app, 5, 2, (2, 2), 3, "Seat 2 marches.");
        assert_eq!(the_button(&mut app), None, "its turn goes on");
        assert!(!gated(&app));
        // The same seat's turn again is another turn.
        play(&mut app, 6, 3, (2, 3), 2, "Seat 3 yields.");
        let button = the_button(&mut app).expect("the turn is over");
        assert!(gated(&app));
        // What was done last, and the button.
        assert_eq!(words(&mut app), ["OK", "Seat 2", "Seat 3 yields."]);
        app.world_mut().resource_mut::<Shown>().fade.step(500.0);
        app.update();
        assert!(gated(&app), "however long it takes");
        app.world_mut().trigger(Activate { entity: button });
        app.update();
        assert!(!gated(&app));
        app.world_mut()
            .resource_mut::<Shown>()
            .fade
            .step(FADE_OUT + 0.1);
        app.update();
        assert_eq!(the_button(&mut app), None);
        assert!(words(&mut app).contains(&"Seat 2".to_string()), "the next");

        // Over, with the player's turn next: that is said once the last is confirmed. A move the
        // player makes first says as much.
        play(&mut app, 7, 2, (1, 4), 1, "Seat 2 rests.");
        assert!(gated(&app));
        assert!(!words(&mut app).contains(&"Your turn".to_string()));
        play(&mut app, 8, 1, (3, 5), 3, "");
        assert!(!gated(&app));
        assert_eq!(the_button(&mut app), None);

        // Turned off, nothing waits.
        play(&mut app, 9, 3, (4, 6), 4, "Seat 3 marches.");
        assert!(gated(&app));
        app.insert_resource(ConfirmTurns(false));
        app.update();
        assert!(!gated(&app));
        assert_eq!(the_button(&mut app), None);
    }

    /// Where the look has an emblem for each seat and names what is nothing to tell, a banner is
    /// there only for something done, with no name over it: one selection at a time, the last left
    /// standing over the button.
    #[test]
    fn a_banner_whose_emblem_says_whose_it_is_has_no_name_and_no_banner_for_nothing() {
        let mut app = by_emblem_app(true);
        let gated = |app: &App| !app.world().resource::<Paced>().confirmed();
        // The art writes a line a word at a time.
        let says = |app: &mut App, word: &str| words(app).iter().any(|w| w == word);
        let shows = |app: &App| app.world().resource::<BannerShowing>().0;

        play(&mut app, 4, 1, (2, 2), 2, "");
        assert!(!shows(&app), "the turn passed: nothing done yet");
        play(&mut app, 5, 2, (2, 2), 2, "Marches north.");
        assert!(shows(&app));
        assert!(says(&mut app, "north."));
        for name in ["Seat 2", "SEAT 2", "is asked:"] {
            assert!(!says(&mut app, name), "{name}: {:?}", words(&mut app));
        }
        play(&mut app, 6, 2, (2, 2), 3, "Digs south.");
        assert!(says(&mut app, "south.") && !says(&mut app, "north."));
        assert!(!says(&mut app, "asked:"), "though somebody else is");
        // The end of the turn, which says nothing: the last thing done stands over the button.
        play(&mut app, 7, 2, (3, 3), 3, "");
        assert!(gated(&app) && says(&mut app, "south.") && says(&mut app, "OK"));
        let button = the_button(&mut app).unwrap();
        app.world_mut().trigger(Activate { entity: button });
        app.update();
        app.world_mut().resource_mut::<Shown>().fade.step(5.0);
        app.update();
        assert!(!shows(&app));

        // A turn passed: no banner, and nothing to confirm.
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        let table = watch.table.as_mut().unwrap();
        let mut state = GameState {
            impulse_seat: Some(4),
            move_seq: table.state.move_seq + 1,
            ..table.state.clone()
        };
        state.state.ext = serde_json::json!({
            "log": [{"ply": 8, "seat": 3, "lines": ["Yields, with nothing left."]}],
            "view": {"turn": {"seat": 1, "n": 4}},
        });
        state.impulse_seat = Some(1);
        table.apply(&Event::Move {
            seq: 8,
            state,
            by: Some(3),
            impulse: 8,
            made_for: false,
            played: Played {
                action: "yield".into(),
                ..default()
            },
        });
        app.update();
        assert!(!gated(&app) && !says(&mut app, "Yields,"));
        // And the player's own turn is said, with no name under it.
        assert_eq!(words(&mut app), ["YOUR TURN"]);
    }

    #[test]
    fn of_several_selections_told_at_once_the_last_that_says_anything_stays() {
        let of = |steps: &[(u64, &str)]| -> Vec<Line> {
            let line = |(step, words): &(u64, &str)| Line {
                words: words.to_string(),
                step: *step,
                ..default()
            };
            steps.iter().map(line).collect()
        };
        let mut lines = of(&[(3, "a"), (4, "b"), (4, "c")]);
        last_step(&mut lines, None);
        assert_eq!(lines, of(&[(4, "b"), (4, "c")]));
        let mut lines = of(&[(3, "a"), (4, "b")]);
        last_step(&mut lines, Some(4));
        assert_eq!(lines, of(&[(3, "a")]), "the last is nothing to tell");
        // A long line is read as more than one.
        let long = "word ".repeat(30);
        assert_eq!(reading(&of(&[(1, "a"), (1, &long)])), 1 + 3);
    }

    /// Asked something in another seat's turn, the player has its banner out of the way; what is
    /// played after they answer has one again, to confirm.
    #[test]
    fn a_turn_to_confirm_is_not_over_what_the_player_is_asked_in_it() {
        let mut app = turns_app(true);
        play(&mut app, 4, 1, (2, 2), 2, "");
        play(&mut app, 5, 2, (2, 2), 1, "Seat 2 marches.");
        assert!(words(&mut app).contains(&"Seat 2 marches.".to_string()));
        app.world_mut().resource_mut::<Shown>().fade.step(60.0);
        app.update();
        assert!(!app.world().resource::<BannerShowing>().0);
        assert!(app.world().resource::<Paced>().confirmed());
        play(&mut app, 6, 1, (2, 2), 2, "");
        play(&mut app, 7, 2, (1, 3), 1, "Seat 2 rests.");
        assert!(the_button(&mut app).is_some());
        assert!(words(&mut app).contains(&"Seat 2 rests.".to_string()));
    }

    /// The banners turned off in *Settings*, a turn to confirm has one all the same, and the
    /// phase and the player's own turn none.
    #[test]
    fn a_turn_to_confirm_has_a_banner_whatever_settings_says() {
        let mut app = turns_app(true);
        app.insert_resource(BannersOn(false));
        play(&mut app, 4, 1, (2, 2), 2, "");
        play(&mut app, 5, 2, (1, 3), 1, "Seat 2 marches.");
        let button = the_button(&mut app).expect("the turn is over");
        app.world_mut().trigger(Activate { entity: button });
        app.world_mut()
            .resource_mut::<Shown>()
            .fade
            .step(FADE_OUT + 0.1);
        app.update();
        assert!(!app.world().resource::<BannerShowing>().0);
    }

    /// A phase's banner waits for its button too, whatever *Settings* says; not where nothing is
    /// confirmed.
    #[test]
    fn a_phase_waits_to_be_confirmed() {
        for confirm in [true, false] {
            let mut app = turns_app(confirm);
            app.insert_resource(BannersOn(!confirm));
            play(&mut app, 4, 1, (1, 1), 1, "");
            // The player's own move brings the phase.
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let table = watch.table.as_mut().unwrap();
                let mut state = table.state.clone();
                state.move_seq += 1;
                state.state.ext["view"]["step"] = "sow".into();
                table.apply(&Event::Move {
                    seq: 5,
                    state,
                    by: Some(1),
                    impulse: 5,
                    made_for: false,
                    played: Played::default(),
                });
            }
            app.update();
            assert!(words(&mut app).contains(&"Sowing".to_string()));
            let gated = |app: &App| !app.world().resource::<Paced>().confirmed();
            assert_eq!(gated(&app), confirm);
            let button = the_button(&mut app);
            assert_eq!(button.is_some(), confirm);
            let Some(entity) = button else { continue };
            app.world_mut().resource_mut::<Shown>().fade.step(500.0);
            app.update();
            assert!(gated(&app), "however long it takes");
            app.world_mut().trigger(Activate { entity });
            app.update();
            assert!(!gated(&app));
        }
    }

    /// What a selection shown in stages tells under a heading of the log is added to that
    /// phase's banner as each is shown, which stays for it; where turns are confirmed, its button
    /// comes with the last of it.
    #[test]
    fn a_phase_shown_in_stages_is_one_banner_until_all_of_it_is_told() {
        for confirm in [true, false] {
            let mut app = app();
            let look = crate::appearance::Appearance::parse(
                r#"
                games = ["g"]
                [banner]
                phase = "step"
                [banner.phases]
                wolf = "The Wolf"
                [banner.opens]
                wolf = "Wolf"
                "#,
            )
            .unwrap();
            app.insert_resource(Appearances(vec![look]))
                .insert_resource(ConfirmTurns(confirm))
                .init_resource::<Paced>();
            play(&mut app, 4, 1, (1, 1), 1, "");
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let table = watch.table.as_mut().unwrap();
                let mut state = table.state.clone();
                state.move_seq += 1;
                state.state.ext = serde_json::json!({
                    "log": [{"ply": 5, "seat": 1, "lines": [
                        "\u{2014} Wolf \u{2014}", "The wolf rolls 4.", "It goes to the ford."]}],
                    "view": {"stages": [{"lines": 1}, {"lines": 2}, {"lines": 3}]},
                });
                table.apply(&Event::Move {
                    seq: 5,
                    state,
                    by: Some(1),
                    impulse: 5,
                    made_for: false,
                    played: Played::default(),
                });
            }
            app.update();
            let next = |app: &mut App| {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                watch.table.as_mut().unwrap().next_stage();
                app.update();
            };
            let told = |app: &mut App| {
                let said = words(app);
                let has = |w: &str| said.iter().any(|s| s == w);
                assert!(has("The Wolf"), "{said:?}");
                [has("The wolf rolls 4."), has("It goes to the ford.")]
            };
            assert_eq!(told(&mut app), [false, false]);
            assert_eq!(the_button(&mut app), None);
            // However long the dice take, it stays.
            app.world_mut().resource_mut::<Shown>().fade.step(500.0);
            next(&mut app);
            assert_eq!(told(&mut app), [true, false]);
            assert_eq!(the_button(&mut app), None, "more is to come");
            next(&mut app);
            assert_eq!(told(&mut app), [true, true]);
            assert_eq!(the_button(&mut app).is_some(), confirm);
            let gated = !app.world().resource::<Paced>().confirmed();
            assert_eq!(gated, confirm);
        }
    }

    /// A phase whose scene has a title is called that, with the round in it, its own words under it.
    #[test]
    fn a_phase_that_begins_a_round_is_called_by_it() {
        let look = crate::appearance::Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            [banner.phases]
            sow = "Sowing"
            [banner.art.scenes.sow]
            picture = "sow.png"
            size = [780, 200]
            line = 180
            title = "Year {}"
            "#,
        )
        .unwrap();
        let app = app();
        let table = app.world().resource::<WatchStatus>().table.as_ref();
        let looks = Appearances(vec![look]);
        let said = |round| {
            let says = Says::Phase {
                value: "sow".into(),
                words: "Sowing".into(),
                round,
                lines: Vec::new(),
            };
            let b = banner(&says, table.unwrap(), Some(&looks), None, LINES_MOST);
            (b.words, b.under, b.over, b.great)
        };
        let under = Some("Sowing".to_string());
        assert_eq!(said(Some(4)), ("Year 4".into(), under, None, true));
        // A round that is not said is not called by its number.
        assert_eq!(said(None), ("Sowing".into(), None, None, false));
    }

    /// How a game ended stands until it is clicked away, whatever the player confirms, and is
    /// said once; a game that goes on again has it no more.
    #[test]
    fn how_a_game_ended_stands_until_it_is_clicked_away() {
        let mut app = app();
        let look = crate::appearance::Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            [banner.phases]
            sow = "Sowing"
            [banner.art]
            [banner.end]
            qualify = "sheaves"
            rank = "grain"
            apart = "Without all the sheaves"
            scene = { picture = "end.png", size = [780, 200], line = 180 }
            values = [{ counter = "grain" }, { counter = "sheaves", of_most = true }]
            tokens = [{ picture = "coin.png", worth = "coins" }]
            "#,
        )
        .unwrap();
        app.insert_resource(Appearances(vec![look]));
        app.update();
        fn table(app: &mut App) -> &mut Table {
            let watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.into_inner().table.as_mut().unwrap()
        }
        let seat = |grain: u32, sheaves: u32, coins: &[i64]| {
            serde_json::json!({
                "counters": [
                    { "id": "grain", "label": "Grain", "value": grain },
                    { "id": "sheaves", "label": "Sheaves", "value": sheaves, "max": 6 },
                ],
                "coins": coins,
            })
        };
        let over = |table: &mut Table| {
            table.state.status = "finished".into();
            table.state.winner_seat = Some(2);
            table.state.state.ext["view"]["seats"] =
                serde_json::json!({ "1": seat(41, 5, &[]), "2": seat(30, 6, &[1, 4]) });
        };
        over(table(&mut app));
        app.update();
        app.world_mut().resource_mut::<Shown>().fade.step(500.0);
        app.update();
        let said = words(&mut app);
        assert!(said.contains(&"SEAT 2 WINS".to_string()), "{said:?}");
        assert!(said.contains(&"6/6".to_string()), "{said:?}");
        assert!(said.contains(&"WITHOUT ALL THE SHEAVES".to_string()));
        // The seat with more, but not all of what it takes, is under the one that won.
        let shown = app.world().resource::<Shown>();
        let ended = shown.fade.now.as_ref().unwrap().0.ended.as_ref().unwrap();
        let rows: Vec<_> = (ended.rows.iter())
            .map(|r| (r.place, r.seat, r.values[0].1.as_str()))
            .collect();
        assert_eq!(rows[..2], [(1, 2, "30"), (2, 1, "41")]);
        // The dearest token first.
        let coin = |n| standings::Token::Worth("coin.png".into(), n);
        assert_eq!(ended.rows[0].tokens, [coin(4), coin(1)]);
        let entity = the_button(&mut app).expect("a button");
        app.world_mut().trigger(Activate { entity });
        app.world_mut().resource_mut::<Shown>().fade.step(5.0);
        app.update();
        app.update();
        assert!(app.world().resource::<Shown>().fade.now.is_none());
        // Taken back, and over again.
        table(&mut app).state.status = "active".into();
        app.update();
        over(table(&mut app));
        app.update();
        assert!(app.world().resource::<Shown>().fade.now.is_some());
    }
}
