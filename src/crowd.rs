//! Several pieces at one position standing side by side (a crowd), as arithmetic: for a game
//! whose look says `[board] gather = "crowd"` (`appearance::Gather`), where a position holds
//! what stands in it and nothing is built on anything. No systems here, and no game:
//! `board.rs` asks where each stands and draws them.
//!
//! The pieces of one kind and one color at a position are one model, with how many they are
//! floating over it when they are several (`groups`, `counts.rs`). The models stand round the
//! position's middle in the room it has (`stand`): one color's together, in the seats' order,
//! the largest first, each touching the one before it and as near the middle as it can be. At
//! their full size while they fit the room, then all smaller together, down to the least the
//! look allows, and beyond the room after that, still side by side.

use bevy::math::Vec2;

use crate::net::api::PieceOnBoard;

/// The space between two pieces standing side by side at their full size, in metres.
pub const GAP: f32 = 0.002;
/// How small a crowd may be drawn against its pieces' full size, when its look does not say
/// (`[board] crowd_least`), and the range a look may say.
pub const LEAST: f32 = 0.6;
pub const LEASTS: std::ops::RangeInclusive<f32> = 0.2..=1.0;

/// How near two pieces put side by side may be to what they should, in metres: what the
/// arithmetic may be out by. Far less than the space between them.
const CLEAR: f32 = 1e-5;

/// The pieces of one kind and one color at a position, drawn as one model: one of them, how
/// many they are, and the place of the last of them in the position's list as the server has
/// it (what the move being built names a piece by).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub piece: PieceOnBoard,
    pub count: usize,
    pub last: usize,
}

/// A position's pieces as the models that stand for them, in the order they are stood
/// (`stand`): one color's together, the colors in the seats' order (`colors`; one no seat
/// plays after them, by its name), and of one color the largest first (`reach`: how far a
/// kind of piece reaches from its middle), by its id where two are as large. The same pieces
/// are the same groups in the same order, however the server lists them.
pub fn groups(
    stack: &[PieceOnBoard],
    colors: &[String],
    reach: impl Fn(&str) -> f32,
) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for (place, piece) in stack.iter().enumerate() {
        match out.iter_mut().find(|g| g.piece == *piece) {
            Some(group) => {
                group.count += 1;
                group.last = place;
            }
            None => out.push(Group {
                piece: piece.clone(),
                count: 1,
                last: place,
            }),
        }
    }
    let rank = |color: &str| {
        colors
            .iter()
            .position(|c| c == color)
            .unwrap_or(colors.len())
    };
    out.sort_by(|a, b| {
        (rank(&a.piece.color), &a.piece.color)
            .cmp(&(rank(&b.piece.color), &b.piece.color))
            .then(reach(&b.piece.piece).total_cmp(&reach(&a.piece.piece)))
            .then(a.piece.piece.cmp(&b.piece.piece))
    });
    out
}

/// Where the pieces of a crowd stand: each one's place from the position's middle, in metres
/// on the table (x, z), and how large they all are against their full size.
#[derive(Debug, Clone, PartialEq)]
pub struct Crowd {
    pub at: Vec<Vec2>,
    pub scale: f32,
}

/// Stands pieces side by side round a position's middle, in the order given: `reaches` is how
/// far each reaches from its own middle at its full size (the radius of its foot), `room` how
/// far the position reaches from its middle, both in metres, and `least` how small they may
/// be drawn.
///
/// The first is put down, the second beside it, and each after that touching the one before
/// it and one more, as near the first as it fits: a coil, so those that follow one another
/// (one color's) stand together. The whole is then centred on the position's middle. They
/// are their full size while they fit the room, all smaller together when they do not, and
/// never smaller than `least`: past that they reach beyond the room, still side by side. One
/// piece alone stands in the middle at its full size, whatever the room, as on any board.
///
/// The same pieces always stand the same way. One more at the end moves the others only as
/// far as the whole is centred again, or made smaller.
pub fn stand(reaches: &[f32], room: f32, least: f32) -> Crowd {
    if reaches.len() < 2 {
        return Crowd {
            at: vec![Vec2::ZERO; reaches.len()],
            scale: 1.0,
        };
    }
    let padded: Vec<f32> = reaches.iter().map(|r| r.max(0.0) + GAP / 2.0).collect();
    let coil = coil(&padded);
    let middle = middle(&coil, reaches);
    let reach = coil
        .iter()
        .zip(reaches)
        .map(|(p, r)| p.distance(middle) + r)
        .fold(0.0, f32::max);
    let least = least.clamp(*LEASTS.start(), *LEASTS.end());
    let scale = if reach <= room {
        1.0
    } else {
        (room / reach).max(least)
    };
    Crowd {
        at: coil.iter().map(|p| (*p - middle) * scale).collect(),
        scale,
    }
}

