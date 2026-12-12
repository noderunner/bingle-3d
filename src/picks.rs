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
//!
//! A piece of the seat's own that a selection names by its kind and where it stands (`from`),
//! with no click on a position of its own (a hit a battle's side takes, assigned to a unit),
//! is chosen by a click on one of that kind there ([`named_from`]), and glows in the seat's
//! paint.
//!
//! A piece the seat moves (`[action_panel] moves`: a selection of an action it moves by) is
//! picked up the same way, among the seat's own pieces, while the player is moving: once the
//! panel's icon for those selections is chosen (`Turn::prefer`), or with nothing chosen yet
//! after one is made ([`moving`]). What its selection still needs is a click on where it stands,
//! one on its kind and one on where it goes; a click on it makes the first two, and where it
//! may go is lit. Where one of its kind there moves by a gesture of another name (the one that
//! holds a post there, which leaves it), a click moves one by the gesture of its own name.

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
    /// Whether it is a piece of the seat's own the move goes on with (one it moves by
    /// `[action_panel] moves`, one that must fall back, one a hit is assigned to), not one an
    /// action is against or offers up: it glows in the seat's paint.
    pub moves: bool,
}

/// What a click on a piece would choose towards the selection being made: one for each selection
/// it may become that a click on a piece chooses (`look.picks`), none while something is taken up.
pub fn picks(turn: &Turn, look: &ActionPanelLook, mine: &str) -> Vec<Pick> {
    if !picks_any(look) || turn.taken().is_some() {
        return Vec::new();
    }
    let n = turn.gestures.len();
    let moving = moving(turn, look);
    let mut out: Vec<Pick> = falls_back(turn, mine).into_iter().collect();
    for pick in turn
        .next_gestures()
        .into_iter()
        .filter_map(|(o, _)| pick_of(o, n, look, mine, moving).or_else(|| named_from(o, n, mine)))
    {
        if !out.contains(&pick) {
            out.push(pick);
        }
    }
    // A piece moved by the gesture of its own kind's name, where another of them may move by
    // another's (one that holds a post there, which leaves it).
    let own = |p: &Pick| {
        p.gestures
            .get(1)
            .is_some_and(|g| p.kinds.contains(&g.value))
    };
    let all = out.clone();
    out.retain(|p| {
        !p.moves
            || own(p)
            || !all
                .iter()
                .any(|q| q.moves && own(q) && (&q.cell, &q.kinds) == (&p.cell, &p.kinds))
    });
    out
}

/// The piece every click moves where the selections do not have it clicked
/// (`Turn::unclicked_from`: a unit that must fall back, where it may go), of the one kind they
/// name: it glows as one the seat moves, and a click on it picks it up. None where they name no
/// kind, or several.
fn falls_back(turn: &Turn, mine: &str) -> Option<Pick> {
    let from = turn.unclicked_from()?;
    let mut kinds: Vec<&str> = turn
        .next_gestures()
        .iter()
        .map(|(o, _)| o.piece.as_deref())
        .collect::<Option<Vec<&str>>>()?;
    kinds.dedup();
    let [kind] = kinds[..] else {
        return None;
    };
    Some(Pick {
        cell: from.to_string(),
        color: mine.to_string(),
        kinds: vec![kind.to_string()],
        gestures: vec![Gesture::pos(from)],
        moves: true,
    })
}

/// What a click on one of the seat's own pieces chooses towards `o`, a selection that names a
/// kind of piece and where it stands (`from`) but has no click on a position of its own (a hit
/// a battle's side takes, assigned to one of its units there): a click on one of that kind
/// there makes the gestures still to make, whose choice of a piece is of that kind. It glows as
/// one the seat moves does.
fn named_from(o: &LegalSelection, n: usize, mine: &str) -> Option<Pick> {
    let rest = o.gestures.get(n..)?;
    let (from, kind) = (o.from.as_ref()?, o.piece.as_ref()?);
    let mut pieces = rest.iter().filter(|g| g.kind == "piece");
    let (Some(named), None) = (pieces.next(), pieces.next()) else {
        return None;
    };
    if named.value != *kind || rest.iter().any(Gesture::is_pos) {
        return None;
    }
    Some(Pick {
        cell: from.clone(),
        color: mine.to_string(),
        kinds: vec![kind.clone()],
        gestures: rest.to_vec(),
        moves: true,
    })
}

/// Whether the look names any choice a click on a piece makes.
fn picks_any(look: &ActionPanelLook) -> bool {
    !look.picks.is_empty() || look.offer.is_some() || !look.moves.is_empty()
}

/// Whether the player is moving pieces by the look's `moves`: its icon chosen on the panel
/// (`Turn::prefer`), or nothing chosen yet after the last selection made, one of them.
pub fn moving(turn: &Turn, look: &ActionPanelLook) -> bool {
    let of = |action: &String| look.moves.contains(action);
    turn.prefer.iter().any(of)
        || turn.gestures.is_empty() && turn.made.last().is_some_and(|s| of(&s.action))
}

