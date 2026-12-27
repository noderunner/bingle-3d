//! The words of a piece: what the server calls it and how it plays, on the card beside the
//! pointer (`words_card.rs`) once the pointer has rested half a second on a piece on the board,
//! or on the player's own supply, in a game where two kinds of piece or more have `rules`. The
//! web page's card says the same, in the same order (Bingle's `docs/ui.md`, *A piece's card*):
//! the label, the height of a stack (what is in it, when the pieces differ), the rules, and the
//! words of the position's tint.
//!
//! It says what is shown: the position the table draws (an earlier one, while the player looks
//! back), the piece on top as the viewer was sent it, and nothing of a position the move being
//! built has to do with, which is drawn as the move would leave it. Nor on a board of areas, or
//! where pieces gather as a crowd, which have no top. Never while a button is down (a drag, the
//! camera turned), and not again where a click was until the pointer has left it. Nothing in a
//! headset yet.
//!
//! [`on_board`], [`in_supply`] and [`Rested`] have no Bevy systems in them.

use std::time::Duration;

use bevy::math::Vec2;
use bevy::picking::pointer::{PointerAction, PointerId, PointerInput, PointerPressState};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::appearance::Appearances;
use crate::board::Supplies;
use crate::cursor::Under;
use crate::drag::Drag;
use crate::net::WatchStatus;
use crate::net::api::{GameInfo, PieceDef, PieceOnBoard, Position};
use crate::play::Spot;
use crate::table::Table;
use crate::vr_panels::InHeadset;
use crate::words_card::{Run, Say, Saying, Words};

pub struct PieceWordsPlugin;

impl Plugin for PieceWordsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Appearances>()
            .init_resource::<Under>()
            .init_resource::<Drag>()
            .init_resource::<Saying>()
            .add_message::<PointerInput>()
            .add_systems(Update, say.in_set(Say));
    }
}

/// How long the pointer rests on a piece before its words are shown.
pub const REST: Duration = Duration::from_millis(500);

/// A few words, and the color they name, if they name one.
pub type Named = (Option<String>, String);

/// What is said of a piece. Each word is the server's, but those that join them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    pub heading: Vec<Named>,
    pub rules: String,
    /// The position's tint, empty for none.
    pub tint: String,
}

/// The kind of piece `id`, when pieces have words wherever they are and it is one that has:
/// two kinds or more have rules, so the words tell them apart.
fn worded<'a>(info: &'a GameInfo, id: &str) -> Option<&'a PieceDef> {
    let mut kinds = info.pieces.iter().filter(|p| !p.rules.is_empty());
    let (first, second) = (kinds.next()?, kinds.next()?);
    [first, second]
        .into_iter()
        .chain(kinds)
        .find(|p| p.id == id)
}

/// What is said of the piece on top of what stands at `at`, when anything is.
pub fn on_board(info: &GameInfo, position: &Position, at: &str) -> Option<Said> {
    let stack = position.cells.get(at)?;
    let top = stack.last()?;
    let kind = worded(info, &top.piece)?;
    Some(Said {
        heading: heading(info, &kind.label, stack, top),
        rules: kind.rules.clone(),
        tint: tint(info, position, at).unwrap_or_default(),
    })
}

/// What is said of a supply's pieces of kind `id`, of which `left` are left.
pub fn in_supply(info: &GameInfo, id: &str, left: usize) -> Option<Said> {
    let kind = worded(info, id)?;
    Some(Said {
        heading: vec![(None, format!("{}: {left} left", kind.label))],
        rules: kind.rules.clone(),
        tint: String::new(),
    })
}

/// The label; with how many, where several alike stand there; with each, from the bottom,
/// where they differ.
fn heading(info: &GameInfo, label: &str, stack: &[PieceOnBoard], top: &PieceOnBoard) -> Vec<Named> {
    if stack.len() == 1 {
        return vec![(None, label.to_string())];
    }
    let n = stack.len();
    if stack.iter().all(|p| p == top) {
        return vec![(None, format!("{label} × {n}"))];
    }
    let mut out = vec![(None, format!("{label} · stack of {n} (bottom to top):"))];
    out.extend(stack.iter().enumerate().map(|(i, p)| {
        let kind = info.pieces.iter().find(|k| k.id == p.piece);
        let kind = kind.map_or(p.piece.clone(), |k| k.label.to_lowercase());
        let comma = if i + 1 < n { "," } else { "" };
        (Some(p.color.clone()), format!("{} {kind}{comma}", p.color))
    }));
    out
}

