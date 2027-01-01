//! A pool of water beside a seat's emblem, for a game whose look has `[pool]` (look format 63)
//! and `[emblems]`. Nothing here names a game or says why anything stands in it: the look names
//! one of a seat's details of kind `pieces` (`PoolLook::detail`), the seats that may have one,
//! the piece that lies round the water and the water's paint.
//!
//! - **There only while it is used**: it wells up as the detail first holds a piece, and is gone
//!   again once it holds none. While the player builds a move, it is as the server's preview of
//!   the move has it, so what they choose to put there is seen there before the move is sent.
//! - **What stands in it** stands to its feet under the water, each a model of its own in its
//!   own color, as large as on the board while all of them fit, all smaller together once they
//!   do not ([`gather`]): the largest at the back, the others before it. One that comes rises
//!   out of the water ([`Standing`]); those there already move over.
//! - **The water** is a level oval drawn by a shader of ours (`pools/pool.wesl`): lines of light
//!   that wander over it, foam along the rim, and rings going out from whatever stands in it.
//!
//! An empty pool stays in the scene as a speck under the board's top, so that what it is drawn
//! with is ready when it wells up (`warm.rs` says why).
//!
//! The board lays it and keeps what stands in it as the view says (`board.rs`); [`gather`] has
//! no Bevy systems in it.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::appearance::PoolLook;
use crate::captives::Held;
use crate::graphics::Graphics;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/pool.wesl";

/// The most pieces a pool shows: a game that holds more is not one it was made for.
pub const MOST: usize = 24;

/// How long the pool takes to well up, or to go, and a piece to rise out of it, in seconds.
const WELLS: f32 = 0.7;
pub const RISES: f32 = 0.9;

/// How small the pool is before it wells up, and a piece before it rises: never quite nothing,
/// which has no normals.
const LEAST: f32 = 0.02;

/// How far apart pieces stand against their own widths.
const APART: f32 = 1.06;

pub type PoolMaterial = ExtendedMaterial<StandardMaterial, Water>;

/// What the water adds to a `StandardMaterial`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Water {
    #[uniform(100)]
    pub water: Surface,
}

/// The water as the shader is told it, lengths in metres of the rim's model.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// Its paint and the light's on it, linear.
    color: Vec4,
    light: Vec4,
    /// Half how far it reaches across and deep, and how many stand in it.
    size: Vec4,
    /// Where each stands (x, z), and how far out from there its foot reaches.
    feet: [Vec4; MOST],
}

impl MaterialExtension for Water {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct PoolsPlugin;

impl Plugin for PoolsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("pools/pool.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<PoolMaterial>::default())
            .add_systems(Update, (flood, well, settle));
    }
}

impl Pool {
    /// How its node stands: as far up as it has welled, or out of sight.
    pub fn stands(&self) -> Transform {
        if self.up > 0.0 {
            let scale = self.scale * smooth(self.up).max(LEAST);
            Transform::from_translation(self.at).with_scale(Vec3::splat(scale))
        } else {
            Transform::from_translation(self.at - Vec3::Y * UNDER)
                .with_scale(Vec3::splat(self.scale * crate::warm::SIZE))
        }
    }
}

/// How far under the board's top an empty pool is kept.
const UNDER: f32 = 0.002;

/// A seat's pool on the table: whose, how large it is once it has welled up (its node's scale),
/// and what stands in it, as the board last laid it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Pool {
    pub seat: u32,
    pub scale: f32,
    /// Where it lies beside its emblem.
    pub at: Vec3,
    pub holds: Vec<Held>,
    /// Where each of them stands, and how far out its foot reaches.
    pub feet: Vec<(Vec2, f32)>,
    /// The way a piece that looks at the seat in front (`appearance::Stands::Front`) is turned
    /// there, about the vertical in the pool's own space.
    pub front: f32,
    /// How far it has welled up, from 0 to 1.
    pub up: f32,
}

/// The node of a pool that what stands in it is under: whose.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bed {
    pub seat: u32,
}

/// A piece standing in a pool: which, and the way it is going from where it was to where it is
/// to stand.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Standing {
    pub held: Held,
    pub from: Transform,
    pub to: Transform,
    pub since: f32,
}

