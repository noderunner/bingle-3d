//! Looking back: a move of the history (`history.rs`) shown on the table as the position after
//! it, read-only, while the game goes on (`Table::begin_look`, `look_at`, `end_look`).
//!
//! A position is asked for as the player sees it, only when its move is chosen, one at a time
//! (stepping on moves the target, and only the last is read), and the latest few are kept
//! ([`Kept`]) until who is looking changes. The move the player was building waits here, and is
//! theirs again on the way back to the game, if it has not moved on.

use std::collections::VecDeque;
use std::time::Instant;

use bevy::prelude::*;

use super::api::{GameState, HistoryEntry};
use super::session::Problem;
use super::{Connection, Net, Paced, Request, ServerStatus, WatchStatus, again, ask};
use crate::moves::MoveRecord;
use crate::play::{Stage, Turn};

/// The most positions kept.
pub const KEPT: usize = 16;

/// The positions read last, by their move.
#[derive(Debug, Default)]
pub struct Kept(VecDeque<(u64, GameState)>);

impl Kept {
    pub fn get(&self, ply: u64) -> Option<&GameState> {
        self.0.iter().find(|(p, _)| *p == ply).map(|(_, s)| s)
    }

    pub fn put(&mut self, ply: u64, state: GameState) {
        self.0.retain(|(p, _)| *p != ply);
        self.0.push_back((ply, state));
        let over = self.0.len().saturating_sub(KEPT);
        self.0.drain(..over);
    }
}

/// Whose eyes the positions were read with: they are forgotten when any of it changes.
#[derive(Debug, Clone, Default, PartialEq)]
struct Eyes {
    watch: u64,
    server: String,
    account: Option<String>,
    /// The seats held, with their players' names, and the one whose view is asked for.
    seats: Vec<(u32, String)>,
    viewer: Option<u32>,
}

#[derive(Resource, Debug, Default)]
pub struct LookBack {
    /// The history's panel is open.
    pub open: bool,
    /// The move to show the position after (0: the start); none while the game is shown.
    target: Option<u64>,
    /// Numbers what is asked for; an answer to an earlier one is dropped.
    count: u64,
    /// The position being read.
    asked: Option<u64>,
    kept: Kept,
    eyes: Eyes,
    turn: Option<Turn>,
    /// Why the last position could not be read.
    pub problem: Option<Problem>,
    /// Why the list could not be read.
    pub list_problem: Option<Problem>,
    /// What the moves did, in the game's words, as far as the `told_to`th.
    told: Vec<HistoryEntry>,
    told_to: Option<u64>,
    /// They are being read, when there were this many moves.
    telling: Option<u64>,
}

impl LookBack {
    /// The move looked at, or to be as soon as it is read.
    pub fn target(&self) -> Option<u64> {
        self.target
    }

    /// How many moves had been played when what they did was read last.
    pub fn told_to(&self) -> Option<u64> {
        self.told_to
    }

    /// Whether what the moves did is to be read for a list that says it (the status board's
    /// history): it never was, or a move was played since, and no reading is on its way.
    pub fn would_tell(&self, watch: &WatchStatus) -> bool {
        let moves = watch.table.as_ref().map_or(0, |t| t.live().move_seq);
        self.telling.is_none() && moves > self.told_to.unwrap_or(0)
    }

    /// Reads what the moves did, in the game's words (`GET …/history`), if it is to be read.
    pub fn tell(&mut self, net: &Net, watch: &WatchStatus) {
        if !self.would_tell(watch) {
            return;
        }
        let moves = watch.table.as_ref().map_or(0, |t| t.live().move_seq);
        self.telling = Some(moves);
        net.send(Request::Told { watch: watch.id });
    }

    /// What the move `ply` did, in the game's words.
    pub fn told(&self, ply: u64) -> impl Iterator<Item = &str> {
        self.told
            .iter()
            .filter(move |e| e.ply == ply)
            .flat_map(|e| e.lines.iter().map(String::as_str))
    }

