//! How fast moves that arrive together are shown (Bingle's ADR 0178). The server sends each
//! selection as it is played, and bots answer at once, so several often arrive together; they
//! are held back here and shown one at a time, at the pace the player chose (*Move pace* in
//! *Settings*), with the same gaps as Bingle's page (its `docs/ui.md`, *How fast moves are
//! shown*).
//!
//! Each other seat's turn is given its time: what the table is still showing of the move shown
//! last (a battle's parts stepped through, a piece carried across, the words its banner says)
//! holds the next back (`Pacer::hold`), at most `MOST_HOLD`, scaled by the pace (`Pace::dwell`).
//! In a game whose clock does not wait for the board (timed, or real time) the whole catch-up is
//! held to a few seconds, as ADR 0178 says (`Cap::Whole`); in one whose clock waits, each turn is
//! (`Cap::Each`), so that a round of several bots' turns is seen turn by turn rather than
//! squeezed into the time of one. A click or a key still shows it all at once.
//!
//! The queue is plain data, with the time passed in, so that it is tested without a clock:
//! `net::poll_network` hands it the moves, and `net::release_moves` asks it each frame what is due.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The player's choice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pace {
    /// Each move as it comes.
    Off,
    Fast,
    #[default]
    Normal,
    Slow,
}

impl Pace {
    /// The gaps between two impulses, and between two selections of one; none at `Off`.
    pub fn gaps(self) -> Option<(Duration, Duration)> {
        let ms = Duration::from_millis;
        match self {
            Pace::Off => None,
            Pace::Fast => Some((ms(400), ms(250))),
            Pace::Normal => Some((ms(800), ms(300))),
            Pace::Slow => Some((ms(1500), ms(500))),
        }
    }

    /// How much longer than at *Normal* what a move shows holds the next back (`Pacer::hold`):
    /// nothing at *At once*.
    pub fn dwell(self) -> f32 {
        match self {
            Pace::Off => 0.0,
            Pace::Fast => 0.6,
            Pace::Normal => 1.0,
            Pace::Slow => 1.6,
        }
    }

    /// The word `config.toml` keeps it by.
    pub fn word(self) -> &'static str {
        match self {
            Pace::Off => "off",
            Pace::Fast => "fast",
            Pace::Normal => "normal",
            Pace::Slow => "slow",
        }
    }

    /// The pace `config.toml` names, or the default for none or a word it does not know.
    pub fn from_word(word: Option<&str>) -> Self {
        [Pace::Off, Pace::Fast, Pace::Normal, Pace::Slow]
            .into_iter()
            .find(|p| Some(p.word()) == word)
            .unwrap_or_default()
    }

    /// What *Settings* calls it.
    pub fn label(self) -> &'static str {
        match self {
            Pace::Off => "At once",
            Pace::Fast => "Fast",
            Pace::Normal => "Normal",
            Pace::Slow => "Slow",
        }
    }

    /// The next one, as *Settings* goes round them.
    pub fn next(self) -> Self {
        match self {
            Pace::Off => Pace::Fast,
            Pace::Fast => Pace::Normal,
            Pace::Normal => Pace::Slow,
            Pace::Slow => Pace::Off,
        }
    }
}

/// The longest a seat's turn takes to show, from the first of its moves that waits, in a game
/// whose clock waits for the board.
pub const CAP: Duration = Duration::from_millis(5000);
/// The longest a whole catch-up lasts in a game whose clock does not wait for the board (timed,
/// or real time).
pub const TIMED_CAP: Duration = Duration::from_millis(3000);
/// A share of the cap shorter than this shows the rest at once.
pub const LEAST_SHARE: Duration = Duration::from_millis(100);
/// The longest what a move shows holds the next back (`Pacer::hold`): the longest awakening, with all that
/// goes down before it and comes up again after it (`clearing.rs`).
pub const MOST_HOLD: Duration = Duration::from_millis(13_500);

/// How long a catch-up may last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    /// All of it, from the first move that waits until none does.
    Whole(Duration),
    /// Each impulse of it, from the first of its moves that waits: the gap before an impulse,
    /// and what holds it back, are not shared with the others.
    Each(Duration),
}

