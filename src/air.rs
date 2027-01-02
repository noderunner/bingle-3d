//! The air about a piece that awakens: the smoke it is drawn up in, the mist over a mire, the cloud a
//! storm is, driven snow. Every scene (`sea::Rising`) that has anything behind its piece has it here,
//! and none has a picture stood up behind it, which is one from one place only: a player in a headset
//! looks from every side, leans in and tilts their head, and on a flat screen the camera may be far off
//! or over the table.
//!
//! **It is a body of air** (`air/air.wesl`): a pile of slices through it, each square to the way from
//! whoever looks, so it is as deep as it looks from anywhere, to each eye by itself, and what stands in it
//! is hidden by as much of it as is before it. The depth buffer sees to that, slice by slice: a headset's
//! eyes have no picture of the depth for a shader to read. **The way to the piece is kept clear**
//! ([`Air::piece`]): what there is of it is behind the piece and beside it, for whoever looks.
//!
//! Low down it keeps to the area the piece awakens in, as all a scene does (`plot.rs`), and higher up it
//! may go over what stands beside that.
//!
//! A scene spawns one ([`Airs::make`]) and tells it each frame what it is like now ([`Airs::now`]).

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::graphics::HeadsetRun;
use crate::plot::Plot;
use crate::sea::{Rising, Shared, about_its_foot};

const AIR_SHADER: &str = "shaders/air.wesl";

/// How many slices it is drawn in; and for a headset, which draws them twice.
const SLICES: u32 = 40;
const SLICES_FOR_EYES: u32 = 24;

/// What its shader is told.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Air {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far it reaches from over the foot, low down and higher up, and how high its underside and its
    /// top are, in metres.
    pub shape: Vec4,
    /// What is to be seen in it, which stands over the foot: how high that goes and how far round it
    /// reaches; how clear the way to it is kept for whoever looks (0 to 1); and how far round it there is no
    /// air.
    pub piece: Vec4,
    /// Its color as the room lights it, linear, and how thick it is: how much of the light through a metre
    /// of it is lost, as a power of e.
    pub body: Vec4,
    /// How far it has wheeled round (radians) and risen (metres), how fine its grain is (to the metre),
    /// and how torn it is (0 a haze, 1 rags).
    pub moves: Vec4,
    /// How many slices there are (`Airs::make` says); how much closer its grain is upward than along; how
    /// soon it thins toward its underside; and how much it is lit from above.
    pub grain: Vec4,
    /// How far it has settled: the higher the thinner (0 as thick all the way up, to 1); how much of it
    /// is in the wall of it alone (0 all through, to 1); how much its grain shows in its color, for
    /// what cannot be seen through (0 not at all, to 1); and how far it is wound, out to its edge and up to
    /// its top (radians).
    pub lays: Vec4,
    /// Two lights in it: where each is from the foot and how far it reaches, and its color, linear.
    pub lamps: [Vec4; 4],
    /// A shaft of light down through it to the foot: where that comes from and how wide it is there (0 for
    /// none), and its color, linear.
    pub shaft: [Vec4; 2],
    /// Where the area lies and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

/// The same (`Air::fills`), of an area so deep.
pub fn fills(deepest: f32, reach: f32) -> f32 {
    (deepest * 0.95).clamp(reach * 2.2, reach * 5.0)
}

impl Air {
    /// How far air reaches that fills the area round a piece that reaches so far: to where the area is
    /// deepest, within bounds.
    pub fn fills(&self, reach: f32) -> f32 {
        fills(self.keeps.x, reach)
    }

    /// Light in it: the `which`th, there, reaching so far, of that color.
    pub fn lit(&mut self, which: usize, at: Vec3, reach: f32, color: Vec3) {
        self.lamps[2 * which] = at.extend(reach);
        self.lamps[2 * which + 1] = color.extend(0.0);
    }
}

/// A body of air's.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct AirMaterial {
    #[uniform(0)]
    air: Air,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    noise: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>,
}