    /// Opens or closes the panel. Closing it leaves the table as it is.
    pub fn show(&mut self, net: &Net, watch: &mut ResMut<WatchStatus>, open: bool) {
        self.open = open;
        self.list_problem = None;
        if open {
            self.read_list(net, watch, true);
        }
    }

    /// Reads the list of moves, if it is not held; with `again`, also if it was asked for.
    fn read_list(&mut self, net: &Net, watch: &mut ResMut<WatchStatus>, again: bool) {
        let id = watch.id;
        if let Some(table) = watch.bypass_change_detection().table.as_mut()
            && table.moves.is_none()
            && (again || !table.moves_asked)
        {
            table.moves_asked = true;
            net.send(Request::Moves { watch: id });
        }
    }

    /// Shows the position after `ply` moves. The last one is the game itself. Not while a move
    /// is being sent.
    pub fn go(
        &mut self,
        ply: u64,
        net: &Net,
        watch: &mut ResMut<WatchStatus>,
        (run, paced): (Option<&mut again::AgainRun>, Option<&mut Paced>),
    ) {
        if self.target.is_none() {
            // What waits to be shown is shown first: the list has it. (*Show again* may hold the
            // turn.)
            if let Some(run) = run.filter(|r| r.is_on()) {
                run.end(watch);
            }
            if watch
                .turn
                .as_ref()
                .is_some_and(|t| t.stage == Stage::Sending)
            {
                return;
            }
            if let Some(paced) = paced {
                let id = watch.id;
                let waited = paced.of(id).flush(Instant::now());
                super::show_events(watch, net, waited);
            }
        }
        let Some(table) = watch.bypass_change_detection().table.as_mut() else {
            return;
        };
        if ply >= table.live().move_seq {
            return self.now(net, watch);
        }
        if !table.begin_look() {
            return;
        }
        if let Some(turn) = watch.turn.take() {
            self.turn = Some(turn);
        }
        watch.set_changed();
        self.target = Some(ply);
        self.problem = None;
        self.follow(net, watch);
    }

    /// A step back or forward from what is shown.
    pub fn step(
        &mut self,
        by: i64,
        net: &Net,
        watch: &mut ResMut<WatchStatus>,
        with: (Option<&mut again::AgainRun>, Option<&mut Paced>),
    ) {
        let Some(live) = watch.table.as_ref().map(|t| t.live().move_seq) else {
            return;
        };
        let at = self.target.unwrap_or(live);
        if by > 0 && self.target.is_none() {
            return;
        }
        self.go(at.saturating_add_signed(by), net, watch, with);
    }

    /// Back to the game as it stands now.
    pub fn now(&mut self, net: &Net, watch: &mut ResMut<WatchStatus>) {
        self.target = None;
        self.problem = None;
        // An answer on its way is kept when it comes, as the player may go there again.
        let turn = self.turn.take();
        let Some(table) = watch.bypass_change_detection().table.as_mut() else {
            return;
        };
        if table.end_look() {
            watch.set_changed();
        }
        let table = watch.table.as_ref();
        let fits = |t: &Turn| {
            table.is_some_and(|table| table.to_play() && t.asked_at == table.state.move_seq)
        };
        if let Some(turn) = turn.filter(fits)
            && watch.turn.is_none()
        {
            let asking = turn.stage == Stage::Asking;
            watch.turn = Some(turn);
            // What was answered meanwhile found no turn.
            if asking {
                ask(net, watch);
            }
        }
    }

    /// Shows the target if it is held, else asks for it, one at a time.
    fn follow(&mut self, net: &Net, watch: &mut ResMut<WatchStatus>) {
        let Some(ply) = self.target else {
            return;
        };
        let id = watch.id;
        if let Some(state) = self.kept.get(ply) {
            let state = state.clone();
            if let Some(table) = watch.bypass_change_detection().table.as_mut() {
                table.look_at(ply, state);
            }
            watch.set_changed();
        } else if self.asked.is_none() && self.problem.is_none() {
            self.asked = Some(ply);
            self.count += 1;
            net.send(Request::Past {
                watch: id,
                asked: self.count,
                ply,
                viewer: self
                    .eyes
                    .seats
                    .iter()
                    .find(|(seat, _)| Some(*seat) == self.eyes.viewer)
                    .map(|(_, name)| name.clone()),
            });
        }
        // Told once, and again for a move since.
        let moves = watch.table.as_ref().map_or(0, |t| t.live().move_seq);
        if self.telling.is_none() && ply > self.told_to.unwrap_or(0) {
            self.telling = Some(moves);
            net.send(Request::Told { watch: id });
        }
    }