impl Standing {
    /// One that comes now: out of the water, from under it.
    pub fn coming(held: Held, to: Transform, deep: f32) -> Standing {
        let from = Transform {
            translation: to.translation - Vec3::Y * deep,
            scale: to.scale * LEAST,
            ..to
        };
        Standing {
            held,
            from,
            to,
            since: 0.0,
        }
    }

    fn at(&self) -> Transform {
        let f = smooth(self.since / RISES);
        Transform {
            translation: self.from.translation.lerp(self.to.translation, f),
            rotation: self.to.rotation,
            scale: self.from.scale.lerp(self.to.scale, f),
        }
    }
}

fn smooth(f: f32) -> f32 {
    let f = f.clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

/// What stands in seat `seat`'s pool, as the position's detail says: each of its kinds as many
/// times as it counts, in the view's order, at most [`MOST`].
pub fn held(look: &PoolLook, position: &crate::net::api::Position, seat: u32) -> Vec<Held> {
    position
        .view_detail_pieces(seat, &look.detail)
        .into_iter()
        .flat_map(|kind| {
            let one = Held {
                piece: kind.piece,
                color: kind.color,
            };
            std::iter::repeat_n(one, kind.count as usize)
        })
        .take(MOST)
        .collect()
}

/// Of those that stand in a pool by the game's word, the ones that are there: not `afloat`, who are still
/// seen going under (`depths.rs`).
pub fn without(holds: Vec<Held>, afloat: &[crate::net::api::PieceOnBoard]) -> Vec<Held> {
    let mut still: Vec<_> = afloat.iter().collect();
    let mut holds = holds;
    holds.retain(|held| {
        let its = still
            .iter()
            .position(|p| p.piece == held.piece && p.color == held.color);
        its.map(|i| still.swap_remove(i)).is_none()
    });
    holds
}

/// Where pieces each `reach` across at their full size stand in an oval `room` across and deep,
/// and how large they are against that: at their full size while they fit, else as large as
/// lets all of them in, all alike. The largest first, towards the back (away from the seat, -y),
/// then each of the others as near the middle as those before leave room for.
pub fn gather(reach: &[f32], room: Vec2) -> (f32, Vec<Vec2>) {
    if reach.is_empty() || room.min_element() <= 0.0 {
        return (1.0, vec![Vec2::ZERO; reach.len()]);
    }
    if let Some(all) = fitted(reach, room, 1.0) {
        return (1.0, all);
    }
    let (mut fits, mut not) = (0.0, 1.0);
    let mut best = vec![Vec2::ZERO; reach.len()];
    for _ in 0..10 {
        let by = (fits + not) / 2.0;
        match fitted(reach, room, by) {
            Some(all) => (fits, best) = (by, all),
            None => not = by,
        }
    }
    (fits.max(LEAST), best)
}

/// Where they stand at `by` of their full size, if all of them have room.
fn fitted(reach: &[f32], room: Vec2, by: f32) -> Option<Vec<Vec2>> {
    /// How many places there are to try across the room, and from its back to its front.
    const TRIES: (i32, i32) = (36, 24);
    let half = room / 2.0;
    let mut order: Vec<usize> = (0..reach.len()).collect();
    order.sort_by(|a, b| reach[*b].total_cmp(&reach[*a]));
    let largest = reach[order[0]];
    let mut out: Vec<Option<Vec2>> = vec![None; reach.len()];
    for i in order {
        let r = reach[i] * by * APART / 2.0;
        // The largest look over the rest from behind them.
        let home = if reach[i] > largest * 0.7 && reach.len() > 1 {
            Vec2::new(0.0, -half.y)
        } else {
            Vec2::new(0.0, half.y * 0.25)
        };
        let inner = half - Vec2::splat(r);
        if inner.min_element() < 0.0 {
            return None;
        }
        let free = |p: Vec2| {
            out.iter()
                .zip(reach)
                .filter_map(|(q, other)| Some(((*q)?, other * by * APART / 2.0)))
                .all(|(q, s)| p.distance(q) >= r + s - 1e-6)
        };
        let spot = (-TRIES.0..=TRIES.0)
            .flat_map(|x| (-TRIES.1..=TRIES.1).map(move |y| (x, y)))
            .map(|(x, y)| Vec2::new(x as f32 / TRIES.0 as f32, y as f32 / TRIES.1 as f32))
            .filter(|p| p.length_squared() <= 1.0 + 1e-6)
            .map(|p| p * inner)
            .filter(|p| free(*p))
            .min_by(|a, b| a.distance(home).total_cmp(&b.distance(home)))?;
        out[i] = Some(spot);
    }
    out.into_iter().collect()
}

/// The water's surface: an oval `size` across and deep about the origin, level, each point's
/// texture coordinates where it is.
pub fn oval(size: Vec2) -> Mesh {
    const CORNERS: u32 = 64;
    let rim = (0..CORNERS).map(|i| Vec2::from_angle(TAU * i as f32 / CORNERS as f32) * size / 2.0);
    let points: Vec<Vec2> = std::iter::once(Vec2::ZERO).chain(rim).collect();
    let triangles = (0..CORNERS)
        .flat_map(|i| [0, 1 + (i + 1) % CORNERS, 1 + i])
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        points.iter().map(|p| [p.x, 0.0, p.y]).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; points.len()])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        points.iter().map(|p| p.to_array()).collect::<Vec<_>>(),
    )
    .with_inserted_indices(Indices::U32(triangles))
}

