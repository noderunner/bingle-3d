//! A piece that awakens in a blizzard, for a piece whose look says `blizzard` (format 65): the
//! wind rises and snow drives across the whole board until nothing is seen but white; in it,
//! where the piece is to stand, two eyes begin to burn (`EYES`), and something laughs
//! (`LAUGHS`); then the snow is torn open round it, thins and blows away (`CLEARS`), and it
//! stands there. It is told, waited for and looked at as a piece raised out of a sea is
//! (`sea::Rising`, whose `Scene` this is): a move played meanwhile cuts it short, the camera is
//! carried to it where it follows what is played, and a player who has turned the pieces' motion
//! off sees none of it.
//!
//! Drawn by two shaders of our own: the white (`blizzard/white.wesl`), marched through a box over
//! the board and drawn over whatever stands in it, with the eyes' light in it; and the snow
//! driven through it (`blizzard/flakes.wesl`), one mesh of quads, each placed from numbers of
//! its own and the clock.
//!
//! **Nothing in it flashes**: the eyes come, burn and swell slowly, never as a strobe does.
//!
//! What is how strong when ([`Snow`]) has no systems in it.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Face, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::board::{BoardFloor, BoardOutline};
use crate::sea::{CUT, Element, Rising, Shared, Spread, Swell, linear, quads, smooth};

const WHITE_SHADER: &str = "shaders/white.wesl";
const FLAKES_SHADER: &str = "shaders/flakes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the piece is put where it stands, unseen in the white, and how long that takes.
pub const RISE_AT: f32 = 3.0;
pub const RISE: f32 = 0.8;
/// When its eyes begin to burn, and when it laughs.
const EYES: f32 = 3.5;
pub const LAUGHS: f32 = 4.4;
/// How long the laugh lasts, and how many times in a second it shakes the eyes' light.
const LAUGH: f32 = 3.0;
const SHAKES: f32 = 1.9;
/// When the snow is torn open round it.
pub const CLEARS: f32 = 7.5;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = CLEARS + 3.3;
pub const HOLDS: f32 = CLEARS + 3.0;
pub const LENGTH: f32 = CLEARS + 3.6;

const WHITE: Swell = Swell(0.1, 2.7, CLEARS + 0.2, CLEARS + 2.8);
const DRIVES: Swell = Swell(0.0, 1.5, CLEARS + 0.8, LENGTH);
const DARK: Swell = Swell(0.1, 2.5, CLEARS, CLEARS + 2.6);
const BURNS: Swell = Swell(EYES, EYES + 1.4, CLEARS + 0.3, CLEARS + 1.6);
const OPEN: (f32, f32) = (CLEARS, CLEARS + 1.8);

/// How strong each part of the blizzard is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Snow {
    /// How white the air is, and how much snow is driven through it.
    pub white: f32,
    pub drives: f32,
    pub dark: f32,
    /// How bright the eyes burn.
    pub burns: f32,
    /// How far the snow is torn open round the piece.
    pub open: f32,
}

impl Snow {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Snow {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let laughs = Swell(LAUGHS, LAUGHS + 0.4, LAUGHS + LAUGH - 0.8, LAUGHS + LAUGH).at(then);
        let shakes = 0.5 + 0.5 * (std::f32::consts::TAU * SHAKES * (then - LAUGHS)).sin();
        Snow {
            white: WHITE.at(then) * left,
            drives: DRIVES.at(then) * left,
            dark: DARK.at(then) * left,
            burns: BURNS.at(then) * (0.72 + 0.28 * laughs * shakes) * left,
            open: smooth(OPEN.0, OPEN.1, then),
        }
    }
}

// --- Materials -------------------------------------------------------------------------------

/// The white's material (`white.wesl` says what each number means).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct WhiteMaterial {
    #[uniform(0)]
    pub air: Air,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub noise: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Air {
    pub foot: Vec4,
    pub spread: Vec4,
    pub level: Vec4,
    pub keeps: Vec4,
    pub left: Vec4,
    pub right: Vec4,
    pub glow: Vec4,
}

/// Over everything that stands in it: the white is the air before it.
fn over_all(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(depth) = &mut descriptor.depth_stencil {
        depth.depth_compare = Some(CompareFunction::Always);
    }
}

impl Material for WhiteMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(WHITE_SHADER).into())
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

    fn depth_bias(&self) -> f32 {
        // After whatever else is seen through, but for the flakes.
        4.0
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The box's far sides, which are seen from inside it too.
        descriptor.primitive.cull_mode = Some(Face::Front);
        over_all(descriptor);
        Ok(())
    }
}

/// The flakes' (`flakes.wesl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FlakesMaterial {
    #[uniform(0)]
    pub flakes: Flakes,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Flakes {
    pub now: Vec4,
    pub spread: Vec4,
}

impl Material for FlakesMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(FLAKES_SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(FLAKES_SHADER).into())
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

    fn depth_bias(&self) -> f32 {
        8.0
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        // What stands in the white must not show as what it hides of them.
        over_all(descriptor);
        Ok(())
    }
}

// --- The scene ---------------------------------------------------------------------------------

/// How high the white stands over the board: well over the piece, and never lower than this.
const HIGH_LEAST: f32 = 0.2;
/// How many flakes are in the air.
const FLAKES: u32 = 6500;
/// The eyes' light where a look gives none.
const EMBER: [f32; 3] = [1.0, 0.10, 0.06];

