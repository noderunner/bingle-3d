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
//! A piece the seat must give up (`[action_panel] gives`: a selection of an action it chooses
//! by) is chosen by a click on it, whatever its selection has clicked (an action, a kind of piece
//! and where it stands), and glows pale gold; once chosen it glows red and stands there until the
//! move is sent, and until then a click on another chooses that instead. Where the selections
//! tell the one that stands on a badge from the others of its kind there (`gives.post`), each
//! is chosen by the pieces it is of ([`Post`]).
//!
//! A piece of the seat's own that a selection names by its kind and where it stands (`from`),
//! with no click on a position of its own (a hit a battle's side takes, assigned to a unit),
//! is chosen by a click on one of that kind there ([`named_from`]), and glows in the seat's
//! paint. So is one whose selection has a click on a position too, where the look says its choice is
//! the board's (`[action_panel] named`): if that is where the piece stands, one click on it is all
//! there is to choose; if it must go somewhere (a unit that flees), the click chooses it, and the
//! next, where to.
//!
//! A gesture may name a piece of another seat's that this one has the say of (`kind@color`: one
//! it moves, sends off or has take a hit). It is picked among those of that color, and glows in
//! the paint of the seat that has the say, as its own do.
//!
//! What is done with a piece where it stands (an entry of a menu's `stays`: it goes onto a post
//! there, or steps off it) is done by a click on it, once that is chosen on the panel
//! (`Turn::in_place`): only the pieces it may be done with glow then.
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
use crate::net::api::{Gesture, LegalSelection, PieceOnBoard, Position};
use crate::play::Turn;

/// What a click on a piece would choose: a selection's position, the color and kinds of piece it
/// is against (any, where none are named), and the gestures it still needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub cell: String,
    pub color: String,
    pub kinds: Vec<String>,
    pub gestures: Vec<Gesture>,
    pub glow: Glow,
    pub post: Post,
}

/// What a piece a click chooses by glows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glow {
    /// Red: one an action is against, or offers up.
    Against,
    /// The seat's paint: a piece of its own the move goes on with (one it moves by
    /// `[action_panel] moves`, one that must fall back, one a hit is assigned to).
    Moves,
    /// Pale gold: one that may be given up.
    Gives,
}

/// Which of the pieces of a kind at a position a pick is of, where one of them stands on a
/// badge there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post {
    Any,
    On,
    Off,
}

impl Post {
    /// Whether it is of a piece that stands on a badge, or beside it.
    pub fn is(self, on_badge: bool) -> bool {
        match self {
            Post::Any => true,
            Post::On => on_badge,
            Post::Off => !on_badge,
        }
    }
}

/// What a click on a piece would choose towards the selection being made: one for each selection
/// it may become that a click on a piece chooses (`look.picks`), none while something is taken up.
pub fn picks(turn: &Turn, look: &ActionPanelLook, mine: &str) -> Vec<Pick> {
    if !picks_any(look) || turn.taken().is_some() {
        return Vec::new();
    }
    // One given up already: what may be instead.
    let before = turn.before_given();
    let turn = before.as_ref().unwrap_or(turn);
    let n = turn.gestures.len();
    if turn.in_place {
        return turn
            .staying()
            .filter_map(|o| kept(o, &o.gestures[n..], look, mine))
            .collect();
    }
    let moving = moving(turn, look);
    let named: Vec<Pick> = turn
        .next_gestures()
        .into_iter()
        .filter_map(|(o, _)| sent(o, n, look, mine))
        .collect();
    // One kind that must go is chosen as one of several is, where the look has it so.
    let mut out: Vec<Pick> = match named.is_empty() {
        true => falls_back(turn, mine).into_iter().collect(),
        false => Vec::new(),
    };
    for pick in
        named
            .into_iter()
            .chain(turn.next_gestures().into_iter().filter_map(|(o, _)| {
                pick_of(o, n, look, mine, moving).or_else(|| named_from(o, n, mine))
            }))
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
            .is_some_and(|g| p.kinds.iter().any(|k| *k == named_piece(&g.value, mine).0))
    };
    let all = out.clone();
    out.retain(|p| {
        p.glow != Glow::Moves
            || own(p)
            || !all.iter().any(|q| {
                q.glow == Glow::Moves
                    && own(q)
                    && (&q.cell, &q.color, &q.kinds) == (&p.cell, &p.color, &p.kinds)
            })
    });
    // One of a kind of which the badge's is another choice is one of the others.
    let whose = |p: &Pick| (p.cell.clone(), p.color.clone(), p.kinds.clone());
    let posted: Vec<(String, String, Vec<String>)> = out
        .iter()
        .filter(|p| p.post == Post::On)
        .map(whose)
        .collect();
    for p in &mut out {
        if p.post == Post::Any && posted.contains(&whose(p)) {
            p.post = Post::Off;
        }
    }
    out
}

