//! A picture board's areas at heights of their own (`[board.areas.relief]`, format 86): each that the
//! look gives one is a block standing on the picture, its top the picture's own part of it (and of what
//! is printed over the picture), its edge rounded off by a lip the picture's line between areas runs
//! down, and its sides a crag of the look's material, facet by facet. An area with no height lies in the
//! picture, the lowest there is.
//!
//! This is geometry with no systems and no game in it. A scene a piece awakens in (`sea.rs`) lies on
//! the top of the area it is in, as high as that is.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::areas;
use crate::sea::chance;

/// How far in from an area's outline its top begins, and how far under the top its side does, in
/// metres: the lip between, on which the picture is still drawn. No more than [`LIP_SHARE`] of its
/// height, for a low one.
const LIP: f32 = 0.0011;
const LIP_SHARE: f32 = 0.35;
/// How far out from under the lip a side stands half way down and at its foot, against its height; and
/// how much of that each corner differs by.
const HALF_WAY: f32 = 0.10;
const FOOT: f32 = 0.30;
const CRAGGY: f32 = 0.55;
/// How far under the lowest there is a side goes on, so that no light is seen under it.
const UNDER: f32 = 0.0004;
/// How wide a slit in an outline may be, in metres (`mended`), and how far a corner between a side that
/// is drawn in and one that is not goes, against how far the one does.
const SLIT: f32 = 0.0005;
const SLIT_MITRE: f32 = 2.5;

/// A triangle of an area's top or its lip: where each corner is (its height from the top), and which way
/// it faces.
type Face = [(Vec3, Vec3); 3];

/// The lip of an area so high: how far in from its outline its top begins.
pub fn lip(height: f32) -> f32 {
    LIP.min(LIP_SHARE * height)
}

/// An outline with its slits closed, and which of its sides (each from a corner to the next) are a
/// slit's. **An area with another inside it** is one polygon round both of its edges, which goes in to the
/// inner one and back out by a slit too thin to see (`SLIT`): two sides, each running back over the other.
/// The area goes on across it, so it has no lip and no cliff there, and no light between.
fn mended(polygon: &[Vec2]) -> (Vec<Vec2>, Vec<bool>) {
    let n = polygon.len();
    let (mut out, mut slit) = (polygon.to_vec(), vec![false; n]);
    let near = |a: usize, b: usize| polygon[a].distance(polygon[b]) < SLIT;
    for i in 0..n {
        for j in i + 2..n {
            let (i_to, j_to) = (i + 1, (j + 1) % n);
            let run = j_to != i && !near(i, i_to) && !near(j, j_to);
            if !run || !near(i, j_to) || !near(i_to, j) {
                continue;
            }
            (slit[i], slit[j]) = (true, true);
            for (a, b) in [(i, j_to), (i_to, j)] {
                let middle = (polygon[a] + polygon[b]) / 2.0;
                (out[a], out[b]) = (middle, middle);
            }
        }
    }
    (out, slit)
}

/// An outline drawn in by so much, but for the sides that are a slit's, which stay where they are: a corner
/// where one begins goes along it.
fn drawn_in(polygon: &[Vec2], slit: &[bool], by: f32) -> Vec<Vec2> {
    let n = polygon.len();
    let mut out = areas::inset(polygon, by);
    let side = if turned(polygon) { 1.0 } else { -1.0 };
    let inward = |i: usize| {
        let along = polygon[(i + 1) % n] - polygon[i];
        along.normalize_or_zero().perp() * side
    };
    for i in 0..n {
        let before = (i + n - 1) % n;
        let (goes, along) = match (slit[before], slit[i]) {
            (false, false) => continue,
            (true, true) => {
                out[i] = polygon[i];
                continue;
            }
            (false, true) => (inward(before), polygon[(i + 1) % n] - polygon[i]),
            (true, false) => (inward(i), polygon[before] - polygon[i]),
        };
        let along = along.normalize_or_zero();
        out[i] = polygon[i] + along * by / goes.dot(along).max(1.0 / SLIT_MITRE);
    }
    out
}

/// The flat top of an area so high, within its lip: what is laid on the whole of an area (its ice, a pit in
/// it) is laid on this. The outline itself of an area that lies in the picture.
pub fn crown(polygon: &[Vec2], height: f32) -> Vec<Vec2> {
    if height <= 0.0 {
        return polygon.to_vec();
    }
    let (polygon, slit) = mended(polygon);
    drawn_in(&polygon, &slit, lip(height))
}

