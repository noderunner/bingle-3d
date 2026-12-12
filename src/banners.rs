//! Banners over the table: as the turn passes to another seat, one fades in at the top of the
//! window with the seat's label beside its paint ("Your turn" where it is the player's seat),
//! holds, and fades out; and as the round's phase changes, a larger one says the phase in the
//! look's words, and the round, before the turn's when both change at once.
//!
//! A banner tells of a change the table *shows*: what `net::release_moves` lets through at the
//! move pace (`pace.rs`), not what arrives; never while an earlier position is shown (*Show
//! again*, the history), and never when the table was read rather than told by a move (opened,
//! read again, changed otherwise). While moves wait to be shown, the turn's banner waits for the
//! last of them: a catch-up shows one banner, for the seat it ends on. A table of one seat, or
//! one where this client holds several, has no turn banners (the turn would change at every
//! move), but its phase's.
//!
//! The phase is the look's to name (`[banner]`: the view's key that says it, the one that counts
//! the rounds, and the words for each phase); a game whose look names none has turn banners only.
//!
//! A new banner replaces one still showing, from as far as that one had faded in. *Settings*
//! turns them off (`BannersOn`, `banners` in `config.toml`; on in a run a script limits). Only
//! words: the wheel and clicks pass through to the table. In a headset the banner hangs over the
//! far side of the table on a panel of its own (`vr_panels.rs`).
//!
//! [`Watcher`], [`Fade`], [`alpha`] and [`glance`] have no Bevy systems in them.

use std::collections::VecDeque;

use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::appearance::{Appearances, BannerLook};
use crate::browser::{colors, seat_dot};
use crate::fonts::UiFonts;
use crate::net::{Paced, WatchStatus};
use crate::table::Table;

/// How long a banner takes to fade in, in seconds.
pub const FADE_IN: f32 = 0.25;
/// How long a turn's banner holds, fully shown.
pub const HOLD: f32 = 1.5;
/// How long a phase's banner holds: it says more, and less often.
pub const PHASE_HOLD: f32 = 2.0;
/// How long a banner takes to fade out.
pub const FADE_OUT: f32 = 0.5;
/// How far below the window's top a banner stands, in pixels: clear of the game's panel on the
/// left and of the column on the right, and of the board's middle.
pub const TOP: f32 = 18.0;

pub struct BannersPlugin {
    /// A run a script limits (`--frames`, `--screenshot`): banners show, whatever is kept.
    pub limited: bool,
}

impl Plugin for BannersPlugin {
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
            .add_systems(Startup, spawn_root)
            .add_systems(Update, (notice, draw, fade).chain());
    }
}

/// What `config.toml` keeps (`banners`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct Kept(pub Option<bool>);

/// Whether banners fade in over the table: what *Settings* changes.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BannersOn(pub bool);

/// The run's choice: on in a run a script limits, else as kept, else on.
pub fn chosen(limited: bool, kept: Option<bool>) -> bool {
    limited || kept.unwrap_or(true)
}

/// Whether a banner is showing now: its panel in a headset is shown only then.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BannerShowing(pub bool);

/// The node banners are drawn in: a window UI root across the top.
#[derive(Component)]
pub struct BannerRoot;

/// What a banner tells of.
#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    /// The turn passed to this seat.
    Turn(u32),
    /// The round's phase changed: the look's words for it, and the round, if counted.
    Phase { words: String, round: Option<i64> },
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

/// What the table shows that a banner tells of: the seat on impulse, and the phase where the
/// look names it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Glance {
    pub seat: Option<u32>,
    pub phase: Option<Phase>,
}

/// The table as the watcher sees it in a frame.
#[derive(Debug, Clone, Default)]
pub struct Sight {
    /// The watch, by its number (`WatchStatus::id`).
    pub watch: u64,
    /// The move event the position shown was told by (`Table::played`'s), or none where it was
    /// read rather than told.
    pub told: Option<u64>,
    pub glance: Glance,
    /// Nothing is told now: an earlier position is shown, or the game is not being played.
    pub quiet: bool,
    /// Whether the table has turn banners at all.
    pub turns: bool,
    /// Moves wait to be shown (`pace.rs`): the turn's banner waits for the last.
    pub waiting: bool,
}

/// What the table last showed, to tell a change seen from one read: the watch, the move event
/// its position was told by, the last seat the turn was seen passing to, and the phase.
#[derive(Resource, Debug, Default)]
pub struct Watcher {
    watch: Option<u64>,
    told: Option<u64>,
    seat: Option<u32>,
    phase: Option<Phase>,
}