/// `picks`, those of pieces given up being of the color the position says they are of
/// (`gives.of`), where it says one.
pub fn picks_on(turn: &Turn, look: &ActionPanelLook, mine: &str, at: &Position) -> Vec<Pick> {
    let mut out = picks(turn, look, mine);
    if let Some(color) = given_color(look, at) {
        for p in out.iter_mut().filter(|p| p.glow == Glow::Gives) {
            p.color = color.to_string();
        }
    }
    out
}

/// The color of the pieces given up, where the position says they are another seat's.
pub fn given_color<'a>(look: &ActionPanelLook, at: &'a Position) -> Option<&'a str> {
    let of = look.gives.as_ref()?.of.as_ref()?;
    at.view_at(of).as_str().filter(|c| !c.is_empty())
}

/// The choices the panel leaves to the board: those next towards giving up a piece, where every
/// piece that may be given up stands at `at`. None where one does not, so that nothing is asked
/// that cannot be answered.
pub fn given_on_board(
    turn: &Turn,
    look: &ActionPanelLook,
    mine: &str,
    at: &Position,
) -> Vec<Gesture> {
    let Some(gives) = &look.gives else {
        return Vec::new();
    };
    let next: Vec<(&LegalSelection, &Gesture)> = turn
        .next_gestures()
        .into_iter()
        .filter(|(o, _)| gives.choose.contains(&o.action))
        .collect();
    if next.is_empty() {
        return Vec::new();
    }
    let picks: Vec<Pick> = picks_on(turn, look, mine, at)
        .into_iter()
        .filter(|p| p.glow == Glow::Gives)
        .collect();
    let stands = |p: &Pick| {
        at.cells.get(&p.cell).is_some_and(|stack| {
            stack.iter().any(|piece| {
                piece.color == p.color && (p.kinds.is_empty() || p.kinds.contains(&piece.piece))
            })
        })
    };
    if picks.is_empty() || !picks.iter().all(stands) {
        return Vec::new();
    }
    next.into_iter().map(|(_, g)| g.clone()).collect()
}

/// The choices of a piece of the seat's own, or that it has the say of, that the panel leaves to the
/// board (`[action_panel] named`): those of a selection that names it by its kind and where it stands,
/// where one of that kind stands there at `at`, the position with what is chosen already done.
pub fn named_on_board(
    turn: &Turn,
    look: &ActionPanelLook,
    mine: &str,
    at: &Position,
) -> Vec<Gesture> {
    if turn.taken().is_some() {
        return Vec::new();
    }
    let n = turn.gestures.len();
    turn.next_gestures()
        .into_iter()
        .filter(|(o, _)| look.named.contains(&o.action))
        .filter(|(o, _)| {
            let pick = sent(o, n, look, mine).or_else(|| named_from(o, n, mine));
            pick.is_some_and(|p| {
                at.cells.get(&p.cell).is_some_and(|stack| {
                    stack
                        .iter()
                        .any(|piece| piece.color == p.color && p.kinds.contains(&piece.piece))
                })
            })
        })
        .map(|(_, g)| g.clone())
        .collect()
}

/// What a selection's name of a piece says: its kind, and whether it is the one on a badge
/// (`gives.post`).
pub fn posted<'a>(look: &ActionPanelLook, name: &'a str) -> (&'a str, Post) {
    let post = look.gives.as_ref().and_then(|g| g.post.as_deref());
    match post.and_then(|p| name.strip_prefix(p)) {
        Some(kind) => (kind, Post::On),
        None => (name, Post::Any),
    }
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
        glow: Glow::Moves,
        post: Post::Any,
    })
}

/// The kind of a piece a gesture names, and its color: the one it says (`kind@color`: another
/// seat's), else `mine`.
fn named_piece<'a>(value: &'a str, mine: &'a str) -> (&'a str, &'a str) {
    value.split_once('@').unwrap_or((value, mine))
}

