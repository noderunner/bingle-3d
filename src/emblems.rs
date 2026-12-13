//! A seat's emblem set into the board's margin on its side, for a game whose look has
//! `[emblems]`: a base sunk into the board (a dais of stone), the seat's own piece in the
//! middle of it (its sign), and, while it is that seat's impulse, light in the seat's paint
//! rising round it (`highlight::Beacon`). So whose turn it is can be read off the board's edge,
//! from any side of the table. They only show: nothing of them takes a click.
//!
//! Where they lie (`places`), how one stands in the board (`stand`) and whose is lit
//! (`lit_seat`) are plain arithmetic with no game in it; the board lays them (`board.rs`,
//! which knows its pieces), and `light` here puts the light on the one whose seat is to play.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::highlight::Beacon;
use crate::net::WatchStatus;
use crate::slab;
use crate::table::Table;

pub struct EmblemsPlugin;

impl Plugin for EmblemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>()
            .add_systems(Update, light);
    }
}

/// A seat's emblem on the board: whose it is, and the light it has while that seat is to play
/// (the seat's paint, how far out from its middle the light rises, and the height of the top
/// it rises from, in the emblem's own space, which is not scaled).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Emblem {
    pub seat: u32,
    pub paint: Color,
    pub radius: f32,
    pub top: f32,
}

/// Where each of `seats` seats' emblem lies on the table (x, z), and how it is turned to be
/// read from its seat, in the order the seats sit (`seating.rs`): on the line from the table's
/// middle to the seat (the seats sit round the table as `seat_boards::places` has them, the
/// first on the player's side), half way
/// across the board's margin, which is `margin` wide round its playing area (`playing`, a
/// convex outline about the table's middle). A seat whose line meets no margin has none.
pub fn places(seats: usize, playing: &[Vec2], margin: f32) -> Vec<Option<(Vec2, f32)>> {
    // The middle of the margin all round: the playing area grown by half of it.
    let middle: Vec<Vec2> = slab::grown(playing, margin / 2.0, 6)
        .into_iter()
        .map(|(point, _)| point)
        .collect();
    (0..seats)
        .map(|i| {
            let turn = TAU * i as f32 / seats as f32;
            let back = Vec2::new(turn.sin(), turn.cos());
            Some((back * reach(&middle, back)?, turn))
        })
        .collect()
}

/// How far from the table's middle the line towards `way` leaves `outline`: the farthest
/// place it crosses one of its sides. None for an outline it never crosses.
fn reach(outline: &[Vec2], way: Vec2) -> Option<f32> {
    let n = outline.len();
    (0..n)
        .filter_map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let side = b - a;
            let across = way.perp_dot(side);
            if across.abs() < 1e-9 {
                return None;
            }
            // Where along the line, and where along the side.
            let (t, s) = (a.perp_dot(side) / across, a.perp_dot(way) / across);
            (t > 0.0 && (-1e-6..=1.0 + 1e-6).contains(&s)).then_some(t)
        })
        .reduce(f32::max)
}

/// How an emblem stands in the board: the height of its base's origin and of the origin of
/// the piece on it, over a board whose top is at `top`. Each of `base` and `piece` is where
/// its model's foot is below its origin (a piece's `foot`) as drawn on the board; `rests` is
/// how high above the base's foot what is on it rests, and `sunk` how much of the base is
/// under the board's top, both as drawn on the board; `scale` is how much larger than that
/// the emblem is drawn.
pub fn stand(top: f32, base: f32, piece: f32, rests: f32, sunk: f32, scale: f32) -> (f32, f32) {
    let foot = top - sunk * scale;
    (foot - base * scale, foot + (rests - piece) * scale)
}

/// The seat whose emblem is lit: the seat on impulse in the position drawn, while the game is
/// played.
pub fn lit_seat(table: &Table) -> Option<u32> {
    (table.state.status == "active")
        .then_some(table.state.impulse_seat)
        .flatten()
}

