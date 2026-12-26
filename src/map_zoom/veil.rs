//! What tells that a map drawn larger goes on past the window it is seen in: along each side that it goes
//! on past it runs out into a dark mist (`map_zoom/veil.wesl`), banked against the slab's stone. A side
//! where the map ends has none, and a map seen whole none at all.
//!
//! **The void** is the same mist where there is no map at all: on a stage (`awakening.rs`, `View::staged`) one
//! may end within its window, and the hollow it lies in is bare from there on. That is filled to the slab's
//! lip with a dark that turns slowly, thick enough to hide the stone under it, and lapping over the map's edge.
//!
//! What stands in the air there (a wormhole between two areas, `wormholes.rs`) is cut at the window's side as
//! the ground is, and would look sliced: its own shader has it fade out on the way there, by the same
//! [`Edge`].

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::{Asset, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use super::{Beside, MapZoom, View, Zooms};
use crate::board::BoardRoot;
use crate::graphics::Graphics;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/veil.wesl";

/// How far in from the window's edge the mist reaches, against the window's shorter side; and what is in the
/// air fades.
const REACH: f32 = 0.27;
const FADES: f32 = 0.32;
/// How far past a side the map goes on, on the table, for all of the mist to be there: so it comes as the
/// map is zoomed, and not all at once.
const FULL: f32 = 0.03;
/// How many sheets the mist is made of, how far under the slab's lip the highest lies, and how high it is
/// over a map that lies in no hollow, in metres.
const SHEETS: u32 = 9;
const UNDER_LIP: f32 = 0.0012;
const NO_HOLLOW: f32 = 0.012;
/// How far the void laps over the map's edge, against the window's shorter side.
const LAPS: f32 = 0.12;
/// How large the mist is while there is none: too small to be seen, but drawn, so that what it is drawn with
/// is ready as the map is zoomed.
const UNSEEN: f32 = 1e-4;

/// The window a map is seen in, on the table, and how far the map goes on past each side of it, as a shader
/// is told of them.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// Its least x and z, and its greatest.
    pub window: Vec4,
    /// Its sides by least x, greatest x, least z and greatest z: 0 where the map ends there, 1 where it goes
    /// on far enough.
    pub past: Vec4,
    /// How far in from a side what is in the air fades, in metres.
    pub fades: Vec4,
}

impl Edge {
    /// None: everything is seen.
    pub const NONE: Edge = Edge {
        window: Vec4::new(-1e3, -1e3, 1e3, 1e3),
        past: Vec4::ZERO,
        fades: Vec4::ONE,
    };

    pub fn of(view: View, map: Rect) -> Edge {
        if view.is_whole() {
            return Edge::NONE;
        }
        let seen = view.seen(map);
        let past = Vec4::new(
            seen.min.x - map.min.x,
            map.max.x - seen.max.x,
            seen.min.y - map.min.y,
            map.max.y - seen.max.y,
        );
        Edge {
            window: Vec4::new(map.min.x, map.min.y, map.max.x, map.max.y),
            past: (past * view.scale / FULL).clamp(Vec4::ZERO, Vec4::ONE),
            fades: Vec4::splat(map.size().min_element() * FADES),
        }
    }
}

/// The mist's material.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct VeilMaterial {
    #[uniform(0)]
    veil: Veil,
}

/// What its shader is told (`veil.wesl` says what each means).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct Veil {
    window: Vec4,
    past: Vec4,
    beyond: Vec4,
    shape: Vec4,
}

impl Veil {
    fn new(wide: f32, void: bool) -> Self {
        Veil {
            window: Vec4::ZERO,
            past: Vec4::ZERO,
            beyond: Vec4::ZERO,
            shape: Vec4::new(wide, SHEETS as f32, 1.0, if void { 1.0 } else { 0.0 }),
        }
    }

    fn is_void(&self) -> bool {
        self.shape.w > 0.5
    }

    /// Whether any of it is to be seen.
    fn shows(&self) -> bool {
        let sides = if self.is_void() {
            self.beyond
        } else {
            self.past
        };
        sides != Vec4::ZERO
    }
}

