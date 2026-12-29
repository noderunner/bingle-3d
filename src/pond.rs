//! A garden's water (`waters` in an environment's file): a pond, its bed, the fish in it, and the thread of
//! water that falls into a basin. A pool is several materials that know of each other, each drawn as a part
//! of it (`Part`) by one shader (`pond/pond.wesl`):
//!
//! - its **surface** gives back what is round it, more the flatter one looks along it, and lets the rest be
//!   seen through. What it gives back is a picture of the garden taken from the pond's middle with how far
//!   off each thing in it is (`reflection`), so that a lantern on the bank stands under itself wherever one
//!   looks from; and over that the sky as it is now, with its clouds (`clouds.rs`). Ripples cross it, and
//!   rings where a fish has touched it or the thread comes down;
//! - what is **below** is seen as through water: nearer than it is, its color taken away with the depth, and
//!   the light on it gathered into a web that moves with the ripples;
//! - the **fish** are one mesh, whose points say where on which fish they are (`assets-src/blender/water.py`):
//!   the shader has each swim its own round, bent along its way, and its shadow with it;
//! - what **falls** runs down, and throws up drops.
//!
//! Nothing here costs the processor anything: each part's numbers are set once, and the shader has the time.
//! Like every material drawn by a shader of ours, these are kept by `Toons` (`toon.rs`).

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
use serde::Deserialize;

use crate::assets;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/pond.wesl";

/// The most rounds a pool's fish may have to swim.
pub const MOST_ROUNDS: usize = 2;

/// A material that is a part of a pool.
pub type PondMaterial = ExtendedMaterial<StandardMaterial, Pond>;

/// What still water in a place gives back (`[reflection]`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reflection {
    /// A picture of what stands round `from`: a disc, straight up in its middle and the horizon near its edge,
    /// its alpha how far off each thing is, a share of `reaches` metres (all of it: the sky). Its colors are
    /// shares of `bright`, in the units of the sky's cubemaps.
    pub picture: String,
    /// How the water slopes (red, green) and the web of light it throws (blue), over and over.
    pub ripples: String,
    pub from: [f32; 3],
    pub reaches: f32,
    pub bright: f32,
}

/// A pool of water in a place (`[[waters]]`), by the materials its parts are drawn in.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub surface: String,
    /// What is seen through it: without any, the water has a body of its own.
    #[serde(default)]
    pub below: Vec<String>,
    pub fish: Option<String>,
    /// The thread that falls into it.
    pub falls: Option<String>,
    /// How high it stands.
    pub level: f32,
    /// The rounds its fish swim: for each its middle and how far it reaches (x, z), in metres.
    #[serde(default)]
    pub swim: Vec<[f32; 4]>,
    /// What stands over it, close: its least x and z and its greatest, and how high its underside is.
    pub roof: Option<[f32; 4]>,
    #[serde(default)]
    pub roof_height: f32,
    /// How steep its ripples are, and how large one copy of their picture is, in metres.
    pub ripples: f32,
    pub metres: f32,
    /// How much of red, green and blue a metre of it takes, and the color (sRGB) of what floats in it.
    pub takes: [f32; 3],
    pub murk: [f32; 3],
    /// Where the thread comes down in it (x, z).
    pub stirred: Option<[f32; 2]>,
}

/// Which part of a pool a material is.
#[repr(C)]
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Surface,
    Below,
    Fish,
    Falls,
}

impl Part {
    /// What the shader calls it.
    fn def(self) -> &'static str {
        match self {
            Part::Surface => "SURFACE",
            Part::Below => "BELOW",
            Part::Fish => "FISH",
            Part::Falls => "FALLS",
        }
    }

    /// Whether what is behind it is seen through it.
    fn clear(self) -> bool {
        matches!(self, Part::Surface | Part::Falls)
    }
}

impl Reflection {
    /// What is wrong with it.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for file in [&self.picture, &self.ripples] {
            if !assets::exists(file) {
                out.push(format!("the reflection: no file {file}"));
            }
        }
        if self.reaches <= 0.0 || self.bright <= 0.0 {
            out.push("the reflection: it reaches nowhere, or is dark".into());
        }
        out
    }
}

impl Water {
    /// Its parts, by the names of their materials.
    pub fn parts(&self) -> impl Iterator<Item = (&str, Part)> {
        std::iter::once((self.surface.as_str(), Part::Surface))
            .chain(self.below.iter().map(|n| (n.as_str(), Part::Below)))
            .chain(self.fish.iter().map(|n| (n.as_str(), Part::Fish)))
            .chain(self.falls.iter().map(|n| (n.as_str(), Part::Falls)))
    }

    /// What is wrong with it, but for names no material has.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let name = &self.surface;
        if self.metres <= 0.0 || !(0.0..=0.5).contains(&self.ripples) {
            out.push(format!("{name}: ripples of no size, or steeper than 0.5"));
        }
        if self.swim.len() > MOST_ROUNDS || (self.fish.is_some() && self.swim.is_empty()) {
            out.push(format!("{name}: its fish swim 1 to {MOST_ROUNDS} rounds"));
        }
        if self.falls.is_some() && self.stirred.is_none() {
            out.push(format!("{name}: what falls comes down nowhere"));
        }
        out
    }
}

