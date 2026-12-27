//! A material that is a rift (`shading = "rift"` on a `look::MaterialSpec`, format 97): a hole torn in the
//! air, and what is behind it. Nothing of it lies on the surface it is drawn on. Each point of that looks on
//! along its own line of sight, through layers of cloud that wind down a throat, past stars at three depths,
//! to a light far off at its end, so what is seen moves behind the rift's edge as whoever looks does, and is
//! right for each eye of a headset. Its `glow` is the light it is torn with, linear: brightest along the
//! edge, licking in from there. Its `tint` is the dark it opens on. A shader of our own (`rift/rift.wesl`,
//! which says what it asks of a mesh: texture coordinates that say where on the rift each corner is).
//!
//! The mesh is moved as any other is, so a rift may be a part of a piece on a skeleton, which tears it open
//! and shuts it: what is behind grows and shrinks with it. No light falls on it and it casts no shadow, and
//! no line is drawn round it (`MaterialSpec::alight`): its edge is its own. It is opaque, and in the depth
//! prepass.
//!
//! **The rest of the client never sees it**, as with a flame (`flame.rs`).

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/rift.wesl";

/// The light of a rift whose look gives it none.
const LIGHT: Vec3 = Vec3::new(0.42, 0.24, 1.3);

/// A rift's material: what its shader is told.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, PartialEq)]
pub struct RiftMaterial {
    #[uniform(0)]
    pub rift: Rift,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Rift {
    /// The dark behind it, and the light it is torn with, linear.
    pub deep: Vec4,
    pub hot: Vec4,
}

impl RiftMaterial {
    /// The rift a material made from a look is drawn as.
    pub fn of(base: &StandardMaterial) -> RiftMaterial {
        let glow = base.emissive.to_vec4().truncate();
        let hot = if glow.max_element() > 0.0 {
            glow
        } else {
            LIGHT
        };
        RiftMaterial {
            rift: Rift {
                deep: base.base_color.to_linear().to_vec4(),
                hot: hot.extend(1.0),
            },
        }
    }
}

impl Material for RiftMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct RiftPlugin;

impl Plugin for RiftPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("rift/rift.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<RiftMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rift_is_its_materials_color_and_glow_or_a_light_of_our_own() {
        let said = RiftMaterial::of(&StandardMaterial {
            base_color: Color::linear_rgb(0.01, 0.02, 0.05),
            emissive: LinearRgba::rgb(0.2, 1.0, 0.3),
            ..default()
        });
        assert_eq!(said.rift.deep, Vec4::new(0.01, 0.02, 0.05, 1.0));
        assert_eq!(said.rift.hot, Vec4::new(0.2, 1.0, 0.3, 1.0));
        let unsaid = RiftMaterial::of(&StandardMaterial::default());
        assert_eq!(unsaid.rift.hot.truncate(), LIGHT);
    }
}
