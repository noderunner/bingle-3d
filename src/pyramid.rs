//! A piece that awakens within a pyramid of light, for a piece whose look says `pyramid` (format 92):
//! the light fails, and lines of light run in over the area from its outline, as over the stones of a
//! floor laid for giants; out of them blocks of clouded glass rise and lock together, course by course,
//! into a pyramid (`BUILDS`), signs burning in some of them; what sleeps in it is raised within
//! (`RISE_AT`, for `RISE` seconds, its own `rises` clip playing), a shape behind the glass; its eye opens
//! ([`OPENS`]) and looks from side to side, its gaze a beam that crosses the walls ([`looks`]); they crack,
//! and burst (`WAKES`), every shard flung out, turning, and going up as embers while a square wave runs out
//! over the ground; and the lines go out again (`CLOSES`), until nothing of it is left. It is told, waited
//! for and looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element` this is): a move
//! played meanwhile cuts it short, the camera is carried to it where it follows what is played, and a player
//! who has turned the pieces' motion off sees none of it.
//!
//! **What lies on the board keeps to the area** (`plot.rs`), and what stands in the air goes past it only
//! where that is clear: the pyramid is cut off there, low down, as all else is. Drawn by three shaders of
//! our own: the lines on the ground (`pyramid/ground.wesl`); the blocks, each cut into the shards it breaks
//! into, moved in their vertex shader (`pyramid/blocks.wesl`); and the dust, the embers, the beam and the
//! light of the eye (`pyramid/motes.wesl`). The mist about its foot is air (`air.rs`).
//!
//! **Nothing in it flashes**: the burst's light comes up once and dies down slowly.
//!
//! What is how strong when ([`Vigil`]), where it looks ([`looks`]) and the blocks' mesh have no systems in
//! them.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::air::{AirMaterial, Airs};
use crate::cast::{Faces, Looker};
use crate::environment::{Chosen, Environments};
use crate::plot::Plots;
use crate::sea::{
    CUT, Element, Rising, Shared, Swell, about_its_foot, chance, linear, quads, smooth,
};
use crate::umbra::scene_material;

const GROUND_SHADER: &str = "shaders/pyramid_ground.wesl";
const BLOCKS_SHADER: &str = "shaders/pyramid_blocks.wesl";
const MOTES_SHADER: &str = "shaders/pyramid_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// From when until when the lines run in over the ground, and the blocks lock together.
const TRACES: (f32, f32) = (0.1, 1.9);
const BUILDS: (f32, f32) = (1.0, 3.7);
/// When the piece starts to be raised within, and how long that takes.
pub const RISE_AT: f32 = 3.3;
pub const RISE: f32 = 2.2;
/// When its eye opens, and how long it takes to.
pub const OPENS: f32 = 5.7;
const OPENING: f32 = 0.5;
/// When it starts to look about, is farthest to its one side, to its other, and looks ahead again; and how
/// far to each side it looks (radians).
const LOOKS: [f32; 4] = [6.1, 6.6, 7.5, 8.0];
const ASIDE: f32 = 1.05;
/// From when the walls crack, and when they burst: when it is awake.
const CRACKS: f32 = 7.0;
pub const WAKES: f32 = 8.2;
/// When what is left on the ground starts to go out.
pub const CLOSES: f32 = 10.0;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
pub const PLAYS: f32 = CLOSES + 1.6;
pub const HOLDS: f32 = CLOSES + 1.4;
pub const LENGTH: f32 = CLOSES + 2.1;

