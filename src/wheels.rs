//! A choice among orders the seats may play in, shown as wheels, for a game whose look has
//! `[wheels]` (look format 22). Nothing here names a game or says what an order is: the look
//! says which of the game's choices are shown so, where the view lists the seats in the order
//! each gives, and what a wheel and each seat's piece on it are (`WheelsLook`); the server, as
//! ever, what may be chosen and what each choice is called.
//!
//! - **While the choices are all the seat on impulse has to say** (every choice the turn
//!   offers is one of the look's, and no click on the board is), the window is darkened and a
//!   wheel for each stands side by side over it: a piece of the look, each seat's own piece
//!   lying on it in the order the choice gives, the first at the top and the rest the way
//!   round the look says for that choice. Whatever shows the way (an arrow carved in the
//!   wheel) is the model's.
//! - **A choice of one of the seats** (`picks`, look format 61: which of them plays first) is
//!   shown the same way: for each seat that may be chosen the piece of its emblem, large, lit in
//!   that seat's paint.
//! - **A click on a wheel** makes its choice, and sends the move where that is the whole of
//!   it (`Turn::end_with`: where the impulse goes on, the turn does, and *Back* brings the
//!   wheels back); the window is as it was at once. The pointer over a wheel lifts it a
//!   little, lights the ground under it in the paint of the seat being played, and the card
//!   of words says the choice's label and what it does.
//! - **The table may be looked at first**: a button under the wheels takes them away for this
//!   turn, and the choices are where they always were, on the panel.
//! - **In a headset they are buttons on a slate of stone** in the air over the action buttons
//!   ([`OnSlate`], `wheel_slate.rs`), and nothing is spread: the table is in view beside them, so there
//!   is no button to put them away.
//!
//! The wheels are pieces of the game's look, drawn as the table's are: this module says what
//! is spread over the window (`spread.rs`, which darkens it, draws what is laid on its stage
//! and says what the player did), and `board.rs` lays the wheels there (`board::show_spread`).
//! [`read`], [`places`] and [`fit`], which decide what is shown and where, have no Bevy
//! systems in them.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::appearance::{Appearances, EmblemsLook, MOST_WHEELS, Way, WheelsLook};
use crate::banners::PhaseTold;
use crate::browser::colors;
use crate::moment::Waits;
use crate::net::api::{GameInfo, Gesture, Position};
use crate::net::{Net, WatchStatus};
use crate::play::{self, Outcome, Turn};
use crate::sounds::Cue;
use crate::spread::{self, Item, Open, Spread};

pub struct WheelsPlugin;

impl Plugin for WheelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shown>()
            .init_resource::<Coming>()
            .init_resource::<OnSlate>()
            .init_resource::<Dismissed>()
            .init_resource::<WatchStatus>()
            .add_systems(
                Update,
                (heed, follow)
                    .chain()
                    .in_set(spread::Waited)
                    .before(spread::Draw),
            );
    }
}

/// The wheels' name for their spread (`spread::Spread::who`).
pub const WHO: &str = "wheels";

/// The words of the button that takes the wheels away for this turn.
const LOOK_FIRST: &str = "Look at the table first";

/// One wheel: the choice it makes, what the game calls that and says it does, the piece it
/// is, and the seats in the order the choice gives, the way round it they lie.
#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    pub choice: Gesture,
    pub label: String,
    pub hint: String,
    pub base: String,
    pub way: Way,
    pub seats: Vec<Seated>,
    /// It is the piece of a seat's emblem, which chooses that seat: the one of `seats`.
    pub emblem: bool,
}

/// A seat on a wheel: its color word, and its piece where the look gives it one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seated {
    pub seat: u32,
    pub color: String,
    pub piece: Option<String>,
}

