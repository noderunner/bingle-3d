//! *Show again* (Bingle's `docs/ui.md`): the moves the other seats played since the player's
//! last turn, shown once more, one at a time, through a queue of their own at the pace the
//! player chose (*Normal* at *At once*) and with no cap, since the player asked for it.
//!
//! The table draws the position at the end of that turn, then the one after each move
//! (`Table::begin_again`, `show_frame`); its game stays as it is and nothing is offered to play
//! meanwhile. The positions are read one at a time, just ahead of use
//! (`Request::StateAt`, `GET …/state?at_ply=`, which is the player's own view). It ends an
//! impulse's gap after the last frame, at a click or a key, when the game moves on (a move
//! shown, the table read again) or when another game is watched.
//!
//! **One move alone** may be shown again too, from its row of the history ([`AgainRun::replay`]):
//! the position before it, then the one after, told as it was when it was played, so that a piece
//! that awakens in a scene of its own (`sea.rs`) does it again. That run lasts as long as the
//! scene.

use std::time::Instant;

use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;

use super::api::GameState;
use super::session::Problem;
use super::{Net, Paced, Request, WatchStatus};
use crate::pace::Pace;
use crate::play::Turn;

/// The run in progress, if any.
#[derive(Resource, Debug, Default)]
pub struct AgainRun {
    /// Numbers the runs, so that a position read for an earlier one is dropped.
    count: u64,
    run: Option<Run>,
}

#[derive(Debug)]
struct Run {
    id: u64,
    watch: u64,
    /// The position to read for each frame (`at_ply`), and what was read.
    frames: Vec<u64>,
    read: Vec<Option<GameState>>,
    /// How many frames have been asked for, and the next to be shown.
    asked: usize,
    next: usize,
    /// When the last was shown.
    shown_at: Option<Instant>,
    /// A position could not be read: the run ends.
    failed: bool,
    /// The move the player was building, which waits here (nothing is offered while an
    /// earlier position is shown), takes the server's answers meanwhile (`with_turn`) and is
    /// theirs again when the run ends.
    turn: Option<Turn>,
}

impl AgainRun {
    /// Whether a run is on.
    pub fn is_on(&self) -> bool {
        self.run.is_some()
    }

    /// A position read for frame `frame` of `run` arrives.
    pub(super) fn arrived(
        &mut self,
        run: u64,
        frame: usize,
        result: Result<Box<GameState>, Problem>,
    ) {
        let Some(on) = self.run.as_mut().filter(|r| r.id == run) else {
            return;
        };
        match result {
            Ok(state) => {
                if let Some(slot) = on.read.get_mut(frame) {
                    *slot = Some(*state);
                }
            }
            Err(problem) => {
                warn!(
                    "could not read a position to show again: {}",
                    problem.message()
                );
                on.failed = true;
            }
        }
    }

    /// Reads frame `frame`, one ahead of use.
    fn ask(&mut self, net: &Net) {
        let Some(run) = self.run.as_mut() else {
            return;
        };
        if run.asked < run.frames.len() {
            net.send(Request::StateAt {
                watch: run.watch,
                run: run.id,
                frame: run.asked,
                ply: run.frames[run.asked],
            });
            run.asked += 1;
        }
    }

    /// Ends the run, and the table shows its game again, with the turn that waited if the game
    /// has not moved on (nor another is watched).
    pub fn end(&mut self, watch: &mut ResMut<WatchStatus>) {
        let turn = self.run.take().and_then(|r| r.turn);
        let Some(table) = watch.bypass_change_detection().table.as_mut() else {
            return;
        };
        let shown = table.end_again();
        let turn = turn.filter(|t| t.asked_at == table.state.move_seq);
        if shown {
            watch.set_changed();
        }
        if turn.is_some() && watch.turn.is_none() {
            watch.turn = turn;
        }
    }

    /// Ends a run whose table already shows its game (an event, a reload), before anything else
    /// sees the table without the turn that waits here.
    pub(super) fn end_with_table(&mut self, watch: &mut ResMut<WatchStatus>) {
        let over = |w: &WatchStatus| w.table.as_ref().is_some_and(|t| t.again.is_none());
        if self.is_on() && over(watch) {
            self.end(watch);
        }
    }

