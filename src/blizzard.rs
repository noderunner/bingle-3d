//! A piece that awakens in a blizzard, for a piece whose look says `blizzard` (format 65): the
//! wind rises over the area it is called up in, its ground whitens, and snow whirls up from it into a
//! column that nothing is seen through; in it, where the piece is to stand, two eyes begin to burn
//! (`EYES`), and something laughs (`LAUGHS`); then the snow is torn open round it, thins and blows away
//! (`CLEARS`), and it stands there. It is told, waited for and looked at as a piece raised out of a sea is
//! (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it short, the camera is
//! carried to it where it follows what is played, and a player who has turned the pieces' motion
//! off sees none of it.
//!
//! The column is air (`air.rs`), lit from inside by the eyes, so that it is a column from every side
//! and from above, and is behind whatever stands before it. Two shaders of our own draw the rest: the
//! snow that settles on the area, and on no more than that (`blizzard/drift.wesl`), and what flies
//! (`blizzard/flakes.wesl`), one mesh of quads, each placed from numbers of its own and the clock: the
//! flakes, which wheel round the piece, and its eyes, which burn through what is before them.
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
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::air::{AirMaterial, Airs};
use crate::masque::counted;
use crate::plot::Plots;
use crate::sea::{CUT, Element, Rising, Shared, Swell, linear, smooth};
use crate::umbra::scene_material;

const DRIFT_SHADER: &str = "shaders/drift.wesl";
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
const LIES: Swell = Swell(0.2, 2.6, CLEARS + 1.2, LENGTH - 0.1);
const DARK: Swell = Swell(0.1, 2.5, CLEARS, CLEARS + 2.6);
const BURNS: Swell = Swell(EYES, EYES + 1.4, CLEARS + 0.3, CLEARS + 1.6);
const OPEN: (f32, f32) = (CLEARS, CLEARS + 1.8);

/// How strong each part of the blizzard is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Snow {
    /// How white the air is, and how much snow is driven through it.
    pub white: f32,
    pub drives: f32,
    /// How much of it lies on the ground.
    pub lies: f32,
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
            lies: LIES.at(then) * left,
            dark: DARK.at(then) * left,
            burns: BURNS.at(then) * (0.72 + 0.28 * laughs * shakes) * left,
            open: smooth(OPEN.0, OPEN.1, then),
        }
    }
}

// --- Materials -------------------------------------------------------------------------------

/// What the snow's two shaders are told (`flakes.wesl` says what each number means).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Drift {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far the column does, and how high that is.
    pub size: Vec4,
    /// How much snow flies, how much lies, how far it is torn open, and how bright the eyes burn.
    pub level: Vec4,
    /// Where its eyes are from its foot, and whether each is there (1).
    pub eyes: [Vec4; 2],
    /// Their light, linear.
    pub glow: Vec4,
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// The snow's on the ground.
    DriftMaterial,
    drift: Drift,
    false,
    DRIFT_SHADER,
    2.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The flakes', and the eyes'.
    FlakesMaterial,
    drift: Drift,
    true,
    FLAKES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- The scene ---------------------------------------------------------------------------------

/// How many flakes are in the air, and eyes in it.
const FLYING: [u32; 2] = [1900, 2];
/// How far the column reaches about the piece at least, in how tall that is, and how high it stands.
const WIDE_LEAST: f32 = 0.42;
const HIGH: f32 = 2.0;
/// How thick it is (how much of the light through as much of it as it reaches is lost, as a power of e),
/// and its color where only the room lights it. Nothing is seen through it.
const THICK: f32 = 8.0;
const SNOWY: Vec3 = Vec3::new(0.062, 0.084, 0.118);
/// How bright the eyes are in it.
const IN_SNOW: f32 = 0.85;
/// The eyes' light where a look gives none.
const EMBER: [f32; 3] = [1.0, 0.10, 0.06];

/// A part of a blizzard, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Column(Handle<AirMaterial>),
    Drift(Handle<DriftMaterial>),
    Flakes(Handle<FlakesMaterial>),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    drifts: ResMut<'w, Assets<DriftMaterial>>,
    flakes: ResMut<'w, Assets<FlakesMaterial>>,
}

/// How far the column reaches about a piece, and how high it stands.
fn column(fills: f32, tall: f32) -> (f32, f32) {
    let wide = fills.max(tall * WIDE_LEAST);
    (wide, tall * HIGH)
}

/// The mesh of what flies, each eye told which it is.
fn flying_quads() -> Mesh {
    counted(&FLYING, &[1])
}

