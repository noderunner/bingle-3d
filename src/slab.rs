//! The board as one piece of wood, as geometry: its outline round the cells, the slab with a
//! rounded top edge (and hollows cut into its top, for a picture that lies sunk in it, its lip
//! and corners rounded where a look asks, and a row of round ones), flat
//! cell shapes, and the shading laid over a cell along a goal's edge. No systems here;
//! `board.rs` puts the meshes on the table and says what each is made of.
//!
//! Points on the table are `Vec2`s of (x, z). Outlines run counter-clockwise in those axes, so
//! an edge's outward normal is its direction turned clockwise.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// The corners of a cell's top, around its middle: a hexagon with points to the far and near
/// sides, a square, or (for a round spot) a circle's worth of points.
pub fn cell_corners(shape: crate::board::CellShape, size: f32) -> Vec<Vec2> {
    use crate::board::CellShape;
    match shape {
        CellShape::Hexagon => {
            let r = size / 3f32.sqrt();
            (0..6)
                .map(|i| {
                    let a = FRAC_PI_2 + i as f32 * TAU / 6.0;
                    Vec2::new(r * a.cos(), -r * a.sin())
                })
                .collect()
        }
        CellShape::Square => {
            let h = size / 2.0;
            vec![
                Vec2::new(-h, -h),
                Vec2::new(-h, h),
                Vec2::new(h, h),
                Vec2::new(h, -h),
            ]
        }
        CellShape::Spot => (0..16)
            .map(|i| Vec2::from_angle(-(i as f32) * TAU / 16.0) * size * 0.3)
            .collect(),
    }
}

/// The convex hull of points, counter-clockwise (Andrew's monotone chain).
pub fn hull(points: &[Vec2]) -> Vec<Vec2> {
    let mut p: Vec<Vec2> = points.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| a.distance(*b) < 1e-6);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut lower: Vec<Vec2> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], q) <= 1e-9 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<Vec2> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], q) <= 1e-9 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The outward normal of the edge from `a` to `b` of a counter-clockwise outline.
fn outward(a: Vec2, b: Vec2) -> Vec2 {
    let d = (b - a).normalize_or_zero();
    Vec2::new(d.y, -d.x)
}

/// A convex outline grown by `margin` all round, its corners rounded with that radius: points
/// with their outward normals, counter-clockwise, `steps` segments round each corner.
pub fn grown(hull: &[Vec2], margin: f32, steps: usize) -> Vec<(Vec2, Vec2)> {
    let n = hull.len();
    let mut out: Vec<(Vec2, Vec2)> = Vec::new();
    for i in 0..n {
        let (prev, here, next) = (hull[(i + n - 1) % n], hull[i], hull[(i + 1) % n]);
        let from = outward(prev, here).to_angle();
        let mut to = outward(here, next).to_angle();
        while to < from {
            to += TAU;
        }
        for k in 0..=steps {
            let normal = Vec2::from_angle(from + (to - from) * k as f32 / steps as f32);
            let point = here + normal * margin;
            if out.last().is_none_or(|(p, _)| p.distance(point) > 1e-6) {
                out.push((point, normal));
            }
        }
    }
    out
}

/// The slab's top edge: how high its top is, and the radius it is rounded with.
#[derive(Debug, Clone, Copy)]
pub struct Rim {
    pub height: f32,
    pub radius: f32,
    pub steps: usize,
}

impl Rim {
    /// Across the side and round the edge, from the table up to the top: how far in from the
    /// outline, how high, and the normal's (outward, up) parts.
    fn profile(&self) -> Vec<(f32, f32, Vec2)> {
        let r = self.radius;
        let mut out = vec![(0.0, 0.0, Vec2::X)];
        for k in 0..=self.steps {
            let t = k as f32 / self.steps as f32 * FRAC_PI_2;
            out.push((
                r * (1.0 - t.cos()),
                self.height - r + r * t.sin(),
                Vec2::new(t.cos(), t.sin()),
            ));
        }
        out
    }
}

/// Builds a mesh from triangles, each turned to face the way its normals do.
#[derive(Default)]
struct Builder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    fn vertex(&mut self, p: Vec3, n: Vec3) -> u32 {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        (self.positions.len() - 1) as u32
    }

    fn triangle(&mut self, a: u32, b: u32, c: u32) {
        let p = |i: u32| Vec3::from_array(self.positions[i as usize]);
        let n = Vec3::from_array(self.normals[a as usize])
            + Vec3::from_array(self.normals[b as usize])
            + Vec3::from_array(self.normals[c as usize]);
        if (p(b) - p(a)).cross(p(c) - p(a)).dot(n) >= 0.0 {
            self.indices.extend([a, b, c]);
        } else {
            self.indices.extend([a, c, b]);
        }
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_indices(Indices::U32(self.indices));
        if !self.colors.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        }
        mesh
    }
}

/// The slab's flat top, inside its rounded edge.
pub fn top(outline: &[(Vec2, Vec2)], rim: &Rim) -> Mesh {
    let mut b = Builder::default();
    let inner: Vec<Vec2> = outline.iter().map(|(p, n)| *p - *n * rim.radius).collect();
    let middle = inner.iter().sum::<Vec2>() / inner.len().max(1) as f32;
    let at = |v: Vec2| Vec3::new(v.x, rim.height, v.y);
    let centre = b.vertex(at(middle), Vec3::Y);
    let ring: Vec<u32> = inner.iter().map(|v| b.vertex(at(*v), Vec3::Y)).collect();
    for i in 0..ring.len() {
        b.triangle(centre, ring[i], ring[(i + 1) % ring.len()]);
    }
    b.mesh()
}

