//! A choice of whose pieces an action is against (an enemy's Cultist captured, the enemy a battle
//! is fought with), made by a click on one of those pieces, for a game whose look names such
//! choices (`[action_panel] picks`: a choice's value, and the color whose pieces it names).
//! Nothing here names a game, and nothing here is Bevy's: `board::show_picks` gives the pieces a
//! click would choose by a red glow (`aura.rs`), and `play::click_at` takes a click on
//! one as all the gestures its selection still needs.
//!
//! A selection is chosen by a piece when what it still needs is clicks on the board, at most one
//! of them on a position, then such a choice: the action chosen already, and the position and
//! the enemy still to choose. The pieces it is against are those of the choice's color at that
//! position (the one its gestures click, or where the selection goes), of the kind its gestures
//! or the selection name, or else of a kind the look says its action is against
//! (`[action_panel] against`), or else of any kind.
//!
//! A sacrifice's piece (`[action_panel] offer`: a selection of an action it chooses by) is
//! picked the same way, among the seat's own pieces (`mine`, the color being played): what it
//! still needs is clicks on the board, at most one on a position and one on a kind of piece, and
//! the piece is of that kind where the selection clicks, or else where it stands (`from`).

use std::collections::{BTreeMap, BTreeSet};

use crate::appearance::ActionPanelLook;
use crate::net::api::{Gesture, LegalSelection, PieceOnBoard};
use crate::play::Turn;

/// What a click on a piece would choose: a selection's position, the color and kinds of piece it
/// is against (any, where none are named), and the gestures it still needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub cell: String,
    pub color: String,
    pub kinds: Vec<String>,
    pub gestures: Vec<Gesture>,
}

/// What a click on a piece would choose towards the selection being made: one for each selection
/// it may become that a click on a piece chooses (`look.picks`), none while something is taken up.
pub fn picks(turn: &Turn, look: &ActionPanelLook, mine: &str) -> Vec<Pick> {
    if (look.picks.is_empty() && look.offer.is_none()) || turn.taken().is_some() {
        return Vec::new();
    }
    let n = turn.gestures.len();
    let mut out: Vec<Pick> = Vec::new();
    for pick in turn
        .next_gestures()
        .into_iter()
        .filter_map(|(o, _)| pick_of(o, n, look, mine))
    {
        if !out.contains(&pick) {
            out.push(pick);
        }
    }
    out
}

/// The positions whose clicks go on only towards selections a click on a piece chooses: lit on
/// those pieces, not on the position.
pub fn only_picked(turn: &Turn, look: &ActionPanelLook) -> BTreeSet<String> {
    if (look.picks.is_empty() && look.offer.is_none()) || turn.taken().is_some() {
        return BTreeSet::new();
    }
    let n = turn.gestures.len();
    let mut picked = BTreeSet::new();
    let mut other = BTreeSet::new();
    for (o, _) in turn.next_gestures() {
        // Whose pieces does not change where they are.
        let pick = pick_of(o, n, look, "");
        let clicks = o.gestures[n..].iter().filter(|g| g.is_pos());
        match &pick {
            Some(p) => {
                picked.insert(p.cell.clone());
            }
            None => other.extend(clicks.map(|g| g.value.clone())),
        }
    }
    picked.difference(&other).cloned().collect()
}

/// What a click on a piece would choose towards `o`, after the `n` gestures made: none where it
/// is not chosen by one. A sacrifice's is of `mine`, the color being played.
fn pick_of(o: &LegalSelection, n: usize, look: &ActionPanelLook, mine: &str) -> Option<Pick> {
    let rest = o.gestures.get(n..)?;
    if look
        .offer
        .as_ref()
        .is_some_and(|offer| offer.choose.contains(&o.action))
    {
        return offered(o, rest, mine);
    }
    let (last, clicks) = rest.split_last()?;
    let color = look
        .picks
        .get(&last.value)
        .filter(|_| last.kind == "action")?;
    let positions: Vec<&Gesture> = clicks.iter().filter(|g| g.is_pos()).collect();
    let pieces: Vec<&Gesture> = clicks.iter().filter(|g| g.kind == "piece").collect();
    if positions.len() + pieces.len() != clicks.len() || positions.len() > 1 || pieces.len() > 1 {
        return None;
    }
    let cell = positions
        .first()
        .map(|g| g.value.clone())
        .or_else(|| o.to.clone())?;
    let kinds = match (pieces.first(), &o.piece) {
        (Some(g), _) => vec![g.value.clone()],
        (None, Some(piece)) => vec![piece.clone()],
        (None, None) => look.against.get(&o.action).cloned().unwrap_or_default(),
    };
    Some(Pick {
        cell,
        color: color.clone(),
        kinds,
        gestures: rest.to_vec(),
    })
}

