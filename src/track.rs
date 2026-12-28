//! A track cut into the board's margin, for a game whose look has `[track]`: a row of round
//! spaces sunk into the slab's top, one for each number of a list the view keeps (what each
//! step costs), the number engraved on the space's floor, and one more past the last with a
//! piece lying in it (the end). A marker stands in the space the view says: a shadow of a
//! seat's light in the look's paint (`highlight::Beacon`, dark), round the space and rising from
//! it, and where the look says `lit`, the number there has a line in that paint, bright, in
//! place of its own: what the next step costs. Nothing of it takes a click.
//!
//! Where the row lies (`row`) is plain arithmetic with no game in it: along a side of the
//! margin, in the longest stretch the seats' emblems and what lies beside them leave free
//! (each seat's group, `emblems::places`), the far side first where two are as long; or, where
//! the look says `corner`, round the corner with the most room, or the one at the player's right
//! hand (`round_corner`). With the look's `zigzag` the spaces are staggered in two lanes, one either
//! side of the margin's middle ([`lanes`]), as close to one another as ever, so that the row is much
//! shorter. The board cuts
//! the spaces and lays the numbers (`board.rs`), and `mark` here puts the marker where the view
//! says.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::appearance::{CornerAt, CornerLook};
use crate::highlight::Beacon;
use crate::net::WatchStatus;
use crate::tallies::Rim;

pub struct TrackPlugin;

impl Plugin for TrackPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>().add_systems(Update, mark);
    }
}

/// A track on the board: where the view says which space its marker stands in, and how the
/// marker is drawn (the paint of its shadow, the radius of a space and the height of the top
/// round it, in a space's own space).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Track {
    pub view: String,
    pub at: String,
    pub marker: Color,
    pub radius: f32,
    pub top: f32,
}

/// One of a track's spaces, by its place in the row from the first: a child of its [`Track`],
/// its middle on the table.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space(pub usize);

/// The number engraved in one of a track's spaces, by the space's place in the row: a child of
/// its [`Track`], with the lines round it ([`Rim`]) as its children where the look has them:
/// its own, and one [`Lit`], shown in its place while the marker stands there.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Number(pub usize);

/// The line round a track's number that is shown only while the marker stands in its space, in
/// the look's `lit` paint, brighter than the others ([`LIT`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lit;

/// How much brighter a lit number's line is than the paint it is in made light
/// (`coordinates::rim`): enough to glow a little where the camera blooms.
pub const LIT: f32 = 1.6;
const _: () = assert!(LIT > 1.0, "brighter than the others");

/// Where a track's spaces lie: each one's middle on the table, in order, and how wide each is.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub centres: Vec<Vec2>,
    pub size: f32,
}

/// The most a space's lip is rounded, against its width, and against the stone between two.
const LIP_OF_SPACE: f32 = 0.12;
const LIP_OF_GAP: f32 = 0.4;

/// How much a row's spaces' lips are rounded, `round` at most (the slab's own edge): no more
/// than a little of a space's width, nor so much that two spaces' rounded lips meet, which
/// would leave the slab's top between them nothing to stand on.
pub fn lip(row: &Row, round: f32) -> f32 {
    let between = row
        .centres
        .windows(2)
        .map(|p| p[0].distance(p[1]) - row.size)
        .fold(f32::INFINITY, f32::min);
    round
        .min(row.size * LIP_OF_SPACE)
        .min(between.max(0.0) * LIP_OF_GAP)
        .max(0.0)
}

/// The most of the margin's width a space may take.
const ACROSS_MARGIN: f32 = 0.8;
/// How far a zigzag's lanes keep, with their spaces' lips, from where the slab's edges begin to round.
const FROM_EDGE: f32 = 0.0005;

/// How far either side of the margin's middle a zigzag's two lanes are, for spaces `size` across and `gap`
/// apart in a margin `margin` wide whose edges are rounded `round`: as far as three spaces are all `gap` from
/// one another, which is as short as a row of them gets, or as the flat of the margin has room for. None with
/// no room: the spaces lie in one lane.
pub fn lanes(margin: f32, round: f32, size: f32, gap: f32) -> f32 {
    let lip = round.min(size * LIP_OF_SPACE).min(gap * LIP_OF_GAP);
    let room = margin - 2.0 * (round + lip + FROM_EDGE) - size;
    room.min((size + gap) * 0.75f32.sqrt()).max(0.0) / 2.0
}

/// How far apart two stretches' lengths may be and still count as as long as each other.
const AS_LONG: f32 = 0.002;
/// How near a length or a distance may come to another and still count as reaching it.
const NEAR: f32 = 1e-5;

