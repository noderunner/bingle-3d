//! A picture board's areas at heights of their own (`[board.areas.relief]`, format 86): each that the
//! look gives one is a block standing on the picture, its top the picture's own part of it (and of what
//! is printed over the picture), its edge rounded off by a lip the picture's line between areas runs
//! down, and its sides a crag of the look's material, facet by facet. An area with no height lies in the
//! picture, the lowest there is.
//!
//! This is geometry with no systems and no game in it, but for the last part: **while a scene covers
//! the board** (a mire, a masque: [`sunk`]) its areas sink into the picture, and all that stands on
//! them with them, since a scene lays its water or its boards flat over it; and rise again as it ends.

use std::collections::HashSet;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::areas;
use crate::board::Heights;
use crate::breach::Shaken;
use crate::play::Spot;
use crate::sea::{Element, Rising, chance, smooth};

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

/// A triangle of an area's top or its lip: where each corner is (its height from the top), and which way
/// it faces.
type Face = [(Vec3, Vec3); 3];

/// The lip of an area so high: how far in from its outline its top begins.
pub fn lip(height: f32) -> f32 {
    LIP.min(LIP_SHARE * height)
}

/// What the picture is drawn on of areas raised so high, from the height of their top: that top, drawn
/// in from the outline, and the lip round it.
pub fn skin(polygons: &[Vec<Vec2>], height: f32) -> Vec<Face> {
    let lip = lip(height);
    let mut out = Vec::new();
    for polygon in polygons {
        let top = areas::inset(polygon, lip);
        let flat = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
        // Cut as the outline itself is: a corner of the top is never far from the outline's.
        for t in areas::triangles(polygon) {
            let [a, b, c] = t.map(|i| (flat(top[i]), Vec3::Y));
            out.push(upward([a, b, c]));
        }
        let n = polygon.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let edge = |i: usize| flat(polygon[i]) - Vec3::Y * lip;
            let out_of = |i: usize| {
                let away = flat(polygon[i]) - flat(top[i]);
                (away.normalize_or_zero() + Vec3::Y).normalize_or(Vec3::Y)
            };
            let (a, b) = ((flat(top[i]), out_of(i)), (flat(top[j]), out_of(j)));
            let (c, d) = ((edge(j), out_of(j)), (edge(i), out_of(i)));
            out.push(upward([a, b, c]));
            out.push(upward([a, c, d]));
        }
    }
    out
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
/// the outline and down it.
pub fn sides(polygons: &[Vec<Vec2>], height: f32) -> Mesh {
    let lip = lip(height);
    let (mut at, mut up, mut uvs) = (vec![], vec![], vec![]);
    for polygon in polygons {
        let n = polygon.len();
        let side = if turned(polygon) { -1.0 } else { 1.0 };
        // Out from the area at each corner, as far as a side of it moves by one.
        let out_of: Vec<Vec2> = areas::inset(polygon, 1.0)
            .iter()
            .zip(polygon)
            .map(|(to, from)| *from - *to)
            .collect();
        let down = height - lip;
        let ring = |i: usize, part: f32, lean: f32, salt: u32| {
            let own = 1.0 + CRAGGY * (2.0 * chance(i as u32 * 7 + salt) - 1.0);
            let p = polygon[i] + out_of[i] * lean * down * own;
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
            let far = polygon[i].distance(polygon[j]);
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
                    let facing = (face[1] - face[0])
                        .cross(face[2] - face[0])
                        .normalize_or(Vec3::Y);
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

// --- Under a scene ---------------------------------------------------------------------------

/// How long the areas take to sink into the picture as such a scene begins, and to rise as it ends.
const SINKS: f32 = 1.3;

/// Whether such a scene lies over the whole of the board, rather than keep to the area it is in.
pub fn covers(scene: &Element) -> bool {
    match scene {
        Element::Umbra(_) | Element::Mire(_) | Element::Masque(_) => true,
        Element::Abyss(look) => !look.within,
        _ => false,
    }
}

/// How far a scene has sunk the board's areas into the picture now, from 0 to 1: nothing for one that
/// keeps to the area it is in.
pub fn sunk(rising: &Rising) -> f32 {
    if !covers(&rising.element) {
        return 0.0;
    }
    let ends = rising.ends();
    let goes = rising.cut.unwrap_or(ends - SINKS);
    let went = smooth(0.0, SINKS, rising.secs.min(goes));
    went * (1.0 - smooth(goes, ends, rising.secs))
}

/// The block an area is, all of it under this: which area's.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Block(pub String);

pub struct ReliefPlugin;

impl Plugin for ReliefPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            sink.after(crate::breach::shake)
                .before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

/// Has the areas, and what stands on them, as low as a scene over the board has them: an offset, taken
/// off again before anything reads where they are (`breach::unshake`), so nothing that carries a piece
/// knows of it.
#[allow(clippy::type_complexity)]
fn sink(
    mut commands: Commands,
    scenes: Query<(&Rising, &ChildOf)>,
    roots: Query<&Heights>,
    mut all: Query<
        (
            Entity,
            &ChildOf,
            &mut Transform,
            Option<&Block>,
            Option<&Spot>,
            Option<&mut Shaken>,
        ),
        Or<(With<Block>, With<Spot>)>,
    >,
) {
    for (rising, board) in &scenes {
        let (part, board) = (sunk(rising), board.parent());
        let Ok(heights) = roots.get(board) else {
            continue;
        };
        // Only what is a block sinks: a position beside a sunk picture is higher than it as well.
        let blocks: HashSet<String> = (all.iter())
            .filter(|(_, parent, ..)| parent.parent() == board)
            .filter_map(|(_, _, _, block, ..)| Some(block?.0.clone()))
            .collect();
        if part <= 0.0 || blocks.is_empty() {
            continue;
        }
        for (entity, parent, mut t, block, spot, shaken) in &mut all {
            if parent.parent() != board {
                continue;
            }
            let area = block.map(|b| &b.0).or(spot.map(|s| &s.0));
            let Some(area) = area.filter(|area| blocks.contains(*area)) else {
                continue;
            };
            let by = -part * heights.of(area);
            t.translation.y += by;
            match shaken {
                Some(mut shaken) => shaken.0 += by,
                None => {
                    commands.entity(entity).insert(Shaken(by));
                }
            }
        }
    }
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
            let skin = skin(std::slice::from_ref(&hook), HIGH);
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
        let skin = skin(&[hook], HIGH);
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

    /// The sides are seen from outside: wound the other way, one looks through them at the picture.
    #[test]
    fn an_areas_sides_face_out_of_it_from_its_lip_to_under_the_picture() {
        for hook in hooks() {
            let area = std::slice::from_ref(&hook);
            let mesh = sides(area, HIGH);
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

    #[test]
    fn a_scene_over_the_board_has_its_areas_sunk_until_it_ends() {
        let scene = |element| Rising::new("a".into(), 0.02, 0.05, element, 1);
        let mut mire = scene(Element::Mire(default()));
        let at = |rising: &mut Rising, secs: f32| {
            rising.secs = secs;
            sunk(rising)
        };
        let ends = mire.ends();
        assert_eq!(at(&mut mire, 0.0), 0.0);
        assert_eq!(at(&mut mire, SINKS), 1.0);
        assert_eq!(at(&mut mire, ends - SINKS), 1.0);
        assert_eq!(at(&mut mire, ends), 0.0);
        // Cut short, they rise from where they were.
        for cut in [0.5 * SINKS, 3.0] {
            mire.cut = None;
            let was = at(&mut mire, cut);
            mire.cut = Some(cut);
            assert!((at(&mut mire, cut) - was).abs() < 1e-6 && was > 0.0);
            assert!(at(&mut mire, cut + 0.4) < was);
            let ends = mire.ends();
            assert_eq!(at(&mut mire, ends), 0.0);
        }
        // One that keeps to its area leaves them as they are.
        for element in [
            Element::Sea(default()),
            Element::Abyss(crate::appearance::AbyssLook {
                within: true,
                ..default()
            }),
        ] {
            assert_eq!(at(&mut scene(element), 3.0), 0.0);
        }
    }

    #[test]
    fn what_stands_on_an_area_sinks_with_it_and_is_put_back() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::breach::BreachSystems, ReliefPlugin));
        app.init_resource::<crate::cast::Cast>()
            .init_resource::<crate::rig::Rigs>();
        // The hill is a block; the shelf is as high, and beside the picture.
        let heights = ["hill", "shelf"].map(|id| (id.to_string(), HIGH));
        let heights = Heights::from(std::collections::HashMap::from(heights));
        let world = app.world_mut();
        let board = world.spawn(heights).id();
        let mut scene = Rising::new("hill".into(), 0.02, 0.05, Element::Mire(default()), 1);
        scene.secs = 3.0;
        world.spawn((scene, Transform::default(), ChildOf(board)));
        let at = Transform::from_xyz(0.0, HIGH, 0.0);
        let block = world.spawn((Block("hill".into()), at, ChildOf(board))).id();
        let piece = world.spawn((Spot("hill".into()), at, ChildOf(board))).id();
        let sea = world.spawn((Spot("sea".into()), at, ChildOf(board))).id();
        let shelf = world.spawn((Spot("shelf".into()), at, ChildOf(board))).id();
        for _ in 0..3 {
            app.update();
            let y = |e| app.world().get::<Transform>(e).unwrap().translation.y;
            assert_eq!((y(block), y(piece)), (0.0, 0.0));
            assert_eq!((y(sea), y(shelf)), (HIGH, HIGH));
        }
        // Whatever reads where they are, before the next frame's sinking, finds them where they stand.
        app.world_mut().run_schedule(First);
        let y = |e| app.world().get::<Transform>(e).unwrap().translation.y;
        assert!((y(block) - HIGH).abs() < 1e-7 && (y(piece) - HIGH).abs() < 1e-7);
    }
}