/// Circles of these radii side by side, the first at the origin: each after the second
/// touching the one before it and an earlier one, where it overlaps none and is nearest the
/// origin.
fn coil(radii: &[f32]) -> Vec<Vec2> {
    let mut at: Vec<Vec2> = Vec::with_capacity(radii.len());
    for (k, &r) in radii.iter().enumerate() {
        let next = match k {
            0 => Vec2::ZERO,
            1 => Vec2::X * (radii[0] + r),
            _ => {
                let last = k - 1;
                let fits = |c: &Vec2| (0..k).all(|m| c.distance(at[m]) >= radii[m] + r - CLEAR);
                (0..last)
                    .filter_map(|j| touching(at[last], radii[last] + r, at[j], radii[j] + r))
                    .flatten()
                    .filter(fits)
                    .reduce(|best, c| if nearer(c, best, at[last]) { c } else { best })
                    // Never, with two circles down: one rolled round the last meets another.
                    .unwrap_or_else(|| {
                        let beyond = at
                            .iter()
                            .zip(radii)
                            .map(|(p, q)| p.length() + q)
                            .fold(0.0, f32::max);
                        Vec2::X * (beyond + r)
                    })
            }
        };
        at.push(next);
    }
    at
}

/// The two points `from_a` away from `a` and `from_b` away from `b`, if there are any.
fn touching(a: Vec2, from_a: f32, b: Vec2, from_b: f32) -> Option<[Vec2; 2]> {
    let d = a.distance(b);
    if d < 1e-9 || d > from_a + from_b || d < (from_a - from_b).abs() {
        return None;
    }
    let along = (from_a * from_a - from_b * from_b + d * d) / (2.0 * d);
    let off = (from_a * from_a - along * along).max(0.0).sqrt();
    let way = (b - a) / d;
    let foot = a + way * along;
    Some([foot + way.perp() * off, foot - way.perp() * off])
}

/// Whether `c` is the better place than `best`: nearer the origin, or as near and further
/// round it from `last` the one way, so a coil keeps turning the way it began.
fn nearer(c: Vec2, best: Vec2, last: Vec2) -> bool {
    let by = c.length() - best.length();
    if by.abs() > CLEAR {
        by < 0.0
    } else {
        last.perp_dot(c) > last.perp_dot(best)
    }
}

/// The middle of the smallest circle round circles at `at` of radii `radii`. How far the
/// farthest of them reaches from a point is least there and grows away from it on every
/// side, so the point is found by narrowing in on it one axis inside the other.
fn middle(at: &[Vec2], radii: &[f32]) -> Vec2 {
    let far = |c: Vec2| {
        at.iter()
            .zip(radii)
            .map(|(p, r)| p.distance(c) + r)
            .fold(0.0, f32::max)
    };
    let (lo, hi) = at.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let down = |x: f32| least(lo.y, hi.y, |y| far(Vec2::new(x, y)));
    let x = least(lo.x, hi.x, |x| far(Vec2::new(x, down(x))));
    Vec2::new(x, down(x))
}