/// The wheels this turn is shown as: one for each choice it offers, in the server's order,
/// when every choice it offers is one of the look's, no click on the board is offered beside
/// them, and the view lists the seats for each. None otherwise: a turn that offers anything
/// else is the panel's and the board's.
pub fn read(
    look: &WheelsLook,
    emblems: Option<&EmblemsLook>,
    info: &GameInfo,
    position: &Position,
    turn: &Turn,
) -> Vec<Wheel> {
    let picks = emblems.map(|e| read_picks(look, e, info, turn));
    if let Some(picks) = picks.filter(|p| !p.is_empty()) {
        return picks;
    }
    let choices = turn.choices();
    if choices.is_empty() || choices.len() > MOST_WHEELS || !turn.targets().is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for choice in choices {
        let Some(wheel) = (choice.kind == "action")
            .then(|| look.choices.get(&choice.value))
            .flatten()
        else {
            return Vec::new();
        };
        let seats: Vec<Seated> = position
            .view_seats(&look.order, &choice.value)
            .into_iter()
            .filter_map(|n| {
                let seat = info.seats.iter().find(|s| s.seat == n)?;
                Some(Seated {
                    seat: n,
                    color: seat.color.clone(),
                    piece: look.seats.get(&seat.color).cloned(),
                })
            })
            .collect();
        if seats.len() < 2 {
            return Vec::new();
        }
        let action = info.actions.iter().find(|a| a.id == choice.value);
        out.push(Wheel {
            label: crate::game_panel::choice_label(info, &choice),
            hint: action.map(|a| a.hint.clone()).unwrap_or_default(),
            base: wheel.base.clone(),
            way: wheel.way,
            seats,
            choice,
            emblem: false,
        });
    }
    out
}

/// The emblems this turn is shown as, when every choice it offers chooses a seat
/// (`WheelsLook::picks`) that has one, and no click on the board is offered beside them.
fn read_picks(
    look: &WheelsLook,
    emblems: &EmblemsLook,
    info: &GameInfo,
    turn: &Turn,
) -> Vec<Wheel> {
    let choices = turn.choices();
    if choices.is_empty() || choices.len() > spread::MOST || !turn.targets().is_empty() {
        return Vec::new();
    }
    let pick = |choice: Gesture| {
        let color = look
            .picks
            .get(&choice.value)
            .filter(|_| choice.kind == "action")?;
        let emblem = emblems.seats.get(color)?;
        let seat = info.seats.iter().find(|s| s.color == *color)?;
        let action = info.actions.iter().find(|a| a.id == choice.value);
        Some(Wheel {
            label: crate::game_panel::choice_label(info, &choice),
            hint: action.map(|a| a.hint.clone()).unwrap_or_default(),
            base: emblem.piece.as_ref().unwrap_or(&emblem.base).clone(),
            way: Way::default(),
            seats: vec![Seated {
                seat: seat.seat,
                color: color.clone(),
                piece: None,
            }],
            choice,
            emblem: true,
        })
    };
    let picks: Option<Vec<Wheel>> = choices.into_iter().map(pick).collect();
    picks.unwrap_or_default()
}

/// Where `seats` pieces lie round a wheel's middle, `radius` out, as (x, z) on the table,
/// which the wheels are looked at across from +z: the first at the top (the far side), the
/// rest at equal turns `way` round, seen from above.
pub fn places(seats: usize, way: Way, radius: f32) -> Vec<Vec2> {
    (0..seats)
        .map(|k| {
            let turn = TAU * k as f32 / seats as f32;
            let side = match way {
                Way::Clockwise => turn.sin(),
                Way::CounterClockwise => -turn.sin(),
            };
            Vec2::new(side, -turn.cos()) * radius
        })
        .collect()
}

/// How much smaller than the look says `seats` pieces `width` across are drawn so that
/// neighbours `radius` out from the middle keep a little apart: 1 while they do.
pub fn fit(seats: usize, radius: f32, width: f32) -> f32 {
    if seats < 2 || width <= 0.0 {
        return 1.0;
    }
    let apart = 2.0 * radius * (PI / seats as f32).sin();
    (apart / (width * 1.06)).min(1.0)
}

/// The wheels shown now: none, or those of the turn being played.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Shown(pub Vec<Wheel>);

/// There are wheels to be shown once what is on the table has been seen: until then the choice is
/// offered nowhere else either (`action_panel.rs`), or it would stand there and be gone.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Coming(pub bool);

/// Whether the wheels are buttons on a slate in the air (`wheel_slate.rs`, which says so) and not
/// spread over the window; and then what is asked there and what each of [`Shown`] says, in the words of
/// a spread.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct OnSlate {
    pub on: bool,
    pub asked: Option<Spread>,
}

/// What of a choice is made on wheels, for whoever else would offer it (`action_panel.rs`).
#[derive(bevy::ecs::system::SystemParam)]
pub struct Choosing<'w> {
    shown: Option<Res<'w, Shown>>,
    coming: Option<Res<'w, Coming>>,
    slate: Option<Res<'w, OnSlate>>,
}