/// The slab's flat top, inside its rounded edge, round a hole cut in it (`hole`, an outline
/// either way round inside the top, which every straight line from its middle leaves once): the
/// two rings joined by triangles taken in turn round the hole's middle. Without a hole, `top`.
pub fn top_around(outline: &[(Vec2, Vec2)], rim: &Rim, hole: &[Vec2]) -> Mesh {
    if hole.len() < 3 {
        return top(outline, rim);
    }
    let mut b = Builder::default();
    let inner: Vec<Vec2> = outline.iter().map(|(p, n)| *p - *n * rim.radius).collect();
    let middle = hole.iter().sum::<Vec2>() / hole.len() as f32;
    // Each ring's points by their angle round the hole's middle, the least first.
    let ring = |b: &mut Builder, points: &[Vec2]| -> Vec<(f32, u32)> {
        let mut out: Vec<(f32, u32)> = points
            .iter()
            .map(|p| {
                let d = *p - middle;
                let v = b.vertex(Vec3::new(p.x, rim.height, p.y), Vec3::Y);
                (d.y.atan2(d.x), v)
            })
            .collect();
        out.sort_by(|a, c| a.0.total_cmp(&c.0));
        out
    };
    let outer = ring(&mut b, &inner);
    let inside = ring(&mut b, hole);
    // The angle of a ring's k-th point, once round counted on past the first.
    let angle = |r: &[(f32, u32)], k: usize| r[k % r.len()].0 + TAU * (k / r.len()) as f32;
    let (n, m) = (outer.len(), inside.len());
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        let (a, c) = (outer[i % n].1, inside[j % m].1);
        if j >= m || i < n && angle(&outer, i + 1) <= angle(&inside, j + 1) {
            b.triangle(a, c, outer[(i + 1) % n].1);
            i += 1;
        } else {
            b.triangle(a, c, inside[(j + 1) % m].1);
            j += 1;
        }
    }
    b.mesh()
}

/// The slab's flat top, inside its rounded edge, round any number of holes cut in it (`holes`,
/// outlines either way round, inside the top and apart from each other): a picture's hollow and
/// a row of round ones (`track.rs`) together.
pub fn top_with_holes(outline: &[(Vec2, Vec2)], rim: &Rim, holes: &[Vec<Vec2>]) -> Mesh {
    let inner: Vec<Vec2> = outline.iter().map(|(p, n)| *p - *n * rim.radius).collect();
    let (points, triangles) = triangulate(&inner, holes);
    let mut b = Builder::default();
    let at: Vec<u32> = points
        .iter()
        .map(|p| b.vertex(Vec3::new(p.x, rim.height, p.y), Vec3::Y))
        .collect();
    for [i, j, k] in triangles {
        b.triangle(at[i], at[j], at[k]);
    }
    b.mesh()
}

/// A circle of `corners` corners round `centre`, counter-clockwise.
pub fn circle(centre: Vec2, radius: f32, corners: usize) -> Vec<Vec2> {
    (0..corners)
        .map(|i| centre + Vec2::from_angle(i as f32 * TAU / corners as f32) * radius)
        .collect()
}

/// Twice the area an outline closes, more than nothing where it runs counter-clockwise.
fn twice_area(points: &[Vec2]) -> f32 {
    (0..points.len())
        .map(|i| points[i].perp_dot(points[(i + 1) % points.len()]))
        .sum()
}

/// Triangles that cover `outer` but for `holes` (each outline either way round; the holes
/// inside it and apart): the points, and each triangle as three of them. Each hole is joined to
/// what is round it by a cut to its nearest point that crosses nothing, so the whole is one
/// outline that runs round the holes too, whose ears are taken off one by one. Reckoned in
/// double precision: a short edge half a metre from the table's middle (a rounded lip's) is
/// too small for single precision to say which side of it a point is on.
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> (Vec<Vec2>, Vec<[usize; 3]>) {
    let mut points: Vec<Vec2> = Vec::new();
    let mut take = |outline: &[Vec2], ccw: bool| -> Vec<usize> {
        let first = points.len();
        let mut ids: Vec<usize> = (first..first + outline.len()).collect();
        points.extend_from_slice(outline);
        if (twice_area(outline) > 0.0) != ccw {
            ids.reverse();
        }
        ids
    };
    let mut ring = take(outer, true);
    let mut rest: Vec<Vec<usize>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| take(h, false))
        .collect();
    let exact: Vec<DVec2> = points.iter().map(|p| p.as_dvec2()).collect();
    // The holes farthest along x first, each joined to the outline as it then is.
    rest.sort_by(|a, b| {
        let most = |h: &[usize]| h.iter().map(|&i| exact[i].x).fold(f64::MIN, f64::max);
        most(b).total_cmp(&most(a))
    });
    for n in 0..rest.len() {
        let hole = rest[n].clone();
        let m = (0..hole.len())
            .max_by(|&a, &b| exact[hole[a]].x.total_cmp(&exact[hole[b]].x))
            .unwrap_or(0);
        let from = exact[hole[m]];
        // Every edge the cut must not cross: the outline's, this hole's and those still apart.
        let edges: Vec<(DVec2, DVec2)> = std::iter::once(&ring)
            .chain(rest[n..].iter())
            .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
            .map(|(a, b)| (exact[a], exact[b]))
            .collect();
        let mut nearest: Vec<usize> = (0..ring.len()).collect();
        nearest.sort_by(|&a, &b| {
            exact[ring[a]]
                .distance_squared(from)
                .total_cmp(&exact[ring[b]].distance_squared(from))
        });
        let at = nearest.into_iter().find(|&k| {
            let to = exact[ring[k]];
            let (before, after) = (
                exact[ring[(k + ring.len() - 1) % ring.len()]],
                exact[ring[(k + 1) % ring.len()]],
            );
            within_corner(before, to, after, from)
                && !edges.iter().any(|&(a, b)| crosses(from, to, a, b))
        });
        let Some(k) = at else {
            continue;
        };
        let back = ring[k];
        let round: Vec<usize> = (0..=hole.len())
            .map(|i| hole[(m + i) % hole.len()])
            .collect();
        ring.splice(k + 1..k + 1, round.into_iter().chain(std::iter::once(back)));
    }
    let triangles = clip_ears(&exact, ring);
    (points, triangles)
}

