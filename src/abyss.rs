//! A piece that awakens out of an abyss, for a piece whose look says `abyss` (format 77): where it is
//! to stand the board breaks and falls away, farther and farther out, and under it are the stars.
//! What there is wheels round one black place and down into it, glowing the more the nearer it
//! comes; the wreckage of somewhere else is drawn up out of it and circles (`cast.rs`). Very far down
//! in it eyes open, and they come nearer, slowly and then not slowly; and the piece hauls itself up
//! over the edge. For a moment it only hangs there. Then it wakes (`WAKES`): its eyes burn, and two
//! waves run out from it through all there is, which everything rides. And the abyss closes
//! (`CLOSES`), drawing the stars in after it, until there is only a board, with the piece on it. It
//! is told, waited for and looked at as a piece raised out of a sea is (`sea::Rising`, whose
//! `Element` this is): a move played meanwhile cuts it short, the camera is carried to it where it
//! follows what is played, and a player who has turned the pieces' motion off sees none of it.
//!
//! **Nothing is cut out of the board**: the well is drawn on a sheet that lies on it
//! (`abyss/well.wesl`), which follows the line of sight of each of its pixels down under the board
//! until it meets the well's side, so it is as deep as it looks from wherever it is looked at. The sky
//! round the board is `abyss/sky.wesl`, on the walls `umbra.rs` makes; the dust that falls in, the
//! embers, the two waves and the glow of its eyes are `abyss/motes.wesl`.
//!
//! **It may be kept inside its area** (`AbyssLook::within`, format 83): then that area alone falls
//! away, broken off at its outline, and there is no sky round the board. Its shaders are told how far
//! each place is inside the area (`ice::field_over`, over every polygon of it) and draw nothing
//! outside it, straight up from its outline as well; and the wreckage is drawn by one of its own
//! (`abyss/kept.wesl`), which does the same. The piece itself is never cut.
//!
//! **Nothing in it flashes**: the light in the well and in the piece's eyes comes up once, wavers a
//! little and goes out, and each wave passes once.
//!
//! What is how strong when ([`Fall`]) has no systems in it.

use std::f32::consts::{PI, TAU};

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::board::BoardOutline;
use crate::camera::OrbitCamera;
use crate::cast::{self, Cast, Faces, Looker, UNSEEN};
use crate::environment::{Chosen, Environments};
use crate::ice::{Field, field_image, field_over};
use crate::masque::counted;
use crate::sea::{CUT, Element, Ground, Rising, Shared, Spread, Swell, ground, linear, smooth};
use crate::umbra::{scene_material, toward, walls};

const WELL_SHADER: &str = "shaders/abyss_well.wesl";
const SKY_SHADER: &str = "shaders/abyss_sky.wesl";
const MOTES_SHADER: &str = "shaders/abyss_motes.wesl";
const KEPT_SHADER: &str = "shaders/abyss_kept.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the board starts to fall away, and when it has.
const FALLS: (f32, f32) = (0.4, 2.9);
/// When the wreckage starts to come up: when its clip starts.
pub const WRACK_AT: f32 = 1.0;
/// When eyes open far down in it.
const OPENS: f32 = 2.0;
/// When the piece starts to come over the edge, and how long that takes.
pub const RISE_AT: f32 = 4.0;
pub const RISE: f32 = 2.4;
/// When it wakes; and how long after the first wave the second runs out.
pub const WAKES: f32 = 6.9;
const SECOND: f32 = 0.45;
/// When the abyss starts to close.
pub const CLOSES: f32 = 9.2;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = CLOSES + 2.0;
pub const HOLDS: f32 = CLOSES + 1.8;
pub const LENGTH: f32 = CLOSES + 2.5;

