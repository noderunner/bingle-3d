//! Leaves and wood in the wind (`sway` in an environment's file): a material drawn as any other, whose mesh
//! says how the wind moves each point of it (`assets-src/blender/foliage.py`). A tree's bough swings with
//! its leaves on it, and each leaf trembles about its stalk. The shader (`leaves/leaves.wesl`) moves the
//! mesh alike for the picture, for the depths drawn before it and for its shadow; and it draws a card of
//! leaves as leaves: lit by their crown's shape and not the card's, gone where the card is seen edge-on, and
//! with smooth edges where each pixel has samples of its own to smooth them with, as in a headset.
//!
//! **The rest of the client never sees it**, as with a toon material: what is drawn in it keeps its
//! `Handle<StandardMaterial>`, registered by `Toons::sway` (`toon.rs`, which keeps every material drawn by
//! a shader of ours).

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/leaves.wesl";

/// The furthest a leaf's tip may flutter, in metres: past that it leaves its twig.
pub const FLUTTER_MOST: f32 = 0.1;

/// A material that moves in the wind.
pub type LeavesMaterial = ExtendedMaterial<StandardMaterial, Leaves>;

/// What it adds to a `StandardMaterial`: how far a leaf's tip flutters, in metres (`x`). Bindless, as
/// `toon::Toon` is and for the same reason, at the same places in a group of its own.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Copy, PartialEq)]
#[data(50, LeavesTold, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
pub struct Leaves {
    pub told: Vec4,
}

/// What its shader is told.
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct LeavesTold {
    told: Vec4,
}

impl From<&Leaves> for LeavesTold {
    fn from(leaves: &Leaves) -> LeavesTold {
        LeavesTold { told: leaves.told }
    }
}

impl Leaves {
    pub fn new(flutters: f32) -> Leaves {
        Leaves {
            told: Vec4::new(flutters, 0.0, 0.0, 0.0),
        }
    }
}

impl MaterialExtension for Leaves {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn prepass_vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn prepass_fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Bevy tells only the picture's own pass whether a pixel has several samples, and the depths before
        // it must be cut out in the same ones.
        if descriptor.multisample.count == 4
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("SOFT_EDGES".into());
        }
        Ok(())
    }
}

pub struct LeavesPlugin;

impl Plugin for LeavesPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("leaves/leaves.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<LeavesMaterial>::default());
    }
}