/// The moves waiting to be shown, each with the impulse it is part of.
#[derive(Debug)]
pub struct Pacer<T> {
    waiting: VecDeque<(T, u64)>,
    /// When the last was shown, and its impulse.
    last: Option<(Instant, u64)>,
    /// When the catch-up began: the first move that had to wait (of the impulse shown, with
    /// `Cap::Each`).
    start: Option<Instant>,
    /// Until when what the table shows of the last move holds the next back.
    held: Option<Instant>,
    /// The impulse whose selections are shown as one (`together`).
    together: Option<u64>,
}

impl<T> Default for Pacer<T> {
    fn default() -> Self {
        Pacer {
            waiting: VecDeque::new(),
            last: None,
            start: None,
            held: None,
            together: None,
        }
    }
}

impl<T> Pacer<T> {
    /// A move arrives, part of `impulse`. It returns what is to be shown now, in order: at once
    /// when there is no pace (`gaps` none) or the move is the player's own (`now`, with all that
    /// waits ahead of it), and else whatever is due.
    pub fn push(
        &mut self,
        item: T,
        impulse: u64,
        at: Instant,
        now: bool,
        gaps: Option<(Duration, Duration)>,
        cap: Cap,
    ) -> Vec<T> {
        self.waiting.push_back((item, impulse));
        if now || gaps.is_none() {
            return self.flush_at(at);
        }
        self.due(at, gaps, cap)
    }

    /// What is due at `at`: each move one gap after the one before it was shown, the impulse gap
    /// when it starts another impulse and the selection gap when it goes on with the one shown,
    /// or later while what the table shows of the last holds it (`hold`), within the cap, shared
    /// among those that wait.
    pub fn due(&mut self, at: Instant, gaps: Option<(Duration, Duration)>, cap: Cap) -> Vec<T> {
        let Some((impulse_gap, selection_gap)) = gaps else {
            return self.flush_at(at);
        };
        let mut out = Vec::new();
        while let Some((_, impulse)) = self.waiting.front() {
            let Some((shown_at, shown_impulse)) = self.last else {
                out.push(self.show(at));
                continue;
            };
            if self.together == Some(*impulse) {
                out.push(self.show(at));
                continue;
            }
            let same = *impulse == shown_impulse;
            let mut gap = if same { selection_gap } else { impulse_gap };
            if let Some(held) = self.held {
                gap = gap.max(held.saturating_duration_since(shown_at).min(MOST_HOLD));
            }
            // The cap, and how many share what is left of it.
            let limit = match cap {
                Cap::Whole(limit) => Some((limit, self.waiting.len())),
                Cap::Each(limit) if same => Some((
                    limit,
                    self.waiting
                        .iter()
                        .take_while(|(_, i)| *i == shown_impulse)
                        .count(),
                )),
                // Another impulse: its gap is its own.
                Cap::Each(_) => None,
            };
            if let (Some(start), Some((limit, sharing))) = (self.start, limit) {
                let left = (start + limit).saturating_duration_since(shown_at);
                let share = left / sharing as u32;
                if share < LEAST_SHARE {
                    match cap {
                        Cap::Whole(_) => {
                            out.extend(self.flush_at(at));
                            return out;
                        }
                        Cap::Each(_) => {
                            for _ in 0..sharing {
                                out.push(self.show(at));
                            }
                            continue;
                        }
                    }
                }
                gap = gap.min(share);
            }
            if at < shown_at + gap {
                self.start.get_or_insert(at);
                return out;
            }
            if !same && matches!(cap, Cap::Each(_)) {
                // A new impulse: its own time from here.
                self.start = None;
            }
            out.push(self.show(at));
        }
        out
    }

    /// What the table shows of the move shown last holds the next back until `until` (at most
    /// `MOST_HOLD` after it was shown): a battle's parts, a piece carried, words to read.
    pub fn hold(&mut self, until: Instant) {
        if self.held.is_none_or(|h| h < until) {
            self.held = Some(until);
        }
    }

    /// The table shows all the selections of this impulse as one thing: the rest of them wait for nothing.
    pub fn together(&mut self, impulse: u64) {
        self.together = Some(impulse);
    }

    /// Whether what the table shows of the move shown last still holds the next back at `at`.
    pub fn held(&self, at: Instant) -> bool {
        self.held.is_some_and(|until| at < until)
    }

    /// A move arrives where the player confirms each turn: it waits for `one`.
    pub fn wait(&mut self, item: T, impulse: u64) {
        self.waiting.push_back((item, impulse));
    }