/// What the picture is drawn on of areas raised so high, from the height of their top: that top, drawn
/// in from the outline, and the lip round it. Its outlines are cut into triangles once, whatever size the
/// map is drawn at.
#[derive(Debug, Clone)]
pub struct Skin {
    outlines: Vec<Outline>,
    lip: f32,
}

/// One outline of it, mended, which of its sides are a slit's, and the triangles its top is cut into.
#[derive(Debug, Clone)]
struct Outline {
    polygon: Vec<Vec2>,
    slit: Vec<bool>,
    triangles: Vec<[usize; 3]>,
}

impl Skin {
    pub fn new(polygons: &[Vec<Vec2>], height: f32) -> Self {
        let outlines = polygons.iter().map(|outline| {
            let (polygon, slit) = mended(outline);
            Outline {
                polygon,
                slit,
                // Cut as the outline itself is: a corner of the top is never far from the outline's.
                triangles: areas::triangles(outline),
            }
        });
        Skin {
            outlines: outlines.collect(),
            lip: lip(height),
        }
    }

    /// Its faces on a map drawn so many times its own size that is no higher for it (`map_zoom.rs`): the
    /// lip is as wide on the table as ever.
    pub fn faces(&self, scale: f32) -> Vec<Face> {
        let lip = self.lip;
        let mut out = Vec::new();
        for Outline {
            polygon,
            slit,
            triangles,
        } in &self.outlines
        {
            let top = drawn_in(polygon, slit, lip / scale);
            let flat = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
            for t in triangles {
                let [a, b, c] = t.map(|i| (flat(top[i]), Vec3::Y));
                out.push(upward([a, b, c]));
            }
            let n = polygon.len();
            for i in (0..n).filter(|i| !slit[*i]) {
                let j = (i + 1) % n;
                let edge = |i: usize| flat(polygon[i]) - Vec3::Y * lip;
                let out_of = |i: usize| {
                    let away = flat(polygon[i]) - flat(top[i]);
                    let up = (away.normalize_or_zero() + Vec3::Y).normalize_or(Vec3::Y);
                    faces_so(up, scale)
                };
                let (a, b) = ((flat(top[i]), out_of(i)), (flat(top[j]), out_of(j)));
                let (c, d) = ((edge(j), out_of(j)), (edge(i), out_of(i)));
                out.push(upward([a, b, c]));
                out.push(upward([a, c, d]));
            }
        }
        out
    }
}

/// Which way a face looks in the map's own metres that is to look `out` on the table, the map being drawn
/// `scale` times its own size along the table and no higher.
fn faces_so(out: Vec3, scale: f32) -> Vec3 {
    (out * Vec3::new(scale, 1.0, scale)).normalize_or(Vec3::Y)
}

/// A triangle turned to face up, whichever way round it was given.
fn upward([a, b, c]: Face) -> Face {
    if (b.0 - a.0).cross(c.0 - a.0).y < 0.0 {
        [a, c, b]
    } else {
        [a, b, c]
    }
}

