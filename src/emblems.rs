//! A seat's emblem set into the board's margin on its side, for a game whose look has
//! `[emblems]`: a base sunk into the board (a dais of stone), the seat's own piece in the
//! middle of it (its sign), and, while it is that seat's impulse, light in the seat's paint
//! rising round it (`highlight::Beacon`). So whose turn it is can be read off the board's edge,
//! from any side of the table. They only show: nothing of them takes a click.
//!
//! Where they lie (`places`): each seat's emblem and what lies beside it (its group: a slab, a
//! pen, its tallies) lie square to one side of the margin, read from outside that side, wholly
//! within the margin there and clear of its ends, so nothing of it is askew across a corner or
//! off the slab. The seats are shared among the board's sides in the order they sit
//! (`seating.rs`): each to the side whose way out from the board is nearest its own, several on
//! one side spread along it in that order; where a side has too little room, a seat at an end of
//! it goes on to the next side, and where that has none either, every seat's group is drawn
//! smaller alike.
//!
//! That, how one stands in the board (`stand`) and whose is lit (`lit_seat`) are plain
//! arithmetic with no game in it; the board lays them (`board.rs`, which knows its pieces), and
//! `light` here puts the light on the one whose seat is to play.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::highlight::Beacon;
use crate::net::WatchStatus;
use crate::table::Table;

pub struct EmblemsPlugin;

impl Plugin for EmblemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>()
            .add_systems(Update, light);
    }
}

/// A seat's emblem on the board: whose it is, and the light it has while that seat is to play
/// (the seat's paint, how far out from its middle the light rises, and the height of the top
/// it rises from, in the emblem's own space, which is not scaled).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Emblem {
    pub seat: u32,
    pub paint: Color,
    pub radius: f32,
    pub top: f32,
}

/// Where a seat's emblem lies (`places`): its middle on the table (x, z), how it is turned
/// about the vertical, to be read from outside the side of the margin it lies along (the way
/// out of the board there is `(sin, cos)` of it, and the seat's right hand `(cos, -sin)`), and
/// how large what is laid for the seat is drawn against what the look says: 1, or less where
/// the board's sides have too little room for every seat's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: Vec2,
    pub turn: f32,
    pub scale: f32,
}

/// The least stone between two seats' groups along a side, and between a group and the side's
/// end, against a group's width.
const SPARE: f32 = 0.1;

/// On a board none of whose sides holds a seat's group at full size, a side shorter than this
/// share of its longest holds none: a corner cut off, as a hexagonal board of hexagons has
/// between its long sides.
const SHORTEST: f32 = 0.3;

/// How near two ways may be and still count as as near a seat's as each other.
const TIE: f32 = 1e-4;

/// Where each of `seats` seats' emblem lies, in the order they sit (`seating.rs`): each seat's
/// group, the box `group` round its emblem's middle in the emblem's own frame at full size (x to
/// the seat's right, y towards the seat: what lies beside it, `board.rs` says), lies square to a
/// side of the board's margin, `margin` wide round its playing area (`playing`, a convex outline
/// about the table's middle, counter-clockwise), wholly within the margin by that side and clear
/// of its ends: half way across the margin, or as near as keeps the box in it. Which side is
/// `share`'s to say; several on one side are spread along it in the order they sit, as far from
/// each other and from the side's ends as the room allows. Every seat's is drawn as large as the
/// fullest side and the margin's width let all of them be, alike. None for a board with no side.
pub fn places(seats: usize, playing: &[Vec2], margin: f32, group: Rect) -> Vec<Option<Place>> {
    let (wide, deep) = (group.width().max(1e-4), group.height().max(1e-4));
    let sides = sides(playing, wide);
    if sides.is_empty() || !margin.is_finite() || margin <= 0.0 {
        return vec![None; seats];
    }
    let ways: Vec<f32> = (0..seats).map(|i| TAU * i as f32 / seats as f32).collect();
    let on = share(&ways, &sides, wide);
    let on_side = |j: usize| -> Vec<usize> {
        let mut here: Vec<usize> = (0..seats).filter(|i| on[*i] == j).collect();
        // In the order they sit, which is round from the side's way out.
        here.sort_by(|a, b| {
            apart(ways[*a], sides[j].turn).total_cmp(&apart(ways[*b], sides[j].turn))
        });
        here
    };
    let scale = (0..sides.len())
        .map(|j| (j, on_side(j).len()))
        .filter(|(_, count)| *count > 0)
        .map(|(j, count)| fit(sides[j].long, wide, count))
        .fold((margin / deep).min(1.0), f32::min);
    // Across the margin: half way, or as near as keeps the group within it.
    let out = (margin / 2.0)
        .max(-group.min.y * scale)
        .min(margin - group.max.y * scale);
    let mut placed = vec![None; seats];
    for (j, side) in sides.iter().enumerate() {
        let here = on_side(j);
        let (count, w) = (here.len() as f32, wide * scale);
        let gap = (side.long - count * w) / (count + 1.0);
        for (k, seat) in here.into_iter().enumerate() {
            // Each further round the table is further to the seats' right, which is back along
            // the side: the first at its far end, where the group's left end lies.
            let left_end = side.long - gap - k as f32 * (w + gap);
            let along = left_end + group.min.x * scale;
            placed[seat] = Some(Place {
                at: side.start + side.along * along + side.out * out,
                turn: side.turn,
                scale,
            });
        }
    }
    placed
}

