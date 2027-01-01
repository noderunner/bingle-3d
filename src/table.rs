//! The game on the table, as the server last reported it, and how each event changes it.
//!
//! The client keeps no rules: every `move` and `state` event carries the whole position, so an
//! event replaces what is known. What the client does track is `move_seq`, so that an event that
//! is older than what it has is ignored, and one that skips ahead (a move missed) makes it load
//! the game again rather than trust a picture with a hole in it.

use std::collections::BTreeMap;
use std::time::Instant;

use crate::clock::Timing;
use crate::moves::{self, MoveRecord, Since};
use crate::net::api::{
    BotInfo, Event, Game, GameInfo, GameSeat, GameState, PieceOnBoard, Played, Position,
};
use crate::net::session::{Factions, Opened};
use crate::stages::{Stage, Staged};

/// A piece of a line of words that names seats: words, or a seat whose dots stand before the
/// name that follows (Bingle's ADR 0154: wherever a seat is named, its paint is beside it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Words(String),
    Seat(u32),
}

impl Said {
    pub fn words(w: impl Into<String>) -> Said {
        Said::Words(w.into())
    }
}

/// A line's words alone, as they read.
#[cfg(test)]
pub fn words(said: &[Said]) -> String {
    said.iter()
        .filter_map(|s| match s {
            Said::Words(w) => Some(w.as_str()),
            Said::Seat(_) => None,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub room_code: String,
    pub info: GameInfo,
    pub game: Game,
    pub state: GameState,
    /// Where the last move was played, when it is known.
    pub last_move: Option<String>,
    /// What the last selection did, as its event said, and its `seq`; none when the table was
    /// read rather than told (opened, reloaded, or changed otherwise than by a move).
    pub played: Option<(u64, Played)>,
    /// The selections of the move shown last, as far as it has been told, in order: for a scene that is of
    /// several of them (`depths.rs`), of which the table may be told in one frame. Empty where `played` is none.
    pub move_told: Vec<Told>,
    /// The time each seat has, in a timed game: the server's latest, which a move held back to
    /// be shown (`pace.rs`) does not wait for.
    pub timing: Option<Timing>,
    /// The seat whose time runs, as the timing was read: the server's, not the board's.
    pub running: Option<u32>,
    /// The move event the timing was read from, so that one shown later does not set it back.
    pub timed_seq: u64,
    /// The bots an open seat can be given before the game starts.
    pub bots: Vec<BotInfo>,
    /// Who its seats can be, before the game starts.
    pub factions: Factions,
    /// The selections played, as the socket counts them (its first message, then each move's
    /// `seq`): what says an event is stale or that one was missed. Not the moves played
    /// (`state.move_seq`), of which each may be several selections. Until the socket says,
    /// taken to be the same.
    pub seq: Option<u64>,
    /// The moves played so far, one for each impulse, as far as the position shown: read from
    /// the server (`GET …/moves`) and then added to as each move is shown (`moves.rs`). None
    /// until read, or where it could not be (a table of fewer than three seats never reads it).
    pub moves: Option<Vec<MoveRecord>>,
    /// The moves were asked for, so they are not asked for again until they are known to be
    /// out of date.
    pub moves_asked: bool,
    /// An earlier position is shown (*Show again*, or a move of the history), and the game's own
    /// is kept here.
    pub again: Option<Again>,
    /// What the last selection brought about is shown a stage at a time (`stages.rs`), and the
    /// position it led to is kept here.
    pub(crate) staged: Option<Staged>,
    /// Which of its stages was shown last: as many as it has once the position itself is.
    pub(crate) stage: usize,
}

/// What stands at each position.
pub type Cells = BTreeMap<String, Vec<PieceOnBoard>>;

/// A selection of the move shown last: its event's `seq`, what it did, and what stood where before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub seq: u64,
    pub played: Played,
    pub before: Cells,
}

/// What the table was last told by: the selection, by its event's `seq`, and which of its stages
/// it shows. Another is news to whoever tells of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick {
    pub seq: u64,
    pub stage: usize,
}

impl From<u64> for Tick {
    fn from(seq: u64) -> Tick {
        Tick { seq, stage: 0 }
    }
}

/// The `seq` of what a move shown again alone did.
const REPLAYED: u64 = u64::MAX;

/// *Show again* (Bingle's `docs/ui.md`): the table draws the position at the end of the player's
/// last turn, then the one after each move the others played since, and nothing of the game
/// changes: the game's own position waits here, and is put back when it ends.
///
/// The same holds for a move looked at in the history (`look`), but that the game goes on under
/// it: events change the position that waits here, and the old one stays on the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Again {
    live: Box<GameState>,
    last_move: Option<String>,
    played: Option<(u64, Played)>,
    /// How many of the moves since have been shown; none until the first frame is.
    pub shown: Option<usize>,
    /// The history's: the position after the move looked at is shown, rather than a frame of
    /// *Show again*.
    pub look: bool,
    /// One move alone is shown again (`Table::begin_replay`), by its number: the position before
    /// it, then the one after it, told as it was when it was played.
    pub replay: Option<u64>,
}

/// The history's position as taken off the table: the move it is after, if it was shown.
struct Look {
    shown: Option<(u64, GameState)>,
}

/// The last move as its marks show it: the seat that played it, and each square it touched with
/// whether a piece started there (the darker shade) or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastMarks {
    pub seat: u32,
    pub squares: Vec<(String, bool)>,
}

/// What an event did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The table now stands as the event said.
    Changed,
    /// Nothing new: the event is about what the table already shows, or of a kind it ignores.
    Unchanged,
    /// The event shows that a move was missed: load the game's state again.
    Reload,
}

impl Table {
    pub fn new(opened: Opened) -> Self {
        let timing = Timing::new(
            opened.game.clock.clone(),
            &opened.game.impulse_deadline,
            &opened.game.server_time,
        );
        let running = (opened.state.status == "active")
            .then_some(opened.state.impulse_seat)
            .flatten();
        Table {
            timing,
            running,
            timed_seq: 0,
            room_code: opened.room_code,
            info: opened.info,
            game: opened.game,
            state: opened.state,
            last_move: None,
            played: None,
            move_told: Vec::new(),
            bots: opened.bots,
            factions: opened.factions,
            seq: None,
            moves: None,
            moves_asked: false,
            again: None,
            staged: None,
            stage: 0,
        }
    }

    /// Whether it is a test room's (`test_room.rs`), and no game's.
    pub fn test_room(&self) -> bool {
        crate::net::session::is_test_room(&self.room_code)
    }

    /// How many selections the table has been told of, or took to have been played.
    pub fn counted(&self) -> u64 {
        self.seq.unwrap_or(0).max(self.state.move_seq)
    }

    /// A position laid by hand (`test_room.rs`) is shown as it is, as one read is, in place of
    /// whatever is shown or being shown. It counts as a move: what the last one began is over.
    pub fn lay(&mut self, position: Position) {
        self.end_again();
        self.end_stages();
        let n = self.counted() + 1;
        self.seq = Some(n);
        self.state = GameState {
            move_seq: n,
            ply: n,
            ..crate::test_room::at_rest(position)
        };
        self.last_move = None;
        self.played = None;
        self.move_told.clear();
    }

    /// What the table was last told by, if it was told rather than read.
    pub fn tick(&self) -> Option<Tick> {
        let (seq, _) = self.played.as_ref()?;
        Some(Tick {
            seq: *seq,
            stage: self.stage,
        })
    }

    /// What stands where after the `nth` selection told: of a move shown again, after all of it.
    pub fn after_told(&self, nth: usize) -> &Cells {
        let next = self.move_told.get(nth + 1).filter(|t| t.seq != REPLAYED);
        next.map_or(&self.state.state.cells, |t| &t.before)
    }

