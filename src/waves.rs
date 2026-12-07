//! Water that moves near its shore (`waves` on a `look::MaterialSpec`): a material drawn as any
//! other, its light and textures a `StandardMaterial`'s, with pale crests coming in slowly
//! towards the shore over it, where a picture of its own says (its field: white at the shore,
//! fading to black as far out as the waves reach, and black wherever there are none). A
//! shader of our own (`waves/waves.wesl`) as a Bevy `ExtendedMaterial` of one.
//!
//! **The rest of the client never sees it**, as with a toon material: what is drawn in it keeps
//! its `Handle<StandardMaterial>`, registered by `Toons::add` (`toon.rs`, which keeps every
//! material drawn by a shader of ours), and each mesh drawn in it is pointed at its twin here.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/waves.wesl";

/// A material whose water moves near its shore.
pub type WavesMaterial = ExtendedMaterial<StandardMaterial, Waves>;

/// What it adds to a `StandardMaterial`: where the waves are, over the mesh's own texture
/// coordinates, as its color texture lies.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Waves {
    #[texture(100)]
    #[sampler(101)]
    pub field: Handle<Image>,
}

impl MaterialExtension for Waves {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct WavesPlugin;

impl Plugin for WavesPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("waves/waves.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<WavesMaterial>::default());
    }
}
