//! Who sits where round a board: which seat's side is the player's, in front of the board
//! (+z, where the camera starts), and the others round the table from it in the order of
//! play. The places go round from the front the way `emblems::places`, `trays::places`, `bowls::places`, `supply::places`,
//! `seat_boards::places` and `move_tiles::places` lay them out: the next to the right of
//! whoever sits in front. Those know places, not seats: the place a seat sits at is this
//! module's to say, and nothing else's.
//!
//! The first seat sits in front, unless the game's look says `[board] front = "viewer"`
//! (`appearance::Front`): then the seat this client plays does, so every player has the best
//! seat at the table, and the board itself does not turn. That is for a board that is nobody's
//! side's (a map that stays the right way up), where only the seats' places turn round it. A
//! board whose own orientation is a seat's (a chessboard, whose first rank is the first
//! seat's) keeps the first seat in front: turning the seats round it would put a seat's tray
//! on one side and its pieces on the other.
//!
//! Where the seats turn round the board so, **they sit clockwise as seen from above, as people
//! round a table play**: the next in the order of play at the left hand of whoever sits in
//! front. So a game that plays clockwise in one round and the other way in the next
//! (`wheels.rs`) goes round the table as it says. With the first seat in front they sit the
//! way the places go, the next at its right hand: there the board says whose side is whose.
//!
//! Of several seats this client plays (a game against oneself), the first of them in the
//! game's order sits in front, for the whole game: the table does not turn as the impulse
//! passes between them. A spectator sees the first seat in front.
//!
//! No Bevy in it.

use std::f32::consts::TAU;

use crate::appearance::{Appearance, Front};
use crate::table::Table;

/// Where the seats of a game sit round its board: `front` is the place among the game's seats
/// (`GameInfo::seats`) of the one on the player's side, and `seats` how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seating {
    pub front: usize,
    pub seats: usize,
    /// They sit clockwise as seen from above, each next at the left of the one before.
    pub clockwise: bool,
}

impl Seating {
    /// The first seat in front, as at a table nobody in particular sits at.
    pub fn first(seats: usize) -> Self {
        Seating {
            seats,
            ..Seating::default()
        }
    }

    /// The seat at `front` among so many in front, and the others clockwise from it.
    pub fn round(front: usize, seats: usize) -> Self {
        Seating {
            front,
            seats,
            clockwise: true,
        }
    }

    /// The seating of the watched game's board, as its look says: the first seat in front,
    /// or the seat this client plays (`viewer`).
    pub fn of(table: &Table, look: Option<&Appearance>) -> Self {
        let seats = table.info.seats.len();
        match look.map(|l| l.board.front).unwrap_or_default() {
            Front::First => Seating::first(seats),
            Front::Viewer => Seating::round(viewer(table).unwrap_or(0), seats),
        }
    }

    /// The place round the table of the seat at `index` among the game's seats: 0 in front,
    /// then each next at the right of the one before.
    pub fn place(&self, index: usize) -> usize {
        match self.seats {
            0 => 0,
            n if self.clockwise => (self.front % n + n - index % n) % n,
            n => (index % n + n - self.front % n) % n,
        }
    }

    /// The seat sitting at `place` round the table, as its index among the game's seats.
    pub fn index(&self, place: usize) -> usize {
        match self.seats {
            0 => 0,
            n if self.clockwise => (self.front % n + n - place % n) % n,
            n => (place + self.front) % n,
        }
    }

    /// The game's seats in the order of play from the one in front, however they sit: for a list of them.
    pub fn in_turn<T: Clone>(&self, seats: &[T]) -> Vec<T> {
        let from = seats.iter().cycle().skip(self.front);
        from.take(seats.len()).cloned().collect()
    }

    /// The game's seats by the places they sit at round the table, from the one in front.
    pub fn sat<T: Clone>(&self, seats: &[T]) -> Vec<T> {
        (0..seats.len())
            .map(|place| seats[self.index(place)].clone())
            .collect()
    }

    /// How the side of the seat at `index` is turned about the vertical from the front's: a
    /// turn of a whole circle shared evenly among the places.
    pub fn turn(&self, index: usize) -> f32 {
        TAU * self.place(index) as f32 / self.seats.max(1) as f32
    }
}