/// What a pool's water is, as its look says it: on the pool's node.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Filled(pub PoolLook);

/// The water in a pool, and what it is drawn with.
#[derive(Component)]
struct Drawn(Handle<PoolMaterial>);

fn surface(look: &PoolLook, feet: &[(Vec2, f32)]) -> Surface {
    let paint = |[r, g, b]: [f32; 3]| LinearRgba::from(Srgba::rgb(r, g, b)).to_vec4();
    let mut at = [Vec4::ZERO; MOST];
    for (slot, (p, out)) in at.iter_mut().zip(feet) {
        *slot = Vec4::new(p.x, p.y, *out, 0.0);
    }
    Surface {
        color: paint(look.color),
        light: paint(look.light),
        size: Vec4::new(
            look.water[0] / 2.0,
            look.water[1] / 2.0,
            feet.len().min(MOST) as f32,
            0.0,
        ),
        feet: at,
    }
}

/// Pours the water into each pool laid, and tells it what stands in it as that changes.
fn flood(
    mut commands: Commands,
    pools: Query<(Entity, &Pool, &Filled, Option<&Drawn>), Changed<Pool>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PoolMaterial>>,
) {
    for (node, pool, Filled(look), drawn) in &pools {
        let now = surface(look, &pool.feet);
        if let Some(Drawn(handle)) = drawn {
            if materials
                .get(handle)
                .is_some_and(|m| m.extension.water != now)
                && let Some(mut material) = materials.get_mut(handle)
            {
                material.extension.water = now;
            }
            continue;
        }
        let material = materials.add(PoolMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.14,
                reflectance: 0.6,
                ..default()
            },
            extension: Water { water: now },
        });
        commands.spawn((
            Name::new("Pool's water"),
            Mesh3d(meshes.add(oval(Vec2::from(look.water)))),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(0.0, look.level, 0.0),
            NotShadowCaster,
            Pickable::IGNORE,
            ChildOf(node),
        ));
        commands.entity(node).insert(Drawn(material));
    }
}

/// Whether the player has turned the pieces' motion off.
fn still(graphics: Option<&Graphics>) -> bool {
    graphics.is_some_and(|g| g.still_pieces)
}

/// Each pool wells up while anything stands in it, and goes once nothing does.
fn well(
    time: Res<Time>,
    graphics: Option<Res<Graphics>>,
    mut pools: Query<(&mut Pool, &mut Transform)>,
) {
    for (mut pool, mut at) in &mut pools {
        let to = if pool.holds.is_empty() { 0.0 } else { 1.0 };
        if pool.up == to {
            continue;
        }
        let step = match still(graphics.as_deref()) {
            true => 1.0,
            false => time.delta_secs() / WELLS,
        };
        // How far it is up is nothing the water is told.
        let pool = pool.bypass_change_detection();
        pool.up += (to - pool.up).clamp(-step, step);
        *at = pool.stands();
    }
}