/// What a click on one of the seat's own pieces chooses towards `o`, a sacrifice's selection
/// whose gestures still to make are `rest`: only clicks, at most one on a position and one on
/// a kind of piece, and at least one.
fn offered(o: &LegalSelection, rest: &[Gesture], mine: &str) -> Option<Pick> {
    let positions: Vec<&Gesture> = rest.iter().filter(|g| g.is_pos()).collect();
    let pieces: Vec<&Gesture> = rest.iter().filter(|g| g.kind == "piece").collect();
    if rest.is_empty()
        || positions.len() + pieces.len() != rest.len()
        || positions.len() > 1
        || pieces.len() > 1
    {
        return None;
    }
    let cell = positions
        .first()
        .map(|g| g.value.clone())
        .or_else(|| o.from.clone())?;
    let kinds = match (pieces.first(), &o.piece) {
        (Some(g), _) => vec![g.value.clone()],
        (None, Some(piece)) => vec![piece.clone()],
        (None, None) => Vec::new(),
    };
    Some(Pick {
        cell,
        color: mine.to_string(),
        kinds,
        gestures: rest.to_vec(),
    })
}

/// Whether a click on `piece` at `cell` chooses by it, and if so the gestures it makes: those of
/// the one pick it is of, or none where it is of several that want different gestures (two
/// selections against the same piece, told apart on the panel after a click on its position).
pub fn on_piece<'a>(
    picks: &'a [Pick],
    cell: &str,
    piece: &PieceOnBoard,
) -> Option<Option<&'a [Gesture]>> {
    let mut of = picks.iter().filter(|p| {
        p.cell == cell
            && p.color == piece.color
            && (p.kinds.is_empty() || p.kinds.contains(&piece.piece))
    });
    let first = of.next()?;
    Some(
        of.all(|p| p.gestures == first.gestures)
            .then_some(first.gestures.as_slice()),
    )
}

