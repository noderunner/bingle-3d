//! A board that is a picture, with areas of any outline, as geometry: for a game whose look says
//! `[board] on = "areas"` (`appearance::AreasLook`). The look gives the picture, how large it
//! lies on the table, and for each position of the game an area: its outline on the picture (one
//! polygon or several), and where its pieces stand. No systems here, and no game: `board.rs`
//! lays the picture on a slab, makes each area a mesh a click is found on, and stands the pieces.
//!
//! The outlines are in the picture's own units (the look's `canvas`): x to the right, y towards
//! the first seat, from the picture's far left corner, as a picture's pixels run. On the table
//! that is (x, z), the picture centred on the middle.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::appearance::{AreaLayer, AreasLook};

/// How the picture's units lie on the table: the picture's size in metres, and in its own units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas {
    pub size: Vec2,
    pub units: Vec2,
}

impl Canvas {
    pub fn of(look: &AreasLook) -> Self {
        Canvas {
            size: Vec2::from_array(look.size),
            units: Vec2::from_array(look.canvas),
        }
    }

    /// Where a point of the picture is on the table (x, z).
    pub fn at(&self, [x, y]: [f32; 2]) -> Vec2 {
        (Vec2::new(x, y) / self.units - 0.5) * self.size
    }

    /// A polygon of the picture, on the table.
    pub fn outline(&self, polygon: &[[f32; 2]]) -> Vec<Vec2> {
        polygon.iter().map(|p| self.at(*p)).collect()
    }

    /// The picture's corners on the table, counter-clockwise in (x, z) as `slab.rs` has
    /// outlines: far left, near left, near right, far right.
    pub fn corners(&self) -> [Vec2; 4] {
        let h = self.size / 2.0;
        [
            Vec2::new(-h.x, -h.y),
            Vec2::new(-h.x, h.y),
            Vec2::new(h.x, h.y),
            Vec2::new(h.x, -h.y),
        ]
    }
}

/// Twice a polygon's area, signed: positive when it runs counter-clockwise in its own axes.
fn twice_area(polygon: &[Vec2]) -> f32 {
    let n = polygon.len();
    (0..n)
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % n]))
        .sum()
}

/// How much a polygon covers, whichever way it runs.
pub fn area(polygon: &[Vec2]) -> f32 {
    twice_area(polygon).abs() / 2.0
}

/// What of a polygon is within a rectangle; nothing (no corners) of one that lies apart from it. One that goes
/// out of it and in again is one polygon still, joined along the rectangle's sides by lines with nothing
/// between them.
pub fn within(polygon: &[Vec2], window: Rect) -> Vec<Vec2> {
    // How far within each side of it a place is.
    let sides: [fn(Vec2, Rect) -> f32; 4] = [
        |p, w| p.x - w.min.x,
        |p, w| w.max.x - p.x,
        |p, w| p.y - w.min.y,
        |p, w| w.max.y - p.y,
    ];
    let mut left = polygon.to_vec();
    for inside in sides {
        let mut next = Vec::with_capacity(left.len() + 4);
        for (i, a) in left.iter().enumerate() {
            let b = left[(i + 1) % left.len()];
            let (da, db) = (inside(*a, window), inside(b, window));
            if da >= 0.0 {
                next.push(*a);
            }
            if (da > 0.0) != (db > 0.0) && da != 0.0 && db != 0.0 {
                next.push(a.lerp(b, da / (da - db)));
            }
        }
        left = next;
    }
    if left.len() < 3 { Vec::new() } else { left }
}

