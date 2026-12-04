//! What each seat has left to place, beside the board: the pieces of its reserve (Tak's stones
//! and capstones), in a line along the board's side at the seat's right hand, from its near
//! corner. At more than two seats that side is the next seat's, so each seat's line lies on its
//! own side instead, along the board's near edge and within its share of the table. A flat piece stands on its edge, the line of them a low wall, unless the game's look
//! lays it flat (`Lie::Flat`: a tile whose face says what it is); a tall one (a capstone) stands
//! upright, nearest the seat.
//!
//! The server says what each seat starts with (`GameInfo.reserves`), which pool each kind of
//! piece is taken from (`pieces[].pool`) and how many each seat has left (the position's
//! reserves). A click on a seat's own supply takes a piece from it, as a bowl does (`board.rs`).
//!
//! A game whose pieces are drawn from a bag (its look's `[bag]`) starts each seat with none: its
//! reserve is what it has drawn and not yet placed. Each kind then has a pile of its own in the
//! line, lying flat one on another, with room for as many as a seat may hold ([`drawn`]).
//!
//! Which pools, and the layout, have no Bevy in them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use crate::appearance::Lie;
use crate::net::api::GameInfo;

/// The space between the board and the supply, between one piece and the next along the line,
/// between one pool's pieces and the next's, and between rows.
pub const GAP: f32 = 0.03;
const BETWEEN: f32 = 0.0008;
const BETWEEN_POOLS: f32 = 0.012;
const BETWEEN_ROWS: f32 = 0.008;

/// A pool of pieces a seat keeps: its id, the kind of piece a click on it takes, and how many
/// each seat starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pool {
    pub id: String,
    pub piece: String,
    pub start: u32,
    /// Its pieces lie in one pile, not side by side: what a seat has drawn from a bag.
    pub piled: bool,
}

/// The pools of pieces each seat starts with some of, fewest first (so a capstone stands
/// nearest its seat). A click on one takes the plain kind of its pieces: the first another may
/// be put on (a flat stone, not a standing one), else the first. A pool no piece is taken from
/// is a counter's, not pieces.
pub fn pools(info: &GameInfo) -> Vec<Pool> {
    let mut out: Vec<Pool> = info
        .reserves
        .iter()
        .filter(|(_, start)| **start > 0)
        .filter_map(|(id, start)| {
            let kinds: Vec<_> = info.pieces.iter().filter(|p| &p.pool == id).collect();
            let piece = kinds.iter().find(|p| p.coverable).or(kinds.first())?;
            Some(Pool {
                id: id.clone(),
                piece: piece.id.clone(),
                start: *start,
                piled: false,
            })
        })
        .collect();
    out.sort_by_key(|p| p.start);
    out
}