/// The words of the tint at `at`, as the game's legend says them. A `zone` is the board's own
/// layout, which says nothing of the piece on it (the page leaves it out too).
fn tint(info: &GameInfo, position: &Position, at: &str) -> Option<String> {
    let key = position.tint_at(at)?;
    if key.starts_with("zone") {
        return None;
    }
    let tint = info.display.as_ref()?.tints.get(key)?;
    Some(if tint.text.is_empty() {
        tint.label.clone()
    } else {
        format!("{}: {}", tint.label, tint.text)
    })
}

/// What the pointer may rest on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum On {
    /// What stands at a position.
    Spot(String),
    /// The player's own supply, by its color and its pool.
    Supply(String),
}

/// How long the pointer has been where it is.
#[derive(Debug, Default)]
pub struct Rested {
    on: Option<On>,
    at: Vec2,
    still: Duration,
    open: bool,
    /// Where a button was last down: quiet until the pointer has left it.
    quiet: Option<On>,
}

impl Rested {
    /// A frame: the pointer `at` a place in the window, over `on`, a button of it `pressed`,
    /// and the time since the last. Whether the words of what it is over are shown: once it
    /// has rested there, and then until it leaves or a button is pressed.
    pub fn step(&mut self, on: Option<On>, at: Vec2, pressed: bool, passed: Duration) -> bool {
        if self.on != on || pressed {
            self.open = false;
        }
        if self.on != on || self.at != at || pressed {
            self.still = Duration::ZERO;
        } else {
            self.still += passed;
        }
        if pressed {
            self.quiet.clone_from(&on);
        } else if self.quiet != on && self.at != at {
            // It left; what comes under a still pointer (the move shown) is not leaving.
            self.quiet = None;
        }
        self.on = on;
        self.at = at;
        self.open |= self.still >= REST && self.on.is_some() && self.quiet.is_none();
        self.open
    }
}

/// What the pointer is over, and its words, if it has any.
fn found(
    under: &Under,
    watch: &WatchStatus,
    appearances: &Appearances,
    spots: &Query<&Spot>,
    supplies: &Supplies,
) -> (Option<On>, Option<Said>) {
    let Some(table) = watch.table.as_ref().filter(|_| !under.ui) else {
        return (None, None);
    };
    let found = under.chain.iter().find_map(|e| {
        if let Ok(spot) = spots.get(*e) {
            let said = at_spot(table, watch, appearances, &spot.0);
            return Some((On::Spot(spot.0.clone()), said));
        }
        let (source, kind, left) = supplies.of(table, *e)?;
        Some((On::Supply(source), in_supply(&table.info, &kind, left)))
    });
    found.map_or((None, None), |(on, said)| (Some(on), said))
}

fn at_spot(
    table: &Table,
    watch: &WatchStatus,
    appearances: &Appearances,
    at: &str,
) -> Option<Said> {
    let board = appearances.for_game(&table.info.id).map(|look| &look.board);
    if board.is_some_and(|b| b.areas().is_some() || b.crowd().is_some()) {
        return None;
    }
    // The position drawn, also while looking back, when no move is being built.
    let position = &table.state.state;
    let turn = watch.turn.as_ref().filter(|_| table.again.is_none());
    if let Some(turn) = turn {
        let previewed = turn
            .preview()
            .is_some_and(|p| p.cells.get(at) != position.cells.get(at));
        if previewed || turn.concerns(at) {
            return None;
        }
    }
    on_board(&table.info, position, at)
}

/// The words with each color's dot: the paint of the seat that plays it, or of nobody's.
fn painted(table: &Table, appearances: &Appearances, said: Said) -> Words {
    let paint = |color: &str| {
        let seats = &table.info.seats;
        let seat = seats.iter().find(|s| s.played().any(|c| c == color));
        appearances.seat_paint(&table.info.id, color, seat.map_or(0, |s| s.seat))
    };
    Words {
        heading: said
            .heading
            .into_iter()
            .map(|(color, words)| Run {
                dot: color.as_deref().map(paint),
                words,
            })
            .collect(),
        meaning: said.rules,
        note: said.tint,
        over: None,
        order: Vec::new(),
    }
}

