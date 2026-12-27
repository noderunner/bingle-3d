//! A piece that awakens out of a mire, for a piece whose look says `mire` (format 76): night falls
//! and a moon comes up over where the piece is to stand, its light a shaft down through the mist;
//! black water wells up out of the area, scum on it, and dead trees grow out of it all round
//! (`Young`); the water swells and the piece heaves itself up out of it, in three heaves (`HEAVES`),
//! while its own `rises` clip plays, each heave running out over the water in a ring. For a moment
//! nothing moves. Then it bellows (`WAKES`): the moon turns the color of what burns in its throat, and
//! as the bellow reaches them, the nearest first, the trees wake, which were never trees. Its hooves
//! come down (`STAMPS`) and they bow; and they sink, the moon goes and the water drains away
//! (`DRAINS`), until nothing of it is left. It is told, waited for and looked at as a piece raised out
//! of a sea is (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it short, the
//! camera is carried to it where it follows what is played, and a player who has turned the pieces'
//! motion off sees none of it.
//!
//! **All of it keeps to the area** (`plot.rs`): the water ends at its outline, and the trees stand in
//! it, as large as there is room for, cut off at the outline up to where nothing stands beside it. The
//! moon is a ball that hangs in the air over all that, and is one from wherever it is looked at.
//!
//! What stands round the mire is a model of the look's (`cast.rs`), as a piece's is, with a
//! skeleton and one clip made to the times here: each plays it from `YOUNG_AT` on, a little later
//! the farther off it stands. The mist is a body of air (`air.rs`), with the moon's light in it. The
//! rest is drawn by three shaders of our own: the moon (`mire/moon.wesl`); the water, a sheet raised in
//! its vertex shader, with the moon and the trees on it (`mire/water.wesl`); and the fireflies, the
//! bubbles, what is thrown up and the piece's breath (`mire/motes.wesl`).
//!
//! **Nothing in it flashes**: the moon comes up once, turns once and goes, and what burns in the
//! piece's throat comes up once, wavers a little and goes out.
//!
//! What is how strong when ([`Night`]), where the moon is ([`moon`]) and where what stands round it
//! stands ([`places`]) have no systems in them.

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
use crate::board::{BoardFloor, PieceAt};
use crate::cast::{self, Cast, Cut, Cutter, Faces, Looker, UNSEEN};
use crate::environment::{Chosen, Environments};
use crate::plot::{Plot, Plots};
use crate::sea::{CUT, Element, Rising, Shared, Swell, chance, floor_from, linear, quads, smooth};
use crate::umbra::scene_material;