/// A part of a blizzard, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    White(Handle<WhiteMaterial>),
    Flakes(Handle<FlakesMaterial>),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    whites: ResMut<'w, Assets<WhiteMaterial>>,
    flakes: ResMut<'w, Assets<FlakesMaterial>>,
}

/// Gives a blizzard just begun its parts, nothing of them to be seen yet.
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (outline, floor): (Res<BoardOutline>, Res<BoardFloor>),
    begun: Query<(Entity, &Rising, &Transform), Added<Rising>>,
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    for (entity, rising, foot) in &begun {
        let Element::Blizzard(look) = &rising.element else {
            continue;
        };
        let spread = Spread::over(&outline.0, floor.0, foot.translation.xz(), rising.tall);
        let high = HIGH_LEAST.max(rising.tall * 2.2);
        let lies = Vec4::new(
            spread.middle.x,
            spread.middle.y,
            spread.half.x,
            spread.half.y,
        );
        let eye = |i: usize| rising.eyes.get(i).map_or(Vec4::ZERO, |eye| eye.extend(1.0));
        let white = makers.whites.add(WhiteMaterial {
            air: Air {
                foot: Vec4::ZERO,
                spread: lies,
                level: Vec4::new(0.0, 0.0, high, 0.0),
                keeps: Vec4::new(rising.reach, rising.tall, spread.board.x, spread.board.y),
                left: eye(0),
                right: eye(1),
                glow: linear(look.glow.unwrap_or(EMBER)).extend(0.0),
            },
            noise: shared.noise.clone(),
        });
        let snow = makers.flakes.add(FlakesMaterial {
            flakes: Flakes {
                now: Vec4::new(0.0, 0.0, high, 0.0),
                spread: lies,
            },
        });
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        commands.spawn((
            Name::new("Blizzard"),
            Part::White(white.clone()),
            Mesh3d(meshes.add(Cuboid::new(2.0 * spread.half.x, high, 2.0 * spread.half.y))),
            MeshMaterial3d(white),
            Transform::from_xyz(spread.middle.x, high / 2.0, spread.middle.y),
            unseen.clone(),
            ChildOf(entity),
        ));
        commands.spawn((
            Name::new("Snow"),
            Part::Flakes(snow.clone()),
            Mesh3d(meshes.add(quads(&[FLAKES]))),
            MeshMaterial3d(snow),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
    }
}

/// Draws each blizzard as it is now.
fn draw(
    makers: Option<Makers>,
    scenes: Query<(&Rising, &GlobalTransform)>,
    parts: Query<(&Part, &ChildOf)>,
) {
    let Some(mut makers) = makers else {
        return;
    };
    for (part, of) in &parts {
        let Ok((rising, foot)) = scenes.get(of.0) else {
            continue;
        };
        let snow = Snow::at(rising.secs, rising.cut);
        match part {
            Part::White(handle) => {
                if let Some(mut m) = makers.whites.get_mut(handle) {
                    m.air.foot = foot.translation().extend(rising.secs);
                    m.air.level.x = snow.white;
                    m.air.level.y = snow.open;
                    m.air.glow.w = snow.burns;
                }
            }
            Part::Flakes(handle) => {
                if let Some(mut m) = makers.flakes.get_mut(handle) {
                    m.flakes.now.x = rising.secs;
                    m.flakes.now.y = snow.drives;
                }
            }
        }
    }
}

pub struct BlizzardPlugin;

impl Plugin for BlizzardPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                WHITE_SHADER,
                include_bytes!("blizzard/white.wesl").as_slice(),
            ),
            (
                FLAKES_SHADER,
                include_bytes!("blizzard/flakes.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<WhiteMaterial>::default(),
            MaterialPlugin::<FlakesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn a_blizzard_hides_all_shows_eyes_then_the_piece_and_leaves_nothing() {
        assert_eq!(Snow::at(0.0, None), Snow::default());
        let end = Snow::at(LENGTH, None);
        assert_eq!(
            (end.white, end.drives, end.dark, end.burns),
            (0.0, 0.0, 0.0, 0.0)
        );
        // The piece is put there only once nothing is seen, and nothing is until it laughs its
        // last.
        for t in moments().filter(|t| (RISE_AT..CLEARS).contains(t)) {
            let now = Snow::at(t, None);
            assert!(now.white == 1.0 && now.open == 0.0, "at {t}");
        }
        const { assert!(RISE_AT + RISE < CLEARS) };
        // The eyes burn in the white alone, before it laughs.
        assert_eq!(Snow::at(EYES, None).burns, 0.0);
        assert!(Snow::at(LAUGHS, None).burns > 0.2);
        const { assert!(LAUGHS + LAUGH <= CLEARS) };
        // It is opened round the piece before the last of it is gone.
        assert!(Snow::at(OPEN.1, None).white > 0.0);
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn a_blizzard_cut_short_fades_from_where_it_was() {
        let mut last = Snow::at(5.0, Some(5.0));
        assert_eq!(last, Snow::at(5.0, None));
        for i in 1..=20 {
            let now = Snow::at(5.0 + CUT * i as f32 / 20.0, Some(5.0));
            assert!(now.white <= last.white && now.burns <= last.burns);
            last = now;
        }
        assert_eq!(last, Snow::default());
    }

    #[test]
    fn the_eyes_never_flash() {
        // They swell no more than twice in a second, and never by more than a third.
        for t in moments().filter(|t| (LAUGHS + 0.4..CLEARS).contains(t)) {
            let now = Snow::at(t, None).burns;
            assert!((0.68..=1.0).contains(&now), "{now} at {t}");
        }
        const { assert!(SHAKES <= 2.0) };
    }
}
