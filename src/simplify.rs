//! A model with fewer triangles, for where it is too small to be seen whole (`vr_trades.rs`).
//!
//! **Corners are taken away, never moved or made.** An edge is closed by drawing one of its ends to the
//! other, the one that changes the surface least first (Garland and Heckbert's quadrics), so what is left
//! is some of the model's own corners with all they have: their place on the textures, their normals, the
//! joints they hang on. A model made this way moves with the same skeleton and wears the same pictures.
//!
//! A model is cut along the seams of its textures: the corners along one are there twice, at one place. They
//! are one point here (`weld`), and a point goes to another only where each of its corners has an edge to one
//! of the other's (`partners`), so a seam closes along itself and its two sides stay together.
//!
//! No Bevy systems in it.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use bevy::math::{DVec3, Vec3};

/// How much more it costs to move the edge of an open surface, or a seam, than the surface itself.
const EDGE_WEIGHT: f64 = 12.0;
/// The least a triangle may still face the way it did (the cosine), as a corner of it goes.
const LEAST_FACING: f64 = 0.25;

/// The square of the distance to a set of planes, as a symmetric matrix.
#[derive(Debug, Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(normal: DVec3, through: DVec3, weight: f64) -> Self {
        let (a, b, c, d) = (normal.x, normal.y, normal.z, -normal.dot(through));
        Quadric(
            [
                a * a,
                a * b,
                a * c,
                a * d,
                b * b,
                b * c,
                b * d,
                c * c,
                c * d,
                d * d,
            ]
            .map(|v| v * weight),
        )
    }

    fn add(&mut self, other: &Self) {
        self.0.iter_mut().zip(other.0).for_each(|(a, b)| *a += b);
    }

    fn at(&self, p: DVec3) -> f64 {
        let q = &self.0;
        let across = 2.0 * (q[1] * p.x * p.y + q[2] * p.x * p.z + q[5] * p.y * p.z);
        let along = 2.0 * (q[3] * p.x + q[6] * p.y + q[8] * p.z);
        q[0] * p.x * p.x + q[4] * p.y * p.y + q[7] * p.z * p.z + across + along + q[9]
    }
}

/// A closing of an edge: `from` goes to `to`. The least cost is the greatest.
struct Closing {
    cost: f64,
    from: u32,
    to: u32,
    /// How often each had changed when this was reckoned: after another change it is stale.
    stamp: u32,
}

impl PartialEq for Closing {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Closing {}
impl PartialOrd for Closing {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Closing {
    fn cmp(&self, other: &Self) -> Ordering {
        // The last two only so that the same model comes out the same every time.
        (other.cost.total_cmp(&self.cost))
            .then(other.from.cmp(&self.from))
            .then(other.to.cmp(&self.to))
    }
}

/// The point each corner is at: corners at one place are one point.
fn weld(places: &[[f32; 3]]) -> (Vec<u32>, Vec<DVec3>) {
    let mut at = HashMap::with_capacity(places.len());
    let mut points = vec![];
    let of = (places.iter())
        .map(|p| {
            // −0 and 0 are one place.
            let key = p.map(|v| (v + 0.0).to_bits());
            *at.entry(key).or_insert_with(|| {
                points.push(Vec3::from_array(*p).as_dvec3());
                points.len() as u32 - 1
            })
        })
        .collect();
    (of, points)
}

struct Surface {
    corners: Vec<[u32; 3]>,
    alive: Vec<bool>,
    of: Vec<u32>,
    points: Vec<DVec3>,
    /// The triangles about each point; those gone are left in until it is next gone through.
    about: Vec<Vec<u32>>,
    quadrics: Vec<Quadric>,
    stamps: Vec<u32>,
}

impl Surface {
    fn points_of(&self, triangle: u32) -> [u32; 3] {
        self.corners[triangle as usize].map(|c| self.of[c as usize])
    }

    fn normal(&self, [a, b, c]: [u32; 3]) -> DVec3 {
        let [a, b, c] = [a, b, c].map(|p| self.points[p as usize]);
        (b - a).cross(c - a)
    }

    fn living(&self, point: u32) -> impl Iterator<Item = u32> + '_ {
        (self.about[point as usize].iter().copied()).filter(|t| self.alive[*t as usize])
    }