impl Material for VeilMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// Over all that lies on the map, and what is lit there.
    fn depth_bias(&self) -> f32 {
        3.0
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The mist over the edges of a map's window, or the void past the map's own edge, under the board's node for
/// what is not on the map.
#[derive(Component, Debug)]
pub(super) struct Mist;

/// Its sheets, one over another from `low` to `high`, each a frame along the window's sides so wide (all of the
/// window, where that is half of it), told how far up the pile it is (its texture coordinates' x).
fn sheets(window: Rect, wide: f32, (low, high): (f32, f32)) -> Mesh {
    let (mut at, mut up, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for sheet in 0..SHEETS {
        let share = sheet as f32 / (SHEETS - 1) as f32;
        let y = low.lerp(high, share);
        let first = at.len() as u32;
        let inner = window.inflate(-wide.min(window.size().min_element() / 2.0));
        for r in [window, inner] {
            let corners = [
                r.min,
                Vec2::new(r.max.x, r.min.y),
                r.max,
                Vec2::new(r.min.x, r.max.y),
            ];
            for c in corners {
                at.push([c.x, y, c.y]);
                up.push([0.0, 1.0, 0.0]);
                uvs.push([share, 0.0]);
            }
        }
        for i in 0..4u32 {
            let j = (i + 1) % 4;
            indices.extend([i, i + 4, j, j, i + 4, j + 4].map(|k| first + k));
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

pub(super) struct VeilPlugin;

impl Plugin for VeilPlugin {
    fn build(&self, app: &mut App) {
        // A test's app draws nothing.
        let Some(files) = app.world_mut().get_resource_mut::<EmbeddedAssetRegistry>() else {
            return;
        };
        files.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new(SHADER),
            include_bytes!("veil.wesl").as_slice(),
        );
        app.add_plugins(MaterialPlugin::<VeilMaterial>::default())
            .add_systems(PostUpdate, (gather, draw).chain().in_set(super::MapDrawn));
    }
}

/// The root of a board just built, whose map zooms.
type NewMap = (With<BoardRoot>, Added<Zooms>);

/// Lays the mist over the edges of each map that zooms, as its board is built.
fn gather(
    mut commands: Commands,
    maps: Query<(&Zooms, &Children), NewMap>,
    besides: Query<(), With<Beside>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<VeilMaterial>>,
) {
    for (map, children) in &maps {
        let Some(beside) = children.iter().find(|c| besides.contains(*c)) else {
            continue;
        };
        let wide = map.map.size().min_element() * REACH;
        let high = if map.sunk > 0.0 {
            map.sunk - UNDER_LIP
        } else {
            NO_HOLLOW
        };
        let low = map.ground + high / SHEETS as f32;
        let laps = map.map.size().min_element() * LAPS;
        for (name, veil, frame) in [
            // As far in as its rim ever billows.
            ("Mist at the map's edge", Veil::new(wide, false), wide * 1.3),
            ("The void past the map", Veil::new(laps, true), f32::MAX),
        ] {
            commands.spawn((
                Name::new(name),
                Mist,
                Mesh3d(meshes.add(sheets(map.map, frame, (low, map.ground + high)))),
                MeshMaterial3d(materials.add(VeilMaterial { veil })),
                Transform::from_scale(Vec3::splat(UNSEEN)),
                NoFrustumCulling,
                NotShadowCaster,
                Pickable::IGNORE,
                ChildOf(beside),
            ));
        }
    }
}

/// Has the mist be where the map goes on just now, and the void where it is not.
fn draw(
    zoom: Res<MapZoom>,
    graphics: Option<Res<Graphics>>,
    mut mists: Query<(&mut Transform, &MeshMaterial3d<VeilMaterial>), With<Mist>>,
    mut materials: ResMut<Assets<VeilMaterial>>,
) {
    let edge = zoom.edge();
    let beyond = (zoom.window()).map_or(Vec4::ZERO, |(map, _)| zoom.drawn().beyond(map));
    let still = graphics.is_some_and(|g| g.still_pieces);
    for (mut at, material) in &mut mists {
        let Some(was) = materials.get(&material.0).map(|m| m.veil) else {
            continue;
        };
        let now = Veil {
            window: edge.window,
            past: edge.past,
            beyond,
            shape: was.shape.with_z(if still { 0.0 } else { 1.0 }),
        };
        let size = if now.shows() { 1.0 } else { UNSEEN };
        at.set_if_neq(Transform::from_scale(Vec3::splat(size)));
        if now != was
            && let Some(mut material) = materials.get_mut(&material.0)
        {
            material.veil = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: Rect = Rect {
        min: Vec2::new(-0.45, -0.225),
        max: Vec2::new(0.45, 0.225),
    };

    #[test]
    fn mist_lies_only_along_the_sides_the_map_goes_on_past() {
        assert_eq!(Edge::of(View::WHOLE, MAP), Edge::NONE);
        // In the middle of it, all round.
        let middle = Edge::of(View::WHOLE.zoomed(3.0, Vec2::ZERO, MAP), MAP);
        assert_eq!(middle.past, Vec4::ONE);
        // Zoomed into its far left corner, along the right and the near side alone.
        let corner = Edge::of(View::WHOLE.zoomed(3.0, MAP.min, MAP), MAP);
        assert!(
            corner.past.abs_diff_eq(Vec4::new(0.0, 1.0, 0.0, 1.0), 1e-4),
            "{corner:?}"
        );
        // And no more than a breath of it as the zoom begins.
        let begun = Edge::of(View::WHOLE.zoomed(1.01, Vec2::ZERO, MAP), MAP);
        assert!(begun.past.max_element() < 0.2, "{begun:?}");
        assert!(begun.past.min_element() > 0.0);
    }

    #[test]
    fn its_sheets_lie_within_the_window_under_the_slabs_lip() {
        let mesh = sheets(MAP, 0.05, (0.002, 0.024));
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        assert_eq!(at.len(), 8 * SHEETS as usize);
        for [x, y, z] in at {
            assert!(MAP.inflate(1e-6).contains(Vec2::new(*x, *z)) && (0.002..=0.024).contains(y));
        }
        // From the lowest up, so that each is blended over those under it.
        assert!(at.iter().map(|p| p[1]).is_sorted());
        // The void's are the whole of the window, with no hole in the middle.
        let void = sheets(MAP, f32::MAX, (0.002, 0.024));
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) =
            void.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let nearest = |p: &[f32; 3]| (p[2] - MAP.center().y).abs();
        assert_eq!(at[4..8].iter().map(nearest).fold(0.0, f32::max), 0.0);
    }

    #[test]
    fn the_void_is_there_only_where_the_map_ends_within_its_window() {
        let mist = |view: View| Veil {
            past: Edge::of(view, MAP).past,
            beyond: view.beyond(MAP),
            ..Veil::new(0.1, false)
        };
        let void = |view: View| Veil {
            shape: Veil::new(0.1, true).shape,
            ..mist(view)
        };
        let players = View::WHOLE.zoomed(3.0, MAP.min, MAP);
        assert!(mist(players).shows() && !void(players).shows());
        let corner = Rect::from_corners(MAP.min, MAP.min + 0.1);
        let stage = View::staged(corner, corner.center(), MAP, MAP);
        assert!(mist(stage).shows() && void(stage).shows());
        assert!(!mist(View::WHOLE).shows() && !void(View::WHOLE).shows());
    }
}
