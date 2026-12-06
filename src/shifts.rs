//! What the server's preview of the move being built has moved that no selection moves: a piece
//! the rules carry along with another (a line of stones following its head, a unit shoved). The
//! board shows the move being built from the position played and its selections; the preview
//! (`Turn::preview`) says where everything then stands. A piece gone from one position and a like
//! one new at another are the same piece, moved: the board carries it there
//! (`board::show_turn`, `board::bowl_stones`). No Bevy in it.
//!
//! Only like pieces are paired (the same kind, and the same color where the piece shown has
//! one: a piece placed names none), each with the nearest that is left. What is gone with nothing
//! like it new (a piece the move takes off) and what is new with nothing like it gone are left as
//! they are: the board shows those its own way (`Turn::taking`, `Turn::leaves_off`).
//!
//! Each selection's preview is compared with the board as the one before it left it (`before`),
//! so a piece moved on stays the piece it was: one moved on by an earlier selection and gone from
//! the next preview with nothing like it new is taken off where it went (a stone replaced where
//! the line took it), rather than paired anew with whatever is nearest.

use std::collections::{BTreeMap, BTreeSet};

use crate::net::api::PieceOnBoard;

/// Which piece shown it is: one of the position's, by where it stands in the position (its
/// stack's layer, from the bottom), or one a selection made placed, by where it was placed and
/// how many were placed there before it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Id {
    Standing(String, usize),
    Placed(String, usize),
}

/// A piece as the move being built shows it at a position: which it is, its kind, and its color
/// where it is known (one placed names none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub id: Id,
    pub piece: String,
    pub color: Option<String>,
}

impl Shown {
    /// One of the position's own pieces, which stood at `id` in the position, standing where it
    /// does or where a selection made moved it.
    pub fn standing(id: (String, usize), piece: &PieceOnBoard) -> Self {
        Self {
            id: Id::Standing(id.0, id.1),
            piece: piece.piece.clone(),
            color: Some(piece.color.clone()),
        }
    }

    /// The `nth` a selection made placed on `cell`, of the kind it names.
    pub fn placed(cell: &str, nth: usize, piece: &str) -> Self {
        Self {
            id: Id::Placed(cell.to_string(), nth),
            piece: piece.to_string(),
            color: None,
        }
    }

    fn like(&self, other: &PieceOnBoard) -> bool {
        self.piece == other.piece && self.color.as_ref().is_none_or(|c| *c == other.color)
    }
}

/// A piece the preview has elsewhere than the move being built shows it: where it then stands
/// (`to`, and its place in the stack there, from the bottom), or `None` where it is taken off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub id: Id,
    pub to: Option<(String, usize)>,
}

