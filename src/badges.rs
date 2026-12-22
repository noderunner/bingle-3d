//! The badges a game's view marks positions with, each a key of the game's legend (a structure
//! the rules put on a position, and whose it is), drawn as the game's look says (`[badges]`):
//! a piece of the look, nobody's. Which positions are marked is the server's; how a badge looks
//! is the client's (Bingle's ADR 0124), and a key the look does not name is not drawn. No Bevy
//! systems in it: `board.rs` draws them, standing with the position's pieces where they stand
//! side by side (`crowd.rs`), or under them where they are a stack.
//!
//! A badge's piece may carry one piece of its position (`carries` in the look: whoever holds
//! the structure), which stands on it and not among the others: the kind the view names for
//! the position, of the color the look says (`carried`, `without`).
//!
//! A badge's piece comes and goes as a piece does where a move just shown put it there or took
//! it off (`Told`): it plays its clip and is heard, where its look says how.

use std::collections::BTreeMap;

use crate::crowd::Group;
use crate::net::api::PieceOnBoard;

/// The last move the badges were drawn after: in which room, and the selection whose event it
/// was, if one has been told there.
#[derive(Debug, Default)]
pub struct Told(Option<(String, Option<u64>)>);

impl Told {
    /// Whether the position now drawn is one a move has just made: `told` is the selection
    /// whose event it came with, none where it was read (a game opened, reloaded, an earlier
    /// position looked at). What it differs by is then to be seen and heard, and otherwise only
    /// drawn. Said once for each selection: going back to the game from an earlier position is
    /// no move.
    pub fn just_played(&mut self, room: &str, told: Option<u64>) -> bool {
        let before = self
            .0
            .as_ref()
            .filter(|(of, _)| of == room)
            .map(|(_, seq)| *seq);
        if before.is_none() || told.is_some() {
            self.0 = Some((room.to_string(), told));
        }
        before.is_some_and(|seq| told.is_some() && told != seq)
    }
}

/// The badges on `cell` that are drawn as a piece, in the view's order, each with the piece
/// `drawn` says its key is. One the view names twice there is one.
pub fn laid<'a>(
    badges: &'a BTreeMap<String, Vec<String>>,
    cell: &str,
    drawn: impl Fn(&str) -> Option<&'a str>,
) -> Vec<(&'a str, &'a str)> {
    let mut out: Vec<(&str, &str)> = Vec::new();
    for key in badges.get(cell).into_iter().flatten() {
        if let Some(piece) = drawn(key)
            && !out.iter().any(|(k, _)| k == key)
        {
            out.push((key.as_str(), piece));
        }
    }
    out
}

/// A crowd's places as `crowd::at_scale` gives them, the badges' pieces before the position's
/// own, shared out again: the first `badges` of them, and the rest.
pub fn apart<T>(mut all: Vec<T>, badges: usize) -> (Vec<T>, Vec<T>) {
    let rest = all.split_off(badges.min(all.len()));
    (all, rest)
}

/// The place in `stack`, a position's pieces as the server lists them, of the one that
/// stands on a badge's piece: the first of `kind` and `color` there that is not `taken` (on
/// another badge's piece already). None where no such piece is.
pub fn carried(stack: &[PieceOnBoard], kind: &str, color: &str, taken: &[usize]) -> Option<usize> {
    stack
        .iter()
        .enumerate()
        .find(|(place, piece)| {
            piece.piece == kind && piece.color == color && !taken.contains(place)
        })
        .map(|(place, _)| place)
}

