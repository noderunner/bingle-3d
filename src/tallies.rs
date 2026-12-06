//! What each seat has, counted on the table beside its emblem, for a game whose look has
//! `[tallies]` (look format 23) and `[emblems]`. Nothing here names a game or says what is
//! counted: the look names counters of the view (`ext.view.seats.<seat>.counters`) and the
//! piece that stands for each, and the server says how many.
//!
//! - **A counter as a piece and a number**: the piece stands beside the emblem where the look
//!   puts it, and the counter's number is engraved in the board beside it, in the cut the
//!   board's coordinates are engraved with (`coordinates.rs`), read from the seat's side.
//! - **A counter as a pile**: that many of a piece lying in stacks side by side, each stack
//!   no more than the look says, the pieces of one a little askew ([`lies`]).
//! - **A pile whose pieces the seat may look at**: where the view lists what each is worth
//!   (to the seat that may know: [`worths`]), a click on the pile spreads them over the
//!   darkened window (`spread.rs`), each as the piece the look gives its worth; the pointer
//!   over one lifts it, and any click puts them back.
//!
//! Where things lie is said from the emblem's middle as its seat sees it, so every seat's are
//! laid alike. The board lays the pieces (`board.rs`, which knows them: a [`Tally`] for each
//! number, a [`Pile`] for each pile, a [`Token`] for each piece of one); [`figures`], [`lies`],
//! [`worths`], [`faces`] and [`within`] have no Bevy systems in them. A seat's own pile only
//! takes a click; the rest only show.

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::picking::events::PointerClick;
use bevy::prelude::*;

use crate::appearance::{Appearances, StacksLook};
use crate::coordinates;
use crate::cursor::{Feel, Sense, TableFeel, Under};
use crate::net::WatchStatus;
use crate::net::api::Position;
use crate::spread::{self, Item, Open, Spread};

pub struct TalliesPlugin;

impl Plugin for TalliesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Asked>()
            .init_resource::<Looked>()
            .init_resource::<WatchStatus>()
            .add_systems(
                Update,
                (count, follow.after(spread::Waited).before(spread::Draw)),
            )
            .add_systems(Update, sense.in_set(Sense));
    }
}

/// The tallies' name for their spread (`spread::Spread::who`).
pub const WHO: &str = "tallies";

/// How far apart two stacks of a pile are, against a piece's width.
pub const APART: f32 = 1.3;

/// How far a piece of a stack lies off the one under it, against its width, and how much it
/// is turned from it.
const ASKEW: f32 = 0.11;
const TURNED: f32 = 0.38;

/// A counter's number engraved beside its piece: whose, and which counter of the view. The
/// board puts it where the figures begin, lying on what they are cut into, as large as a
/// figure's cell and with the cut they are engraved with; `count` gives it its number's mesh.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    pub seat: u32,
    pub counter: String,
}

/// The number a tally is engraved with now.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut(pub u32);

/// A number's figures set as type is, from where they begin: each one's glyph of the
/// engraving atlas with the offset of its middle from the first one's left side, in cells
/// (`coordinates::lying` makes them one mesh). A number begins at the same place however
/// many figures it has.
pub fn figures(number: u32) -> Vec<(usize, f32)> {
    let (glyphs, width) = coordinates::words(&number.to_string());
    glyphs
        .into_iter()
        .map(|(glyph, at)| (glyph, at + width / 2.0))
        .collect()
}

/// A pile's place beside a seat's emblem: whose, and which of the look's piles. Its pieces
/// are its children.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pile {
    pub seat: u32,
    pub pile: usize,
}

/// A piece of a pile, by its place in it, and whether a click on it looks at the pile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub index: usize,
    pub looks: bool,
}

/// The pile the player has asked to look at: whose, and which of the look's.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Asked(pub Option<(u32, usize)>);

/// The pile being looked at, as the board lays it on the spread's stage: the piece each of
/// its pieces is shown as, in the view's order. Empty while none is.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Looked(pub Vec<String>);