/// Where between `lo` and `hi` a number that falls and then rises is least.
fn least(mut lo: f32, mut hi: f32, of: impl Fn(f32) -> f32) -> f32 {
    for _ in 0..48 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if of(a) <= of(b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    (lo + hi) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(kind: &str, color: &str) -> PieceOnBoard {
        PieceOnBoard {
            piece: kind.into(),
            color: color.into(),
        }
    }

    /// No two overlap, as large as they are drawn, and each keeps the space between them.
    fn apart(reaches: &[f32], crowd: &Crowd) {
        for i in 0..reaches.len() {
            for j in 0..i {
                let between = crowd.at[i].distance(crowd.at[j]);
                let need = (reaches[i] + reaches[j] + GAP) * crowd.scale;
                assert!(
                    between >= need - 2.0 * CLEAR,
                    "{j} and {i} of {reaches:?}: {between} apart, {need} needed"
                );
            }
        }
    }

    /// How far the crowd reaches from the position's middle.
    fn reach(reaches: &[f32], crowd: &Crowd) -> f32 {
        crowd
            .at
            .iter()
            .zip(reaches)
            .map(|(p, r)| p.length() + r * crowd.scale)
            .fold(0.0, f32::max)
    }

    #[test]
    fn like_pieces_are_one_group_and_the_groups_are_in_the_seats_order_largest_first() {
        // As a server might list them: in no order.
        let stack = [
            piece("pawn", "black"),
            piece("king", "white"),
            piece("pawn", "white"),
            piece("pawn", "black"),
            piece("rook", "white"),
            piece("pawn", "grey"),
            piece("pawn", "black"),
            piece("bishop", "white"),
        ];
        let colors = ["white".to_string(), "black".to_string()];
        let reach = |kind: &str| match kind {
            "king" => 0.010,
            "pawn" => 0.007,
            _ => 0.009,
        };
        let found = groups(&stack, &colors, reach);
        let said: Vec<(&str, &str, usize, usize)> = found
            .iter()
            .map(|g| {
                (
                    g.piece.color.as_str(),
                    g.piece.piece.as_str(),
                    g.count,
                    g.last,
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                // White's, the largest first, and two as large by their ids.
                ("white", "king", 1, 1),
                ("white", "bishop", 1, 7),
                ("white", "rook", 1, 4),
                ("white", "pawn", 1, 2),
                // Black's three pawns are one model: the last of them is the sixth listed.
                ("black", "pawn", 3, 6),
                // A color no seat plays comes after the seats'.
                ("grey", "pawn", 1, 5),
            ]
        );
        // The same pieces listed another way round are the same groups in the same order.
        let mut turned = stack.to_vec();
        turned.reverse();
        let again = groups(&turned, &colors, reach);
        assert_eq!(
            again
                .iter()
                .map(|g| (&g.piece, g.count))
                .collect::<Vec<_>>(),
            found
                .iter()
                .map(|g| (&g.piece, g.count))
                .collect::<Vec<_>>()
        );
        assert!(groups(&[], &colors, reach).is_empty());
    }

    #[test]
    fn one_piece_stands_in_the_middle_at_its_full_size_whatever_the_room() {
        assert_eq!(
            stand(&[0.02], 0.005, 0.6),
            Crowd {
                at: vec![Vec2::ZERO],
                scale: 1.0
            }
        );
        assert!(stand(&[], 0.03, 0.6).at.is_empty());
    }

    #[test]
    fn two_pieces_stand_either_side_of_the_middle() {
        let crowd = stand(&[0.008, 0.008], 0.03, 0.6);
        assert_eq!(crowd.scale, 1.0);
        assert!((crowd.at[0] + crowd.at[1]).length() < 1e-5, "{crowd:?}");
        assert!((crowd.at[0].distance(crowd.at[1]) - (0.016 + GAP)).abs() < 1e-5);
        // A large one and a small one: the two of them are centred, not the large one.
        let crowd = stand(&[0.017, 0.0075], 0.026, 0.6);
        assert_eq!(crowd.scale, 1.0, "they fit side by side once centred");
        assert!((reach(&[0.017, 0.0075], &crowd) - (0.017 + 0.0075 + GAP / 2.0)).abs() < 1e-4);
    }

    #[test]
    fn no_two_pieces_of_a_crowd_overlap_however_many_or_large() {
        // Nine alike, as a made-up game might have in one cell.
        let nine = [0.007; 9];
        for room in [0.5, 0.03, 0.02, 0.005] {
            apart(&nine, &stand(&nine, room, 0.6));
        }
        // Mixed sizes, three colors' worth, the largest of each first.
        let mixed = [
            0.017, 0.0105, 0.0105, 0.0075, 0.017, 0.013, 0.0075, 0.0135, 0.0105, 0.0075, 0.0055,
        ];
        for count in 2..=mixed.len() {
            for room in [0.5, 0.05, 0.026] {
                apart(&mixed[..count], &stand(&mixed[..count], room, 0.6));
            }
        }
        // Many: forty of them still stand side by side.
        let many: Vec<f32> = (0..40).map(|i| 0.005 + 0.001 * (i % 7) as f32).collect();
        apart(&many, &stand(&many, 0.03, 0.6));
    }

    #[test]
    fn each_piece_touches_the_one_before_it_so_those_that_follow_one_another_stand_together() {
        let reaches = [0.017, 0.0105, 0.0075, 0.017, 0.0075, 0.0075, 0.013, 0.0105];
        let crowd = stand(&reaches, 0.5, 0.6);
        for i in 1..reaches.len() {
            let between = crowd.at[i].distance(crowd.at[i - 1]);
            assert!(
                (between - (reaches[i] + reaches[i - 1] + GAP)).abs() < 3.0 * CLEAR,
                "{i}: {between}"
            );
        }
        // Round the first, the largest: seven alike make a ring of six round one.
        let seven = [0.007; 7];
        let crowd = stand(&seven, 0.5, 0.6);
        let centre = crowd.at[0];
        for p in &crowd.at[1..] {
            assert!((p.distance(centre) - (0.014 + GAP)).abs() < 3.0 * CLEAR);
        }
        assert!(centre.length() < 1e-4, "the one in the middle: {centre}");
    }

    #[test]
    fn a_crowd_is_full_size_while_it_fits_then_smaller_together_and_never_under_the_least() {
        // Pawns 15 mm across, 2 mm apart: seven are one with six round it, 24.5 mm out.
        let room = 0.026;
        for count in 2..=7 {
            let pawns = vec![0.0075; count];
            let crowd = stand(&pawns, room, 0.6);
            assert_eq!(crowd.scale, 1.0, "{count} fit");
            assert!(reach(&pawns, &crowd) <= room);
        }
        // An eighth does not fit: all eight are smaller, and inside the room again.
        let eight = [0.0075; 8];
        let crowd = stand(&eight, room, 0.6);
        assert!(crowd.scale < 1.0 && crowd.scale > 0.6, "{}", crowd.scale);
        assert!((reach(&eight, &crowd) - room).abs() < 1e-5);
        apart(&eight, &crowd);
        // The more there are the smaller, down to the least, and no smaller: then they
        // reach beyond the room, still side by side.
        let mut last = 1.0;
        for count in 8..40 {
            let pawns = vec![0.0075; count];
            let crowd = stand(&pawns, room, 0.6);
            assert!(crowd.scale <= last + 1e-6 && crowd.scale >= 0.6);
            last = crowd.scale;
            if crowd.scale > 0.6 {
                assert!(reach(&pawns, &crowd) <= room + 1e-5);
            } else {
                assert!(reach(&pawns, &crowd) > room);
            }
            apart(&pawns, &crowd);
        }
        assert_eq!(last, 0.6, "forty pawns are past the least");
        // The least a look may say is kept within what one may.
        assert_eq!(stand(&[0.0075; 40], 0.005, 0.01).scale, *LEASTS.start());
        assert_eq!(stand(&[0.0075; 40], room, 7.0).scale, 1.0);
    }

    #[test]
    fn the_same_pieces_always_stand_the_same_way_and_one_more_keeps_the_rest_as_they_were() {
        let reaches = [0.017, 0.0105, 0.0075, 0.017, 0.0075, 0.013];
        assert_eq!(stand(&reaches, 0.05, 0.6), stand(&reaches, 0.05, 0.6));
        // One more at the end: the others stand as they did to one another (the whole is
        // only centred again).
        let before = stand(&reaches[..5], 0.5, 0.6);
        let after = stand(&reaches, 0.5, 0.6);
        let moved = after.at[0] - before.at[0];
        for i in 0..5 {
            assert!(
                (after.at[i] - before.at[i]).distance(moved) < 1e-4,
                "{i}: {} then {}",
                before.at[i],
                after.at[i]
            );
        }
        assert!(moved.length() < 0.02);
    }

    #[test]
    fn the_whole_crowd_is_centred_on_the_positions_middle() {
        // As far out on one side as on the other, along both axes.
        let reaches = [0.017, 0.0105, 0.0075, 0.017, 0.0075];
        let crowd = stand(&reaches, 0.5, 0.6);
        let out = reach(&reaches, &crowd);
        // No other middle would do with less: a step any way reaches further.
        for step in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let from = step * 0.001;
            let other = crowd
                .at
                .iter()
                .zip(&reaches)
                .map(|(p, r)| p.distance(from) + r)
                .fold(0.0, f32::max);
            assert!(other >= out - 1e-5, "{step}: {other} against {out}");
        }
    }
}
