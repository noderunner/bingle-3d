//! What the last figure moved was, where from and where to, and what the moves of this turn have come to so far:
//! what the slate past the board's far edge says as a hand has put one down (`moved_slate.rs`). No Bevy systems
//! in it, and all of it the server's words: what is spent is what the seat's counter has fallen by, of the
//! counter the look's words of what a choice costs name (`[action_panel.costs]`).

use crate::appearance::ActionPanelLook;
use crate::net::api::{GameInfo, Position};
use crate::play::{Stage, Turn};
use crate::table::Table;

/// A figure moved: its kind, what players call it, and the names of where it came from and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub piece: String,
    pub label: String,
    pub from: String,
    pub to: String,
    /// The counter's name and how much of it the moves have cost, where the look says which that is.
    pub spent: Option<(String, i64)>,
}

/// The last selection of the move being built, if it moved a figure from one place to another and the server
/// has said what that comes to; nothing while it is asked.
pub fn step(table: &Table, turn: &Turn, look: Option<&ActionPanelLook>) -> Option<Step> {
    if !matches!(turn.stage, Stage::Choosing | Stage::Ready) {
        return None;
    }
    let info = &table.info;
    let last = turn.made.last()?;
    let (from, to) = (last.from.as_deref()?, last.to.as_deref()?);
    let piece = last.piece.as_deref().or_else(|| {
        let named = last.gestures.iter().find(|g| g.kind == "piece")?;
        Some(named.value.as_str())
    })?;
    // Another seat's that this one moves (`kind@color`).
    let piece = piece.split('@').next().unwrap_or(piece);
    // From the first of the moves on: what was done before them is not theirs.
    let first = turn.made.iter().position(|s| s.action == last.action)?;
    let spent = (|| {
        let seat = table.yours()?.seat;
        let words = &look?.costs.as_ref()?.words;
        let before = turn.preview_before(first).unwrap_or(&table.state.state);
        spent(seat, words, before, turn.preview()?)
    })();
    Some(Step {
        piece: piece.to_string(),
        label: piece_name(info, piece),
        from: place_name(info, from),
        to: place_name(info, to),
        spent,
    })
}

/// How much less a seat has than `before` of the counter `words` name.
fn spent(seat: u32, words: &str, before: &Position, now: &Position) -> Option<(String, i64)> {
    let words = words.to_lowercase();
    let (id, label, had) = before
        .view_counters(seat)
        .into_iter()
        .find(|(_, label, _)| words.contains(&label.to_lowercase()))?;
    let (_, has) = now.view_count(seat, id)?;
    Some((label.to_string(), had - has))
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

    #[test]
    fn a_step_is_told_in_the_servers_words_with_what_all_of_them_have_cost() {
        let (table, look) = (table(9), look());
        let mut turn = turn();
        assert_eq!(step(&table, &turn, Some(&look)), None);
        make(&mut turn, 0);
        assert_eq!(
            step(&table, &turn, Some(&look)),
            None,
            "the server is asked"
        );
        answered(&mut turn, 8);
        let told = |piece: &str, label: &str, from: &str, to: &str, spent: i64| Step {
            piece: piece.into(),
            label: label.into(),
            from: from.into(),
            to: to.into(),
            spent: Some(("Grain".into(), spent)),
        };
        assert_eq!(
            step(&table, &turn, Some(&look)),
            Some(told("ox", "Plough Ox", "Low Meadow", "Mill Pond", 1))
        );
        // The next one costs two more: three so far. What has no name is called by its id.
        make(&mut turn, 1);
        answered(&mut turn, 6);
        assert_eq!(
            step(&table, &turn, Some(&look)),
            Some(told("hen", "hen", "Mill Pond", "c3", 3))
        );
        // A look that does not say what choices cost: the step, and nothing of that.
        let plain = step(&table, &turn, Some(&ActionPanelLook::default())).unwrap();
        assert_eq!((plain.label.as_str(), plain.spent), ("hen", None));
    }

    #[test]
    fn what_was_done_before_the_moves_is_not_their_cost() {
        let (table, look) = (table(9), look());
        let mut turn = turn();
        make(&mut turn, 2);
        answered(&mut turn, 4);
        make(&mut turn, 0);
        answered(&mut turn, 3);
        let step = step(&table, &turn, Some(&look)).unwrap();
        assert_eq!(step.spent, Some(("Grain".into(), 1)));
    }
}