    /// A position read arrives.
    pub(super) fn arrived(
        &mut self,
        net: &Net,
        watch: &mut ResMut<WatchStatus>,
        asked: u64,
        result: Result<Box<GameState>, Problem>,
    ) {
        if asked != self.count {
            return;
        }
        let Some(ply) = self.asked.take() else {
            return;
        };
        match result {
            Ok(state) => self.kept.put(ply, *state),
            Err(problem) if self.target == Some(ply) => {
                warn!("could not read a past position: {}", problem.message());
                // What is shown stays, and says so; with nothing shown, the game does.
                let shown = watch.table.as_ref().and_then(|t| t.looked_at());
                if shown.is_none() {
                    self.now(net, watch);
                }
                self.target = shown;
                self.problem = Some(problem);
                return;
            }
            Err(_) => {}
        }
        self.follow(net, watch);
    }

    /// What the moves did arrives.
    pub(super) fn told_arrived(&mut self, result: Result<Vec<HistoryEntry>, Problem>) {
        let Some(moves) = self.telling.take() else {
            return;
        };
        // A failure is not asked again for these moves: the list does without.
        self.told_to = Some(moves);
        match result {
            Ok(told) => self.told = told,
            Err(problem) => warn!("could not read what moves did: {}", problem.message()),
        }
    }

    /// Forgets what was read, and an answer on its way.
    fn forget(&mut self) {
        self.kept = Kept::default();
        self.count += 1;
        self.asked = None;
        self.told.clear();
        self.told_to = None;
        self.telling = None;
    }
}

/// Keeps what was read to the game and the eyes it was read for, ends looking back when the
/// table did (an undo, the game opened again), and reads the list while the panel is open.
pub(super) fn keep(
    net: Res<Net>,
    status: Res<ServerStatus>,
    mut watch: ResMut<WatchStatus>,
    mut back: ResMut<LookBack>,
) {
    let mut eyes = Eyes {
        watch: watch.id,
        server: status.server.clone(),
        account: match &status.connection {
            Connection::Ready(snap) => snap.account.as_ref().map(|a| a.handle.clone()),
            // Connecting again: nobody has changed.
            _ => back.eyes.account.clone(),
        },
        ..default()
    };
    if let Some(table) = &watch.table {
        eyes.seats = table
            .game
            .seats
            .iter()
            .filter(|s| s.yours)
            .map(|s| (s.seat, s.name.clone()))
            .collect();
        eyes.viewer = table.yours().map(|s| s.seat);
    }
    let open = watch.table.is_some();
    if back.eyes != eyes {
        let back = &mut *back;
        back.forget();
        back.eyes = eyes;
        if back.target.is_some() {
            back.now(&net, &mut watch);
        }
        if !open && !watch.is_watching() {
            *back = LookBack {
                eyes: std::mem::take(&mut back.eyes),
                ..default()
            };
        }
    }
    let Some(table) = &watch.table else {
        return;
    };
    // The moves were taken back, or the table read anew.
    let undone = back.target.is_some() && table.again.is_none();
    if undone {
        back.forget();
        back.now(&net, &mut watch);
    }
    let unread = watch
        .table
        .as_ref()
        .is_some_and(|t| t.moves.is_none() && !t.moves_asked);
    if unread && !back.bypass_change_detection().kept.0.is_empty() {
        // An undo or a gap: what was kept may be of moves that were not.
        back.forget();
    }
    if unread && back.open {
        back.read_list(&net, &mut watch, false);
    }
}

/// The records of the list, as far as the game stands.
pub fn listed(watch: &WatchStatus) -> &[MoveRecord] {
    watch
        .table
        .as_ref()
        .and_then(|t| t.moves.as_deref())
        .unwrap_or_default()
}