const DARK: Swell = Swell(0.0, 1.9, CLOSES - 0.2, LENGTH);
const FORM: Swell = Swell(BUILDS.0 + 0.6, RISE_AT + 0.6, WAKES + 0.4, CLOSES + 0.4);
const BEAM: Swell = Swell(OPENS + 0.15, LOOKS[0], WAKES + 0.1, WAKES + 0.9);
const GAZE: Swell = Swell(OPENS, OPENS + OPENING, CLOSES + 0.2, LENGTH - 0.2);
const MIST: Swell = Swell(0.4, 2.6, CLOSES, LENGTH - 0.2);
const BURST: Swell = Swell(WAKES, WAKES + 0.3, WAKES + 0.35, WAKES + 2.2);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vigil {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How far in the lines have run, and how much of the pyramid stands.
    pub traces: f32,
    pub builds: f32,
    /// The light within it.
    pub form: f32,
    /// How far open its eye is, and how bright the beam out of it.
    pub gaze: f32,
    pub beam: f32,
    /// How far cracked the walls are, and the light as they burst.
    pub cracks: f32,
    pub burst: f32,
    pub mist: f32,
    /// How far what is on the ground has gone out again.
    pub closes: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Vigil {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Vigil {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let along = |(from, to): (f32, f32)| ((then - from) / (to - from)).clamp(0.0, 1.0);
        Vigil {
            dark: DARK.at(then) * left,
            traces: along(TRACES),
            builds: along(BUILDS),
            form: FORM.at(then) * left,
            gaze: GAZE.at(then) * left,
            beam: BEAM.at(then) * left,
            cracks: smooth(CRACKS, WAKES, then),
            burst: BURST.at(then) * left,
            mist: MIST.at(then) * left,
            closes: smooth(CLOSES, LENGTH - 0.1, then),
            left,
        }
    }
}

/// How far aside from straight ahead it looks (radians, to its right), so long after the move was shown:
/// to its one side, across to its other, and ahead again. Its `rises` clip turns its head so.
pub fn looks(secs: f32) -> f32 {
    let [from, one, other, ahead] = LOOKS;
    ASIDE * (-smooth(from, one, secs) + 2.0 * smooth(one, other, secs) - smooth(other, ahead, secs))
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Pyramid {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, and how far the pyramid's foot reaches to each side and
    /// how high it is.
    pub size: Vec4,
    /// How far in the lines have run, how much of the pyramid stands, how far cracked it is, and how far
    /// what is on the ground has gone out again.
    pub comes: Vec4,
    /// The light within it, how far open the eye is, how bright the beam, and what is left of all of it.
    pub goes: Vec4,
    /// When it bursts, how long the blocks take to lock, the burst's light, and which way the pyramid is
    /// turned (radians).
    pub when: Vec4,
    /// Which way the piece looks (1 long).
    pub way: Vec4,
    /// Where its eye is from the foot.
    pub eye: Vec4,
    /// The light of the stones and that of the eye, linear.
    pub stone: Vec4,
    pub gaze: Vec4,
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// The lines' on the ground.
    GroundMaterial,
    pyramid: Pyramid,
    false,
    GROUND_SHADER,
    3.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The blocks', seen through from either side.
    BlocksMaterial,
    pyramid: Pyramid,
    true,
    BLOCKS_SHADER,
    4.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The dust's, the embers', the beam's and the eye's light's.
    MotesMaterial,
    pyramid: Pyramid,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many courses of blocks the pyramid has.
const COURSES: u32 = 7;
/// How many motes of dust hang in it, how many embers go up as it bursts, the beam, and the eye's light.
const MOTES: [u32; 4] = [150, 460, 1, 1];

/// The blocks' mesh: the four walls of a pyramid that reaches 1 to each side and is 1 high, laid in courses,
/// their joints apart from one course to the next, each block cut into the shards it breaks into: triangles
/// from its sides to a place within it. A corner tells the shader where it is, which way its wall faces
/// (level), how far from the block's side it is as a share of how far the shard goes in (0 on the side) and
/// how far that is, which course it is in (0 to 1) and how much later than the first of that it comes (0 to
/// 1), the middle of its block and a number of the block's own, and the middle of its shard and a number of
/// the shard's own.
fn blocks() -> Mesh {
    let (mut at, mut faces, mut sides, mut order) = (vec![], vec![], vec![], vec![]);
    let (mut whole, mut shards): (Vec<[f32; 4]>, Vec<[f32; 4]>) = (vec![], vec![]);
    let across = 2.0 / COURSES as f32;
    let mut n = 0u32;
    for wall in 0..4 {
        let out = Vec2::from_angle(TAU * wall as f32 / 4.0);
        let along = Vec2::new(-out.y, out.x);
        // A place on the wall, so far along it and so high.
        let on = |p: Vec2| {
            let level = out * (1.0 - p.y) + along * p.x;
            Vec3::new(level.x, p.y, level.y)
        };
        for course in 0..COURSES {
            let [low, high] = [course, course + 1].map(|c| c as f32 / COURSES as f32);
            // Every other course is laid half a block aside.
            let aside = if course % 2 == 0 { 0.0 } else { 0.5 };
            for block in 0..=COURSES {
                let [from, to] = [0.0, 1.0].map(|b| (block as f32 + b - aside) * across - 1.0);
                let within = |x: f32, high: f32| x.clamp(high - 1.0, 1.0 - high);
                let corners = [(from, low), (to, low), (to, high), (from, high)]
                    .map(|(x, high)| Vec2::new(within(x, high), high));
                if corners[1].x - corners[0].x < across * 0.02 {
                    continue;
                }
                let number = |k: u32| chance(90_001 + 7 * n + k);
                let middle = corners.iter().sum::<Vec2>() / 4.0;
                // Somewhere about the middle, so that no two break alike.
                let within = corners[(number(0) * 4.0) as usize % 4];
                let heart = middle.lerp(within, 0.15 + 0.35 * number(1));
                for side in 0..4 {
                    let (a, b) = (corners[side], corners[(side + 1) % 4]);
                    let deep = (b - a).perp_dot(heart - a) / (b - a).length().max(1e-6);
                    if deep < 1e-4 || a.distance(b) < 1e-4 {
                        continue;
                    }
                    let shard = on((a + b + heart) / 3.0);
                    let own = chance(170_003 + 4 * n + side as u32);
                    for (p, inward) in [(a, 0.0), (b, 0.0), (heart, 1.0)] {
                        at.push(on(p).to_array());
                        faces.push([out.x, 0.0, out.y]);
                        sides.push([inward, deep]);
                        order.push([course as f32 / COURSES as f32, number(2)]);
                        whole.push(on(middle).extend(number(3)).to_array());
                        shards.push(shard.extend(own).to_array());
                    }
                }
                n += 1;
            }
        }
    }
    let indices = (0..at.len() as u32).collect();
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, faces)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, sides)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, order)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, whole)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shards)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