/// The pieces `preview` has moved from where `shown` has them, by position, bottom first, once
/// `before` (what the preview of the selections before the last moved) has moved them: each
/// piece then standing where the preview no longer has it, paired with a like piece the preview
/// has new elsewhere, the nearest first by `apart` (the distance between two positions). One
/// `before` moved that is then gone with nothing like it new is taken off. Ordered by where they
/// go, bottom first; then those taken off.
pub fn moved(
    shown: &BTreeMap<String, Vec<Shown>>,
    before: &[Moved],
    preview: &BTreeMap<String, Vec<PieceOnBoard>>,
    apart: impl Fn(&str, &str) -> f32,
) -> Vec<Moved> {
    let home: BTreeMap<&Id, &str> = shown
        .iter()
        .flat_map(|(cell, stack)| stack.iter().map(move |s| (&s.id, cell.as_str())))
        .collect();
    // The board as the selections before the last left it.
    let mut board: BTreeMap<String, Vec<&Shown>> = shown
        .iter()
        .map(|(cell, stack)| (cell.clone(), stack.iter().collect()))
        .collect();
    let mut off: BTreeSet<Id> = BTreeSet::new();
    for m in before {
        let Some(piece) = take(&mut board, &m.id) else {
            continue;
        };
        match &m.to {
            // Under what was placed there since.
            Some((to, layer)) => {
                let stack = board.entry(to.clone()).or_default();
                stack.insert((*layer).min(stack.len()), piece);
            }
            None => {
                off.insert(m.id.clone());
            }
        }
    }
    let moved_before: BTreeSet<&Id> = before.iter().map(|m| &m.id).collect();

    // What the last selection's preview moved from there.
    let none = Vec::new();
    let mut gone: Vec<&Shown> = Vec::new();
    let mut new: Vec<(&str, &PieceOnBoard)> = Vec::new();
    let mut at: BTreeMap<&Id, String> = BTreeMap::new();
    let cells: BTreeSet<&str> = board
        .keys()
        .chain(preview.keys())
        .map(String::as_str)
        .collect();
    for cell in cells {
        let (was, now) = (
            board.get(cell).unwrap_or(&none),
            preview.get(cell).map_or(&[][..], Vec::as_slice),
        );
        // What stands as it was, from the bottom; above that, what went and what came.
        let same = was.iter().zip(now).take_while(|(w, n)| w.like(n)).count();
        let mut came: Vec<&PieceOnBoard> = now[same..].iter().collect();
        for (layer, w) in was.iter().enumerate() {
            at.insert(&w.id, cell.to_string());
            if layer < same {
                continue;
            }
            // One gone where a like one came is the same, still there (under another that went).
            match came.iter().position(|n| w.like(n)) {
                Some(i) => {
                    came.remove(i);
                }
                None => gone.push(w),
            }
        }
        new.extend(came.into_iter().map(|n| (cell, n)));
    }
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (g, w) in gone.iter().enumerate() {
        for (n, (to, piece)) in new.iter().enumerate() {
            if w.like(piece) {
                pairs.push((apart(&at[&w.id], to), g, n));
            }
        }
    }
    // The nearest first; of as near, in the order of the positions, so the same every time.
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let (mut paired_gone, mut paired_new) = (vec![false; gone.len()], vec![false; new.len()]);
    let mut went: Vec<(&Shown, String)> = Vec::new();
    for (_, g, n) in pairs {
        if paired_gone[g] || paired_new[n] {
            continue;
        }
        (paired_gone[g], paired_new[n]) = (true, true);
        went.push((gone[g], new[n].0.to_string()));
    }
    // Gone with nothing like it new: taken off, if it had been moved on (else it is as it is
    // shown, and the board shows it its own way).
    for (g, w) in gone.iter().enumerate() {
        if !paired_gone[g] && moved_before.contains(&w.id) {
            take(&mut board, &w.id);
            off.insert(w.id.clone());
        }
    }
    // All off where they were, then on where they went, in the order of where they were.
    went.sort_by(|a, b| at[&a.0.id].cmp(&at[&b.0.id]));
    for (w, _) in &went {
        take(&mut board, &w.id);
    }
    for (w, to) in went {
        board.entry(to).or_default().push(w);
    }

    let mut out: Vec<Moved> = board
        .iter()
        .flat_map(|(cell, stack)| {
            stack
                .iter()
                .enumerate()
                .filter(|(_, s)| home.get(&s.id) != Some(&cell.as_str()))
                .map(|(layer, s)| Moved {
                    id: s.id.clone(),
                    to: Some((cell.clone(), layer)),
                })
        })
        .collect();
    out.extend(off.into_iter().map(|id| Moved { id, to: None }));
    out
}

/// Takes the piece `id` off the board, wherever it stands.
fn take<'a>(board: &mut BTreeMap<String, Vec<&'a Shown>>, id: &Id) -> Option<&'a Shown> {
    board.values_mut().find_map(|stack| {
        let i = stack.iter().position(|s| s.id == *id)?;
        Some(stack.remove(i))
    })
}

