//! A piece that awakens out of a mire, for a piece whose look says `mire` (format 76): night falls
//! and a great moon comes up behind where the piece is to stand; black water wells up out of the
//! board, scum on it and mist over it, and dead trees grow out of it all round (`Young`); the water
//! swells and the piece heaves itself up out of it, in three heaves (`HEAVES`), while its own
//! `rises` clip plays, each heave running out over the water in a ring. For a moment nothing moves.
//! Then it bellows (`WAKES`): the moon turns the color of what burns in its throat, and as the
//! bellow reaches them, the nearest first, the trees wake, which were never trees. Its hooves come
//! down (`STAMPS`) and they bow; and they sink, the moon goes and the water drains away (`DRAINS`),
//! until nothing of it is left. It is told, waited for and looked at as a piece raised out of a sea
//! is (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it short, the camera is
//! carried to it where it follows what is played, and a player who has turned the pieces' motion
//! off sees none of it.
//!
//! What stands round the mire is a model of the look's (`YoungLook`), as a piece's is, with a
//! skeleton and one clip made to the times here: each plays it from `YOUNG_AT` on, a little later
//! the farther off it stands. The rest is drawn by three shaders of our own: the night round the
//! board, with the moon and a dead wood against it (`mire/night.wesl`); the water, a sheet raised in
//! its vertex shader, with the moon and the trees on it (`mire/water.wesl`); and the mist, the
//! fireflies, the bubbles, what is thrown up and the piece's breath (`mire/motes.wesl`).
//!
//! **Nothing in it flashes**: the moon comes up once, turns once and goes, and what burns in the
//! piece's throat comes up once, wavers a little and goes out.
//!
//! What is how strong when ([`Night`]), where the moon is ([`moon`]) and where what stands round it
//! stands ([`places`]) have no systems in them.

use std::collections::BTreeMap;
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
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::appearance::{Appearance, Appearances, YoungLook};
use crate::board::{BoardOutline, PieceAt};
use crate::camera::OrbitCamera;
use crate::environment::{Chosen, Environments};
use crate::look::MaterialSpec;
use crate::net::WatchStatus;
use crate::rig::{self, Rigs};
use crate::sea::{CUT, Element, Rising, Shared, Spread, Swell, chance, linear, quads, smooth};
use crate::toon::Toons;
use crate::umbra::{edge, scene_material, toward, walls};
use crate::{assets, props};

const NIGHT_SHADER: &str = "shaders/mire_night.wesl";
const WATER_SHADER: &str = "shaders/mire_water.wesl";
const MOTES_SHADER: &str = "shaders/mire_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the first of what stands round it starts to grow out of the water: when its clip starts.
pub const YOUNG_AT: f32 = 0.8;
/// How much later the farthest does, and all it does after.
const LATEST: f32 = 0.45;
/// When the piece starts to be raised out of the water, and how long that takes; and its heaves,
/// from then.
pub const RISE_AT: f32 = 3.0;
pub const RISE: f32 = 2.8;
pub const HEAVES: [f32; 3] = [0.2, 1.1, 2.0];
/// When it bellows, and when its hooves come down.
pub const WAKES: f32 = 6.4;
pub const STAMPS: f32 = 7.75;
/// When the water starts to drain.
pub const DRAINS: f32 = 9.4;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = DRAINS + 2.1;
pub const HOLDS: f32 = DRAINS + 1.9;
pub const LENGTH: f32 = DRAINS + 2.6;