/// How far the pyramid's foot reaches to each side and how high it is, round a piece that reaches so far and
/// is so tall in an area so deep: about it all, and little wider than its area.
fn stands(reach: f32, tall: f32, deepest: f32) -> (f32, f32) {
    let half = (deepest * 1.3).clamp(reach * 1.3, reach * 2.0);
    (half, tall * 1.5)
}

// --- The scene -------------------------------------------------------------------------------

/// The light of the stones, and that of the eye, where a look gives none.
const STONE: [f32; 3] = [0.16, 0.95, 0.42];
const EYE: [f32; 3] = [0.62, 1.0, 0.55];
/// How bright each is on the piece, against the environment's own light on the table; and the burst.
const LIT: f32 = 0.34;
const SEES: f32 = 0.40;
const BURSTS: f32 = 1.3;
/// How far the pyramid is turned from square to the way the piece looks (radians): two of its walls are seen.
const TURNED: f32 = 0.52;
/// The mist: how high it stands against how tall the piece is, how thick (how much of the light through as
/// much of it as it reaches is lost, as a power of e), and its color.
const HIGH: f32 = 0.75;
const THICK: f32 = 2.6;
const HAZE: Vec3 = Vec3::new(0.0035, 0.0100, 0.0060);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Mist(Handle<AirMaterial>),
    Ground(Handle<GroundMaterial>),
    Blocks(Handle<BlocksMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The light within, to the left (-1) or the right (1) behind the piece, with its intensity at its
    /// brightest.
    Within(f32, f32),
    /// The eye's light, before it, and the burst's, over the piece, with their intensity.
    Gaze(f32),
    Burst(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    grounds: ResMut<'w, Assets<GroundMaterial>>,
    blocks: ResMut<'w, Assets<BlocksMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// Where the piece's eye is, from its foot; near its top, toward its front, for one with none.
fn eye_at(rising: &Rising) -> Vec3 {
    let first = rising.eyes.first().copied();
    first.unwrap_or(Vec3::new(0.0, rising.tall * 0.75, rising.reach * 0.4))
}

/// The way the piece looks, level: its eye is on the front of it.
fn ahead(rising: &Rising) -> Vec2 {
    eye_at(rising).xz().try_normalize().unwrap_or(Vec2::Y)
}

/// Gives the scene that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<crate::map_zoom::Zooms>>,
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, rising, foot, on) in &begun {
        let Element::Pyramid(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        commands.entity(entity).insert(looker.faces(world));
        let (reach, tall) = (rising.reach, rising.tall);
        let (half, high) = stands(reach, tall, plot.keeps.x);
        let ahead = ahead(rising);
        let pyramid = Pyramid {
            size: Vec4::new(reach, tall, half, high),
            when: Vec4::new(WAKES, BUILDS.1 - BUILDS.0, 0.0, ahead.to_angle() + TURNED),
            eye: eye_at(rising).extend(0.0),
            stone: linear(look.stone.unwrap_or(STONE)).extend(0.0),
            gaze: linear(look.gaze.unwrap_or(EYE)).extend(0.0),
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (mist, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Mist"), Part::Mist(mist), air, ChildOf(entity)));
        let (middle, sheet) = plot.sheet();
        let middle = Vec3::new(middle.x, 0.0, middle.y);
        let ground = makers.grounds.add(GroundMaterial {
            pyramid,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Lines of light"),
            Part::Ground(ground.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, sheet))),
            MeshMaterial3d(ground),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen.clone(),
            ChildOf(entity),
        ));
        let stones = makers.blocks.add(BlocksMaterial {
            pyramid,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The pyramid"),
            Part::Blocks(stones.clone()),
            Mesh3d(meshes.add(blocks())),
            MeshMaterial3d(stones),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            pyramid,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Dust, embers and the gaze"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(quads(&MOTES))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = reach.max(tall * 0.6);
        let lumens = lux * 2.0 * TAU * away * away;
        let mut lamp = |name: &'static str, part: Part, color: [f32; 3]| {
            commands.spawn((
                Name::new(name),
                part,
                PointLight {
                    color: Color::srgb(color[0], color[1], color[2]),
                    intensity: 0.0,
                    range: away * 3.0,
                    ..default()
                },
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        };
        let (stone, eye) = (look.stone.unwrap_or(STONE), look.gaze.unwrap_or(EYE));
        for side in [-1.0, 1.0] {
            lamp(
                "The light within",
                Part::Within(side, lumens * LIT * 2.0),
                stone,
            );
        }
        lamp("Its eye's light", Part::Gaze(lumens * SEES), eye);
        lamp("The burst's light", Part::Burst(lumens * BURSTS), stone);
    }
}

/// Draws the scene round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    makers: Option<Makers>,
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Pyramid(look) = &rising.element else {
            continue;
        };
        let vigil = Vigil::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let (reach, tall) = (rising.reach, rising.tall);
        let eye = eye_at(rising);
        let ahead = ahead(rising);
        let way = Vec2::from_angle(looks(rising.secs)).rotate(ahead);
        let now = |p: &mut Pyramid| {
            p.foot = foot.extend(rising.secs);
            p.comes = Vec4::new(vigil.traces, vigil.builds, vigil.cracks, vigil.closes);
            p.goes = Vec4::new(vigil.form, vigil.gaze, vigil.beam, vigil.left);
            p.when.z = vigil.burst;
            // A little down, over what lies before it.
            p.way = Vec3::new(way.x, -0.10, way.y).normalize().extend(0.0);
        };
        let (bright, to) = match part {
            Part::Mist(h) => {
                airs.now(h, foot, rising.secs, |air| {
                    let wide = air.fills(reach);
                    air.shape = Vec4::new(wide, wide * 0.9, 0.0, tall * HIGH);
                    air.body = HAZE.extend(THICK * vigil.mist / wide);
                    air.moves = Vec4::new(0.09 * rising.secs, 0.0, 1.1 / wide, 0.75);
                    air.grain.y = 1.8;
                    air.lays = Vec4::new(0.85, 0.35, 0.0, 0.0);
                    let stone = linear(look.stone.unwrap_or(STONE));
                    let glows = 0.10 * vigil.form + 0.20 * vigil.burst;
                    air.lit(0, Vec3::Y * tall * 0.15, reach * 2.4, stone * glows);
                    let gaze = linear(look.gaze.unwrap_or(EYE));
                    air.lit(1, eye, tall * 0.5, gaze * 0.12 * vigil.gaze);
                });
                continue;
            }
            Part::Ground(h) => {
                if let Some(mut m) = makers.grounds.get_mut(h) {
                    now(&mut m.pyramid);
                }
                continue;
            }
            Part::Blocks(h) => {
                if let Some(mut m) = makers.blocks.get_mut(h) {
                    now(&mut m.pyramid);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(h) {
                    now(&mut m.pyramid);
                }
                continue;
            }
            Part::Within(side, lumens) => {
                // Behind its shoulders, whoever looks from wherever: it is drawn by its edges.
                let toward = faces.0;
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.25 - toward * 0.8) * reach.max(tall * 0.45);
                (lumens * vigil.form, Vec3::new(level.x, tall * 0.8, level.y))
            }
            Part::Gaze(lumens) => {
                let out = Vec3::new(way.x, 0.0, way.y) * reach * 0.7;
                (lumens * vigil.gaze, eye + out)
            }
            Part::Burst(lumens) => {
                let out = Vec3::new(faces.0.x, 0.0, faces.0.y) * reach * 0.9;
                (lumens * vigil.burst, out + Vec3::Y * tall * 1.15)
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct PyramidPlugin;

impl Plugin for PyramidPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                GROUND_SHADER,
                include_bytes!("pyramid/ground.wesl").as_slice(),
            ),
            (
                BLOCKS_SHADER,
                include_bytes!("pyramid/blocks.wesl").as_slice(),
            ),
            (
                MOTES_SHADER,
                include_bytes!("pyramid/motes.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<GroundMaterial>::default(),
            MaterialPlugin::<BlocksMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn the_pyramid_stands_before_its_eye_opens_and_nothing_of_it_is_left() {
        let start = Vigil::at(0.0, None);
        assert_eq!(
            start,
            Vigil {
                left: 1.0,
                ..default()
            }
        );
        // The lines are there before the last block, and that before the piece is up; and it is up before
        // its eye opens, which has looked about before the walls burst.
        const { assert!(TRACES.1 < BUILDS.1 && BUILDS.1 < RISE_AT + RISE) };
        const { assert!(RISE_AT + RISE < OPENS && OPENS + OPENING <= LOOKS[1]) };
        const { assert!(LOOKS[3] < WAKES && CRACKS < WAKES && WAKES < CLOSES) };
        let whole = Vigil::at(OPENS, None);
        assert_eq!((whole.dark, whole.traces, whole.builds), (1.0, 1.0, 1.0));
        assert_eq!((whole.gaze, whole.cracks, whole.burst), (0.0, 0.0, 0.0));
        let end = Vigil::at(LENGTH, None);
        assert_eq!((end.dark, end.form, end.mist), (0.0, 0.0, 0.0));
        assert_eq!(
            (end.gaze, end.beam, end.burst, end.closes),
            (0.0, 0.0, 0.0, 1.0)
        );
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn the_scene_cut_short_fades_from_where_it_was() {
        let mut last = Vigil::at(8.3, Some(8.3));
        assert_eq!(last, Vigil::at(8.3, None));
        for i in 1..=20 {
            let now = Vigil::at(8.3 + CUT * i as f32 / 20.0, Some(8.3));
            assert!(now.dark <= last.dark && now.left <= last.left && now.burst <= last.burst);
            assert_eq!((now.builds, now.cracks), (last.builds, last.cracks));
            last = now;
        }
        assert_eq!((last.dark, last.left, last.burst), (0.0, 0.0, 0.0));
    }

    #[test]
    fn nothing_in_it_flashes() {
        for t in moments() {
            let (a, b) = (Vigil::at(t, None), Vigil::at(t + 0.01, None));
            for (was, is) in [(a.gaze, b.gaze), (a.burst, b.burst), (a.form, b.form)] {
                assert!((is - was).abs() < 0.06, "at {t}");
            }
        }
        // The burst's light comes up once.
        let bursts = |t: f32| Vigil::at(t, None).burst;
        let ups = moments().filter(|t| bursts(*t) == 0.0 && bursts(t + 0.01) > 0.0);
        assert_eq!(ups.count(), 1);
    }

    #[test]
    fn it_looks_to_its_one_side_and_its_other_and_ahead_again() {
        assert_eq!((looks(0.0), looks(LOOKS[0])), (0.0, 0.0));
        assert!((looks(LOOKS[1]) + ASIDE).abs() < 1e-5);
        assert!((looks(LOOKS[2]) - ASIDE).abs() < 1e-5);
        assert!(looks(WAKES).abs() < 1e-5);
        // As fast as a head turns, and no faster.
        assert!(moments().all(|t| (looks(t + 0.01) - looks(t)).abs() < 0.05));
    }

    #[test]
    fn its_walls_are_covered_by_their_blocks_and_each_shard_is_a_part_of_one() {
        let mesh = blocks();
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO, "where it stands");
        let floats = |id| match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
            _ => panic!("no such numbers"),
        };
        let at: Vec<Vec3> = floats(Mesh::ATTRIBUTE_POSITION)
            .into_iter()
            .take(crate::sea::drawn(&mesh))
            .map(Vec3::from)
            .collect();
        // On the walls, all of them: a pyramid's four, each as large as a triangle 2 wide and √2 high.
        for p in &at {
            let out = p.x.abs().max(p.z.abs());
            assert!((out + p.y - 1.0).abs() < 1e-5 && (0.0..=1.0).contains(&p.y));
        }
        let all: f32 = at
            .chunks(3)
            .map(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0)
            .sum();
        assert!((all - 4.0 * 2f32.sqrt()).abs() < 0.02, "{all}");
        let Some(VertexAttributeValues::Float32x4(shards)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("no shards")
        };
        for (corners, shard) in at.chunks(3).zip(shards.chunks(3)) {
            let middle = corners.iter().sum::<Vec3>() / 3.0;
            assert!(middle.distance(Vec4::from(shard[0]).truncate()) < 1e-5);
            assert_eq!((shard[0], shard[1]), (shard[1], shard[2]));
        }
    }

    #[test]
    fn the_pyramid_stands_about_the_piece_and_hardly_wider_than_its_area() {
        let (half, high) = stands(0.026, 0.08, 0.034);
        assert!(half > 0.026 && half < 0.034 * 1.4 && high > 0.08 * 1.4);
        // In a great area no larger than it need be, and in a strait still about it.
        assert!(stands(0.026, 0.08, 0.3).0 < 0.055 && stands(0.026, 0.08, 0.005).0 > 0.026);
    }

    #[test]
    fn it_looks_the_way_its_eye_is() {
        let mut rising = Rising::new("a".into(), 0.03, 0.1, Element::Pyramid(default()), 0);
        assert_eq!(ahead(&rising), Vec2::Y);
        rising.eyes = vec![Vec3::new(-0.01, 0.06, 0.0)];
        assert_eq!(ahead(&rising), Vec2::NEG_X);
    }
}
