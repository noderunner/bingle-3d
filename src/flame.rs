//! A material that burns (`shading = "flame"` on a `look::MaterialSpec`): a flame's mesh drawn
//! as a cel is inked, in the look's two paints (its `tint` the dark body, its `glow` the light
//! licking up it and along its edge), and moved every frame, each tongue leaning and flickering
//! at a pace of its own. A shader of our own (`flame/flame.wesl`, which says what it asks of a
//! mesh: texture coordinates that say how high on the flame a vertex is, and of which tongue).
//! No light falls on it, it casts no shadow and has no depth prepass (it moves in the vertex
//! shader), and no line is drawn round it (`board::Tools::piece_kit`): it is light.
//!
//! **A place's fire is not inked** (`airy`, `Toons::add_to_place`: an environment's hearth): the
//! same mesh, moved the same way, drawn as the light it is, seen through and brightest where it
//! is thickest, its `tint` the color its tongues go out in.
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
    /// Light, laid over what is behind it, in place of a body cut out in ink.
    pub airy: bool,
}

impl FlameMaterial {
    /// The flame a material made from a look is drawn as (`Flame::of`), inked or airy.
    pub fn of(base: &StandardMaterial, airy: bool) -> FlameMaterial {
        let mut flame = Flame::of(base);
        flame.motion.z = f32::from(u8::from(airy));
        FlameMaterial { flame, airy }
    }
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

    fn alpha_mode(&self) -> AlphaMode {
        if self.airy {
            AlphaMode::Premultiplied
        } else {
            AlphaMode::Opaque
        }
    }

    // It is moved in the vertex shader, which a prepass of Bevy's own would not know.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// How a flame burns for a count against the count at which it burns its fullest (a tally's
/// `burns`, `tallies.rs`): told to the shader in the mesh's tag ([`Burning::tag`]), and its
/// part's size, about the flame's root.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burning {
    /// The mesh's tag: 0 (none) burns full, [`SMOKE`] is a wisp of smoke, and from [`LOW`] up
    /// a flame as strong as the tag is over [`LOW`], in thousandths.
    pub tag: u32,
    /// How wide (across) and how tall (up) the flame is drawn against its model.
    pub across: f32,
    pub up: f32,
}

/// The tag of a flame that is only smoke, and of the weakest that burns.
pub const SMOKE: u32 = 1;
pub const LOW: u32 = 2;

/// How small the weakest flame is against the fullest: across, and up.
const LEAST_ACROSS: f32 = 0.55;
const LEAST_UP: f32 = 0.4;
/// How thin and how tall a wisp of smoke is against the fullest flame.
const SMOKE_ACROSS: f32 = 0.3;
const SMOKE_UP: f32 = 0.95;

impl Burning {
    /// A flame for `count` where `full` is its fullest; none is smoke, and more is no fuller.
    pub fn of(count: u32, full: u32) -> Burning {
        if count == 0 {
            return Burning {
                tag: SMOKE,
                across: SMOKE_ACROSS,
                up: SMOKE_UP,
            };
        }
        let strength = count.min(full.max(1)) as f32 / full.max(1) as f32;
        Burning {
            tag: LOW + (strength * 1000.0).round() as u32,
            across: LEAST_ACROSS + (1.0 - LEAST_ACROSS) * strength,
            up: LEAST_UP + (1.0 - LEAST_UP) * strength,
        }
    }

    /// Where a part burning so is put, its model's root (where its flame rises from) at
    /// `root` high: scaled about its middle and its root, so it rises from where it did.
    pub fn transform(self, root: f32) -> Transform {
        Transform::from_xyz(0.0, root * (1.0 - self.up), 0.0).with_scale(Vec3::new(
            self.across,
            self.up,
            self.across,
        ))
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
    fn a_flame_burns_as_strong_as_its_count_to_its_fullest_and_none_is_smoke() {
        let smoke = Burning::of(0, 20);
        assert_eq!(smoke.tag, SMOKE);
        let one = Burning::of(1, 20);
        let half = Burning::of(10, 20);
        let full = Burning::of(20, 20);
        assert_eq!(one.tag, LOW + 50);
        assert_eq!(half.tag, LOW + 500);
        assert_eq!(full.tag, LOW + 1000);
        assert!(one.up < half.up && half.up < full.up && full.up == 1.0);
        assert!(one.across < half.across && full.across == 1.0);
        // No fuller past it.
        assert_eq!(Burning::of(31, 20), full);
        // Smoke is thinner than the weakest flame.
        assert!(smoke.across < one.across);
        // A part scaled about its root still rises from it.
        let at = half.transform(0.04);
        assert!((at.transform_point(Vec3::new(0.0, 0.04, 0.0)).y - 0.04).abs() < 1e-6);
    }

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

    #[test]
    fn a_piece_s_flame_is_inked_and_a_place_s_is_light() {
        let base = StandardMaterial::default();
        let inked = FlameMaterial::of(&base, false);
        let airy = FlameMaterial::of(&base, true);
        assert_eq!(inked.alpha_mode(), AlphaMode::Opaque);
        assert_eq!(airy.alpha_mode(), AlphaMode::Premultiplied);
        // The shader is told too, and nothing else of it changes.
        assert_eq!((inked.flame.motion.z, airy.flame.motion.z), (0.0, 1.0));
        assert_eq!(
            (inked.flame.body, inked.flame.hot),
            (airy.flame.body, airy.flame.hot)
        );
    }
}
