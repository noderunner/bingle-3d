//! A material that is an engine at work (`shading = "engine"` on a `look::MaterialSpec`, format 91): a
//! column of plasma in a flask, the coils round it, the globe it rises to and the light all of it throws
//! on the ground, drawn as light and moved every frame. Its `glow` is the plasma's light, linear, and its
//! `tint` the metal and the glass. Every [`PERIOD`] a pulse runs up the column, lights each coil as it
//! passes and is taken in by the globe, which flares and dies down slowly; between them it only simmers.
//! A shader of our own (`engine/engine.wesl`, which says what it asks of a mesh: texture coordinates that
//! say what each corner is of). No light falls on it, it casts no shadow, and no line is drawn round it:
//! it is light.
//!
//! What stands near is lit by a lamp that follows the same pulse ([`globe`], `landmarks.rs`), whose sums
//! the shader does as well: **the two must say the same**. Nothing flashes: the globe takes half a second
//! to flare and the rest of the pulse to die down.
//!
//! **The rest of the client never sees it**, as with a flame (`flame.rs`).

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/engine.wesl";

/// How long from one pulse to the next, in seconds: a part of the hour a shader's clock starts again
/// after, so that nothing jumps as it does.
pub const PERIOD: f32 = 4.5;
/// How long a pulse takes from the flask's floor to the globe, how long the globe then takes to flare, and
/// how soon it dies down (its light is a third of it after so long).
const RUN: f32 = 1.5;
const FLARE: f32 = 0.55;
const DIES: f32 = 0.95;

/// The light of an engine whose look gives it none.
const LIGHT: Vec3 = Vec3::new(0.55, 0.16, 1.5);

/// How bright the globe is (0 to 1), so many seconds after the clock began.
pub fn globe(secs: f32) -> f32 {
    let since = secs.rem_euclid(PERIOD) - RUN;
    // What is left of the last one runs on until the next takes over from it.
    let past = if since < 0.0 { since + PERIOD } else { since };
    let left = (-(past - FLARE).max(0.0) / DIES).exp();
    let up = crate::sea::smooth(0.0, FLARE, past);
    let before = (-(PERIOD - FLARE) / DIES).exp();
    before + (left - before).max(0.0) * up
}

/// An engine's material: what its shader is told.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, PartialEq)]
pub struct EngineMaterial {
    #[uniform(0)]
    pub engine: Engine,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Engine {
    /// The metal and the glass, and the light, linear.
    pub body: Vec4,
    pub hot: Vec4,
    /// [`PERIOD`], [`RUN`], [`FLARE`] and [`DIES`].
    pub beat: Vec4,
}

impl EngineMaterial {
    /// The engine a material made from a look is drawn as.
    pub fn of(base: &StandardMaterial) -> EngineMaterial {
        let glow = base.emissive.to_vec4().truncate();
        let hot = if glow.max_element() > 0.0 {
            glow
        } else {
            LIGHT
        };
        EngineMaterial {
            engine: Engine {
                body: base.base_color.to_linear().to_vec4(),
                hot: hot.extend(1.0),
                beat: Vec4::new(PERIOD, RUN, FLARE, DIES),
            },
        }
    }
}

impl Material for EngineMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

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

    /// It hides itself where it is behind itself: what is seen through (the glass) is drawn last, by the
    /// order of its triangles.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        Ok(())
    }
}

pub struct EnginePlugin;

impl Plugin for EnginePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("engine/engine.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<EngineMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_globe_flares_once_a_pulse_and_never_flashes() {
        let steps = (PERIOD * 100.0) as u32;
        let at = |i: u32| globe(i as f32 / 100.0);
        // It goes up once and down once, by no more than a few hundredths at a time, the end of one
        // pulse running into the next.
        let ups = (0..steps)
            .filter(|i| at(*i + 1) > at(*i) && at(*i) <= at((*i + steps - 1) % steps))
            .count();
        assert_eq!(ups, 1);
        for i in 0..steps {
            assert!((at(i + 1) - at(i)).abs() < 0.045, "{i}");
            assert!((0.0..=1.0).contains(&at(i)));
        }
        assert!(globe(RUN + FLARE) > 0.99 && globe(RUN) < 0.05);
        // The clock a shader reads starts again every hour, and nothing is seen of that.
        assert_eq!(3600.0 % PERIOD, 0.0);
    }

    #[test]
    fn an_engine_is_its_materials_color_and_glow_or_a_light_of_our_own() {
        let said = EngineMaterial::of(&StandardMaterial {
            base_color: Color::linear_rgb(0.1, 0.2, 0.3),
            emissive: LinearRgba::rgb(0.5, 0.1, 1.4),
            ..default()
        });
        assert_eq!(said.engine.body, Vec4::new(0.1, 0.2, 0.3, 1.0));
        assert_eq!(said.engine.hot, Vec4::new(0.5, 0.1, 1.4, 1.0));
        let unsaid = EngineMaterial::of(&StandardMaterial::default());
        assert_eq!(unsaid.engine.hot.truncate(), LIGHT);
    }
}