/// One side of a board's playing area, as groups lie along it: its first corner
/// (counter-clockwise), the way along it and the way out of the board across it, how long it
/// is, and how what lies along it is turned to be read from outside it (`out` is its sin, cos).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Side {
    start: Vec2,
    along: Vec2,
    out: Vec2,
    long: f32,
    turn: f32,
}

/// The sides of `playing` (a convex outline, counter-clockwise) that may hold a group `wide`
/// across, in the order of their ways out (`turn`), which is the order the seats sit round the
/// table: those that hold one at full size (a corner cut off a board, or the end of a long
/// narrow one, holds none), or on a board where none does, those not much shorter than its
/// longest (`SHORTEST`).
fn sides(playing: &[Vec2], wide: f32) -> Vec<Side> {
    let n = playing.len();
    if n < 3 {
        return Vec::new();
    }
    let all: Vec<Side> = (0..n)
        .filter_map(|i| {
            let (a, b) = (playing[i], playing[(i + 1) % n]);
            let long = a.distance(b);
            if !long.is_finite() || long <= 1e-6 {
                return None;
            }
            let along = (b - a) / long;
            let out = Vec2::new(along.y, -along.x);
            let turn = out.x.atan2(out.y).rem_euclid(TAU);
            Some(Side {
                start: a,
                along,
                out,
                long,
                turn,
            })
        })
        .collect();
    let longest = all.iter().map(|s| s.long).fold(0.0, f32::max);
    let roomy = all.iter().any(|s| holds(s.long, wide) > 0);
    let mut sides: Vec<Side> = all
        .into_iter()
        .filter(|s| match roomy {
            true => holds(s.long, wide) > 0,
            false => s.long >= longest * SHORTEST,
        })
        .collect();
    sides.sort_by(|a, b| a.turn.total_cmp(&b.turn));
    sides
}

/// How far the way `a` is turned from `b`, the shorter way round: within half a turn either way.
fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(TAU);
    if d > PI { d - TAU } else { d }
}

/// How many groups `wide` across lie along `long` of a side at full size, `SPARE` of one apart
/// and from either end.
fn holds(long: f32, wide: f32) -> usize {
    ((long / wide - SPARE) / (1.0 + SPARE)).floor().max(0.0) as usize
}

/// How large `count` groups `wide` across may be drawn to lie along `long` of a side, `SPARE`
/// of one apart and from either end: at most full size.
fn fit(long: f32, wide: f32, count: usize) -> f32 {
    (long / (wide * (count as f32 * (1.0 + SPARE) + SPARE))).min(1.0)
}