/// Puts the light on the emblem of the seat to play, and takes it off the others'.
fn light(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    emblems: Query<(Entity, &Emblem, Has<Beacon>)>,
) {
    let lit = watch.table.as_ref().and_then(lit_seat);
    for (entity, emblem, has) in &emblems {
        match (lit == Some(emblem.seat), has) {
            (true, false) => {
                commands.entity(entity).insert(Beacon {
                    paint: emblem.paint,
                    radius: emblem.radius,
                    top: emblem.top,
                    dark: false,
                });
            }
            (false, true) => {
                commands.entity(entity).remove::<Beacon>();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map 0.9 m wide and half as deep, as an outline about the table's middle.
    fn wide() -> Vec<Vec2> {
        slab::hull(
            &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, z)| Vec2::new(x * 0.45, z * 0.2245)),
        )
    }

    #[test]
    fn four_seats_have_theirs_in_the_middle_of_each_side_of_the_margin() {
        let places = places(4, &wide(), 0.12);
        let at: Vec<Vec2> = places.iter().map(|p| p.unwrap().0).collect();
        // The first on the player's side (+z), then round the table as the seats sit.
        let wanted = [
            Vec2::new(0.0, 0.2245 + 0.06),
            Vec2::new(0.45 + 0.06, 0.0),
            Vec2::new(0.0, -0.2245 - 0.06),
            Vec2::new(-0.45 - 0.06, 0.0),
        ];
        for (at, wanted) in at.iter().zip(wanted) {
            assert!(at.distance(wanted) < 1e-5, "{at} for {wanted}");
        }
        // Each turned to be read from its own seat.
        let turns: Vec<f32> = places.iter().map(|p| p.unwrap().1).collect();
        for (i, turn) in turns.iter().enumerate() {
            assert!((turn - TAU * i as f32 / 4.0).abs() < 1e-6);
        }
    }

    #[test]
    fn however_many_the_seats_each_lies_within_the_margin_on_its_seats_line() {
        let (playing, margin) = (wide(), 0.12);
        let slab: Vec<Vec2> = slab::grown(&playing, margin, 6)
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        for seats in 1..=6 {
            let places = places(seats, &playing, margin);
            assert_eq!(places.len(), seats);
            for (i, place) in places.iter().enumerate() {
                let (at, turn) = place.expect("a board about the middle has a margin every way");
                let back = Vec2::new(turn.sin(), turn.cos());
                assert!((turn - TAU * i as f32 / seats as f32).abs() < 1e-6);
                assert!(at.normalize().distance(back) < 1e-4, "on its seat's line");
                // Beyond the playing area and short of the slab's edge, half the margin from
                // each along that line or nearer (a corner is rounded).
                let (inner, outer) = (reach(&playing, back).unwrap(), reach(&slab, back).unwrap());
                assert!(
                    at.length() > inner + margin * 0.3,
                    "{seats} seats, seat {i}"
                );
                assert!(
                    at.length() < outer - margin * 0.3,
                    "{seats} seats, seat {i}"
                );
            }
        }
        assert!(super::places(0, &playing, margin).is_empty());
    }

    #[test]
    fn a_line_leaves_an_outline_at_its_far_side_and_one_never_crossed_has_no_reach() {
        let square = slab::hull(
            &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| Vec2::new(x, z)),
        );
        assert!((reach(&square, Vec2::Y).unwrap() - 1.0).abs() < 1e-6);
        assert!(
            (reach(&square, Vec2::new(1.0, 1.0).normalize()).unwrap() - 2f32.sqrt()).abs() < 1e-5
        );
        assert_eq!(reach(&[], Vec2::Y), None);
        // An outline wholly behind the line's start.
        let behind: Vec<Vec2> = square.iter().map(|p| *p - Vec2::Y * 5.0).collect();
        assert_eq!(reach(&behind, Vec2::Y), None);
    }

    #[test]
    fn a_base_is_sunk_into_the_board_and_its_piece_stands_where_the_base_says() {
        // A base whose foot is 1 mm below its origin, what is on it resting 3 mm up, sunk
        // 2 mm; its piece's foot at its origin. Drawn twice as large.
        let (base, piece) = stand(0.03, -0.001, 0.0, 0.003, 0.002, 2.0);
        // Its foot 4 mm under the board's top, its origin 2 mm over its foot.
        assert!((base - (0.03 - 0.004 + 0.002)).abs() < 1e-7);
        // The piece's foot 6 mm over the base's: 2 mm proud of the board.
        assert!((piece - (0.03 + 0.002)).abs() < 1e-7);
        // Not sunk at all, it stands on the board.
        let (base, _) = stand(0.03, -0.001, 0.0, 0.003, 0.0, 1.0);
        assert!((base - 0.031).abs() < 1e-7);
    }

    /// A game of two seats being played, the first on impulse.
    fn table() -> Table {
        use crate::net::api::{Board, Game, GameInfo, GameState, SeatDef};
        Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: (1..=2)
                    .map(|seat| SeatDef {
                        seat,
                        color: format!("c{seat}"),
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
                host_seat: None,
                reservations: vec![],
                seats: vec![],
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(1),
                ..Default::default()
            },
            bots: vec![],
        })
    }

    fn app(table: Table) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(EmblemsPlugin);
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        for seat in 1..=2 {
            app.world_mut().spawn(Emblem {
                seat,
                paint: Color::srgb(0.2, 0.6, 0.3),
                radius: 0.04,
                top: 0.03,
            });
        }
        app
    }

    /// The seats whose emblems are lit.
    fn lit(app: &mut App) -> Vec<u32> {
        let mut q = app.world_mut().query::<(&Emblem, &Beacon)>();
        let mut seats: Vec<u32> = q
            .iter(app.world())
            .map(|(emblem, beacon)| {
                assert_eq!(beacon.radius, emblem.radius);
                assert_eq!(beacon.paint, emblem.paint);
                emblem.seat
            })
            .collect();
        seats.sort();
        seats
    }

    #[test]
    fn the_emblem_of_the_seat_on_impulse_is_lit_and_no_other() {
        let mut app = app(table());
        app.update();
        assert_eq!(lit(&mut app), [1]);
        app.update();
        assert_eq!(lit(&mut app), [1], "once");
        // The other seat's impulse.
        let watch = &mut app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.impulse_seat = Some(2);
        app.update();
        assert_eq!(lit(&mut app), [2]);
        // Nobody's, once the game is over; and none with no game.
        let watch = &mut app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.status = "finished".into();
        app.update();
        assert!(lit(&mut app).is_empty());
        let watch = &mut app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.status = "active".into();
        app.update();
        assert_eq!(lit(&mut app), [2]);
        app.world_mut().resource_mut::<WatchStatus>().table = None;
        app.update();
        assert!(lit(&mut app).is_empty());
    }
}