const DARK: Swell = Swell(0.0, 2.2, DRAINS + 0.9, LENGTH);
const VEIL: Swell = Swell(0.1, 2.3, DRAINS + 0.6, LENGTH - 0.2);
const MOON: Swell = Swell(0.5, 2.6, DRAINS + 0.2, LENGTH - 0.5);
const MIST: Swell = Swell(0.7, 2.8, DRAINS + 0.3, LENGTH - 0.4);
const FLIES: Swell = Swell(1.6, 2.9, WAKES - 0.5, WAKES);
const THROAT: Swell = Swell(WAKES, WAKES + 0.45, DRAINS - 0.2, DRAINS + 0.7);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Night {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How thick the night round the board stands.
    pub veil: f32,
    /// How far the water has come in, and how far it is swollen over what is to rise.
    pub floods: f32,
    pub swells: f32,
    /// How far up the moon is, and how far it has turned.
    pub moon: f32,
    pub turns: f32,
    pub mist: f32,
    /// How many of the fireflies are out: none once it has bellowed.
    pub flies: f32,
    /// How bright its throat burns.
    pub throat: f32,
    /// How far the water has drained.
    pub drains: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Night {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Night {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let up = RISE_AT + HEAVES[2];
        Night {
            dark: DARK.at(then) * left,
            veil: VEIL.at(then) * left,
            // From beyond the board to its edge at once, and then slowly over it.
            floods: 0.37 * smooth(0.0, 0.8, then)
                + 0.63 * ((then - 0.6) / (RISE_AT - 0.9)).clamp(0.0, 1.0),
            swells: smooth(RISE_AT - 1.2, RISE_AT + 0.2, then)
                * (1.0 - smooth(RISE_AT + HEAVES[1], up + 0.5, then)),
            moon: MOON.at(then) * left,
            turns: smooth(WAKES, WAKES + 1.1, then),
            mist: MIST.at(then) * left,
            flies: FLIES.at(then) * left,
            throat: THROAT.at(then) * left,
            drains: smooth(DRAINS, LENGTH - 0.15, then),
            left,
        }
    }

    /// How bright its throat burns, wavering.
    pub fn burns(&self, secs: f32) -> f32 {
        self.throat * (0.93 + 0.07 * (secs * 9.0).sin())
    }
}

/// Where the moon is (from the piece's foot) and how large (its radius), for a piece so tall, seen
/// from `toward` (level, 1 long): low behind it, so that it stands against it.
pub fn moon(tall: f32, toward: Vec2, up: f32) -> (Vec3, f32) {
    let away = Vec3::new(toward.x, 0.0, toward.y) * tall * 3.2;
    let radius = tall * 1.05;
    // It comes up as the night does.
    let high = tall * (0.35 + 0.62 * up);
    (Vec3::Y * high - away, radius)
}

// --- What stands round it --------------------------------------------------------------------

/// The most of them there are: as many as the shaders are told of.
pub const MOST: usize = 11;

/// Where each stands: how far round from straight behind the piece (degrees), how far off (in
/// reaches of the piece's), and how tall against it. None stands before it.
const PLACES: [(f32, f32, f32); MOST] = [
    (-24.0, 3.9, 1.34),
    (29.0, 3.6, 1.20),
    (-52.0, 3.3, 1.10),
    (58.0, 3.5, 1.30),
    (-79.0, 3.1, 0.98),
    (86.0, 3.0, 1.04),
    (-106.0, 3.2, 0.78),
    (112.0, 3.4, 0.84),
    (3.0, 5.6, 1.16),
    (-38.0, 6.0, 1.34),
    (43.0, 5.8, 1.18),
];
/// The nearest one stands to the piece, in the piece's reaches, and how far round (degrees) at the
/// most: never between it and whoever looks.
const NEAREST: f32 = 2.0;
const BESIDE: f32 = 122.0;
/// How much room one needs about its foot, in shares of its height, and any other piece on the
/// board, in shares of the height of what awakens; and how far round (degrees) one is moved to have
/// it.
const ROOTS: f32 = 0.20;
const OTHERS: f32 = 0.13;
const MOVED: [f32; 9] = [0.0, 7.0, -7.0, 14.0, -14.0, 21.0, -21.0, 28.0, -28.0];

/// One of what stands round the mire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Where, from the piece's foot (x, z).
    pub at: Vec2,
    /// How tall, and how far it is turned.
    pub tall: f32,
    pub yaw: f32,
    /// How much later than the first it does what it does.
    pub late: f32,
}