/// Which of `sides` each seat's group lies along, for seats whose ways out from the table's
/// middle are `ways`, in the order they sit: the side whose way out is nearest the seat's own
/// (of two as near, the longer, and of two as long, the one further round the table). Where a
/// side holds more than fit along it at full size, the seat at one of its ends goes on to the
/// side beyond that end, while that one has room: of the two ends, the one turned the less from
/// its seat's way (of two as little, the seat further back, to the side before). The order the
/// seats sit in is kept round the table.
fn share(ways: &[f32], sides: &[Side], wide: f32) -> Vec<usize> {
    let m = sides.len();
    let nearest = |way: f32| {
        (0..m)
            .reduce(|best, j| {
                let (d, e) = (apart(way, sides[j].turn), apart(way, sides[best].turn));
                let (long, other) = (sides[j].long, sides[best].long);
                let better = if (d.abs() - e.abs()).abs() > TIE {
                    d.abs() < e.abs()
                } else if (long - other).abs() > 1e-6 {
                    long > other
                } else {
                    // Further round the table: the side's way is ahead of the seat's.
                    d < e
                };
                if better { j } else { best }
            })
            .unwrap_or(0)
    };
    let mut on: Vec<usize> = ways.iter().map(|way| nearest(*way)).collect();
    if m < 2 {
        return on;
    }
    for _ in 0..ways.len() * m {
        let count = |on: &[usize], j: usize| on.iter().filter(|s| **s == j).count();
        let over = |on: &[usize], j: usize| count(on, j).saturating_sub(holds(sides[j].long, wide));
        let Some(j) = (0..m)
            .filter(|j| over(&on, *j) > 0)
            .max_by_key(|j| over(&on, *j))
        else {
            break;
        };
        let mut here: Vec<usize> = (0..ways.len()).filter(|i| on[*i] == j).collect();
        here.sort_by(|a, b| {
            apart(ways[*a], sides[j].turn).total_cmp(&apart(ways[*b], sides[j].turn))
        });
        let ends = [
            (here[0], (j + m - 1) % m),
            (here[here.len() - 1], (j + 1) % m),
        ];
        let Some((seat, to, _)) = ends
            .into_iter()
            .filter(|(_, to)| count(&on, *to) < holds(sides[*to].long, wide))
            .map(|(seat, to)| {
                let turned = apart(ways[seat], sides[to].turn).abs()
                    - apart(ways[seat], sides[j].turn).abs();
                (seat, to, turned)
            })
            // Of two turned as little, the first: the seat further back goes back a side.
            .min_by(|a, b| match (a.2 - b.2).abs() <= TIE {
                true => std::cmp::Ordering::Equal,
                false => a.2.total_cmp(&b.2),
            })
        else {
            break;
        };
        on[seat] = to;
    }
    on
}

/// How an emblem stands in the board: the height of its base's origin and of the origin of
/// the piece on it, over a board whose top is at `top`. Each of `base` and `piece` is where
/// its model's foot is below its origin (a piece's `foot`) as drawn on the board; `rests` is
/// how high above the base's foot what is on it rests, and `sunk` how much of the base is
/// under the board's top, both as drawn on the board; `scale` is how much larger than that
/// the emblem is drawn.
pub fn stand(top: f32, base: f32, piece: f32, rests: f32, sunk: f32, scale: f32) -> (f32, f32) {
    let foot = top - sunk * scale;
    (foot - base * scale, foot + (rests - piece) * scale)
}

/// The seat whose emblem is lit: the seat on impulse in the position drawn, while the game is
/// played.
pub fn lit_seat(table: &Table) -> Option<u32> {
    (table.state.status == "active")
        .then_some(table.state.impulse_seat)
        .flatten()
}