    fn neighbours(&self, point: u32) -> Vec<u32> {
        let mut all: Vec<u32> = (self.living(point))
            .flat_map(|t| self.points_of(t))
            .filter(|p| *p != point)
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    fn closing(&self, from: u32, to: u32) -> Closing {
        let mut both = self.quadrics[from as usize];
        both.add(&self.quadrics[to as usize]);
        let (a, b) = (self.points[from as usize], self.points[to as usize]);
        Closing {
            // The length settles which of the edges of a flat place goes first: the shortest.
            cost: both.at(b).max(0.0) + a.distance_squared(b) * 1e-9,
            from,
            to,
            stamp: self.stamps[from as usize] + self.stamps[to as usize],
        }
    }

    /// Which corner of `to` each corner of `from` becomes: the one it has an edge to. None where one of
    /// them has no such edge, which would tear a seam.
    fn partners(&self, from: u32, to: u32) -> Option<Vec<(u32, u32)>> {
        let mut pairs: Vec<(u32, u32)> = vec![];
        for t in self.living(from) {
            let corners = self.corners[t as usize];
            let of = |p: u32| corners.into_iter().find(|c| self.of[*c as usize] == p);
            if let (Some(a), Some(b)) = (of(from), of(to))
                && !pairs.iter().any(|(had, _)| *had == a)
            {
                pairs.push((a, b));
            }
        }
        let all = (self.living(from)).all(|t| {
            let own = self.corners[t as usize]
                .into_iter()
                .find(|c| self.of[*c as usize] == from);
            own.is_none_or(|c| pairs.iter().any(|(a, _)| *a == c))
        });
        all.then_some(pairs)
    }

    /// Whether every triangle that stays goes on facing the way it does, and the surface does not fold
    /// onto itself: the points next to both ends are those of the triangles that go.
    fn may_close(&self, from: u32, to: u32) -> bool {
        let mut going = 0;
        for t in self.living(from) {
            let points = self.points_of(t);
            if points.contains(&to) {
                going += 1;
                continue;
            }
            let (was, is) = (
                self.normal(points),
                self.normal(points.map(|p| if p == from { to } else { p })),
            );
            if was.dot(is) <= LEAST_FACING * was.length() * is.length() {
                return false;
            }
        }
        let theirs = self.neighbours(to);
        let shared = (self.neighbours(from).iter())
            .filter(|p| theirs.binary_search(p).is_ok())
            .count();
        shared <= going
    }
}

/// The triangles of a model with at most about `most` of them left, as corners of the same model. Fewer are
/// taken away where no more can go without tearing or folding it.
pub fn simplify(places: &[[f32; 3]], triangles: &[u32], most: usize) -> Vec<u32> {
    let (of, points) = weld(places);
    let corners: Vec<[u32; 3]> = (triangles.as_chunks::<3>().0.iter().copied())
        .filter(|t| {
            let [a, b, c] = t.map(|c| of[c as usize]);
            a != b && b != c && c != a
        })
        .collect();
    let mut s = Surface {
        alive: vec![true; corners.len()],
        about: vec![vec![]; points.len()],
        quadrics: vec![Quadric::default(); points.len()],
        stamps: vec![0; points.len()],
        corners,
        of,
        points,
    };
    // Every edge by its corners: one that only one triangle has is the surface's own, or a seam's.
    let mut edges: HashMap<(u32, u32), u32> = HashMap::with_capacity(s.corners.len() * 3);
    for t in 0..s.corners.len() as u32 {
        let points = s.points_of(t);
        let normal = s.normal(points);
        let area = normal.length();
        for p in points {
            s.about[p as usize].push(t);
            if area > 0.0 {
                let through = s.points[p as usize];
                s.quadrics[p as usize].add(&Quadric::plane(normal / area, through, area));
            }
        }
        let c = s.corners[t as usize];
        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    for t in 0..s.corners.len() as u32 {
        let normal = s.normal(s.points_of(t)).normalize_or_zero();
        let c = s.corners[t as usize];
        for (a, b) in [(c[0], c[1]), (c[1], c[2]), (c[2], c[0])] {
            if edges[&(a.min(b), a.max(b))] != 1 {
                continue;
            }
            let [a, b] = [a, b].map(|c| s.of[c as usize]);
            let along = s.points[b as usize] - s.points[a as usize];
            let wall = along.cross(normal).normalize_or_zero();
            let weight = along.length_squared() * EDGE_WEIGHT;
            let wall = Quadric::plane(wall, s.points[a as usize], weight);
            s.quadrics[a as usize].add(&wall);
            s.quadrics[b as usize].add(&wall);
        }
    }
    let mut heap = BinaryHeap::with_capacity(s.corners.len() * 3);
    for p in 0..s.points.len() as u32 {
        for n in s.neighbours(p) {
            heap.push(s.closing(p, n));
        }
    }
    let mut left = s.corners.len();
    while left > most
        && let Some(next) = heap.pop()
    {
        let (from, to) = (next.from, next.to);
        if next.stamp != s.stamps[from as usize] + s.stamps[to as usize]
            || s.about[from as usize].is_empty()
        {
            continue;
        }
        let Some(pairs) = s.partners(from, to).filter(|_| s.may_close(from, to)) else {
            continue;
        };
        for t in std::mem::take(&mut s.about[from as usize]) {
            if !s.alive[t as usize] {
                continue;
            }
            if s.points_of(t).contains(&to) {
                s.alive[t as usize] = false;
                left -= 1;
                continue;
            }
            for corner in &mut s.corners[t as usize] {
                if let Some((_, b)) = pairs.iter().find(|(a, _)| a == corner) {
                    *corner = *b;
                }
            }
            s.about[to as usize].push(t);
        }
        let taken = s.quadrics[from as usize];
        s.quadrics[to as usize].add(&taken);
        s.stamps[from as usize] += 1;
        s.stamps[to as usize] += 1;
        let alive = &s.alive;
        s.about[to as usize].retain(|t| alive[*t as usize]);
        for n in s.neighbours(to) {
            heap.push(s.closing(to, n));
            heap.push(s.closing(n, to));
        }
    }
    (s.corners.iter().zip(&s.alive))
        .filter(|(_, alive)| **alive)
        .flat_map(|(c, _)| *c)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball of `n` by `2n` faces, cut along one meridian as a texture's seam is.
    fn ball(n: u32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (rows, columns) = (n, 2 * n);
        let mut places = vec![];
        for r in 0..=rows {
            for c in 0..=columns {
                let up = std::f32::consts::PI * r as f32 / rows as f32;
                // The last column is at the first one's place, exactly.
                let round = std::f32::consts::TAU * (c % columns) as f32 / columns as f32;
                let ring = if r == 0 || r == rows { 0.0 } else { up.sin() };
                places.push([ring * round.cos(), up.cos(), ring * round.sin()]);
            }
        }
        let at = |r: u32, c: u32| r * (columns + 1) + c;
        let mut triangles = vec![];
        for r in 0..rows {
            for c in 0..columns {
                let [a, b, d, e] = [at(r, c), at(r, c + 1), at(r + 1, c), at(r + 1, c + 1)];
                if r > 0 {
                    triangles.extend([a, b, e]);
                }
                if r + 1 < rows {
                    triangles.extend([a, e, d]);
                }
            }
        }
        (places, triangles)
    }

    fn at(places: &[[f32; 3]], t: &[u32]) -> [Vec3; 3] {
        [t[0], t[1], t[2]].map(|c| Vec3::from_array(places[c as usize]))
    }

    /// Six times the volume held by a closed surface.
    fn volume(places: &[[f32; 3]], triangles: &[u32]) -> f32 {
        (triangles.chunks(3))
            .map(|t| {
                let [a, b, c] = at(places, t);
                a.dot(b.cross(c))
            })
            .sum()
    }

    #[test]
    fn a_ball_of_few_triangles_is_still_a_ball() {
        let (places, whole) = ball(48);
        let few = simplify(&places, &whole, 700);
        assert!((500..=700).contains(&(few.len() / 3)), "{}", few.len() / 3);
        let kept = volume(&places, &few) / volume(&places, &whole);
        assert!((0.96..=1.0).contains(&kept), "{kept}");
        // It faces out everywhere, as it did.
        let out = volume(&places, &whole).signum();
        for t in few.chunks(3) {
            let [a, b, c] = at(&places, t);
            assert!((b - a).cross(c - a).dot(a + b + c) * out > 0.0);
        }
    }

    /// Every edge has a triangle on either side of it, by place: nothing is torn, and no seam gapes.
    #[test]
    fn a_seam_does_not_open() {
        let (places, whole) = ball(32);
        let few = simplify(&places, &whole, 300);
        let (of, _) = weld(&places);
        let mut sides: HashMap<(u32, u32), i32> = HashMap::new();
        for t in few.chunks(3) {
            let p = [t[0], t[1], t[2]].map(|c| of[c as usize]);
            for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                *sides.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
        }
        assert!(sides.values().all(|s| *s == 0));
        // And a triangle's corners are all of one side of the seam: none reaches across the picture.
        let column = |c: u32| c % 65;
        for t in few.chunks(3) {
            let at: Vec<u32> = t.iter().map(|c| column(*c)).collect();
            assert!(
                at.iter().max().unwrap() - at.iter().min().unwrap() < 40,
                "{at:?}"
            );
        }
    }

    #[test]
    fn an_open_sheet_keeps_its_outline() {
        let n = 20u32;
        let places: Vec<[f32; 3]> = (0..=n)
            .flat_map(|z| (0..=n).map(move |x| [x as f32, 0.0, z as f32]))
            .collect();
        let mut whole = vec![];
        for z in 0..n {
            for x in 0..n {
                let a = z * (n + 1) + x;
                whole.extend([a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2]);
            }
        }
        let few = simplify(&places, &whole, 40);
        assert!(few.len() / 3 <= 40);
        let area = |t: &[u32]| {
            let [a, b, c] = at(&places, t);
            (b - a).cross(c - a).length() / 2.0
        };
        assert!((few.chunks(3).map(area).sum::<f32>() - 400.0).abs() < 0.01);
    }

    #[test]
    fn a_model_of_few_triangles_is_left_as_it_is() {
        let (places, whole) = ball(6);
        assert_eq!(simplify(&places, &whole, 10_000), whole);
        assert_eq!(simplify(&[], &[], 100), Vec::<u32>::new());
    }
}