    /// Does `what` with the turn that waits here as the watched game's, so that the server's
    /// answer to it is taken as if no run were on; with none waiting (or the game gone on), just
    /// does it.
    pub(super) fn with_turn(
        &mut self,
        watch: &mut ResMut<WatchStatus>,
        what: impl FnOnce(&mut ResMut<WatchStatus>),
    ) {
        let live = watch.table.as_ref().map(|t| t.live().move_seq);
        let waiting = match &mut self.run {
            Some(run) if run.watch == watch.id && watch.turn.is_none() => {
                run.turn.take_if(|t| Some(t.asked_at) == live)
            }
            _ => None,
        };
        let lent = waiting.is_some();
        if lent {
            watch.bypass_change_detection().turn = waiting;
        }
        what(watch);
        if lent && let Some(run) = &mut self.run {
            run.turn = watch.bypass_change_detection().turn.take();
        }
    }

    /// What the button does: starts the run, or ends the one on. Moves waiting to be shown
    /// (`pace.rs`) are shown first, so the position is the game's.
    pub fn toggle(
        &mut self,
        net: &Net,
        watch: &mut ResMut<WatchStatus>,
        paced: Option<&mut Paced>,
    ) {
        if self.run.is_some() {
            return self.end(watch);
        }
        if let Some(paced) = paced {
            let id = watch.id;
            let waited = paced.of(id).flush(Instant::now());
            super::show_events(watch, net, waited);
        }
        let Some(table) = watch.bypass_change_detection().table.as_mut() else {
            return;
        };
        let frames = table.begin_again();
        self.start(net, watch, frames);
    }

    /// Shows the move `ply` alone again, as it was played; ends the run on, if one is.
    pub fn replay(
        &mut self,
        ply: u64,
        net: &Net,
        watch: &mut ResMut<WatchStatus>,
        paced: Option<&mut Paced>,
    ) {
        if self.run.is_some() {
            self.end(watch);
        }
        if let Some(paced) = paced {
            let id = watch.id;
            let waited = paced.of(id).flush(Instant::now());
            super::show_events(watch, net, waited);
        }
        let Some(table) = watch.bypass_change_detection().table.as_mut() else {
            return;
        };
        let frames = table.begin_replay(ply);
        self.start(net, watch, frames);
    }

    /// Starts a run of `frames`, which the table has begun; none where there are none.
    fn start(&mut self, net: &Net, watch: &mut ResMut<WatchStatus>, frames: Vec<u64>) {
        if frames.is_empty() {
            return;
        }
        let id = watch.id;
        let turn = watch.turn.take();
        watch.set_changed();
        self.count += 1;
        self.run = Some(Run {
            id: self.count,
            watch: id,
            read: vec![None; frames.len()],
            frames,
            asked: 0,
            next: 0,
            shown_at: None,
            failed: false,
            turn,
        });
        self.ask(net);
    }
}

/// A click on the table or a key ends the run and does nothing else. A click on a button of the
/// interface is that button's own (the one that started the run ends it).
pub(super) fn end_on_input(
    mut run: ResMut<AgainRun>,
    mut watch: ResMut<WatchStatus>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Option<Res<InputFocus>>,
    buttons: Query<&Hovered, With<Button>>,
) {
    if !run.is_on() {
        return;
    }
    let over_a_button = buttons.iter().any(|h| h.get());
    let clicked = mouse.is_some_and(|m| m.get_just_pressed().next().is_some()) && !over_a_button;
    // Not a key typed in a field.
    let pressed = focus.is_none_or(|f| f.get().is_none())
        && keys.is_some_and(|k| k.get_just_pressed().next().is_some());
    if clicked || pressed {
        run.end(&mut watch);
    }
}

/// What a run does next.
#[derive(Debug, PartialEq)]
pub(super) enum Next {
    /// Nothing yet: the gap is not over, or the position is not read.
    Wait,
    /// Show frame `k`, with this position.
    Show(usize, Box<GameState>),
    /// The last frame has had its gap.
    End,
}

impl Run {
    /// Each frame comes when its position is read and `gap` has passed since the one before
    /// (the first at once); the run ends one gap after the last.
    /// It does not end while a scene plays.
    fn step(&mut self, now: Instant, gap: std::time::Duration, scene: bool) -> Next {
        if self.shown_at.is_some_and(|at| now < at + gap) {
            return Next::Wait;
        }
        if self.next == self.frames.len() {
            return if scene { Next::Wait } else { Next::End };
        }
        let Some(state) = self.read[self.next].take() else {
            return Next::Wait;
        };
        let k = self.next;
        self.next += 1;
        self.shown_at = Some(now);
        Next::Show(k, Box::new(state))
    }
}