/// Puts the light on the emblem of the seat to play, and takes it off the others'.
fn light(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    emblems: Query<(Entity, &Emblem, Has<Beacon>)>,
) {
    let lit = watch.table.as_ref().and_then(lit_seat);
    for (entity, emblem, has) in &emblems {
        match (lit == Some(emblem.seat), has) {
            (true, false) => {
                commands.entity(entity).insert(Beacon {
                    paint: emblem.paint,
                    radius: emblem.radius,
                    top: emblem.top,
                    dark: false,
                });
            }
            (false, true) => {
                commands.entity(entity).remove::<Beacon>();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slab;

    /// A board `wide` across and `deep` from the player's side to the far side, as an outline
    /// about the table's middle.
    fn board(wide: f32, deep: f32) -> Vec<Vec2> {
        slab::hull(
            &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, z)| Vec2::new(x * wide / 2.0, z * deep / 2.0)),
        )
    }

    /// A hexagon with sides `side` long, a side towards the player (`pointed` false) or a
    /// corner.
    fn hexagon(side: f32, pointed: bool) -> Vec<Vec2> {
        let from = if pointed { PI / 6.0 } else { 0.0 };
        slab::hull(
            &(0..6)
                .map(|k| Vec2::from_angle(from + k as f32 * PI / 3.0) * side)
                .collect::<Vec<_>>(),
        )
    }

    /// A seat's things as a look lays them round its emblem: 169 mm along its side, the most
    /// to the seat's left, and 69 mm across the margin.
    const GROUP: Rect = Rect {
        min: Vec2::new(-0.0975, -0.0344),
        max: Vec2::new(0.0713, 0.0344),
    };
    const MARGIN: f32 = 0.07;

    /// The corners of the group at `place`, on the table.
    fn corners(place: &Place, group: Rect) -> [Vec2; 4] {
        let back = Vec2::new(place.turn.sin(), place.turn.cos());
        let right = Vec2::new(place.turn.cos(), -place.turn.sin());
        [
            (group.min.x, group.min.y),
            (group.max.x, group.min.y),
            (group.max.x, group.max.y),
            (group.min.x, group.max.y),
        ]
        .map(|(x, y)| place.at + (right * x + back * y) * place.scale)
    }

    /// Whether two boxes on the table overlap (more than touch): no line parts them.
    fn overlap(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
        let axes = [a[1] - a[0], a[3] - a[0], b[1] - b[0], b[3] - b[0]].map(|e| e.perp());
        axes.iter().all(|axis| {
            let range = |c: &[Vec2; 4]| {
                c.iter()
                    .map(|p| p.dot(*axis))
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| {
                        (lo.min(x), hi.max(x))
                    })
            };
            let ((lo_a, hi_a), (lo_b, hi_b)) = (range(a), range(b));
            hi_a > lo_b + 1e-6 && hi_b > lo_a + 1e-6
        })
    }

    /// Checks that each seat's group lies square to a side of `playing`, read from outside it,
    /// wholly within the margin by that side and clear of its ends, no two overlapping, all as
    /// large as each other, and in the order the seats sit round the table (and along a side,
    /// each further to the seats' right). Their sides' ways out, in seat order.
    fn check(seats: usize, playing: &[Vec2], what: &str) -> Vec<f32> {
        let placed: Vec<Place> = places(seats, playing, MARGIN, GROUP)
            .into_iter()
            .map(|p| p.expect("a board with sides has a place for every seat"))
            .collect();
        assert_eq!(placed.len(), seats, "{what}");
        let n = playing.len();
        let scale = placed.first().map_or(1.0, |p| p.scale);
        for (i, place) in placed.iter().enumerate() {
            let what = format!("{what}, seat {i} of {seats}");
            assert!(place.scale > 0.0 && place.scale <= 1.0, "{what}");
            assert_eq!(place.scale, scale, "all alike, {what}");
            let back = Vec2::new(place.turn.sin(), place.turn.cos());
            let side = (0..n)
                .map(|k| (playing[k], playing[(k + 1) % n]))
                .find(|(a, b)| {
                    let along = (*b - *a).normalize();
                    Vec2::new(along.y, -along.x).distance(back) < 1e-4
                })
                .unwrap_or_else(|| panic!("square to a side, {what}"));
            let (a, b) = side;
            let (along, long) = ((b - a).normalize(), a.distance(b));
            let spare = SPARE * GROUP.width() * place.scale;
            for c in corners(place, GROUP) {
                let (on, out) = ((c - a).dot(along), (c - a).dot(back));
                assert!(
                    (-1e-5..=MARGIN + 1e-5).contains(&out),
                    "within the margin, {what}: {out}"
                );
                assert!(
                    on >= spare - 1e-5 && on <= long - spare + 1e-5,
                    "clear of the side's ends, {what}: {on} of {long}"
                );
            }
            for (j, other) in placed.iter().enumerate().skip(i + 1) {
                assert!(
                    !overlap(&corners(place, GROUP), &corners(other, GROUP)),
                    "{what} and seat {j}"
                );
            }
        }
        // Round the table once, in the order they sit.
        let round: f32 = (0..seats)
            .map(|i| (placed[(i + 1) % seats].turn - placed[i].turn).rem_euclid(TAU))
            .sum();
        assert!(
            seats < 2 || (round - TAU).abs() < 1e-3 || round.abs() < 1e-3,
            "in the order they sit, {what}: {round}"
        );
        for pair in placed.windows(2) {
            if (pair[0].turn - pair[1].turn).abs() < 1e-6 {
                let right = Vec2::new(pair[0].turn.cos(), -pair[0].turn.sin());
                assert!(
                    (pair[1].at - pair[0].at).dot(right) > 0.0,
                    "the next to the right, {what}"
                );
            }
        }
        placed.iter().map(|p| p.turn).collect()
    }

    /// Which side each seat's group lies along on a rectangular board: its way out, as a word.
    fn sides_of(turns: &[f32]) -> Vec<&'static str> {
        turns
            .iter()
            .map(
                |t| match (t.rem_euclid(TAU) / (PI / 2.0)).round() as i32 % 4 {
                    0 => "near",
                    1 => "right",
                    2 => "far",
                    _ => "left",
                },
            )
            .collect()
    }

    #[test]
    fn four_seats_have_theirs_in_the_middle_of_each_side_of_the_margin() {
        let placed = places(4, &board(0.9, 0.449), 0.12, GROUP);
        let at: Vec<Vec2> = placed.iter().map(|p| p.unwrap().at).collect();
        // The first on the player's side (+z), then round the table as the seats sit, each half
        // way across the margin.
        let wanted = [
            Vec2::new(0.0, 0.2245 + 0.06),
            Vec2::new(0.45 + 0.06, 0.0),
            Vec2::new(0.0, -0.2245 - 0.06),
            Vec2::new(-0.45 - 0.06, 0.0),
        ];
        for (i, (at, wanted)) in at.iter().zip(wanted).enumerate() {
            // The group's middle in the side's, not its emblem's: the group reaches further to
            // the seat's left.
            let turn = TAU * i as f32 / 4.0;
            let right = Vec2::new(turn.cos(), -turn.sin());
            let middle = (GROUP.min.x + GROUP.max.x) / 2.0;
            assert!(
                (*at + right * middle).distance(wanted) < 1e-5,
                "{at} for {wanted}"
            );
        }
        // Each turned to be read from its own side, which is its seat's, at full size.
        for (i, place) in placed.iter().enumerate() {
            let place = place.unwrap();
            assert!(apart(place.turn, TAU * i as f32 / 4.0).abs() < 1e-6);
            assert_eq!(place.scale, 1.0);
        }
    }

    #[test]
    fn five_seats_round_a_wide_board_have_two_across_from_the_player() {
        let turns = check(5, &board(0.9, 0.449), "five");
        assert_eq!(sides_of(&turns), ["near", "right", "far", "far", "left"]);
        let placed: Vec<Place> = places(5, &board(0.9, 0.449), MARGIN, GROUP)
            .into_iter()
            .flatten()
            .collect();
        // Those across the table spread along the far side, as far from each other as from its
        // ends, the first to sit on the right as the player sees it.
        let (third, fourth) = (placed[2], placed[3]);
        let middle = |p: Place| p.at.x + (GROUP.min.x + GROUP.max.x) / 2.0 * p.turn.cos();
        assert!(third.at.x > 0.0 && fourth.at.x < 0.0);
        let w = GROUP.width();
        let gap = (0.9 - 2.0 * w) / 3.0;
        assert!(
            (middle(third) - (gap / 2.0 + w / 2.0)).abs() < 1e-5,
            "{third:?}"
        );
        assert!(
            (middle(fourth) + (gap / 2.0 + w / 2.0)).abs() < 1e-5,
            "{fourth:?}"
        );
        assert!(placed.iter().all(|p| p.scale == 1.0));
    }

    #[test]
    fn three_seats_have_theirs_on_the_sides_nearest_them() {
        let turns = check(3, &board(0.9, 0.449), "three");
        assert_eq!(sides_of(&turns), ["near", "right", "left"]);
    }

    #[test]
    fn however_many_the_seats_each_lies_square_to_a_side_within_the_margin() {
        let boards = [
            ("a wide board", board(0.9, 0.449)),
            ("a deep board", board(0.449, 0.9)),
            ("a square board", board(0.45, 0.45)),
            ("a hexagon", hexagon(0.3, false)),
            ("a hexagon with a corner to the player", hexagon(0.3, true)),
        ];
        for (what, playing) in &boards {
            for seats in 1..=8 {
                check(seats, playing, what);
            }
        }
        assert!(places(0, &board(0.9, 0.449), MARGIN, GROUP).is_empty());
        assert_eq!(places(2, &[], MARGIN, GROUP), [None, None]);
    }

    #[test]
    fn where_a_side_has_too_little_room_a_seat_goes_on_to_the_next() {
        // Five round a deep narrow board whose far side holds one: the two nearest it are as
        // near, and the first of them goes on to the side at its right, as the next sits.
        let turns = check(5, &board(0.3, 0.6), "five round a deep narrow board");
        assert_eq!(sides_of(&turns), ["near", "right", "right", "far", "left"]);
        let placed: Vec<Place> = places(5, &board(0.3, 0.6), MARGIN, GROUP)
            .into_iter()
            .flatten()
            .collect();
        assert!(placed.iter().all(|p| p.scale == 1.0));
        // The one passed on, at the far end of the side, past the seat nearer it.
        assert!(placed[2].at.y < placed[1].at.y);
    }

    #[test]
    fn a_seat_as_near_two_sides_goes_to_the_longer_or_the_one_further_round() {
        // Eight round a square board: two on each side, those at its corners to the side
        // further round the table.
        let turns = check(8, &board(0.45, 0.45), "eight round a square");
        assert_eq!(
            sides_of(&turns),
            [
                "near", "right", "right", "far", "far", "left", "left", "near"
            ]
        );
        // On a deep board, the seats at its corners go to its long sides.
        let turns = check(8, &board(0.449, 0.9), "eight round a deep board");
        assert_eq!(
            sides_of(&turns),
            [
                "near", "right", "right", "right", "far", "left", "left", "left"
            ]
        );
    }

    #[test]
    fn the_ends_of_a_long_narrow_board_hold_none() {
        // Ends too short for one seat's things: the seats there have theirs along the long
        // sides, each to the one further round the table.
        let turns = check(4, &board(0.9, 0.15), "four round a long narrow board");
        assert_eq!(sides_of(&turns), ["near", "far", "far", "near"]);
        // On a board too small for anybody's at full size, its ends hold them as its sides do.
        let turns = check(4, &board(0.16, 0.08), "four round a small board");
        assert_eq!(sides_of(&turns), ["near", "right", "far", "left"]);
    }

    #[test]
    fn where_no_side_has_room_every_seats_things_are_smaller_alike() {
        // Eight round a hexagon each of whose sides holds one at full size.
        let playing = hexagon(0.25, false);
        check(8, &playing, "eight round a hexagon");
        let placed: Vec<Place> = places(8, &playing, MARGIN, GROUP)
            .into_iter()
            .flatten()
            .collect();
        let scale = 0.25 / (GROUP.width() * (2.0 * (1.0 + SPARE) + SPARE));
        assert!(
            placed.iter().all(|p| (p.scale - scale).abs() < 1e-5),
            "{placed:?}"
        );
        // Six fit at full size, one on each side.
        let turns = check(6, &playing, "six round a hexagon");
        let mut ways: Vec<i32> = turns
            .iter()
            .map(|t| (t.to_degrees()).round() as i32)
            .collect();
        ways.dedup();
        assert_eq!(ways.len(), 6);
        // And a margin too narrow for a group across it makes them smaller too.
        let narrow = places(4, &board(0.9, 0.449), 0.05, GROUP);
        for place in narrow.iter().flatten() {
            assert!((place.scale - 0.05 / GROUP.height()).abs() < 1e-5);
        }
    }

    #[test]
    fn a_corner_cut_off_a_board_holds_none() {
        // A hexagon of hexagons' outline: six long sides, and a short one cut at each corner.
        let long = hexagon(0.3, false);
        let cut: Vec<Vec2> = (0..6)
            .flat_map(|k| {
                let (a, b, c) = (long[(k + 5) % 6], long[k], long[(k + 1) % 6]);
                [
                    b + (a - b).normalize() * 0.01,
                    b + (c - b).normalize() * 0.01,
                ]
            })
            .collect();
        let cut = slab::hull(&cut);
        assert_eq!(cut.len(), 12);
        for seats in 1..=8 {
            let turns = check(seats, &cut, "a hexagon cut at its corners");
            // Each along one of the long sides, whose ways out are a sixth of a turn apart.
            for turn in turns {
                let sixths = turn / (PI / 3.0);
                assert!((sixths - sixths.round()).abs() < 1e-3, "{turn}");
            }
        }
    }

    #[test]
    fn a_base_is_sunk_into_the_board_and_its_piece_stands_where_the_base_says() {
        // A base whose foot is 1 mm below its origin, what is on it resting 3 mm up, sunk
        // 2 mm; its piece's foot at its origin. Drawn twice as large.
        let (base, piece) = stand(0.03, -0.001, 0.0, 0.003, 0.002, 2.0);
        // Its foot 4 mm under the board's top, its origin 2 mm over its foot.
        assert!((base - (0.03 - 0.004 + 0.002)).abs() < 1e-7);
        // The piece's foot 6 mm over the base's: 2 mm proud of the board.
        assert!((piece - (0.03 + 0.002)).abs() < 1e-7);
        // Not sunk at all, it stands on the board.
        let (base, _) = stand(0.03, -0.001, 0.0, 0.003, 0.0, 1.0);
        assert!((base - 0.031).abs() < 1e-7);
    }

    /// A game of two seats being played, the first on impulse.
    fn table() -> Table {
        use crate::net::api::{Board, Game, GameInfo, GameState, SeatDef};
        Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: (1..=2)
                    .map(|seat| SeatDef {
                        seat,
                        color: format!("c{seat}"),
                        label: String::new(),
                        colors: vec![],
                    })
                    .collect(),
                board: Board {
                    kind: "grid".into(),
                    positions: vec![],
                    boards: vec![],
                    regions: Default::default(),
                },
                actions: vec![],
                goals: vec![],
                pieces: vec![],
                counters: vec![],
                opening: None,
                reserves: Default::default(),
                cards: None,
                engine: String::new(),
                clients: Vec::new(),
                endings: Default::default(),
                start: None,
                preview: Default::default(),
                sample_view: None,
                display: None,
            },
            game: Game {
                game_def_id: "g".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: None,
                reservations: vec![],
                seats: vec![],
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(1),
                ..Default::default()
            },
            bots: vec![],
            factions: Default::default(),
        })
    }

    fn app(table: Table) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(EmblemsPlugin);
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        for seat in 1..=2 {
            app.world_mut().spawn(Emblem {
                seat,
                paint: Color::srgb(0.2, 0.6, 0.3),
                radius: 0.04,
                top: 0.03,
            });
        }
        app
    }

    /// The seats whose emblems are lit.
    fn lit(app: &mut App) -> Vec<u32> {
        let mut q = app.world_mut().query::<(&Emblem, &Beacon)>();
        let mut seats: Vec<u32> = q
            .iter(app.world())
            .map(|(emblem, beacon)| {
                assert_eq!(beacon.radius, emblem.radius);
                assert_eq!(beacon.paint, emblem.paint);
                emblem.seat
            })
            .collect();
        seats.sort();
        seats
    }

    #[test]
    fn the_emblem_of_the_seat_on_impulse_is_lit_and_no_other() {
        let mut app = app(table());
        app.update();
        assert_eq!(lit(&mut app), [1]);
        app.update();
        assert_eq!(lit(&mut app), [1], "once");
        // The other seat's impulse.
        let watch = &mut app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.impulse_seat = Some(2);
        app.update();
        assert_eq!(lit(&mut app), [2]);
        // Nobody's, once the game is over; and none with no game.
        let watch = &mut app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.status = "finished".into();
        app.update();
        assert!(lit(&mut app).is_empty());
        let watch = &mut app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.status = "active".into();
        app.update();
        assert_eq!(lit(&mut app), [2]);
        app.world_mut().resource_mut::<WatchStatus>().table = None;
        app.update();
        assert!(lit(&mut app).is_empty());
    }
}