/// The place among the game's seats of the seat this client plays: of several, the first in
/// the game's order. None for a spectator.
pub fn viewer(table: &Table) -> Option<usize> {
    table.info.seats.iter().position(|def| {
        table
            .game
            .seats
            .iter()
            .any(|s| s.yours && s.seat == def.seat)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::{GameState, Position};
    use crate::net::session::Opened;
    use bevy::math::Vec2;
    use serde_json::json;

    /// A game of four seats, this client holding those of `mine`.
    fn table(mine: &[u32]) -> Table {
        let seats: Vec<_> = (1..=4u32)
            .map(|seat| json!({"seat": seat, "color": format!("c{seat}"), "label": ""}))
            .collect();
        let held: Vec<_> = (1..=4u32)
            .map(|seat| {
                json!({"seat": seat, "color": format!("c{seat}"), "name": format!("p{seat}"),
                       "yours": mine.contains(&seat)})
            })
            .collect();
        Table::new(Opened {
            room_code: "AB12CD".into(),
            info: serde_json::from_value(json!({
                "id": "g", "name": "A game", "seats": seats,
                "board": {"kind": "grid", "positions": []}
            }))
            .unwrap(),
            game: serde_json::from_value(json!({
                "game_def_id": "g", "status": "active", "seats": held
            }))
            .unwrap(),
            state: GameState {
                state: Position::default(),
                status: "active".into(),
                impulse_seat: Some(4),
                ..Default::default()
            },
            bots: vec![],
            factions: Default::default(),
        })
    }

    fn look(front: &str) -> Appearance {
        toml::from_str(&format!("[board]\nfront = \"{front}\"\n")).unwrap()
    }

    #[test]
    fn the_seat_this_client_plays_sits_in_front_where_the_look_says() {
        let viewer = look("viewer");
        assert_eq!(Seating::of(&table(&[3]), Some(&viewer)).front, 2);
        assert_eq!(Seating::of(&table(&[3]), Some(&viewer)).seats, 4);
        // Without the look's word, and without a look, the first seat sits in front.
        assert_eq!(Seating::of(&table(&[3]), Some(&look("first"))).front, 0);
        assert_eq!(Seating::of(&table(&[3]), None).front, 0);
        // A spectator sees the first seat in front.
        assert_eq!(Seating::of(&table(&[]), Some(&viewer)).front, 0);
        // Of several, the first: not the one on impulse (the fourth), so the table stays put.
        assert_eq!(Seating::of(&table(&[2, 4]), Some(&viewer)).front, 1);
    }

    #[test]
    fn the_first_seat_sits_in_front_unless_another_is() {
        let first = Seating::first(4);
        assert_eq!(
            (0..4).map(|i| first.place(i)).collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        let third = Seating::round(2, 4);
        // The third in front, the second at its right hand and the fourth at its left.
        assert_eq!(
            (0..4).map(|i| third.place(i)).collect::<Vec<_>>(),
            [2, 1, 0, 3]
        );
        assert_eq!(
            (0..4).map(|p| third.index(p)).collect::<Vec<_>>(),
            [2, 1, 0, 3]
        );
    }

    /// A wheel that says clockwise runs clockwise, and so must the seats it is about: from above, with the player's
    /// side below, up the left and down the right.
    #[test]
    fn seats_that_turn_round_the_board_sit_as_a_clockwise_wheel_runs() {
        use crate::appearance::Way;
        for seats in 3..=8 {
            for front in 0..seats {
                let sits = Seating::round(front, seats);
                let wheel = crate::wheels::places(seats, Way::Clockwise, 1.0);
                // How far round clockwise, seen from above, one place is from another.
                let clockwise = |from: Vec2, to: Vec2| {
                    let turned = |at: Vec2| at.x.atan2(-at.y);
                    (turned(to) - turned(from)).rem_euclid(TAU)
                };
                let side = |i: usize| Vec2::from(sits.turn(i).sin_cos());
                for i in 0..seats {
                    let next = (i + 1) % seats;
                    let round = clockwise(side(i), side(next));
                    assert!((round - TAU / seats as f32).abs() < 1e-4);
                    let runs = clockwise(wheel[i], wheel[next]);
                    assert!((round - runs).abs() < 1e-4, "{seats} seats, {i} to {next}");
                }
            }
        }
    }

    #[test]
    fn place_and_index_undo_each_other_and_keep_the_order_of_play() {
        for seats in 1..=6 {
            for front in 0..seats {
                for clockwise in [false, true] {
                    let s = Seating {
                        front,
                        seats,
                        clockwise,
                    };
                    for i in 0..seats {
                        assert_eq!(s.index(s.place(i)), i, "{seats} seats, {front} in front");
                        // The next seat in the order of play sits at the next place, one way or the other.
                        let (one, next) = (s.place(i), s.place((i + 1) % seats));
                        match clockwise {
                            false => assert_eq!(next, (one + 1) % seats),
                            true => assert_eq!(one, (next + 1) % seats),
                        }
                    }
                    assert_eq!(s.place(front), 0, "the front's seat is in front");
                }
            }
        }
    }

    #[test]
    fn the_seats_as_they_sit_begin_with_the_front() {
        let seats = ["a", "b", "c", "d", "e"];
        let fourth = Seating::round(3, 5);
        assert_eq!(fourth.sat(&seats), ["d", "c", "b", "a", "e"]);
        assert_eq!(Seating::first(5).sat(&seats), seats);
        // A list of them goes down in the order of play.
        assert_eq!(fourth.in_turn(&seats), ["d", "e", "a", "b", "c"]);
        assert_eq!(Seating::first(5).in_turn(&seats), seats);
    }

    #[test]
    fn a_seat_s_side_turns_with_its_place() {
        let s = Seating::round(1, 4);
        assert!(s.turn(1).abs() < 1e-6, "in front");
        assert!((s.turn(0) - TAU / 4.0).abs() < 1e-6);
        assert!((s.turn(2) - 3.0 * TAU / 4.0).abs() < 1e-6);
    }

    #[test]
    fn no_seats_sit_nowhere_in_particular() {
        let none = Seating::first(0);
        assert_eq!(none.place(3), 0);
        assert_eq!(none.index(3), 0);
        assert!(none.sat::<u8>(&[]).is_empty());
        assert!(none.in_turn::<u8>(&[]).is_empty());
        assert_eq!(Seating::round(0, 0).place(3), 0);
    }
}