const DARK: Swell = Swell(0.0, 1.8, CLOSES + 0.9, LENGTH);
const SKY: Swell = Swell(0.1, 2.1, CLOSES + 0.6, LENGTH - 0.2);
const HEAT: Swell = Swell(1.2, 3.6, CLOSES + 0.7, CLOSES + 1.9);
const DEEP: Swell = Swell(OPENS, OPENS + 0.8, RISE_AT + 0.15, RISE_AT + 0.6);
const BOILS: Swell = Swell(RISE_AT - 0.5, RISE_AT + 0.3, RISE_AT + RISE - 0.5, WAKES);
const GAZE: Swell = Swell(WAKES, WAKES + 0.45, CLOSES + 0.2, CLOSES + 1.3);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fall {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How thick the sky stands round the board.
    pub sky: f32,
    /// How far out the board has fallen away.
    pub opens: f32,
    /// How brightly what falls in glows.
    pub heat: f32,
    /// How bright the eyes far down are, and how near they have come.
    pub deep: f32,
    pub nears: f32,
    /// How what the piece breaks through is stirred up about it.
    pub boils: f32,
    /// How bright its eyes burn as it stands there.
    pub gaze: f32,
    /// How far the abyss has closed.
    pub closes: f32,
    /// How far everything has wheeled round, in radians.
    pub wheels: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Fall {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Fall {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let near = ((then - OPENS) / (RISE_AT + 0.3 - OPENS)).clamp(0.0, 1.0);
        let closes = smooth(CLOSES, LENGTH - 0.3, then);
        Fall {
            dark: DARK.at(then) * left,
            sky: SKY.at(then) * left,
            opens: smooth(FALLS.0, FALLS.1, then),
            heat: HEAT.at(then) * left,
            deep: DEEP.at(then) * left,
            // From very far, and then all at once.
            nears: near * near * near,
            boils: BOILS.at(then) * left,
            gaze: GAZE.at(then) * left,
            closes,
            wheels: 0.42 * then
                + 1.9 * smooth(1.0, 4.4, then)
                + 0.7 * smooth(WAKES, WAKES + 1.6, then)
                + 4.6 * closes * closes,
            left,
        }
    }

    /// How brightly what falls in glows, wavering.
    pub fn glows(&self, secs: f32) -> f32 {
        self.heat * (0.95 + 0.05 * (secs * 5.0).sin())
    }
}

/// The most eyes a piece is given.
pub const EYES: usize = 3;
/// How tall a piece the wreckage's model is made for, in metres.
pub const MADE_FOR: f32 = 0.04;

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Abyss {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how high the sky stands, and when it wakes.
    pub size: Vec4,
    /// The sky's middle (x, z) from the foot, and half how far it reaches (x, z).
    pub spread: Vec4,
    /// How far out the board has fallen away, how far it has closed again, how thick the sky stands,
    /// and what is left of all of it.
    pub comes: Vec4,
    /// How brightly what falls in glows, how far it has wheeled round (radians), how the piece stirs
    /// it, and how bright its eyes burn.
    pub goes: Vec4,
    /// How bright the eyes far down are, how near they have come, how long after the first wave the
    /// second runs out, and how many eyes there are.
    pub deep: Vec4,
    /// The light of what falls in, near and far off, and of its eyes, linear.
    pub hot: Vec4,
    pub cold: Vec4,
    pub gaze: Vec4,
    /// Where its eyes are from its foot, as it stands there.
    pub eyes: [Vec4; EYES],
    /// For one kept inside its area, where the first corner (x, z) of the area's distances is from the
    /// foot, and how far they reach; and how deep in it any place of it lies and how far from the foot
    /// the farthest is (all 0 for one that is not), in metres.
    pub lies: Vec4,
    pub keeps: Vec4,
}

impl Abyss {
    /// Kept inside an area with these distances, whose farthest corner is so far from the foot.
    fn within(&mut self, field: &Field, farthest: f32) {
        self.lies = lies(field);
        self.keeps = Vec4::new(field.deepest, farthest, 0.0, 0.0);
    }
}

/// Where the first corner of an area's distances is, and how far they reach either way.
fn lies(field: &Field) -> Vec4 {
    let span = Vec2::new(field.size[0] as f32, field.size[1] as f32) * field.texel;
    Vec4::new(field.origin.x, field.origin.y, span.x, span.y)
}

/// What the wreckage is drawn in where it is kept inside its area: its own material, and this.
pub type KeptMaterial = ExtendedMaterial<StandardMaterial, Kept>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Kept {
    #[uniform(100)]
    pub told: KeptTo,
    #[texture(101)]
    #[sampler(102)]
    pub inside: Handle<Image>,
    /// Where that corner is from the piece's foot.
    pub corner: Vec2,
}

/// What its shader is told: where the first corner of the area's distances is in the world and how
/// far they reach, and the light of its inside where it is cut.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq, Default)]
pub struct KeptTo {
    pub lies: Vec4,
    pub cut: Vec4,
}

impl MaterialExtension for Kept {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(KEPT_SHADER).into())
    }

    // Drawn there it would hide what is behind the part of it that is cut away.
    fn enable_prepass() -> bool {
        false
    }
}