/// The pools each seat starts with none of and a kind of piece is taken from, by id, for a game
/// whose pieces are drawn from a bag: each a pile with room for `hold`, the most of a kind a
/// seat holds at once.
pub fn drawn(info: &GameInfo, hold: u32) -> Vec<Pool> {
    let mut out: Vec<Pool> = info
        .reserves
        .iter()
        .filter(|(_, start)| **start == 0)
        .filter_map(|(id, _)| {
            let piece = info.pieces.iter().find(|p| &p.pool == id)?;
            Some(Pool {
                id: id.clone(),
                piece: piece.id.clone(),
                start: hold,
                piled: true,
            })
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// A pile's places: `count` of them, from `foot` up, each a piece's `height` over the last.
pub fn pile(foot: Transform, height: f32, count: usize) -> Vec<Transform> {
    (0..count)
        .map(|k| {
            let mut at = foot;
            at.translation.y += height * k as f32;
            at
        })
        .collect()
}

/// How a piece of a pool stands in the line: its length along the line, how far it reaches out
/// from it, and how it is turned (about its seat's way of looking) and raised to stand on the
/// table. `low` and `high` are its model's box, `scale` the board's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stance {
    pub along: f32,
    pub out: f32,
    pub turn: Quat,
    pub raise: f32,
    /// How high it stands.
    pub height: f32,
}

impl Stance {
    /// A flat piece (less than half as thick as it is wide) on its edge, its faces along the
    /// line, unless it lies flat; any other upright.
    pub fn of(low: Vec3, high: Vec3, scale: f32, lie: Lie) -> Self {
        let size = (high - low) * scale;
        if lie == Lie::Edge && size.y * 2.0 < size.x.min(size.z) {
            // A quarter turn about x: its thickness (y) goes along the line (z), its depth (z)
            // up.
            Stance {
                along: size.y,
                out: size.x,
                turn: Quat::from_rotation_x(FRAC_PI_2),
                raise: high.z * scale,
                height: size.z,
            }
        } else {
            Stance {
                along: size.z,
                out: size.x,
                turn: Quat::IDENTITY,
                raise: -low.y * scale,
                height: size.y,
            }
        }
    }
}

/// Where each piece of each pool goes, in the line's own terms: how far out from the board's
/// side (to the piece's middle) and how far along from the near corner. A line no longer than
/// `run` goes on in another row further out. `pools` is each pool's stance and how many.
pub fn line(pools: &[(Stance, usize)], run: f32) -> Vec<Vec<Vec2>> {
    let row = pools.iter().fold(0.0f32, |w, (s, _)| w.max(s.out)) + BETWEEN_ROWS;
    let (mut rows, mut along) = (0usize, 0.0f32);
    pools
        .iter()
        .enumerate()
        .map(|(i, (stance, count))| {
            if i > 0 && along > 0.0 {
                along += BETWEEN_POOLS;
            }
            (0..*count)
                .map(|_| {
                    if along > 0.0 && along + stance.along > run {
                        rows += 1;
                        along = 0.0;
                    }
                    let at = Vec2::new(rows as f32 * row + row / 2.0, along + stance.along / 2.0);
                    along += stance.along + BETWEEN;
                    at
                })
                .collect()
        })
        .collect()
}

/// Seat `seat`'s (of `seats`) supply on the table: each pool's places, from [`line`], beside a
/// board of this `outline`, each turned as its stance says. Seats sit round the table as
/// `bowls::places` has them. Of one or two seats, along the board's side at the seat's right hand
/// from the seat's near corner, where nobody sits. Of more, that side is the next seat's, so
/// along the board's near edge before the seat, from its right hand to its left, in rows going
/// out towards it ([`own_side`]).
pub fn places(
    seat: usize,
    seats: usize,
    outline: &[Vec2],
    pools: &[(Stance, usize)],
) -> Vec<Vec<Transform>> {
    if seats > 2 {
        return own_side(seat, seats, outline, pools);
    }
    let turn = TAU * seat as f32 / seats.max(1) as f32;
    let back = Vec2::new(turn.sin(), turn.cos());
    let right = Vec2::new(turn.cos(), -turn.sin());
    let side = outline.iter().fold(0.0f32, |x, p| x.max(p.dot(right)));
    let near = outline.iter().fold(0.0f32, |z, p| z.max(p.dot(back)));
    let far = outline.iter().fold(0.0f32, |z, p| z.min(p.dot(back)));
    line(pools, near - far)
        .into_iter()
        .zip(pools)
        .map(|(at, (stance, _))| {
            at.into_iter()
                .map(|p| {
                    let on = right * (side + GAP + p.x) + back * (near - p.y);
                    Transform::from_xyz(on.x, stance.raise, on.y)
                        .with_rotation(Quat::from_rotation_y(turn) * stance.turn)
                })
                .collect()
        })
        .collect()
}

/// A supply of a table of more than two seats: along the board's near edge before the seat, as
/// long as the edge is but no wider than the seat's share of the table round its middle (the
/// lines half way to its neighbours, as `seat_boards::places` has them, half a gap short), and
/// so never before another seat. Each piece stands as it would on the seat's right, so what
/// it takes along the line is how far it reaches out there, and the other way about.
fn own_side(
    seat: usize,
    seats: usize,
    outline: &[Vec2],
    pools: &[(Stance, usize)],
) -> Vec<Vec<Transform>> {
    let turn = TAU * seat as f32 / seats as f32;
    let back = Vec2::new(turn.sin(), turn.cos());
    let right = Vec2::new(turn.cos(), -turn.sin());
    let near = outline.iter().fold(0.0f32, |z, p| z.max(p.dot(back)));
    let (lo, hi) = outline
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.dot(right)), hi.max(p.dot(right)))
        });
    let share = (near + GAP) * (PI / seats as f32).tan() - GAP / 2.0;
    let run = (hi - lo).min(2.0 * share).max(0.0);
    let crossed: Vec<(Stance, usize)> = pools
        .iter()
        .map(|(stance, count)| {
            let mut crossed = *stance;
            (crossed.along, crossed.out) = (stance.out, stance.along);
            (crossed, *count)
        })
        .collect();
    line(&crossed, run)
        .into_iter()
        .zip(pools)
        .map(|(at, (stance, _))| {
            at.into_iter()
                .map(|p| {
                    let on = back * (near + GAP + p.x) + right * (run / 2.0 - p.y);
                    Transform::from_xyz(on.x, stance.raise, on.y)
                        .with_rotation(Quat::from_rotation_y(turn) * stance.turn)
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::PieceDef;

    fn tak() -> GameInfo {
        let piece = |id: &str, pool: &str, coverable: bool| PieceDef {
            id: id.into(),
            pool: pool.into(),
            coverable,
            ..Default::default()
        };
        GameInfo {
            id: "t".into(),
            name: "T".into(),
            seats: vec![],
            board: crate::net::api::Board {
                kind: "grid".into(),
                positions: vec![],
                boards: vec![],
                regions: Default::default(),
            },
            actions: vec![],
            goals: vec![],
            // As the server lists them: by id.
            pieces: vec![
                piece("cap", "cap", false),
                piece("flat", "stone", true),
                piece("wall", "stone", false),
            ],
            counters: vec![],
            opening: None,
            reserves: [("stone", 21), ("cap", 1), ("captured", 0)]
                .map(|(k, v)| (k.to_string(), v))
                .into(),
            cards: None,
            engine: String::new(),
            clients: Vec::new(),
            endings: Default::default(),
            start: None,
            preview: Default::default(),
            sample_view: None,
            display: None,
        }
    }

    #[test]
    fn a_seat_keeps_its_stones_and_capstones_and_a_click_takes_a_flat_stone() {
        let pools = pools(&tak());
        let got: Vec<(&str, &str, u32)> = pools
            .iter()
            .map(|p| (p.id.as_str(), p.piece.as_str(), p.start))
            .collect();
        assert_eq!(got, [("cap", "cap", 1), ("stone", "flat", 21)]);
        // None at the start (Tak 4×4's capstones), or a counter: not shown.
        let mut info = tak();
        info.reserves.insert("cap".into(), 0);
        assert_eq!(super::pools(&info).len(), 1);
    }

    #[test]
    fn what_is_drawn_from_a_bag_is_a_pile_of_each_kind() {
        // The kinds a seat starts with none of, each with room for what it may hold; a pool no
        // piece is taken from (a count of captures) is no pile.
        let mut info = tak();
        info.reserves.insert("cap".into(), 0);
        let got = drawn(&info, 4);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].id.as_str(), got[0].piece.as_str()), ("cap", "cap"));
        assert!(got[0].piled && got[0].start == 4);
        assert!(pools(&info).iter().all(|p| !p.piled));
        // One on another, from the foot up.
        let places = pile(Transform::from_xyz(0.1, 0.002, 0.2), 0.004, 3);
        let heights: Vec<f32> = places.iter().map(|t| t.translation.y).collect();
        assert!((heights[0] - 0.002).abs() < 1e-6 && (heights[2] - 0.010).abs() < 1e-6);
        assert!(
            places
                .iter()
                .all(|t| t.translation.x == 0.1 && t.translation.z == 0.2)
        );
    }

    #[test]
    fn a_flat_piece_stands_on_its_edge_or_lies_flat_and_a_tall_one_upright() {
        let (low, high) = (
            Vec3::new(-0.0093, -0.0033, -0.0093),
            Vec3::new(0.0093, 0.0033, 0.0093),
        );
        let flat = Stance::of(low, high, 1.0, Lie::Edge);
        assert!(
            (flat.along - 0.0066).abs() < 1e-6,
            "its thickness along the line"
        );
        assert!(
            (flat.raise - 0.0093).abs() < 1e-6,
            "on its edge on the table"
        );
        // Its thickness turned along the line (z), its depth up.
        let up = flat.turn * Vec3::Z;
        assert!(up.y.abs() > 0.99, "{up}");
        // Laid flat, its face up: as wide along the line as it is, on its foot, as low as it is
        // thick.
        let lying = Stance::of(low, high, 1.0, Lie::Flat);
        assert_eq!(lying.turn, Quat::IDENTITY);
        assert!((lying.along - 0.0186).abs() < 1e-6 && (lying.out - 0.0186).abs() < 1e-6);
        assert!((lying.raise - 0.0033).abs() < 1e-6 && (lying.height - 0.0066).abs() < 1e-6);
        // A tall piece is upright either way.
        for lie in [Lie::Edge, Lie::Flat] {
            let pawn = Stance::of(
                Vec3::new(-0.01, 0.0, -0.01),
                Vec3::new(0.01, 0.04, 0.01),
                0.5,
                lie,
            );
            assert_eq!(pawn.turn, Quat::IDENTITY);
            assert!((pawn.along - 0.01).abs() < 1e-6 && pawn.raise == 0.0);
        }
    }

    #[test]
    fn the_line_runs_from_the_near_corner_and_wraps_into_rows() {
        let thin = Stance {
            along: 0.01,
            out: 0.02,
            turn: Quat::IDENTITY,
            raise: 0.0,
            height: 0.02,
        };
        let lines = line(&[(thin, 1), (thin, 5)], 0.04);
        assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [1, 5]);
        let first = lines[0][0];
        assert!((first.y - 0.005).abs() < 1e-6, "from the corner: {first}");
        // The second pool after a gap, then on in a second row once the run is used.
        assert!(lines[1][0].y - first.y > 0.01 + BETWEEN_POOLS - 1e-6);
        let rows: Vec<f32> = lines[1].iter().map(|p| p.x).collect();
        assert!(rows[0] < rows[4], "a second row further out: {rows:?}");
        assert!(lines.iter().flatten().all(|p| p.y < 0.04 + 1e-6));
    }

    #[test]
    fn each_seats_supply_is_beside_the_board_at_its_right_hand_near_it() {
        let half = 0.1;
        let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| Vec2::new(x * half, z * half))
            .to_vec();
        let thin = Stance {
            along: 0.01,
            out: 0.02,
            turn: Quat::IDENTITY,
            raise: 0.0,
            height: 0.02,
        };
        let mine = places(0, 2, &square, &[(thin, 3)]);
        let first = mine[0][0].translation;
        assert!(
            first.x > half + GAP,
            "beside the board to the right: {first}"
        );
        assert!(
            first.z > 0.0 && first.z < half,
            "from the near corner: {first}"
        );
        assert!(
            mine[0][2].translation.z < first.z,
            "going away from the seat"
        );
        let theirs = places(1, 2, &square, &[(thin, 3)]);
        let other = theirs[0][0].translation;
        assert!(
            other.distance(-first.with_y(0.0)) < 1e-5,
            "the other's opposite: {other}"
        );
    }
}