/// A crowd's models (`crowd::groups`) without those of the pieces at `places` of the
/// position's list, each standing on a badge's piece instead.
pub fn without(mut groups: Vec<Group>, places: &[usize]) -> Vec<Group> {
    groups.retain(|g| !places.contains(&g.last));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_is_a_moves_only_as_it_is_told_and_once() {
        let mut told = Told::default();
        assert!(!told.just_played("r", None), "opened");
        assert!(!told.just_played("r", None), "drawn again");
        assert!(told.just_played("r", Some(4)), "a move");
        assert!(!told.just_played("r", Some(4)), "the same, drawn again");
        assert!(!told.just_played("r", None), "an earlier position");
        assert!(!told.just_played("r", Some(4)), "and back");
        assert!(told.just_played("r", Some(5)));
        assert!(!told.just_played("s", Some(9)), "another room, opened");
        assert!(told.just_played("s", Some(10)));
    }

    fn pieces(of: &[(&str, &str)]) -> Vec<PieceOnBoard> {
        of.iter()
            .map(|(piece, color)| PieceOnBoard {
                piece: piece.to_string(),
                color: color.to_string(),
            })
            .collect()
    }

    #[test]
    fn the_piece_on_a_badges_piece_is_the_first_of_its_kind_and_color_and_not_of_the_crowd() {
        let stack = pieces(&[
            ("guard", "blue"),
            ("guard", "red"),
            ("lord", "red"),
            ("guard", "red"),
            ("guard", "red"),
        ]);
        assert_eq!(carried(&stack, "guard", "red", &[]), Some(1));
        // Not one that stands on another badge's piece already.
        assert_eq!(carried(&stack, "guard", "red", &[1]), Some(3));
        assert_eq!(carried(&stack, "lord", "blue", &[]), None);
        assert_eq!(carried(&[], "guard", "red", &[]), None);

        let groups = crate::crowd::groups(&stack, &[], |_| 1.0);
        let said = |groups: &[Group]| -> Vec<(String, String, usize, usize)> {
            let mut out: Vec<_> = groups
                .iter()
                .map(|g| {
                    (
                        g.piece.color.clone(),
                        g.piece.piece.clone(),
                        g.count,
                        g.last,
                    )
                })
                .collect();
            out.sort();
            out
        };
        let s = |color: &str, piece: &str, count, last| {
            (color.to_string(), piece.to_string(), count, last)
        };
        // The one on the badge's piece is not of the crowd; the others are as they were.
        assert_eq!(
            said(&without(groups.clone(), &[1])),
            [
                s("blue", "guard", 1, 0),
                s("red", "guard", 1, 3),
                s("red", "guard", 1, 4),
                s("red", "lord", 1, 2)
            ]
        );
        assert_eq!(
            said(&without(groups.clone(), &[2, 0])),
            [
                s("red", "guard", 1, 1),
                s("red", "guard", 1, 3),
                s("red", "guard", 1, 4)
            ]
        );
        assert_eq!(without(groups.clone(), &[]), groups);
    }

    #[test]
    fn the_badges_of_a_position_that_the_look_draws_are_laid_in_the_views_order() {
        let badges: BTreeMap<String, Vec<String>> = [
            ("a1", vec!["tower-red", "burnt", "flag", "tower-red"]),
            ("b2", vec!["burnt"]),
        ]
        .into_iter()
        .map(|(at, keys)| (at.to_string(), keys.into_iter().map(String::from).collect()))
        .collect();
        let drawn = |key: &str| match key {
            "tower-red" => Some("tower"),
            "flag" => Some("pennant"),
            _ => None,
        };
        // Each once, in the view's order; a key the look does not name is left out.
        assert_eq!(
            laid(&badges, "a1", drawn),
            [("tower-red", "tower"), ("flag", "pennant")]
        );
        assert!(laid(&badges, "b2", drawn).is_empty());
        assert!(laid(&badges, "c3", drawn).is_empty());
    }

    #[test]
    fn a_crowds_places_are_the_badges_and_then_the_pieces() {
        assert_eq!(apart(vec![1, 2, 3], 1), (vec![1], vec![2, 3]));
        assert_eq!(apart(vec![1, 2, 3], 0), (vec![], vec![1, 2, 3]));
        assert_eq!(apart(vec![1], 4), (vec![1], vec![]));
    }
}