scene_material!(
    /// The sky's, drawn on walls seen from within alone.
    SkyMaterial,
    abyss: Abyss,
    false,
    SKY_SHADER,
    2.0,
    Some(Face::Back),
    false
);
scene_material!(
    /// The well's.
    WellMaterial,
    abyss: Abyss,
    false,
    WELL_SHADER,
    3.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Option<Handle<Image>>
);
scene_material!(
    /// The dust's, the embers', the waves' and the eyes'.
    MotesMaterial,
    abyss: Abyss,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Option<Handle<Image>>
);

/// How many motes of dust fall in, how many embers are thrown up as it breaks through, how many
/// waves run out, and how many eyes there are.
const MOTES: [u32; 4] = [760, 260, 2, EYES as u32];
/// Those of them that are told which they are (`masque::counted`).
const COUNTED: [usize; 2] = [2, 3];

// --- The scene -------------------------------------------------------------------------------

/// How high the sky stands over the board: well over the piece, and never lower than this.
const HIGH_LEAST: f32 = 0.26;
/// The light of what falls in, near and far off, and of its eyes, where a look gives none.
const HOT: [f32; 3] = [1.0, 0.74, 0.26];
const COLD: [f32; 3] = [0.50, 0.30, 0.95];
const GREEN: [f32; 3] = [0.30, 1.0, 0.38];
/// How bright each is on the piece, against the environment's own light on the table.
const HEATED: f32 = 0.80;
const STARLIT: f32 = 0.55;
const BURNS: f32 = 0.55;
/// How bright the inside of what is cut by the area's outline is, against the light of what falls in.
const CUT_LIGHT: f32 = 0.22;
/// How many lamps the well's light is.
const LAMPS: u32 = 3;