impl Watcher {
    /// Looks at the table, and says what changed that a banner tells of, the phase first. Only a
    /// change the table was told by a move: a watch begun, a table read again, or the first sight
    /// after a quiet time, is taken as it is.
    pub fn look(&mut self, sight: Sight) -> Vec<Says> {
        if sight.quiet {
            self.watch = None;
            return Vec::new();
        }
        let glance = sight.glance;
        let fresh = self.watch != Some(sight.watch);
        if fresh || sight.told.is_none() {
            self.watch = Some(sight.watch);
            self.told = sight.told;
            self.seat = if fresh {
                glance.seat
            } else {
                glance.seat.or(self.seat)
            };
            self.phase = glance.phase;
            return Vec::new();
        }
        self.told = sight.told;
        let mut out = Vec::new();
        if glance.phase != self.phase {
            if let Some(Phase {
                words: Some(words),
                round,
                ..
            }) = &glance.phase
            {
                out.push(Says::Phase {
                    words: words.clone(),
                    round: *round,
                });
            }
            self.phase = glance.phase;
        }
        if let Some(seat) = glance.seat
            && self.seat != Some(seat)
            && !(sight.turns && sight.waiting)
        {
            if sight.turns {
                out.push(Says::Turn(seat));
            }
            self.seat = Some(seat);
        }
        out
    }

    /// Forgets the table: the next is taken as it is.
    pub fn forget(&mut self) {
        self.watch = None;
    }
}