/// What a click on a piece chooses towards `o`, a selection that names a kind of piece and where
/// it stands (`from`) but has no click on a position of its own (a hit a battle's side takes,
/// assigned to one of its units there): a click on one of that kind there makes the gestures
/// still to make, whose choice of a piece is of that kind, or says whose it is (`named_piece`).
/// It glows as one the seat moves does.
fn named_from(o: &LegalSelection, n: usize, mine: &str) -> Option<Pick> {
    let rest = o.gestures.get(n..)?;
    let (from, kind) = (o.from.as_ref()?, o.piece.as_ref()?);
    let mut pieces = rest.iter().filter(|g| g.kind == "piece");
    let (Some(named), None) = (pieces.next(), pieces.next()) else {
        return None;
    };
    let theirs = named.value.contains('@');
    if named.value != *kind && !theirs || rest.iter().any(Gesture::is_pos) {
        return None;
    }
    let (kind, color) = named_piece(&named.value, mine);
    Some(Pick {
        cell: from.clone(),
        color: color.to_string(),
        kinds: vec![kind.to_string()],
        gestures: rest.to_vec(),
        glow: Glow::Moves,
        post: Post::Any,
    })
}

/// What a click on a piece chooses towards `o`, a selection whose piece the look says is chosen
/// on the board (`look.named`): a kind of piece and a position are still to choose, and it says
/// where the piece stands. Where the position is that one, the click is both; where it is another,
/// the piece then goes there, and the click is on the piece alone. Its own color where the kind says
/// one (`kind@color`: another seat's, whom this one moves), else `mine`.
fn sent(o: &LegalSelection, n: usize, look: &ActionPanelLook, mine: &str) -> Option<Pick> {
    if !look.named.contains(&o.action) {
        return None;
    }
    let [named, to] = o.gestures.get(n..)? else {
        return None;
    };
    if named.kind != "piece" || !to.is_pos() {
        return None;
    }
    let (kind, color) = named_piece(&named.value, mine);
    let from = o.from.clone()?;
    let gestures = match to.value == from {
        true => vec![named.clone(), to.clone()],
        false => vec![named.clone()],
    };
    Some(Pick {
        cell: from,
        color: color.to_string(),
        kinds: vec![kind.to_string()],
        gestures,
        glow: Glow::Moves,
        post: Post::Any,
    })
}

/// What a click on one of the seat's own pieces does towards `o`, a selection done with it where
/// it stands (`LegalSelection::stays`), whose gestures still to make are `rest`: all of them.
fn kept(o: &LegalSelection, rest: &[Gesture], look: &ActionPanelLook, mine: &str) -> Option<Pick> {
    let [at, named, _] = rest else {
        return None;
    };
    let (kind, post) = posted(look, &named.value);
    // One that goes onto the post stands beside it.
    let post = match post {
        Post::On => Post::On,
        _ => Post::Off,
    };
    Some(Pick {
        cell: at.value.clone(),
        color: mine.to_string(),
        kinds: vec![o.piece.clone().unwrap_or_else(|| kind.to_string())],
        gestures: rest.to_vec(),
        glow: Glow::Moves,
        post,
    })
}

/// Whether the look names any choice a click on a piece makes.
fn picks_any(look: &ActionPanelLook) -> bool {
    !look.picks.is_empty()
        || look.offer.is_some()
        || look.gives.is_some()
        || !look.moves.is_empty()
        || !look.named.is_empty()
        || look.icons.iter().any(|i| !i.stays.is_empty())
}

/// Whether the player is moving pieces by the look's `moves`: its icon chosen on the panel
/// (`Turn::prefer`), or nothing chosen yet after the last selection made, one of them.
pub fn moving(turn: &Turn, look: &ActionPanelLook) -> bool {
    let of = |action: &String| look.moves.contains(action);
    turn.prefer.iter().any(of)
        || turn.gestures.is_empty() && turn.made.last().is_some_and(|s| of(&s.action))
}

/// Whether the gestures a click on a piece makes (a [`Pick`]'s) pick it up, to be put somewhere by the next:
/// a selection they begin goes on with a click on a position, or they are the click on the piece every click
/// moves (`Turn::unclicked_from`).
pub fn lifts(turn: &Turn, gestures: &[Gesture]) -> bool {
    let n = turn.gestures.len();
    let goes_on = |o: &LegalSelection| {
        let rest = o.gestures.get(n..).unwrap_or_default();
        o.gestures.starts_with(&turn.gestures)
            && rest.starts_with(gestures)
            && rest.get(gestures.len()).is_some_and(Gesture::is_pos)
    };
    let falls_back = turn
        .unclicked_from()
        .is_some_and(|from| gestures == [Gesture::pos(from)]);
    !gestures.is_empty() && (falls_back || turn.options.iter().any(goes_on))
}