/// Whether `p` lies inside the corner at `at` of an outline running counter-clockwise from
/// `before` to `after`: in the part of the plane the outline's inside takes at that corner.
fn within_corner(before: DVec2, at: DVec2, after: DVec2, p: DVec2) -> bool {
    let (a, b, d) = (before - at, after - at, p - at);
    if b.perp_dot(a) >= 0.0 {
        // A corner that turns left: between its two edges.
        b.perp_dot(d) >= 0.0 && d.perp_dot(a) >= 0.0
    } else {
        // One that turns right: anywhere but between them on the outside.
        !(a.perp_dot(d) > 0.0 && d.perp_dot(b) > 0.0)
    }
}

/// Whether the segments `p`–`q` and `a`–`b` cross at a point inside both (meeting at an end is
/// no crossing), or an end of `a`–`b` lies on `p`–`q` short of its ends (where a cut through a
/// point of an outline, or along one of its edges, would touch it there). Measured as
/// distances, a tenth of a micron telling, so that a short edge (a few of a rounded lip's)
/// counts as much as a long one does.
fn crosses(p: DVec2, q: DVec2, a: DVec2, b: DVec2) -> bool {
    const NEAR: f64 = 1e-7;
    let (ab, pq) = ((b - a).length(), (q - p).length());
    if ab <= 0.0 || pq <= 0.0 {
        return false;
    }
    // How far `x` lies to the left of the line from `o` through `to`, `long` from it.
    let side = |o: DVec2, to: DVec2, long: f64, x: DVec2| (to - o).perp_dot(x - o) / long;
    let (d1, d2) = (side(a, b, ab, p), side(a, b, ab, q));
    let (d3, d4) = (side(p, q, pq, a), side(p, q, pq, b));
    let along = (q - p) / pq;
    let on = |x: DVec2, off: f64| {
        let t = (x - p).dot(along);
        off.abs() <= NEAR && t > NEAR && t < pq - NEAR
    };
    (d1 * d2 < -NEAR * NEAR && d3 * d4 < -NEAR * NEAR) || on(a, d3) || on(b, d4)
}

/// The triangles of an outline running counter-clockwise (its points by index, a point
/// perhaps twice where a cut runs to a hole and back), taken off as ears: a corner turning left
/// whose triangle holds no other point of it.
fn clip_ears(points: &[DVec2], mut ring: Vec<usize>) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    let mut misses = 0;
    let mut i = 0;
    while ring.len() > 3 && misses < ring.len() {
        let n = ring.len();
        let (a, b, c) = (ring[(i + n - 1) % n], ring[i % n], ring[(i + 1) % n]);
        let (pa, pb, pc) = (points[a], points[b], points[c]);
        let left = (pb - pa).perp_dot(pc - pb) > 0.0;
        let clear = left
            && !ring.iter().any(|&o| {
                let p = points[o];
                p != pa && p != pb && p != pc && in_triangle(pa, pb, pc, p)
            });
        if clear {
            out.push([a, b, c]);
            ring.remove(i % n);
            misses = 0;
        } else {
            i += 1;
            misses += 1;
        }
        i %= ring.len();
    }
    if ring.len() == 3 {
        out.push([ring[0], ring[1], ring[2]]);
    }
    out
}

/// Whether `p` lies in the triangle `a`, `b`, `c` (counter-clockwise), its edges included.
fn in_triangle(a: DVec2, b: DVec2, c: DVec2, p: DVec2) -> bool {
    (b - a).perp_dot(p - a) >= 0.0
        && (c - b).perp_dot(p - b) >= 0.0
        && (a - c).perp_dot(p - c) >= 0.0
}

/// The hollow cut into the slab's top along `hole` (either way round): its walls from `top`
/// down to `floor`, each facing into it, and its flat floor.
pub fn hollow(hole: &[Vec2], top: f32, floor: f32) -> Mesh {
    let mut b = Builder::default();
    let n = hole.len();
    let middle = hole.iter().sum::<Vec2>() / n.max(1) as f32;
    for i in 0..n {
        let (p, q) = (hole[i], hole[(i + 1) % n]);
        let d = (q - p).normalize_or_zero();
        let mut inward = Vec2::new(-d.y, d.x);
        if inward.dot(middle - (p + q) / 2.0) < 0.0 {
            inward = -inward;
        }
        let normal = Vec3::new(inward.x, 0.0, inward.y);
        let mut v = |x: Vec2, y: f32| b.vertex(Vec3::new(x.x, y, x.y), normal);
        let (pt, qt, qf, pf) = (v(p, top), v(q, top), v(q, floor), v(p, floor));
        b.triangle(pt, qt, qf);
        b.triangle(pt, qf, pf);
    }
    let centre = b.vertex(Vec3::new(middle.x, floor, middle.y), Vec3::Y);
    let ring: Vec<u32> = hole
        .iter()
        .map(|p| b.vertex(Vec3::new(p.x, floor, p.y), Vec3::Y))
        .collect();
    for i in 0..n {
        b.triangle(centre, ring[i], ring[(i + 1) % n]);
    }
    b.mesh()
}