const MOON_SHADER: &str = "shaders/mire_moon.wesl";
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
const MOON: Swell = Swell(0.5, 2.6, DRAINS + 0.2, LENGTH - 0.5);
const MIST: Swell = Swell(0.7, 2.8, DRAINS + 0.3, LENGTH - 0.4);
const FLIES: Swell = Swell(1.6, 2.9, WAKES - 0.5, WAKES);
const THROAT: Swell = Swell(WAKES, WAKES + 0.45, DRAINS - 0.2, DRAINS + 0.7);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Night {
    /// How far the room's light is let down.
    pub dark: f32,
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
            // To the area's edge at once, and then slowly over it.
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
/// from `toward` (level, 1 long), over ground whose air is clear from `clear` up: over the piece and a
/// little behind it.
pub fn moon(tall: f32, toward: Vec2, clear: f32, up: f32) -> (Vec3, f32) {
    let radius = tall * 0.36;
    let away = Vec3::new(toward.x, 0.0, toward.y) * tall * 0.85;
    let hangs = (tall * 2.05).max(clear + radius * 1.3);
    // It comes up as the night does.
    (Vec3::Y * (hangs - tall * 0.5 * (1.0 - up)) - away, radius)
}

// --- What stands round it --------------------------------------------------------------------

/// The most of them there are: as many as the shaders are told of.
pub const MOST: usize = 11;

/// Where each stands: how far round from straight behind the piece (degrees), how far off (in
/// reaches of the piece's, where the area goes so far), and how tall against it. None stands before it.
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
const NEAREST: f32 = 1.45;
const BESIDE: f32 = 122.0;
/// How small one is made at the least where there is little room, against how tall it is else.
const LEAST: f32 = 0.42;
/// How much room one needs about its foot, in shares of its height, and any other piece on the
/// board, in shares of the height of what awakens; and how far round (degrees) one is moved to have
/// it.
const ROOTS: f32 = 0.16;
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

/// Where they stand round a piece that reaches so far and is so tall ([`stood`]).
pub fn places(piece: (f32, f32), toward: Vec2, plot: &Plot, others: &[Vec2]) -> Vec<Place> {
    stood((&PLACES, LATEST), piece, toward, plot, others)
}

/// Where what is to stand at these places (as [`PLACES`] says them), the farthest so much later than the
/// first, does so round a piece that reaches so far and is so tall, as it is seen from `toward`
/// (level, 1 long), on this ground and clear of what else stands on the board (`others`, from the
/// piece's foot): each looking at the piece, and a little at whoever looks. The less room there is the
/// smaller they are, and the nearer; and one that has none is moved round the piece until it has, or
/// left out.
pub fn stood(
    (wanted, latest): (&[(f32, f32, f32)], f32),
    (reach, tall): (f32, f32),
    toward: Vec2,
    plot: &Plot,
    others: &[Vec2],
) -> Vec<Place> {
    let (near, far) = wanted
        .iter()
        .fold((f32::MAX, 0.0f32), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let mut all: Vec<Place> = Vec::new();
    for (i, (round, off, size)) in wanted.iter().copied().enumerate() {
        let free = MOVED.iter().find_map(|moved| {
            let round = round + moved;
            let way = Vec2::from_angle(round.to_radians()).rotate(-toward);
            // The nearer the area's end is, the smaller: its foot has its room inside that.
            let ends = plot.ends(way);
            let fits = (ends / (reach * off)).clamp(LEAST, 1.0);
            let tall = tall * size * fits;
            // Those that would stand on the outline stand one before another.
            let back = 1.0 - 0.22 * chance(83_201 + i as u32);
            let away = (reach * off).min((ends - tall * ROOTS) * back);
            let at = way * away;
            let clear = round.abs() < BESIDE
                && away > reach * NEAREST
                && plot.depth(at) > tall * ROOTS * 0.8
                && others
                    .iter()
                    .all(|p| p.distance(at) > tall * (ROOTS + OTHERS))
                && all
                    .iter()
                    .all(|p| p.at.distance(at) > (p.tall + tall) * ROOTS * 0.9);
            clear.then_some((way, at, tall))
        });
        let Some((way, at, tall)) = free else {
            continue;
        };
        let looks = (-way + toward * 0.55).normalize_or(toward);
        all.push(Place {
            at,
            tall,
            // The front of a model is its -z.
            yaw: (-looks.x).atan2(-looks.y) + (chance(83_001 + i as u32) - 0.5) * 0.5,
            late: latest * (0.8 * (off - near) / (far - near) + 0.2 * chance(83_101 + i as u32)),
        });
    }
    all
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Mire {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, and when it bellows.
    pub size: Vec4,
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
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// The moon's: solid, as a ball is.
    MoonMaterial,
    mire: Mire,
    true,
    MOON_SHADER,
    1.5,
    None,
    true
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
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The fireflies', the bubbles', the spray's and the breath's.
    MotesMaterial,
    mire: Mire,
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

/// How many rings the water's sheet has, and how many points round each.
const RINGS: u32 = 110;
const ROUND: u32 = 168;

/// The water: a sheet round what rises, out to the farthest corner of its area, its rings the closer
/// the nearer to it, where the water moves most.
fn water(farthest: f32) -> Mesh {
    let (mut at, mut indices) = (vec![], vec![]);
    for ring in 0..=RINGS {
        let k = ring as f32 / RINGS as f32;
        for i in 0..=ROUND {
            let way = Vec2::from_angle(TAU * i as f32 / ROUND as f32);
            let p = way * farthest * (0.45 * k + 0.55 * k * k);
            at.push([p.x, 0.0, p.y]);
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
    .with_inserted_indices(Indices::U32(indices))
}

/// How many fireflies there are, bubbles, gobs of mire thrown up, and puffs of the piece's breath.
const MOTES: [u32; 4] = [60, 90, 520, 70];

// --- The scene -------------------------------------------------------------------------------

/// The mist: how thick it is (how much of the light through as much of it as it reaches is lost, as a
/// power of e), its color where only the room lights it, and how bright the moon is in it.
const THICK: f32 = 8.0;
const MIST_COLOR: Vec3 = Vec3::new(0.0045, 0.0085, 0.0050);
const MOON_IN_MIST: f32 = 0.16;
/// The moon's light and that of the piece's throat, where a look gives none.
const PALE: [f32; 3] = [0.74, 0.86, 0.56];
const GLOW: [f32; 3] = [1.0, 0.13, 0.05];
/// How bright the inside is of what is cut by the board's border, against the light of the throat.
const CUT_LIGHT: f32 = 0.03;
/// How bright the moon and the throat are on the piece, against the environment's own light on the
/// table; and what the sky gives all of it, against the moon.
const MOONLIT: f32 = 0.95;
const SKY: f32 = 0.30;
const BURNS: f32 = 0.62;

/// A part of the mire, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Moonball(Handle<MoonMaterial>),
    Water(Handle<WaterMaterial>),
    Motes(Handle<MotesMaterial>),
    Mist(Handle<AirMaterial>),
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
    moons: ResMut<'w, Assets<MoonMaterial>>,
    waters: ResMut<'w, Assets<WaterMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
    cutter: Cutter<'w>,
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
    floor: Res<BoardFloor>,
    cast: Res<Cast>,
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<crate::map_zoom::Zooms>>,
    looker: Looker,
    pieces: Query<&Transform, With<PieceAt>>,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, rising, foot, on) in &begun {
        let Element::Mire(look) = &rising.element else {
            continue;
        };
        let border = floor_from(floor.0, rising.on_table(foot.translation).xz());
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        let faces = looker.faces(world);
        commands.entity(entity).insert((faces, Air(plot.clear())));
        let (reach, tall) = (rising.reach, rising.tall);
        let toward = faces.0;
        let young = look.young.as_ref().and_then(|asked| cast.of(asked));
        let stand = match young {
            Some(young) if young.tall > 0.0 => {
                let foot = foot.translation;
                let others: Vec<Vec2> = pieces
                    .iter()
                    .map(|at| (at.translation - foot).xz() * rising.view.scale)
                    // Not itself.
                    .filter(|p| p.length() > reach * 0.2)
                    .collect();
                places((reach, tall), toward, &plot, &others)
            }
            _ => Vec::new(),
        };
        let mut told = [Vec4::ZERO; MOST];
        for (one, place) in told.iter_mut().zip(&stand) {
            *one = Vec4::new(place.at.x, place.at.y, place.tall, place.late);
        }
        let mire = Mire {
            size: Vec4::new(reach, tall, 0.0, WAKES),
            pale: linear(look.moon.unwrap_or(PALE)).extend(RISE_AT),
            glow: linear(look.glow.unwrap_or(GLOW)).extend(STAMPS),
            maw: maw(rising).extend(0.0),
            heaves: Vec3::from_array(HEAVES).extend(0.0),
            young: told,
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let noise = || shared.noise.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let inside = || plot.inside.clone();
        let ball = makers.moons.add(MoonMaterial {
            mire,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The moon"),
            Part::Moonball(ball.clone()),
            Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(48, 32))),
            MeshMaterial3d(ball),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let (mist, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Mist"), Part::Mist(mist), air, ChildOf(entity)));
        let sheet = makers.waters.add(WaterMaterial {
            mire,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The mire"),
            Part::Water(sheet.clone()),
            Mesh3d(meshes.add(water(plot.keeps.y))),
            MeshMaterial3d(sheet),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            mire,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Fireflies and spray"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(quads(&MOTES))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let flesh = linear(look.glow.unwrap_or(GLOW)) * CUT_LIGHT;
        let cut = Cut::at(border, flesh).within(&plot);
        for (young, place) in young
            .iter()
            .flat_map(|y| stand.iter().map(move |p| (y, *p)))
        {
            young.spawn_cut(
                &mut commands,
                &mut makers.cutter,
                &cut,
                "One of what stands round the mire",
                Part::Young(place, place.tall / young.tall, false),
                hidden(&place),
                entity,
            );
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

/// How high over the foot of a scene the air is clear (`Plot::clear`).
#[derive(Component, Debug, Clone, Copy)]
struct Air(f32);

/// Draws the mire round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces, &Air)>,
    mut parts: Query<(
        Entity,
        &mut Part,
        &ChildOf,
        &mut Transform,
        Option<&mut PointLight>,
    )>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (entity, mut part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces, air)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Mire(look) = &rising.element else {
            continue;
        };
        let night = Night::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let toward = faces.0;
        let (reach, tall) = (rising.reach, rising.tall);
        let (moon, radius) = moon(tall, toward, air.0, night.moon);
        let burns = night.burns(rising.secs);
        // The moon's light: its own, then the color of the throat's.
        let turned = |pale: [f32; 3], glow: [f32; 3]| {
            let [pale, glow] = [pale, glow].map(|c| Color::srgb(c[0], c[1], c[2]).to_linear());
            Color::from(pale.mix(&glow, 0.80 * night.turns))
        };
        let light = turned(look.moon.unwrap_or(PALE), look.glow.unwrap_or(GLOW));
        let now = |m: &mut Mire| {
            m.foot = foot.extend(rising.secs);
            m.comes = Vec4::new(night.floods, night.swells, night.moon, night.turns);
            m.goes = Vec4::new(night.flies, burns, night.drains, night.left);
            m.moon = moon.extend(radius);
        };
        match &mut *part {
            Part::Moonball(h) => {
                if let Some(mut m) = makers.moons.get_mut(&*h) {
                    now(&mut m.mire);
                }
            }
            Part::Mist(h) => airs.now(h, foot, rising.secs, |air| {
                // It lies on the water, and thins out up to the moon.
                let wide = air.fills(reach) * 1.1;
                let top = moon.y + radius * 1.6;
                air.shape = Vec4::new(wide, wide * 0.80, 0.0, top);
                air.body = MIST_COLOR.extend(THICK * night.mist / wide);
                air.moves = Vec4::new(
                    0.05 * rising.secs,
                    0.03 * tall * rising.secs,
                    0.80 / wide,
                    0.62,
                );
                air.grain.y = 2.2;
                air.grain.z = 0.015;
                air.grain.w = 0.5;
                air.lays.x = 0.55;
                let pale = light.to_linear().to_vec3() * MOON_IN_MIST * night.moon;
                air.lit(0, moon, radius * 2.0, pale * 1.6);
                let glow = linear(look.glow.unwrap_or(GLOW)) * burns;
                air.lit(1, maw(rising), tall * 0.55, glow * 0.10);
                air.shaft = [moon.extend(radius * 1.25), (pale * 1.5).extend(0.0)];
            }),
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
                let since = rising.secs - YOUNG_AT - place.late;
                let young = look.young.as_ref().and_then(|asked| cast.of(asked));
                // It is under the board as its clip begins and as it ends.
                let seen = young.is_some_and(|young| {
                    young.plays(&mut commands, clips.as_deref(), entity, begun, since)
                });
                *at = if seen {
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
                // Behind its shoulders: it is drawn by its edges.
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
            (MOON_SHADER, include_bytes!("mire/moon.wesl").as_slice()),
            (WATER_SHADER, include_bytes!("mire/water.wesl").as_slice()),
            (MOTES_SHADER, include_bytes!("mire/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<MoonMaterial>::default(),
            MaterialPlugin::<WaterMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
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
        assert!(raised.dark == 1.0 && raised.mist == 1.0 && raised.floods == 1.0);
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
        assert_eq!((end.dark, end.moon), (0.0, 0.0));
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
    fn the_moon_hangs_over_the_piece_and_over_all_that_stands_beside_it() {
        for turn in 0..8 {
            let toward = Vec2::from_angle(TAU * turn as f32 / 8.0);
            let (at, radius) = moon(0.05, toward, 0.02, 1.0);
            assert!(at.xz().normalize().dot(toward) < -0.999, "{at}");
            assert!(at.y - radius > 0.05, "over it: {at}");
            // It comes up.
            assert!(moon(0.05, toward, 0.02, 0.0).0.y < at.y);
            // A tall neighbor of a small piece does not reach it.
            let (at, radius) = moon(0.03, toward, 0.09, 1.0);
            assert!(at.y - radius > 0.09, "{at}");
        }
    }

    /// Ground that reaches so far every way from the piece's foot.
    fn round(far: f32) -> Plot {
        let corners = (0..48).map(|i| Vec2::from_angle(TAU * i as f32 / 48.0) * far);
        Plot {
            polygons: vec![corners.collect()],
            ..default()
        }
    }

    #[test]
    fn what_stands_round_the_mire_stands_behind_and_beside_the_piece() {
        let (reach, tall) = (0.03, 0.1);
        let toward = Vec2::new(0.6, 0.8);
        let all = places((reach, tall), toward, &round(0.5), &[]);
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
        // Where another piece stands none does: it is moved round, or left out.
        let others = [all[0].at, all[3].at + Vec2::new(0.004, 0.0), all[4].at];
        let moved = places((reach, tall), toward, &round(0.5), &others);
        assert!(moved.len() >= MOST - 2, "{}", moved.len());
        for place in moved {
            let near = others.iter().map(|p| p.distance(place.at));
            assert!(near.fold(9.0, f32::min) > place.tall * 0.2, "{place:?}");
            assert!(place.at.normalize().dot(toward) < 0.6, "{place:?}");
        }
    }

    #[test]
    fn what_stands_round_the_mire_stands_in_its_area_however_small_that_is() {
        let (reach, tall) = (0.016, 0.055);
        for far in [0.022, 0.03, 0.04, 0.06, 0.1] {
            let plot = round(far);
            let all = places((reach, tall), Vec2::Y, &plot, &[]);
            for place in &all {
                assert!(plot.depth(place.at) > 0.0, "at {far}: {place:?}");
                assert!(place.tall <= tall * 1.35, "{place:?}");
            }
            // The more room the more of them, and the taller.
            assert!(far < 0.035 || all.len() >= 4, "{} at {far}", all.len());
        }
        let highest = |far: f32| {
            let all = places((reach, tall), Vec2::Y, &round(far), &[]);
            all.iter().map(|p| p.tall).fold(0.0, f32::max)
        };
        assert!(highest(0.04) < highest(0.1));
    }

    #[test]
    fn the_water_reaches_from_what_rises_to_the_farthest_corner() {
        let mesh = water(0.12);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no places")
        };
        let far = at.iter().map(|p| Vec3::from_array(*p).length());
        assert!((far.fold(0.0, f32::max) - 0.12).abs() < 1e-5);
        assert_eq!(at[0], [0.0, 0.0, 0.0]);
        let last = mesh.indices().unwrap().iter().max().unwrap();
        assert!(last < at.len());
    }
}