/// What `piece` at `cell` glows in: what every pick of it does, or red where they differ.
pub fn glow_of(picks: &[Pick], cell: &str, piece: &PieceOnBoard) -> Glow {
    let mut of = picks.iter().filter(|p| {
        p.cell == cell
            && p.color == piece.color
            && (p.kinds.is_empty() || p.kinds.contains(&piece.piece))
    });
    let first = of.next().map_or(Glow::Against, |p| p.glow);
    if of.all(|p| p.glow == first) {
        first
    } else {
        Glow::Against
    }
}

/// The positions whose clicks go on only towards selections a click on a piece chooses: lit on
/// those pieces, not on the position.
pub fn only_picked(turn: &Turn, look: &ActionPanelLook) -> BTreeSet<String> {
    if !picks_any(look) || turn.taken().is_some() {
        return BTreeSet::new();
    }
    let n = turn.gestures.len();
    if turn.in_place {
        // Nothing but the pieces is lit: a click elsewhere does nothing.
        return turn.targets();
    }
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
    if look
        .gives
        .as_ref()
        .is_some_and(|gives| gives.choose.contains(&o.action))
    {
        return given(o, rest, look, mine);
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
        glow: Glow::Against,
        post: Post::Any,
    })
}

/// What a click on a piece picks up towards `o`, a move's selection whose gestures still to make
/// are `rest`: a click on where it stands, one on its kind, and one on where it goes, which is
/// left to the player. It is of the seat's own, of the kind the selection names, else the one
/// clicked; or another seat's, where the kind clicked says whose (`named_piece`).
fn moved(o: &LegalSelection, rest: &[Gesture], mine: &str) -> Option<Pick> {
    let [from, kind, to] = rest else {
        return None;
    };
    if !from.is_pos() || kind.kind != "piece" || !to.is_pos() {
        return None;
    }
    let theirs = kind.value.contains('@');
    let (clicked, color) = named_piece(&kind.value, mine);
    let named = o.piece.as_deref().filter(|_| !theirs);
    Some(Pick {
        cell: from.value.clone(),
        color: color.to_string(),
        kinds: vec![named.unwrap_or(clicked).to_string()],
        gestures: rest[..2].to_vec(),
        glow: Glow::Moves,
        post: Post::Any,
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
        glow: Glow::Against,
        post: Post::Any,
    })
}