/// Where a row of `count` spaces `size` across and `gap` apart lies in the margin round
/// `playing` (a convex outline about the table's middle, counter-clockwise, `margin` wide all
/// round): along the middle of the margin by one of the outline's sides, centred in the longest
/// stretch of it that what lies there (`taken`, each from one end to the other on the table,
/// of which those across the margin by a side keep it clear) leaves free; of stretches as
/// long, the one farthest from the player's side (-z). The first space is at the left as the
/// player's side (+z) sees it, or at the far end of a side running towards it. Smaller where
/// the stretch is shorter than the row, or the margin narrower than a space. None with no
/// space, or no room at all.
///
/// With `corner`, the row turns one of the outline's corners instead ([`round_corner`]: the
/// freest, or the one at the player's right hand), where one is free; along a side as above
/// where none is.
///
/// With `zigzag`, how much the margin's edges are rounded, the spaces lie in two lanes by turns ([`lanes`]),
/// each `gap` from every other at least.
pub fn row(
    playing: &[Vec2],
    margin: f32,
    taken: &[(Vec2, Vec2)],
    (count, size, gap): (usize, f32, f32),
    corner: CornerLook,
    zigzag: Option<f32>,
) -> Option<Row> {
    let positive = |x: f32| x.is_finite() && x > 0.0;
    if count == 0 || playing.len() < 3 || !positive(size) || !positive(margin) {
        return None;
    }
    let length = |size: f32, gap: f32| count as f32 * size + (count - 1) as f32 * gap;
    // The margin's width bounds a space, and so the row, the gaps shrinking with it.
    let narrow = (margin * ACROSS_MARGIN / size).min(1.0);
    let (size, gap) = (size * narrow, gap * narrow);
    let off = zigzag.map_or(0.0, |round| lanes(margin, round, size, gap));
    let at = match corner {
        CornerLook::Turns(false) => None,
        CornerLook::Turns(true) => Some(None),
        CornerLook::At(at) => Some(Some(at)),
    };
    if let Some(at) = at
        && let Some(row) = round_corner(playing, margin, taken, (count, size, gap, off), at)
    {
        return Some(row);
    }
    let mut best: Option<(f32, f32, Vec2, Vec2)> = None;
    for i in 0..playing.len() {
        let (a, b) = (playing[i], playing[(i + 1) % playing.len()]);
        let Some(side) = Side::of(a, b, margin, taken, gap) else {
            continue;
        };
        for (s, t) in side.free {
            let long = t - s;
            let middle = side.start + side.along * (s + t) / 2.0;
            let better = match best {
                None => true,
                Some((l, _, m, _)) => long > l + AS_LONG || (long > l - AS_LONG && middle.y < m.y),
            };
            if better && long > 0.0 {
                best = Some((long, s, middle, side.along));
            }
        }
    }
    let (long, _, middle, mut along) = best?;
    // The first space at the left as the player's side sees it, or the far end of a side that
    // runs towards them.
    if along.x < -1e-4 || (along.x.abs() <= 1e-4 && along.y < 0.0) {
        along = -along;
    }
    if off > 0.0 {
        let (centres, size) = Bend::straight(middle, along, long).lay(count, size, gap, off)?;
        return Some(Row { centres, size });
    }
    // The row as long as the stretch at most.
    let fit = (long / length(size, gap)).min(1.0);
    let (size, gap) = (size * fit, gap * fit);
    let first = middle - along * (length(size, gap) - size) / 2.0;
    Some(Row {
        centres: (0..count)
            .map(|k| first + along * k as f32 * (size + gap))
            .collect(),
        size,
    })
}

/// One side of the outline, as a row along it sees it: the middle of its margin from where
/// it starts (`start`, by the side's first corner), the way along it, how long it is, and the
/// stretches of it that what lies across its margin leaves free (from, to: along it from
/// `start`, in order).
struct Side {
    start: Vec2,
    along: Vec2,
    out: Vec2,
    long: f32,
    free: Vec<(f32, f32)>,
}

impl Side {
    /// The side from `a` to `b`, of an outline `margin` wide round it, with what is `taken`
    /// kept `gap` clear of. None for a side of no length.
    fn of(a: Vec2, b: Vec2, margin: f32, taken: &[(Vec2, Vec2)], gap: f32) -> Option<Self> {
        let long = (b - a).length();
        if long <= 0.0 {
            return None;
        }
        let along = (b - a) / long;
        let out = Vec2::new(along.y, -along.x);
        let start = a + out * margin / 2.0;
        // What lies across this side's margin, as stretches along it.
        let mut blocked: Vec<(f32, f32)> = taken
            .iter()
            .filter(|(p, q)| {
                [p, q]
                    .iter()
                    .all(|x| ((**x - start).dot(out)).abs() <= margin / 2.0)
            })
            .map(|(p, q)| {
                let (s, t) = ((*p - start).dot(along), (*q - start).dot(along));
                (s.min(t) - gap, s.max(t) + gap)
            })
            .collect();
        blocked.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = 0.0f32;
        let mut free: Vec<(f32, f32)> = Vec::new();
        for (s, t) in blocked {
            if s > from {
                free.push((from, s.min(long)));
            }
            from = from.max(t);
        }
        if from < long {
            free.push((from, long));
        }
        Some(Self {
            start,
            along,
            out,
            long,
            free,
        })
    }
}

/// The middle of the margin round one corner of the outline, as a line a row may lie along:
/// the free end of the side coming to the corner (`before` long, up to `came`), an arc about
/// the corner as the slab's own edge is rounded there (`radius`, half the margin, from the
/// angle `from` turning `turn`), and the free start of the side leaving it (`after` long, from
/// `goes`). A distance along it is from where it begins; before that and past its end it goes
/// on straight, so a row may be stepped along it anywhere.
struct Bend {
    corner: Vec2,
    came: Vec2,
    came_along: Vec2,
    before: f32,
    radius: f32,
    from: f32,
    turn: f32,
    goes: Vec2,
    goes_along: Vec2,
    after: f32,
}

impl Bend {
    /// The corner of the outline at `corner`, between the sides `came` (ending there) and
    /// `goes` (starting there), where both are free up to it: None where what lies in the
    /// margin keeps either from the corner, or the outline does not turn outward there.
    fn at(corner: Vec2, came: &Side, goes: &Side, margin: f32) -> Option<Self> {
        let &(s, t) = came.free.last()?;
        let &(u, v) = goes.free.first()?;
        if t < came.long - NEAR || u > NEAR {
            return None;
        }
        let from = came.out.to_angle();
        let turn = (goes.out.to_angle() - from).rem_euclid(TAU);
        if turn >= PI - 1e-3 {
            return None;
        }
        Some(Self {
            corner,
            came: came.start + came.along * came.long,
            came_along: came.along,
            before: t - s,
            radius: margin / 2.0,
            from,
            turn,
            goes: goes.start,
            goes_along: goes.along,
            after: v - u,
        })
    }

    /// No corner, but a stretch of one side, `long` about `middle`.
    fn straight(middle: Vec2, along: Vec2, long: f32) -> Self {
        Self {
            corner: middle,
            came: middle,
            came_along: along,
            before: long / 2.0,
            radius: 0.0,
            from: Vec2::new(along.y, -along.x).to_angle(),
            turn: 0.0,
            goes: middle,
            goes_along: along,
            after: long / 2.0,
        }
    }

    fn arc(&self) -> f32 {
        self.radius * self.turn
    }

    fn length(&self) -> f32 {
        self.before + self.arc() + self.after
    }

    /// The point `s` along it.
    fn point(&self, s: f32) -> Vec2 {
        let (before, arc) = (self.before, self.arc());
        if s < before {
            self.came - self.came_along * (before - s)
        } else if s < before + arc {
            self.corner + Vec2::from_angle(self.from + (s - before) / self.radius) * self.radius
        } else {
            self.goes + self.goes_along * (s - before - arc)
        }
    }

