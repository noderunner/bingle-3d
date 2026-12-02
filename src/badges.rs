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

use std::collections::BTreeMap;

use crate::crowd::Group;
use crate::net::api::PieceOnBoard;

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

/// A crowd's places as `crowd::stand` gives them, the badges' pieces before the position's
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

/// A crowd's models (`crowd::groups` of `stack`) without the pieces at `places` of the stack,
/// each standing on a badge's piece: its model stands for one fewer, and is gone when it
/// stood for that one alone. The first of a kind are the ones taken (`carried`), so a model
/// that stays is still named by the last of its pieces.
pub fn without(mut groups: Vec<Group>, stack: &[PieceOnBoard], places: &[usize]) -> Vec<Group> {
    for piece in places.iter().filter_map(|place| stack.get(*place)) {
        if let Some(group) = groups.iter_mut().find(|g| g.piece == *piece) {
            group.count = group.count.saturating_sub(1);
        }
    }
    groups.retain(|g| g.count > 0);
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // One fewer of its kind, still named by the last of them; the others as they were.
        assert_eq!(
            said(&without(groups.clone(), &stack, &[1])),
            [
                s("blue", "guard", 1, 0),
                s("red", "guard", 2, 4),
                s("red", "lord", 1, 2)
            ]
        );
        // The only one of its kind: no model of it is left in the crowd.
        assert_eq!(
            said(&without(groups.clone(), &stack, &[2, 0])),
            [s("red", "guard", 3, 4)]
        );
        assert_eq!(without(groups.clone(), &stack, &[]), groups);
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