    /// The stages of the last selection, while they are shown.
    pub fn staged(&self) -> Option<&Staged> {
        self.staged.as_ref()
    }

    /// The stage shown.
    pub fn stage(&self) -> Option<&Stage> {
        self.staged.as_ref().map(Staged::stage)
    }

    /// The next stage is shown, or after the last the position itself.
    pub fn next_stage(&mut self) {
        let Some(staged) = &mut self.staged else {
            return;
        };
        staged.at += 1;
        if staged.at >= staged.stages.len() {
            self.end_stages();
            return;
        }
        let did = staged.stage().played();
        self.state = staged.stage().state(&staged.end);
        self.stage = staged.at;
        self.did(did);
    }

    /// The position the last selection led to is shown, whatever stages of it were still to be.
    pub fn end_stages(&mut self) {
        if let Some(staged) = self.staged.take() {
            self.stage = staged.stages.len();
            self.state = *staged.end;
            self.did(Played::default());
        }
    }

    /// What the stage shown did, in the move the selection is part of, by nobody.
    fn did(&mut self, did: Played) {
        if let Some((_, played)) = &mut self.played {
            *played = Played {
                impulse: played.impulse,
                ..did
            };
        }
    }

    /// What an event does. A move looked at in the history stays on the table, and the game
    /// under it changes, unless the event took back the moves up to it.
    pub fn apply(&mut self, event: &Event) -> Step {
        let before = self.live().move_seq;
        let undo =
            matches!(event, Event::State { reason, .. } if reason.to_lowercase().contains("undo"));
        let look = self.lift_look();
        let step = self.apply_live(event);
        if look.is_some() {
            // Nobody sees it.
            self.end_stages();
        }
        if !undo && self.state.move_seq >= before {
            self.put_look_back(look);
        }
        step
    }

    fn apply_live(&mut self, event: &Event) -> Step {
        // The game moved on, or was changed: what is shown is the game's again.
        if !matches!(
            event,
            Event::Joined { .. } | Event::Chat(_) | Event::Other(_)
        ) {
            self.end_again();
        }
        let have = self.seq.unwrap_or(self.state.move_seq);
        match event {
            // The socket's own count of selections. More than the state read was taken to
            // have: one may have been missed (or a move was of several), so read it again.
            Event::Joined { move_seq } => {
                self.seq = Some(*move_seq);
                if *move_seq > have {
                    Step::Reload
                } else {
                    Step::Unchanged
                }
            }
            Event::Move { seq, .. } if *seq <= have => Step::Unchanged,
            Event::Move { seq, .. } if *seq > have + 1 => {
                // What is read again has this one in it.
                self.seq = Some(*seq);
                Step::Reload
            }
            Event::Move {
                seq,
                state,
                played,
                by,
                made_for,
                impulse,
            } => {
                self.seq = Some(*seq);
                // Read before the event came, the state may be ahead of it already.
                if state.move_seq < self.state.move_seq {
                    return Step::Unchanged;
                }
                self.end_stages();
                self.note_move(*by, *made_for, *impulse, played);
                self.arrived(*seq, state);
                self.last_move = arrived(&self.state, state);
                let did = Played {
                    seat: *by,
                    impulse: *impulse,
                    made_for: *made_for,
                    ..played.clone()
                };
                if self
                    .move_told
                    .last()
                    .is_some_and(|t| t.played.impulse != *impulse)
                {
                    self.move_told.clear();
                }
                self.move_told.push(Told {
                    seq: *seq,
                    played: did.clone(),
                    before: self.state.state.cells.clone(),
                });
                self.played = Some((*seq, did));
                self.stage = 0;
                self.staged = Staged::of(state);
                self.state = match &self.staged {
                    Some(staged) => staged.stage().state(state),
                    None => state.clone(),
                };
                Step::Changed
            }
            Event::State {
                reason,
                state,
                seats,
                lobby,
                host_seat,
            } => {
                // An undo takes moves away, whatever their number: the list is read again.
                self.end_stages();
                let undone =
                    state.move_seq < self.state.move_seq || reason.to_lowercase().contains("undo");
                self.timed(state);
                self.state = state.clone();
                // A seat taken, changed or given up. The event does not say which seat is this
                // client's, so it is found by its player's name, which only one person at the
                // table goes by: after a move to another seat it is there, and after leaving, or
                // being cleared by the host, nowhere.
                if !seats.is_empty() {
                    let mine: Vec<String> = self
                        .game
                        .seats
                        .iter()
                        .filter(|s| s.yours)
                        .map(|s| s.name.clone())
                        .collect();
                    self.game.seats = seats
                        .iter()
                        .map(|s| GameSeat {
                            yours: s.bot.is_empty()
                                && mine.iter().any(|m| s.name.eq_ignore_ascii_case(m)),
                            ..s.clone()
                        })
                        .collect();
                }
                self.game.status = state.status.clone();
                self.game.lobby = *lobby;
                self.game.host_seat = *host_seat;
                if undone
                    || self
                        .moves
                        .as_ref()
                        .is_some_and(|m| m.len() as u64 > state.move_seq + 1)
                {
                    self.forget_moves();
                }
                // An undo or a new seat: the last move is no longer certain.
                self.last_move = None;
                self.played = None;
                self.move_told.clear();
                Step::Changed
            }
            Event::Chat(_) | Event::Other(_) => Step::Unchanged,
        }
    }

    /// The time an event reports, if it reports any; the time known before stands otherwise.
    fn timed(&mut self, state: &GameState) {
        self.running = (state.status == "active")
            .then_some(state.impulse_seat)
            .flatten();
        if let Some(timing) = Timing::new(
            state.clock.clone(),
            &state.impulse_deadline,
            &state.server_time,
        ) {
            self.timing = Some(timing);
        }
    }

    /// The time of the `seq`th selection, as it arrives, whether it is shown now or later: the
    /// clocks follow the server. An earlier one, shown after, leaves it as it is.
    pub fn arrived(&mut self, seq: u64, state: &GameState) {
        if seq > self.timed_seq {
            self.timed_seq = seq;
            self.timed(state);
        }
    }

    /// The time `seat` has left at `now`, in a timed game, if that seat's time is counted.
    pub fn time_left(&self, seat: u32, now: Instant) -> Option<f64> {
        self.timing.as_ref()?.left(seat, self.running, now)
    }

    /// Whether the game's clock does not wait for the board: a game clock, a time per move, or
    /// a deadline on the turn (real time).
    pub fn timed_game(&self) -> bool {
        self.state.clock.is_some()
            || self.game.move_time_seconds.is_some_and(|s| s > 0)
            || !self.state.impulse_deadline.is_empty()
    }

    /// The state read again after [`Step::Reload`].
    pub fn reloaded(&mut self, state: GameState) -> bool {
        let look = self.lift_look();
        let changed = self.reloaded_live(state);
        self.put_look_back(look);
        changed
    }

    fn reloaded_live(&mut self, state: GameState) -> bool {
        self.end_again();
        self.end_stages();
        if state.move_seq < self.state.move_seq || state == self.state {
            return false;
        }
        // What was missed is missing from the moves too.
        self.forget_moves();
        self.timed(&state);
        self.state = state;
        self.last_move = None;
        self.played = None;
        self.move_told.clear();
        true
    }

    /// The moves to be read again.
    fn forget_moves(&mut self) {
        self.moves = None;
        self.moves_asked = false;
    }

    /// Whether the moves are to be asked for: a table of three or more seats marks its last move
    /// in its seat's paint and shows the moves since the player's last again (a table of fewer
    /// does neither), and has not got them.
    pub fn wants_moves(&self) -> bool {
        self.moves.is_none() && !self.moves_asked && self.info.seats.len() >= 3
    }

