//! Wind over a surface (`wind` on a `look::MaterialSpec`, format 107): a material drawn as any other, its
//! light and its textures a `StandardMaterial`'s, over which a light wind blows now and then. Each gust is a
//! long, soft stream of pale threads that follows the bends of the ones before it and thins out to nothing
//! at both its ends, with fine dust carried along in it; between two of them the ground lies still. A shader
//! of our own (`wind/wind.wesl`) as a Bevy `ExtendedMaterial`.
//!
//! What it is for is the ground between a picture board's areas (`[board.areas] under`). Its lengths are the
//! table's, so the wind is as large on any board, and it goes with the map as that is drawn larger
//! (`map_zoom.rs`). Nothing in it flashes: a gust comes and goes over a second or more.
//!
//! **The rest of the client never sees it**, as with a toon material: it keeps its
//! `Handle<StandardMaterial>`, registered by `Toons::add` (`toon.rs`), and each mesh drawn in it is
//! pointed at its twin here.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use serde::Deserialize;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/wind.wesl";

/// What a look says of it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindLook {
    /// What the streams are drawn in (sRGB): [`PALE`] without.
    pub paint: Option<[f32; 3]>,
    /// Which way it blows, in degrees from the player's right, to the left as seen from above.
    #[serde(default)]
    pub toward: f32,
}

/// The streams' paint, sRGB, where the look gives none.
const PALE: [f32; 3] = [0.93, 0.90, 0.97];

impl WindLook {
    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.toward.is_finite() {
            out.push("wind: toward no number of degrees".into());
        }
        out
    }
}

/// A material the wind blows over.
pub type WindMaterial = ExtendedMaterial<StandardMaterial, Wind>;

/// What it adds to a `StandardMaterial`: the streams' paint, linear, and which way it blows (x, z).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Wind {
    #[uniform(100)]
    pub paint: Vec4,
    #[uniform(101)]
    pub toward: Vec4,
}

impl Wind {
    pub fn of(look: &WindLook) -> Wind {
        let [r, g, b] = look.paint.unwrap_or(PALE);
        let (up, along) = look.toward.to_radians().sin_cos();
        Wind {
            paint: Color::srgb(r, g, b).to_linear().to_vec4(),
            // Away from the player is -z.
            toward: Vec4::new(along, -up, 0.0, 0.0),
        }
    }
}

impl MaterialExtension for Wind {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct WindPlugin;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("wind/wind.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<WindMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_blows_the_way_the_look_says_in_the_looks_paint() {
        let wind = Wind::of(&WindLook::default());
        assert_eq!(wind.toward, Vec4::new(1.0, 0.0, 0.0, 0.0), "to the right");
        let [r, g, b] = PALE;
        assert_eq!(wind.paint, Color::srgb(r, g, b).to_linear().to_vec4());
        let away = Wind::of(&WindLook {
            paint: Some([1.0, 0.0, 0.0]),
            toward: 90.0,
        });
        assert!(away.toward.distance(Vec4::new(0.0, -1.0, 0.0, 0.0)) < 1e-6);
        assert_eq!(away.paint, Vec4::new(1.0, 0.0, 0.0, 1.0));
        let nowhere = WindLook {
            toward: f32::NAN,
            ..default()
        };
        assert_eq!(nowhere.problems(), ["wind: toward no number of degrees"]);
    }
}