/// Whether the pieces the move picks of `picks` at `cell` choose by include `piece`, which then
/// glows in the seat's paint: every pick of it picks it up to move it.
pub fn moves_piece(picks: &[Pick], cell: &str, piece: &PieceOnBoard) -> bool {
    let mut of = picks.iter().filter(|p| {
        p.cell == cell
            && p.color == piece.color
            && (p.kinds.is_empty() || p.kinds.contains(&piece.piece))
    });
    of.next().is_some_and(|first| first.moves) && of.all(|p| p.moves)
}

/// The positions whose clicks go on only towards selections a click on a piece chooses: lit on
/// those pieces, not on the position.
pub fn only_picked(turn: &Turn, look: &ActionPanelLook) -> BTreeSet<String> {
    if !picks_any(look) || turn.taken().is_some() {
        return BTreeSet::new();
    }
    let n = turn.gestures.len();
    let moving = moving(turn, look);
    let mut picked = BTreeSet::new();
    let mut other = BTreeSet::new();
    for (o, _) in turn.next_gestures() {
        // An action chosen on the panel: the others' clicks wait.
        if !turn.prefer.is_empty() && !turn.prefer.contains(&o.action) {
            continue;
        }
        // Whose pieces does not change where they are.
        let pick = pick_of(o, n, look, "", moving);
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
/// is not chosen by one. A sacrifice's is of `mine`, the color being played, and so is a move's,
/// while the player is `moving`.
fn pick_of(
    o: &LegalSelection,
    n: usize,
    look: &ActionPanelLook,
    mine: &str,
    moving: bool,
) -> Option<Pick> {
    let rest = o.gestures.get(n..)?;
    if look.moves.contains(&o.action) {
        return moving.then(|| moved(o, rest, mine)).flatten();
    }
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
        moves: false,
    })
}

