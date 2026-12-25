//! A mesh of the map's ground cut off at the edges of the window it is seen in, whatever it is made of:
//! its triangles, and all that its vertices say, so that it is drawn (its depth and its shadow too), and
//! picked, as before where it is left. What is solid ([`Solid`]) is closed where it is cut, else one would
//! look into it. Geometry, with no systems and no game in it.

use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

/// How near a side of the window something lies on it, in metres of the map.
const ON: f32 = 1e-6;

/// A block of the ground: these outlines (x, z in the mesh's own space) from `foot` up to `top`, its edge
/// up there rounded off by a lip so wide.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Solid {
    pub outlines: Vec<Vec<Vec2>>,
    pub top: f32,
    pub foot: f32,
    pub lip: f32,
}

/// What is left of a mesh in a window.
#[derive(Debug)]
pub enum Left {
    /// All of it.
    Whole,
    /// This much; a triangle too small to see where that is none of it.
    Part(Box<Mesh>),
}

/// How far within each side of a window (left, right, far, near) a place is.
fn within(window: Rect, at: Vec2) -> [f32; 4] {
    [
        at.x - window.min.x,
        window.max.x - at.x,
        at.y - window.min.y,
        window.max.y - at.y,
    ]
}

/// The rectangle a mesh takes, seen from above, in the space `to_map` leads to; none for one that cannot
/// be cut: with no triangles, or none to be read.
pub fn bounds(mesh: &Mesh, to_map: &Affine3A) -> Option<Rect> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let Ok(Some(VertexAttributeValues::Float32x3(at))) =
        mesh.try_attribute_option(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let mut places = at
        .iter()
        .map(|p| to_map.transform_point3(Vec3::from_array(*p)).xz());
    let first = Rect::from_center_half_size(places.next()?, Vec2::ZERO);
    Some(places.fold(first, |r, p| r.union_point(p)))
}

/// Where a corner of what is left is in the triangle it is of: a share of each of its corners.
type Share = Vec3;