/// A hollow like [`hollow`] with its edges rounded: its outline (`hole`, convex, either way
/// round) with each corner turned on a radius of `corner` in plan, and its lip, where the top
/// meets its walls, rounded over `round` (no more than how deep it is), its walls down to
/// `floor`, then its floor. With the outline the slab's top is to be cut round: the hollow's,
/// grown by the lip. Each ring of the lip is the same few points of a core (the outline drawn
/// in by `corner`) grown by as much, so all have their points and normals alike.
pub fn rounded_hollow(
    hole: &[Vec2],
    corner: f32,
    round: f32,
    (top, floor): (f32, f32),
    steps: usize,
) -> (Mesh, Vec<Vec2>) {
    let hull = hull(hole);
    let core = drawn_in(&hull, corner);
    let round = round.clamp(0.0, top - floor);
    let steps = steps.max(1);
    let mut b = Builder::default();
    let mut rings: Vec<Vec<u32>> = Vec::new();
    // Down the lip from the top, a quarter round, then the foot of the wall.
    let mut cut = Vec::new();
    for k in 0..=steps + 1 {
        let (out, y, up, along) = if k <= steps {
            let t = k as f32 / steps as f32 * FRAC_PI_2;
            (
                corner + round * (1.0 - t.sin()),
                top - round * (1.0 - t.cos()),
                t.cos(),
                t.sin(),
            )
        } else {
            (corner, floor, 0.0, 1.0)
        };
        let ring = around(&core, out, steps);
        if k == 0 {
            cut = ring.iter().map(|(p, _)| *p).collect();
        }
        rings.push(
            ring.iter()
                .map(|(p, n)| {
                    // Facing up at the top, and into the hollow down the walls.
                    let normal = Vec3::new(-n.x * along, up, -n.y * along);
                    b.vertex(Vec3::new(p.x, y, p.y), normal)
                })
                .collect(),
        );
    }
    for pair in rings.windows(2) {
        let (upper, lower) = (&pair[0], &pair[1]);
        let n = upper.len();
        for i in 0..n {
            let j = (i + 1) % n;
            b.triangle(upper[i], upper[j], lower[j]);
            b.triangle(upper[i], lower[j], lower[i]);
        }
    }
    // The floor, under the walls' foot.
    let foot = around(&core, corner, steps);
    let middle = foot.iter().map(|(p, _)| *p).sum::<Vec2>() / foot.len().max(1) as f32;
    let centre = b.vertex(Vec3::new(middle.x, floor, middle.y), Vec3::Y);
    let ring: Vec<u32> = foot
        .iter()
        .map(|(p, _)| b.vertex(Vec3::new(p.x, floor, p.y), Vec3::Y))
        .collect();
    for i in 0..ring.len() {
        b.triangle(centre, ring[i], ring[(i + 1) % ring.len()]);
    }
    (b.mesh(), cut)
}

/// A convex outline (counter-clockwise, as [`hull`] gives it) drawn in by `by` on every side:
/// each side moved in, and each corner where two moved sides meet. No more than a little short
/// of its middle.
pub fn drawn_in(hull: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = hull.len();
    if n < 3 || by <= 0.0 {
        return hull.to_vec();
    }
    let middle = hull.iter().sum::<Vec2>() / n as f32;
    let least = (0..n)
        .map(|i| (middle - hull[i]).dot(-outward(hull[i], hull[(i + 1) % n])))
        .fold(f32::INFINITY, f32::min);
    let by = by.min(least * 0.9);
    (0..n)
        .map(|i| {
            let (prev, here, next) = (hull[(i + n - 1) % n], hull[i], hull[(i + 1) % n]);
            let (a, c) = (outward(prev, here), outward(here, next));
            // Where the two sides, each moved in by `by`, cross.
            let bisector = (a + c).normalize_or_zero();
            here - bisector * by / bisector.dot(a).max(1e-3)
        })
        .collect()
}

/// A convex outline grown by `margin`, as [`grown`], but `steps` segments round every corner
/// whatever the margin, none dropped: so that outlines grown by different margins have their
/// points alike, each with its outward normal.
fn around(hull: &[Vec2], margin: f32, steps: usize) -> Vec<(Vec2, Vec2)> {
    let n = hull.len();
    let mut out = Vec::with_capacity(n * (steps + 1));
    for i in 0..n {
        let (prev, here, next) = (hull[(i + n - 1) % n], hull[i], hull[(i + 1) % n]);
        let from = outward(prev, here).to_angle();
        let mut to = outward(here, next).to_angle();
        while to < from {
            to += TAU;
        }
        for k in 0..=steps {
            let normal = Vec2::from_angle(from + (to - from) * k as f32 / steps as f32);
            out.push((here + normal * margin, normal));
        }
    }
    out
}