/// What a part of a pool adds to a `StandardMaterial`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
#[bind_group_data(Part)]
pub struct Pond {
    #[uniform(100)]
    pub told: PondTold,
    #[texture(101)]
    #[sampler(102)]
    pub ripples: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    pub picture: Handle<Image>,
    /// The sky as it is now: a cubemap.
    #[texture(105, dimension = "cube")]
    #[sampler(106)]
    pub sky: Handle<Image>,
    pub part: Part,
}

impl From<&Pond> for Part {
    fn from(pond: &Pond) -> Part {
        pond.part
    }
}

/// What its shader is told, colors linear, lengths in metres.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq, Default)]
pub struct PondTold {
    /// Where the picture was taken from, and how far it reaches.
    pub from: Vec4,
    /// How high the water stands, how steep its ripples are, how large a copy of them is, and how bright the
    /// picture's white is.
    pub level: Vec4,
    /// What a metre of it takes; and whether it has a body of its own.
    pub takes: Vec4,
    /// The color of what floats in it; and how many rounds its fish have.
    pub murk: Vec4,
    /// What is over it (least x, z, greatest x, z).
    pub roof: Vec4,
    pub swim: [Vec4; MOST_ROUNDS],
    /// How high the roof's underside is, and whether there is one; where the water is stirred (x, z): far off
    /// where it is not.
    pub more: Vec4,
}

impl Pond {
    pub fn new(
        water: &Water,
        given: &Reflection,
        part: Part,
        [ripples, picture, sky]: [Handle<Image>; 3],
    ) -> Pond {
        let [r, g, b] = water.murk;
        let mut swim = [Vec4::ZERO; MOST_ROUNDS];
        for (slot, round) in swim.iter_mut().zip(&water.swim) {
            *slot = Vec4::from_array(*round);
        }
        let [x, z] = water.stirred.unwrap_or([1e6; 2]);
        let roofed = if water.roof.is_some() { 1.0 } else { 0.0 };
        let bodied = if water.below.is_empty() { 1.0 } else { 0.0 };
        Pond {
            told: PondTold {
                from: Vec3::from_array(given.from).extend(given.reaches),
                level: Vec4::new(water.level, water.ripples, water.metres, given.bright),
                takes: Vec3::from_array(water.takes).extend(bodied),
                murk: Color::srgb(r, g, b)
                    .to_linear()
                    .to_vec3()
                    .extend(water.swim.len() as f32),
                roof: Vec4::from_array(water.roof.unwrap_or_default()),
                swim,
                more: Vec4::new(water.roof_height, roofed, x, z),
            },
            ripples,
            picture,
            sky,
            part,
        }
    }

    /// The material it is drawn in, made from its standard one.
    pub fn over(self, base: &StandardMaterial) -> PondMaterial {
        let mut base = base.clone();
        if self.part.clear() {
            base.alpha_mode = AlphaMode::Blend;
        }
        PondMaterial {
            base,
            extension: self,
        }
    }
}

impl MaterialExtension for Pond {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(assets::path(SHADER).into())
    }

    fn prepass_vertex_shader() -> ShaderRef {
        ShaderRef::Path(assets::path(SHADER).into())
    }

    fn prepass_fragment_shader() -> ShaderRef {
        ShaderRef::Path(assets::path(SHADER).into())
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let def = key.bind_group_data.def();
        descriptor.vertex.shader_defs.push(def.into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(def.into());
        }
        Ok(())
    }
}

pub struct PondPlugin;

impl Plugin for PondPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("pond/pond.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<PondMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn water() -> Water {
        Water {
            surface: "water".into(),
            below: vec!["bed".into()],
            fish: Some("carp".into()),
            level: -0.8,
            swim: vec![[1.0, 2.0, 3.0, 4.0]],
            ripples: 0.05,
            metres: 1.0,
            ..default()
        }
    }

    #[test]
    fn a_pool_says_what_each_of_its_materials_is() {
        let parts: Vec<_> = water().parts().map(|(n, p)| (n.to_string(), p)).collect();
        assert_eq!(
            parts,
            [
                ("water".into(), Part::Surface),
                ("bed".into(), Part::Below),
                ("carp".into(), Part::Fish)
            ]
        );
    }

    #[test]
    fn only_the_surface_and_what_falls_are_seen_through() {
        let given = Reflection::default();
        for part in [Part::Surface, Part::Below, Part::Fish, Part::Falls] {
            let made = Pond::new(&water(), &given, part, default()).over(&default());
            let blends = made.base.alpha_mode == AlphaMode::Blend;
            assert_eq!(blends, matches!(part, Part::Surface | Part::Falls));
        }
    }

    #[test]
    fn a_pool_that_cannot_be_is_told_so() {
        assert!(water().problems().is_empty());
        let still = Water {
            swim: vec![],
            ..water()
        };
        assert_eq!(still.problems().len(), 1, "fish with nowhere to swim");
        let falling = Water {
            falls: Some("thread".into()),
            ..water()
        };
        assert_eq!(falling.problems().len(), 1, "a thread with nowhere to land");
        let rough = Water {
            ripples: 2.0,
            ..water()
        };
        assert_eq!(rough.problems().len(), 1);
    }
}