/// What the table shows that a banner tells of, with the game's look (`[banner]`).
pub fn glance(table: &Table, look: Option<&BannerLook>) -> Glance {
    let view = &table.state.state.ext["view"];
    let phase = look.and_then(|look| {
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
    });
    Glance {
        seat: table.state.impulse_seat,
        phase,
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

/// A banner as it is drawn: a line over its words (the round), its words, a line under them
/// (who sits at the seat), the paints beside the words, and whether it is a phase's, larger.
#[derive(Debug, Clone, PartialEq)]
pub struct Banner {
    pub over: Option<String>,
    pub words: String,
    pub under: Option<String>,
    pub paints: Vec<Color>,
    pub large: bool,
}

/// What a banner says, in words and paints, at this table.
pub fn banner(says: &Says, table: &Table, appearances: Option<&Appearances>) -> Banner {
    match says {
        Says::Turn(seat) => {
            let yours = table.game.seats.iter().any(|s| s.seat == *seat && s.yours);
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
            let (words, under) = if yours {
                ("Your turn".to_string(), Some(label))
            } else {
                let under = (player != label).then_some(player);
                (label, under)
            };
            Banner {
                over: None,
                words,
                under,
                paints,
                large: false,
            }
        }
        Says::Phase { words, round } => Banner {
            over: round.map(|r| format!("Round {r}")),
            words: words.clone(),
            under: None,
            paints: Vec::new(),
            large: true,
        },
    }
}

/// How long a banner of this kind holds.
fn hold(says: &Says) -> f32 {
    match says {
        Says::Turn(_) => HOLD,
        Says::Phase { .. } => PHASE_HOLD,
    }
}

/// The banners showing and to come, and the last one drawn.
#[derive(Resource, Default)]
struct Shown {
    fade: Fade<Banner>,
    drawn: u64,
}

/// The colors something was made with: its background, its text's and its border's.
type Made = (Option<Color>, Option<Color>, Option<BorderColor>);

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

/// Looks at the table, and shows a banner for what changed.
fn notice(
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    paced: Option<Res<Paced>>,
    on: Res<BannersOn>,
    mut watcher: ResMut<Watcher>,
    mut shown: ResMut<Shown>,
) {
    let Some(table) = watch.table.as_ref() else {
        watcher.forget();
        shown.fade.clear();
        return;
    };
    let appearances = appearances.as_deref();
    let look = appearances
        .and_then(|a| a.for_game(&table.info.id))
        .and_then(|a| a.banner.as_ref());
    let says = watcher.look(Sight {
        watch: watch.id(),
        told: table.played.as_ref().map(|(seq, _)| *seq),
        glance: glance(table, look),
        quiet: table.again.is_some() || table.state.status != "active",
        turns: turns_at(table),
        waiting: paced.is_some_and(|p| p.waiting() > 0),
    });
    if on.0 && !says.is_empty() {
        shown.fade.show(
            says.iter()
                .map(|s| (banner(s, table, appearances), hold(s)))
                .collect(),
        );
    }
}

/// Draws the banner showing, made again when a new one begins.
fn draw(
    mut commands: Commands,
    time: Res<Time>,
    fonts: Res<UiFonts>,
    on: Res<BannersOn>,
    mut shown: ResMut<Shown>,
    mut showing: ResMut<BannerShowing>,
    root: Single<(Entity, &mut Node), With<BannerRoot>>,
) {
    if !on.0 {
        shown.fade.clear();
    }
    let (root, mut node) = root.into_inner();
    let now = shown.fade.step(time.delta_secs()).map(|(b, _)| b.clone());
    let display = if now.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    showing.set_if_neq(BannerShowing(now.is_some()));
    let Some(banner) = now else {
        return;
    };
    let begun = shown.fade.begun();
    if shown.drawn == begun {
        return;
    }
    shown.drawn = begun;
    commands
        .entity(root)
        .despawn_related::<Children>()
        .with_children(|root| plate(root, &fonts, &banner));
}

/// A banner's plate: a dark panel, its edge underneath in the seat's paint, and its lines.
fn plate(root: &mut ChildSpawnerCommands, f: &UiFonts, banner: &Banner) {
    let edge = banner
        .paints
        .first()
        .copied()
        .unwrap_or(colors::BORDER_HOVER);
    let (size, pad) = if banner.large {
        (34.0, UiRect::axes(px(44), px(12)))
    } else {
        (26.0, UiRect::axes(px(30), px(9)))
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
    });
}

/// Fades what the banner showing is made of.
fn fade(mut shown: ResMut<Shown>, mut parts: Query<FadedParts>) {
    let Some((_, a)) = shown.fade.step(0.0) else {
        return;
    };
    let faded = |c: Color| c.with_alpha(c.alpha() * a);
    for (mut base, background, text, border) in &mut parts {
        let (b, t, e) = *base.0.get_or_insert_with(|| {
            (
                background.as_deref().map(|b| b.0),
                text.as_deref().map(|t| t.0),
                border.as_deref().copied(),
            )
        });
        if let (Some(mut background), Some(b)) = (background, b) {
            background.0 = faded(b);
        }
        if let (Some(mut text), Some(t)) = (text, t) {
            text.0 = faded(t);
        }
        if let (Some(mut border), Some(e)) = (border, e) {
            *border = BorderColor {
                top: faded(e.top),
                right: faded(e.right),
                bottom: faded(e.bottom),
                left: faded(e.left),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::{Event, GameState, Played, SeatDef};
    use crate::net::tests::opened;

    fn phase(value: &str, round: i64, words: Option<&str>) -> Option<Phase> {
        Some(Phase {
            value: value.into(),
            round: Some(round),
            words: words.map(str::to_string),
        })
    }

    fn sight(told: Option<u64>, seat: u32, phase: Option<Phase>) -> Sight {
        Sight {
            watch: 1,
            told,
            glance: Glance {
                seat: Some(seat),
                phase,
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
    fn a_catch_up_tells_the_seat_it_ends_on_once() {
        let mut w = Watcher::default();
        w.look(sight(None, 1, None));
        let waiting = |told, seat| Sight {
            waiting: true,
            ..sight(Some(told), seat, None)
        };
        assert!(w.look(waiting(2, 2)).is_empty());
        assert!(w.look(waiting(3, 3)).is_empty());
        assert_eq!(w.look(sight(Some(4), 4, None)), vec![Says::Turn(4)]);
        // A catch-up that ends where it began tells nothing.
        assert!(w.look(waiting(5, 1)).is_empty());
        assert!(w.look(sight(Some(6), 4, None)).is_empty());
    }

    #[test]
    fn a_phase_is_told_before_the_turn_and_only_with_the_look_s_words() {
        let mut w = Watcher::default();
        w.look(sight(None, 1, phase("sow", 1, Some("Sowing"))));
        assert_eq!(
            w.look(sight(Some(2), 2, phase("reap", 1, Some("Reaping")))),
            vec![
                Says::Phase {
                    words: "Reaping".into(),
                    round: Some(1)
                },
                Says::Turn(2)
            ]
        );
        // The same phase of the next round is a change too.
        assert_eq!(
            w.look(sight(Some(3), 2, phase("reap", 2, Some("Reaping")))),
            vec![Says::Phase {
                words: "Reaping".into(),
                round: Some(2)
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
                words: "Sowing".into(),
                round: Some(3)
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
        let state = GameState {
            impulse_seat: Some(seat),
            move_seq: table.state.move_seq + 1,
            ..table.state.clone()
        };
        table.apply(&Event::Move {
            seq,
            state,
            by: None,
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
            .add_plugins(BannersPlugin { limited: false });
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
            vec!["Seat 1".to_string(), "Your turn".to_string()]
        );
        let mut pickable = app.world_mut().query::<(&Node, Option<&Pickable>)>();
        assert!(
            pickable
                .iter(app.world())
                .all(|(_, p)| p.is_some_and(|p| !p.should_block_lower && !p.is_hoverable)),
            "only words: the wheel and clicks go through"
        );
        // Turned off, it goes at once, and none shows.
        app.world_mut().resource_mut::<BannersOn>().0 = false;
        moved(watch(&mut app).table.as_mut().unwrap(), 5, 3);
        app.update();
        assert!(!app.world().resource::<BannerShowing>().0);
    }
}