/// Such faces with a sheet of the board drawn on them (`areas::whole`, `areas::patches`: where each
/// part of it lies, and what of the texture it shows), `lift` over them; none where nothing of the
/// sheet lies on them.
pub fn dressed(faces: &[Face], sheet: &[([Vec2; 4], Rect)], lift: f32) -> Option<Mesh> {
    let (mut at, mut up, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for (corners, shows) in sheet {
        let low = corners
            .iter()
            .copied()
            .reduce(Vec2::min)
            .unwrap_or_default();
        let high = corners
            .iter()
            .copied()
            .reduce(Vec2::max)
            .unwrap_or_default();
        let size = (high - low).max(Vec2::splat(1e-6));
        let on = Rect::from_corners(low, high);
        for face in faces {
            let flat = face.map(|(p, _)| p.xz());
            let [a, b, c] = flat;
            let apart = a.max(b).max(c).cmple(low) | a.min(b).min(c).cmpge(high);
            if apart.any() {
                continue;
            }
            let whole = flat.iter().all(|p| on.contains(*p));
            let part = if whole {
                flat.to_vec()
            } else {
                crate::breach::within(&flat, on)
            };
            if part.len() < 3 {
                continue;
            }
            let first = at.len() as u32;
            for (i, p) in part.iter().enumerate() {
                let (y, n) = if whole {
                    (face[i].0.y, face[i].1)
                } else {
                    between(face, *p)
                };
                let on = (*p - low) / size;
                at.push([p.x, y + lift, p.y]);
                up.push(n.to_array());
                uvs.push((shows.min + on * shows.size()).to_array());
            }
            // Clipped, it goes the way round it did.
            indices
                .extend((1..part.len() as u32 - 1).flat_map(|i| [0, i, i + 1].map(|k| first + k)));
        }
    }
    (!at.is_empty()).then(|| {
        let mut mesh = mesh(at, up, uvs, indices);
        // For a picture with a relief of its own, and as `areas::sheets` has them.
        let _ = mesh.generate_tangents();
        mesh
    })
}

/// Those parts of a sheet that may lie on such faces, by the rectangles round both.
pub fn over(faces: &[Face], sheet: &[([Vec2; 4], Rect)]) -> Vec<([Vec2; 4], Rect)> {
    let round = |points: &mut dyn Iterator<Item = Vec2>| {
        points
            .map(|p| Rect::from_center_size(p, Vec2::ZERO))
            .reduce(|all, one| all.union(one))
    };
    let Some(all) = round(&mut faces.iter().flatten().map(|(p, _)| p.xz())) else {
        return Vec::new();
    };
    let near = |corners: &[Vec2; 4]| {
        round(&mut corners.iter().copied()).is_some_and(|r| !r.intersect(all).is_empty())
    };
    let parts = sheet.iter().filter(|(corners, _)| near(corners));
    parts.copied().collect()
}

/// How high a face is where it is over `p`, and which way it faces there.
fn between(face: &Face, p: Vec2) -> (f32, Vec3) {
    let [a, b, c] = face.map(|(at, _)| at.xz());
    let whole = (b - a).perp_dot(c - a);
    if whole.abs() < 1e-14 {
        return (face[0].0.y, face[0].1);
    }
    let (u, v) = (
        (b - p).perp_dot(c - p) / whole,
        (c - p).perp_dot(a - p) / whole,
    );
    let w = 1.0 - u - v;
    (
        u * face[0].0.y + v * face[1].0.y + w * face[2].0.y,
        (u * face[0].1 + v * face[1].1 + w * face[2].1).normalize_or(Vec3::Y),
    )
}

/// The sides of areas raised so high, from the height of their top: a crag from under the lip down past
/// the lowest there is, each facet lit as the flat face it is, its texture coordinates in metres along
/// the outline and down it. On a map drawn `scale` times its own size, and no higher for it, the crag leans
/// out as far on the table as ever, and its rock is as coarse.
pub fn sides(polygons: &[Vec<Vec2>], height: f32, scale: f32) -> Mesh {
    let lip = lip(height);
    let (mut at, mut up, mut uvs) = (vec![], vec![], vec![]);
    for outline in polygons {
        let (polygon, slit) = mended(outline);
        let n = polygon.len();
        let side = if turned(&polygon) { -1.0 } else { 1.0 };
        // Out from the area at each corner, as far as a side of it moves by one.
        let out_of: Vec<Vec2> = drawn_in(&polygon, &slit, 1.0)
            .iter()
            .zip(&polygon)
            .map(|(to, from)| *from - *to)
            .collect();
        let down = height - lip;
        let ring = |i: usize, part: f32, lean: f32, salt: u32| {
            let own = 1.0 + CRAGGY * (2.0 * chance(i as u32 * 7 + salt) - 1.0);
            let p = polygon[i] + out_of[i] * lean * down * own / scale;
            let sags = if part > 0.0 && part < 1.0 {
                0.3 * (chance(i as u32 * 5 + salt + 3) - 0.5)
            } else {
                0.0
            };
            let past = if part >= 1.0 { UNDER } else { 0.0 };
            Vec3::new(p.x, -lip - down * (part + sags) - past, p.y)
        };
        let rings = [(0.0, 0.0, 0), (0.45, HALF_WAY, 101), (1.0, FOOT, 211)];
        let mut along = 0.0;
        for i in 0..n {
            let j = (i + 1) % n;
            if slit[i] {
                continue;
            }
            let far = polygon[i].distance(polygon[j]) * scale;
            for pair in rings.windows(2) {
                let [(p, lean, salt), (q, lean_q, salt_q)] = [pair[0], pair[1]];
                let (a, b) = (ring(i, p, lean, salt), ring(j, p, lean, salt));
                let (c, d) = (ring(j, q, lean_q, salt_q), ring(i, q, lean_q, salt_q));
                for face in [[a, b, c], [a, c, d]] {
                    let face = if side > 0.0 {
                        [face[0], face[2], face[1]]
                    } else {
                        face
                    };
                    let on_table = face.map(|p| p * Vec3::new(scale, 1.0, scale));
                    let facing = (on_table[1] - on_table[0])
                        .cross(on_table[2] - on_table[0])
                        .normalize_or(Vec3::Y);
                    let facing = faces_so(facing, scale);
                    for p in face {
                        let of = if p == a || p == d { 0.0 } else { far };
                        at.push(p.to_array());
                        up.push(facing.to_array());
                        uvs.push([along + of, -p.y]);
                    }
                }
            }
            along += far;
        }
    }
    let indices = (0..at.len() as u32).collect();
    let mut mesh = mesh(at, up, uvs, indices);
    let _ = mesh.generate_tangents();
    mesh
}

/// The flat mesh a click on an area so high is found on (`areas::flat`), with its sides: straight down
/// from its outline.
pub fn walled(mesh: Mesh, polygon: &[Vec2], height: f32) -> Mesh {
    let first = mesh.count_vertices() as u32;
    let top = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) => at.first().map_or(0.0, |p| p[1]),
        _ => 0.0,
    };
    let side = if turned(polygon) { -1.0 } else { 1.0 };
    let (mut at, mut up, mut faces) = (vec![], vec![], vec![]);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let out_of = (b - *a).perp().normalize_or_zero() * side;
        for (p, y) in [(*a, top), (b, top), (b, -height), (*a, -height)] {
            at.push([p.x, y, p.y]);
            up.push([out_of.x, 0.0, out_of.y]);
        }
        let k = first + 4 * i as u32;
        let round = if side > 0.0 {
            [0, 2, 1, 0, 3, 2]
        } else {
            [0, 1, 2, 0, 2, 3]
        };
        faces.extend(round.map(|n| k + n));
    }
    use bevy::mesh::VertexAttributeValues::Float32x3;
    let mut mesh = mesh;
    for (which, more) in [(Mesh::ATTRIBUTE_POSITION, at), (Mesh::ATTRIBUTE_NORMAL, up)] {
        if let Some(Float32x3(had)) = mesh.attribute_mut(which) {
            had.extend(more);
        }
    }
    if let Some(Indices::U32(had)) = mesh.indices_mut() {
        had.extend(faces);
    }
    mesh
}

