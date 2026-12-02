//! The badges a game's view marks positions with, each a key of the game's legend (a structure
//! the rules put on a position, and whose it is), drawn as the game's look says (`[badges]`):
//! a piece of the look, nobody's. Which positions are marked is the server's; how a badge looks
//! is the client's (Bingle's ADR 0124), and a key the look does not name is not drawn. No Bevy
//! systems in it: `board.rs` draws them, standing with the position's pieces where they stand
//! side by side (`crowd.rs`), or under them where they are a stack.

use std::collections::BTreeMap;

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

#[cfg(test)]
mod tests {
    use super::*;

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