    /// Something that is no move arrives behind those that wait, as part of the last of them.
    pub fn wait_behind(&mut self, item: T) {
        let impulse = self.waiting.back().map_or(0, |(_, i)| *i);
        self.waiting.push_back((item, impulse));
    }

    /// The first of those that wait, where the player confirms each turn, once its gap has
    /// passed and nothing holds it back; at once with no gaps. No cap: the player says how long
    /// a round takes.
    pub fn one(&mut self, at: Instant, gaps: Option<(Duration, Duration)>) -> Option<T> {
        let (_, impulse) = self.waiting.front()?;
        if self.together == Some(*impulse) {
            return Some(self.show(at));
        }
        if let (Some((impulse_gap, selection_gap)), Some((shown_at, shown))) = (gaps, self.last) {
            let gap = if *impulse == shown {
                selection_gap
            } else {
                impulse_gap
            };
            let held = self
                .held
                .map_or(Duration::ZERO, |h| h.saturating_duration_since(shown_at));
            if at < shown_at + gap.max(held.min(MOST_HOLD)) {
                return None;
            }
        }
        Some(self.show(at))
    }

    /// The gap before the next is reckoned from `at`: a turn was confirmed then.
    pub fn restart(&mut self, at: Instant) {
        if let Some((shown_at, _)) = &mut self.last {
            *shown_at = at;
        }
        self.held = None;
    }

    /// Everything waiting, to show now: a click, a reload, a state event.
    pub fn flush(&mut self, at: Instant) -> Vec<T> {
        self.flush_at(at)
    }

    fn flush_at(&mut self, at: Instant) -> Vec<T> {
        let mut out = Vec::with_capacity(self.waiting.len());
        while !self.waiting.is_empty() {
            out.push(self.show(at));
        }
        out
    }

    fn show(&mut self, at: Instant) -> T {
        let (item, impulse) = self.waiting.pop_front().expect("one waits");
        self.last = Some((at, impulse));
        if self.waiting.is_empty() {
            self.start = None;
        }
        item
    }

    /// How many wait.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: Option<(Duration, Duration)> =
        Some((Duration::from_millis(800), Duration::from_millis(300)));
    const SLOW: Option<(Duration, Duration)> =
        Some((Duration::from_millis(1500), Duration::from_millis(500)));

    const WHOLE: Cap = Cap::Whole(CAP);
    const EACH: Cap = Cap::Each(CAP);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// What is shown of an impulse as one scene holds back the next impulse, and none of its own selections.
    #[test]
    fn selections_shown_together_wait_for_nothing() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        assert_eq!(p.push(1, 4, t0, false, NORMAL, EACH), [1]);
        for (item, impulse) in [(2, 4), (3, 4), (4, 5)] {
            assert!(p.push(item, impulse, t0, false, NORMAL, EACH).is_empty());
        }
        p.together(4);
        p.hold(t0 + ms(5000));
        assert_eq!(p.due(t0 + ms(16), NORMAL, EACH), [2, 3]);
        assert!(p.due(t0 + ms(4900), NORMAL, EACH).is_empty());
        assert_eq!(p.due(t0 + ms(5100), NORMAL, EACH), [4]);