/// Each piece goes to where it is to stand.
fn settle(
    time: Res<Time>,
    graphics: Option<Res<Graphics>>,
    mut standing: Query<(&mut Standing, &mut Transform)>,
) {
    for (mut piece, mut at) in &mut standing {
        if piece.since >= RISES {
            continue;
        }
        piece.since += match still(graphics.as_deref()) {
            true => RISES,
            false => time.delta_secs(),
        };
        at.set_if_neq(piece.at());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of them within the oval and clear of each other, at `by` of their size.
    fn stands(reach: &[f32], room: Vec2, by: f32, at: &[Vec2]) {
        assert_eq!(at.len(), reach.len());
        for (i, (p, r)) in at.iter().zip(reach).enumerate() {
            let r = r * by / 2.0;
            let out = (*p / (room / 2.0 - Vec2::splat(r)).max(Vec2::splat(1e-6))).length();
            assert!(out <= 1.0 + 1e-3, "{i}: {p:?} is {out} out");
            for (q, s) in at.iter().zip(reach).take(i) {
                assert!(p.distance(*q) >= r + s * by / 2.0 - 1e-5, "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn a_few_stand_at_their_full_size_the_largest_behind_the_rest() {
        let room = Vec2::new(0.05, 0.034);
        let (by, at) = gather(&[0.007, 0.016, 0.007], room);
        assert_eq!(by, 1.0);
        stands(&[0.007, 0.016, 0.007], room, by, &at);
        assert!(at[1].y < at[0].y && at[1].y < at[2].y, "{at:?}");
        assert_eq!(gather(&[0.01], room).1.len(), 1);
    }

    #[test]
    fn as_many_as_there_ever_are_fit_smaller_together() {
        let room = Vec2::new(0.05, 0.034);
        let mut reach = vec![0.022; 1];
        reach.extend([0.014; 4]);
        reach.extend([0.009; 11]);
        let (by, at) = gather(&reach, room);
        assert!((0.3..1.0).contains(&by), "{by}");
        stands(&reach, room, by, &at);
        assert_eq!(gather(&[], room), (1.0, vec![]));
    }

    /// Who is still seen going under is not in the pool yet: as many of a kind as there are.
    #[test]
    fn who_is_still_over_the_water_does_not_stand_in_the_pool() {
        let held = |piece: &str| Held {
            piece: piece.into(),
            color: "green".into(),
        };
        let afloat = |piece: &str| crate::net::api::PieceOnBoard {
            piece: piece.into(),
            color: "green".into(),
        };
        let all = || vec![held("whale"), held("fish"), held("fish")];
        assert_eq!(without(all(), &[]), all());
        assert_eq!(
            without(all(), &[afloat("fish"), afloat("whale")]),
            [held("fish")]
        );
        assert!(without(vec![], &[afloat("fish")]).is_empty());
    }

    #[test]
    fn a_piece_that_comes_rises_to_where_it_stands() {
        let held = Held {
            piece: "pawn".into(),
            color: "red".into(),
        };
        let to = Transform::from_xyz(0.01, -0.002, 0.0).with_scale(Vec3::splat(0.5));
        let mut piece = Standing::coming(held, to, 0.01);
        assert!(piece.at().translation.y < -0.011 && piece.at().scale.x < 0.02);
        piece.since = RISES;
        assert_eq!(piece.at(), to);
    }

    #[test]
    fn the_water_faces_up_and_reaches_as_far_as_the_look_says() {
        let mesh = oval(Vec2::new(0.06, 0.04));
        let points: Vec<Vec3> = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .unwrap()
            .iter()
            .map(|p| Vec3::from(*p))
            .collect();
        assert!(points.iter().any(|p| (p.x - 0.03).abs() < 1e-6));
        let corners: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in corners.chunks(3) {
            let (a, b, c) = (points[t[0]], points[t[1]], points[t[2]]);
            assert!((b - a).cross(c - a).y > 0.0, "{t:?}");
        }
    }
}