/// The side and the rounded edge along these edges of the outline (edge i runs from point i to
/// point i + 1), as one mesh.
pub fn side(outline: &[(Vec2, Vec2)], rim: &Rim, edges: &[usize]) -> Mesh {
    let mut b = Builder::default();
    let profile = rim.profile();
    let n = outline.len();
    for &i in edges {
        let column = |b: &mut Builder, (p, normal): (Vec2, Vec2)| -> Vec<u32> {
            profile
                .iter()
                .map(|(inset, y, dir)| {
                    let at = p - normal * *inset;
                    let n3 = Vec3::new(normal.x * dir.x, dir.y, normal.y * dir.x);
                    b.vertex(Vec3::new(at.x, *y, at.y), n3)
                })
                .collect()
        };
        let a = column(&mut b, outline[i]);
        let c = column(&mut b, outline[(i + 1) % n]);
        for k in 0..profile.len() - 1 {
            b.triangle(a[k], c[k], c[k + 1]);
            b.triangle(a[k], c[k + 1], a[k + 1]);
        }
    }
    b.mesh()
}

/// Flat cell shapes (`corners` round each centre), as one mesh facing up at `height`.
pub fn flat_cells(centres: &[Vec2], corners: &[Vec2], height: f32) -> Mesh {
    let mut b = Builder::default();
    for c in centres {
        let middle = b.vertex(Vec3::new(c.x, height, c.y), Vec3::Y);
        let ring: Vec<u32> = corners
            .iter()
            .map(|k| b.vertex(Vec3::new(c.x + k.x, height, c.y + k.y), Vec3::Y))
            .collect();
        for i in 0..ring.len() {
            b.triangle(middle, ring[i], ring[(i + 1) % ring.len()]);
        }
    }
    b.mesh()
}

/// A flat band round a convex outline, facing up at `height`: from `inner` beyond it to `outer`
/// beyond it, its corners square (mitred), as a chessboard's border is.
pub fn band(hull: &[Vec2], inner: f32, outer: f32, height: f32) -> Mesh {
    let n = hull.len();
    let mut b = Builder::default();
    // Out from each corner, as far as is `1` from both its edges.
    let mitre: Vec<Vec2> = (0..n)
        .map(|i| {
            let (prev, here, next) = (hull[(i + n - 1) % n], hull[i], hull[(i + 1) % n]);
            let (a, c) = (outward(prev, here), outward(here, next));
            (a + c) / (1.0 + a.dot(c))
        })
        .collect();
    let at = |i: usize, d: f32| {
        let p = hull[i] + mitre[i] * d;
        Vec3::new(p.x, height, p.y)
    };
    let ring: Vec<(u32, u32)> = (0..n)
        .map(|i| {
            (
                b.vertex(at(i, inner), Vec3::Y),
                b.vertex(at(i, outer), Vec3::Y),
            )
        })
        .collect();
    for i in 0..n {
        let ((a_in, a_out), (c_in, c_out)) = (ring[i], ring[(i + 1) % n]);
        b.triangle(a_in, a_out, c_out);
        b.triangle(a_in, c_out, c_in);
    }
    b.mesh()
}

/// The lines of a board played on its points: one between each two positions a pitch apart (so a
/// square grid's are its rows and columns, and a hexagonal one's run three ways), `width` wide
/// and `edge_width` along the board's edge, where the positions have fewer neighbours than most.
/// Each runs half its width past its ends, so lines meet cleanly at the crossings.
pub fn grid_lines(points: &[Vec2], pitch: f32, width: f32, edge_width: f32, height: f32) -> Mesh {
    let near = |a: Vec2, b: Vec2| (a.distance(b) - pitch).abs() < pitch * 0.05;
    let mut neighbours = vec![0usize; points.len()];
    let mut pairs = Vec::new();
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            if near(points[i], points[j]) {
                neighbours[i] += 1;
                neighbours[j] += 1;
                pairs.push((i, j));
            }
        }
    }
    let most = neighbours.iter().copied().max().unwrap_or(0);
    let mut b = Builder::default();
    for (i, j) in pairs {
        let on_edge = neighbours[i] < most && neighbours[j] < most;
        let w = if on_edge { edge_width } else { width } / 2.0;
        let along = (points[j] - points[i]).normalize();
        let across = along.perp() * w;
        let (from, to) = (points[i] - along * w, points[j] + along * w);
        let at = |v: Vec2| Vec3::new(v.x, height, v.y);
        let q = [
            b.vertex(at(from - across), Vec3::Y),
            b.vertex(at(to - across), Vec3::Y),
            b.vertex(at(to + across), Vec3::Y),
            b.vertex(at(from + across), Vec3::Y),
        ];
        b.triangle(q[0], q[1], q[2]);
        b.triangle(q[0], q[2], q[3]);
    }
    b.mesh()
}

/// How dark a cell's shading is at a point `d` in from the side it is drawn towards, where it is
/// `strength`, fading smoothly to nothing `fade` in.
pub fn shade_at(d: f32, fade: f32, strength: f32) -> f32 {
    let t = (1.0 - d / fade).clamp(0.0, 1.0);
    strength * t * t * (3.0 - 2.0 * t)
}