impl Choosing<'_> {
    /// Whether there are wheels to be shown soon.
    pub fn coming(&self) -> bool {
        self.coming.as_ref().is_some_and(|c| c.0)
    }

    /// The wheels on the slate in the air: none while they are spread over the window.
    pub fn on_slate(&self) -> &[Wheel] {
        match (&self.shown, &self.slate) {
            (Some(shown), Some(slate)) if slate.on => &shown.0,
            _ => &[],
        }
    }
}

/// The player has taken this turn's wheels away, to look at the table.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Dismissed(bool);

/// What the player did with the wheels: a click on one makes its choice, and sends the move
/// with it where that is the whole of it; the button under them takes them away for this
/// turn.
fn heed(
    mut picked: MessageReader<spread::Picked>,
    mut left: MessageReader<spread::Left>,
    shown: Res<Shown>,
    net: Option<Res<Net>>,
    mut watching: ResMut<WatchStatus>,
    mut dismissed: ResMut<Dismissed>,
    mut cues: MessageWriter<Cue>,
) {
    for pick in picked.read().filter(|p| p.who == WHO) {
        let (Some(wheel), Some(net)) = (shown.0.get(pick.item), &net) else {
            continue;
        };
        if play::end_with(net, &mut watching, &wheel.choice) != Outcome::Ignored {
            cues.write(Cue::Choose);
        }
    }
    if left.read().any(|l| l.0 == WHO) {
        dismissed.0 = true;
    }
}