/// Whether a polygon goes round from x towards z: clockwise, seen from over the table.
fn turned(polygon: &[Vec2]) -> bool {
    (0..polygon.len())
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % polygon.len()]))
        .sum::<f32>()
        > 0.0
}

fn mesh(at: Vec<[f32; 3]>, up: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    const HIGH: f32 = 0.01;

    /// An L with a notch in it, 40 mm each way, and the same given the other way round.
    fn hooks() -> [Vec<Vec2>; 2] {
        let on = [(0, 0), (4, 0), (4, 2), (2, 2), (2, 4), (0, 4)];
        let one: Vec<Vec2> = on
            .map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.01)
            .to_vec();
        [one.clone(), one.into_iter().rev().collect()]
    }

    fn corners(mesh: &Mesh) -> Vec<Vec3> {
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        at.iter().map(|p| Vec3::from_array(*p)).collect()
    }

    /// Each triangle of a mesh, and the way it faces by how it is wound.
    fn faces(mesh: &Mesh) -> Vec<([Vec3; 3], Vec3)> {
        let at = corners(mesh);
        let all: Vec<usize> = mesh.indices().unwrap().iter().collect();
        all.chunks(3)
            .map(|t| {
                let [a, b, c] = [at[t[0]], at[t[1]], at[t[2]]];
                ([a, b, c], (b - a).cross(c - a).normalize_or_zero())
            })
            .collect()
    }

    #[test]
    fn an_areas_top_and_lip_cover_it_whole_and_face_up() {
        for hook in hooks() {
            let skin = Skin::new(std::slice::from_ref(&hook), HIGH).faces(1.0);
            let over: f32 = skin
                .iter()
                .map(|f| {
                    let [a, b, c] = f.map(|(p, _)| p.xz());
                    (b - a).perp_dot(c - a).abs() / 2.0
                })
                .sum();
            assert!((over - 0.0012).abs() < 1e-8, "{over}");
            for face in &skin {
                let [a, b, c] = face.map(|(p, _)| p);
                assert!((b - a).cross(c - a).y >= 0.0, "{face:?}");
                for (p, up) in face {
                    // Down at the outline, and level within the lip.
                    let edge = hook.iter().any(|q| q.distance(p.xz()) < 1e-7);
                    assert_eq!(p.y, if edge { -lip(HIGH) } else { 0.0 });
                    assert!(up.y > 0.5);
                }
            }
        }
        // A low one's lip is no more than a share of it.
        assert!(lip(0.002) < 0.001 && lip(0.02) == LIP);
    }

    #[test]
    fn what_is_printed_on_an_area_is_where_the_picture_has_it() {
        let [hook, _] = hooks();
        let skin = Skin::new(&[hook], HIGH).faces(1.0);
        // A picture 80 mm each way, its far left corner at -20, -20.
        let on = Rect::new(-0.02, -0.02, 0.06, 0.06);
        let square = |r: Rect| {
            [
                r.min,
                Vec2::new(r.min.x, r.max.y),
                r.max,
                Vec2::new(r.max.x, r.min.y),
            ]
        };
        let whole = [(square(on), Rect::new(0.0, 0.0, 1.0, 1.0))];
        // And one over it, half on the area, that shows a quarter of its sheet.
        let half = Rect::new(-0.01, 0.005, 0.01, 0.015);
        let patch = [(square(half), Rect::new(0.5, 0.0, 1.0, 0.5))];
        for (sheet, place, shows) in [(&whole, on, whole[0].1), (&patch, half, patch[0].1)] {
            let mesh = dressed(&skin, sheet, 0.0001).unwrap();
            let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("texture coordinates");
            };
            for (p, uv) in corners(&mesh).iter().zip(uvs) {
                assert!(place.inflate(1e-6).contains(p.xz()), "{p}");
                let there = shows.min + (p.xz() - place.min) / place.size() * shows.size();
                assert!(there.distance(Vec2::from_array(*uv)) < 1e-4, "{p} {uv:?}");
                assert!(p.y <= 0.0001 + 1e-7 && p.y >= 0.0001 - lip(HIGH) - 1e-7);
            }
            assert!(faces(&mesh).iter().all(|(_, up)| up.y >= 0.0));
        }
        let beside = Rect::new(0.025, 0.025, 0.035, 0.035);
        assert!(dressed(&skin, &[(square(beside), whole[0].1)], 0.0).is_none());
    }

    /// An area 60 mm across round a hole of 20 mm, its two edges joined by a slit 0.2 mm wide, and the same
    /// given the other way round.
    fn rings() -> [Vec<Vec2>; 2] {
        let on = [
            (29.9, 0.0),
            (0.0, 0.0),
            (0.0, 60.0),
            (60.0, 60.0),
            (60.0, 0.0),
            (30.1, 0.0),
            (30.1, 20.0),
            (40.0, 20.0),
            (40.0, 40.0),
            (20.0, 40.0),
            (20.0, 20.0),
            (29.9, 20.0),
        ];
        let one = on.map(|(x, y)| Vec2::new(x, y) * 0.001).to_vec();
        [one.clone(), one.into_iter().rev().collect()]
    }

    #[test]
    fn an_area_round_another_is_whole_across_the_slit_in_its_outline() {
        let on_slit = |p: Vec3| (p.x - 0.03).abs() < 0.002 && (0.002..0.018).contains(&p.z);
        for ring in rings() {
            let slits = mended(&ring).1.iter().filter(|s| **s).count();
            assert_eq!(slits, 2, "in to the hole and out again");
            let skin = Skin::new(std::slice::from_ref(&ring), HIGH).faces(1.0);
            let over: f32 = skin
                .iter()
                .map(|f| {
                    let [a, b, c] = f.map(|(p, _)| p.xz());
                    (b - a).perp_dot(c - a).abs() / 2.0
                })
                .sum();
            assert!((over - 0.0032).abs() < 1e-7, "all but the hole: {over}");
            // Level all along the slit, up to the lip at either end of it.
            for (p, _) in skin.iter().flatten() {
                let ends = p.z < 0.0001 || (p.z - 0.02).abs() < 0.0001;
                assert!((p.x - 0.03).abs() > 0.0001 || ends || p.y == 0.0, "{p}");
            }
            let crown = crown(&ring, HIGH);
            for z in [lip(HIGH), 0.02 - lip(HIGH)] {
                let there = |p: &&Vec2| p.distance(Vec2::new(0.03, z)) < 1e-6;
                assert_eq!(crown.iter().filter(there).count(), 2, "{crown:?}");
            }
            // And no cliff down it.
            for ([a, b, c], _) in faces(&sides(std::slice::from_ref(&ring), HIGH, 1.0)) {
                assert!(!on_slit((a + b + c) / 3.0), "{a} {b} {c}");
            }
        }
        // None in an outline without one, and one that lies in the picture is as it is.
        for hook in hooks() {
            assert!(mended(&hook) == (hook.clone(), vec![false; hook.len()]));
            assert_eq!(crown(&hook, 0.0), hook);
            assert_eq!(crown(&hook, HIGH), areas::inset(&hook, lip(HIGH)));
        }
    }

    /// The sides are seen from outside: wound the other way, one looks through them at the picture.
    #[test]
    fn an_areas_sides_face_out_of_it_from_its_lip_to_under_the_picture() {
        for hook in hooks() {
            let area = std::slice::from_ref(&hook);
            let mesh = sides(area, HIGH, 1.0);
            let mut out = 0;
            for ([a, b, c], facing) in faces(&mesh) {
                let middle = (a + b + c) / 3.0;
                let past = middle.xz() + facing.xz().normalize_or_zero() * 0.004;
                out += usize::from(!areas::holds(area, past));
                assert!(facing.xz().length() > 0.3, "none lies flat: {facing}");
            }
            assert_eq!(out, faces(&mesh).len());
            let (low, high) = corners(&mesh)
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
            assert!((high + lip(HIGH)).abs() < 1e-7 && low < -HIGH && low > -HIGH - 0.001);
        }
    }

    /// Where a corner of a map drawn so many times its own size is on the table, no higher for it.
    fn on_table(at: Vec3, scale: f32) -> Vec3 {
        at * Vec3::new(scale, 1.0, scale)
    }

    #[test]
    fn on_a_map_drawn_larger_an_areas_edge_and_its_cliff_are_what_they_were() {
        const SCALE: f32 = 4.0;
        for hook in hooks() {
            let area = std::slice::from_ref(&hook);
            // The outline is as many times larger, and the lip as wide as ever.
            let skin = Skin::new(area, HIGH).faces(SCALE);
            let top = skin
                .iter()
                .flatten()
                .filter(|(p, _)| p.y == 0.0)
                .map(|(p, _)| areas::room(area, p.xz()) * SCALE)
                .fold(f32::MAX, f32::min);
            assert!((top - lip(HIGH)).abs() < 1e-6, "{top}");
            // The crag leans out as far, and faces as it did.
            let reach = |scale: f32| {
                let mesh = sides(area, HIGH, scale);
                let out = corners(&mesh)
                    .into_iter()
                    .filter(|p| !areas::holds(area, p.xz()))
                    .map(|p| areas::room(area, p.xz()) * scale)
                    .fold(0.0, f32::max);
                let ups: Vec<f32> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
                    Some(VertexAttributeValues::Float32x3(n)) => n.iter().map(|n| n[1]).collect(),
                    _ => panic!("normals"),
                };
                (out, ups.len())
            };
            let (one, many) = (reach(1.0), reach(SCALE));
            assert!(
                (one.0 - many.0).abs() < 1e-5 && one.1 == many.1,
                "{one:?} {many:?}"
            );
            // What its normals say in its own metres is square to its faces on the table.
            let mesh = sides(area, HIGH, SCALE);
            let Some(VertexAttributeValues::Float32x3(up)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("normals");
            };
            for (face, up) in corners(&mesh)
                .as_chunks::<3>()
                .0
                .iter()
                .zip(up.as_chunks::<3>().0)
            {
                let [a, b, c] = face.map(|p| on_table(p, SCALE));
                let square = (b - a).cross(c - a).normalize_or_zero();
                let up = Vec3::from_array(up[0]) / Vec3::new(SCALE, 1.0, SCALE);
                assert!(square.dot(up.normalize_or_zero()) > 0.999, "{square} {up}");
            }
        }
    }

    #[test]
    fn a_click_finds_an_areas_sides_from_outside_it() {
        for hook in hooks() {
            let area = std::slice::from_ref(&hook);
            let flat = areas::flat(area, 0.0005);
            let tops = faces(&flat).len();
            let all = faces(&walled(flat, &hook, HIGH));
            assert_eq!(all.len(), tops + 2 * hook.len());
            for ([a, b, c], facing) in &all[tops..] {
                let past = ((a + b + c) / 3.0).xz() + facing.xz() * 0.001;
                assert!(facing.y == 0.0 && !areas::holds(area, past), "{facing}");
            }
        }
    }
}