        // And where each turn is confirmed.
        let mut p = Pacer::default();
        for (item, impulse) in [(1, 4), (2, 4), (3, 5)] {
            p.wait(item, impulse);
        }
        assert_eq!(p.one(t0, NORMAL), Some(1));
        p.together(4);
        p.hold(t0 + ms(5000));
        assert_eq!(p.one(t0 + ms(16), NORMAL), Some(2));
        assert_eq!(p.one(t0 + ms(32), NORMAL), None);
    }

    #[test]
    fn one_alone_is_shown_at_once_and_the_rest_in_order_at_their_gaps() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        assert_eq!(
            p.push(1, 1, t0, false, NORMAL, WHOLE),
            [1],
            "alone: at once"
        );
        assert!(p.push(2, 2, t0, false, NORMAL, WHOLE).is_empty());
        assert!(p.push(3, 2, t0, false, NORMAL, WHOLE).is_empty());
        assert!(p.push(4, 3, t0, false, NORMAL, WHOLE).is_empty());
        assert!(p.due(t0 + ms(799), NORMAL, WHOLE).is_empty());
        assert_eq!(
            p.due(t0 + ms(800), NORMAL, WHOLE),
            [2],
            "another impulse: 800 ms"
        );
        assert!(p.due(t0 + ms(1099), NORMAL, WHOLE).is_empty());
        assert_eq!(
            p.due(t0 + ms(1100), NORMAL, WHOLE),
            [3],
            "the same impulse: 300 ms"
        );
        assert_eq!(p.due(t0 + ms(1900), NORMAL, WHOLE), [4]);
        assert_eq!(p.waiting(), 0);
        // Later than a gap: at once.
        assert_eq!(p.push(5, 4, t0 + ms(9000), false, NORMAL, WHOLE), [5]);
    }

    #[test]
    fn the_players_own_move_is_shown_at_once_with_what_waits_ahead_of_it() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        p.push(1, 1, t0, false, NORMAL, WHOLE);
        assert!(p.push(2, 2, t0, false, NORMAL, WHOLE).is_empty());
        assert_eq!(p.push(3, 3, t0, true, NORMAL, WHOLE), [2, 3]);
    }

    #[test]
    fn a_catch_up_is_held_to_the_cap_and_tiny_shares_show_the_rest() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        p.push(0, 0, t0, false, SLOW, Cap::Whole(TIMED_CAP));
        for i in 1..=6 {
            p.push(i, i, t0, false, SLOW, Cap::Whole(TIMED_CAP));
        }
        // Six at 1500 ms would take 9 s: within 3 s, all are shown.
        let mut shown = vec![0];
        let mut at = t0;
        while at <= t0 + TIMED_CAP {
            shown.extend(p.due(at, SLOW, Cap::Whole(TIMED_CAP)));
            at += ms(10);
        }
        assert_eq!(shown, [0, 1, 2, 3, 4, 5, 6]);

        // Shares under 100 ms: the rest at once.
        let mut p = Pacer::default();
        p.push(0, 0, t0, false, SLOW, Cap::Whole(ms(250)));
        let mut out = Vec::new();
        for i in 1..=3 {
            out.extend(p.push(i, i, t0, false, SLOW, Cap::Whole(ms(250))));
        }
        assert_eq!(
            out,
            [1, 2, 3],
            "250 ms among three is too little to show each"
        );
    }

    #[test]
    fn a_flush_empties_it_and_no_pace_shows_each_as_it_comes() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        p.push(1, 1, t0, false, NORMAL, WHOLE);
        p.push(2, 2, t0, false, NORMAL, WHOLE);
        p.push(3, 3, t0, false, NORMAL, WHOLE);
        assert_eq!(p.flush(t0), [2, 3], "a click, a reload, a state event");
        assert_eq!(p.waiting(), 0);
        let mut off = Pacer::default();
        assert_eq!(off.push(1, 1, t0, false, None, WHOLE), [1]);
        assert_eq!(off.push(2, 2, t0, false, None, WHOLE), [2]);
    }

    #[test]
    fn each_turn_has_its_own_time_where_the_clock_waits() {
        let t0 = Instant::now();
        // Seven turns of a selection each, at Slow: 1.5 s apart, far past one cap in all.
        let mut p = Pacer::default();
        let mut shown = p.push(0, 0, t0, false, SLOW, EACH);
        for i in 1..=6 {
            shown.extend(p.push(i, i, t0, false, SLOW, EACH));
        }
        let mut at = t0;
        let mut when = vec![];
        while p.waiting() > 0 {
            at += ms(10);
            for item in p.due(at, SLOW, EACH) {
                when.push((item, (at - t0).as_millis()));
            }
        }
        assert_eq!(shown, [0]);
        assert_eq!(
            when,
            (1..=6).map(|i| (i, 1500 * i as u128)).collect::<Vec<_>>(),
            "every turn its whole gap"
        );

        // The selections of one turn share the cap: twenty at 500 ms would take 10 s.
        let mut p = Pacer::default();
        p.push(0, 0, t0, false, SLOW, EACH);
        for i in 1..=20 {
            p.push(i, 1, t0, false, SLOW, EACH);
        }
        p.push(21, 2, t0, false, SLOW, EACH);
        let mut at = t0;
        let mut first_of_next = None;
        while p.waiting() > 0 {
            at += ms(10);
            if p.due(at, SLOW, EACH).contains(&21) {
                first_of_next = Some(at - t0);
            }
        }
        let next = first_of_next.unwrap();
        assert!(
            next > CAP && next <= ms(1500) + CAP + ms(1500) + ms(30),
            "the turn's gap, its selections within its cap, then the next turn's gap: {next:?}"
        );
    }

    #[test]
    fn what_the_table_shows_holds_the_next_move_back_within_bounds() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        assert_eq!(p.push(1, 1, t0, false, NORMAL, EACH), [1]);
        // A battle's parts to step through: 3 s.
        p.hold(t0 + ms(3000));
        assert!(p.push(2, 2, t0 + ms(100), false, NORMAL, EACH).is_empty());
        assert!(p.due(t0 + ms(2999), NORMAL, EACH).is_empty());
        assert_eq!(p.due(t0 + ms(3000), NORMAL, EACH), [2]);
        // A hold before the move shown last has no say over the next.
        assert!(p.push(3, 3, t0 + ms(3000), false, NORMAL, EACH).is_empty());
        assert_eq!(p.due(t0 + ms(3800), NORMAL, EACH), [3]);
        // Never longer than the most.
        p.hold(t0 + ms(60_000));
        p.push(4, 4, t0 + ms(3800), false, NORMAL, EACH);
        assert!(
            p.due(t0 + ms(3800) + MOST_HOLD - ms(1), NORMAL, EACH)
                .is_empty()
        );
        assert_eq!(p.due(t0 + ms(3800) + MOST_HOLD, NORMAL, EACH), [4]);
        // Where the clock does not wait, the whole cap still bounds it.
        let mut p = Pacer::default();
        p.push(1, 1, t0, false, NORMAL, Cap::Whole(TIMED_CAP));
        p.hold(t0 + ms(6000));
        p.push(2, 2, t0, false, NORMAL, Cap::Whole(TIMED_CAP));
        assert_eq!(p.due(t0 + TIMED_CAP, NORMAL, Cap::Whole(TIMED_CAP)), [2]);
        // A player's own move waits for nothing.
        let mut p = Pacer::default();
        p.push(1, 1, t0, false, NORMAL, EACH);
        p.hold(t0 + ms(5000));
        assert_eq!(p.push(2, 2, t0, true, NORMAL, EACH), [2]);
    }

    #[test]
    fn a_pace_is_kept_by_its_word_and_goes_round() {
        for p in [Pace::Off, Pace::Fast, Pace::Normal, Pace::Slow] {
            assert_eq!(Pace::from_word(Some(p.word())), p);
        }
        assert_eq!(Pace::from_word(None), Pace::Normal);
        assert_eq!(Pace::from_word(Some("warp")), Pace::Normal);
        assert_eq!(Pace::Slow.next(), Pace::Off);
        assert_eq!(Pace::Off.dwell(), 0.0, "at once holds nothing back");
        assert!(Pace::Fast.dwell() < Pace::Normal.dwell());
        assert!(Pace::Normal.dwell() < Pace::Slow.dwell());
    }

    #[test]
    fn where_turns_are_confirmed_moves_are_shown_one_at_a_time() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        for (item, impulse) in [("a1", 1), ("a2", 1), ("b1", 2)] {
            p.wait(item, impulse);
        }
        p.wait_behind("over");
        assert_eq!(p.one(t0, Pace::Normal.gaps()), Some("a1"));
        assert_eq!(p.one(t0, Pace::Normal.gaps()), None, "its gap first");
        assert_eq!(p.one(t0 + ms(300), Pace::Normal.gaps()), Some("a2"));
        // Held back while it is read, and at once with no gaps.
        p.hold(t0 + ms(2300));
        assert!(p.held(t0 + ms(2000)) && !p.held(t0 + ms(2400)));
        assert_eq!(p.one(t0 + ms(2000), Pace::Normal.gaps()), None);
        // Confirmed a long time after: its gap is from then.
        p.restart(t0 + ms(60_000));
        assert_eq!(p.one(t0 + ms(60_500), Pace::Normal.gaps()), None);
        assert_eq!(p.one(t0 + ms(60_800), Pace::Normal.gaps()), Some("b1"));
        assert_eq!(p.one(t0 + ms(60_800), None), Some("over"));
        assert_eq!(p.one(t0 + ms(60_800), None), None);
    }
}