/// What the turn being played is shown as, and the spread it is shown by.
fn follow(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    (waits, phase): (Waits, Option<Res<PhaseTold>>),
    mut dismissed: ResMut<Dismissed>,
    (mut shown, mut coming): (ResMut<Shown>, ResMut<Coming>),
    (mut open, mut slate): (ResMut<Open>, ResMut<OnSlate>),
) {
    // Not before the move shown last has been seen, and the phase it brought read of: its banner
    // is over what the wheels would be laid on.
    let waits = waits.now().spread_waits() || phase.is_some_and(|p| p.0);
    let now = (|| {
        let table = watching.table.as_ref().filter(|t| t.to_play())?;
        let look = appearances.as_ref()?.for_game(&table.info.id)?;
        let turn = watching.turn.as_ref()?;
        Some(read(
            look.wheels.as_ref()?,
            look.emblems.as_ref(),
            &table.info,
            &table.state.state,
            turn,
        ))
    })()
    .unwrap_or_default();
    if now.is_empty() && dismissed.0 {
        dismissed.0 = false;
    }
    let now = if dismissed.0 { Vec::new() } else { now };
    coming.set_if_neq(Coming(waits && !now.is_empty()));
    let now = if waits { Vec::new() } else { now };
    if shown.0 != now {
        shown.0 = now;
    }
    if shown.0.is_empty() {
        if slate.asked.is_some() {
            slate.asked = None;
        }
        if open.0.as_ref().is_some_and(|s| s.who == WHO) {
            open.0 = None;
        }
        return;
    }
    let table = watching.table.as_ref();
    // The paint of the seat being played, in which a wheel pointed at is lit.
    let paint = table
        .and_then(|t| {
            let seat = t.yours()?;
            let all = appearances.as_ref()?;
            Some(all.seat_paint(&t.info.id, &seat.color, seat.seat))
        })
        .unwrap_or(colors::TEXT);
    let wanted = Spread {
        who: WHO,
        // What the turn asks, of the move being built once something is chosen (the game
        // panel's words).
        title: table
            .and(watching.shown())
            .and_then(|p| p.impulse_words())
            .unwrap_or_default()
            .to_string(),
        items: shown
            .0
            .iter()
            .map(|wheel| Item {
                label: wheel.label.clone(),
                hint: wheel.hint.clone(),
                paint: wheel.seats.first().filter(|_| wheel.emblem).and_then(|s| {
                    let game = &table?.info.id;
                    Some(appearances.as_ref()?.seat_paint(game, &s.color, s.seat))
                }),
                ..default()
            })
            .collect(),
        paint,
        leave: Some(LOOK_FIRST.to_string()),
        any_click_ends: false,
        tray: false,
    };
    // On a slate, nothing is spread for them.
    let spread = (!slate.on).then(|| wanted.clone());
    let asked = slate.on.then_some(wanted);
    if slate.asked != asked {
        slate.asked = asked;
    }
    let Some(wanted) = spread else {
        if open.0.as_ref().is_some_and(|s| s.who == WHO) {
            open.0 = None;
        }
        return;
    };
    // The wheels come before whatever else is spread: the turn waits for them.
    if open.0.as_ref() != Some(&wanted) {
        open.0 = Some(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{Appearance, WheelLook};
    use crate::net::api::{ActionDef, LegalSelection, Selections};
    use crate::spread::tests::shown;

    fn look() -> WheelsLook {
        WheelsLook {
            order: "ways".into(),
            choices: [
                (
                    "left".to_string(),
                    WheelLook {
                        base: "dial".into(),
                        way: Way::Clockwise,
                    },
                ),
                (
                    "right".to_string(),
                    WheelLook {
                        base: "back".into(),
                        way: Way::CounterClockwise,
                    },
                ),
            ]
            .into(),
            seats: [("green".to_string(), "sign".to_string())].into(),
            radius: 0.012,
            size: None,
            picks: [("first-green", "green"), ("first-red", "red")]
                .map(|(choice, color)| (choice.to_string(), color.to_string()))
                .into(),
        }
    }

    /// An emblem for two of the game's three seats.
    fn emblems() -> EmblemsLook {
        let emblem = |piece: &str| crate::appearance::EmblemLook {
            base: "arch".into(),
            piece: Some(piece.into()),
        };
        EmblemsLook {
            seats: [
                ("green".to_string(), emblem("sign")),
                ("red".to_string(), emblem("mark")),
            ]
            .into(),
            ..default()
        }
    }

    /// A made-up game of three seats, one of whose two orders the game calls by a name.
    fn info() -> GameInfo {
        use crate::net::api::{Board, SeatDef};
        GameInfo {
            id: "t-wheels".into(),
            name: "A game".into(),
            seats: ["green", "blue", "red"]
                .iter()
                .zip(1..)
                .map(|(color, seat)| SeatDef {
                    seat,
                    color: color.to_string(),
                    label: String::new(),
                    colors: vec![],
                })
                .collect(),
            board: Board {
                kind: "grid".into(),
                positions: vec![],
                boards: vec![],
                regions: Default::default(),
            },
            actions: vec![ActionDef {
                id: "left".into(),
                label: "Leftwards".into(),
                kind: String::new(),
                hint: "Play passes to the left.".into(),
                impulse: String::new(),
            }],
            ..Default::default()
        }
    }

    fn position() -> Position {
        serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"ways":{"left":[2,3,1],"right":[2,1,3]}}}}"#,
        )
        .unwrap()
    }

    fn sel(action: &str, gestures: &[(&str, &str)]) -> LegalSelection {
        LegalSelection {
            action: action.into(),
            gestures: gestures
                .iter()
                .map(|(kind, value)| Gesture {
                    kind: kind.to_string(),
                    value: value.to_string(),
                })
                .collect(),
            notation: action.into(),
            ..Default::default()
        }
    }

    fn turn(options: Vec<LegalSelection>) -> Turn {
        let mut turn = Turn::new(2);
        turn.answered(Selections {
            seat: 2,
            ply: 1,
            made: vec![],
            options,
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    fn both() -> Vec<LegalSelection> {
        vec![
            sel("left", &[("action", "left")]),
            sel("right", &[("action", "right")]),
        ]
    }

    #[test]
    fn a_turn_that_is_only_the_looks_choices_is_a_wheel_for_each_in_the_views_order() {
        let (info, position) = (info(), position());
        let wheels = read(&look(), Some(&emblems()), &info, &position, &turn(both()));
        assert_eq!(wheels.len(), 2);
        let (left, right) = (&wheels[0], &wheels[1]);
        assert_eq!(
            (left.label.as_str(), left.base.as_str()),
            ("Leftwards", "dial")
        );
        assert_eq!(left.hint, "Play passes to the left.");
        assert_eq!(left.way, Way::Clockwise);
        let seats = |w: &Wheel| w.seats.iter().map(|s| s.seat).collect::<Vec<_>>();
        assert_eq!(seats(left), [2, 3, 1]);
        // A choice the game's definition does not label is called by its value; the seats
        // lie the other way round its wheel.
        assert_eq!(
            (right.label.as_str(), right.base.as_str()),
            ("Right", "back")
        );
        assert_eq!(
            (right.hint.as_str(), right.way),
            ("", Way::CounterClockwise)
        );
        assert_eq!(seats(right), [2, 1, 3]);
        // Each seat by its color word, with the piece the look gives that color.
        let colors: Vec<&str> = info.seats.iter().map(|s| s.color.as_str()).collect();
        for seated in &left.seats {
            assert_eq!(seated.color, colors[seated.seat as usize - 1]);
            let piece = (seated.color == "green").then(|| "sign".to_string());
            assert_eq!(seated.piece, piece);
        }
    }

    #[test]
    fn a_turn_that_offers_anything_else_is_not_shown_as_wheels() {
        let (info, position) = (info(), position());
        let read = |options| read(&look(), None, &info, &position, &turn(options));
        // A choice the look does not name beside them.
        let mut more = both();
        more.push(sel("pass", &[("action", "pass")]));
        assert!(read(more).is_empty());
        // A click on the board beside them.
        let mut more = both();
        more.push(sel("a1", &[("pos", "a1")]));
        assert!(read(more).is_empty());
        // One of them alone is still the player's to choose.
        let one = read(vec![sel("left", &[("action", "left")])]);
        assert_eq!(one.len(), 1);
        // No choice at all.
        assert!(read(vec![sel("a1", &[("pos", "a1")])]).is_empty());
        // A view that lists no order for a choice.
        let bare: Position = serde_json::from_str(r#"{"cells":{}}"#).unwrap();
        assert!(super::read(&look(), None, &info, &bare, &turn(both())).is_empty());
        // A turn waiting for the server offers nothing.
        let mut asking = turn(both());
        asking.end_with(&Gesture {
            kind: "action".into(),
            value: "left".into(),
        });
        assert!(super::read(&look(), None, &info, &position, &asking).is_empty());
    }

    #[test]
    fn a_choice_among_seats_is_an_emblem_for_each() {
        let (info, position, emblems) = (info(), position(), emblems());
        let pick = |color: &str| {
            let value = format!("first-{color}");
            sel(&value, &[("action", &value)])
        };
        let read = |options| read(&look(), Some(&emblems), &info, &position, &turn(options));
        let shown = read(vec![pick("green"), pick("red")]);
        let of: Vec<_> = shown
            .iter()
            .map(|w| (w.emblem, w.base.as_str(), w.seats[0].seat))
            .collect();
        assert_eq!(of, [(true, "sign", 1), (true, "mark", 3)]);
        // A seat without an emblem, or anything else to do beside them: the panel's.
        assert!(read(vec![pick("green"), pick("blue")]).is_empty());
        assert!(read(vec![pick("green"), sel("a1", &[("pos", "a1")])]).is_empty());
        assert!(
            super::read(&look(), None, &info, &position, &turn(vec![pick("green")])).is_empty()
        );
    }

    #[test]
    fn the_first_seat_lies_at_the_top_and_the_rest_the_way_round_the_look_says() {
        let near = |a: Vec2, b: Vec2| (a - b).length() < 1e-6;
        // Seen from above, across from +z: the top is -z, the right +x.
        let round = places(4, Way::Clockwise, 2.0);
        let [top, right, bottom, left] = [
            Vec2::new(0.0, -2.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(-2.0, 0.0),
        ];
        for (at, wanted) in round.iter().zip([top, right, bottom, left]) {
            assert!(near(*at, wanted), "{round:?}");
        }
        let back = places(4, Way::CounterClockwise, 2.0);
        for (at, wanted) in back.iter().zip([top, left, bottom, right]) {
            assert!(near(*at, wanted), "{back:?}");
        }
        // An order and its reverse from the same seat put every seat where it was: the
        // wheels differ only in the way round.
        let cw = places(5, Way::Clockwise, 1.0);
        let ccw = places(5, Way::CounterClockwise, 1.0);
        for k in 1..5 {
            assert!(near(cw[k], ccw[5 - k]));
        }
        assert!(places(0, Way::Clockwise, 1.0).is_empty());
    }

    #[test]
    fn pieces_too_wide_to_lie_side_by_side_are_all_drawn_smaller() {
        // Three pieces 10 mm across, 12 mm out: 20.8 mm apart, room enough.
        assert_eq!(fit(3, 0.012, 0.010), 1.0);
        // Eight of them are 9.2 mm apart: smaller, with a little between them.
        let by = fit(8, 0.012, 0.010);
        assert!(by < 1.0 && by > 0.8, "{by}");
        let apart = 2.0 * 0.012 * (PI / 8.0).sin();
        assert!(0.010 * by < apart);
        assert_eq!(fit(1, 0.012, 0.010), 1.0);
        assert_eq!(fit(4, 0.012, 0.0), 1.0);
    }

    fn app() -> App {
        let mut app = crate::spread::tests::app();
        app.insert_resource(Appearances(vec![
            Appearance::parse(
                r#"
                    games = ["t-wheels"]
                    [pieces.dial]
                    model = "models/ring.glb"
                    [pieces.back]
                    model = "models/ring.glb"
                    [wheels]
                    order = "ways"
                    radius = 0.012
                    [wheels.choices.left]
                    base = "dial"
                    [wheels.choices.right]
                    base = "back"
                    way = "counter-clockwise"
                    "#,
            )
            .unwrap(),
        ]))
        .add_plugins(WheelsPlugin);
        app
    }

    /// The game being played, this client in its second seat, which is on impulse.
    fn watching(options: Vec<LegalSelection>) -> WatchStatus {
        use crate::net::api::{Game, GameSeat, GameState};
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: info(),
            game: Game {
                game_def_id: "t-wheels".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: None,
                reservations: vec![],
                seats: ["green", "blue", "red"]
                    .iter()
                    .zip(1..)
                    .map(|(color, seat)| GameSeat {
                        seat,
                        color: color.to_string(),
                        name: format!("p{seat}"),
                        bot: String::new(),
                        yours: seat == 2,
                    })
                    .collect(),
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(2),
                state: position(),
                ..Default::default()
            },
            bots: vec![],
            factions: Default::default(),
        });
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        watch.turn = Some(turn(options));
        watch
    }

    #[test]
    fn the_window_is_darkened_with_a_wheel_for_each_choice_until_one_is_made() {
        let mut app = app();
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        assert_eq!(app.world().resource::<Shown>().0.len(), 2);
        // The choice made: the turn waits for the server, and the window is as it was.
        let choice = app.world().resource::<Shown>().0[1].choice.clone();
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        assert_eq!(watch.turn.as_mut().unwrap().end_with(&choice), Outcome::Ask);
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        assert!(app.world().resource::<Shown>().0.is_empty());
    }

    #[test]
    fn on_a_slate_in_the_air_nothing_is_spread_and_the_slate_is_told_what_is_asked() {
        let mut app = app();
        app.world_mut().resource_mut::<OnSlate>().on = true;
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        assert!(app.world().resource::<Open>().0.is_none());
        let asked = app.world().resource::<OnSlate>().asked.clone().unwrap();
        let labels: Vec<_> = asked.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Leftwards", "Right"]);
        assert_eq!(app.world().resource::<Shown>().0.len(), 2);
        // Out of the headset they are spread, and in it again they are not.
        app.world_mut().resource_mut::<OnSlate>().on = false;
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        assert_eq!(app.world().resource::<OnSlate>().asked, None);
        app.world_mut().resource_mut::<OnSlate>().on = true;
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        // The turn over, nothing is asked.
        app.world_mut().resource_mut::<WatchStatus>().turn = None;
        app.update();
        assert_eq!(app.world().resource::<OnSlate>().asked, None);
    }

    #[test]
    fn the_wheels_wait_for_a_phases_banner_and_are_known_to_be_coming() {
        let mut app = app();
        app.insert_resource(PhaseTold(true));
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        assert_eq!(*app.world().resource::<Coming>(), Coming(true));
        app.insert_resource(PhaseTold(false));
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        assert_eq!(*app.world().resource::<Coming>(), Coming(false));
    }

    #[test]
    fn the_wheels_may_be_taken_away_to_look_at_the_table_for_this_turn() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        // The button under them, as the spread says it was pressed.
        assert_eq!(
            app.world()
                .resource::<Open>()
                .0
                .as_ref()
                .unwrap()
                .leave
                .as_deref(),
            Some(LOOK_FIRST)
        );
        app.world_mut().resource_mut::<Open>().0 = None;
        app.world_mut().write_message(spread::Left(WHO));
        app.update();
        assert!(app.world().resource::<Dismissed>().0);
        assert_eq!(shown(&mut app), (Display::None, 0));
        // They stay away while the turn is the same, and are back for the next such turn.
        app.update();
        assert_eq!(shown(&mut app).0, Display::None);
        app.world_mut().resource_mut::<WatchStatus>().turn = None;
        app.update();
        assert!(!app.world().resource::<Dismissed>().0);
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
    }
}