/// A triangle cut to what lies within every side: a polygon, by its corners' shares. `inside` says how
/// far within each side each of the triangle's corners is.
fn clip(inside: &[[f32; 4]; 3]) -> Vec<Share> {
    let far = |share: Share, side: usize| {
        share.x * inside[0][side] + share.y * inside[1][side] + share.z * inside[2][side]
    };
    let mut left = vec![Vec3::X, Vec3::Y, Vec3::Z];
    for side in 0..4 {
        let mut next = Vec::with_capacity(left.len() + 1);
        for (i, a) in left.iter().enumerate() {
            let b = left[(i + 1) % left.len()];
            let (da, db) = (far(*a, side), far(b, side));
            if da >= 0.0 {
                next.push(*a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                next.push(a.lerp(b, da / (da - db)));
            }
        }
        left = next;
        if left.len() < 3 {
            return Vec::new();
        }
    }
    left
}

/// A vertex of what is left: one there was, or one between three.
enum Vertex {
    Was(u32),
    Between([u32; 3], Share),
}

/// The values of what is left, from those there were, `more` nothings after them for what is put in. None
/// for a kind of value this does not mix (none of the ground's sheets has one).
fn mixed(
    values: &VertexAttributeValues,
    vertices: &[Vertex],
    more: usize,
) -> Option<VertexAttributeValues> {
    fn of<const N: usize>(from: &[[f32; N]], vertices: &[Vertex], more: usize) -> Vec<[f32; N]> {
        vertices
            .iter()
            .map(|v| match v {
                Vertex::Was(i) => from[*i as usize],
                Vertex::Between(of, share) => std::array::from_fn(|k| {
                    (0..3).map(|c| from[of[c] as usize][k] * share[c]).sum()
                }),
            })
            .chain(std::iter::repeat_n([0.0; N], more))
            .collect()
    }
    use VertexAttributeValues::{Float32, Float32x2, Float32x3, Float32x4};
    Some(match values {
        Float32(from) => {
            let from: Vec<[f32; 1]> = from.iter().map(|v| [*v]).collect();
            Float32(of(&from, vertices, more).into_iter().flatten().collect())
        }
        Float32x2(from) => Float32x2(of(from, vertices, more)),
        Float32x3(from) => Float32x3(of(from, vertices, more)),
        Float32x4(from) => Float32x4(of(from, vertices, more)),
        _ => return None,
    })
}

/// A corner of a face that closes a block: where it is, which way it faces, its texture's place there in
/// metres, and which way that goes.
struct Close {
    at: Vec3,
    out: Vec3,
    uv: Vec2,
    along: Vec3,
}

/// The faces, a triangle for each three corners, that close a block where the window's sides cut it: the
/// window as the block's own space has it, and where the sides cut its mesh (`cuts`: which side, and from
/// where to where), which leans out from under its lip. On a map drawn `scale` times its own size the lip is
/// as wide on the table as ever.
fn closed(solid: &Solid, window: Rect, cuts: &[(usize, Vec3, Vec3)], scale: f32) -> Vec<Close> {
    let mut out = Vec::new();
    // Each side: where it is on its own axis, the ends it runs between on the other, and which way is out.
    let sides = [
        (0, window.min.x, (window.min.y, window.max.y), Vec3::NEG_X),
        (0, window.max.x, (window.min.y, window.max.y), Vec3::X),
        (1, window.min.y, (window.min.x, window.max.x), Vec3::NEG_Z),
        (1, window.max.y, (window.min.x, window.max.x), Vec3::Z),
    ];
    for (side, (axis, at, (from, to), faces)) in sides.into_iter().enumerate() {
        let other = 1 - axis;
        let along = if axis == 0 { Vec3::Z } else { Vec3::X };
        let place = |t: f32, y: f32| match axis {
            0 => Vec3::new(at, y, t),
            _ => Vec3::new(t, y, at),
        };
        let mut face = |corners: [(f32, f32); 3]| {
            let [a, b, c] = corners.map(|(t, y)| place(t, y));
            let way = (b - a).cross(c - a).dot(faces);
            if way.abs() < 1e-12 {
                return;
            }
            let round = if way > 0.0 { [a, b, c] } else { [a, c, b] };
            out.extend(round.map(|p| Close {
                at: p,
                out: faces,
                uv: Vec2::new(p.dot(along), -p.y),
                along,
            }));
        };
        // Just within, so that an outline that runs along the side is cut by it once.
        let line = at - faces[if axis == 0 { 0 } else { 2 }] * ON;
        for outline in &solid.outlines {
            // Where the outline crosses it, and how far in from there its lip goes.
            let mut crossed: Vec<(f32, f32)> = (0..outline.len())
                .filter_map(|i| {
                    let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                    if (a[axis] >= line) == (b[axis] >= line) {
                        return None;
                    }
                    let t = (line - a[axis]) / (b[axis] - a[axis]);
                    let slant = (b - a).normalize_or_zero()[axis].abs().max(0.25);
                    Some((
                        a[other] + (b[other] - a[other]) * t,
                        solid.lip / slant / scale,
                    ))
                })
                .collect();
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
            // What of its own mesh leans out past the outline there.
            for (_, a, b) in cuts.iter().filter(|(of, ..)| *of == side) {
                let on = |p: &Vec3| (p.dot(along), p.y);
                let (a, b) = (on(a), on(b));
                let near = crossed.iter().map(|c| c.0).min_by(|p, q| {
                    let far = |t: &f32| (t - a.0).abs() + (t - b.0).abs();
                    far(p).total_cmp(&far(q))
                });
                if let Some(t) = near.map(|t| t.clamp(from, to)) {
                    face([a, b, (t, b.1)]);
                    face([a, (t, b.1), (t, a.1)]);
                }
            }
            for &[(a, lip_a), (b, lip_b)] in crossed.as_chunks::<2>().0 {
                if b <= from || a >= to {
                    continue;
                }
                let (lip_a, a) = if a < from { (0.0, from) } else { (lip_a, a) };
                let (lip_b, b) = if b > to { (0.0, to) } else { (lip_b, b) };
                let room = (b - a) / 2.0;
                let (top_a, top_b) = (a + lip_a.min(room), b - lip_b.min(room));
                let under = solid.top - solid.lip;
                face([(a, solid.foot), (b, solid.foot), (b, under)]);
                face([(a, solid.foot), (b, under), (a, under)]);
                face([(a, under), (b, under), (top_b, solid.top)]);
                face([(a, under), (top_b, solid.top), (top_a, solid.top)]);
            }
        }
    }
    out
}

/// Nothing of a mesh, and still one with all that its material reads, so that it is drawn as the other was.
pub fn nothing(mesh: &Mesh) -> Option<Mesh> {
    let mut none = Mesh::new(PrimitiveTopology::TriangleList, mesh.asset_usage);
    for (attribute, values) in mesh.attributes() {
        none.insert_attribute(*attribute, mixed(values, &[Vertex::Was(0)], 0)?);
    }
    none.insert_indices(Indices::U32(vec![0, 0, 0]));
    Some(none)
}

/// What is left of a mesh in a window of the map, `to_map` leading from its own space to the map's; closed
/// where it is cut, where it is `solid`, the map being drawn `scale` times its own size. None for one that
/// cannot be cut ([`bounds`]).
pub fn cut(
    mesh: &Mesh,
    to_map: &Affine3A,
    window: Rect,
    solid: Option<&Solid>,
    scale: f32,
) -> Option<Left> {
    let all = bounds(mesh, to_map)?;
    if window.contains(all.min) && window.contains(all.max) {
        return Some(Left::Whole);
    }
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let inside: Vec<[f32; 4]> = at
        .iter()
        .map(|p| within(window, to_map.transform_point3(Vec3::from_array(*p)).xz()))
        .collect();
    let corners: Vec<u32> = match mesh.indices() {
        Some(Indices::U16(of)) => of.iter().map(|i| u32::from(*i)).collect(),
        Some(Indices::U32(of)) => of.clone(),
        None => (0..at.len() as u32).collect(),
    };
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut cuts: Vec<(usize, Vec3, Vec3)> = Vec::new();
    // Where each vertex there was is among those left.
    let mut kept: Vec<Option<u32>> = vec![None; at.len()];
    for of in corners.as_chunks::<3>().0 {
        let far = of.map(|i| inside[i as usize]);
        if (0..4).any(|side| far.iter().all(|f| f[side] <= 0.0)) {
            continue;
        }
        if far.iter().flatten().all(|f| *f >= 0.0) {
            indices.extend(of.map(|i| {
                *kept[i as usize].get_or_insert_with(|| {
                    vertices.push(Vertex::Was(i));
                    vertices.len() as u32 - 1
                })
            }));
            continue;
        }
        let left = clip(&far);
        if left.len() < 3 {
            continue;
        }
        let first = vertices.len() as u32;
        if solid.is_some() {
            let place = |share: Share| {
                (0..3)
                    .map(|c| Vec3::from_array(at[of[c] as usize]) * share[c])
                    .sum::<Vec3>()
            };
            for (i, a) in left.iter().enumerate() {
                let b = left[(i + 1) % left.len()];
                let from = |s: Share, side: usize| -> f32 {
                    far.iter()
                        .zip(s.to_array())
                        .map(|(far, part)| far[side] * part)
                        .sum()
                };
                cuts.extend(
                    (0..4)
                        .filter(|side| [*a, b].iter().all(|s| from(*s, *side).abs() < ON))
                        .map(|side| (side, place(*a), place(b))),
                );
            }
        }
        vertices.extend(left.iter().map(|share| Vertex::Between(*of, *share)));
        indices.extend(
            (1..left.len() as u32 - 1).flat_map(|i| [0, i, i + 1].map(|corner| first + corner)),
        );
    }
    let close = solid.map_or_else(Vec::new, |solid| {
        let to_mesh = to_map.inverse();
        let corner = |p: Vec2| to_mesh.transform_point3(Vec3::new(p.x, 0.0, p.y)).xz();
        let own = Rect::from_corners(corner(window.min), corner(window.max));
        closed(solid, own, &cuts, scale)
    });
    let first = vertices.len() as u32;
    indices.extend(first..first + close.len() as u32);
    if indices.is_empty() {
        // Nothing to see, and still a mesh with all that its material reads.
        vertices.push(Vertex::Was(corners.first().copied()?));
        indices.extend([0, 0, 0]);
    }
    let mut left = Mesh::new(PrimitiveTopology::TriangleList, mesh.asset_usage);
    for (attribute, values) in mesh.attributes() {
        let mut values = mixed(values, &vertices, close.len())?;
        let new = first as usize;
        match &mut values {
            VertexAttributeValues::Float32x3(to) if attribute.id == Mesh::ATTRIBUTE_POSITION.id => {
                to.iter_mut()
                    .skip(new)
                    .zip(&close)
                    .for_each(|(v, c)| *v = c.at.to_array());
            }
            VertexAttributeValues::Float32x3(to) if attribute.id == Mesh::ATTRIBUTE_NORMAL.id => {
                to.iter_mut()
                    .skip(new)
                    .zip(&close)
                    .for_each(|(v, c)| *v = c.out.to_array());
            }
            VertexAttributeValues::Float32x2(to) if attribute.id == Mesh::ATTRIBUTE_UV_0.id => {
                to.iter_mut()
                    .skip(new)
                    .zip(&close)
                    .for_each(|(v, c)| *v = c.uv.to_array());
            }
            VertexAttributeValues::Float32x4(to) if attribute.id == Mesh::ATTRIBUTE_TANGENT.id => {
                let along = |c: &Close| c.along.extend(1.0).to_array();
                to.iter_mut()
                    .skip(new)
                    .zip(&close)
                    .for_each(|(v, c)| *v = along(c));
            }
            _ => {}
        }
        left.insert_attribute(*attribute, values);
    }
    left.insert_indices(Indices::U32(indices));
    Some(Left::Part(Box::new(left)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{areas, relief};

    fn window() -> Rect {
        Rect::from_corners(Vec2::new(-0.1, -0.05), Vec2::new(0.1, 0.05))
    }

    fn part(mesh: &Mesh, to_map: Affine3A, solid: Option<&Solid>) -> Mesh {
        match cut(mesh, &to_map, window(), solid, 1.0) {
            Some(Left::Part(mesh)) => *mesh,
            other => panic!("it is cut: {other:?}"),
        }
    }

    fn places(mesh: &Mesh) -> Vec<Vec3> {
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("places");
        };
        at.iter().map(|p| Vec3::from_array(*p)).collect()
    }

    /// Each triangle's corners.
    fn triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let at = places(mesh);
        let Some(Indices::U32(of)) = mesh.indices() else {
            panic!("indices");
        };
        of.as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| at[i as usize]))
            .collect()
    }

    /// Its area seen from above.
    fn covers(mesh: &Mesh) -> f32 {
        triangles(mesh)
            .iter()
            .map(|[a, b, c]| (*b - *a).cross(*c - *a).y / 2.0)
            .sum()
    }

    fn square(half: f32) -> Vec<Vec2> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| Vec2::new(x, z) * half)
            .to_vec()
    }

    #[test]
    fn a_sheet_is_cut_at_the_windows_sides_and_shows_there_what_it_did() {
        let sheet = Mesh::from(Plane3d::new(Vec3::Y, Vec2::splat(0.2)));
        let left = part(&sheet, Affine3A::IDENTITY, None);
        assert!(
            (covers(&left) - 0.2 * 0.1).abs() < 1e-6,
            "all of the window"
        );
        for p in places(&left) {
            assert!(window().inflate(1e-6).contains(p.xz()), "{p}");
        }
        // Its texture lies where it lay: 0 to 1 across the whole sheet.
        let Some(VertexAttributeValues::Float32x2(uvs)) = left.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("its texture's places");
        };
        for (p, uv) in places(&left).iter().zip(uvs) {
            let was = p.xz() / 0.4 + 0.5;
            assert!(was.distance(Vec2::from_array(*uv)) < 1e-5, "{p} {uv:?}");
        }
        assert!(left.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
    }

    #[test]
    fn what_lies_within_stays_as_it_is_and_what_lies_without_is_not_seen() {
        let sheet = Mesh::from(Plane3d::new(Vec3::Y, Vec2::splat(0.01)));
        assert!(matches!(
            cut(&sheet, &Affine3A::IDENTITY, window(), None, 1.0),
            Some(Left::Whole)
        ));
        // Where it lies is said by what it hangs from too.
        let off = Affine3A::from_translation(Vec3::new(0.3, 0.02, 0.0));
        let left = part(&sheet, off, None);
        assert_eq!(covers(&left), 0.0);
        assert_eq!(triangles(&left).len(), 1, "a mesh still, of nothing");
        let half = Affine3A::from_translation(Vec3::new(0.1, 0.02, 0.0));
        assert!((covers(&part(&sheet, half, None)) - 0.02 * 0.01).abs() < 1e-7);
    }

    /// Whether every ray that goes into a mesh at the window's sides comes on a face of it, by the area of
    /// its faces on each side.
    fn on_side(mesh: &Mesh, x: f32) -> f32 {
        triangles(mesh)
            .iter()
            .filter(|t| t.iter().all(|p| (p.x - x).abs() < 1e-5))
            .map(|[a, b, c]| (*b - *a).cross(*c - *a).x / 2.0)
            .sum()
    }

    #[test]
    fn a_block_is_closed_where_it_is_cut() {
        let high = 0.01;
        // One larger than the window, and one half in it.
        let outline = square(0.3);
        let click = relief::walled(
            areas::flat(std::slice::from_ref(&outline), 0.0),
            &outline,
            high,
        );
        let solid = Solid {
            outlines: vec![outline],
            top: 0.0,
            foot: -high,
            lip: 0.0,
        };
        let left = part(&click, Affine3A::IDENTITY, Some(&solid));
        assert!((covers(&left) - 0.02).abs() < 1e-6);
        assert!((on_side(&left, 0.1) - 0.1 * high).abs() < 1e-6, "faces out");
        assert!(
            (on_side(&left, -0.1) + 0.1 * high).abs() < 1e-6,
            "faces out"
        );

        let outline: Vec<Vec2> = square(0.02).iter().map(|p| *p + Vec2::X * 0.1).collect();
        let solid = Solid {
            outlines: vec![outline.clone()],
            ..solid
        };
        let click = relief::walled(
            areas::flat(std::slice::from_ref(&outline), 0.0),
            &outline,
            high,
        );
        let left = part(&click, Affine3A::IDENTITY, Some(&solid));
        assert!((on_side(&left, 0.1) - 0.04 * high).abs() < 1e-6);
        assert_eq!(on_side(&left, -0.1), 0.0, "it does not reach the other");
    }

    #[test]
    fn a_crag_is_closed_out_to_where_it_leans() {
        let high = 0.01;
        let outline: Vec<Vec2> = square(0.02).iter().map(|p| *p + Vec2::X * 0.1).collect();
        let crag = relief::sides(std::slice::from_ref(&outline), high, 1.0);
        let solid = Solid {
            outlines: vec![outline],
            top: 0.0,
            foot: -high,
            lip: relief::lip(high),
        };
        let left = part(&crag, Affine3A::IDENTITY, Some(&solid));
        let face = on_side(&left, 0.1);
        let straight = 0.04 * high;
        assert!(face > 1.02 * straight, "{face} is more than {straight}");
        assert!(face < 1.5 * straight, "{face}");
        // Nothing the pipeline reads is missing from what was put in.
        let many = left.count_vertices();
        for (_, values) in left.attributes() {
            assert_eq!(values.len(), many);
        }
        assert!(left.contains_attribute(Mesh::ATTRIBUTE_TANGENT));
    }

    #[test]
    fn what_has_no_triangles_is_left_alone() {
        let line = Mesh::from(Segment3d::new(Vec3::ZERO, Vec3::X));
        assert!(cut(&line, &Affine3A::IDENTITY, window(), None, 1.0).is_none());
    }
}