/// The gap between two frames: the pace's gap between impulses, or *Normal*'s where moves are
/// shown at once, since the player asked for this.
fn gap_of(pace: Pace) -> std::time::Duration {
    pace.gaps()
        .or_else(|| Pace::Normal.gaps())
        .map_or_else(Default::default, |(impulse, _)| impulse)
}

/// Shows each frame when its position is read and its gap is over, and ends the run an
/// impulse's gap after the last.
pub(super) fn advance(
    net: Res<Net>,
    mut run: ResMut<AgainRun>,
    mut watch: ResMut<WatchStatus>,
    pace: Option<Res<super::MovePace>>,
    scenes: Query<&crate::sea::Rising>,
    clearings: Query<&crate::clearing::Clearing>,
) {
    let Some(on) = run.run.as_mut() else {
        return;
    };
    let again_on = watch.table.as_ref().is_some_and(|t| t.again.is_some());
    // The game moved on, or another is watched: the table already shows its own.
    if on.watch != watch.id || !again_on || on.failed {
        return run.end(&mut watch);
    }
    let gap = gap_of(pace.map_or(Pace::Off, |p| p.0));
    let plays = !scenes.is_empty() || !clearings.is_empty();
    match on.step(Instant::now(), gap, plays) {
        Next::Wait => {}
        Next::End => run.end(&mut watch),
        Next::Show(k, state) => {
            if let Some(table) = watch.bypass_change_detection().table.as_mut() {
                table.show_frame(k, *state);
            }
            watch.set_changed();
            run.ask(&net);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn run(frames: usize) -> Run {
        Run {
            id: 1,
            watch: 1,
            frames: (0..frames as u64).collect(),
            read: vec![None; frames],
            asked: 0,
            next: 0,
            shown_at: None,
            failed: false,
            turn: None,
        }
    }

    fn at(state: u64) -> GameState {
        GameState {
            move_seq: state,
            ..Default::default()
        }
    }

    #[test]
    fn the_first_frame_comes_at_once_and_each_after_a_gap_in_order() {
        let gap = Duration::from_millis(800);
        let start = Instant::now();
        let mut r = run(3);
        // Nothing is read yet.
        assert_eq!(r.step(start, gap, false), Next::Wait);
        for (k, slot) in r.read.iter_mut().enumerate() {
            *slot = Some(at(k as u64));
        }
        assert_eq!(r.step(start, gap, false), Next::Show(0, Box::new(at(0))));
        // Read, but the gap is not over.
        assert_eq!(r.step(start + gap / 2, gap, false), Next::Wait);
        assert_eq!(
            r.step(start + gap, gap, false),
            Next::Show(1, Box::new(at(1)))
        );
        assert_eq!(
            r.step(start + gap * 2, gap, false),
            Next::Show(2, Box::new(at(2)))
        );
        // The last frame stays one more gap, then the run ends.
        assert_eq!(r.step(start + gap * 2 + gap / 2, gap, false), Next::Wait);
        assert_eq!(
            r.step(start + gap * 3, gap, true),
            Next::Wait,
            "a scene it shows is seen out"
        );
        assert_eq!(r.step(start + gap * 3, gap, false), Next::End);
    }

    #[test]
    fn a_frame_not_read_yet_holds_the_run_without_skipping_it() {
        let gap = Duration::from_millis(400);
        let start = Instant::now();
        let mut r = run(2);
        r.read[0] = Some(at(0));
        assert!(matches!(r.step(start, gap, false), Next::Show(0, _)));
        // The gap is over, the position is not: it waits, and shows it when it comes.
        assert_eq!(r.step(start + gap * 5, gap, false), Next::Wait);
        r.read[1] = Some(at(1));
        assert!(matches!(
            r.step(start + gap * 6, gap, false),
            Next::Show(1, _)
        ));
    }

    #[test]
    fn at_once_is_shown_at_normals_gap() {
        assert_eq!(gap_of(Pace::Off), Duration::from_millis(800));
        assert_eq!(gap_of(Pace::Fast), Duration::from_millis(400));
        assert_eq!(gap_of(Pace::Slow), Duration::from_millis(1500));
    }
}
