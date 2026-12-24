//! Outer space, as a material (`space` on a `look::MaterialSpec`, format 88): what is drawn in it is a
//! window with the stars behind it. Clouds of two colors turn over slowly in the dark, stars twinkle at
//! three depths, a shooting star crosses now and then, and the look's worlds hang there and turn. A
//! shader of our own (`space/space.wesl`) follows each point's own line of sight on beyond the sheet, so
//! all of it lies as deep as it looks from wherever the camera is and to each eye of a headset, and
//! nothing is there but the sheet itself. It takes no light and no shadow.
//!
//! What it is for is a picture board whose areas all stand higher than the picture (`[board.areas]
//! under`): they are then adrift in it.
//!
//! **The rest of the client never sees it**, as with a toon material: it keeps its
//! `Handle<StandardMaterial>`, registered by `Toons::add` (`toon.rs`), and each mesh drawn in it is
//! pointed at its twin here.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use serde::Deserialize;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/space.wesl";

/// The most worlds a look may hang in it, how large each may be and how far under the sheet the top of
/// it may lie (metres): the shader has room for so many, and one farther off than that would never be
/// seen under the sheet it is given a place in.
pub const MOST_WORLDS: usize = 8;
pub const RADII: std::ops::RangeInclusive<f32> = 0.002..=0.5;
pub const DEEPEST: f32 = 1.0;

/// What a look says of it. Colors are sRGB, lengths metres.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpaceLook {
    /// The dark between the stars ([`DARK`] without), and the two clouds' colors, the far one's first
    /// ([`CLOUDS`] without).
    pub dark: Option<[f32; 3]>,
    pub clouds: Option<[[f32; 3]; 2]>,
    /// What hangs there.
    #[serde(default)]
    pub worlds: Vec<WorldLook>,
}

/// A world hanging in it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldLook {
    /// Where on the sheet it lies under: to the right of its middle, and towards the first seat.
    pub at: [f32; 2],
    pub radius: f32,
    /// How far under the sheet its top lies.
    #[serde(default)]
    pub deep: f32,
    pub ground: [f32; 3],
    /// The light of its air along its lit side; none without.
    pub air: Option<[f32; 3]>,
    /// Its ground is cut into hexagons.
    #[serde(default)]
    pub tiled: bool,
}

const DARK: [f32; 3] = [0.04, 0.035, 0.07];
const CLOUDS: [[f32; 3]; 2] = [[0.42, 0.22, 0.62], [0.12, 0.42, 0.55]];

impl SpaceLook {
    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.worlds.len() > MOST_WORLDS {
            out.push(format!("space: at most {MOST_WORLDS} worlds"));
        }
        for world in &self.worlds {
            if !RADII.contains(&world.radius)
                || !(0.0..=DEEPEST).contains(&world.deep)
                || !world.at.iter().all(|v| v.is_finite())
            {
                out.push(format!(
                    "space: a world from {} to {} metres in radius, and at most {DEEPEST} under the sheet",
                    RADII.start(),
                    RADII.end()
                ));
            }
        }
        out
    }
}

/// A material that is a window on outer space.
pub type SpaceMaterial = ExtendedMaterial<StandardMaterial, Space>;

/// What it adds to a `StandardMaterial`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Space {
    #[uniform(100)]
    pub sky: Sky,
}

/// All of it as the shader is told it, colors linear, lengths in metres of the sheet's own space.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct Sky {
    /// The dark, and how many worlds there are.
    pub dark: Vec4,
    pub clouds: [Vec4; 2],
    pub worlds: [World; MOST_WORLDS],
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq, Default)]
pub struct World {
    /// Its middle, and its radius.
    pub at: Vec4,
    /// Its ground, and whether that is cut into hexagons.
    pub ground: Vec4,
    /// Its air, and where its own pattern begins.
    pub air: Vec4,
}

impl Space {
    pub fn of(look: &SpaceLook) -> Space {
        let paint =
            |[r, g, b]: [f32; 3], w: f32| Color::srgb(r, g, b).to_linear().to_vec3().extend(w);
        let mut worlds = [World::default(); MOST_WORLDS];
        for (i, (slot, world)) in worlds.iter_mut().zip(&look.worlds).enumerate() {
            let [x, z] = world.at;
            *slot = World {
                at: Vec4::new(x, -world.deep - world.radius, z, world.radius),
                ground: paint(world.ground, if world.tiled { 1.0 } else { 0.0 }),
                air: paint(world.air.unwrap_or_default(), i as f32 * 1.7),
            };
        }
        let many = look.worlds.len().min(MOST_WORLDS);
        Space {
            sky: Sky {
                dark: paint(look.dark.unwrap_or(DARK), many as f32),
                clouds: look.clouds.unwrap_or(CLOUDS).map(|c| paint(c, 0.0)),
                worlds,
            },
        }
    }
}

impl MaterialExtension for Space {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct SpacePlugin;

impl Plugin for SpacePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("space/space.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<SpaceMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(radius: f32, deep: f32) -> WorldLook {
        WorldLook {
            at: [0.1, -0.05],
            radius,
            deep,
            ground: [0.4, 0.5, 0.3],
            tiled: true,
            ..default()
        }
    }

    #[test]
    fn a_world_hangs_wholly_under_the_sheet_it_is_seen_through() {
        let look = SpaceLook {
            worlds: vec![world(0.05, 0.02), world(0.03, 0.0)],
            ..default()
        };
        assert!(look.problems().is_empty(), "{:?}", look.problems());
        let sky = Space::of(&look).sky;
        assert_eq!(sky.dark.w, 2.0);
        for (seen, said) in sky.worlds.iter().zip(&look.worlds) {
            assert_eq!([seen.at.x, seen.at.z], said.at);
            assert!((seen.at.y + seen.at.w + said.deep).abs() < 1e-6, "its top");
            assert_eq!(seen.ground.w, 1.0, "cut into hexagons");
        }
        assert_eq!(sky.worlds[2], World::default(), "and no more");
    }

    #[test]
    fn a_world_too_large_too_small_or_too_far_off_and_too_many_are_problems() {
        for wrong in [
            world(0.0, 0.1),
            world(0.6, 0.1),
            world(0.05, 1.5),
            world(0.05, -0.1),
        ] {
            let look = SpaceLook {
                worlds: vec![wrong],
                ..default()
            };
            assert_eq!(look.problems().len(), 1, "{look:?}");
        }
        let look = SpaceLook {
            worlds: vec![world(0.05, 0.1); MOST_WORLDS + 1],
            ..default()
        };
        assert_eq!(look.problems(), ["space: at most 8 worlds"]);
    }
}