/// The picks by the pieces they are of, for a board's pieces: each position's pieces (`cells`)
/// that a click chooses by, by their place in the position's list.
pub fn by_piece<'a>(
    picks: &'a [Pick],
    cells: &BTreeMap<String, Vec<PieceOnBoard>>,
) -> BTreeMap<(String, usize), Option<&'a [Gesture]>> {
    let mut out = BTreeMap::new();
    for p in picks {
        let Some(stack) = cells.get(&p.cell) else {
            continue;
        };
        for (place, piece) in stack.iter().enumerate() {
            if let Some(gestures) = on_piece(picks, &p.cell, piece) {
                out.insert((p.cell.clone(), place), gestures);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::{LegalSelection, Selections};
    use crate::play::Outcome;

    fn g(kind: &str, value: &str) -> Gesture {
        Gesture {
            kind: kind.into(),
            value: value.into(),
        }
    }

    fn piece(kind: &str, color: &str) -> PieceOnBoard {
        PieceOnBoard {
            piece: kind.into(),
            color: color.into(),
        }
    }

    fn sel(action: &str, to: &str, piece: Option<&str>, gestures: Vec<Gesture>) -> LegalSelection {
        LegalSelection {
            notation: format!("{action}@{to}{gestures:?}"),
            action: action.into(),
            to: Some(to.into()),
            piece: piece.map(String::from),
            gestures,
            ..Default::default()
        }
    }

    fn look() -> ActionPanelLook {
        ActionPanelLook {
            picks: [("vs-cc", "blue"), ("vs-gc", "green")]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            against: [("capture".to_string(), vec!["cultist".to_string()])]
                .into_iter()
                .collect(),
            ..Default::default()
        }
    }

    fn turn(options: Vec<LegalSelection>) -> Turn {
        let mut t = Turn::new(0);
        t.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options,
            complete: false,
            may_end: false,
            state: None,
        });
        t
    }

    fn capture(to: &str, enemy: &str) -> LegalSelection {
        sel(
            "capture",
            to,
            None,
            vec![g("action", "capture"), g("pos", to), g("action", enemy)],
        )
    }

    #[test]
    fn once_the_action_is_chosen_the_enemy_pieces_it_is_against_are_picked_by_a_click() {
        let mut t = turn(vec![
            capture("africa", "vs-cc"),
            capture("africa", "vs-gc"),
            capture("asia", "vs-cc"),
            sel(
                "go",
                "asia",
                Some("ghoul"),
                vec![g("pos", "africa"), g("piece", "ghoul"), g("pos", "asia")],
            ),
        ]);
        // Before the action is chosen, nothing: a click on a piece moves it.
        assert!(picks(&t, &look(), "green").is_empty());
        assert_eq!(t.gesture(&g("action", "capture")), Outcome::Changed);
        let all = picks(&t, &look(), "green");
        assert_eq!(all.len(), 3);
        let cells: BTreeMap<String, Vec<PieceOnBoard>> = [
            (
                "africa".to_string(),
                vec![
                    piece("cultist", "blue"),
                    piece("ghoul", "red"),
                    piece("cultist", "green"),
                    piece("deep-one", "green"),
                ],
            ),
            ("asia".to_string(), vec![piece("cultist", "blue")]),
        ]
        .into_iter()
        .collect();
        let by = by_piece(&all, &cells);
        // Each enemy's Cultists, by the gestures that capture them; not the captor, nor a
        // monster the action is not against.
        assert_eq!(
            by.get(&("africa".into(), 0)),
            Some(&Some(&[g("pos", "africa"), g("action", "vs-cc")][..]))
        );
        assert_eq!(
            by.get(&("africa".into(), 2)),
            Some(&Some(&[g("pos", "africa"), g("action", "vs-gc")][..]))
        );
        assert_eq!(by.get(&("africa".into(), 1)), None);
        // Asia and Africa are clicked only towards a capture: lit on the pieces, not themselves.
        assert_eq!(
            only_picked(&t, &look()),
            ["africa".to_string(), "asia".to_string()]
                .into_iter()
                .collect()
        );
        assert_eq!(by.get(&("africa".into(), 3)), None);
        assert_eq!(
            by.get(&("asia".into(), 0)),
            Some(&Some(&[g("pos", "asia"), g("action", "vs-cc")][..]))
        );
        // A click on the position first leaves the choice of enemy there, still by a piece.
        assert_eq!(t.gesture(&g("pos", "africa")), Outcome::Changed);
        let after = picks(&t, &look(), "green");
        assert_eq!(after.len(), 2);
        assert!(
            after
                .iter()
                .all(|p| p.cell == "africa" && p.gestures.len() == 1)
        );
    }

    #[test]
    fn a_selection_that_names_its_piece_is_against_that_kind_and_without_the_look_any() {
        let t = turn(vec![
            // Another action against the enemy, whose look names no kinds: any of its pieces.
            sel(
                "battle",
                "africa",
                None,
                vec![g("pos", "africa"), g("action", "vs-cc")],
            ),
            // One that names the kind: only that.
            sel(
                "capture",
                "asia",
                Some("nightgaunt"),
                vec![
                    g("piece", "nightgaunt"),
                    g("pos", "asia"),
                    g("action", "vs-cc"),
                ],
            ),
            // A choice the look does not name, or more than one click on the board first: not
            // chosen by a piece.
            sel(
                "battle",
                "europe",
                None,
                vec![g("pos", "europe"), g("action", "vs-ys")],
            ),
            sel(
                "go",
                "europe",
                None,
                vec![g("pos", "europe"), g("pos", "arctic"), g("action", "vs-cc")],
            ),
        ]);
        let all = picks(&t, &look(), "green");
        assert_eq!(all.len(), 2, "{all:?}");
        // Europe is clicked towards selections that are not chosen by a piece too.
        assert_eq!(
            only_picked(&t, &look()),
            ["africa".to_string(), "asia".to_string()]
                .into_iter()
                .collect()
        );
        assert_eq!(all[0].kinds, Vec::<String>::new());
        assert_eq!(all[1].kinds, vec!["nightgaunt".to_string()]);
        assert_eq!(
            on_piece(&all, "africa", &piece("flying-polyp", "blue")),
            Some(Some(&[g("pos", "africa"), g("action", "vs-cc")][..]))
        );
        assert_eq!(on_piece(&all, "asia", &piece("cultist", "blue")), None);
        assert!(on_piece(&all, "asia", &piece("nightgaunt", "blue")).is_some());
    }

    #[test]
    fn a_piece_two_selections_are_against_with_different_gestures_is_lit_but_chooses_nothing_by_itself()
     {
        let t = turn(vec![
            sel(
                "capture",
                "africa",
                None,
                vec![
                    g("pos", "africa"),
                    g("piece", "cultist"),
                    g("action", "vs-cc"),
                ],
            ),
            sel(
                "dreams",
                "africa",
                None,
                vec![g("pos", "africa"), g("action", "vs-cc")],
            ),
        ]);
        let all = picks(&t, &look(), "green");
        assert_eq!(
            on_piece(&all, "africa", &piece("cultist", "blue")),
            Some(None)
        );
    }

    #[test]
    fn a_piece_offered_up_is_picked_among_the_seats_own_where_it_stands() {
        let offer_at = |at: &str| LegalSelection {
            notation: format!("offer:acolyte@{at}"),
            action: "offer".into(),
            from: Some(at.into()),
            piece: Some("acolyte".into()),
            gestures: vec![g("action", "offer"), g("piece", "acolyte"), g("pos", at)],
            ..Default::default()
        };
        let offer = ActionPanelLook {
            offer: Some(crate::appearance::OfferLook {
                choose: vec!["offer".into()],
                take: vec!["burn".into()],
            }),
            ..Default::default()
        };
        let t = turn(vec![offer_at("a1"), offer_at("b2")]);
        let all = picks(&t, &offer, "red");
        assert_eq!(all.len(), 2);
        assert_eq!(
            on_piece(&all, "a1", &piece("acolyte", "red")),
            Some(Some(&[g("pos", "a1")][..])),
            "the action and the kind are taken already"
        );
        assert_eq!(on_piece(&all, "a1", &piece("acolyte", "blue")), None);
        assert_eq!(on_piece(&all, "a1", &piece("tower", "red")), None);
        assert_eq!(
            only_picked(&t, &offer),
            ["a1", "b2"].map(String::from).into()
        );
    }

    #[test]
    fn nothing_is_picked_without_the_looks_picks() {
        let t = turn(vec![capture("africa", "vs-cc")]);
        assert!(picks(&t, &ActionPanelLook::default(), "green").is_empty());
    }
}