/// Where piece `index` of a pile lies from the pile's place, and how it is turned: in stacks
/// of `most` side by side towards +x, each piece `thick` over the one under it, a little off
/// it and turned from it, so a stack reads as so many pieces. For pieces `width` across.
pub fn lies(index: usize, most: usize, width: f32, thick: f32) -> (Vec3, f32) {
    let most = most.max(1);
    let (stack, layer) = (index / most, index % most);
    // Each layer off the stack's middle another way round, the first square on it.
    let way = layer as f32 * TAU * 0.382;
    let off = if layer == 0 { 0.0 } else { ASKEW * width };
    (
        Vec3::new(
            stack as f32 * width * APART + way.cos() * off,
            layer as f32 * thick,
            way.sin() * off,
        ),
        layer as f32 * TURNED,
    )
}

/// What each piece of seat `seat`'s pile is worth, where the view says so: as many numbers
/// as the seat has pieces, in the view's order. Empty where it does not (another seat's, to
/// this client), or says of more or fewer than there are.
pub fn worths(pile: &StacksLook, position: &Position, seat: u32) -> Vec<i64> {
    let Some(list) = &pile.values else {
        return Vec::new();
    };
    let values = position.view_seat_numbers(seat, list);
    let count = position.view_counter(seat, &pile.counter).unwrap_or(0) as usize;
    if values.len() == count {
        values
    } else {
        Vec::new()
    }
}

/// The piece each of a pile's pieces is shown as when looked at, by its worth: the look's
/// for that worth, or the piece as it lies.
pub fn faces(pile: &StacksLook, worths: &[i64]) -> Vec<String> {
    worths
        .iter()
        .map(|worth| {
            pile.faces
                .get(&worth.to_string())
                .unwrap_or(&pile.piece)
                .clone()
        })
        .collect()
}

/// Whether `point` is inside `outline`, a closed outline on the table (x, z): on the board,
/// for what lies beside an emblem.
pub fn within(outline: &[Vec2], point: Vec2) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x)
        {
            inside = !inside;
        }
    }
    inside
}

/// Keeps each counter's number engraved as the position drawn has it: nought where the view
/// has no such counter.
fn count(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<HashMap<u32, Handle<Mesh>>>,
    tallies: Query<(Entity, &Tally, Option<&Cut>)>,
) {
    let Some(table) = &watch.table else {
        return;
    };
    for (entity, tally, cut) in &tallies {
        let now = table
            .state
            .state
            .view_count(tally.seat, &tally.counter)
            .map_or(0, |(_, n)| n.clamp(0, u32::MAX as i64) as u32);
        if cut.is_some_and(|cut| cut.0 == now) {
            continue;
        }
        let mesh = made
            .entry(now)
            .or_insert_with(|| meshes.add(coordinates::lying(&figures(now))))
            .clone();
        commands.entity(entity).insert((Mesh3d(mesh), Cut(now)));
    }
}

/// What a click on a seat's own pile does: asks to look at it.
pub fn ask(seat: u32, pile: usize) -> impl Fn(On<PointerClick>, ResMut<Asked>) {
    move |click, mut asked| {
        if click.button == PointerButton::Primary {
            asked.0 = Some((seat, pile));
        }
    }
}