    /// The way out of the board from the point `s` along it.
    fn out(&self, s: f32) -> Vec2 {
        let turned = match s - self.before {
            on if on <= 0.0 => 0.0,
            on if on < self.arc() => on / self.radius,
            _ => self.turn,
        };
        Vec2::from_angle(self.from + turned)
    }

    /// `count` places along it from `first` on, `off` either side of it by turns, the first one on the outside
    /// where `outer`: each as near the last as it can be with all of them `d` apart. How far along each is, and
    /// where.
    fn staggered(
        &self,
        first: f32,
        count: usize,
        d: f32,
        off: f32,
        outer: bool,
    ) -> Vec<(f32, Vec2)> {
        let at = |s: f32, k: usize| {
            let side = if k.is_multiple_of(2) == outer {
                off
            } else {
                -off
            };
            self.point(s) + self.out(s) * side
        };
        let mut laid = vec![(first, at(first, 0))];
        for k in 1..count {
            let clear = |s: f32| {
                let here = at(s, k);
                let near = laid.iter().rev().take(6);
                near.clone().all(|(_, p)| p.distance(here) >= d)
            };
            let fine = d / 64.0;
            let from = laid[k - 1].0;
            // It is clear of them all no more than twice as far on, wherever it bends.
            let steps = (1..=256).map(|n| from + n as f32 * fine);
            let mut hi = steps.clone().find(|s| clear(*s)).unwrap_or(from + 4.0 * d);
            let mut lo = hi - fine;
            for _ in 0..16 {
                let mid = (lo + hi) / 2.0;
                if clear(mid) { hi = mid } else { lo = mid }
            }
            laid.push((hi, at(hi, k)));
        }
        laid
    }

    /// Where a zigzag of `count` spaces lies along it, as [`Bend::lay`] has a row: the shorter of the one that
    /// begins outside and the one that begins inside. None where neither is within it.
    fn zigzag(&self, count: usize, size: f32, gap: f32, off: f32) -> Option<Vec<Vec2>> {
        let middle = self.before + self.arc() / 2.0;
        let (least, most) = (size / 2.0, self.length() - size / 2.0);
        let laid = |outer: bool| {
            let from = |first: f32| self.staggered(first, count, size + gap, off, outer);
            let last = |row: &[(f32, Vec2)]| row.last().map_or(0.0, |l| l.0);
            // How long it is depends on where it bends: it settles in a few turns.
            let mut row = from(middle);
            for _ in 0..12 {
                let long = last(&row) - row[0].0;
                let first = (middle - long / 2.0).min(most - long).max(least);
                if (first - row[0].0).abs() < NEAR / 4.0 {
                    break;
                }
                row = from(first);
            }
            let long = last(&row) - row[0].0;
            let holds = row[0].0 >= least - NEAR && last(&row) <= most + NEAR;
            holds.then_some((long, row))
        };
        let shorter = |a: (f32, Vec<_>), b: (f32, Vec<_>)| if b.0 < a.0 - NEAR { b } else { a };
        let (_, row) = match (laid(true), laid(false)) {
            (Some(a), Some(b)) => shorter(a, b),
            (a, b) => a.or(b)?,
        };
        Some(row.into_iter().map(|(_, at)| at).collect())
    }