/// Where they stand round a piece that reaches so far and is so tall, as it is seen from `toward`
/// (level, 1 long), within the night (`middle` and `half`, from the piece's foot) and clear of
/// what else stands on the board (`others`, from that foot too): each looking at the piece, and a
/// little at whoever looks. One that has no room is moved round the piece until it has, or left
/// out.
pub fn places(
    (reach, tall): (f32, f32),
    toward: Vec2,
    (middle, half): (Vec2, Vec2),
    others: &[Vec2],
) -> Vec<Place> {
    let (near, far) = PLACES
        .iter()
        .fold((f32::MAX, 0.0f32), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let mut all: Vec<Place> = Vec::new();
    for (i, (round, off, size)) in PLACES.into_iter().enumerate() {
        let room = tall * size * ROOTS;
        let free = MOVED.iter().find_map(|moved| {
            let round = round + moved;
            let way = Vec2::from_angle(round.to_radians()).rotate(-toward);
            let away = (reach * off).min(edge(middle, half, way) * 0.84);
            let at = way * away;
            let clear = round.abs() < BESIDE
                && away > reach * NEAREST
                && others.iter().all(|p| p.distance(at) > room + tall * OTHERS)
                && all.iter().all(|p| p.at.distance(at) > reach * 1.2);
            clear.then_some((way, at))
        });
        let Some((way, at)) = free else {
            continue;
        };
        let looks = (-way + toward * 0.55).normalize_or(toward);
        all.push(Place {
            at,
            tall: tall * size,
            // The front of a model is its -z.
            yaw: (-looks.x).atan2(-looks.y) + (chance(83_001 + i as u32) - 0.5) * 0.5,
            late: LATEST * (0.8 * (off - near) / (far - near) + 0.2 * chance(83_101 + i as u32)),
        });
    }
    all
}

/// The model of what stands round the mire, ready before it is needed: read as soon as the game's
/// look is known, so that nothing is waited for when the scene begins.
#[derive(Resource, Default)]
struct Young {
    look: Option<YoungLook>,
    parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// How tall the model is, and how long its clip.
    tall: f32,
    clip: Handle<AnimationClip>,
}

/// The moment its clip is played as.
const MOMENT: &str = "mire";

/// The first of a look's pieces that awakens in a mire with something standing round it: a look
/// with several is given the one model, as they never play together.
fn young_of(look: &Appearance) -> Option<&YoungLook> {
    look.pieces
        .values()
        .find_map(|p| p.mire.as_ref()?.young.as_ref())
}

fn make_ready(
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    server: Res<AssetServer>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    (mut toons, mut rigs, mut young): (ResMut<Toons>, ResMut<Rigs>, ResMut<Young>),
) {
    let look = (watch.table.as_ref()).and_then(|t| appearances.for_game(&t.info.id));
    let wanted = look.and_then(young_of);
    if young.look.as_ref() == wanted {
        return;
    }
    let (Some(look), Some(wanted), Some(mut materials)) = (look, wanted, materials) else {
        *young = Young::default();
        return;
    };
    let plain = MaterialSpec::default();
    let of = |name: Option<&String>| look.material(name);
    let parts: Vec<_> = assets::model_parts(&wanted.model)
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let spec = of(wanted.parts.get(part))
                .or_else(|| of(wanted.material.as_ref()))
                .unwrap_or(&plain);
            (
                props::part(&server, &wanted.model, i),
                toons.add(&mut materials, &server, spec),
            )
        })
        .collect();
    let clips = BTreeMap::from([(MOMENT.to_string(), wanted.clip.clone())]);
    if let Some((first, others)) = parts.split_first() {
        let others: Vec<Handle<Mesh>> = others.iter().map(|(mesh, _)| mesh.clone()).collect();
        rigs.register(&server, &wanted.model, &first.0, &others, &clips);
    }
    let clip = assets::model_animations(&wanted.model)
        .iter()
        .position(|c| *c == wanted.clip)
        .map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(assets::path(&wanted.model))))
        .unwrap_or_default();
    *young = Young {
        look: Some(wanted.clone()),
        parts,
        tall: assets::model_span(&wanted.model).map_or(0.0, |(low, high)| high - low),
        clip,
    };
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Mire {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how high the night stands, and when it
    /// bellows.
    pub size: Vec4,
    /// The night's middle (x, z) from the foot, and half how far it reaches (x, z).
    pub spread: Vec4,
    /// Half the board (x, z); how thick the night round it stands, and how much mist there is.
    pub board: Vec4,
    /// How far the water has come in and is swollen, how far up the moon is and how far it has
    /// turned.
    pub comes: Vec4,
    /// How many fireflies are out, how bright its throat burns, how far the water has drained, and
    /// what is left of all of it.
    pub goes: Vec4,
    /// Where the moon is from the foot, and its radius.
    pub moon: Vec4,
    /// Its light, linear, and when the piece starts to rise.
    pub pale: Vec4,
    /// The light in its throat, linear, and when its hooves come down.
    pub glow: Vec4,
    /// Where its maw is from the foot.
    pub maw: Vec4,
    /// When it heaves, from when it starts to rise.
    pub heaves: Vec4,
    /// What stands round it: where (x, z) from the foot, how tall (0 for none), and how much later
    /// than the first it does what it does.
    pub young: [Vec4; MOST],
}

