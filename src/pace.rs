//! How fast moves that arrive together are shown (Bingle's ADR 0178). The server sends each
//! selection as it is played, and bots answer at once, so several often arrive together; they
//! are held back here and shown one at a time, at the pace the player chose (*Move pace* in
//! *Settings*), with the same values as Bingle's page (its `docs/ui.md`, *How fast moves are
//! shown*).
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

/// The longest a catch-up lasts, from the first move that waits until none does.
pub const CAP: Duration = Duration::from_millis(5000);
/// The same in a game whose clock does not wait for the board (timed, or real time).
pub const TIMED_CAP: Duration = Duration::from_millis(3000);
/// A share of the cap shorter than this shows the rest at once.
pub const LEAST_SHARE: Duration = Duration::from_millis(100);

/// The moves waiting to be shown, each with the impulse it is part of.
#[derive(Debug)]
pub struct Pacer<T> {
    waiting: VecDeque<(T, u64)>,
    /// When the last was shown, and its impulse.
    last: Option<(Instant, u64)>,
    /// When the catch-up began: the first move that had to wait.
    start: Option<Instant>,
}

impl<T> Default for Pacer<T> {
    fn default() -> Self {
        Pacer {
            waiting: VecDeque::new(),
            last: None,
            start: None,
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
        cap: Duration,
    ) -> Vec<T> {
        self.waiting.push_back((item, impulse));
        if now || gaps.is_none() {
            return self.flush_at(at);
        }
        self.due(at, gaps, cap)
    }

    /// What is due at `at`: each move one gap after the one before it was shown, the impulse gap
    /// when it starts another impulse and the selection gap when it goes on with the one shown,
    /// within the cap, shared among those that wait.
    pub fn due(
        &mut self,
        at: Instant,
        gaps: Option<(Duration, Duration)>,
        cap: Duration,
    ) -> Vec<T> {
        let Some((impulse_gap, selection_gap)) = gaps else {
            return self.flush_at(at);
        };
        let mut out = Vec::new();
        while let Some((_, impulse)) = self.waiting.front() {
            let Some((shown_at, shown_impulse)) = self.last else {
                out.push(self.show(at));
                continue;
            };
            let mut gap = if *impulse == shown_impulse {
                selection_gap
            } else {
                impulse_gap
            };
            if let Some(start) = self.start {
                let left = (start + cap).saturating_duration_since(shown_at);
                let share = left / self.waiting.len() as u32;
                if share < LEAST_SHARE {
                    out.extend(self.flush_at(at));
                    return out;
                }
                gap = gap.min(share);
            }
            if at < shown_at + gap {
                self.start.get_or_insert(at);
                return out;
            }
            out.push(self.show(at));
        }
        out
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

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn one_alone_is_shown_at_once_and_the_rest_in_order_at_their_gaps() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        assert_eq!(p.push(1, 1, t0, false, NORMAL, CAP), [1], "alone: at once");
        assert!(p.push(2, 2, t0, false, NORMAL, CAP).is_empty());
        assert!(p.push(3, 2, t0, false, NORMAL, CAP).is_empty());
        assert!(p.push(4, 3, t0, false, NORMAL, CAP).is_empty());
        assert!(p.due(t0 + ms(799), NORMAL, CAP).is_empty());
        assert_eq!(
            p.due(t0 + ms(800), NORMAL, CAP),
            [2],
            "another impulse: 800 ms"
        );
        assert!(p.due(t0 + ms(1099), NORMAL, CAP).is_empty());
        assert_eq!(
            p.due(t0 + ms(1100), NORMAL, CAP),
            [3],
            "the same impulse: 300 ms"
        );
        assert_eq!(p.due(t0 + ms(1900), NORMAL, CAP), [4]);
        assert_eq!(p.waiting(), 0);
        // Later than a gap: at once.
        assert_eq!(p.push(5, 4, t0 + ms(9000), false, NORMAL, CAP), [5]);
    }

    #[test]
    fn the_players_own_move_is_shown_at_once_with_what_waits_ahead_of_it() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        p.push(1, 1, t0, false, NORMAL, CAP);
        assert!(p.push(2, 2, t0, false, NORMAL, CAP).is_empty());
        assert_eq!(p.push(3, 3, t0, true, NORMAL, CAP), [2, 3]);
    }

    #[test]
    fn a_catch_up_is_held_to_the_cap_and_tiny_shares_show_the_rest() {
        let t0 = Instant::now();
        let mut p = Pacer::default();
        p.push(0, 0, t0, false, SLOW, TIMED_CAP);
        for i in 1..=6 {
            p.push(i, i, t0, false, SLOW, TIMED_CAP);
        }
        // Six at 1500 ms would take 9 s: within 3 s, all are shown.
        let mut shown = vec![0];
        let mut at = t0;
        while at <= t0 + TIMED_CAP {
            shown.extend(p.due(at, SLOW, TIMED_CAP));
            at += ms(10);
        }
        assert_eq!(shown, [0, 1, 2, 3, 4, 5, 6]);

        // Shares under 100 ms: the rest at once.
        let mut p = Pacer::default();
        p.push(0, 0, t0, false, SLOW, ms(250));
        let mut out = Vec::new();
        for i in 1..=3 {
            out.extend(p.push(i, i, t0, false, SLOW, ms(250)));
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
        p.push(1, 1, t0, false, NORMAL, CAP);
        p.push(2, 2, t0, false, NORMAL, CAP);
        p.push(3, 3, t0, false, NORMAL, CAP);
        assert_eq!(p.flush(t0), [2, 3], "a click, a reload, a state event");
        assert_eq!(p.waiting(), 0);
        let mut off = Pacer::default();
        assert_eq!(off.push(1, 1, t0, false, None, CAP), [1]);
        assert_eq!(off.push(2, 2, t0, false, None, CAP), [2]);
    }

    #[test]
    fn a_pace_is_kept_by_its_word_and_goes_round() {
        for p in [Pace::Off, Pace::Fast, Pace::Normal, Pace::Slow] {
            assert_eq!(Pace::from_word(Some(p.word())), p);
        }
        assert_eq!(Pace::from_word(None), Pace::Normal);
        assert_eq!(Pace::from_word(Some("warp")), Pace::Normal);
        assert_eq!(Pace::Slow.next(), Pace::Off);
    }
}