/// Gives a blizzard just begun its parts, nothing of them to be seen yet.
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform>,
) {
    let (Some(shared), Some(mut makers), Some(mut meshes), Some(mut airs)) =
        (shared, makers, meshes, airs)
    else {
        return;
    };
    for (entity, rising, foot, on) in &begun {
        let Element::Blizzard(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(foot.translation, |b| b.transform_point(foot.translation));
        let plot = plots.of(rising, foot.translation, on.0, world);
        let (column, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((
            Name::new("Blizzard"),
            Part::Column(column),
            air,
            ChildOf(entity),
        ));
        let eye = |i: usize| rising.eyes.get(i).map_or(Vec4::ZERO, |eye| eye.extend(1.0));
        let drift = Drift {
            size: Vec4::new(rising.reach, rising.tall, rising.reach, rising.tall),
            eyes: [eye(0), eye(1)],
            glow: linear(look.glow.unwrap_or(EMBER)).extend(0.0),
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (middle, half) = plot.sheet();
        let lying = makers.drifts.add(DriftMaterial {
            drift,
            noise: shared.noise.clone(),
            inside: plot.inside.clone(),
        });
        commands.spawn((
            Name::new("Snow on the ground"),
            Part::Drift(lying.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, half))),
            MeshMaterial3d(lying),
            Transform::from_xyz(middle.x, 0.0, middle.y),
            unseen.clone(),
            ChildOf(entity),
        ));
        let flying = makers.flakes.add(FlakesMaterial {
            drift,
            noise: shared.noise.clone(),
            inside: plot.inside.clone(),
        });
        commands.spawn((
            Name::new("Snow in the air"),
            Part::Flakes(flying.clone()),
            Mesh3d(meshes.add(flying_quads())),
            MeshMaterial3d(flying),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
    }
}

/// Draws each blizzard as it is now.
fn draw(
    (makers, airs): (Option<Makers>, Option<Airs>),
    scenes: Query<(&Rising, &GlobalTransform)>,
    parts: Query<(&Part, &ChildOf)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (part, of) in &parts {
        let Ok((rising, foot)) = scenes.get(of.0) else {
            continue;
        };
        let snow = Snow::at(rising.secs, rising.cut);
        let (secs, tall) = (rising.secs, rising.tall);
        let foot = foot.translation();
        let now = |m: &mut Drift| {
            let fills = crate::air::fills(m.keeps.x, rising.reach);
            let (wide, high) = column(fills, tall);
            m.foot = foot.extend(secs);
            m.size = Vec4::new(rising.reach, tall, wide, high);
            m.level = Vec4::new(snow.drives, snow.lies, snow.open, snow.burns);
        };
        match part {
            Part::Column(handle) => airs.now(handle, foot, secs, |air| {
                let (wide, high) = column(air.fills(rising.reach), tall);
                // It rises from the ground as the wind does, and is blown wider as it is torn open.
                let up = smooth(0.0, 0.8, snow.white) * high;
                let blown = 1.0 + 0.45 * snow.open;
                air.shape = Vec4::new(wide * 0.85 * blown, wide * 1.35 * blown, 0.0, up.max(1e-4));
                let round = snow.open * wide * 1.1;
                air.piece = Vec4::new(tall, wide * 0.8, snow.open, round);
                air.body = SNOWY.extend(THICK * snow.white * (1.0 - 0.6 * snow.open) / wide);
                // Wheeling, drawn out along the way it goes, and rising.
                air.moves = Vec4::new(1.9 * secs, 0.16 * tall * secs, 0.62 / wide, 0.70);
                air.grain.y = 1.7;
                air.grain.w = 0.7;
                air.lays = Vec4::new(0.0, 0.0, 1.0, 2.2);
                let look = match &rising.element {
                    Element::Blizzard(look) => look.glow,
                    _ => None,
                };
                let light = linear(look.unwrap_or(EMBER)) * IN_SNOW * snow.burns;
                for (which, eye) in rising.eyes.iter().take(2).enumerate() {
                    air.lit(which, *eye, tall * 0.20, light);
                }
            }),
            Part::Drift(handle) => {
                if let Some(mut m) = makers.drifts.get_mut(handle) {
                    now(&mut m.drift);
                }
            }
            Part::Flakes(handle) => {
                if let Some(mut m) = makers.flakes.get_mut(handle) {
                    now(&mut m.drift);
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
                DRIFT_SHADER,
                include_bytes!("blizzard/drift.wesl").as_slice(),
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
            MaterialPlugin::<DriftMaterial>::default(),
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
            (end.white, end.drives, end.lies, end.dark, end.burns),
            (0.0, 0.0, 0.0, 0.0, 0.0)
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
            assert!(now.white <= last.white && now.burns <= last.burns && now.lies <= last.lies);
            last = now;
        }
        assert_eq!(last, Snow::default());
    }

    #[test]
    fn the_column_hides_all_of_the_piece() {
        for (fills, tall) in [(0.01, 0.09), (0.08, 0.06)] {
            let (wide, high) = column(fills, tall);
            assert!(wide >= fills && wide >= tall * 0.4 && high > tall * 1.5);
        }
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