/// Says the words of the piece the pointer rests on.
#[allow(clippy::too_many_arguments)]
fn say(
    (under, drag, time): (Res<Under>, Res<Drag>, Res<Time<Real>>),
    (watch, appearances): (Res<WatchStatus>, Res<Appearances>),
    headset: Option<Res<InHeadset>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    pointers: Query<(&PointerId, &PointerPressState)>,
    mut inputs: MessageReader<PointerInput>,
    spots: Query<&Spot>,
    supplies: Supplies,
    mut rested: Local<Rested>,
    mut saying: ResMut<Saying>,
) {
    let pointer = windows
        .single()
        .ok()
        .and_then(Window::cursor_position)
        .filter(|_| !headset.is_some_and(|h| h.0));
    let (on, said) = match pointer {
        Some(_) => found(&under, &watch, &appearances, &spots, &supplies),
        None => (None, None),
    };
    // A quick click goes down and up within a frame, and is only among what came.
    let clicked = inputs
        .read()
        .any(|i| i.pointer_id == PointerId::Mouse && matches!(i.action, PointerAction::Press(_)));
    let pressed = clicked
        || drag.pressed()
        || pointers
            .iter()
            .any(|(id, press)| *id == PointerId::Mouse && press.is_any_pressed());
    let open = rested.step(on, pointer.unwrap_or_default(), pressed, time.delta());
    if let (true, Some(said), Some(table)) = (open, said, &watch.table) {
        saying.0 = Some(painted(table, &appearances, said));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::Gesture;
    use crate::play::{Stage, Turn};
    use serde_json::json;

    fn info() -> serde_json::Value {
        json!({
            "id": "made-up", "name": "A game",
            "seats": [{"seat": 1, "color": "red", "label": "Red"},
                      {"seat": 2, "color": "blue", "label": "Blue"}],
            "board": {"kind": "grid", "positions": [{"id": "a1", "x": 0, "y": 0}]},
            "pieces": [{"type": "ember", "label": "Ember", "pool": "ember", "rules": "Leaps."},
                       {"type": "drop", "label": "Drop", "pool": "drop", "rules": "Puts out."},
                       {"type": "post", "label": "Post", "pool": "post"}],
            "display": {"tints": {"shut": {"label": "Shut in", "text": "No way out."},
                                  "dark": {"label": "Dark"},
                                  "zone-a": {"label": "Zone"}}}
        })
    }

    fn read(json: serde_json::Value) -> GameInfo {
        serde_json::from_value(json).unwrap()
    }

    fn position() -> Position {
        let p = |piece: &str, color: &str| json!({"piece": piece, "color": color});
        serde_json::from_value(json!({
            "cells": {"a1": [p("ember", "red"), p("ember", "red")],
                      "a2": [p("drop", "blue"), p("ember", "red")],
                      "a3": [p("post", "red")], "a4": [p("drop", "blue")], "a5": [],
                      "a6": [p("ember", "red"), p("post", "blue")],
                      "a7": [p("ember", "blue"), p("ember", "red")], "a8": [p("drop", "red")],
                      "a9": [p("drop", "red")]},
            "ext": {"view": {"tints": {"a4": "shut", "a8": "dark", "a1": "zone-a", "a9": "?"}}}
        }))
        .unwrap()
    }

    fn words(at: &str) -> Option<(String, String, String)> {
        on_board(&read(info()), &position(), at).map(|s| {
            let heading: Vec<String> = s.heading.into_iter().map(|(_, w)| w).collect();
            (heading.join(" "), s.rules, s.tint)
        })
    }

    fn some(heading: &str, rules: &str, tint: &str) -> Option<(String, String, String)> {
        Some((heading.into(), rules.into(), tint.into()))
    }

    #[test]
    fn the_piece_on_top_is_named_with_its_stack_its_rules_and_its_tint() {
        assert_eq!(words("a1"), some("Ember × 2", "Leaps.", ""), "no zone");
        let mixed = "Ember · stack of 2 (bottom to top): blue drop, red ember";
        assert_eq!(words("a2"), some(mixed, "Leaps.", ""));
        let mixed = "Ember · stack of 2 (bottom to top): blue ember, red ember";
        assert_eq!(words("a7"), some(mixed, "Leaps.", ""), "of two colors");
        let tinted = "Shut in: No way out.";
        assert_eq!(words("a4"), some("Drop", "Puts out.", tinted));
        assert_eq!(words("a8"), some("Drop", "Puts out.", "Dark"));
        assert_eq!(words("a9"), some("Drop", "Puts out.", ""), "no such key");
        // One with no rules says nothing, whatever it stands on; nor does an empty position.
        assert_eq!(words("a3"), None);
        assert_eq!(words("a6"), None);
        assert_eq!(words("a5"), None);
        assert_eq!(words("z9"), None);
        // Each piece of a stack that differs names its color, for its dot.
        let said = on_board(&read(info()), &position(), "a2").unwrap();
        let colors: Vec<_> = said.heading.iter().map(|(c, _)| c.as_deref()).collect();
        assert_eq!(colors, [None, Some("blue"), Some("red")]);
    }

    #[test]
    fn a_game_with_fewer_than_two_kinds_with_rules_says_nothing() {
        let mut one = info();
        one["pieces"][1]["rules"] = json!("");
        let one = read(one);
        assert_eq!(on_board(&one, &position(), "a1"), None);
        assert_eq!(in_supply(&one, "ember", 3), None);
        let mut none = info();
        none["pieces"] = json!(null);
        none["display"] = json!(null);
        assert_eq!(on_board(&read(none), &position(), "a1"), None);
    }

    #[test]
    fn a_supply_says_how_many_are_left() {
        let said = in_supply(&read(info()), "drop", 3).unwrap();
        assert_eq!(said.heading, [(None, "Drop: 3 left".to_string())]);
        assert_eq!((said.rules.as_str(), said.tint.as_str()), ("Puts out.", ""));
        assert_eq!(in_supply(&read(info()), "post", 3), None);
    }

    #[test]
    fn a_declared_games_tints_are_read_where_it_has_no_view() {
        let declared: Position =
            serde_json::from_value(json!({"cells": {}, "ext": {"tints": {"a1": "shut"}}})).unwrap();
        assert_eq!(declared.tint_at("a1"), Some("shut"));
        assert_eq!(declared.tint_at("a2"), None);
        let viewed: Position = serde_json::from_value(
            json!({"cells": {}, "ext": {"tints": {"a1": "shut"}, "view": {"tints": {"a2": "dark"}}}}),
        )
        .unwrap();
        assert_eq!(viewed.tint_at("a1"), None);
        assert_eq!(viewed.tint_at("a2"), Some("dark"));
    }

    #[test]
    fn the_pointer_rests_half_a_second_and_a_press_keeps_the_words_away_until_it_leaves() {
        let ms = Duration::from_millis;
        let on = |p: &str| Some(On::Spot(p.into()));
        let (here, there) = (Vec2::ZERO, Vec2::new(3.0, 0.0));
        let mut r = Rested::default();
        assert!(!r.step(on("a1"), here, false, ms(16)), "it just came");
        assert!(!r.step(on("a1"), here, false, ms(499)));
        assert!(!r.step(on("a1"), there, false, ms(16)), "it moved");
        assert!(!r.step(on("a1"), there, false, ms(499)));
        assert!(r.step(on("a1"), there, false, ms(1)));
        // Shown, it stays while the pointer is on the same thing.
        assert!(r.step(on("a1"), here, false, ms(16)));
        assert!(!r.step(on("a2"), here, false, ms(16)), "another");
        assert!(r.step(on("a2"), here, false, ms(500)));
        // A press ends it, and it stays away until the pointer has left and come back.
        assert!(!r.step(on("a2"), here, true, ms(16)));
        assert!(!r.step(on("a2"), here, false, ms(5000)));
        assert!(!r.step(on("a2"), there, false, ms(5000)));
        // What comes under it while it is still is not its leaving.
        assert!(!r.step(on("a1"), there, false, ms(16)));
        assert!(!r.step(on("a2"), there, false, ms(5000)));
        assert!(!r.step(None, here, false, ms(16)));
        assert!(!r.step(on("a2"), here, false, ms(16)));
        assert!(r.step(on("a2"), here, false, ms(500)));
        // While a button is down (a drag) nothing is shown, however long it rests, nor where
        // it is let go.
        assert!(!r.step(on("a1"), here, true, ms(5000)));
        assert!(!r.step(on("a1"), here, true, ms(5000)));
        assert!(!r.step(on("a1"), here, false, ms(5000)));
        assert!(!r.step(None, here, false, ms(5000)), "nothing is there");
    }

    // --- On the table ---

    #[derive(Resource, Default)]
    struct Shown(Option<Words>);

    fn table() -> Table {
        let state = json!({
            "state": {"cells": {"a1": [{"piece": "ember", "color": "red"}],
                                "a2": [{"piece": "drop", "color": "blue"}]}},
            "status": "active", "move_seq": 4, "impulse_seat": 1
        });
        let game = json!({"game_def_id": "made-up", "status": "active", "seats": [
            {"seat": 1, "color": "red", "name": "Ana", "yours": true},
            {"seat": 2, "color": "blue", "name": "Ben"}]});
        Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: read(info()),
            game: serde_json::from_value(game).unwrap(),
            state: serde_json::from_value(state).unwrap(),
            bots: vec![],
            factions: Default::default(),
        })
    }

    /// The pointer over `a1`, with the clock a tenth of a second a frame.
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(PieceWordsPlugin)
            .init_resource::<WatchStatus>()
            .init_resource::<Shown>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(100),
            ))
            .add_systems(
                Update,
                (|mut saying: ResMut<Saying>, mut shown: ResMut<Shown>| {
                    shown.0 = saying.0.take();
                })
                .after(Say),
            );
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(200.0, 100.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        let a1 = app.world_mut().spawn(Spot("a1".into())).id();
        // A part of it is what is hit.
        let part = app.world_mut().spawn(ChildOf(a1)).id();
        app.world_mut().resource_mut::<Under>().chain = vec![part, a1];
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table());
        (app, a1)
    }

    fn after(app: &mut App, frames: usize) -> Option<String> {
        for _ in 0..frames {
            app.update();
        }
        let shown = app.world().resource::<Shown>().0.as_ref()?;
        Some(shown.heading[0].words.clone())
    }

    #[test]
    fn the_words_are_of_the_piece_under_the_pointer_and_not_under_the_interface() {
        let (mut app, _) = app();
        assert_eq!(after(&mut app, 3), None, "it has not rested yet");
        assert_eq!(after(&mut app, 8).as_deref(), Some("Ember"));
        app.world_mut().resource_mut::<Under>().ui = true;
        assert_eq!(after(&mut app, 20), None);
        app.world_mut().resource_mut::<Under>().ui = false;
        assert_eq!(after(&mut app, 8).as_deref(), Some("Ember"));
        app.insert_resource(InHeadset(true));
        assert_eq!(after(&mut app, 20), None, "nor in a headset");
    }

    #[test]
    fn no_words_while_a_piece_is_dragged() {
        let (mut app, a1) = app();
        assert_eq!(after(&mut app, 8).as_deref(), Some("Ember"));
        app.world_mut().resource_mut::<Drag>().1 = Some(crate::drag::CardPress {
            pointer: PointerId::Mouse,
            entity: a1,
            zone: String::new(),
            from_top: None,
            before: None,
            left: true,
            carrying: true,
            grasped: false,
            play: None,
        });
        assert_eq!(after(&mut app, 20), None);
    }

    #[test]
    fn a_click_within_a_frame_ends_the_words() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::pointer::{Location, PointerButton};
        let (mut app, _) = app();
        assert_eq!(after(&mut app, 8).as_deref(), Some("Ember"));
        app.world_mut().write_message(PointerInput {
            pointer_id: PointerId::Mouse,
            location: Location {
                target: NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            },
            action: PointerAction::Press(PointerButton::Primary),
        });
        assert_eq!(after(&mut app, 20), None);
    }

    #[test]
    fn the_position_shown_is_the_one_described_while_looking_back() {
        let (mut app, _) = app();
        {
            // The move being built is of the game's own position, and stays there a moment.
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let mut turn = Turn::new(4);
            turn.stage = Stage::Choosing;
            turn.gestures = vec![Gesture::pos("a1")];
            watch.turn = Some(turn);
        }
        assert_eq!(after(&mut app, 20), None, "a position the move is of");
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            let mut earlier = table.state.clone();
            earlier.state.cells = serde_json::from_value(json!({
                "a1": [{"piece": "drop", "color": "blue"}]}))
            .unwrap();
            assert!(table.begin_look());
            table.look_at(2, earlier);
            assert_eq!(table.looked_at(), Some(2));
        }
        assert_eq!(after(&mut app, 8).as_deref(), Some("Drop"));
        // Empty then: nothing, whatever stands there now.
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let table = watch.table.as_mut().unwrap();
            table.state.state.cells.clear();
        }
        assert_eq!(after(&mut app, 8), None);
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.turn = None;
            assert!(watch.table.as_mut().unwrap().end_look());
        }
        assert_eq!(after(&mut app, 8).as_deref(), Some("Ember"));
    }

    #[test]
    fn a_board_of_areas_or_crowds_says_nothing() {
        let (mut app, _) = app();
        let look = |gather: &str| {
            let file = format!("games = [\"made-up\"]\n[board]\n{gather}");
            Appearances(vec![crate::appearance::Appearance::parse(&file).unwrap()])
        };
        app.insert_resource(look("gather = \"crowd\""));
        assert_eq!(after(&mut app, 20), None);
        app.insert_resource(look(""));
        assert_eq!(after(&mut app, 8).as_deref(), Some("Ember"));
    }
}
