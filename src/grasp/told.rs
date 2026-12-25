//! What figures the move being built has moved, where from and where to, and what that has come to so far: what
//! the slate past the board's far edge says as a hand has put one down (`moved_slate.rs`). No Bevy systems in
//! it, and all of it the server's words: what is spent is what the seat's counter has fallen by, of the counter
//! the look's words of what a choice costs name (`[action_panel.costs]`).

use crate::appearance::ActionPanelLook;
use crate::net::api::{GameInfo, LegalSelection, Position};
use crate::play::{Stage, Turn};
use crate::table::Table;

/// Figures of one kind that went the same way: how many, whose they are where they are another seat's, what
/// players call them, and the names of where they came from and where they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Went {
    pub count: usize,
    pub piece: String,
    pub color: Option<String>,
    pub label: String,
    pub from: String,
    pub to: String,
}

/// All that the moves have come to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moves {
    /// In the order the first of each was made.
    pub went: Vec<Went>,
    /// What they have cost, where the look says of which counter that is.
    pub spent: Option<Spent>,
}

/// How much of a counter is spent: its id, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spent {
    pub counter: String,
    pub label: String,
    pub count: i64,
}

/// Which figure a selection moves (`kind`, or `kind@color` of another seat's), from where and to where, if it
/// moves one from one place to another.
fn moves(made: &LegalSelection) -> Option<(&str, &str, &str)> {
    let piece = made.piece.as_deref().or_else(|| {
        let named = made.gestures.iter().find(|g| g.kind == "piece")?;
        Some(named.value.as_str())
    })?;
    Some((piece, made.from.as_deref()?, made.to.as_deref()?))
}

/// What the move being built has moved, once the server has said what that comes to: with the last selection
/// that moved a figure, all that are of the same action. Nothing while the server is asked.
pub fn told(table: &Table, turn: &Turn, look: Option<&ActionPanelLook>) -> Option<Moves> {
    if !matches!(turn.stage, Stage::Choosing | Stage::Ready) {
        return None;
    }
    let info = &table.info;
    let last = turn.made.iter().rev().find(|s| moves(s).is_some())?;
    let of_it = |s: &LegalSelection| s.action == last.action;
    let mut went: Vec<Went> = Vec::new();
    for (piece, from, to) in turn.made.iter().filter(|s| of_it(s)).filter_map(moves) {
        let (piece, color) = match piece.split_once('@') {
            Some((piece, color)) => (piece, Some(color.to_string())),
            None => (piece, None),
        };
        let one = Went {
            count: 1,
            piece: piece.to_string(),
            color,
            label: piece_name(info, piece),
            from: place_name(info, from),
            to: place_name(info, to),
        };
        let same = |w: &&mut Went| {
            Went {
                count: 1,
                ..(*w).clone()
            } == one
        };
        match went.iter_mut().find(same) {
            Some(same) => same.count += 1,
            None => went.push(one),
        }
    }
    // From the first of the moves on: what was done before them is not theirs.
    let first = turn.made.iter().position(of_it)?;
    let spent = (|| {
        let seat = table.yours()?.seat;
        let words = &look?.costs.as_ref()?.words;
        let before = turn.preview_before(first).unwrap_or(&table.state.state);
        spent(seat, words, before, turn.preview()?)
    })();
    Some(Moves { went, spent })
}

/// How much less a seat has than `before` of the counter `words` name.
fn spent(seat: u32, words: &str, before: &Position, now: &Position) -> Option<Spent> {
    let words = words.to_lowercase();
    let (id, label, had) = before
        .view_counters(seat)
        .into_iter()
        .find(|(_, label, _)| words.contains(&label.to_lowercase()))?;
    let (_, has) = now.view_count(seat, id)?;
    Some(Spent {
        counter: id.to_string(),
        label: label.to_string(),
        count: had - has,
    })
}

fn piece_name(info: &GameInfo, piece: &str) -> String {
    (info.pieces.iter().find(|p| p.id == piece))
        .filter(|p| !p.label.is_empty())
        .map_or_else(|| piece.to_string(), |p| p.label.clone())
}