/// A cell's top, shaded towards one of its sides in `paint`: as strong as `strength` at that
/// side (`apothem` from the middle, facing `toward`), and fading to nothing `fade` in from it.
/// Rings of points, close enough for the fade to look smooth across the cell.
pub fn shading(
    centre: Vec3,
    corners: &[Vec2],
    toward: Vec2,
    apothem: f32,
    fade: f32,
    paint: LinearRgba,
    strength: f32,
) -> Mesh {
    // Close together, so that a short fade near the side is still smooth.
    const RINGS: usize = 12;
    const PER_SIDE: usize = 4;
    let mut b = Builder::default();
    let add = |b: &mut Builder, v: Vec2| -> u32 {
        let alpha = shade_at(apothem - v.dot(toward), fade, strength);
        b.colors.push([paint.red, paint.green, paint.blue, alpha]);
        b.vertex(centre + Vec3::new(v.x, 0.0, v.y), Vec3::Y)
    };
    // The outline of the cell, its sides cut into equal pieces.
    let n = corners.len();
    let edge: Vec<Vec2> = (0..n)
        .flat_map(|i| {
            let (a, c) = (corners[i], corners[(i + 1) % n]);
            (0..PER_SIDE).map(move |k| a.lerp(c, k as f32 / PER_SIDE as f32))
        })
        .collect();
    let middle = add(&mut b, Vec2::ZERO);
    let mut inner: Vec<u32> = Vec::new();
    for ring in 1..=RINGS {
        let scale = ring as f32 / RINGS as f32;
        let outer: Vec<u32> = edge.iter().map(|v| add(&mut b, *v * scale)).collect();
        let m = outer.len();
        for i in 0..m {
            let j = (i + 1) % m;
            if inner.is_empty() {
                b.triangle(middle, outer[i], outer[j]);
            } else {
                b.triangle(inner[i], outer[i], outer[j]);
                b.triangle(inner[i], outer[j], inner[j]);
            }
        }
        inner = outer;
    }
    b.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::CellShape;

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        p.iter().map(|v| Vec3::from_array(*v)).collect()
    }

    /// Every triangle faces the way its vertices' normals do.
    fn faces_its_normals(mesh: &Mesh) {
        let p = positions(mesh);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals");
        };
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("indices");
        };
        for t in idx.chunks(3) {
            let (a, b, c) = (p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]);
            let normal: Vec3 = t.iter().map(|i| Vec3::from_array(n[*i as usize])).sum();
            assert!((b - a).cross(c - a).dot(normal) >= 0.0);
        }
    }

    #[test]
    fn the_hull_of_a_square_of_points_and_one_inside() {
        let h = hull(&[
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.5, 0.5),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        assert_eq!(h.len(), 4);
        let area: f32 = (0..4).map(|i| h[i].perp_dot(h[(i + 1) % 4])).sum::<f32>() / 2.0;
        assert!((area - 1.0).abs() < 1e-5, "counter-clockwise: {area}");
    }

    #[test]
    fn an_outline_grown_round_a_square_keeps_its_distance_and_faces_out() {
        let h = hull(&[
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let o = grown(&h, 0.1, 4);
        assert_eq!(o.len(), 4 * 5);
        let middle = Vec2::splat(0.5);
        for (p, n) in &o {
            assert!((n.length() - 1.0).abs() < 1e-5);
            assert!(n.dot(*p - middle) > 0.0, "faces out");
            let d = (*p - p.clamp(Vec2::ZERO, Vec2::ONE)).length();
            assert!((d - 0.1).abs() < 1e-4, "{p} is {d} away");
        }
    }

    #[test]
    fn the_slab_is_as_high_as_its_rim_and_faces_out_and_up() {
        let h = hull(&[
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let o = grown(&h, 0.1, 4);
        let rim = Rim {
            height: 0.03,
            radius: 0.005,
            steps: 4,
        };
        let flat = top(&o, &rim);
        faces_its_normals(&flat);
        assert!(positions(&flat).iter().all(|p| (p.y - 0.03).abs() < 1e-6));
        let all: Vec<usize> = (0..o.len()).collect();
        let round = side(&o, &rim, &all);
        faces_its_normals(&round);
        let ys: Vec<f32> = positions(&round).iter().map(|p| p.y).collect();
        assert!(ys.iter().any(|y| y.abs() < 1e-6), "down to the table");
        assert!(ys.iter().all(|y| *y <= 0.03 + 1e-6));
        assert!(
            side(&o, &rim, &all[..3]).count_vertices() < round.count_vertices(),
            "a part of the edge is a part of the mesh"
        );
    }

    /// How much of the table a mesh's triangles cover, seen from above.
    fn area_from_above(mesh: &Mesh) -> f32 {
        let p = positions(mesh);
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("indices");
        };
        idx.chunks(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| p[t[k] as usize].xz());
                ((b - a).perp_dot(c - a) / 2.0).abs()
            })
            .sum()
    }

    #[test]
    fn a_cut_crosses_an_edge_it_passes_through_or_runs_along_but_not_one_it_ends_on() {
        let v = |x: f64, y: f64| DVec2::new(x, y);
        let (p, q) = (v(0.0, 0.0), v(0.0, 0.03));
        // Across it, even an edge a tenth of a millimetre long half a metre out.
        let far = v(-0.47, -0.16);
        assert!(crosses(
            far,
            far + v(0.0, 0.03),
            far + v(-5e-5, 0.01),
            far + v(5e-5, 0.01)
        ));
        assert!(crosses(p, q, v(-0.01, 0.01), v(0.01, 0.02)));
        // Through one of its ends, or along it.
        assert!(crosses(p, q, v(-0.01, 0.01), v(0.0, 0.01)));
        assert!(crosses(p, q, v(0.0, 0.01), v(0.0, 0.0101)));
        // Ending where it does, or beside it.
        assert!(!crosses(p, q, v(-0.01, 0.03), v(0.0, 0.03)));
        assert!(!crosses(p, q, v(0.0, 0.0), v(0.01, -0.01)));
        assert!(!crosses(p, q, v(0.001, 0.01), v(0.001, 0.02)));
    }

    #[test]
    fn a_top_round_many_holes_covers_all_of_it_but_them_and_nothing_twice() {
        // A wide slab, a picture's hollow in its middle and a row of round holes in its margin,
        // each either way round.
        let outer: Vec<Vec2> = [(-0.6, -0.35), (0.6, -0.35), (0.6, 0.35), (-0.6, 0.35)]
            .map(|(x, z)| Vec2::new(x, z))
            .to_vec();
        let mut holes: Vec<Vec<Vec2>> = vec![
            [(-0.45, -0.22), (0.45, -0.22), (0.45, 0.22), (-0.45, 0.22)]
                .map(|(x, z)| Vec2::new(x, z))
                .to_vec(),
        ];
        for i in 0..9 {
            let mut round = circle(Vec2::new(-0.4 + i as f32 * 0.036, -0.29), 0.015, 24);
            if i % 2 == 1 {
                round.reverse();
            }
            holes.push(round);
        }
        let (points, triangles) = triangulate(&outer, &holes);
        let area = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|i| points[i]);
            (b - a).perp_dot(c - a) / 2.0
        };
        let left: f32 = twice_area(&outer).abs() / 2.0
            - holes.iter().map(|h| twice_area(h).abs() / 2.0).sum::<f32>();
        let covered: f32 = triangles.iter().map(area).sum();
        assert!(
            triangles.iter().all(|t| area(t) > -1e-9),
            "each counter-clockwise"
        );
        assert!((covered - left).abs() < 1e-5, "{covered} of {left}");
        // None lies in a hole: each one's middle is outside every hole.
        let inside = |h: &[Vec2], p: Vec2| {
            let mut odd = false;
            for i in 0..h.len() {
                let (a, b) = (h[i], h[(i + 1) % h.len()]);
                if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
                {
                    odd = !odd;
                }
            }
            odd
        };
        for t in &triangles {
            let middle = t.iter().map(|&i| points[i]).sum::<Vec2>() / 3.0;
            assert!(holes.iter().all(|h| !inside(h, middle)), "{middle}");
        }
        // The mesh lies flat at the top's height.
        let rim = Rim {
            height: 0.03,
            radius: 0.0,
            steps: 1,
        };
        let outline: Vec<(Vec2, Vec2)> = outer.iter().map(|p| (*p, p.normalize())).collect();
        let mesh = top_with_holes(&outline, &rim, &holes);
        assert!(positions(&mesh).iter().all(|p| p.y == 0.03));
    }

    #[test]
    fn a_hollow_cut_into_the_slab_leaves_its_top_round_it_and_has_walls_and_a_floor() {
        let h = hull(&[
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let o = grown(&h, 0.1, 4);
        let rim = Rim {
            height: 0.03,
            radius: 0.005,
            steps: 4,
        };
        // The picture's corners, the other way round from the slab's outline.
        let hole = [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(2.0, 0.0),
        ];
        let around = top_around(&o, &rim, &hole);
        faces_its_normals(&around);
        assert!(positions(&around).iter().all(|p| (p.y - 0.03).abs() < 1e-6));
        let whole = area_from_above(&top(&o, &rim));
        let left = area_from_above(&around);
        assert!((whole - left - 2.0).abs() < 1e-4, "{whole} - {left}");
        // No hole: the whole top.
        assert_eq!(
            top_around(&o, &rim, &[]).count_vertices(),
            top(&o, &rim).count_vertices()
        );
        let cut = hollow(&hole, 0.03, 0.005);
        faces_its_normals(&cut);
        let ys: Vec<f32> = positions(&cut).iter().map(|p| p.y).collect();
        assert!(
            ys.iter()
                .all(|y| (*y - 0.03).abs() < 1e-6 || (*y - 0.005).abs() < 1e-6)
        );
        assert!((area_from_above(&cut) - 2.0).abs() < 1e-4, "its floor");
        // Its walls face into it.
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) =
            cut.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals");
        };
        for (p, n) in positions(&cut).iter().zip(n) {
            let n = Vec3::from_array(*n);
            if n.y.abs() < 1e-6 {
                assert!(
                    n.xz().dot(Vec2::new(1.0, 0.5) - p.xz()) > 0.0,
                    "{p} faces {n}"
                );
            }
        }
    }

    #[test]
    fn a_rounded_hollow_has_its_lip_rounded_over_its_corners_turned_and_its_top_cut_wider() {
        // The picture's corners, either way round.
        let hole = [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(2.0, 1.0),
            Vec2::new(2.0, 0.0),
        ];
        let (round, corner) = (0.01, 0.1);
        for corner in [0.0, corner] {
            let (cut, top) = rounded_hollow(&hole, corner, round, (0.03, 0.005), 4);
            faces_its_normals(&cut);
            let p = positions(&cut);
            assert!(
                p.iter()
                    .all(|p| (0.005 - 1e-6..=0.03 + 1e-6).contains(&p.y))
            );
            // The top is cut round it a lip wider than its walls, at its corners turned on
            // the corner and the lip together.
            let rect = |q: Vec2| {
                let out = (q - Vec2::new(1.0, 0.5)).abs() - Vec2::new(1.0 - corner, 0.5 - corner);
                out.max(Vec2::ZERO).length() + out.max_element().min(0.0) - corner
            };
            for q in &top {
                assert!((rect(*q) - round).abs() < 1e-5, "{q} is {}", rect(*q));
            }
            // Its walls straight down from the foot of the lip, their faces in.
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) =
                cut.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("normals");
            };
            for (q, n) in p.iter().zip(n) {
                let n = Vec3::from_array(*n);
                if q.y < 0.03 - round + 1e-6 && n.y.abs() < 1e-6 {
                    assert!(rect(q.xz()).abs() < 1e-5, "{q} off the wall");
                    assert!(
                        n.xz().dot(Vec2::new(1.0, 0.5) - q.xz()) > 0.0,
                        "{q} faces {n}"
                    );
                }
                // The top of the lip faces up.
                if (q.y - 0.03).abs() < 1e-6 {
                    assert!(n.y > 0.999, "{q} faces {n}");
                }
            }
            // Its floor the picture's size, less what its turned corners leave out.
            let Some(Indices::U32(idx)) = cut.indices() else {
                panic!("indices");
            };
            let floor: f32 = idx
                .chunks(3)
                .filter(|t| t.iter().all(|i| (p[*i as usize].y - 0.005).abs() < 1e-6))
                .map(|t| {
                    let [a, b, c] = [0, 1, 2].map(|k| p[t[k] as usize].xz());
                    ((b - a).perp_dot(c - a) / 2.0).abs()
                })
                .sum();
            let less = (4.0 - std::f32::consts::PI) * corner * corner;
            assert!((floor - (2.0 - less)).abs() < 2e-3, "floor {floor}");
        }
        // A lip no rounder than the hollow is deep.
        let (deep, _) = rounded_hollow(&hole, 0.0, 0.1, (0.03, 0.005), 4);
        assert!(positions(&deep).iter().all(|p| p.y >= 0.005 - 1e-6));
    }

    #[test]
    fn a_border_runs_round_a_square_at_its_distance_with_square_corners() {
        let h = hull(&[
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ]);
        let border = band(&h, 0.05, 0.15, 0.03);
        faces_its_normals(&border);
        let p = positions(&border);
        assert_eq!(p.len(), 8);
        for v in &p {
            assert!((v.y - 0.03).abs() < 1e-6);
            // Square corners: each is as far beyond both its sides.
            let out = (Vec2::new(v.x, v.z) - Vec2::splat(0.5)).abs() - Vec2::splat(0.5);
            assert!((out.x - out.y).abs() < 1e-5, "{v}");
            assert!(
                (out.x - 0.05).abs() < 1e-5 || (out.x - 0.15).abs() < 1e-5,
                "{v}"
            );
        }
    }

    #[test]
    fn a_hexagon_cell_has_points_far_and_near() {
        let c = cell_corners(CellShape::Hexagon, 1.0);
        assert_eq!(c.len(), 6);
        assert!(c.iter().any(|v| (v.y + 1.0 / 3f32.sqrt()).abs() < 1e-5));
        assert!(
            c.iter().all(|v| v.x.abs() <= 0.5 + 1e-5),
            "flat sides one pitch apart"
        );
        let ink = flat_cells(&[Vec2::ZERO, Vec2::X], &c, 0.01);
        faces_its_normals(&ink);
        assert_eq!(ink.count_vertices(), 14);
    }

    #[test]
    fn a_square_grid_has_its_rows_and_columns_and_a_thicker_edge() {
        let points: Vec<Vec2> = (0..3)
            .flat_map(|y| (0..3).map(move |x| Vec2::new(x as f32, y as f32)))
            .collect();
        let mesh = grid_lines(&points, 1.0, 0.1, 0.2, 0.5);
        faces_its_normals(&mesh);
        // Three rows and three columns of two segments each: twelve quads.
        assert_eq!(mesh.count_vertices(), 12 * 4);
        let p = positions(&mesh);
        assert!(p.iter().all(|v| (v.y - 0.5).abs() < 1e-6));
        // Each quad's width is the distance from its first corner to its last: the four
        // segments to the middle point are inside the board, the other eight along its edge.
        let widths: Vec<f32> = p.chunks(4).map(|q| q[0].distance(q[3])).collect();
        assert_eq!(widths.iter().filter(|w| (*w - 0.1).abs() < 1e-5).count(), 4);
        assert_eq!(widths.iter().filter(|w| (*w - 0.2).abs() < 1e-5).count(), 8);
    }

    #[test]
    fn shading_is_strongest_at_its_side_and_gone_further_in() {
        assert!((shade_at(0.0, 1.0, 0.8) - 0.8).abs() < 1e-6);
        assert_eq!(shade_at(1.0, 1.0, 0.8), 0.0);
        assert_eq!(shade_at(2.0, 1.0, 0.8), 0.0);
        assert!(shade_at(0.3, 1.0, 0.8) > shade_at(0.6, 1.0, 0.8));

        let corners = cell_corners(CellShape::Hexagon, 1.0);
        let mesh = shading(
            Vec3::ZERO,
            &corners,
            Vec2::X,
            0.5,
            0.7,
            LinearRgba::BLACK,
            0.8,
        );
        faces_its_normals(&mesh);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(colors)) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colors");
        };
        let p = positions(&mesh);
        let alpha_at = |x: f32| {
            p.iter()
                .zip(colors)
                .filter(|(v, _)| (v.x - x).abs() < 0.02)
                .map(|(_, c)| c[3])
                .fold(0.0f32, f32::max)
        };
        assert!(alpha_at(0.5) > 0.7, "dark at the side");
        assert_eq!(alpha_at(-0.5), 0.0, "clear across the cell");
    }
}