/// Spreads the pile asked for over the window while the view says what its pieces are worth,
/// and puts it back when the player has done with it, or when another spread (a choice the
/// turn waits for) takes the window.
fn follow(
    mut left: MessageReader<spread::Left>,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut asked: ResMut<Asked>,
    mut looked: ResMut<Looked>,
    mut open: ResMut<Open>,
) {
    if left.read().any(|l| l.0 == WHO) || open.0.as_ref().is_some_and(|s| s.who != WHO) {
        asked.set_if_neq(Asked(None));
    }
    let now = (|| {
        let (seat, pile) = asked.0?;
        let table = watch.table.as_ref()?;
        let all = appearances.as_ref()?;
        let look = all.for_game(&table.info.id)?.tallies.as_ref()?;
        let said = look.piles.get(pile)?;
        let position = &table.state.state;
        let worth = worths(said, position, seat);
        if worth.is_empty() {
            return None;
        }
        let pieces = faces(said, &worth);
        let of = table.info.seats.iter().find(|s| s.seat == seat)?;
        let title = position
            .view_count(seat, &said.counter)
            .map_or(String::new(), |(label, _)| label.to_string());
        let items = worth
            .iter()
            .zip(&pieces)
            .map(|(worth, piece)| Item {
                // One with no face of its own for what it is worth says so in words.
                label: if *piece == said.piece {
                    worth.to_string()
                } else {
                    String::new()
                },
                hint: String::new(),
            })
            .collect();
        Some((
            pieces,
            Spread {
                who: WHO,
                title,
                items,
                paint: all.seat_paint(&table.info.id, &of.color, of.seat),
                leave: None,
                any_click_ends: true,
            },
        ))
    })();
    match now {
        Some((pieces, wanted)) => {
            looked.set_if_neq(Looked(pieces));
            if open.0.as_ref() != Some(&wanted) {
                open.0 = Some(wanted);
            }
        }
        None => {
            asked.set_if_neq(Asked(None));
            looked.set_if_neq(Looked(Vec::new()));
            if open.0.as_ref().is_some_and(|s| s.who == WHO) {
                open.0 = None;
            }
        }
    }
}