/// What a click on one of the seat's own pieces picks up towards `o`, a move's selection whose
/// gestures still to make are `rest`: a click on where it stands, one on its kind, and one on
/// where it goes, which is left to the player. Of the kind the selection names, else the one
/// clicked.
fn moved(o: &LegalSelection, rest: &[Gesture], mine: &str) -> Option<Pick> {
    let [from, kind, to] = rest else {
        return None;
    };
    if !from.is_pos() || kind.kind != "piece" || !to.is_pos() {
        return None;
    }
    Some(Pick {
        cell: from.value.clone(),
        color: mine.to_string(),
        kinds: vec![o.piece.clone().unwrap_or_else(|| kind.value.clone())],
        gestures: rest[..2].to_vec(),
        moves: true,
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
        moves: false,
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
    fn a_piece_that_must_fall_back_where_it_may_go_glows_and_a_click_picks_it_up() {
        // Each selection names the piece and where it goes, and where it stands without a click
        // there: the kind is the only other choice, taken for the player.
        let back = |kind: &str, to: &str, from: Option<&str>| LegalSelection {
            from: from.map(String::from),
            ..sel(
                "fall-back",
                to,
                Some(kind),
                vec![g("piece", kind), g("pos", to)],
            )
        };
        let mut t = turn(vec![
            back("imp", "north", Some("middle")),
            back("imp", "south", Some("middle")),
        ]);
        let look = ActionPanelLook::default();
        assert_eq!(
            picks(&t, &look, "teal"),
            [],
            "only for a look that picks by pieces"
        );
        let look = ActionPanelLook {
            moves: vec!["walk".into()],
            ..Default::default()
        };
        let all = picks(&t, &look, "teal");
        assert_eq!(
            all,
            [Pick {
                cell: "middle".into(),
                color: "teal".into(),
                kinds: vec!["imp".into()],
                gestures: vec![Gesture::pos("middle")],
                moves: true,
            }]
        );
        assert!(moves_piece(&all, "middle", &piece("imp", "teal")));
        assert!(!moves_piece(&all, "middle", &piece("ogre", "teal")));
        // A click on it picks it up, and one where it may go takes it there.
        assert_eq!(t.gesture(&Gesture::pos("middle")), Outcome::Changed);
        assert_eq!(t.lifted(), Some("middle"));
        assert_eq!(t.gesture(&Gesture::pos("south")), Outcome::Ask);
        // Not where the selections do not say where it stands, nor where they name two kinds.
        let unknown = turn(vec![back("imp", "north", None), back("imp", "south", None)]);
        assert_eq!(picks(&unknown, &look, "teal"), []);
        let two = turn(vec![
            back("imp", "north", Some("middle")),
            back("ogre", "south", Some("middle")),
        ]);
        assert!(
            picks(&two, &look, "teal")
                .iter()
                .all(|p| p.kinds.is_empty() || p.cell != "middle")
        );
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
    fn a_piece_the_seat_moves_is_picked_up_where_it_stands_while_the_player_is_moving() {
        let step = |action: &str, kind: &str, by: &str, from: &str, to: &str| LegalSelection {
            notation: format!("{action}:{kind}@{from}>{to}"),
            action: action.into(),
            from: Some(from.into()),
            to: Some(to.into()),
            piece: Some(kind.into()),
            gestures: vec![g("pos", from), g("piece", by), g("pos", to)],
            ..Default::default()
        };
        let moves = ActionPanelLook {
            moves: vec!["step".into(), "leave".into()],
            ..Default::default()
        };
        let options = vec![
            step("step", "acolyte", "acolyte", "a1", "b2"),
            step("step", "acolyte", "acolyte", "a1", "c3"),
            // The one on a post leaves it, by a gesture of another name.
            step("leave", "acolyte", "gate:acolyte", "a1", "b2"),
            step("step", "beast", "beast", "d4", "b2"),
            // Another action whose click is on a1: lit there, until the moves are chosen.
            sel(
                "call",
                "a1",
                None,
                vec![g("action", "call"), g("pos", "a1")],
            ),
        ];
        // Nothing chosen: nothing glows, and the positions are lit as ever.
        let mut t = turn(options.clone());
        assert!(picks(&t, &moves, "red").is_empty());
        assert!(only_picked(&t, &moves).is_empty());
        // Its icon chosen: each piece that may move, by its own kind's gesture.
        t.prefer = vec!["step".into(), "leave".into()];
        let all = picks(&t, &moves, "red");
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(
            on_piece(&all, "a1", &piece("acolyte", "red")),
            Some(Some(&[g("pos", "a1"), g("piece", "acolyte")][..])),
            "where it goes is left to the player"
        );
        assert!(moves_piece(&all, "a1", &piece("acolyte", "red")));
        assert!(moves_piece(&all, "d4", &piece("beast", "red")));
        assert_eq!(on_piece(&all, "a1", &piece("acolyte", "blue")), None);
        assert_eq!(
            only_picked(&t, &moves),
            ["a1", "d4"].map(String::from).into()
        );
        // The one on a post alone: it leaves it.
        let mut alone = turn(vec![step("leave", "acolyte", "gate:acolyte", "a1", "b2")]);
        alone.prefer = vec!["step".into()];
        assert_eq!(
            picks(&alone, &moves, "red")[0].gestures,
            [g("pos", "a1"), g("piece", "gate:acolyte")]
        );
        // After a move is made, while nothing is chosen towards the next: still moving.
        let mut on = turn(options);
        on.made = vec![step("step", "beast", "beast", "d4", "b2")];
        assert!(moving(&on, &moves));
        assert_eq!(picks(&on, &moves, "red").len(), 2);
        on.made = vec![capture("africa", "vs-cc")];
        assert!(!moving(&on, &moves));
    }

    #[test]
    fn a_hit_assigned_to_a_kind_where_it_stands_is_picked_by_a_click_on_one_of_them() {
        // Each selection names a kind and where it stands, and has no click on a position: the
        // kind is chosen on the panel, or by a click on one of them there.
        let hit = |kind: &str, value: &str, from: Option<&str>| LegalSelection {
            notation: format!("hit:{value}"),
            action: "hit".into(),
            from: from.map(String::from),
            piece: Some(kind.into()),
            gestures: vec![g("piece", value)],
            ..Default::default()
        };
        let look = ActionPanelLook {
            moves: vec!["walk".into()],
            ..Default::default()
        };
        let mut t = turn(vec![
            hit("imp", "imp", Some("hill")),
            hit("ogre", "ogre", Some("hill")),
        ]);
        let all = picks(&t, &look, "teal");
        assert_eq!(
            all,
            ["imp", "ogre"].map(|kind| Pick {
                cell: "hill".into(),
                color: "teal".into(),
                kinds: vec![kind.into()],
                gestures: vec![g("piece", kind)],
                moves: true,
            })
        );
        // Only the seat's own, of that kind, there; each glows in the seat's paint.
        assert_eq!(
            on_piece(&all, "hill", &piece("ogre", "teal")),
            Some(Some(&[g("piece", "ogre")][..]))
        );
        assert_eq!(on_piece(&all, "hill", &piece("ogre", "red")), None);
        assert_eq!(on_piece(&all, "dale", &piece("ogre", "teal")), None);
        assert!(moves_piece(&all, "hill", &piece("imp", "teal")));
        // The click makes the choice.
        assert_eq!(t.enter_picked(&[g("piece", "imp")]), Outcome::Ask);
        // Not where the selection does not say where they stand, nor where its choice names
        // another piece than its kind (another seat's), nor where it has a click of its own.
        let nowhere = turn(vec![hit("imp", "imp", None)]);
        assert_eq!(picks(&nowhere, &look, "teal"), []);
        let theirs = turn(vec![hit("imp", "imp@red", Some("hill"))]);
        assert_eq!(picks(&theirs, &look, "teal"), []);
        let clicked = turn(vec![LegalSelection {
            gestures: vec![g("piece", "imp"), g("pos", "dale")],
            ..hit("imp", "imp", Some("hill"))
        }]);
        assert!(
            !picks(&clicked, &look, "teal")
                .iter()
                .any(|p| p.gestures.first() == Some(&g("piece", "imp")))
        );
    }

    #[test]
    fn nothing_is_picked_without_the_looks_picks() {
        let t = turn(vec![capture("africa", "vs-cc")]);
        assert!(picks(&t, &ActionPanelLook::default(), "green").is_empty());
    }
}
