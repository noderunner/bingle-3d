//! A material that burns (`shading = "flame"` on a `look::MaterialSpec`): a flame's mesh drawn
//! as a cel is inked, in the look's two paints (its `tint` the dark body, its `glow` the light
//! licking up it and along its edge), and moved every frame, each tongue leaning and flickering
//! at a pace of its own. A shader of our own (`flame/flame.wesl`, which says what it asks of a
//! mesh: texture coordinates that say how high on the flame a vertex is, and of which tongue).
//! No light falls on it, it casts no shadow and has no depth prepass (it moves in the vertex
//! shader), and no line is drawn round it (`board::Tools::piece_kit`): it is light.
//!
//! **The rest of the client never sees it**, as with a toon material: a part keeps its
//! `Handle<StandardMaterial>`, registered by `Toons::add` (`toon.rs`, which keeps every
//! material drawn by a shader of ours), and each mesh drawn in it is pointed at its twin here.
//! A see-through copy is a plain material in the look's `tint`, glowing its `glow`.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/flame.wesl";

/// The light of a flame whose look gives it none, against its body: lighter, towards violet.
const LIGHT: Vec3 = Vec3::new(0.32, 0.12, 0.6);

/// A flame's material: its paints and its motion (`flame.wesl` says what each means).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, PartialEq)]
pub struct FlameMaterial {
    #[uniform(0)]
    pub flame: Flame,
}

/// What the shader is told.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Flame {
    pub body: Vec4,
    pub hot: Vec4,
    pub motion: Vec4,
}

impl Flame {
    /// The flame a material made from a look is drawn as: its color the body, its glow the
    /// light (or one of our own, where it has none).
    pub fn of(base: &StandardMaterial) -> Flame {
        let body = base.base_color.to_linear().to_vec4();
        let glow = base.emissive.to_vec4();
        let hot = if glow.truncate().max_element() > 0.0 {
            glow.truncate()
        } else {
            body.truncate() + LIGHT
        };
        Flame {
            body: body.truncate().extend(1.0),
            hot: hot.extend(1.0),
            motion: Vec4::new(1.0, 1.0, 0.0, 0.0),
        }
    }
}

impl Material for FlameMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    // It is moved in the vertex shader, which a prepass of Bevy's own would not know.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub struct FlamePlugin;

impl Plugin for FlamePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("flame/flame.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<FlameMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flame_is_its_materials_color_and_glow_or_a_light_of_our_own() {
        let said = Flame::of(&StandardMaterial {
            base_color: Color::linear_rgb(0.01, 0.0, 0.02),
            emissive: LinearRgba::rgb(0.5, 0.1, 1.4),
            ..default()
        });
        assert_eq!(said.body, Vec4::new(0.01, 0.0, 0.02, 1.0));
        assert_eq!(said.hot, Vec4::new(0.5, 0.1, 1.4, 1.0));
        let unsaid = Flame::of(&StandardMaterial {
            base_color: Color::linear_rgb(0.01, 0.0, 0.02),
            ..default()
        });
        assert!(unsaid.hot.truncate().min_element() > unsaid.body.truncate().max_element());
    }
}