impl Material for AirMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(AIR_SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(AIR_SHADER).into())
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

    /// After what lies on the board, before what burns or glows in it.
    fn depth_bias(&self) -> f32 {
        3.5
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

/// What makes a scene's air and tells it how it is, as one system parameter.
#[derive(SystemParam)]
pub struct Airs<'w> {
    materials: ResMut<'w, Assets<AirMaterial>>,
    headset: Option<Res<'w, HeadsetRun>>,
}

impl Airs<'_> {
    /// The air of a scene on this ground, and what it is spawned with under that: it is told how it is
    /// from then on (`now`), and until then none of it is to be seen.
    pub fn make(
        &mut self,
        meshes: &mut Assets<Mesh>,
        shared: &Shared,
        (rising, plot): (&Rising, &Plot),
    ) -> (Handle<AirMaterial>, impl Bundle) {
        let many = if self.headset.is_some() {
            SLICES_FOR_EYES
        } else {
            SLICES
        };
        let material = self.materials.add(AirMaterial {
            air: Air {
                piece: Vec4::new(rising.tall, rising.reach.max(rising.tall * 0.5), 1.0, 0.0),
                shape: Vec4::new(rising.reach, rising.reach, 0.0, rising.tall),
                grain: Vec4::new(many as f32, 1.0, 0.1, 1.0),
                lies: plot.lies,
                keeps: plot.keeps,
                ..default()
            },
            noise: shared.noise.clone(),
            inside: plot.inside.clone(),
        });
        let bundle = (
            Mesh3d(meshes.add(slices(many))),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            NoFrustumCulling,
            Pickable::IGNORE,
        );
        (material, bundle)
    }

    /// How it is now.
    pub fn now(
        &mut self,
        which: &Handle<AirMaterial>,
        foot: Vec3,
        secs: f32,
        is: impl Fn(&mut Air),
    ) {
        if let Some(mut material) = self.materials.get_mut(which) {
            material.air.foot = foot.extend(secs);
            is(&mut material.air);
        }
    }
}

/// So many slices, the farthest first, each told which one it is.
fn slices(many: u32) -> Mesh {
    let (mut which, mut corners, mut indices) = (vec![], vec![], vec![]);
    for i in 0..many {
        for corner in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0f32]] {
            which.push([i as f32, 0.0, 0.0]);
            corners.push(corner);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|k| 4 * i + k));
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, which)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

pub struct AirPlugin;

impl Plugin for AirPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        files.insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new(AIR_SHADER),
            include_bytes!("air/air.wesl").as_slice(),
        );
        app.add_plugins(MaterialPlugin::<AirMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    #[test]
    fn its_slices_are_told_apart_and_drawn_from_the_farthest() {
        let mesh = slices(3);
        let Some(VertexAttributeValues::Float32x3(which)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let drawn: Vec<f32> = mesh
            .indices()
            .unwrap()
            .iter()
            .map(|i| which[i][0])
            .collect();
        assert_eq!(drawn.len(), 18);
        assert!(drawn.is_sorted() && drawn[0] == 0.0 && drawn[17] == 2.0);
        // Or it is drawn before or after the rest of its scene by which way the camera looks.
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO);
    }

    #[test]
    fn it_fills_its_area_where_that_is_neither_small_nor_great() {
        let on = |deepest: f32| {
            let keeps = Vec4::new(deepest, 0.2, 0.0, 0.0);
            Air { keeps, ..default() }.fills(0.01)
        };
        assert!((on(0.03) - 0.0285).abs() < 1e-6);
        assert!((on(0.01) - 0.022).abs() < 1e-6 && (on(0.2) - 0.05).abs() < 1e-6);
    }

    #[test]
    fn each_light_in_it_is_told_where_it_is_and_how_bright() {
        let mut air = Air::default();
        air.lit(1, Vec3::new(0.0, 0.1, 0.0), 0.05, Vec3::X);
        assert_eq!(air.lamps[..2], [Vec4::ZERO; 2]);
        assert_eq!(air.lamps[2], Vec4::new(0.0, 0.1, 0.0, 0.05));
        assert_eq!(air.lamps[3], Vec4::new(1.0, 0.0, 0.0, 0.0));
    }
}