    /// Where along it the point `d` from the point at `s` is, going on (`way` 1) or back (-1):
    /// on a line that turns less than half round, the farther along, the farther from it.
    fn step(&self, s: f32, d: f32, way: f32) -> f32 {
        let at = self.point(s);
        let away = |t: f32| self.point(s + way * t).distance(at);
        // A chord is no longer than its arc: at least `d` along, and doubled until as far.
        let (mut lo, mut hi) = (d, 2.0 * d);
        for _ in 0..8 {
            if away(hi) >= d {
                break;
            }
            (lo, hi) = (hi, hi * 2.0);
        }
        if away(lo) >= d {
            return s + way * lo;
        }
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if away(mid) < d {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        s + way * (lo + hi) / 2.0
    }

    /// `count` places along it, each `d` from the last as the crow flies, centred on the
    /// corner's middle: the middle one there, or the middle two either side of it.
    fn centred(&self, count: usize, d: f32) -> Vec<f32> {
        let middle = self.before + self.arc() / 2.0;
        let (mut lower, mut upper) = if count % 2 == 1 {
            (middle, middle)
        } else {
            let apart = |t: f32| self.point(middle + t).distance(self.point(middle - t));
            let (mut lo, mut hi) = (d / 2.0, d);
            for _ in 0..8 {
                if apart(hi) >= d {
                    break;
                }
                (lo, hi) = (hi, hi * 2.0);
            }
            for _ in 0..40 {
                let mid = (lo + hi) / 2.0;
                if apart(mid) < d {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let t = (lo + hi) / 2.0;
            (middle - t, middle + t)
        };
        let mut out = std::collections::VecDeque::from(if count % 2 == 1 {
            vec![middle]
        } else {
            vec![lower, upper]
        });
        while out.len() < count {
            lower = self.step(lower, d, -1.0);
            out.push_front(lower);
            if out.len() < count {
                upper = self.step(upper, d, 1.0);
                out.push_back(upper);
            }
        }
        out.into()
    }

    /// `count` places along it, each `d` from the last as the crow flies, from `first` on.
    fn from(&self, first: f32, count: usize, d: f32) -> Vec<f32> {
        let mut out = vec![first];
        while out.len() < count {
            let next = self.step(*out.last().unwrap(), d, 1.0);
            out.push(next);
        }
        out
    }

    /// `count` places along it, each `d` from the next as the crow flies, up to `last`.
    fn back(&self, last: f32, count: usize, d: f32) -> Vec<f32> {
        let mut out = vec![last];
        while out.len() < count {
            let next = self.step(*out.last().unwrap(), d, -1.0);
            out.push(next);
        }
        out.reverse();
        out
    }

    /// Whether spaces `size` across at these places lie within it.
    fn holds(&self, places: &[f32], size: f32) -> bool {
        places.first().is_some_and(|s| *s - size / 2.0 >= -NEAR)
            && places
                .last()
                .is_some_and(|s| *s + size / 2.0 <= self.length() + NEAR)
    }

    /// Where a row of `count` spaces `size` across and `gap` apart lies along it: centred on
    /// the corner where it fits so, else pushed along to the end it overran; smaller where it
    /// is longer than the whole. Where their middles are, and how wide they are. In two lanes, `off` either
    /// side of it, where that is anything.
    fn lay(&self, count: usize, size: f32, gap: f32, off: f32) -> Option<(Vec<Vec2>, f32)> {
        if off > 0.0 {
            let by = |k: f32| self.zigzag(count, size * k, gap * k, off * k);
            if let Some(row) = by(1.0) {
                return Some((row, size));
            }
            let (mut lo, mut hi, mut fits) = (0.0f32, 1.0f32, None);
            for _ in 0..12 {
                let mid = (lo + hi) / 2.0;
                match by(mid) {
                    Some(row) => (lo, fits) = (mid, Some((row, size * mid))),
                    None => hi = mid,
                }
            }
            return fits;
        }
        let (places, size) = self.lay_in_line(count, size, gap)?;
        Some((places.iter().map(|s| self.point(*s)).collect(), size))
    }

    fn lay_in_line(&self, count: usize, size: f32, gap: f32) -> Option<(Vec<f32>, f32)> {
        let d = size + gap;
        let centred = self.centred(count, d);
        if self.holds(&centred, size) {
            return Some((centred, size));
        }
        // Pushed along to the end it overran, if that leaves room at the other.
        let pushed = if centred[0] - size / 2.0 < 0.0 {
            self.from(size / 2.0, count, d)
        } else {
            self.back(self.length() - size / 2.0, count, d)
        };
        if self.holds(&pushed, size) {
            return Some((pushed, size));
        }
        // Too long for it: all of it, each space smaller.
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..30 {
            let mid = (lo + hi) / 2.0;
            let s = size * mid;
            if self.holds(&self.from(s / 2.0, count, (size + gap) * mid), s) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo > 0.0).then(|| {
            let s = size * lo;
            (self.from(s / 2.0, count, (size + gap) * lo), s)
        })
    }
}

/// Where a row of `count` spaces `size` across and `gap` apart lies round one of the corners
/// of `playing` (as [`row`] has it): along the middle of the margin, some along the side
/// coming to the corner, on round it in an arc about the corner (as the slab's edge is rounded
/// there), and the rest along the next side, each the same distance from the last as the crow
/// flies. Of the corners both of whose sides are free of what lies in the margin up to it, the
/// one with the most free room either side; of those with as much, the one farthest from the
/// player's side (-z), then the one at the left. With `at`, the one of them nearest that hand of
/// the player's instead, however little room it has. Centred on the corner where both sides have
/// room for half the row, else along the one that has more; smaller where all of it is too
/// short. Each space keeps `gap` clear of what is `taken`. The first space is at the left as
/// the player's side sees it, or the far end where they are as far left. None where no corner
/// is free.
fn round_corner(
    playing: &[Vec2],
    margin: f32,
    taken: &[(Vec2, Vec2)],
    (count, size, gap, off): (usize, f32, f32, f32),
    at: Option<CornerAt>,
) -> Option<Row> {
    let n = playing.len();
    let sides: Vec<Option<Side>> = (0..n)
        .map(|i| Side::of(playing[i], playing[(i + 1) % n], margin, taken, gap))
        .collect();
    let mut best: Option<(f32, Vec2, Row)> = None;
    for i in 0..n {
        let (Some(came), Some(goes)) = (&sides[(i + n - 1) % n], &sides[i]) else {
            continue;
        };
        let Some(bend) = Bend::at(playing[i], came, goes, margin) else {
            continue;
        };
        let Some((mut centres, laid)) = bend.lay(count, size, gap, off) else {
            continue;
        };
        // Clear of what lies in the margin by the corner, which neither side may have seen.
        let apart = laid / 2.0 + gap * laid / size;
        let clear = centres.iter().all(|c| {
            taken
                .iter()
                .all(|(p, q)| distance_to(*c, *p, *q) >= apart - NEAR)
        });
        if !clear {
            continue;
        }
        let (first, last) = (centres[0], centres[centres.len() - 1]);
        let to = last - first;
        if to.x < -1e-4 || (to.x.abs() <= 1e-4 && to.y < 0.0) {
            centres.reverse();
        }
        let long = bend.length();
        let middle = bend.point(bend.before + bend.arc() / 2.0);
        let better = match (&best, at) {
            (None, _) => true,
            // The player sits at +z, their right hand towards +x.
            (Some((_, m, _)), Some(CornerAt::Right)) => middle.x + middle.y > m.x + m.y,
            (Some((l, m, _)), None) => {
                long > l + AS_LONG
                    || (long > l - AS_LONG
                        && (middle.y < m.y - 1e-4 || (middle.y <= m.y + 1e-4 && middle.x < m.x)))
            }
        };
        if better {
            best = Some((
                long,
                middle,
                Row {
                    centres,
                    size: laid,
                },
            ));
        }
    }
    best.map(|(_, _, row)| row)
}

/// How far `c` is from the line from `p` to `q`.
fn distance_to(c: Vec2, p: Vec2, q: Vec2) -> f32 {
    let along = q - p;
    let t = if along.length_squared() > 0.0 {
        ((c - p).dot(along) / along.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    c.distance(p + along * t)
}

/// Puts the marker in the space the view says, of each track: a dark beacon in its paint on
/// that space, and on no other. None where the view says none, or a space past the row.
fn mark(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    tracks: Query<(&Track, &Children)>,
    spaces: Query<(Entity, &Space, Has<Beacon>)>,
    numbers: Query<(&Number, &Children)>,
    mut rims: Query<(Has<Lit>, &mut Visibility), With<Rim>>,
) {
    let Some(table) = watch.table.as_ref() else {
        return;
    };
    for (track, children) in &tracks {
        let at = table
            .state
            .state
            .view_number(&track.view, &track.at)
            .and_then(|n| usize::try_from(n).ok());
        for (entity, space, has) in children.iter().filter_map(|c| spaces.get(c).ok()) {
            match (at == Some(space.0), has) {
                (true, false) => {
                    commands.entity(entity).insert(Beacon {
                        paint: track.marker,
                        radius: track.radius,
                        top: track.top,
                        dark: true,
                    });
                }
                (false, true) => {
                    commands.entity(entity).remove::<Beacon>();
                }
                _ => {}
            }
        }
        // Each number's lit line shown in place of its own while the marker stands there.
        for (number, lines) in children.iter().filter_map(|c| numbers.get(c).ok()) {
            let here = at == Some(number.0);
            let lit_here = here && lines.iter().any(|l| rims.get(l).is_ok_and(|(lit, _)| lit));
            for line in lines.iter() {
                if let Ok((lit, mut shown)) = rims.get_mut(line) {
                    let show = if lit { here } else { !lit_here };
                    shown.set_if_neq(if show {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slab;

    /// A map 0.9 m wide and half as deep, as an outline about the table's middle.
    fn wide() -> Vec<Vec2> {
        slab::hull(
            &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, z)| Vec2::new(x * 0.45, z * 0.225)),
        )
    }

    /// What lies round a seat's emblem in the middle of each side's margin, 0.12 wide: from
    /// 0.1 to its seat's left to 0.06 to its right.
    fn seats() -> Vec<(Vec2, Vec2)> {
        // Each seat's middle, and its right as it sits.
        [
            (Vec2::new(0.0, 0.285), Vec2::X),
            (Vec2::new(0.51, 0.0), Vec2::NEG_Y),
            (Vec2::new(0.0, -0.285), Vec2::NEG_X),
            (Vec2::new(-0.51, 0.0), Vec2::Y),
        ]
        .map(|(at, right)| (at - right * 0.1, at + right * 0.06))
        .to_vec()
    }

    #[test]
    fn a_row_lies_in_the_longest_free_stretch_of_the_far_side_in_the_margins_middle() {
        let row = row(&wide(), 0.12, &seats(), (9, 0.03, 0.006), NONE, None).unwrap();
        assert_eq!(row.centres.len(), 9);
        assert_eq!(row.size, 0.03);
        // Along the far side, half way across its margin.
        assert!(
            row.centres.iter().all(|c| (c.y + 0.285).abs() < 1e-5),
            "{row:?}"
        );
        // Its seat's left there is towards +x: the longer stretch is towards -x, from the
        // side's end to 0.06 short of the seat's middle, less a gap.
        let (lo, hi) = (-0.45, -0.06 - 0.006);
        let middle = row.centres.iter().map(|c| c.x).sum::<f32>() / 9.0;
        assert!((middle - (lo + hi) / 2.0).abs() < 1e-5, "{middle}");
        // Left to right as the player's side sees it, each a space and a gap from the last.
        for pair in row.centres.windows(2) {
            assert!((pair[0].distance(pair[1]) - 0.036).abs() < 1e-5);
            assert!(pair[0].x < pair[1].x);
        }
    }

    #[test]
    fn a_row_shrinks_to_its_stretch_and_to_the_margin_and_needs_a_space() {
        // Eleven spaces do not fit in 0.384: all of it, each space smaller.
        let long = row(&wide(), 0.12, &seats(), (11, 0.03, 0.006), NONE, None).unwrap();
        let length = 11.0 * long.size + 10.0 * long.size * 0.2;
        assert!((length - 0.384).abs() < 1e-4, "{length}");
        assert!(long.size < 0.03);
        // A narrow margin: no wider than most of it.
        let narrow = row(&wide(), 0.03, &[], (3, 0.03, 0.006), NONE, None).unwrap();
        assert!((narrow.size - 0.024).abs() < 1e-6);
        // Nothing round the board: the far side's whole length, centred.
        let free = row(&wide(), 0.12, &[], (3, 0.03, 0.006), NONE, None).unwrap();
        assert!(free.centres[1].distance(Vec2::new(0.0, -0.285)) < 1e-5);
        assert_eq!(row(&wide(), 0.12, &[], (0, 0.03, 0.006), NONE, None), None);
        assert_eq!(row(&[], 0.12, &[], (3, 0.03, 0.006), NONE, None), None);
    }

    /// How far `c` lies outside the [`wide`] map: as far as the middle of its margin all round
    /// where it lies in the margin's middle, round the corners too.
    fn off_the_map(c: Vec2) -> f32 {
        Vec2::new((c.x.abs() - 0.45).max(0.0), (c.y.abs() - 0.225).max(0.0)).length()
    }

    /// Checks a row round a corner: each space a step from the last as the crow flies and no
    /// nearer any other, all in the middle of the margin, clear of what is taken by a gap, and
    /// going one way round the board's middle.
    fn goes_round(row: &Row, margin: f32, taken: &[(Vec2, Vec2)], gap: f32) {
        let step = row.size + gap;
        for (k, c) in row.centres.iter().enumerate() {
            assert!((off_the_map(*c) - margin / 2.0).abs() < 1e-4, "{k}: {c}");
            assert!(row.size / 2.0 <= margin / 2.0);
            for (j, other) in row.centres.iter().enumerate().skip(k + 1) {
                let apart = c.distance(*other);
                if j == k + 1 {
                    assert!((apart - step).abs() < 1e-4, "{k} to {j}: {apart}");
                } else {
                    assert!(apart > step, "{k} to {j}: {apart}");
                }
            }
            for (p, q) in taken {
                assert!(
                    distance_to(*c, *p, *q) >= row.size / 2.0 + gap - 1e-4,
                    "{k}"
                );
            }
        }
        let turns: Vec<f32> = row.centres.iter().map(|c| c.y.atan2(c.x)).collect();
        let way = (turns[1] - turns[0]).signum();
        assert!(
            turns.windows(2).all(|t| (t[1] - t[0]) * way > 0.0),
            "{turns:?}"
        );
    }

    const NONE: CornerLook = CornerLook::Turns(false);
    const FREEST: CornerLook = CornerLook::Turns(true);

    #[test]
    fn a_row_may_keep_to_the_corner_at_the_players_right_hand() {
        let right = CornerLook::At(CornerAt::Right);
        let laid = row(&wide(), 0.12, &seats(), (9, 0.03, 0.006), right, None).unwrap();
        assert_eq!((laid.centres.len(), laid.size), (9, 0.03));
        goes_round(&laid, 0.12, &seats(), 0.006);
        let (side, near, round) = by_corner(&laid, 1.0, 1.0);
        assert_eq!(side + near + round, 9, "{laid:?}");
        // With less room than any other corner it is still that one, its spaces smaller.
        let mut tight = seats();
        tight.push((Vec2::new(0.51, 0.1), Vec2::new(0.51, 0.13)));
        let freest = row(&wide(), 0.12, &tight, (9, 0.03, 0.006), FREEST, None).unwrap();
        assert_eq!(by_corner(&freest, 1.0, 1.0), (0, 0, 0));
        let laid = row(&wide(), 0.12, &tight, (9, 0.03, 0.006), right, None).unwrap();
        let (side, near, round) = by_corner(&laid, 1.0, 1.0);
        assert_eq!(side + near + round, 9, "{laid:?}");
        // Something in that corner itself: the row turns another.
        let at = Vec2::new(0.51, 0.285);
        tight.push((at, at - Vec2::new(0.03, 0.0)));
        let laid = row(&wide(), 0.12, &tight, (9, 0.03, 0.006), right, None).unwrap();
        assert_eq!(by_corner(&laid, 1.0, 1.0).2, 0, "{laid:?}");
    }

    /// Spaces of `row` by the corner of the map at (`x`, `z`): on the side of x, on the side
    /// of z, and round the corner between them.
    fn by_corner(row: &Row, x: f32, z: f32) -> (usize, usize, usize) {
        let side = |c: &Vec2| (c.x * x.signum() > 0.45, c.y * z.signum() > 0.225);
        let near = |c: &&Vec2| c.x * x.signum() > 0.0 && c.y * z.signum() > 0.0;
        let all: Vec<(bool, bool)> = row.centres.iter().filter(near).map(side).collect();
        (
            all.iter().filter(|s| **s == (true, false)).count(),
            all.iter().filter(|s| **s == (false, true)).count(),
            all.iter().filter(|s| **s == (true, true)).count(),
        )
    }

    #[test]
    fn a_row_may_turn_the_far_left_corner_where_all_have_as_much_room() {
        let row = row(&wide(), 0.12, &seats(), (9, 0.03, 0.006), FREEST, None).unwrap();
        assert_eq!((row.centres.len(), row.size), (9, 0.03));
        goes_round(&row, 0.12, &seats(), 0.006);
        // Every corner has as much room by those seats: the far ones first, then the left.
        // Some up the left side, one or more round the corner, the rest along the far side.
        let (left, far, round) = by_corner(&row, -1.0, -1.0);
        assert_eq!(left + far + round, 9, "{row:?}");
        assert!(left >= 2 && far >= 2 && round >= 1, "{left} {far} {round}");
        // The first at the left, on the left side; the last along the far side.
        assert!(row.centres[0].x < -0.45 && row.centres[8].y < -0.225);
        assert!(row.centres.windows(2).all(|p| p[0].x <= p[1].x + 1e-6));
    }

    #[test]
    fn a_row_turns_the_corner_with_most_room_and_keeps_clear_of_what_lies_by_it() {
        // Something across the margin by each corner but the near right one.
        let taken: Vec<(Vec2, Vec2)> = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)]
            .map(|(x, z)| {
                let at = Vec2::new(x * 0.51, z * 0.285);
                (at, at - Vec2::new(x * 0.03, 0.0))
            })
            .to_vec();
        let row = row(&wide(), 0.12, &taken, (9, 0.03, 0.006), FREEST, None).unwrap();
        goes_round(&row, 0.12, &taken, 0.006);
        let (right, near, round) = by_corner(&row, 1.0, 1.0);
        assert_eq!(right + near + round, 9, "{row:?}");
        assert!(right >= 1 && near >= 1 && round >= 1);
        // Centred on it: as many either side of the corner's middle.
        assert_eq!(right, near);
        // The first at the left: along the near side, then round and away up the right.
        assert!(row.centres[0].y > 0.225 && row.centres[8].x > 0.45);
        // With every corner taken, along a side as without.
        let mut all = taken.clone();
        let at = Vec2::new(0.51, 0.285);
        all.push((at, at - Vec2::new(0.03, 0.0)));
        let along = super::row(&wide(), 0.12, &all, (9, 0.03, 0.006), FREEST, None).unwrap();
        let without = super::row(&wide(), 0.12, &all, (9, 0.03, 0.006), NONE, None).unwrap();
        assert_eq!(along, without);
    }

    #[test]
    fn a_row_round_a_corner_is_pushed_along_where_one_side_is_short_and_shrinks_to_fit() {
        // The left side free for only 0.05 by the far left corner: centred, the row would
        // overrun it, so it starts where that stretch does and runs on along the far side.
        let mut taken = seats();
        taken[3] = (Vec2::new(-0.51, -0.169), Vec2::new(-0.51, 0.2));
        // And the right side nearly all taken, so that corner is still the freest.
        taken[1] = (Vec2::new(0.51, -0.2), Vec2::new(0.51, 0.2));
        let row = row(&wide(), 0.12, &taken, (9, 0.03, 0.006), FREEST, None).unwrap();
        goes_round(&row, 0.12, &taken, 0.006);
        assert_eq!(row.size, 0.03);
        let first = row.centres[0];
        assert!(first.x < -0.45, "{first}");
        // Its edge where the free stretch begins: a gap past what lies there.
        assert!((first.y - (-0.169 - 0.006 - 0.015)).abs() < 1e-4, "{first}");
        let (left, far, round) = by_corner(&row, -1.0, -1.0);
        assert!(left == 1 && round >= 1 && far >= 4, "{left} {far} {round}");
        // Thirty spaces do not fit round any corner: all of the freest, each smaller, still a
        // step apart.
        let long = super::row(&wide(), 0.12, &seats(), (30, 0.03, 0.006), FREEST, None).unwrap();
        assert_eq!(long.centres.len(), 30);
        assert!(long.size < 0.03);
        goes_round(&long, 0.12, &seats(), 0.006 * long.size / 0.03);
    }

    /// How long a row is: as far as its two ends are from one another, or, of one round a corner, by the way
    /// round its middles.
    fn reach(row: &Row) -> f32 {
        let far = |axis: fn(&Vec2) -> f32| {
            let all = || row.centres.iter().map(axis);
            all().fold(f32::MIN, f32::max) - all().fold(f32::MAX, f32::min)
        };
        far(|c| c.x) + far(|c| c.y)
    }

    /// No two spaces of a row nearer than a gap, and each of them near enough the one before.
    fn packed(row: &Row, gap: f32) {
        let step = row.size + gap;
        for (k, c) in row.centres.iter().enumerate() {
            for (j, other) in row.centres.iter().enumerate().skip(k + 1) {
                let apart = c.distance(*other);
                assert!(apart >= step - 1e-4, "{k} to {j}: {apart}");
            }
        }
        let steps = row.centres.windows(2).map(|p| p[0].distance(p[1]));
        assert!(steps.fold(0.0, f32::max) < step * 1.5, "{row:?}");
    }

    #[test]
    fn a_zigzag_along_a_side_lies_in_two_lanes_and_is_shorter() {
        let (margin, round) = (0.12, 0.009);
        let straight = row(&wide(), margin, &seats(), (9, 0.03, 0.006), NONE, None).unwrap();
        let zigzag = row(
            &wide(),
            margin,
            &seats(),
            (9, 0.03, 0.006),
            NONE,
            Some(round),
        )
        .unwrap();
        assert_eq!((zigzag.centres.len(), zigzag.size), (9, 0.03));
        packed(&zigzag, 0.006);
        // Room for as short a row as there is: half a step on for each, by turns either side of the middle.
        let off = lanes(margin, round, 0.03, 0.006);
        assert!((off - 0.036 * 0.75f32.sqrt() / 2.0).abs() < 1e-6, "{off}");
        for (k, c) in zigzag.centres.iter().enumerate() {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let first = (zigzag.centres[0].y + 0.285).signum();
            assert!((c.y + 0.285 - side * first * off).abs() < 1e-5, "{k}: {c}");
        }
        let (long, short) = (reach(&straight), 8.0 * 0.018 + 2.0 * off);
        assert!((reach(&zigzag) - short).abs() < 1e-3, "{}", reach(&zigzag));
        assert!(reach(&zigzag) < long * 0.65);
        // From left to right all the same, in the middle of the same stretch.
        assert!(zigzag.centres.windows(2).all(|p| p[0].x < p[1].x));
        let middle = |r: &Row| (r.centres[0].x + r.centres[8].x) / 2.0;
        assert!((middle(&zigzag) - middle(&straight)).abs() < 1e-3);
    }

    #[test]
    fn a_zigzag_keeps_to_the_flat_of_the_margin() {
        // A margin with little room beside a space: the lanes are nearer, the row longer, and each space with
        // its lip is still clear of both rounded edges.
        for (margin, round) in [(0.07, 0.009), (0.06, 0.009), (0.05, 0.004)] {
            let (size, gap) = (0.02475, 0.0045);
            let off = lanes(margin, round, size, gap);
            assert!(off > 0.0);
            let row = row(
                &wide(),
                margin,
                &seats(),
                (9, size, gap),
                FREEST,
                Some(round),
            )
            .unwrap();
            packed(&row, gap);
            let lip = lip(&row, round);
            for c in &row.centres {
                let out = off_the_map(*c);
                assert!(out - size / 2.0 - lip >= round - 1e-4, "{margin}: {c}");
                assert!(
                    out + size / 2.0 + lip <= margin - round + 1e-4,
                    "{margin}: {c}"
                );
            }
        }
        // None at all: one lane, as without.
        assert_eq!(lanes(0.035, 0.009, 0.02475, 0.0045), 0.0);
        let at = |zigzag| row(&wide(), 0.035, &[], (9, 0.02475, 0.0045), FREEST, zigzag);
        assert_eq!(at(Some(0.009)), at(None));
    }

    #[test]
    fn a_zigzag_round_a_corner_is_centred_on_it_and_clear_of_what_is_taken() {
        let (margin, round) = (0.12, 0.009);
        let straight = row(&wide(), margin, &seats(), (9, 0.03, 0.006), FREEST, None).unwrap();
        let zigzag = row(
            &wide(),
            margin,
            &seats(),
            (9, 0.03, 0.006),
            FREEST,
            Some(round),
        )
        .unwrap();
        assert_eq!((zigzag.centres.len(), zigzag.size), (9, 0.03));
        packed(&zigzag, 0.006);
        assert!(reach(&zigzag) < reach(&straight) * 0.8, "{zigzag:?}");
        // By the same corner, the first at the left.
        let (left, far, turning) = by_corner(&zigzag, -1.0, -1.0);
        assert_eq!(left + far + turning, 9, "{zigzag:?}");
        assert!(
            left >= 1 && far >= 1 && turning >= 1,
            "{left} {far} {turning}"
        );
        assert!(zigzag.centres[0].x < zigzag.centres[8].x);
        for c in &zigzag.centres {
            for (p, q) in seats() {
                assert!(distance_to(*c, p, q) >= 0.015 + 0.006 - 1e-4);
            }
        }
        // One side of the corner short: pushed along the other.
        let mut taken = seats();
        taken[3] = (Vec2::new(-0.51, -0.169), Vec2::new(-0.51, 0.2));
        taken[1] = (Vec2::new(0.51, -0.2), Vec2::new(0.51, 0.2));
        let pushed = row(
            &wide(),
            margin,
            &taken,
            (9, 0.03, 0.006),
            FREEST,
            Some(round),
        )
        .unwrap();
        packed(&pushed, 0.006);
        assert_eq!(pushed.size, 0.03);
        // And one of far too many spaces: all of it, each smaller.
        let long = row(
            &wide(),
            margin,
            &seats(),
            (60, 0.03, 0.006),
            FREEST,
            Some(round),
        )
        .unwrap();
        assert_eq!(long.centres.len(), 60);
        assert!(long.size < 0.03);
        packed(&long, 0.006 * long.size / 0.03);
    }

    /// How much of the slab's top round `holes` its triangles cover, against what they should.
    fn top_covered(outline: &[Vec2], holes: &[Vec<Vec2>]) -> f32 {
        let area = |p: &[Vec2]| {
            (0..p.len())
                .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
                .sum::<f32>()
                .abs()
                / 2.0
        };
        let (points, triangles) = slab::triangulate(outline, holes);
        let covered: f32 = triangles.iter().map(|t| area(&t.map(|i| points[i]))).sum();
        covered / (area(outline) - holes.iter().map(|h| area(h)).sum::<f32>())
    }

    #[test]
    fn a_rows_lips_never_meet_so_the_top_round_a_corner_is_whole() {
        // A slab 70 mm wide round a map, its edge and the map's hollow rounded 9 mm.
        let (margin, round) = (0.07, 0.009);
        let map = wide();
        let outline: Vec<Vec2> = slab::grown(&map, margin, 6)
            .into_iter()
            .map(|(p, n)| p - n * round)
            .collect();
        let (_, hollow) = slab::rounded_hollow(&map, 0.0, round, (0.03, 0.005), 5);
        for (size, gap, corner, zigzag) in [
            (0.02475, 0.0045, FREEST, None),
            (0.033, 0.006, NONE, None),
            (0.02475, 0.0045, FREEST, Some(round)),
            (0.02475, 0.0045, NONE, Some(round)),
        ] {
            let row = row(&map, margin, &seats(), (9, size, gap), corner, zigzag).unwrap();
            let lip = lip(&row, round);
            assert!(lip > 0.0 && lip <= 0.4 * gap + 1e-6, "{lip}");
            let mut holes: Vec<Vec<Vec2>> = row
                .centres
                .iter()
                .map(|c| {
                    let space = slab::circle(*c, row.size / 2.0, 32);
                    slab::rounded_hollow(&space, 0.0, lip, (0.03, 0.025), 3).1
                })
                .collect();
            holes.push(hollow.clone());
            let covered = top_covered(&outline, &holes);
            assert!((covered - 1.0).abs() < 1e-3, "{corner:?}: {covered}");
        }
    }

    /// A table whose position's view is `view`.
    fn table(view: serde_json::Value) -> crate::table::Table {
        let mut opened = crate::net::tests::opened();
        opened.state.state =
            serde_json::from_value(serde_json::json!({"cells": {}, "ext": {"view": view}}))
                .unwrap();
        crate::table::Table::new(opened)
    }

    #[test]
    fn the_marker_stands_in_the_space_the_view_says_and_moves_with_it() {
        let mut app = App::new();
        app.add_plugins(TrackPlugin);
        let track = app
            .world_mut()
            .spawn(Track {
                view: "steps".into(),
                at: "marker".into(),
                marker: Color::BLACK,
                radius: 0.015,
                top: 0.03,
            })
            .id();
        let spaces: Vec<Entity> = (0..4)
            .map(|k| app.world_mut().spawn((Space(k), ChildOf(track))).id())
            .collect();
        let at = |app: &mut App, n: i64| {
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table(
                serde_json::json!({"steps": {"track": [5, 6, 7], "marker": n}}),
            ));
            app.update();
            spaces
                .iter()
                .map(|s| app.world().get::<Beacon>(*s).copied())
                .collect::<Vec<_>>()
        };
        let shown = at(&mut app, 1);
        assert!(shown[0].is_none() && shown[2].is_none() && shown[3].is_none());
        let beacon = shown[1].unwrap();
        assert!(beacon.dark && beacon.paint == Color::BLACK && beacon.radius == 0.015);
        // On to the space past the numbers.
        let shown = at(&mut app, 3);
        assert!(shown[..3].iter().all(Option::is_none) && shown[3].is_some());
        // Past the row: none.
        assert!(at(&mut app, 7).iter().all(Option::is_none));
    }

    #[test]
    fn the_number_in_the_markers_space_has_its_lit_line_shown_in_place_of_its_own() {
        let mut app = App::new();
        app.add_plugins(TrackPlugin);
        let rim = |lit: bool| Rim {
            paint: Color::WHITE,
            bright: if lit { LIT } else { 1.0 },
        };
        // Three numbers, each with the lines `lines` says (lit or not), and the space past
        // them, which has none.
        let track = |app: &mut App, lines: &[bool]| {
            let track = app
                .world_mut()
                .spawn(Track {
                    view: "steps".into(),
                    at: "marker".into(),
                    marker: Color::BLACK,
                    radius: 0.015,
                    top: 0.03,
                })
                .id();
            (0..3)
                .map(|k| {
                    let number = app.world_mut().spawn((Number(k), ChildOf(track))).id();
                    lines
                        .iter()
                        .map(|&lit| {
                            let mut line = app.world_mut().spawn((
                                rim(lit),
                                Visibility::Inherited,
                                ChildOf(number),
                            ));
                            if lit {
                                line.insert(Lit);
                            }
                            line.id()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let both = track(&mut app, &[false, true]);
        let lit_only = track(&mut app, &[true]);
        let own_only = track(&mut app, &[false]);
        let at = |app: &mut App, n: i64| {
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table(
                serde_json::json!({"steps": {"track": [5, 6, 7], "marker": n}}),
            ));
            app.update();
            let world = app.world();
            let shown = |numbers: &[Vec<Entity>]| {
                numbers
                    .iter()
                    .map(|lines| {
                        lines
                            .iter()
                            .map(|l| world.get::<Visibility>(*l) != Some(&Visibility::Hidden))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            };
            (shown(&both), shown(&lit_only), shown(&own_only))
        };
        // The marker on the second: its lit line in place of its own; with no line of their
        // own, the others have none; with no lit line, each keeps its own.
        let (b, l, o) = at(&mut app, 1);
        assert_eq!(b, [[true, false], [false, true], [true, false]]);
        assert_eq!(l, [[false], [true], [false]]);
        assert_eq!(o, [[true], [true], [true]]);
        // On past the numbers: none lit.
        let (b, l, _) = at(&mut app, 3);
        assert_eq!(b, [[true, false]; 3]);
        assert_eq!(l, [[false]; 3]);
        // Back to the first.
        let (b, _, _) = at(&mut app, 0);
        assert_eq!(b, [[false, true], [true, false], [true, false]]);
    }
}