    /// The moves as the server listed them: those up to the position shown are kept, since the
    /// rest are still to be shown (`pace.rs`) and arrive as events. A list shorter than the
    /// position says moves it does not have: it is not used (the board's own ring marks the
    /// last move then).
    pub fn set_moves(&mut self, mut list: Vec<MoveRecord>) {
        let shown = self.live().move_seq as usize;
        list.truncate(shown);
        self.moves = (list.len() == shown).then_some(list);
    }

    /// A selection of the move `impulse` is shown: it joins the moves held. A gap says the list
    /// is out of date.
    fn note_move(&mut self, by: Option<u32>, made_for: bool, impulse: u64, played: &Played) {
        let Some(list) = self.moves.as_mut() else {
            return;
        };
        let record = MoveRecord {
            ply: impulse,
            seat: by,
            auto: made_for,
            auto_play: false,
            reaction: played.reaction,
            parts: vec![moves::Part {
                from: played.from.clone(),
                to: played.to.clone(),
                path: played.path.clone(),
                aim: played.aim.clone(),
                notation: played.notation.clone(),
                action: played.action.clone(),
                piece: played.piece.clone(),
                color: played.color.clone(),
            }],
        };
        if !moves::push_selection(list, record) {
            self.forget_moves();
        }
    }

    /// The seats this client holds, when it holds exactly one: the viewer whose turns the
    /// moves since are counted from. A game against oneself has none.
    fn viewer(&self) -> Option<u32> {
        let mut mine = self.game.seats.iter().filter(|s| s.yours);
        let first = mine.next()?.seat;
        mine.next().is_none().then_some(first)
    }

    /// The moves the other seats played since this client's own last full turn, in the order
    /// played (`moves::since`), for a table of three or more seats, where the moves are known.
    /// Empty for a spectator, a table of one or two seats, a game against oneself, or moves not
    /// read.
    pub fn since(&self) -> Since {
        match (&self.moves, self.viewer()) {
            (Some(list), Some(me)) if self.info.seats.len() >= 3 => moves::since(list, &[me]),
            _ => Since::default(),
        }
    }

    /// Whether the last move is marked in its seat's paint (`last_marks`): at a table of three
    /// or more seats whose moves are known.
    pub fn paints_last_move(&self) -> bool {
        self.info.seats.len() >= 3 && self.moves.is_some()
    }

    /// Whether the board's own ring marks the last move: wherever it is not painted.
    pub fn marks_last_move(&self) -> bool {
        !self.paints_last_move()
    }

    /// The last move to mark in its seat's paint (Bingle's `docs/ui.md`): the last played on
    /// the board up to the position shown (a pass, a card or an answer to a reaction leaves
    /// the one before it marked), each square it touched with whether a piece started there.
    /// While *Show again* runs, the move its frame shows, and none at its start; while the
    /// history looks back, the last before the move looked at. None where it is not painted.
    pub fn last_marks(&self) -> Option<LastMarks> {
        if !self.paints_last_move() {
            return None;
        }
        let list = self.moves.as_ref()?;
        let (floor, up_to) = match self
            .again
            .as_ref()
            .and_then(|a| a.shown.map(|k| (a.look, a.replay, k)))
        {
            Some((true, _, ply)) => (0, ply),
            Some((false, Some(ply), k)) => (0, (ply as usize).saturating_sub(1) + k),
            Some((false, None, 0)) => return None,
            Some((false, None, k)) => {
                let since = self.since();
                (since.from, since.list.get(k - 1)?.index + 1)
            }
            None => (0, list.len()),
        };
        let m = list
            .get(floor..up_to.min(list.len()))?
            .iter()
            .rev()
            .find(|m| !m.squares().is_empty())?;
        let origins = m.origins();
        Some(LastMarks {
            seat: m.seat?,
            squares: m
                .squares()
                .into_iter()
                .map(|square| {
                    let started = origins.contains(&square);
                    (square, started)
                })
                .collect(),
        })
    }

    /// *Show again* begins: the game's own position is set aside, and the frames come one by
    /// one (`show_frame`). The frames to read, none when there is nothing to show again or it
    /// is on already.
    pub fn begin_again(&mut self) -> Vec<u64> {
        let since = self.since();
        if self.again.is_some() || since.list.is_empty() {
            return Vec::new();
        }
        self.end_stages();
        self.again = Some(Again {
            live: Box::new(self.state.clone()),
            last_move: self.last_move.clone(),
            played: self.played.clone(),
            shown: None,
            look: false,
            replay: None,
        });
        since.frames()
    }

    /// The move `ply` alone is to be shown again, as it was played: the frames to read, the
    /// position before it and the one after. None where something is shown again already, or
    /// the list has no such move.
    pub fn begin_replay(&mut self, ply: u64) -> Vec<u64> {
        let known = self
            .moves
            .as_ref()
            .is_some_and(|l| l.iter().any(|m| m.ply == ply));
        if self.again.is_some() || !known || ply == 0 || ply > self.state.move_seq {
            return Vec::new();
        }
        self.end_stages();
        self.again = Some(Again {
            live: Box::new(self.state.clone()),
            last_move: self.last_move.clone(),
            played: self.played.clone(),
            shown: None,
            look: false,
            replay: Some(ply),
        });
        vec![ply - 1, ply]
    }

    /// Which frame of a move shown again alone is shown: 0 the position before it, 1 the one
    /// after.
    pub fn replaying(&self) -> Option<usize> {
        self.again
            .as_ref()
            .filter(|a| a.replay.is_some())
            .and_then(|a| a.shown)
    }

    /// What the move `ply` did last that called a piece up, as an event would tell it; its last
    /// selection where none names a piece.
    fn played_of(&self, ply: u64) -> Option<Played> {
        let m = self.moves.as_ref()?.iter().find(|m| m.ply == ply)?;
        let part = m
            .parts
            .iter()
            .rev()
            .find(|p| !p.piece.is_empty() && !p.to.is_empty())
            .or(m.parts.last())?;
        Some(Played {
            action: part.action.clone(),
            piece: part.piece.clone(),
            color: part.color.clone(),
            from: part.from.clone(),
            to: part.to.clone(),
            path: part.path.clone(),
            aim: part.aim.clone(),
            reaction: m.reaction,
            notation: part.notation.clone(),
            seat: m.seat,
            impulse: m.ply,
            ..Default::default()
        })
    }

    /// The selections of the move `ply`, which was played where this stood. What each of them led to is not
    /// known: all but the last are taken to have changed nothing.
    fn told_of(&self, ply: u64, before: &Cells) -> Vec<Told> {
        let list = self.moves.iter().flatten();
        let parts = list.filter(|m| m.ply == ply).flat_map(|m| &m.parts);
        let told = parts.map(|part| Told {
            seq: REPLAYED,
            played: Played {
                action: part.action.clone(),
                piece: part.piece.clone(),
                color: part.color.clone(),
                from: part.from.clone(),
                to: part.to.clone(),
                impulse: ply,
                ..Default::default()
            },
            before: before.clone(),
        });
        told.collect()
    }

    /// Frame `k` is shown: the position read for it (with the game's own end, if it ended), and
    /// the marks of the first `k` moves since.
    pub fn show_frame(&mut self, k: usize, mut frame: GameState) {
        let Some(again) = self.again.as_mut().filter(|a| !a.look) else {
            return;
        };
        again.shown = Some(k);
        // The game's own timing and end; only the position, the seat to move and the count
        // of moves are earlier.
        frame.status = again.live.status.clone();
        frame.winner_seat = again.live.winner_seat;
        frame.end_reason = again.live.end_reason.clone();
        frame.clock = again.live.clock.clone();
        frame.impulse_deadline = again.live.impulse_deadline.clone();
        let replay = again.replay.filter(|_| k == 1);
        let was = std::mem::replace(&mut self.state, frame);
        self.move_told = replay.map_or_else(Vec::new, |ply| self.told_of(ply, &was.state.cells));
        self.last_move = None;
        // Numbered as no event is, so that whatever asks takes it for one it has not seen.
        self.played = replay
            .and_then(|ply| self.played_of(ply))
            .map(|p| (REPLAYED, p));
    }