/// A part of the abyss, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Sky(Handle<SkyMaterial>),
    Well(Handle<WellMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The wreckage, whether it has begun its clip, and the materials it is drawn in where it is kept
    /// inside its area.
    Wrack(bool, Vec<Handle<KeptMaterial>>),
    /// One of the lamps that are the light out of the well, by how far round it is, with its
    /// intensity at its brightest.
    Heat(f32, f32),
    /// The stars' light, to the left (-1) or the right (1) behind the piece, with its intensity.
    Stars(f32, f32),
    /// The light of its eyes, before them, with its intensity at its brightest.
    Gaze(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    skies: ResMut<'w, Assets<SkyMaterial>>,
    wells: ResMut<'w, Assets<WellMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
    kept: ResMut<'w, Assets<KeptMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    plain: Res<'w, Assets<StandardMaterial>>,
}

/// The middle of the piece's eyes, from its foot; near its top, toward its front, for one with none.
fn eyes_at(rising: &Rising) -> Vec3 {
    match rising.eyes.len() {
        0 => Vec3::new(0.0, rising.tall * 0.8, rising.reach * 0.5),
        many => rising.eyes.iter().sum::<Vec3>() / many as f32,
    }
}

/// Gives the abyss that has just begun to open its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    outline: Res<BoardOutline>,
    cast: Res<Cast>,
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    areas: Query<Ground>,
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    for (entity, rising, foot, parent) in &begun {
        let Element::Abyss(look) = &rising.element else {
            continue;
        };
        let spread = Spread::over(&outline.0, foot.translation.xz(), rising.tall);
        // What wheels round it stands clear of whoever looks, as it was made to: it has a front.
        let faces = looker.faces(foot.translation);
        commands.entity(entity).insert((spread, faces));
        let (reach, tall) = (rising.reach, rising.tall);
        let high = HIGH_LEAST.max(tall * 2.9);
        let mut eyes = [Vec4::ZERO; EYES];
        for (one, eye) in eyes.iter_mut().zip(&rising.eyes) {
            *one = eye.extend(1.0);
        }
        let mut abyss = Abyss {
            size: Vec4::new(reach, tall, high, WAKES),
            spread: Vec4::new(
                spread.middle.x,
                spread.middle.y,
                spread.half.x,
                spread.half.y,
            ),
            deep: Vec4::new(0.0, 0.0, SECOND, rising.eyes.len().min(EYES) as f32),
            hot: linear(look.hot.unwrap_or(HOT)).extend(0.0),
            cold: linear(look.cold.unwrap_or(COLD)).extend(0.0),
            gaze: linear(look.gaze.unwrap_or(GREEN)).extend(0.0),
            eyes,
            ..default()
        };
        let noise = || shared.noise.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        // The sheet it is drawn on: over all the board, or over its area alone.
        let (mut middle, mut half) = (spread.middle, spread.half);
        let inside = look.within.then(|| {
            let polygons = ground(rising, foot.translation.xz(), parent.0, &areas);
            let polygons: Vec<&[Vec2]> = polygons.iter().map(Vec::as_slice).collect();
            let field = field_over(&polygons);
            let corners = polygons.iter().copied().flatten();
            let farthest = corners.map(|p| p.length()).fold(0.0, f32::max);
            abyss.within(&field, farthest);
            half = abyss.lies.zw() / 2.0;
            middle = abyss.lies.xy() + half;
            makers.images.add(field_image(&field))
        });
        let middle = Vec3::new(middle.x, 0.0, middle.y);
        if !look.within {
            let sky = makers.skies.add(SkyMaterial {
                abyss,
                noise: noise(),
            });
            commands.spawn((
                Name::new("The sky round the board"),
                Part::Sky(sky.clone()),
                Mesh3d(meshes.add(walls(spread.middle, spread.half, high))),
                MeshMaterial3d(sky),
                Transform::default(),
                unseen.clone(),
                ChildOf(entity),
            ));
        }
        let well = makers.wells.add(WellMaterial {
            abyss,
            noise: noise(),
            inside: inside.clone(),
        });
        commands.spawn((
            Name::new("The abyss"),
            Part::Well(well.clone()),
            Mesh3d(meshes.add(Mesh::from(Plane3d::new(Vec3::Y, half)))),
            MeshMaterial3d(well),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen.clone(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            abyss,
            noise: noise(),
            inside: inside.clone(),
        });
        commands.spawn((
            Name::new("Dust, embers and waves"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(counted(&MOTES, &COUNTED))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
        if let Some(wrack) = look.wrack.as_ref().and_then(|asked| cast.of(asked)) {
            let (name, at) = ("Wreckage", hidden());
            if let Some(inside) = inside {
                let told = KeptTo {
                    lies: abyss.lies,
                    cut: (linear(look.hot.unwrap_or(HOT)) * CUT_LIGHT).extend(1.0),
                };
                let drawn: Vec<_> = wrack
                    .materials()
                    .map(|of| {
                        // Its inside is seen where it is cut.
                        let base = StandardMaterial {
                            cull_mode: None,
                            ..makers.plain.get(of).cloned().unwrap_or_default()
                        };
                        let extension = Kept {
                            told,
                            inside: inside.clone(),
                            corner: abyss.lies.xy(),
                        };
                        makers.kept.add(KeptMaterial { base, extension })
                    })
                    .collect();
                let part = Part::Wrack(false, drawn.clone());
                wrack.spawn_in(&mut commands, name, part, at, entity, &drawn);
            } else {
                let part = Part::Wrack(false, Vec::new());
                wrack.spawn(&mut commands, name, part, at, entity);
            }
        }
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = reach.max(tall * 0.6);
        let lumens = lux * 4.0 * PI * away * away;
        let lamp = |color: [f32; 3]| PointLight {
            color: Color::srgb(color[0], color[1], color[2]),
            intensity: 0.0,
            range: away * 12.0,
            ..default()
        };
        for i in 0..LAMPS {
            commands.spawn((
                Name::new("The light out of the well"),
                Part::Heat(TAU * i as f32 / LAMPS as f32, lumens * HEATED),
                lamp(look.hot.unwrap_or(HOT)),
                Transform::from_xyz(0.0, 0.0, 0.0),
                ChildOf(entity),
            ));
        }
        for side in [-1.0, 1.0] {
            commands.spawn((
                Name::new("The stars' light"),
                Part::Stars(side, lumens * STARLIT * 3.0),
                lamp(look.cold.unwrap_or(COLD)),
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        }
        commands.spawn((
            Name::new("Its eyes' light"),
            Part::Gaze(lumens * BURNS * 0.4),
            lamp(look.gaze.unwrap_or(GREEN)),
            Transform::from_xyz(0.0, tall, 0.0),
            ChildOf(entity),
        ));
    }
}

/// The wreckage where it is not seen: under the board, and all but nothing.
fn hidden() -> Transform {
    Transform::from_xyz(0.0, -0.004, 0.0).with_scale(Vec3::splat(UNSEEN))
}

/// Draws the abyss under each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    scenes: Query<(&Rising, &GlobalTransform, &Faces)>,
    cameras: Query<&GlobalTransform, With<OrbitCamera>>,
    mut parts: Query<(
        Entity,
        &mut Part,
        &ChildOf,
        &mut Transform,
        Option<&mut PointLight>,
    )>,
) {
    let Some(mut makers) = makers else {
        return;
    };
    for (entity, mut part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Abyss(look) = &rising.element else {
            continue;
        };
        let fall = Fall::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let (reach, tall) = (rising.reach, rising.tall);
        let glows = fall.glows(rising.secs);
        let now = |a: &mut Abyss| {
            a.foot = foot.extend(rising.secs);
            a.comes = Vec4::new(fall.opens, fall.closes, fall.sky, fall.left);
            a.goes = Vec4::new(glows, fall.wheels, fall.boils, fall.gaze);
            a.deep.x = fall.deep;
            a.deep.y = fall.nears;
        };
        let (bright, to) = match &mut *part {
            Part::Sky(h) => {
                if let Some(mut m) = makers.skies.get_mut(&*h) {
                    now(&mut m.abyss);
                }
                continue;
            }
            Part::Well(h) => {
                if let Some(mut m) = makers.wells.get_mut(&*h) {
                    now(&mut m.abyss);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(&*h) {
                    now(&mut m.abyss);
                }
                continue;
            }
            Part::Wrack(begun, kept) => {
                for one in kept.iter() {
                    if let Some(mut m) = makers.kept.get_mut(one) {
                        let lies = m.extension.corner + foot.xz();
                        (m.extension.told.lies.x, m.extension.told.lies.y) = (lies.x, lies.y);
                    }
                }
                let since = rising.secs - WRACK_AT;
                let wrack = look.wrack.as_ref().and_then(|asked| cast.of(asked));
                let seen = wrack.is_some_and(|wrack| {
                    wrack.plays(&mut commands, clips.as_deref(), entity, begun, since)
                });
                *at = if seen {
                    Transform::from_xyz(0.0, -tall * 3.0 * (1.0 - fall.left), 0.0)
                        .with_rotation(faces.turned())
                        .with_scale(Vec3::splat(tall / MADE_FOR))
                } else {
                    hidden()
                };
                continue;
            }
            Part::Heat(round, lumens) => {
                // It wheels with what gives it.
                let way = Vec2::from_angle(*round + fall.wheels) * reach * 1.5;
                let place = Vec3::new(way.x, tall * 0.10, way.y);
                (*lumens * glows * (0.6 + 0.4 * fall.boils), place)
            }
            Part::Stars(side, lumens) => {
                // Behind its shoulders, whoever looks from wherever: it is drawn by its edges.
                let toward = toward(cameras.iter().next(), foot);
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.4 - toward * 1.2) * reach.max(tall * 0.6);
                (*lumens * fall.sky, Vec3::new(level.x, tall * 1.4, level.y))
            }
            Part::Gaze(lumens) => {
                let eyes = eyes_at(rising);
                let out = Vec3::new(eyes.x, 0.0, eyes.z).normalize_or(Vec3::Z);
                (*lumens * fall.gaze, eyes + out * reach * 0.6)
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct AbyssPlugin;

impl Plugin for AbyssPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (WELL_SHADER, include_bytes!("abyss/well.wesl").as_slice()),
            (SKY_SHADER, include_bytes!("abyss/sky.wesl").as_slice()),
            (MOTES_SHADER, include_bytes!("abyss/motes.wesl").as_slice()),
            (KEPT_SHADER, include_bytes!("abyss/kept.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<SkyMaterial>::default(),
            MaterialPlugin::<WellMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
            MaterialPlugin::<KeptMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain().after(cast::Ready));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn the_board_falls_away_what_comes_wakes_and_the_abyss_closes() {
        let start = Fall::at(0.0, None);
        assert_eq!(
            start,
            Fall {
                left: 1.0,
                ..default()
            }
        );
        // The board has fallen away and the stars are out before the piece comes over the edge, its
        // eyes all but there; and it is up, with a moment between, before it wakes.
        let raised = Fall::at(RISE_AT, None);
        assert!(raised.dark == 1.0 && raised.sky == 1.0 && raised.opens == 1.0);
        assert!(raised.heat == 1.0 && raised.deep == 1.0 && raised.nears > 0.6);
        assert_eq!((raised.gaze, raised.closes), (0.0, 0.0));
        const { assert!(RISE_AT + RISE + 0.4 < WAKES) };
        // Far off for most of the way, and then not.
        let halfway = Fall::at((OPENS + RISE_AT) / 2.0, None);
        assert!(halfway.nears < 0.15, "{}", halfway.nears);
        // Those in the well are gone once its own are over the edge.
        let still = Fall::at(WAKES, None);
        assert_eq!((still.deep, still.boils, still.gaze), (0.0, 0.0, 0.0));
        let woken = Fall::at(WAKES + 0.5, None);
        assert!(woken.gaze == 1.0 && woken.closes == 0.0);
        const { assert!(WAKES + SECOND + 1.2 < CLOSES) };
        let end = Fall::at(LENGTH, None);
        assert_eq!((end.dark, end.sky, end.heat), (0.0, 0.0, 0.0));
        assert_eq!((end.gaze, end.deep, end.closes), (0.0, 0.0, 1.0));
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn the_abyss_cut_short_fades_from_where_it_was() {
        let mut last = Fall::at(7.2, Some(7.2));
        assert_eq!(last, Fall::at(7.2, None));
        for i in 1..=20 {
            let now = Fall::at(7.2 + CUT * i as f32 / 20.0, Some(7.2));
            assert!(now.dark <= last.dark && now.left <= last.left && now.gaze <= last.gaze);
            assert_eq!((now.opens, now.wheels), (last.opens, last.wheels));
            last = now;
        }
        assert_eq!((last.dark, last.sky, last.left), (0.0, 0.0, 0.0));
        assert_eq!(last.glows(8.3), 0.0);
    }

    #[test]
    fn nothing_in_the_abyss_flashes() {
        // The well's light comes up once, wavers by no more than an eighth, and goes; so do its
        // eyes'.
        let glows = |t: f32| Fall::at(t, None).glows(t);
        for t in moments() {
            let (a, b) = (Fall::at(t, None), Fall::at(t + 0.01, None));
            assert!((glows(t + 0.01) - glows(t)).abs() < 0.05, "the well at {t}");
            assert!((a.gaze - b.gaze).abs() < 0.05, "its eyes at {t}");
            assert!((a.deep - b.deep).abs() < 0.05, "those far down at {t}");
            // It only ever wheels one way.
            assert!(b.wheels > a.wheels || t + 0.01 > LENGTH, "{t}");
        }
        for t in moments().filter(|t| (3.6..CLOSES + 0.7).contains(t)) {
            assert!((0.87..=1.0).contains(&glows(t)), "{} at {t}", glows(t));
        }
    }

    #[test]
    fn what_is_kept_inside_an_area_is_told_where_that_lies_and_how_far_it_reaches() {
        let l = [(-0.02, -0.01), (0.05, -0.01), (0.05, 0.03), (-0.02, 0.03)];
        let l = l.map(|(x, z)| Vec2::new(x, z));
        let mut abyss = Abyss::default();
        assert_eq!(abyss.keeps, Vec4::ZERO, "all the board's without");
        abyss.within(&field_over(&[&l]), 0.0583);
        let (first, span) = (abyss.lies.xy(), abyss.lies.zw());
        // All of the area, and no more than a little besides.
        assert!(first.cmple(l[0]).all() && (first + span).cmpge(l[2]).all());
        assert!(
            (span - Vec2::new(0.07, 0.04)).max_element() < 0.002,
            "{span}"
        );
        assert!((abyss.keeps.x - 0.02).abs() < 0.001 && abyss.keeps.y == 0.0583);
    }

    #[test]
    fn its_light_is_before_the_middle_of_its_eyes() {
        let mut rising = Rising::new("a".into(), 0.03, 0.1, Element::Abyss(default()), 0);
        assert!(eyes_at(&rising).y > 0.05, "near its top without any");
        rising.eyes = vec![Vec3::new(-0.01, 0.06, 0.02), Vec3::new(0.01, 0.08, 0.02)];
        assert!(eyes_at(&rising).distance(Vec3::new(0.0, 0.07, 0.02)) < 1e-6);
    }
}