/// Where the `nth` piece placed on `cell` stands once the preview has moved it: `None` where it
/// has not moved it, `Some(None)` where it is taken off, and `Some(Some(to))` where it went.
pub fn placed_to<'a>(moves: &'a [Moved], cell: &str, nth: usize) -> Option<Option<&'a str>> {
    moves
        .iter()
        .find(|m| matches!(&m.id, Id::Placed(c, n) if c == cell && *n == nth))
        .map(|m| m.to.as_ref().map(|(to, _)| to.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stone(piece: &str, color: &str) -> PieceOnBoard {
        PieceOnBoard {
            piece: piece.into(),
            color: color.into(),
        }
    }

    /// Positions of a grid named as a chessboard's are: a letter, then a number.
    fn grid(a: &str, b: &str) -> f32 {
        let at = |c: &str| {
            let (col, row) = c.split_at(1);
            (
                f32::from(col.as_bytes()[0]),
                row.parse::<f32>().expect("a number"),
            )
        };
        let ((x1, y1), (x2, y2)) = (at(a), at(b));
        ((x1 - x2).powi(2) + (y1 - y2).powi(2)).sqrt()
    }

    /// What is shown: the position's pieces by where they stand, then those placed.
    fn shown(
        standing: &[(&str, &PieceOnBoard)],
        placed: &[(&str, &str)],
    ) -> BTreeMap<String, Vec<Shown>> {
        let mut out: BTreeMap<String, Vec<Shown>> = BTreeMap::new();
        for (cell, p) in standing {
            let stack = out.entry(cell.to_string()).or_default();
            let layer = stack.len();
            stack.push(Shown::standing((cell.to_string(), layer), p));
        }
        for (cell, piece) in placed {
            let nth = out.get(*cell).map_or(0, |s| {
                s.iter().filter(|s| matches!(s.id, Id::Placed(..))).count()
            });
            out.entry(cell.to_string())
                .or_default()
                .push(Shown::placed(cell, nth, piece));
        }
        out
    }

    fn preview(of: &[(&str, &PieceOnBoard)]) -> BTreeMap<String, Vec<PieceOnBoard>> {
        let mut out: BTreeMap<String, Vec<PieceOnBoard>> = BTreeMap::new();
        for (cell, p) in of {
            out.entry(cell.to_string()).or_default().push((*p).clone());
        }
        out
    }

    fn went(id: Id, to: &str, layer: usize) -> Moved {
        Moved {
            id,
            to: Some((to.into(), layer)),
        }
    }

    fn standing(cell: &str) -> Id {
        Id::Standing(cell.into(), 0)
    }

    fn placed(cell: &str) -> Id {
        Id::Placed(cell.into(), 0)
    }

    #[test]
    fn nothing_moves_where_the_preview_has_what_is_shown() {
        let w = stone("round", "blue");
        let s = shown(&[("c5", &w)], &[("d5", "round")]);
        let p = preview(&[("c5", &w), ("d5", &w)]);
        assert!(moved(&s, &[], &p, grid).is_empty());
    }

    #[test]
    fn a_line_of_stones_goes_where_its_head_went_the_nearest_first() {
        // A stone placed on d5 beside c5's; the line then went on to d6 and d7.
        let w = stone("round", "blue");
        let s = shown(&[("c5", &w)], &[("d5", "round")]);
        let got = moved(&s, &[], &preview(&[("d6", &w), ("d7", &w)]), grid);
        assert_eq!(
            got,
            [went(placed("d5"), "d6", 0), went(standing("c5"), "d7", 0)]
        );
        assert_eq!(placed_to(&got, "d5", 0), Some(Some("d6")));
        assert_eq!(placed_to(&got, "c5", 0), None);
    }

    #[test]
    fn each_selection_builds_on_what_the_one_before_moved() {
        let (w, e) = (stone("round", "blue"), stone("square", "black"));
        let s = shown(&[("c5", &w)], &[("d5", "round")]);
        // On to d6: the tail goes to the new space.
        let one = moved(&s, &[], &preview(&[("d5", &w), ("d6", &w)]), grid);
        assert_eq!(one, [went(standing("c5"), "d6", 0)]);
        // On to d7: the tail again, now the one placed.
        let two = moved(&s, &one, &preview(&[("d6", &w), ("d7", &w)]), grid);
        assert_eq!(
            two,
            [went(standing("c5"), "d6", 0), went(placed("d5"), "d7", 0)]
        );
        // A stone placed on d7 that sends what stands there off takes the one placed on d5,
        // which went there, and not c5's, which would be the nearer to d7 as the position
        // stands.
        let s = shown(&[("c5", &w)], &[("d5", "round"), ("d7", "square")]);
        let three = moved(&s, &two, &preview(&[("d6", &w), ("d7", &e)]), grid);
        assert_eq!(
            three,
            [
                went(standing("c5"), "d6", 0),
                Moved {
                    id: placed("d5"),
                    to: None
                },
            ]
        );
        assert_eq!(placed_to(&three, "d5", 0), Some(None));
        assert_eq!(placed_to(&three, "d7", 0), None);
        // Without what came before, the nearest is taken as the same piece, and wrongly.
        let fresh = moved(&s, &[], &preview(&[("d6", &w), ("d7", &e)]), grid);
        assert_ne!(fresh, three);
    }

    #[test]
    fn what_is_taken_off_or_replaced_stays_as_it_is_shown() {
        // A stone placed on another sends that one off: it is gone with nothing like it new,
        // and the one placed stands where it was placed.
        let (w, e) = (stone("round", "blue"), stone("square", "black"));
        let s = shown(&[("e4", &w)], &[("e4", "square")]);
        assert!(moved(&s, &[], &preview(&[("e4", &e)]), grid).is_empty());
    }

    #[test]
    fn only_like_pieces_are_paired() {
        let (f, w) = (stone("star", "red"), stone("round", "blue"));
        let s = shown(&[("a1", &f), ("b1", &w)], &[]);
        // A star gone from a1 and a round one new at c1: not one piece. The round one at b1 is blue as shown,
        // and red at b2 is another.
        let red = stone("round", "red");
        let got = moved(&s, &[], &preview(&[("c1", &w), ("b2", &red)]), grid);
        assert_eq!(got, [went(standing("b1"), "c1", 0)]);
    }

    #[test]
    fn a_stack_gives_up_its_top_first() {
        let e = stone("square", "black");
        let s = shown(&[("a1", &e), ("a1", &e)], &[]);
        let got = moved(&s, &[], &preview(&[("a1", &e), ("c3", &e)]), grid);
        assert_eq!(got, [went(Id::Standing("a1".into(), 1), "c3", 0)]);
    }
}