/// Whether a polygon holds a point: inside its outline, by how many of its sides a line from
/// the point crosses. A point on a side is in or out by which side it is.
fn polygon_holds(polygon: &[Vec2], p: Vec2) -> bool {
    let n = polygon.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Whether an area holds a point: one of its polygons does. **What a click on the area is**:
/// its mesh (`flat`) covers exactly this.
pub fn holds(polygons: &[Vec<Vec2>], p: Vec2) -> bool {
    polygons.iter().any(|polygon| polygon_holds(polygon, p))
}

/// How far it is from a point to the nearest side of an area's polygons: the room there is
/// round it, for a point inside.
pub fn room(polygons: &[Vec<Vec2>], p: Vec2) -> f32 {
    let to_side = |a: Vec2, b: Vec2| {
        let along =
            ((p - a).dot(b - a) / (b - a).length_squared().max(f32::EPSILON)).clamp(0.0, 1.0);
        p.distance(a + (b - a) * along)
    };
    polygons
        .iter()
        .flat_map(|polygon| {
            let n = polygon.len();
            (0..n).map(move |i| (polygon[i], polygon[(i + 1) % n]))
        })
        .map(|(a, b)| to_side(a, b))
        .fold(f32::INFINITY, f32::min)
}

/// Whether `p` is in the triangle `a`, `b`, `c` (counter-clockwise), its sides too, but not one
/// of its corners: a vertex the outline passes twice is no obstacle to itself.
fn in_triangle(p: Vec2, [a, b, c]: [Vec2; 3]) -> bool {
    if p == a || p == b || p == c {
        return false;
    }
    (b - a).perp_dot(p - a) >= 0.0
        && (c - b).perp_dot(p - b) >= 0.0
        && (a - c).perp_dot(p - c) >= 0.0
}

/// A polygon of any outline cut into triangles, each three of its corners by their place in it
/// (ear clipping): a corner that turns the polygon's own way, with no other corner inside the
/// triangle it makes with its neighbours, is cut off, until three are left. A hollow (concave)
/// outline is cut as it is: no triangle reaches outside it. One that crosses itself has no such
/// cut; what is left when no corner can be cut off is fanned, and the triangles then do not
/// cover what the polygon does (`covered` says so, and the look's problems do). One of more
/// than `MOST_CORNERS` is not cut at all: a look may come from a server, and the cutting takes
/// longer by the square of the corners at the least.
pub fn triangles(polygon: &[Vec2]) -> Vec<[usize; 3]> {
    let n = polygon.len();
    if !(3..=MOST_CORNERS).contains(&n) {
        return Vec::new();
    }
    // Counter-clockwise, whichever way it is written.
    let mut left: Vec<usize> = (0..n).collect();
    if twice_area(polygon) < 0.0 {
        left.reverse();
    }
    let mut out = Vec::with_capacity(n - 2);
    let mut at = 0;
    let mut tried = 0;
    while left.len() > 3 && tried < left.len() {
        let m = left.len();
        let [ia, ib, ic] = [left[(at + m - 1) % m], left[at % m], left[(at + 1) % m]];
        let corner = [polygon[ia], polygon[ib], polygon[ic]];
        let turns = (corner[1] - corner[0]).perp_dot(corner[2] - corner[1]);
        let ear = turns > 0.0
            && !left
                .iter()
                .any(|&k| k != ia && k != ib && k != ic && in_triangle(polygon[k], corner));
        if ear {
            out.push([ia, ib, ic]);
            // On from the corner before it, which may now be one to cut off.
            let cut = at % m;
            left.remove(cut);
            at = if cut == 0 { m - 2 } else { cut - 1 };
            tried = 0;
        } else {
            at = (at + 1) % m;
            tried += 1;
        }
    }
    for i in 1..left.len() - 1 {
        out.push([left[0], left[i], left[i + 1]]);
    }
    out
}

/// The most corners one polygon of an area may have: several times what a traced map's largest
/// has, and few enough to cut in no time.
pub const MOST_CORNERS: usize = 1024;

/// How much the triangles a polygon is cut into cover.
fn covered(polygon: &[Vec2]) -> f32 {
    triangles(polygon)
        .into_iter()
        .map(|[a, b, c]| {
            (polygon[b] - polygon[a])
                .perp_dot(polygon[c] - polygon[a])
                .abs()
                / 2.0
        })
        .sum()
}

/// Whether a polygon is one this client can draw and take a click on: from three corners to
/// `MOST_CORNERS`, covering something, and cut into triangles that cover what it does, as one
/// that does not cross itself is.
pub fn sound(polygon: &[Vec2]) -> bool {
    let whole = area(polygon);
    (3..=MOST_CORNERS).contains(&polygon.len())
        && whole > 0.0
        && (covered(polygon) - whole).abs() <= whole * 1e-3
}

/// An area's polygons as one flat mesh facing up at `height`, the table's (x, z) its x and z:
/// what a click on the area is found on, and what is drawn of it, if anything is.
pub fn flat(polygons: &[Vec<Vec2>], height: f32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for polygon in polygons {
        let first = positions.len() as u32;
        positions.extend(polygon.iter().map(|p| [p.x, height, p.y]));
        for [a, b, c] in triangles(polygon) {
            // Facing up: clockwise in (x, z).
            let turn = (polygon[b] - polygon[a]).perp_dot(polygon[c] - polygon[a]);
            let (b, c) = if turn > 0.0 { (c, b) } else { (b, c) };
            indices.extend([first + a as u32, first + b as u32, first + c as u32]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// Lays a picture once over an area's plate, `outline` being all its polygons on the table: the
/// box round them is the picture, its top edge the far side, its left on the left.
pub fn pictured(mesh: Mesh, outline: &[Vec<Vec2>]) -> Mesh {
    use bevy::mesh::VertexAttributeValues;
    let corners = || outline.iter().flatten().copied();
    let low = corners().reduce(Vec2::min).unwrap_or_default();
    let size = corners().reduce(Vec2::max).unwrap_or_default() - low;
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return mesh;
    };
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .map(|[x, _, z]| ((Vec2::new(*x, *z) - low) / size.max(Vec2::splat(1e-6))).to_array())
        .collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// The picture, flat on the table's middle at `height` and facing up: its top edge along the
/// far side, its left on the left, the whole of it across the canvas.
pub fn picture(canvas: &Canvas, height: f32) -> Mesh {
    sheets(&whole(canvas), height)
}

/// Where all of a picture lies that covers the canvas: its corners on the table, and the part of it
/// that is seen there.
pub fn whole(canvas: &Canvas) -> Vec<([Vec2; 4], Rect)> {
    vec![(canvas.corners(), Rect::new(0.0, 0.0, 1.0, 1.0))]
}

/// Whether such a layer is one picture over all of the canvas, and no signs of a size of their own.
pub fn is_whole(patches: &[([Vec2; 4], Rect)], canvas: &Canvas) -> bool {
    matches!(patches, [(corners, _)] if *corners == canvas.corners())
}

/// Where each part of a layer over the picture (`AreaLayer`) lies, as `whole` has it: all of the canvas, or
/// each of its patches.
pub fn patches(canvas: &Canvas, layer: &AreaLayer) -> Vec<([Vec2; 4], Rect)> {
    let Some(sheet) = layer.sheet.filter(|_| !layer.patches.is_empty()) else {
        return whole(canvas);
    };
    layer
        .patches
        .iter()
        .map(|patch| {
            let [x, y, w, h] = patch.to;
            let corners = [[x, y], [x, y + h], [x + w, y + h], [x + w, y]];
            let [u, v, across, down] = patch.from;
            let from = Vec2::new(u, v) / Vec2::from(sheet);
            let to = Vec2::new(u + across, v + down) / Vec2::from(sheet);
            (
                corners.map(|at| canvas.at(at)),
                Rect::from_corners(from, to),
            )
        })
        .collect()
}

/// What is written and drawn over a picture, each about its own middle as large on the table as ever, on a
/// map drawn so many times its own size (`map_zoom.rs`).
pub fn own_size(patches: &[([Vec2; 4], Rect)], scale: f32) -> Vec<([Vec2; 4], Rect)> {
    let sized = patches.iter().map(|(corners, shows)| {
        let middle = corners.iter().sum::<Vec2>() / 4.0;
        (corners.map(|c| middle + (c - middle) / scale), *shows)
    });
    sized.collect()
}

/// Flat rectangles at `height`, facing up, in one mesh: each by its far left, near left, near
/// right and far right corners, and the part of the texture it shows.
pub fn sheets(all: &[([Vec2; 4], Rect)], height: f32) -> Mesh {
    let corners: Vec<(Vec2, [f32; 2])> = all
        .iter()
        .flat_map(|(at, on)| {
            let (low, high) = (on.min, on.max);
            let uvs = [
                [low.x, low.y],
                [low.x, high.y],
                [high.x, high.y],
                [high.x, low.y],
            ];
            at.iter().copied().zip(uvs)
        })
        .collect();
    let faces = (0..all.len() as u32).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| 4 * i + k));
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        corners
            .iter()
            .map(|(p, _)| [p.x, height, p.y])
            .collect::<Vec<_>>(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; corners.len()])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        corners.iter().map(|(_, uv)| *uv).collect::<Vec<_>>(),
    )
    .with_inserted_indices(Indices::U32(faces.collect()));
    // For a picture with a relief of its own.
    let _ = mesh.generate_tangents();
    mesh
}

/// A polygon drawn in by `by` all round, corner for corner: each corner moved in along the
/// line that halves its angle, as far as keeps it `by` from both its sides, but a sharp corner
/// less, so that none goes farther than `MITRE` times `by`. The band between the two is what a
/// lit area's light is drawn on (`highlight.rs`); where the polygon is narrower than twice
/// `by`, the band's inner sides cross, which light added to light does not show.
pub fn inset(polygon: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = polygon.len();
    // Inwards is to the left of the way round for a counter-clockwise polygon.
    let side = if twice_area(polygon) < 0.0 { -1.0 } else { 1.0 };
    let inward = |a: Vec2, b: Vec2| (b - a).normalize_or_zero().perp() * side;
    (0..n)
        .map(|i| {
            let (prev, here, next) = (polygon[(i + n - 1) % n], polygon[i], polygon[(i + 1) % n]);
            let (before, after) = (inward(prev, here), inward(here, next));
            let towards = before + after;
            here + towards / (1.0 + before.dot(after)).max(1.0 / MITRE) * by
        })
        .collect()
}

/// How far in a sharp corner is drawn, against how far its sides are (`inset`).
const MITRE: f32 = 2.5;

/// Where the positions of the game that the look gives no area are, on the table: round spaces
/// in a row along the picture's far side, `step` apart, clear of it, the row centred. So every
/// position of a game is somewhere, whatever its look leaves out.
pub fn spare(canvas: &Canvas, count: usize, step: f32) -> Vec<Vec2> {
    let z = -canvas.size.y / 2.0 - step * SPARE_OUT;
    (0..count)
        .map(|i| Vec2::new((i as f32 - (count as f32 - 1.0) / 2.0) * step, z))
        .collect()
}

/// How far beyond the picture's far side the spare positions' middles are, in their spacing.
const SPARE_OUT: f32 = 0.75;

/// A made-up picture board, for the tests here, the look's and the board's: a picture 8 by 8
/// lying 0.8 m across, with an area that is concave (`hook`, an L whose notch is nobody's),
/// one of two polygons (`isles`), and one for a position the game does not have (`nowhere`,
/// a plate). The game it is for (`t-map`) has a third position, `shoal`, that it gives no area.
#[cfg(test)]
pub const MADE_UP: &str = r#"
format = 7
games = ["t-map"]

[board]
on = "areas"

[board.areas]
picture = "map"
size = [0.8, 0.8]
canvas = [8, 8]

[board.areas.at.hook]
outline = [[[0, 0], [4, 0], [4, 2], [2, 2], [2, 4], [0, 4]]]
stand = [1, 1]
room = 1

[board.areas.at.isles]
outline = [[[5, 0], [8, 0], [8, 2], [5, 2]], [[6, 3], [8, 3], [8, 5], [6, 5]]]
stand = [6.5, 1]

[board.areas.at.nowhere]
outline = [[[0, 8], [4, 8], [0, 5]]]
stand = [1, 7]
plate = "slate"

[materials.map]
albedo = "textures/cards/back_albedo.jpg"

[materials.slate]
tint = [0.2, 0.2, 0.25]
"#;

/// What makes an area of that a globe hanging over it (`globe.rs`), for a player who asks for it.
#[cfg(test)]
pub const GLOBE: &str = r#"
[board.areas.globe]
at = "nowhere"
label = "Round Nowhere"
model = "models/stone.glb"
material = "slate"
radius = 0.05
over = [6, 4]
high = 0.46
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_is_cut_to_a_window() {
        let window = Rect::new(0.0, 0.0, 4.0, 4.0);
        let at = |all: &[(f32, f32)]| all.iter().map(|p| Vec2::from(*p)).collect::<Vec<_>>();
        let square = at(&[(1.0, 1.0), (3.0, 1.0), (3.0, 3.0), (1.0, 3.0)]);
        assert_eq!(within(&square, window), square, "all of it");
        assert!(within(&at(&[(5.0, 1.0), (7.0, 1.0), (6.0, 3.0)]), window).is_empty());
        let over = within(
            &at(&[(-2.0, 1.0), (6.0, 1.0), (6.0, 3.0), (-2.0, 3.0)]),
            window,
        );
        assert!((area(&over) - 8.0).abs() < 1e-5, "{over:?}");
        assert!(over.iter().all(|p| window.contains(*p)));
        // A hook that leaves it and comes back: both its arms, and nothing between them.
        let hook = at(&[
            (1.0, 0.0),
            (6.0, 0.0),
            (6.0, 4.0),
            (1.0, 4.0),
            (1.0, 3.0),
            (5.0, 3.0),
            (5.0, 1.0),
            (1.0, 1.0),
        ]);
        let arms = within(&hook, window);
        assert!((area(&arms) - 6.0).abs() < 1e-5, "{arms:?}");
        let polygons = [arms];
        assert!(holds(&polygons, Vec2::new(2.0, 0.5)) && holds(&polygons, Vec2::new(2.0, 3.5)));
        assert!(!holds(&polygons, Vec2::new(3.0, 2.0)));
    }
    use bevy::mesh::VertexAttributeValues;

    fn points(list: &[[f32; 2]]) -> Vec<Vec2> {
        list.iter().map(|p| Vec2::from_array(*p)).collect()
    }

    /// An area of the made-up board (`MADE_UP`), in the picture's units: `hook` is concave, an
    /// L with a notch in its near right; `isles` is two polygons; `nowhere`, here `plain`, a
    /// triangle written the other way round.
    fn made_up(id: &str) -> Vec<Vec<Vec2>> {
        let look = crate::appearance::Appearance::parse(MADE_UP).unwrap();
        look.board.areas().unwrap().at[id]
            .outline
            .iter()
            .map(|polygon| points(polygon))
            .collect()
    }

    fn hook() -> Vec<Vec<Vec2>> {
        made_up("hook")
    }

    fn isles() -> Vec<Vec<Vec2>> {
        made_up("isles")
    }

    fn plain() -> Vec<Vec<Vec2>> {
        made_up("nowhere")
    }

    #[test]
    fn a_picture_of_an_area_is_laid_once_over_all_of_its_outline() {
        use bevy::mesh::VertexAttributeValues;
        let square = |x: f32| {
            [(0.0, 0.0), (1.0, 0.0), (1.0, 2.0), (0.0, 2.0)].map(|(a, z)| Vec2::new(x + a, z - 1.0))
        };
        // Two parts, a gap between them: one picture across both.
        let outline = vec![square(1.0).to_vec(), square(4.0).to_vec()];
        let of = |part: usize| -> Vec<([f32; 3], [f32; 2])> {
            let mesh = pictured(flat(&outline[part..=part], 0.01), &outline);
            let Some(VertexAttributeValues::Float32x3(at)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("no positions");
            };
            let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("no uvs");
            };
            at.iter().copied().zip(uv.iter().copied()).collect()
        };
        for ([x, _, z], [u, v]) in of(0).into_iter().chain(of(1)) {
            assert!((u - (x - 1.0) / 4.0).abs() < 1e-5 && (v - (z + 1.0) / 2.0).abs() < 1e-5);
        }
    }

    #[test]
    fn an_area_holds_the_points_inside_its_outline_and_no_others() {
        let (hook, isles, plain) = (hook(), isles(), plain());
        let which = |x: f32, y: f32| {
            let p = Vec2::new(x, y);
            [("hook", &hook), ("isles", &isles), ("plain", &plain)]
                .into_iter()
                .filter(|(_, area)| holds(area, p))
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
        };
        // Both arms of the hook, and its corner.
        assert_eq!(which(3.0, 1.0), ["hook"]);
        assert_eq!(which(1.0, 3.0), ["hook"]);
        assert_eq!(which(1.0, 1.0), ["hook"]);
        // Its notch is inside the box round it, and outside it: nobody's.
        assert!(which(3.0, 3.0).is_empty());
        // Either polygon of an area of two, and not the water between them.
        assert_eq!(which(6.0, 1.0), ["isles"]);
        assert_eq!(which(7.0, 4.0), ["isles"]);
        assert!(which(7.0, 2.5).is_empty());
        assert!(which(5.5, 4.0).is_empty());
        // A polygon written clockwise holds what it holds.
        assert_eq!(which(1.0, 7.0), ["plain"]);
        assert!(which(3.0, 6.0).is_empty());
        // Off the picture.
        assert!(which(-1.0, 1.0).is_empty());
    }

    /// The triangles of a mesh, on the table.
    fn mesh_triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("indices");
        };
        indices
            .chunks(3)
            .map(|t| [0, 1, 2].map(|k| Vec3::from_array(positions[t[k] as usize])))
            .collect()
    }

    fn on_mesh(mesh: &Mesh, p: Vec2) -> bool {
        mesh_triangles(mesh).iter().any(|[a, b, c]| {
            let (a, b, c) = (a.xz(), b.xz(), c.xz());
            let turns = [(a, b), (b, c), (c, a)].map(|(u, v)| (v - u).perp_dot(p - u));
            turns.iter().all(|t| *t <= 0.0) || turns.iter().all(|t| *t >= 0.0)
        })
    }

    #[test]
    fn an_areas_mesh_covers_what_its_polygons_do_and_faces_up() {
        for (name, polygons) in [("hook", hook()), ("isles", isles()), ("plain", plain())] {
            let mesh = flat(&polygons, 0.03);
            let triangles = mesh_triangles(&mesh);
            // As much as the polygons, with no triangle over another: nothing outside them.
            let whole: f32 = polygons.iter().map(|p| area(p)).sum();
            let drawn: f32 = triangles
                .iter()
                .map(|[a, b, c]| (*b - *a).cross(*c - *a).length() / 2.0)
                .sum();
            assert!((drawn - whole).abs() < 1e-4, "{name}: {drawn} of {whole}");
            for [a, b, c] in &triangles {
                assert!((*b - *a).cross(*c - *a).y > 0.0, "{name}: faces up");
                assert!([a, b, c].iter().all(|p| p.y == 0.03), "{name}: flat");
            }
            // A point is on the mesh exactly where the area holds it, a grid of them over the
            // picture, off every side.
            for i in 0..32 {
                for j in 0..32 {
                    let p = Vec2::new(i as f32, j as f32) * 0.25 + 0.125;
                    assert_eq!(on_mesh(&mesh, p), holds(&polygons, p), "{name} at {p}");
                }
            }
        }
    }

    #[test]
    fn an_outline_with_many_hollows_is_cut_without_reaching_outside_it() {
        // A comb: teeth towards the player, the gaps between them outside it.
        let mut comb = vec![Vec2::new(0.0, 0.0), Vec2::new(0.0, 4.0)];
        for tooth in 0..5 {
            let x = tooth as f32 * 2.0;
            comb.extend([
                Vec2::new(x + 1.0, 4.0),
                Vec2::new(x + 1.0, 1.0),
                Vec2::new(x + 2.0, 1.0),
                Vec2::new(x + 2.0, 4.0),
            ]);
        }
        comb.extend([Vec2::new(11.0, 4.0), Vec2::new(11.0, 0.0)]);
        assert!(sound(&comb));
        let cut = triangles(&comb);
        assert_eq!(cut.len(), comb.len() - 2);
        let mesh = flat(std::slice::from_ref(&comb), 0.0);
        for i in 0..48 {
            for j in 0..20 {
                let p = Vec2::new(i as f32, j as f32) * 0.25 + 0.1;
                assert_eq!(
                    on_mesh(&mesh, p),
                    holds(std::slice::from_ref(&comb), p),
                    "{p}"
                );
            }
        }
    }

    #[test]
    fn an_outline_that_crosses_itself_or_covers_nothing_is_not_sound() {
        // A bow tie: its sides cross in the middle.
        let bow = points(&[[0.0, 0.0], [4.0, 4.0], [4.0, 0.0], [0.0, 4.0]]);
        assert!(!sound(&bow));
        // One whose two halves are not alike, so that it covers something on balance.
        let lopsided = points(&[[0.0, 0.0], [4.0, 4.0], [4.0, 0.0], [0.0, 2.0]]);
        assert!(area(&lopsided) > 0.0 && !sound(&lopsided));
        assert!(!sound(&points(&[[0.0, 0.0], [4.0, 0.0]])));
        assert!(!sound(&points(&[[0.0, 0.0], [2.0, 0.0], [4.0, 0.0]])));
        // And never takes long, or forever, to say so.
        let _ = flat(&[bow], 0.0);
        // A circle of as many corners as a polygon may have is cut; of one more, it is not.
        let round = |n: usize| -> Vec<Vec2> {
            (0..n)
                .map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / n as f32) * 100.0)
                .collect()
        };
        assert!(sound(&round(MOST_CORNERS)));
        assert_eq!(triangles(&round(MOST_CORNERS)).len(), MOST_CORNERS - 2);
        assert!(!sound(&round(MOST_CORNERS + 1)));
        assert!(triangles(&round(MOST_CORNERS + 1)).is_empty());
        for area in [hook(), isles(), plain()] {
            assert!(area.iter().all(|p| sound(p)));
        }
    }

    #[test]
    fn a_layers_patches_lie_where_they_say_each_with_its_part_of_the_sheet() {
        let canvas = Canvas {
            size: Vec2::new(1.0, 0.5),
            units: Vec2::new(200.0, 100.0),
        };
        let patch = |from, to| crate::appearance::LayerPatch { from, to };
        let mut layer = AreaLayer {
            sheet: Some([40.0, 20.0]),
            patches: vec![
                patch([0.0, 0.0, 10.0, 5.0], [0.0, 0.0, 20.0, 10.0]),
                patch([20.0, 10.0, 20.0, 10.0], [100.0, 50.0, 100.0, 50.0]),
            ],
            ..default()
        };
        let read = |mesh: &Mesh| {
            let Some(VertexAttributeValues::Float32x3(at)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("texture coordinates");
            };
            (at.clone(), uv.clone())
        };
        let mesh = sheets(&patches(&canvas, &layer), 0.01);
        let (at, uv) = read(&mesh);
        assert_eq!((at.len(), mesh.indices().unwrap().len()), (8, 12));
        // The first's far left is the picture's; the second's near right too.
        assert_eq!((at[0], uv[0]), ([-0.5, 0.01, -0.25], [0.0, 0.0]));
        assert_eq!((at[2], uv[2]), ([-0.4, 0.01, -0.2], [0.25, 0.25]));
        assert_eq!((at[4], uv[4]), ([0.0, 0.01, 0.0], [0.5, 0.5]));
        assert_eq!((at[6], uv[6]), ([0.5, 0.01, 0.25], [1.0, 1.0]));
        assert!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
        // Without any, it is the whole picture.
        layer.patches.clear();
        layer.sheet = None;
        assert_eq!(
            read(&sheets(&patches(&canvas, &layer), 0.01)),
            read(&picture(&canvas, 0.01))
        );
    }

    #[test]
    fn the_picture_lies_on_the_table_as_it_is_seen_from_the_first_seat() {
        let canvas = Canvas {
            size: Vec2::new(0.4, 0.2),
            units: Vec2::new(8.0, 4.0),
        };
        // Its far left corner, its middle, and its near right corner.
        assert_eq!(canvas.at([0.0, 0.0]), Vec2::new(-0.2, -0.1));
        assert_eq!(canvas.at([4.0, 2.0]), Vec2::ZERO);
        assert_eq!(canvas.at([8.0, 4.0]), Vec2::new(0.2, 0.1));
        let mesh = picture(&canvas, 0.03);
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("texture coordinates");
        };
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        // Each corner shows the picture's own corner there: left on the left, top at the far
        // side.
        for (p, uv) in positions.iter().zip(uvs) {
            assert_eq!(uv[0], if p[0] < 0.0 { 0.0 } else { 1.0 });
            assert_eq!(uv[1], if p[2] < 0.0 { 0.0 } else { 1.0 });
            assert_eq!(p[1], 0.03);
        }
        for [a, b, c] in mesh_triangles(&mesh) {
            assert!((b - a).cross(c - a).y > 0.0, "faces up");
        }
    }

    #[test]
    fn an_outline_drawn_in_stays_inside_it_whichever_way_it_runs() {
        let hook = hook().remove(0);
        let mut back = hook.clone();
        back.reverse();
        for polygon in [hook, back] {
            let inner = inset(&polygon, 0.25);
            assert_eq!(inner.len(), polygon.len());
            for (p, q) in polygon.iter().zip(&inner) {
                assert!(holds(std::slice::from_ref(&polygon), *q), "{q} of {p}");
                // A square corner's is as far from both its sides: 0.25 each way.
                assert!(
                    ((*q - *p).abs() - Vec2::splat(0.25)).length() < 1e-5,
                    "{q} of {p}"
                );
            }
        }
        // A sharp corner is not drawn in without end.
        let spike = points(&[[0.0, 0.0], [10.0, 0.2], [0.0, 0.4]]);
        let inner = inset(&spike, 0.1);
        assert!(inner[1].distance(spike[1]) <= 0.25 + 1e-5);
    }

    #[test]
    fn the_room_round_a_point_is_how_far_its_areas_nearest_side_is() {
        let hook = hook();
        // In the hook's corner, a unit from its two outer sides and from its notch's corner.
        assert!((room(&hook, Vec2::new(1.0, 1.0)) - 1.0).abs() < 1e-6);
        // Nearer the notch's corner than any side.
        let near = room(&hook, Vec2::new(1.5, 1.5));
        assert!((near - 0.5_f32.hypot(0.5)).abs() < 1e-6, "{near}");
        // Of two polygons, the nearest side of either.
        assert!((room(&isles(), Vec2::new(7.0, 1.5)) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn positions_with_no_area_are_in_a_row_beyond_the_pictures_far_side() {
        let canvas = Canvas {
            size: Vec2::new(0.4, 0.2),
            units: Vec2::new(8.0, 4.0),
        };
        assert!(spare(&canvas, 0, 0.028).is_empty());
        let row = spare(&canvas, 3, 0.028);
        assert_eq!(row.len(), 3);
        // Beyond the far side by more than a round space's reach, a step apart, centred.
        for at in &row {
            assert!(at.y < -0.1 - 0.028 * 0.3);
        }
        assert!((row[1].x - row[0].x - 0.028).abs() < 1e-6);
        assert!((row[0].x + row[2].x).abs() < 1e-6 && row[1].x.abs() < 1e-6);
    }
}