scene_material!(
    /// The night's, drawn on walls seen from within alone.
    NightMaterial,
    mire: Mire,
    false,
    NIGHT_SHADER,
    2.0,
    Some(Face::Back),
    false
);
scene_material!(
    /// The water's: solid, so drawn first of them all and into the depth buffer, whichever swell of
    /// it lies before another.
    WaterMaterial,
    mire: Mire,
    true,
    WATER_SHADER,
    1.0,
    None,
    true
);
scene_material!(
    /// The mist's, the fireflies', the bubbles', the spray's and the breath's.
    MotesMaterial,
    mire: Mire,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many rings the water's sheet has, and how many points round each.
const RINGS: u32 = 110;
const ROUND: u32 = 168;

/// The water: a sheet round what rises, out to the night's far wall, its rings the closer the
/// nearer to it, where the water moves most. Its first texture coordinates are how far out each
/// point is (0 to 1) and how far round.
fn water(middle: Vec2, half: Vec2) -> Mesh {
    let (mut at, mut lies, mut indices) = (vec![], vec![], vec![]);
    for ring in 0..=RINGS {
        let k = ring as f32 / RINGS as f32;
        for i in 0..=ROUND {
            let round = i as f32 / ROUND as f32;
            let way = Vec2::from_angle(TAU * round);
            let p = way * edge(middle, half, way) * (0.25 * k + 0.75 * k * k);
            at.push([p.x, 0.0, p.y]);
            lies.push([k, round]);
        }
    }
    for ring in 0..RINGS {
        for i in 0..ROUND {
            let a = ring * (ROUND + 1) + i;
            let b = a + ROUND + 1;
            indices.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lies)
    .with_inserted_indices(Indices::U32(indices))
}

/// How many banks of mist there are, fireflies, bubbles, gobs of mire thrown up, and puffs of the
/// piece's breath.
const MOTES: [u32; 5] = [100, 90, 130, 520, 70];

// --- The scene -------------------------------------------------------------------------------

/// How high the night stands over the board: well over the piece, and never lower than this.
const HIGH_LEAST: f32 = 0.26;
/// The moon's light and that of the piece's throat, where a look gives none.
const PALE: [f32; 3] = [0.74, 0.86, 0.56];
const GLOW: [f32; 3] = [1.0, 0.13, 0.05];
/// How bright the moon and the throat are on the piece, against the environment's own light on the
/// table; and what the sky gives all of it, against the moon.
const MOONLIT: f32 = 0.95;
const SKY: f32 = 0.30;
const BURNS: f32 = 0.62;
/// How large what stands round it is while it is not to be seen: drawn all the same, so that it is
/// ready when it is.
const UNSEEN: f32 = 0.004;

/// A part of the mire, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Night(Handle<NightMaterial>),
    Water(Handle<WaterMaterial>),
    Motes(Handle<MotesMaterial>),
    /// One of what stands round it, how large its model is drawn, and whether it has begun its
    /// clip.
    Young(Place, f32, bool),
    /// A lamp of the moon's light, to the left (-1) or the right (1) behind the piece, with its
    /// intensity at its brightest.
    Moon(f32, f32),
    /// What the sky gives the front of it, with its intensity at its brightest.
    Sky(f32),
    /// The light in its throat, with its intensity at its brightest.
    Throat(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    nights: ResMut<'w, Assets<NightMaterial>>,
    waters: ResMut<'w, Assets<WaterMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// Where the piece's maw is, from its foot: its look's, else halfway up its front.
fn maw(rising: &Rising) -> Vec3 {
    let own = rising.eyes.first().copied();
    own.unwrap_or(Vec3::new(0.0, rising.tall * 0.4, rising.reach * 0.8))
}

/// Gives the mire that has just begun to gather its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    outline: Res<BoardOutline>,
    young: Res<Young>,
    begun: Query<(Entity, &Rising, &Transform), Added<Rising>>,
    cameras: Query<&GlobalTransform, With<OrbitCamera>>,
    pieces: Query<&Transform, With<PieceAt>>,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    for (entity, rising, foot) in &begun {
        let Element::Mire(look) = &rising.element else {
            continue;
        };
        let spread = Spread::over(&outline.0, foot.translation.xz(), rising.tall);
        commands.entity(entity).insert(spread);
        let (reach, tall) = (rising.reach, rising.tall);
        let high = HIGH_LEAST.max(tall * 2.8);
        let toward = toward(cameras.iter().next(), foot.translation);
        let stand = match (&look.young, &young.look) {
            (Some(asked), Some(ready)) if asked == ready && young.tall > 0.0 => {
                let foot = foot.translation;
                let others: Vec<Vec2> = pieces
                    .iter()
                    .map(|at| (at.translation - foot).xz())
                    // Not itself.
                    .filter(|p| p.length() > reach * 0.2)
                    .collect();
                places((reach, tall), toward, (spread.middle, spread.half), &others)
            }
            _ => Vec::new(),
        };
        let mut told = [Vec4::ZERO; MOST];
        for (one, place) in told.iter_mut().zip(&stand) {
            *one = Vec4::new(place.at.x, place.at.y, place.tall, place.late);
        }
        let mire = Mire {
            size: Vec4::new(reach, tall, high, WAKES),
            spread: Vec4::new(
                spread.middle.x,
                spread.middle.y,
                spread.half.x,
                spread.half.y,
            ),
            board: Vec4::new(spread.board.x, spread.board.y, 0.0, 0.0),
            pale: linear(look.moon.unwrap_or(PALE)).extend(RISE_AT),
            glow: linear(look.glow.unwrap_or(GLOW)).extend(STAMPS),
            maw: maw(rising).extend(0.0),
            heaves: Vec3::from_array(HEAVES).extend(0.0),
            young: told,
            ..default()
        };
        let noise = || shared.noise.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let night = makers.nights.add(NightMaterial {
            mire,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The night round the mire"),
            Part::Night(night.clone()),
            Mesh3d(meshes.add(walls(spread.middle, spread.half, high))),
            MeshMaterial3d(night),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let sheet = makers.waters.add(WaterMaterial {
            mire,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The mire"),
            Part::Water(sheet.clone()),
            Mesh3d(meshes.add(water(spread.middle, spread.half))),
            MeshMaterial3d(sheet),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            mire,
            noise: noise(),
        });
        commands.spawn((
            Name::new("Mist, fireflies and spray"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(quads(&MOTES))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        for place in stand {
            let Some((first, others)) = young.parts.split_first() else {
                break;
            };
            let one = commands
                .spawn((
                    Name::new("One of what stands round the mire"),
                    Part::Young(place, place.tall / young.tall, false),
                    Mesh3d(first.0.clone()),
                    MeshMaterial3d(first.1.clone()),
                    hidden(&place),
                    rig::Stand(false),
                    unseen.clone(),
                    ChildOf(entity),
                ))
                .id();
            for (mesh, material) in others {
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    unseen.clone(),
                    ChildOf(one),
                ));
            }
        }
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = reach.max(tall * 0.6);
        let lumens = lux * 2.0 * TAU * away * away;
        let lamp = |color: [f32; 3], range: f32| PointLight {
            color: Color::srgb(color[0], color[1], color[2]),
            intensity: 0.0,
            range: away * range,
            ..default()
        };
        let pale = look.moon.unwrap_or(PALE);
        for side in [-1.0, 1.0] {
            commands.spawn((
                Name::new("The moon's light"),
                Part::Moon(side, lumens * MOONLIT * 4.0),
                lamp(pale, 14.0),
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        }
        commands.spawn((
            Name::new("The night sky's light"),
            Part::Sky(lumens * SKY * 4.0),
            lamp(pale, 14.0),
            Transform::from_xyz(0.0, tall, 0.0),
            ChildOf(entity),
        ));
        commands.spawn((
            Name::new("The light in its throat"),
            Part::Throat(lumens * BURNS),
            lamp(look.glow.unwrap_or(GLOW), 14.0),
            Transform::from_xyz(0.0, tall, 0.0),
            ChildOf(entity),
        ));
    }
}

/// One of what stands round it, where it is not seen: under the board, and all but nothing.
fn hidden(place: &Place) -> Transform {
    Transform::from_xyz(place.at.x, -0.004, place.at.y).with_scale(Vec3::splat(UNSEEN))
}

/// Draws the mire round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (young, clips): (Res<Young>, Option<Res<Assets<AnimationClip>>>),
    scenes: Query<(&Rising, &GlobalTransform)>,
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
        let Ok((rising, foot)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Mire(look) = &rising.element else {
            continue;
        };
        let night = Night::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let toward = toward(cameras.iter().next(), foot);
        let (reach, tall) = (rising.reach, rising.tall);
        let (moon, radius) = moon(tall, toward, night.moon);
        let burns = night.burns(rising.secs);
        // The moon's light: its own, then the color of the throat's.
        let turned = |pale: [f32; 3], glow: [f32; 3]| {
            let [pale, glow] = [pale, glow].map(|c| Color::srgb(c[0], c[1], c[2]).to_linear());
            Color::from(pale.mix(&glow, 0.80 * night.turns))
        };
        let light = turned(look.moon.unwrap_or(PALE), look.glow.unwrap_or(GLOW));
        let now = |m: &mut Mire| {
            m.foot = foot.extend(rising.secs);
            m.board.z = night.veil;
            m.board.w = night.mist;
            m.comes = Vec4::new(night.floods, night.swells, night.moon, night.turns);
            m.goes = Vec4::new(night.flies, burns, night.drains, night.left);
            m.moon = moon.extend(radius);
        };
        match &mut *part {
            Part::Night(h) => {
                if let Some(mut m) = makers.nights.get_mut(&*h) {
                    now(&mut m.mire);
                }
            }
            Part::Water(h) => {
                if let Some(mut m) = makers.waters.get_mut(&*h) {
                    now(&mut m.mire);
                }
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(&*h) {
                    now(&mut m.mire);
                }
            }
            Part::Young(place, size, begun) => {
                let length = clips
                    .as_ref()
                    .and_then(|c| c.get(&young.clip))
                    .map_or(0.0, AnimationClip::duration);
                let since = rising.secs - YOUNG_AT - place.late;
                if since >= 0.0 && !*begun && length > 0.0 && rising.cut.is_none() {
                    *begun = true;
                    commands
                        .entity(entity)
                        .insert(rig::Play(MOMENT.to_string()));
                }
                // Seen once the clip is faded into, and not as it is faded out of: it is under the
                // board as it begins and as it ends.
                let fade = rig::FADE.as_secs_f32() + 0.05;
                *at = if *begun && since > fade && since < length - 0.1 {
                    Transform::from_xyz(
                        place.at.x,
                        -place.tall * 1.2 * (1.0 - night.left),
                        place.at.y,
                    )
                    .with_rotation(Quat::from_rotation_y(place.yaw))
                    .with_scale(Vec3::splat(*size))
                } else {
                    hidden(place)
                };
            }
            Part::Moon(side, lumens) => {
                // Behind its shoulders, whoever looks from wherever: it is drawn by its edges.
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.5 - toward * 1.5) * reach.max(tall * 0.6);
                at.translation = Vec3::new(level.x, tall * 1.45, level.y);
                if let Some(mut lamp) = lamp {
                    lamp.intensity = *lumens * night.moon;
                    lamp.color = light;
                }
            }
            Part::Sky(lumens) => {
                let level = toward * reach.max(tall * 0.6) * 2.0;
                at.translation = Vec3::new(level.x, tall * 1.7, level.y);
                if let Some(mut lamp) = lamp {
                    lamp.intensity = *lumens * night.moon;
                    lamp.color = light;
                }
            }
            Part::Throat(lumens) => {
                let maw = maw(rising);
                let out = Vec3::new(maw.x, 0.0, maw.z).normalize_or(Vec3::Z);
                at.translation = maw + out * reach * 0.55 + Vec3::Y * tall * 0.10;
                if let Some(mut lamp) = lamp {
                    lamp.intensity = *lumens * burns;
                }
            }
        }
    }
}

pub struct MirePlugin;

impl Plugin for MirePlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (NIGHT_SHADER, include_bytes!("mire/night.wesl").as_slice()),
            (WATER_SHADER, include_bytes!("mire/water.wesl").as_slice()),
            (MOTES_SHADER, include_bytes!("mire/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.init_resource::<Young>()
            .add_plugins((
                MaterialPlugin::<NightMaterial>::default(),
                MaterialPlugin::<WaterMaterial>::default(),
                MaterialPlugin::<MotesMaterial>::default(),
            ))
            .add_systems(Update, (make_ready, gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn night_falls_the_mire_wells_up_and_nothing_of_it_is_left() {
        let start = Night::at(0.0, None);
        assert_eq!(
            start,
            Night {
                left: 1.0,
                ..default()
            }
        );
        // The night is whole and the water over the board before the piece is raised; which is up
        // before it bellows, with a moment between.
        let raised = Night::at(RISE_AT, None);
        assert!(raised.dark == 1.0 && raised.veil == 1.0 && raised.floods == 1.0);
        assert!(raised.moon == 1.0 && raised.swells > 0.9 && raised.throat == 0.0);
        const { assert!(RISE_AT + RISE + 0.4 < WAKES) };
        const { assert!(HEAVES[2] < RISE) };
        let still = Night::at(WAKES, None);
        assert_eq!((still.swells, still.turns, still.flies), (0.0, 0.0, 0.0));
        // It has bellowed, and the moon turned, when its hooves come down.
        let stamped = Night::at(STAMPS, None);
        assert!(stamped.turns == 1.0 && stamped.throat == 1.0 && stamped.drains == 0.0);
        const { assert!(STAMPS < DRAINS) };
        let end = Night::at(LENGTH, None);
        assert_eq!((end.dark, end.veil, end.moon), (0.0, 0.0, 0.0));
        assert_eq!((end.mist, end.throat, end.drains), (0.0, 0.0, 1.0));
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn the_mire_cut_short_fades_from_where_it_was() {
        let mut last = Night::at(7.0, Some(7.0));
        assert_eq!(last, Night::at(7.0, None));
        for i in 1..=20 {
            let now = Night::at(7.0 + CUT * i as f32 / 20.0, Some(7.0));
            assert!(now.dark <= last.dark && now.left <= last.left && now.turns == last.turns);
            last = now;
        }
        assert_eq!((last.dark, last.moon, last.left), (0.0, 0.0, 0.0));
        assert_eq!(last.burns(8.1), 0.0);
    }

    #[test]
    fn nothing_in_the_mire_flashes() {
        // The moon comes up once, turns once and goes; the throat comes up once, wavers by no more
        // than a seventh, and goes out once.
        let burns = |t: f32| Night::at(t, None).burns(t);
        for t in moments() {
            let (a, b) = (Night::at(t, None), Night::at(t + 0.01, None));
            assert!((a.moon - b.moon).abs() < 0.02, "the moon at {t}");
            assert!((a.turns - b.turns).abs() < 0.02, "its color at {t}");
            assert!((burns(t + 0.01) - burns(t)).abs() < 0.05, "at {t}");
        }
        for t in moments().filter(|t| (WAKES + 0.45..DRAINS - 0.2).contains(t)) {
            assert!((0.85..=1.0).contains(&burns(t)), "{} at {t}", burns(t));
        }
    }

    #[test]
    fn the_moon_stands_behind_the_piece_wherever_it_is_seen_from() {
        for turn in 0..8 {
            let toward = Vec2::from_angle(TAU * turn as f32 / 8.0);
            let (at, radius) = moon(0.1, toward, 1.0);
            assert!(at.xz().normalize().dot(toward) < -0.999, "{at}");
            assert!(at.y + radius > 0.1 && at.y > 0.0, "over it: {at}");
            // It comes up.
            assert!(moon(0.1, toward, 0.0).0.y < at.y);
        }
    }

    #[test]
    fn what_stands_round_the_mire_stands_behind_and_beside_the_piece() {
        let (reach, tall) = (0.03, 0.1);
        let toward = Vec2::new(0.6, 0.8);
        let half = Vec2::splat(0.5);
        let all = places((reach, tall), toward, (Vec2::ZERO, half), &[]);
        assert_eq!(all.len(), MOST);
        for (i, place) in all.iter().enumerate() {
            // Clear of the piece, and not between it and whoever looks.
            assert!(place.at.length() > reach * NEAREST, "{place:?}");
            let way = place.at.normalize();
            assert!(way.dot(toward) < 0.5, "before it: {place:?}");
            assert!((0.0..=LATEST).contains(&place.late), "{place:?}");
            // Its front (its model's -z) is to the piece more than away from it.
            let front = Quat::from_rotation_y(place.yaw) * Vec3::NEG_Z;
            assert!(front.xz().dot(way) < 0.3, "looks away: {place:?}");
            for other in &all[i + 1..] {
                assert!(place.at.distance(other.at) > reach, "{place:?} {other:?}");
            }
        }
        // The nearer wake first.
        let by =
            |f: fn(f32, f32) -> f32, from: f32| all.iter().map(|p| p.at.length()).fold(from, f);
        let late = |far: f32| all.iter().find(|p| p.at.length() == far).unwrap().late;
        assert!(late(by(f32::min, 9.0)) < late(by(f32::max, 0.0)));
        // At the edge of the night, those with no room are left out, and none is beyond it.
        let middle = Vec2::new(0.42, 0.0);
        let cramped = places((reach, tall), toward, (middle, half), &[]);
        assert!(!cramped.is_empty() && cramped.len() <= MOST);
        for place in cramped {
            assert!((place.at - middle).abs().cmple(half).all(), "{place:?}");
        }
        // Where another piece stands none does: it is moved round, or left out.
        let others = [all[0].at, all[3].at + Vec2::new(0.004, 0.0), all[4].at];
        let round = places((reach, tall), toward, (Vec2::ZERO, half), &others);
        assert!(round.len() >= MOST - 2, "{}", round.len());
        for place in round {
            let near = others.iter().map(|p| p.distance(place.at));
            assert!(near.fold(9.0, f32::min) > tall * 0.25, "{place:?}");
            assert!(place.at.normalize().dot(toward) < 0.6, "{place:?}");
        }
    }

    #[test]
    fn the_water_reaches_from_what_rises_to_the_far_wall() {
        let (middle, half) = (Vec2::new(0.1, -0.05), Vec2::new(0.5, 0.4));
        let mesh = water(middle, half);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no places")
        };
        let (lo, hi) = at.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| {
            let p = Vec2::new(p[0], p[2]);
            (lo.min(p), hi.max(p))
        });
        assert!(lo.distance(middle - half) < 0.03, "{lo}");
        assert!(hi.distance(middle + half) < 0.03, "{hi}");
        assert_eq!(at[0], [0.0, 0.0, 0.0]);
        let last = mesh.indices().unwrap().iter().max().unwrap();
        assert!(last < at.len());
    }
}
