//! Like pieces of a region, which are one another's stand-ins. A move that takes a piece out of
//! a store of alike pieces (a pool of marbles beside the board, a column for each color) is
//! listed by the server once, from one position of the store, whichever piece the player
//! means: they are all the same, and the move has one notation. So a click (or the start of a
//! drag) on another position of the same region, holding the same pieces, counts as the click
//! the gestures name, and the piece the player took is the one that moves (`Turn::stand_in`,
//! drawn by `board::show_turn`). The move sent is exactly the one the server listed.
//!
//! A region is such a store only while it is one: the positions of it that hold anything all
//! hold the same pieces, and no selection offered puts anything in it (a region of the board's
//! own squares has moves into it, and other pieces). The position the gestures name gives its
//! piece to a selection that moves it out of the region (to a position, not taken away in
//! place). Anything else, a board's cells included, is never anybody's stand-in. No Bevy in it.

use std::collections::{BTreeMap, BTreeSet};

use crate::net::api::{LegalSelection, PieceOnBoard};

/// For each position whose piece stands in for one the gestures name, the position named:
/// `named` the positions a click is taken on now (`Turn::targets`), `options` the selections
/// offered, `regions` the board's, `cells` the position's pieces. A position named is never a
/// stand-in itself; of several it could stand in for, the first in the region's order.
pub fn stand_ins(
    named: &BTreeSet<String>,
    options: &[LegalSelection],
    regions: &BTreeMap<String, Vec<String>>,
    cells: &BTreeMap<String, Vec<PieceOnBoard>>,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for region in regions.values() {
        if !is_store(region, options, cells) {
            continue;
        }
        for from in region.iter().filter(|p| named.contains(*p)) {
            let moved_out = options.iter().any(|o| {
                o.from.as_ref() == Some(from)
                    && o.to.as_ref().is_some_and(|to| !region.contains(to))
            });
            let Some(stack) = cells.get(from).filter(|s| !s.is_empty()) else {
                continue;
            };
            if !moved_out {
                continue;
            }
            for other in region {
                if other != from && !named.contains(other) && cells.get(other) == Some(stack) {
                    out.entry(other.clone()).or_insert_with(|| from.clone());
                }
            }
        }
    }
    out
}

/// Whether `region` is a store of alike pieces now: what stands on its positions is the same
/// everywhere something does, and no selection offered puts, aims, passes or takes anything
/// there.
fn is_store(
    region: &[String],
    options: &[LegalSelection],
    cells: &BTreeMap<String, Vec<PieceOnBoard>>,
) -> bool {
    let mut held = region
        .iter()
        .filter_map(|p| cells.get(p).filter(|s| !s.is_empty()));
    let Some(first) = held.next() else {
        return false;
    };
    if held.any(|s| s != first) {
        return false;
    }
    let inside = |p: &String| region.contains(p);
    !options.iter().any(|o| {
        o.to.as_ref().is_some_and(inside)
            || o.aim.as_ref().is_some_and(inside)
            || o.path.iter().any(inside)
            || o.captures.iter().any(inside)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::Gesture;

    fn piece(piece: &str, color: &str) -> PieceOnBoard {
        PieceOnBoard {
            piece: piece.into(),
            color: color.into(),
        }
    }

    /// A selection that takes the piece on `from` to `to`, by a click on each.
    fn take(from: &str, to: &str) -> LegalSelection {
        LegalSelection {
            notation: format!("{from}{to}"),
            action: "place".into(),
            from: Some(from.into()),
            to: Some(to.into()),
            gestures: vec![Gesture::pos(from), Gesture::pos(to)],
            ..Default::default()
        }
    }

    /// A row of four pebbles off the board (`s1`…`s4`), a row of two stones (`t1`, `t2`), and
    /// the board's two cells `b1` and `b2`, each in a region of its own.
    fn store() -> (
        BTreeMap<String, Vec<String>>,
        BTreeMap<String, Vec<PieceOnBoard>>,
    ) {
        let names = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let regions = BTreeMap::from([
            ("row-a".to_string(), names(&["s1", "s2", "s3", "s4"])),
            ("row-b".to_string(), names(&["t1", "t2"])),
            ("field".to_string(), names(&["b1", "b2"])),
        ]);
        let mut cells = BTreeMap::new();
        for s in ["s1", "s2", "s3"] {
            cells.insert(s.to_string(), vec![piece("pebble", "white")]);
        }
        for t in ["t1", "t2"] {
            cells.insert(t.to_string(), vec![piece("pebble", "black")]);
        }
        (regions, cells)
    }

    fn named(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn each_like_piece_of_the_region_stands_in_for_the_one_named() {
        let (regions, cells) = store();
        let options = [take("s1", "b1"), take("s1", "b2")];
        let out = stand_ins(&named(&["s1"]), &options, &regions, &cells);
        assert_eq!(
            out,
            BTreeMap::from([
                ("s2".to_string(), "s1".to_string()),
                ("s3".to_string(), "s1".to_string()),
            ]),
            "not s4, where nothing stands, nor the other row's"
        );
    }

    #[test]
    fn another_kind_or_color_another_region_or_the_boards_cells_stand_in_for_nothing() {
        let (regions, mut cells) = store();
        // Another kind in the same row: not a store of alike pieces any more.
        let mut mixed = cells.clone();
        mixed.insert("s3".into(), vec![piece("ring", "white")]);
        let options = [take("s1", "b1"), take("t1", "b2")];
        let out = stand_ins(&named(&["s1", "t1"]), &options, &regions, &mixed);
        assert_eq!(
            out,
            BTreeMap::from([("t2".to_string(), "t1".to_string())]),
            "only the other row's"
        );
        // A like piece outside any region stands in for nothing.
        cells.insert("x9".into(), vec![piece("pebble", "white")]);
        let out = stand_ins(&named(&["s1"]), &options, &regions, &cells);
        assert!(!out.contains_key("x9"));
        // The board's cells: pieces there that a move goes into are never stand-ins.
        cells.insert("b1".into(), vec![piece("pebble", "white")]);
        let options = [take("b1", "b2")];
        cells.insert("b2".into(), vec![piece("pebble", "white")]);
        let options_into = [take("b1", "s4")];
        assert!(stand_ins(&named(&["b1"]), &options, &regions, &cells).is_empty());
        assert!(
            stand_ins(&named(&["s1"]), &options_into, &regions, &cells).is_empty(),
            "a move into the row: no stand-ins there"
        );
    }

    #[test]
    fn a_piece_taken_away_in_place_has_no_stand_in() {
        let (regions, cells) = store();
        let remove = LegalSelection {
            notation: "xs1".into(),
            action: "remove".into(),
            from: Some("s1".into()),
            gestures: vec![Gesture::pos("s1")],
            ..Default::default()
        };
        assert!(stand_ins(&named(&["s1"]), &[remove], &regions, &cells).is_empty());
    }
}