    /// The game's own position, whatever is shown.
    pub fn live(&self) -> &GameState {
        match &self.again {
            Some(again) if again.shown.is_some() => &again.live,
            _ => &self.state,
        }
    }

    /// The move of the history whose position is shown (0: the start).
    pub fn looked_at(&self) -> Option<u64> {
        self.again
            .as_ref()
            .filter(|a| a.look)
            .and_then(|a| a.shown)
            .map(|n| n as u64)
    }

    /// The history goes to an earlier position, shown or still to be read: nothing is offered
    /// to play until it ends (`end_look`). False when *Show again* is on.
    pub fn begin_look(&mut self) -> bool {
        match &self.again {
            Some(again) => again.look,
            None => {
                self.end_stages();
                self.again = Some(Again {
                    live: Box::new(self.state.clone()),
                    last_move: self.last_move.clone(),
                    played: self.played.clone(),
                    shown: None,
                    look: true,
                    replay: None,
                });
                true
            }
        }
    }

    /// The position after `ply` moves is shown, with the game's own end and clock.
    pub fn look_at(&mut self, ply: u64, frame: GameState) {
        let look = self.lift_look();
        if look.is_some() {
            self.put_look_back(Some(Look {
                shown: Some((ply, frame)),
            }));
        }
    }

    /// The game's own position is shown again, as if it had just been read: what was played
    /// meanwhile is not shown being played. False when the history was not looking back.
    pub fn end_look(&mut self) -> bool {
        let Some(look) = self.lift_look() else {
            return false;
        };
        if look.shown.is_some() {
            self.played = None;
        }
        true
    }

    /// Takes the history's position off the table, which then shows its game.
    fn lift_look(&mut self) -> Option<Look> {
        let again = self.again.take_if(|a| a.look)?;
        let shown = again.shown.map(|ply| {
            self.last_move = again.last_move;
            self.played = again.played;
            (ply as u64, std::mem::replace(&mut self.state, *again.live))
        });
        Some(Look { shown })
    }

    /// Puts it back over the game as it stands now, unless the game has no such move.
    fn put_look_back(&mut self, look: Option<Look>) {
        let Some(Look { shown }) = look else {
            return;
        };
        if shown
            .as_ref()
            .is_some_and(|(ply, _)| *ply >= self.state.move_seq)
            || !self.begin_look()
        {
            return;
        }
        if let (Some((ply, mut frame)), Some(again)) = (shown, self.again.as_mut()) {
            again.shown = Some(ply as usize);
            let live = &again.live;
            frame.status = live.status.clone();
            frame.winner_seat = live.winner_seat;
            frame.drawn_seats = live.drawn_seats.clone();
            frame.all_lost = live.all_lost;
            frame.end_reason = live.end_reason.clone();
            frame.end_detail = live.end_detail.clone();
            frame.clock = live.clock.clone();
            frame.impulse_deadline = live.impulse_deadline.clone();
            self.state = frame;
            self.last_move = None;
            self.played = None;
        }
    }

    /// *Show again* ends: the game's own position is shown again. False when it was not on.
    pub fn end_again(&mut self) -> bool {
        let Some(again) = self.again.take() else {
            return false;
        };
        if again.shown.is_some() {
            self.state = *again.live;
            self.last_move = again.last_move;
            // After a move shown again alone the game stands as if it had just been read: its
            // own last move is not told twice.
            self.played = again.played.filter(|_| again.replay.is_none());
            self.move_told.clear();
        }
        true
    }

    /// The seat this client plays, if it has one: of several (a game played against oneself),
    /// the one on impulse, else the first.
    pub fn yours(&self) -> Option<&GameSeat> {
        let mut mine = self.game.seats.iter().filter(|s| s.yours);
        // The game's own impulse, also while an earlier position is shown.
        let live = self.live();
        let on_impulse = (live.status == "active")
            .then_some(live.impulse_seat)
            .flatten();
        mine.clone()
            .find(|s| Some(s.seat) == on_impulse)
            .or_else(|| mine.next())
    }

    /// The game has not started, and this client has a seat at it: what the lobby is for.
    pub fn in_lobby(&self) -> bool {
        self.state.status == "waiting" && self.yours().is_some()
    }

    /// This client's seat is the host's.
    pub fn hosting(&self) -> bool {
        self.yours()
            .is_some_and(|s| self.game.host_seat == Some(s.seat))
    }

    /// An open seat anybody may take: not kept for a friend.
    pub fn open_to_anybody(&self) -> bool {
        self.info
            .seats
            .iter()
            .any(|s| self.is_open(s.seat) && self.game.kept_for(s.seat).is_none())
    }

    /// Whether nobody, person or bot, sits at `seat` yet.
    pub fn is_open(&self, seat: u32) -> bool {
        !self
            .game
            .seats
            .iter()
            .any(|s| s.seat == seat && (!s.name.is_empty() || !s.bot.is_empty()))
    }

    /// The game is waiting for this client's seat.
    pub fn to_play(&self) -> bool {
        // Nothing is offered while an earlier position is shown.
        self.again.is_none()
            && self.state.status == "active"
            && self
                .yours()
                .is_some_and(|s| self.state.impulse_seat == Some(s.seat))
    }

    /// A game against the server's bots, which can be played again.
    pub fn against_bots(&self) -> bool {
        self.yours().is_some() && self.game.seats.iter().any(|s| !s.bot.is_empty())
    }

    pub fn finished(&self) -> bool {
        self.state.status == "finished"
    }

    /// The name at a seat, or the seat's label when nobody sits there.
    pub fn player(&self, seat: u32) -> String {
        self.game
            .seats
            .iter()
            .find(|s| s.seat == seat && !s.name.is_empty())
            .map(|s| s.name.clone())
            .unwrap_or_else(|| self.seat_label(seat))
    }

    pub fn seat_label(&self, seat: u32) -> String {
        self.info
            .seats
            .iter()
            .find(|s| s.seat == seat)
            .map(|s| s.label.clone())
            .unwrap_or_else(|| format!("Seat {seat}"))
    }

    /// Where the game stands, in words.
    #[cfg(test)]
    pub fn summary(&self) -> String {
        words(&self.told())
    }

    /// Where the game stands, in words, with the seats they name: whose impulse it is, who
    /// won, who drew.
    pub fn told(&self) -> Vec<Said> {
        let s = &self.state;
        let named = |seat: u32, then: &str| {
            vec![
                Said::Seat(seat),
                Said::words(format!("{}{then}", self.player(seat))),
            ]
        };
        match s.status.as_str() {
            "finished" => {
                let how = match ending_words(&self.info.endings, &s.end_reason, &s.end_detail) {
                    Some(words) => format!(" {words}"),
                    None => match s.end_reason.as_str() {
                        "" => String::new(),
                        r => format!(" ({})", r.replace(['_', '-'], " ")),
                    },
                };
                if let Some(w) = s.winner_seat {
                    named(w, &format!(" won{how}."))
                } else if s.all_lost {
                    vec![Said::words(format!("Everybody lost{how}."))]
                } else if !s.drawn_seats.is_empty() {
                    let mut out = vec![Said::words("A draw between ")];
                    for (i, &seat) in s.drawn_seats.iter().enumerate() {
                        if i > 0 {
                            out.push(Said::words(" and "));
                        }
                        out.extend(named(seat, ""));
                    }
                    out.push(Said::words(format!("{how}.")));
                    out
                } else {
                    vec![Said::words(format!("The game is over{how}."))]
                }
            }
            "active" => match s.impulse_seat {
                Some(seat) => named(seat, " to move."),
                None => vec![Said::words("Playing.")],
            },
            "waiting" if self.info.seats.iter().any(|d| self.is_open(d.seat)) => {
                vec![Said::words("Waiting for players.")]
            }
            "waiting" if self.game.lobby => vec![Said::words("Waiting for the start.")],
            "waiting" => vec![Said::words("Waiting.")],
            other => vec![Said::words(format!("{}.", capitalised(other)))],
        }
    }
}

