//! Who sits where round a board: which seat's side is the player's, in front of the board
//! (+z, where the camera starts), and the others round the table from it in the order of
//! play, as `emblems::places`, `trays::places`, `bowls::places`, `supply::places`,
//! `seat_boards::places` and `move_tiles::places` lay the places out. Those know places, not
//! seats: the place a seat sits at is this module's to say, and nothing else's.
//!
//! The first seat sits in front, unless the game's look says `[board] front = "viewer"`
//! (`appearance::Front`): then the seat this client plays does, so every player has the best
//! seat at the table, and the board itself does not turn. That is for a board that is nobody's
//! side's (a map that stays the right way up), where only the seats' places turn round it. A
//! board whose own orientation is a seat's (a chessboard, whose first rank is the first
//! seat's) keeps the first seat in front: turning the seats round it would put a seat's tray
//! on one side and its pieces on the other.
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
}

impl Seating {
    /// The first seat in front, as at a table nobody in particular sits at.
    pub fn first(seats: usize) -> Self {
        Seating { front: 0, seats }
    }

    /// The seating of the watched game's board, as its look says: the first seat in front,
    /// or the seat this client plays (`viewer`).
    pub fn of(table: &Table, look: Option<&Appearance>) -> Self {
        let seats = table.info.seats.len();
        match look.map(|l| l.board.front).unwrap_or_default() {
            Front::First => Seating::first(seats),
            Front::Viewer => Seating {
                front: viewer(table).unwrap_or(0),
                seats,
            },
        }
    }

    /// The place round the table of the seat at `index` among the game's seats: 0 in front,
    /// then each next in the order of play.
    pub fn place(&self, index: usize) -> usize {
        match self.seats {
            0 => 0,
            n => (index % n + n - self.front % n) % n,
        }
    }

    /// The seat sitting at `place` round the table, as its index among the game's seats.
    pub fn index(&self, place: usize) -> usize {
        match self.seats {
            0 => 0,
            n => (place + self.front) % n,
        }
    }

    /// The game's seats in the order they sit round the table, from the one in front.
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
        let third = Seating { front: 2, seats: 4 };
        // The third in front, the fourth next, then round to the first and the second.
        assert_eq!(
            (0..4).map(|i| third.place(i)).collect::<Vec<_>>(),
            [2, 3, 0, 1]
        );
        assert_eq!(
            (0..4).map(|p| third.index(p)).collect::<Vec<_>>(),
            [2, 3, 0, 1]
        );
    }

    #[test]
    fn place_and_index_undo_each_other_and_keep_the_order_of_play() {
        for seats in 1..=6 {
            for front in 0..seats {
                let s = Seating { front, seats };
                for i in 0..seats {
                    assert_eq!(s.index(s.place(i)), i, "{seats} seats, {front} in front");
                    // The next seat in the order of play sits at the next place.
                    assert_eq!(s.place((i + 1) % seats), (s.place(i) + 1) % seats);
                }
                assert_eq!(s.place(front), 0, "the front's seat is in front");
            }
        }
    }

    #[test]
    fn the_seats_as_they_sit_begin_with_the_front() {
        let seats = ["a", "b", "c", "d", "e"];
        assert_eq!(
            Seating { front: 3, seats: 5 }.sat(&seats),
            ["d", "e", "a", "b", "c"]
        );
        assert_eq!(Seating::first(5).sat(&seats), seats);
    }

    #[test]
    fn a_seat_s_side_turns_with_its_place() {
        let s = Seating { front: 1, seats: 4 };
        assert!(s.turn(1).abs() < 1e-6, "in front");
        assert!((s.turn(2) - TAU / 4.0).abs() < 1e-6);
        assert!((s.turn(0) - 3.0 * TAU / 4.0).abs() < 1e-6);
    }

    #[test]
    fn no_seats_sit_nowhere_in_particular() {
        let none = Seating::first(0);
        assert_eq!(none.place(3), 0);
        assert_eq!(none.index(3), 0);
        assert!(none.sat::<u8>(&[]).is_empty());
    }
}