/// What a click on a piece chooses towards `o`, a selection that gives one up, whose gestures
/// still to make are `rest`: all of them, at most one on a position and one on a kind of piece.
fn given(o: &LegalSelection, rest: &[Gesture], look: &ActionPanelLook, mine: &str) -> Option<Pick> {
    let count = |kind: &str| rest.iter().filter(|g| g.kind == kind).count();
    if rest.is_empty() || rest.iter().filter(|g| g.is_pos()).count() > 1 || count("piece") > 1 {
        return None;
    }
    let cell = o.to.clone().or_else(|| o.from.clone())?;
    let (kind, post) = posted(look, o.piece.as_deref()?);
    Some(Pick {
        cell,
        color: mine.to_string(),
        kinds: vec![kind.to_string()],
        gestures: rest.to_vec(),
        glow: Glow::Gives,
        post,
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
                glow: Glow::Moves,
                post: Post::Any,
            }]
        );
        assert_eq!(glow_of(&all, "middle", &piece("imp", "teal")), Glow::Moves);
        assert_ne!(glow_of(&all, "middle", &piece("ogre", "teal")), Glow::Moves);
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
        assert_eq!(glow_of(&all, "a1", &piece("acolyte", "red")), Glow::Moves);
        assert_eq!(glow_of(&all, "d4", &piece("beast", "red")), Glow::Moves);
        assert_eq!(on_piece(&all, "a1", &piece("acolyte", "blue")), None);
        assert_eq!(
            only_picked(&t, &moves),
            ["a1", "d4"].map(String::from).into()
        );
        // A click on one picks it up to be put somewhere; one that only does something there does not.
        assert!(all.iter().all(|p| lifts(&t, &p.gestures)));
        assert!(!lifts(&t, &[g("action", "call"), g("pos", "a1")]));
        assert!(!lifts(&t, &[g("pos", "b2")]) && !lifts(&t, &[]));
        // The one on a post alone: it leaves it.
        let mut alone = turn(vec![step("leave", "acolyte", "gate:acolyte", "a1", "b2")]);
        alone.prefer = vec!["step".into()];
        assert_eq!(
            picks(&alone, &moves, "red")[0].gestures,
            [g("pos", "a1"), g("piece", "gate:acolyte")]
        );
        // Another seat's, which this one moves: the gesture says whose, whatever the selection calls it.
        // One of the seat's own beside it is another pick.
        let mut theirs = turn(vec![
            step("step", "acolyte", "acolyte", "a1", "b2"),
            step("step", "tamed", "acolyte@blue", "a1", "b2"),
            step("step", "tamed", "acolyte@blue", "a1", "c3"),
        ]);
        theirs.prefer = vec!["step".into()];
        let both = picks(&theirs, &moves, "red");
        assert_eq!(both.len(), 2, "{both:?}");
        assert_eq!(
            on_piece(&both, "a1", &piece("acolyte", "blue")),
            Some(Some(&[g("pos", "a1"), g("piece", "acolyte@blue")][..]))
        );
        assert_eq!(
            on_piece(&both, "a1", &piece("acolyte", "red")),
            Some(Some(&[g("pos", "a1"), g("piece", "acolyte")][..]))
        );
        assert_eq!(on_piece(&both, "a1", &piece("acolyte", "white")), None);
        assert_eq!(glow_of(&both, "a1", &piece("acolyte", "blue")), Glow::Moves);
        assert!(both.iter().all(|p| lifts(&theirs, &p.gestures)));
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
                glow: Glow::Moves,
                post: Post::Any,
            })
        );
        // Only the seat's own, of that kind, there; each glows in the seat's paint.
        assert_eq!(
            on_piece(&all, "hill", &piece("ogre", "teal")),
            Some(Some(&[g("piece", "ogre")][..]))
        );
        assert_eq!(on_piece(&all, "hill", &piece("ogre", "red")), None);
        assert_eq!(on_piece(&all, "dale", &piece("ogre", "teal")), None);
        assert_eq!(glow_of(&all, "hill", &piece("imp", "teal")), Glow::Moves);
        // The panel leaves it to the board where the look says so, and one stands there.
        let there = |kind: &str| -> Position {
            serde_json::from_value(serde_json::json!({
                "cells": {"hill": [{"piece": kind, "color": "teal"}]}
            }))
            .unwrap()
        };
        assert_eq!(named_on_board(&t, &look, "teal", &there("imp")), []);
        let named = ActionPanelLook {
            named: vec!["hit".into()],
            ..Default::default()
        };
        assert_eq!(
            named_on_board(&t, &named, "teal", &there("imp")),
            [g("piece", "imp")]
        );
        assert_eq!(named_on_board(&t, &named, "red", &there("imp")), []);
        // The click makes the choice.
        assert_eq!(t.enter_picked(&[g("piece", "imp")]), Outcome::Ask);
        // Another seat's, on this one's side: the choice says whose.
        let theirs = turn(vec![
            hit("imp", "imp", Some("hill")),
            hit("tamed", "imp@red", Some("hill")),
        ]);
        let all = picks(&theirs, &look, "teal");
        assert_eq!(
            on_piece(&all, "hill", &piece("imp", "red")),
            Some(Some(&[g("piece", "imp@red")][..]))
        );
        assert_eq!(
            on_piece(&all, "hill", &piece("imp", "teal")),
            Some(Some(&[g("piece", "imp")][..]))
        );
        assert_eq!(on_piece(&all, "hill", &piece("imp", "white")), None);
        // Not where the selection does not say where they stand, nor where its choice names
        // another piece than its kind, nor where it has a click of its own.
        let nowhere = turn(vec![hit("imp", "imp", None)]);
        assert_eq!(picks(&nowhere, &look, "teal"), []);
        let other = turn(vec![hit("imp", "post:imp", Some("hill"))]);
        assert_eq!(picks(&other, &look, "teal"), []);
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

    /// The seat gives up one of its pawns on the tower's hill: one beside the tower, or the one
    /// that keeps it.
    fn give(kind: &str) -> LegalSelection {
        sel(
            "yield",
            "hill",
            Some(kind),
            vec![g("action", "yield"), g("piece", kind), g("pos", "hill")],
        )
    }

    fn gives() -> ActionPanelLook {
        ActionPanelLook {
            gives: Some(crate::appearance::GivesLook {
                choose: vec!["yield".into()],
                post: Some("post:".into()),
                of: Some("yields".into()),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn a_piece_to_give_up_is_chosen_by_a_click_on_it_and_another_instead_until_the_move_is_sent() {
        let (look, mut t) = (gives(), turn(vec![give("pawn"), give("post:pawn")]));
        t.gives = vec!["yield".into()];
        let all = picks(&t, &look, "teal");
        let posts: Vec<(Post, &[String])> = all.iter().map(|p| (p.post, &p.kinds[..])).collect();
        let pawn = ["pawn".to_string()];
        assert_eq!(posts, [(Post::Off, &pawn[..]), (Post::On, &pawn[..])]);
        assert!(
            all.iter()
                .all(|p| p.glow == Glow::Gives && p.cell == "hill")
        );

        // The one beside the tower: asked about, then whole.
        assert_eq!(t.enter_picked(&all[0].gestures), Outcome::Ask);
        assert_eq!(picks(&t, &look, "teal"), all, "while the server is asked");
        let whole = || Selections {
            seat: 1,
            ply: 0,
            made: vec!["x".into()],
            options: vec![],
            complete: true,
            may_end: false,
            state: None,
        };
        t.answered(whole());
        assert!(t.can_send());
        let given = |t: &Turn| -> Vec<String> {
            let kinds = t.given().into_iter().filter_map(|o| o.piece);
            kinds.map(String::from).collect()
        };
        assert_eq!(given(&t), ["pawn"]);
        assert_eq!(t.placements().count(), 0, "nothing is put there");
        assert_eq!(t.shown_placed().count(), 0);

        // A click where it stands sends nothing; one on the tower's keeper chooses that instead.
        assert_eq!(t.gesture(&g("pos", "hill")), Outcome::Ignored);
        let all = picks(&t, &look, "teal");
        assert_eq!(t.enter_picked(&all[1].gestures), Outcome::Ask);
        assert_eq!(given(&t), ["post:pawn"]);
        t.answered(whole());
        assert_eq!(t.made.len(), 1);
        assert!(t.can_send());
    }

    #[test]
    fn a_lone_piece_to_give_up_is_one_of_any_and_the_panel_asks_only_what_the_board_cannot() {
        let look = gives();
        let mut t = Turn::new(0);
        t.choose_alone = true;
        t.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![give("pawn")],
            complete: false,
            may_end: false,
            state: None,
        });
        let all = picks(&t, &look, "teal");
        assert_eq!((all.len(), all[0].post), (1, Post::Any));
        assert_eq!(t.clone().enter_picked(&all[0].gestures), Outcome::Ask);
        let t = turn(vec![give("pawn"), give("post:pawn")]);
        let at = |color: &str, of: Option<&str>| -> Position {
            serde_json::from_value(serde_json::json!({
                "cells": {"hill": [{"piece": "pawn", "color": color}]},
                "ext": {"view": {"yields": of}},
            }))
            .unwrap()
        };
        assert_eq!(
            given_on_board(&t, &look, "teal", &at("teal", None)),
            [g("piece", "pawn"), g("piece", "post:pawn")]
        );
        // Another seat's, where the view says so; else none there is seen to be meant.
        assert_eq!(given_on_board(&t, &look, "teal", &at("plum", None)), []);
        let theirs = at("plum", Some("plum"));
        assert_eq!(given_on_board(&t, &look, "teal", &theirs).len(), 2);
        assert_eq!(picks_on(&t, &look, "teal", &theirs)[0].color, "plum");
    }

    #[test]
    fn a_piece_that_must_flee_is_chosen_by_a_click_on_it_then_where_it_goes() {
        let flee = |kind: &str, to: &str| LegalSelection {
            from: Some("middle".into()),
            ..sel(
                "flee",
                to,
                Some(kind.split('@').next().unwrap()),
                vec![g("piece", kind), g("pos", to)],
            )
        };
        let look = ActionPanelLook {
            named: vec!["flee".into()],
            ..Default::default()
        };
        let t = turn(vec![
            flee("imp", "north"),
            flee("imp", "south"),
            flee("ogre", "north"),
            flee("ogre@red", "north"),
        ]);
        let all = picks(&t, &look, "teal");
        let of = |p: &Pick| (p.color.clone(), p.kinds.clone(), p.gestures.clone());
        assert_eq!(
            all.iter().map(of).collect::<Vec<_>>(),
            [
                ("teal".into(), vec!["imp".into()], vec![g("piece", "imp")]),
                ("teal".into(), vec!["ogre".into()], vec![g("piece", "ogre")]),
                (
                    "red".into(),
                    vec!["ogre".into()],
                    vec![g("piece", "ogre@red")]
                ),
            ]
        );
        assert!(all.iter().all(|p| p.cell == "middle"));
        // The panel has no tile for one that stands there to be clicked.
        let at = Position {
            cells: [("middle".to_string(), vec![piece("imp", "teal")])].into(),
            ..Default::default()
        };
        assert_eq!(
            named_on_board(&t, &look, "teal", &at),
            [g("piece", "imp"), g("piece", "imp")]
        );
        let mut two = t.clone();
        assert_eq!(two.enter_picked(&all[0].gestures), Outcome::Changed);
        assert_eq!(two.targets(), ["north".to_string(), "south".into()].into());
        assert_eq!(two.gesture(&g("pos", "south")), Outcome::Ask);
        // One kind alone is chosen for the player: it glows, and where it may go is lit at once.
        let one = turn(vec![flee("imp", "north"), flee("imp", "south")]);
        let pick = &picks(&one, &look, "teal")[0];
        assert_eq!((pick.cell.as_str(), pick.glow), ("middle", Glow::Moves));
        assert_eq!(one.targets(), ["north".to_string(), "south".into()].into());
    }

    #[test]
    fn a_piece_named_and_clicked_where_it_stands_is_chosen_by_one_click_on_it() {
        let bring = |kind: &str, at: &str| LegalSelection {
            from: Some(at.into()),
            ..sel(
                "bring",
                at,
                Some(kind),
                vec![g("piece", kind), g("pos", at)],
            )
        };
        let look = ActionPanelLook {
            named: vec!["bring".into(), "flee".into()],
            ..Default::default()
        };
        let t = turn(vec![
            bring("imp", "north"),
            bring("imp", "south"),
            bring("ogre", "south"),
        ]);
        let all = picks(&t, &look, "teal");
        assert_eq!(all.len(), 3);
        for (pick, (kind, at)) in
            all.iter()
                .zip([("imp", "north"), ("imp", "south"), ("ogre", "south")])
        {
            assert_eq!((pick.cell.as_str(), pick.glow), (at, Glow::Moves));
            assert_eq!(pick.kinds, [kind]);
            // Chosen whole, and not picked up to be put somewhere.
            assert!(!lifts(&t, &pick.gestures), "{kind} in {at}");
            let mut one = t.clone();
            assert_eq!(one.enter_picked(&pick.gestures), Outcome::Ask);
            assert_eq!(one.made[0].from.as_deref(), Some(at));
            assert_eq!(one.made[0].piece.as_deref(), Some(kind));
        }
        // The panel has no tile for one that stands there to be clicked.
        let at = Position {
            cells: [("south".to_string(), vec![piece("imp", "teal")])].into(),
            ..Default::default()
        };
        assert_eq!(named_on_board(&t, &look, "teal", &at), [g("piece", "imp")]);
        // Of one kind alone the kind is chosen for the player, and a click where one stands is all there is.
        let mut kind = turn(vec![bring("imp", "north"), bring("imp", "south")]);
        assert_eq!(kind.targets(), ["north".to_string(), "south".into()].into());
        assert_eq!(kind.gesture(&g("pos", "south")), Outcome::Ask);
        // One that goes somewhere else from where it stands is still asked where to.
        let flee = |to: &str| LegalSelection {
            from: Some("middle".into()),
            ..sel(
                "flee",
                to,
                Some("imp"),
                vec![g("piece", "imp"), g("pos", to)],
            )
        };
        let mut away = turn(vec![flee("north"), flee("south"), bring("ogre", "south")]);
        let pick = picks(&away, &look, "teal")[0].clone();
        assert_eq!(pick.gestures, [g("piece", "imp")]);
        assert!(lifts(&away, &pick.gestures));
        assert_eq!(away.enter_picked(&pick.gestures), Outcome::Changed);
        assert_eq!(away.targets(), ["north".to_string(), "south".into()].into());
    }
}