/// The pointer over a pile a click looks at points at it.
fn sense(under: Res<Under>, tokens: Query<&Token>, mut table: ResMut<TableFeel>) {
    if under.ui {
        return;
    }
    let token = under.chain.iter().find_map(|e| tokens.get(*e).ok());
    if token.is_some_and(|t| t.looks) {
        table.set_if_neq(TableFeel(Feel::Point));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;

    fn pile() -> StacksLook {
        StacksLook {
            counter: "coins".into(),
            piece: "coin".into(),
            at: [0.03, 0.02],
            most: Some(3),
            values: Some("worth".into()),
            faces: [("2".to_string(), "coin-two".to_string())].into(),
        }
    }

    fn position(view: &str) -> Position {
        serde_json::from_str(&format!(r#"{{"cells":{{}},"ext":{{"view":{view}}}}}"#)).unwrap()
    }

    #[test]
    fn a_stacks_pieces_lie_on_one_another_a_little_askew_and_stacks_side_by_side() {
        let (width, thick) = (0.02, 0.003);
        let (first, turn) = lies(0, 3, width, thick);
        assert_eq!((first, turn), (Vec3::ZERO, 0.0));
        let mut before = first;
        for index in 1..3 {
            let (at, turn) = lies(index, 3, width, thick);
            assert!((at.y - index as f32 * thick).abs() < 1e-7, "on the last");
            let off = Vec2::new(at.x, at.z);
            assert!(off.length() > 0.05 * width && off.length() < 0.2 * width);
            assert!(Vec2::new(before.x, before.z).distance(off) > 0.05 * width);
            assert!(turn > 0.0);
            before = at;
        }
        // The fourth starts the next stack, on the table, clear of the first.
        let (fourth, turn) = lies(3, 3, width, thick);
        assert_eq!((fourth.y, fourth.z, turn), (0.0, 0.0, 0.0));
        assert!(fourth.x > width * (1.0 + 2.0 * ASKEW), "{}", fourth.x);
    }

    #[test]
    fn what_a_piles_pieces_are_worth_is_known_only_where_the_view_says_of_each() {
        let said = pile();
        let mine = position(
            r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":3}],"worth":[2,1,2]},
                         "2":{"counters":[{"id":"coins","label":"Coins","value":2}]}}}"#,
        );
        assert_eq!(worths(&said, &mine, 1), [2, 1, 2]);
        assert!(worths(&said, &mine, 2).is_empty(), "another seat's");
        assert!(worths(&said, &mine, 3).is_empty(), "no such seat");
        // A list that is not of as many as the seat has says nothing.
        let short = position(
            r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":3}],"worth":[2]}}}"#,
        );
        assert!(worths(&said, &short, 1).is_empty());
        // A pile whose look names no list is never looked at.
        let plain = StacksLook {
            values: None,
            ..said.clone()
        };
        assert!(worths(&plain, &mine, 1).is_empty());
        // Each is shown as its worth's piece, or as it lies where the look has none for it.
        assert_eq!(
            faces(&said, &[2, 1, 2]),
            ["coin-two", "coin", "coin-two"].map(String::from)
        );
    }

    #[test]
    fn a_point_is_within_an_outline_or_not() {
        let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(Vec2::from);
        assert!(within(&square, Vec2::new(0.2, -0.7)));
        assert!(!within(&square, Vec2::new(1.2, 0.0)));
        assert!(!within(&square, Vec2::new(0.0, -1.01)));
        assert!(!within(&[], Vec2::ZERO));
    }

    const LOOK: &str = r#"
        games = ["t-tallies"]
        [pieces.base]
        model = "models/ring.glb"
        [pieces.coin]
        model = "models/ring.glb"
        [pieces.coin-two]
        model = "models/ring.glb"
        [emblems.seats.green]
        base = "base"
        [[tallies.piles]]
        counter = "coins"
        piece = "coin"
        at = [0.03, 0.02]
        values = "worth"
        faces = { 2 = "coin-two" }
        "#;

    fn app() -> App {
        let look = Appearance::parse(LOOK).unwrap();
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let mut app = spread::tests::app();
        app.insert_resource(Appearances(vec![look]))
            .init_resource::<crate::wheels::Shown>()
            .init_resource::<Assets<Mesh>>()
            .add_plugins((crate::cursor::SensePlugin, TalliesPlugin));
        app
    }

    /// A game of two seats, the first's coins known to this client.
    fn watching(view: &str) -> WatchStatus {
        use crate::net::api::{Board, Game, GameInfo, GameSeat, GameState, SeatDef};
        let seats = ["green", "blue"];
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "t-tallies".into(),
                name: "A game".into(),
                seats: seats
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
                ..Default::default()
            },
            game: Game {
                game_def_id: "t-tallies".into(),
                status: "active".into(),
                seats: seats
                    .iter()
                    .zip(1..)
                    .map(|(color, seat)| GameSeat {
                        seat,
                        color: color.to_string(),
                        name: format!("p{seat}"),
                        bot: String::new(),
                        yours: seat == 1,
                    })
                    .collect(),
                ..Default::default()
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(1),
                state: position(view),
                ..Default::default()
            },
            bots: vec![],
        });
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        watch
    }

    const KNOWN: &str = r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":3}],"worth":[2,1,2]},
        "2":{"counters":[{"id":"coins","label":"Coins","value":1}]}}}"#;

    #[test]
    fn a_pile_asked_for_is_spread_as_its_worths_until_any_click() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app), (Display::Flex, 3));
        assert_eq!(
            app.world().resource::<Looked>().0,
            ["coin-two", "coin", "coin-two"].map(String::from)
        );
        let open = app.world().resource::<Open>().0.clone().unwrap();
        assert_eq!((open.who, open.title.as_str()), (WHO, "Coins"));
        assert!(open.any_click_ends && open.leave.is_none());
        // One with no face for its worth says it in words.
        let labels: Vec<&str> = open.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["", "1", ""]);
        // The spread says it was left: the pile is back as it lay.
        app.world_mut().resource_mut::<Open>().0 = None;
        app.world_mut().write_message(spread::Left(WHO));
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert!(app.world().resource::<Looked>().0.is_empty());
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn a_pile_whose_worths_are_not_this_clients_to_know_is_not_spread() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Asked>().0 = Some((2, 0));
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
    }

    #[test]
    fn a_spread_of_anothers_comes_first_and_a_pile_gone_is_put_back() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        assert_eq!(spread::tests::shown(&mut app).1, 3);
        // The view no longer says: the pieces were spent.
        *app.world_mut().resource_mut::<WatchStatus>() =
            watching(r#"{"seats":{"1":{"counters":[{"id":"coins","label":"Coins","value":0}]}}}"#);
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert_eq!(spread::tests::shown(&mut app), (Display::None, 0));
        // Another's spread takes the window from a pile being looked at.
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        app.world_mut().resource_mut::<Asked>().0 = Some((1, 0));
        app.update();
        let other = Spread {
            who: "other",
            title: String::new(),
            items: vec![Item::default(); 2],
            paint: Color::WHITE,
            leave: None,
            any_click_ends: false,
        };
        app.world_mut().resource_mut::<Open>().0 = Some(other.clone());
        app.update();
        assert_eq!(app.world().resource::<Asked>().0, None);
        assert!(app.world().resource::<Looked>().0.is_empty());
        assert_eq!(app.world().resource::<Open>().0, Some(other));
    }

    #[test]
    fn a_counters_number_follows_the_position() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(KNOWN);
        let number = |seat: u32, counter: &str| Tally {
            seat,
            counter: counter.into(),
        };
        let mine = app.world_mut().spawn(number(1, "coins")).id();
        let none = app.world_mut().spawn(number(2, "absent")).id();
        app.update();
        let cut = |app: &App, e| app.world().get::<Cut>(e).unwrap().0;
        let mesh = |app: &App, e| app.world().get::<Mesh3d>(e).unwrap().0.clone();
        assert_eq!((cut(&app, mine), cut(&app, none)), (3, 0));
        // Engraved with its figures: a square for each, and the same mesh for the same number.
        let squares = |app: &App, e| {
            let meshes = app.world().resource::<Assets<Mesh>>();
            meshes.get(&mesh(app, e)).unwrap().count_vertices() / 4
        };
        assert_eq!((squares(&app, mine), squares(&app, none)), (1, 1));
        let other = app.world_mut().spawn(number(2, "absent")).id();
        let was = mesh(&app, mine);
        app.update();
        assert_eq!(mesh(&app, other), mesh(&app, none));
        assert_eq!(mesh(&app, mine), was, "cut once");
        // One more coin than the view counted: the number is cut again.
        *app.world_mut().resource_mut::<WatchStatus>() =
            watching(&KNOWN.replace("\"value\":3", "\"value\":12"));
        app.update();
        assert_eq!(cut(&app, mine), 12);
        assert_eq!(squares(&app, mine), 2);
    }

    #[test]
    fn a_numbers_figures_begin_at_the_same_place_however_many_they_are() {
        let one = figures(7);
        let two = figures(71);
        assert_eq!((one.len(), two.len()), (1, 2));
        // The first figure's left side is where the number begins: its middle half its own
        // ink's width on, the same alone or followed by another.
        assert_eq!(one[0], two[0]);
        assert!(one[0].1 > 0.0 && one[0].1 < 0.2, "{one:?}");
        assert!(two[1].1 > two[0].1 + 0.2, "{two:?}");
        assert_eq!(one[0].0, coordinates::glyph('7').unwrap());
        assert_eq!(two[1].0, coordinates::glyph('1').unwrap());
    }

    #[test]
    fn the_pointer_points_at_a_pile_a_click_looks_at_and_at_no_other() {
        let mut app = app();
        app.update();
        let own = app
            .world_mut()
            .spawn(Token {
                index: 0,
                looks: true,
            })
            .id();
        let theirs = app
            .world_mut()
            .spawn(Token {
                index: 0,
                looks: false,
            })
            .id();
        let feel = |app: &mut App, over: Entity, ui: bool| {
            *app.world_mut().resource_mut::<TableFeel>() = TableFeel::default();
            *app.world_mut().resource_mut::<Under>() = Under {
                chain: vec![over],
                ui,
            };
            app.world_mut().run_system_once(sense).unwrap();
            app.world().resource::<TableFeel>().0
        };
        use bevy::ecs::system::RunSystemOnce;
        assert_eq!(feel(&mut app, own, false), Feel::Point);
        assert_eq!(feel(&mut app, theirs, false), Feel::Open);
        assert_eq!(feel(&mut app, own, true), Feel::Open);
    }
}