fn place_name(info: &GameInfo, place: &str) -> String {
    (info.board.positions.iter().find(|p| p.id == place))
        .filter(|p| !p.name.is_empty())
        .map_or_else(|| place.to_string(), |p| p.name.clone())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::appearance::CostsLook;
    use crate::net::api::{Gesture, LegalSelection, Selections};
    use serde_json::json;

    /// A made-up game at a table whose first seat is the player's, with `grain` of what its moves cost.
    pub(crate) fn table(grain: i64) -> Table {
        let mut table = crate::table::tests::table(0);
        table.info.board.positions = serde_json::from_value(json!([
            {"id": "a1", "x": 0, "y": 0, "name": "Low Meadow"},
            {"id": "b2", "x": 1, "y": 0, "name": "Mill Pond"},
            {"id": "c3", "x": 2, "y": 0},
        ]))
        .unwrap();
        table.info.pieces =
            serde_json::from_value(json!([{"type": "ox", "label": "Plough Ox"}, {"type": "hen"}]))
                .unwrap();
        for seat in &mut table.game.seats {
            seat.yours = seat.seat == 1;
        }
        table.state.state = position(grain);
        table
    }

    fn position(grain: i64) -> Position {
        let ext = json!({"view": {"seats": {"1": {"counters": [
            {"id": "songs", "label": "Songs", "value": 4},
            {"id": "grain", "label": "Grain", "value": grain},
        ]}}}});
        serde_json::from_value(json!({"cells": {}, "ext": ext})).unwrap()
    }

    pub(crate) fn look() -> ActionPanelLook {
        ActionPanelLook {
            costs: Some(CostsLook {
                view: "costs".into(),
                words: "{} Grain".into(),
            }),
            ..Default::default()
        }
    }

    fn drive(action: &str, piece: &str, from: &str, to: &str) -> LegalSelection {
        LegalSelection {
            notation: format!("{action}:{piece}@{from}>{to}"),
            action: action.into(),
            from: Some(from.into()),
            to: Some(to.into()),
            gestures: vec![
                Gesture::pos(from),
                Gesture {
                    kind: "piece".into(),
                    value: piece.into(),
                },
                Gesture::pos(to),
            ],
            ..Default::default()
        }
    }

    fn all() -> Vec<LegalSelection> {
        vec![
            drive("drive", "ox", "a1", "b2"),
            drive("drive", "hen@blue", "b2", "c3"),
            drive("sow", "ox", "a1", "c3"),
            LegalSelection {
                notation: "rest@c3".into(),
                action: "rest".into(),
                gestures: vec![Gesture::pos("c3")],
                ..Default::default()
            },
        ]
    }

    pub(crate) fn turn() -> Turn {
        let mut turn = Turn::new(0);
        turn.answered(answer(vec![], None));
        turn
    }

    fn answer(made: Vec<String>, state: Option<Position>) -> Selections {
        Selections {
            seat: 1,
            ply: 0,
            made,
            options: all(),
            complete: false,
            may_end: true,
            state,
        }
    }

    /// Makes the `n`th of what may be done, and nothing more: the server is asked.
    pub(crate) fn make(turn: &mut Turn, n: usize) {
        turn.enter_all(&all()[n].gestures);
        assert_eq!(turn.stage, Stage::Asking);
    }

    /// The server's answer, with so much grain left.
    pub(crate) fn answered(turn: &mut Turn, grain: i64) {
        let made = turn.made.iter().map(|m| m.notation.clone()).collect();
        turn.answered(answer(made, Some(position(grain))));
    }

    pub(crate) fn spent_grain(count: i64) -> Spent {
        Spent {
            counter: "grain".into(),
            label: "Grain".into(),
            count,
        }
    }

    fn went(count: usize, piece: &str, label: &str, from: &str, to: &str) -> Went {
        Went {
            count,
            piece: piece.into(),
            color: None,
            label: label.into(),
            from: from.into(),
            to: to.into(),
        }
    }

    #[test]
    fn moves_are_told_in_the_servers_words_with_what_all_of_them_have_cost() {
        let (table, look) = (table(9), look());
        let mut turn = turn();
        let grain = |n: i64| Some(spent_grain(n));
        assert_eq!(told(&table, &turn, Some(&look)), None);
        make(&mut turn, 0);
        let asked = told(&table, &turn, Some(&look));
        assert_eq!(asked, None, "the server is asked");
        answered(&mut turn, 8);
        let ox = |n| went(n, "ox", "Plough Ox", "Low Meadow", "Mill Pond");
        let all = told(&table, &turn, Some(&look)).unwrap();
        assert_eq!((all.went, all.spent), (vec![ox(1)], grain(1)));
        // The next one costs two more: three so far. What has no name is called by its id, and what is another
        // seat's is known for theirs.
        make(&mut turn, 1);
        answered(&mut turn, 6);
        let hen = Went {
            color: Some("blue".into()),
            ..went(1, "hen", "hen", "Mill Pond", "c3")
        };
        let all = told(&table, &turn, Some(&look)).unwrap();
        assert_eq!((all.went, all.spent), (vec![ox(1), hen.clone()], grain(3)));
        // One more of a kind that went the same way is counted with it.
        make(&mut turn, 0);
        answered(&mut turn, 5);
        let all = told(&table, &turn, Some(&look)).unwrap();
        assert_eq!((all.went, all.spent), (vec![ox(2), hen], grain(4)));
        // A look that does not say what choices cost: the moves, and nothing of that.
        let plain = told(&table, &turn, Some(&ActionPanelLook::default())).unwrap();
        assert_eq!((plain.went.len(), plain.spent), (2, None));
    }

    #[test]
    fn what_was_done_before_the_moves_is_not_theirs_and_what_moves_nothing_hides_none() {
        let (table, look) = (table(9), look());
        let mut turn = turn();
        make(&mut turn, 2);
        answered(&mut turn, 4);
        make(&mut turn, 0);
        answered(&mut turn, 3);
        let ox = went(1, "ox", "Plough Ox", "Low Meadow", "Mill Pond");
        let spent = Some(spent_grain(1));
        let all = told(&table, &turn, Some(&look)).unwrap();
        assert_eq!((&all.went, &all.spent), (&vec![ox], &spent));
        make(&mut turn, 3);
        answered(&mut turn, 3);
        assert_eq!(told(&table, &turn, Some(&look)), Some(all));
    }
}