/// The one position whose stack changed and is not empty, if exactly one did: where a move put
/// a piece. A move that changes several (a capture, a slide) marks none, rather than guess.
fn arrived(before: &GameState, after: &GameState) -> Option<String> {
    let mut changed = after
        .state
        .cells
        .iter()
        .filter(|(id, stack)| !stack.is_empty() && before.state.cells.get(*id) != Some(stack));
    let first = changed.next()?.0.clone();
    changed.next().is_none().then_some(first)
}

/// The longest a game's words for an ending may be, in characters. They come from the server.
const ENDING_MAX_CHARS: usize = 80;

/// The game's own words for how it ended, which follow "won" or "a draw": those of
/// `reason:detail` first, then those of `reason` alone (Bingle's ADR 0150, `gameEnding` of the
/// web page). Held to the client's limits for text from a server: one line of at most
/// [`ENDING_MAX_CHARS`] characters, without control characters; an entry that is empty once
/// cleaned is no entry. None when the game has no words, and the raw reason is shown.
pub fn ending_words(
    endings: &BTreeMap<String, String>,
    reason: &str,
    detail: &str,
) -> Option<String> {
    if reason.is_empty() {
        return None;
    }
    let clean = |w: &String| {
        let line: String = w
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .filter(|c| !c.is_control())
            .take(ENDING_MAX_CHARS)
            .collect();
        let line = line.trim();
        (!line.is_empty()).then(|| line.to_string())
    };
    (!detail.is_empty())
        .then(|| endings.get(&format!("{reason}:{detail}")).and_then(clean))
        .flatten()
        .or_else(|| endings.get(reason).and_then(clean))
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::net::api::{Board, GameSeat, PieceOnBoard, Position, SeatDef};

    fn stone(color: &str) -> PieceOnBoard {
        PieceOnBoard {
            piece: "stone".into(),
            color: color.into(),
        }
    }

    fn state(move_seq: u64, cells: &[(&str, &str)]) -> GameState {
        GameState {
            state: Position {
                cells: cells
                    .iter()
                    .map(|(id, c)| (id.to_string(), vec![stone(c)]))
                    .collect(),
                ..Default::default()
            },
            status: "active".into(),
            impulse_seat: Some(if move_seq.is_multiple_of(2) { 1 } else { 2 }),
            move_seq,
            ..Default::default()
        }
    }

    pub(crate) fn table(move_seq: u64) -> Table {
        Table::new(Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: vec![
                    SeatDef {
                        seat: 1,
                        color: "red".into(),
                        label: "Red".into(),
                        colors: vec![],
                    },
                    SeatDef {
                        seat: 2,
                        color: "blue".into(),
                        label: "Blue".into(),
                        colors: vec![],
                    },
                ],
                board: Board {
                    kind: "hex".into(),
                    positions: vec![],
                    boards: vec![],
                    regions: Default::default(),
                },
                actions: vec![],
                goals: vec![],
                pieces: vec![],
                counters: vec![],
                opening: None,
                reserves: Default::default(),
                cards: None,
                engine: String::new(),
                clients: Vec::new(),
                endings: Default::default(),
                start: None,
                preview: Default::default(),
                sample_view: None,
                display: None,
            },
            game: Game {
                game_def_id: "g".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: Some(1),
                reservations: vec![],
                seats: vec![GameSeat {
                    seat: 1,
                    color: "red".into(),
                    name: "Ana".into(),
                    bot: String::new(),
                    yours: true,
                }],
            },
            state: state(move_seq, &[("a1", "red")]),
            bots: vec![],
            factions: Default::default(),
        })
    }

    fn mv(seq: u64, cells: &[(&str, &str)]) -> Event {
        Event::Move {
            by: None,
            impulse: 0,
            made_for: false,
            played: Default::default(),
            seq,
            state: state(seq, cells),
        }
    }

    /// A selection that brought about two things: a stone went from a1 to b1, then took the one
    /// on c1 off.
    fn staged_move(seq: u64) -> Event {
        let Event::Move {
            by,
            impulse,
            made_for,
            played,
            mut state,
            ..
        } = mv(seq, &[("b1", "red")])
        else {
            unreachable!()
        };
        let red = serde_json::json!([{"piece": "stone", "color": "red"}]);
        let blue = serde_json::json!([{"piece": "stone", "color": "blue"}]);
        state.state.ext = serde_json::json!({"view": {"stages": [
            {"lines": 1, "cells": {"a1": red, "b1": [], "c1": blue}},
            {"lines": 2, "piece": "stone", "color": "red", "from": "a1", "to": "b1",
                "cells": {"c1": blue}},
        ]}});
        Event::Move {
            seq,
            state,
            by,
            impulse,
            made_for,
            played,
        }
    }

    #[test]
    fn a_selection_s_stages_are_shown_one_after_another_then_what_they_led_to() {
        let on = |t: &Table| -> Vec<String> {
            let cells = t.state.state.cells.iter();
            (cells
                .filter(|(_, p)| !p.is_empty())
                .map(|(id, _)| id.clone()))
            .collect()
        };
        let mut t = table(1);
        t.apply(&staged_move(2));
        assert_eq!(on(&t), ["a1", "c1"], "as it was");
        assert_eq!(t.state.impulse_seat, None, "nobody's turn yet");
        let first = t.tick().unwrap();
        t.next_stage();
        assert_eq!(on(&t), ["b1", "c1"]);
        assert_eq!(t.played.as_ref().unwrap().1.to, "b1", "it is carried there");
        assert!(t.tick().unwrap() > first, "news to whoever tells of it");
        t.next_stage();
        assert_eq!(on(&t), ["b1"]);
        assert_eq!((t.staged(), t.state.impulse_seat), (None, Some(1)));
        assert_eq!(t.tick().unwrap(), Tick { seq: 2, stage: 2 });
        t.next_stage();
        assert_eq!(t.tick().unwrap(), Tick { seq: 2, stage: 2 }, "no more");
        // Whatever comes next finds the position itself.
        let mut t = table(1);
        t.apply(&staged_move(2));
        t.apply(&mv(3, &[("b1", "red"), ("d1", "blue")]));
        assert_eq!(on(&t), ["b1", "d1"]);
        assert_eq!(t.tick().unwrap(), Tick { seq: 3, stage: 0 });
    }

    #[test]
    fn a_games_own_endings_word_the_end_of_a_game() {
        let mut t = table(1);
        t.info.endings = [
            ("sets", "with a set of marbles"),
            ("sets:red", "with four red marbles"),
            ("long", &"x".repeat(500)),
            ("blank", "  \n "),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        let end = |t: &mut Table, reason: &str, detail: &str, f: fn(&mut GameState)| {
            t.state.status = "finished".into();
            t.state.end_reason = reason.into();
            t.state.end_detail = detail.into();
            f(&mut t.state);
            words(&t.told())
        };
        let win: fn(&mut GameState) = |s| s.winner_seat = Some(1);
        // The detail's own words come first, and say the detail too.
        assert_eq!(
            end(&mut t, "sets", "red", win),
            "Ana won with four red marbles."
        );
        // A detail with no words of its own falls back to the reason's.
        assert_eq!(
            end(&mut t, "sets", "blue", win),
            "Ana won with a set of marbles."
        );
        assert_eq!(
            end(&mut t, "sets", "", win),
            "Ana won with a set of marbles."
        );
        let draw: fn(&mut GameState) = |s| {
            s.winner_seat = None;
            s.drawn_seats = vec![1, 2];
        };
        assert_eq!(
            end(&mut t, "sets", "", draw),
            "A draw between Ana and Blue with a set of marbles."
        );
        // No entry: the raw reason, as before. So is one that is empty once cleaned.
        assert_eq!(end(&mut t, "no_entry", "", win), "Ana won (no entry).");
        assert_eq!(end(&mut t, "blank", "", win), "Ana won (blank).");
        // Words from a server are cut to the client's limit.
        let long = end(&mut t, "long", "", win);
        assert_eq!(long, format!("Ana won {}.", "x".repeat(ENDING_MAX_CHARS)));
    }

    #[test]
    fn the_next_move_is_applied_and_marks_where_it_went() {
        let mut t = table(1);
        assert_eq!(
            t.apply(&mv(2, &[("a1", "red"), ("b2", "blue")])),
            Step::Changed
        );
        assert_eq!(t.state.move_seq, 2);
        assert_eq!(t.last_move.as_deref(), Some("b2"));
        assert_eq!(t.state.state.cells.len(), 2);
    }

    #[test]
    fn a_move_already_shown_is_ignored() {
        let mut t = table(3);
        assert_eq!(t.apply(&mv(3, &[])), Step::Unchanged);
        assert_eq!(t.apply(&mv(1, &[])), Step::Unchanged);
        assert_eq!(t.state.state.cells.len(), 1, "nothing was taken away");
    }

    #[test]
    fn a_gap_asks_for_the_state_again() {
        let mut t = table(1);
        assert_eq!(t.apply(&mv(3, &[])), Step::Reload);
        assert_eq!(t.state.move_seq, 1, "the table is left as it was");
        // The socket subscribed after more had been played than the state read was taken to
        // have.
        assert_eq!(table(1).apply(&Event::Joined { move_seq: 2 }), Step::Reload);
        assert_eq!(
            table(1).apply(&Event::Joined { move_seq: 1 }),
            Step::Unchanged
        );

        assert!(t.reloaded(state(3, &[("a1", "red"), ("c3", "red")])));
        assert_eq!(t.state.move_seq, 3);
        assert!(
            !t.reloaded(state(2, &[])),
            "an older answer changes nothing"
        );
    }

    #[test]
    fn a_state_event_replaces_the_position_even_going_back() {
        let mut t = table(4);
        t.last_move = Some("a1".into());
        let undo = Event::State {
            reason: "undo".into(),
            state: state(3, &[]),
            seats: vec![],
            lobby: false,
            host_seat: Some(1),
        };
        assert_eq!(t.apply(&undo), Step::Changed);
        assert_eq!(t.state.move_seq, 3);
        assert!(t.state.state.cells.is_empty());
        assert_eq!(t.last_move, None);
    }

    #[test]
    fn a_seat_taken_shows_who_took_it_and_this_clients_seat_stays_its_own() {
        let mut t = table(0);
        t.state.status = "waiting".into();
        t.game.status = "waiting".into();
        let seat = |seat: u32, color: &str, name: &str| GameSeat {
            seat,
            color: color.into(),
            name: name.into(),
            bot: String::new(),
            yours: false,
        };
        let joined = Event::State {
            reason: "join".into(),
            state: state(0, &[]),
            seats: vec![seat(1, "red", "Ana"), seat(2, "blue", "Ben")],
            lobby: false,
            host_seat: Some(1),
        };
        assert_eq!(t.apply(&joined), Step::Changed);
        assert_eq!(t.player(2), "Ben");
        assert_eq!(t.yours().map(|s| s.seat), Some(1));
        assert_eq!(t.game.status, "active");
        assert!(t.to_play());
    }

    #[test]
    fn in_the_lobby_this_clients_seat_follows_its_name_from_seat_to_seat() {
        let mut t = table(0);
        t.state.status = "waiting".into();
        let seat = |seat: u32, name: &str, bot: &str| GameSeat {
            seat,
            color: if seat == 1 { "red" } else { "blue" }.into(),
            name: name.into(),
            bot: bot.into(),
            yours: false,
        };
        let event = |seats: Vec<GameSeat>, host_seat: Option<u32>| {
            let mut state = state(0, &[]);
            state.status = "waiting".into();
            state.impulse_seat = None;
            Event::State {
                reason: "seat".into(),
                state,
                seats,
                lobby: true,
                host_seat,
            }
        };
        assert!(t.in_lobby() && t.hosting());
        assert!(!t.is_open(1) && t.is_open(2));

        // Ana moves to the second seat; the first is open.
        t.apply(&event(vec![seat(2, "ana", "")], Some(2)));
        assert_eq!(t.yours().map(|s| s.seat), Some(2));
        assert!(t.game.lobby && t.hosting());
        assert!(t.is_open(1));
        assert_eq!(t.summary(), "Waiting for players.");

        // A bot is not this client, whatever it is called.
        t.apply(&event(
            vec![seat(1, "Ana", "mcts"), seat(2, "Ana", "")],
            Some(2),
        ));
        assert_eq!(t.yours().map(|s| s.seat), Some(2));
        assert!(!t.is_open(1));
        assert_eq!(t.summary(), "Waiting for the start.", "every seat is taken");

        // Cleared from the table by the host: watching it, no longer in its lobby.
        t.apply(&event(vec![seat(1, "Ben", "")], Some(1)));
        assert_eq!(t.yours(), None);
        assert!(!t.in_lobby() && !t.hosting());
    }

    #[test]
    fn the_summary_names_who_is_to_move_and_who_won() {
        let mut t = table(0);
        assert_eq!(t.summary(), "Ana to move.");
        t.state.impulse_seat = Some(2);
        assert_eq!(
            t.summary(),
            "Blue to move.",
            "an empty seat goes by its label"
        );
        t.state.status = "finished".into();
        t.state.impulse_seat = None;
        t.state.winner_seat = Some(1);
        t.state.end_reason = "connection".into();
        assert_eq!(t.summary(), "Ana won (connection).");
        t.state.winner_seat = None;
        t.state.drawn_seats = vec![1, 2];
        t.state.end_reason = String::new();
        assert_eq!(t.summary(), "A draw between Ana and Blue.");
        assert!(t.finished());
    }

    #[test]
    fn every_seat_the_summary_names_stands_before_its_name() {
        let w = Said::words;
        let mut t = table(0);
        assert_eq!(t.told(), [Said::Seat(1), w("Ana to move.")]);
        t.state.status = "finished".into();
        t.state.impulse_seat = None;
        t.state.winner_seat = Some(2);
        assert_eq!(t.told(), [Said::Seat(2), w("Blue won.")]);
        t.state.winner_seat = None;
        t.state.drawn_seats = vec![1, 2];
        assert_eq!(
            t.told(),
            [
                w("A draw between "),
                Said::Seat(1),
                w("Ana"),
                w(" and "),
                Said::Seat(2),
                w("Blue"),
                w("."),
            ]
        );
        t.state.drawn_seats.clear();
        t.state.all_lost = true;
        assert_eq!(t.told(), [w("Everybody lost.")], "no seat named, no dot");
    }

    #[test]
    fn the_seat_this_client_plays_is_to_play_only_on_its_impulse() {
        let mut t = table(0);
        assert_eq!(t.yours().map(|s| s.seat), Some(1));
        assert!(t.to_play());
        t.state.impulse_seat = Some(2);
        assert!(!t.to_play());
        t.state.impulse_seat = Some(1);
        t.state.status = "finished".into();
        assert!(!t.to_play());
        t.game.seats[0].yours = false;
        assert_eq!(t.yours(), None);
        assert!(!t.against_bots());
    }

    #[test]
    fn a_client_holding_several_seats_plays_the_one_on_impulse() {
        let mut table = table(0);
        table.game.seats.push(GameSeat {
            seat: 2,
            color: "blue".into(),
            name: "Ana · Blue".into(),
            bot: String::new(),
            yours: true,
        });
        assert_eq!(table.yours().map(|s| s.seat), Some(1));
        assert!(table.to_play());
        assert_eq!(table.apply(&mv(1, &[("a1", "red")])), Step::Changed);
        assert_eq!(
            table.yours().map(|s| s.seat),
            Some(2),
            "the seat on impulse"
        );
        assert!(table.to_play());
        // Seats listed again by an event are still this client's, each by its own name.
        let seats = table.game.seats.clone();
        let event = Event::State {
            reason: "seat".into(),
            state: state(1, &[("a1", "red")]),
            seats: seats
                .iter()
                .map(|s| GameSeat {
                    yours: false,
                    ..s.clone()
                })
                .collect(),
            lobby: false,
            host_seat: Some(1),
        };
        table.apply(&event);
        assert!(table.game.seats.iter().all(|s| s.yours));
        // Over, or waiting: the first.
        table.state.status = "finished".into();
        assert_eq!(table.yours().map(|s| s.seat), Some(1));
    }

    /// A selection as the socket reports it: the `seq`th of the game, after which `played`
    /// moves have been played.
    fn selection(seq: u64, played: u64, cells: &[(&str, &str)]) -> Event {
        Event::Move {
            by: None,
            impulse: 0,
            made_for: false,
            played: Default::default(),
            seq,
            state: GameState {
                move_seq: played,
                ply: played,
                ..state(played, cells)
            },
        }
    }

    #[test]
    fn a_move_of_several_selections_is_followed_by_the_sockets_count_not_the_moves_played() {
        // Opened after two moves, the first of two selections: the socket has counted three.
        let mut t = table(2);
        assert_eq!(t.apply(&Event::Joined { move_seq: 3 }), Step::Reload);
        assert!(
            !t.reloaded(state(2, &[("a1", "red")])),
            "nothing was missed"
        );
        // Two selections of one move: both are shown, and the move is played with the last.
        assert_eq!(t.apply(&selection(4, 2, &[("b2", "red")])), Step::Changed);
        assert_eq!((t.seq, t.state.move_seq), (Some(4), 2));
        assert_eq!(t.apply(&selection(5, 3, &[("c3", "red")])), Step::Changed);
        assert_eq!((t.seq, t.state.move_seq), (Some(5), 3));
        // Seen already; and a selection missed.
        assert_eq!(t.apply(&selection(5, 3, &[])), Step::Unchanged);
        assert_eq!(t.apply(&selection(7, 4, &[])), Step::Reload);
        assert!(t.reloaded(state(4, &[("d4", "red")])));
        assert_eq!(t.apply(&selection(8, 5, &[("e5", "red")])), Step::Changed);
        // A state read ahead of the socket is not taken back by what was played before it.
        let mut ahead = table(4);
        ahead.apply(&Event::Joined { move_seq: 4 });
        assert_eq!(ahead.apply(&selection(5, 3, &[])), Step::Unchanged);
        assert_eq!(ahead.state.move_seq, 4);
        assert_eq!(ahead.seq, Some(5));
    }

    /// A table of three seats, the first this client's, whose position is after `move_seq`
    /// moves, with the moves read as `list` says.
    fn council(move_seq: u64, list: &[(u32, &str, &str)]) -> Table {
        let mut t = table(move_seq);
        t.info.seats.push(SeatDef {
            seat: 3,
            color: "green".into(),
            label: "Green".into(),
            colors: vec![],
        });
        t.set_moves(
            list.iter()
                .enumerate()
                .map(|(i, (seat, from, to))| crate::moves::MoveRecord {
                    ply: i as u64 + 1,
                    seat: Some(*seat),
                    parts: vec![crate::moves::Part {
                        from: (*from).into(),
                        to: (*to).into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
        );
        t
    }

    /// The whole of move `ply`, by `seat`, as an event says it.
    fn by(ply: u64, seat: u32, from: &str, to: &str, reaction: bool) -> Event {
        Event::Move {
            by: Some(seat),
            impulse: ply,
            made_for: false,
            played: Played {
                from: from.into(),
                to: to.into(),
                reaction,
                ..Default::default()
            },
            seq: ply,
            state: state(ply, &[(to, "red")]),
        }
    }

    /// The last move's seat and marks as (square, started).
    fn marked(t: &Table) -> Option<(u32, Vec<(String, bool)>)> {
        t.last_marks().map(|m| (m.seat, m.squares))
    }

    /// `marked` as a test writes it.
    fn marks(seat: u32, squares: &[(&str, bool)]) -> Option<(u32, Vec<(String, bool)>)> {
        Some((
            seat,
            squares.iter().map(|(s, b)| (s.to_string(), *b)).collect(),
        ))
    }

    #[test]
    fn only_the_last_move_is_marked_in_its_seats_paint_darker_where_it_started() {
        // Ana (seat 1) moved, then seats 2 and 3 played twice between them.
        let mut t = council(
            4,
            &[
                (1, "a1", "a2"),
                (2, "b1", "b2"),
                (3, "c1", "c2"),
                (2, "b2", "b3"),
            ],
        );
        assert!(t.paints_last_move() && !t.marks_last_move());
        assert_eq!(
            marked(&t),
            marks(2, &[("b2", true), ("b3", false)]),
            "seat 2's last alone, not every move since hers"
        );
        // A move shown after takes its place.
        assert_eq!(t.apply(&by(5, 3, "c2", "c3", false)), Step::Changed);
        assert_eq!(marked(&t), marks(3, &[("c2", true), ("c3", false)]));
        // Her own move is marked the same way.
        assert_eq!(t.apply(&by(6, 1, "a2", "a3", false)), Step::Changed);
        assert_eq!(marked(&t), marks(1, &[("a2", true), ("a3", false)]));
        // A move on no square (a pass, an answer to a reaction) leaves the one before marked.
        assert_eq!(t.apply(&by(7, 2, "", "", false)), Step::Changed);
        assert_eq!(marked(&t).map(|m| m.0), Some(1));
    }

    #[test]
    fn an_answer_to_a_reaction_does_not_clear_the_marks_and_is_never_marked() {
        let mut t = council(3, &[(1, "a1", "a2"), (2, "b1", "b2"), (3, "c1", "c2")]);
        assert_eq!(t.apply(&by(4, 1, "a2", "a3", true)), Step::Changed);
        assert_eq!(t.since().from, 1, "her answer was no turn of hers");
        let seats: Vec<u32> = t.since().list.iter().map(|m| m.seat).collect();
        assert_eq!(seats, [2, 3], "and it is not one of the others'");
        // The same move listed (a reload, a page opened later) says the same, as the server
        // works `reaction` out for the list as for the event.
        let mut listed = t.moves.clone().unwrap();
        assert!(listed[3].reaction);
        t.set_moves(std::mem::take(&mut listed));
        assert_eq!(t.since().from, 1);
    }

    #[test]
    fn where_the_moves_are_not_known_or_not_marked_the_last_move_is_marked_as_before() {
        // Not read (an older table, a failed call): the position's own last move.
        let mut t = council(2, &[]);
        t.moves = None;
        assert!(t.wants_moves());
        t.apply(&by(3, 2, "b1", "b2", false));
        assert!(t.since().list.is_empty() && t.marks_last_move());
        assert_eq!(t.last_move.as_deref(), Some("b2"));
        // A list shorter than the position is not trusted.
        t.moves_asked = true;
        t.set_moves(vec![]);
        assert!(
            t.moves.is_none() && !t.wants_moves(),
            "marks fall back, no asking again"
        );
        assert!(t.last_marks().is_none(), "the board's ring marks it");
        // A table of two seats marks the last move with the board's ring; a spectator at a
        // table of more, in the seat's paint, with no moves since of their own.
        let mut two = table(2);
        two.set_moves(vec![
            crate::moves::MoveRecord {
                ply: 1,
                seat: Some(2),
                ..Default::default()
            };
            2
        ]);
        assert!(two.since().list.is_empty(), "two seats");
        assert!(!two.wants_moves() && two.marks_last_move() && two.last_marks().is_none());
        let mut watcher = council(2, &[(2, "b1", "b2"), (3, "c1", "c2")]);
        watcher.game.seats.iter_mut().for_each(|s| s.yours = false);
        assert!(watcher.since().list.is_empty(), "no seat of one's own");
        assert_eq!(watcher.last_marks().map(|m| m.seat), Some(3));
    }

    #[test]
    fn a_gap_or_an_undo_asks_for_the_moves_again() {
        let mut t = council(2, &[(2, "b1", "b2"), (3, "c1", "c2")]);
        // Move 3 is missing: the list is not trusted, and is asked for again.
        t.moves_asked = true;
        let mut skipping = by(5, 2, "b2", "b3", false);
        if let Event::Move { seq, state, .. } = &mut skipping {
            (*seq, state.move_seq) = (3, 3);
        }
        assert_eq!(t.apply(&skipping), Step::Changed);
        assert!(t.moves.is_none() && !t.moves_asked && t.wants_moves());
        // An undo takes moves away.
        let mut t = council(3, &[(2, "b1", "b2"), (3, "c1", "c2"), (2, "b2", "b3")]);
        let undone = Event::State {
            reason: "undo".into(),
            state: state(1, &[("b2", "red")]),
            seats: vec![],
            lobby: false,
            host_seat: None,
        };
        t.apply(&undone);
        assert!(t.wants_moves());
        // Even one move taken back, which leaves the list only one too long.
        let mut t = council(3, &[(2, "b1", "b2"), (3, "c1", "c2"), (2, "b2", "b3")]);
        t.apply(&Event::State {
            reason: "undo".into(),
            state: state(2, &[("b2", "red")]),
            seats: vec![],
            lobby: false,
            host_seat: None,
        });
        assert!(t.wants_moves());
    }

    #[test]
    fn show_again_draws_earlier_positions_and_leaves_the_game_where_it_stands() {
        let mut t = council(
            5,
            &[
                (1, "a1", "a2"),
                (2, "b1", "b2"),
                (3, "c1", "c2"),
                (2, "b2", "b3"),
                (3, "c2", "c3"),
            ],
        );
        let live = t.clone();
        let frames = t.begin_again();
        assert_eq!(
            frames,
            [1, 2, 3, 4, 5],
            "the position after her turn, then each move"
        );
        assert!(t.begin_again().is_empty(), "already on");
        // Nothing changes until the first frame is read; the last move stays marked.
        assert_eq!(t.state, live.state);
        assert_eq!(t.last_marks(), live.last_marks());
        t.show_frame(0, state(1, &[("a2", "red")]));
        assert_eq!(t.state.move_seq, 1);
        assert!(t.last_marks().is_none(), "no move since yet");
        assert!(!t.to_play(), "nothing is offered meanwhile");
        t.show_frame(2, state(3, &[("c2", "red")]));
        assert_eq!(
            marked(&t),
            marks(3, &[("c1", true), ("c2", false)]),
            "the move the frame shows"
        );
        // The game's own end is kept: a frame is only an earlier position.
        assert_eq!(t.state.status, live.state.status);
        // Ended, the table is as it was: position, last move, moves.
        assert!(t.end_again());
        assert_eq!(t, live);
        assert!(!t.end_again());
    }

    #[test]
    fn a_move_shown_again_alone_is_told_as_it_was_played_and_the_game_is_not() {
        let mut t = council(3, &[(1, "a1", "a2"), (2, "b1", "b2"), (3, "c1", "c2")]);
        {
            let part = &mut t.moves.as_mut().unwrap()[1].parts[0];
            (part.action, part.piece) = ("call".into(), "king".into());
        }
        t.played = Some((9, Played::default()));
        let live = t.clone();
        assert!(t.begin_replay(7).is_empty(), "no such move");
        assert_eq!(t.begin_replay(2), [1, 2]);
        assert!(t.begin_replay(2).is_empty(), "already on");
        assert_eq!(t.replaying(), None, "nothing is read yet");
        t.show_frame(0, state(1, &[("a2", "red")]));
        assert_eq!((t.replaying(), &t.played), (Some(0), &None));
        assert!(!t.to_play());
        t.show_frame(1, state(2, &[("b2", "red")]));
        assert_eq!(t.replaying(), Some(1));
        let (_, played) = t.played.clone().unwrap();
        assert_eq!(
            (played.action.as_str(), played.piece.as_str()),
            ("call", "king")
        );
        assert_eq!((played.to.as_str(), played.seat), ("b2", Some(2)));
        assert_eq!(marked(&t), marks(2, &[("b1", true), ("b2", false)]));
        // Over, the game stands as it is, its own last move not told once more.
        assert!(t.end_again());
        assert_eq!((&t.state, &t.played), (&live.state, &None));
        assert_eq!(t.replaying(), None);
    }

    /// A move of several selections is told of whole, each with what stood where before it: also where all of
    /// them come before anything is shown.
    #[test]
    fn a_table_knows_each_selection_of_the_move_shown_and_what_stood_before_it() {
        let tell = |t: &mut Table, seq: u64, impulse: u64, action: &str, cells: &[(&str, &str)]| {
            t.apply(&Event::Move {
                seq,
                by: None,
                impulse,
                made_for: false,
                played: Played {
                    action: action.into(),
                    ..Default::default()
                },
                state: state(impulse, cells),
            });
        };
        let said = |t: &Table| -> Vec<(u64, String)> {
            let its = t.move_told.iter();
            its.map(|m| (m.seq, m.played.action.clone())).collect()
        };
        let mut t = council(3, &[]);
        let (one, two) = (&[("a1", "red")][..], &[("b1", "red")][..]);
        tell(&mut t, 4, 4, "wait", one);
        tell(&mut t, 5, 5, "sink", two);
        tell(&mut t, 6, 5, "bring", &[]);
        assert_eq!(said(&t), [(5, "sink".into()), (6, "bring".into())]);
        assert!(t.move_told[0].before.contains_key("a1"));
        assert_eq!(*t.after_told(0), t.move_told[1].before);
        assert!(t.after_told(0).contains_key("b1") && t.after_told(1).is_empty());
        // Another move is told of alone, and one read is not told of.
        tell(&mut t, 7, 6, "wait", one);
        assert_eq!(said(&t), [(7, "wait".into())]);
        t.reloaded(state(9, one));
        assert!(said(&t).is_empty());
    }

    #[test]
    fn a_move_arriving_during_show_again_ends_it_and_is_shown_on_the_game() {
        let mut t = council(3, &[(1, "a1", "a2"), (2, "b1", "b2"), (3, "c1", "c2")]);
        t.begin_again();
        t.show_frame(0, state(1, &[("a2", "red")]));
        assert_eq!(t.apply(&by(4, 2, "b2", "b3", false)), Step::Changed);
        assert!(t.again.is_none());
        assert_eq!(t.state.move_seq, 4, "the game's, with the new move");
        assert_eq!(marked(&t).map(|m| m.0), Some(2), "the new move is marked");
        // Read again, or the game changed: the same.
        let mut r = council(3, &[(1, "a1", "a2"), (2, "b1", "b2"), (3, "c1", "c2")]);
        r.begin_again();
        r.show_frame(1, state(2, &[]));
        r.reloaded(state(3, &[("zz", "red")]));
        assert!(r.again.is_none());
        assert_eq!(r.state.move_seq, 3);
    }
}
