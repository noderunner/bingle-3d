//! A rite a seat performs over the whole map: the light fails, each position the rite draws on kindles and
//! sends up a stream of light in the seat's paint, a great sign is drawn on the map under where they meet, and
//! the streams feed a black heart that hangs there ([`GROWS`]), a star going round it for each sign the seat
//! earns. Then the heart falls in on itself ([`FALLS`]), comes down as a shaft of light ([`STRIKES`]), and what
//! it was runs out over the map as a wave: the land behind it lies burnt, its cracks alight, for a moment, and
//! is itself again ([`LENGTH`]).
//!
//! A game's view says that its last selection was one, whose, from which positions and for how many signs
//! (`ext.view.rite`, [`Performed`]), and its look that it is shown so, in what light and with what sounds
//! (`[rite]`, format 93). Nothing here names a game. The next move waits for it ([`HOLDS`]), one played
//! meanwhile cuts it short, the map is seen whole while it plays (`map_zoom.rs`), and a player who has turned
//! the pieces' motion off sees none of it. Those who keep the positions raise their hands, if their models can
//! (`rig::CALLS`).
//!
//! Drawn by three shaders of our own, in the map's own metres from the middle of it: what lies on the ground,
//! area by area, each as high as it stands (`rite/ground.wesl`); the heart (`rite/sky.wesl`); and the streams,
//! the stars, the shaft and the embers (`rite/motes.wesl`).
//!
//! **Nothing in it flashes**: the light of the break comes up once and dies down slowly.
//!
//! What is how strong when ([`Hour`]) and the meshes have no systems in them.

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
use serde::Deserialize;

use crate::appearance::{self, Appearances, RiteLook};
use crate::board::{BadgeAt, PieceAt};
use crate::environment::{Chosen, Environments};
use crate::highlight::{Outline, Trace};
use crate::loading::{Rehearsal, Rehearse, Stage};
use crate::map_zoom::Zooms;
use crate::net::api::Position;
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::play::Spot;
use crate::rig;
use crate::sea::{CUT, Shared, Swell, about_its_foot, chance, linear, smooth};
use crate::sounds::{Hush, Own};
use crate::umbra::scene_material;

const GROUND_SHADER: &str = "shaders/rite_ground.wesl";
const SKY_SHADER: &str = "shaders/rite_sky.wesl";
const MOTES_SHADER: &str = "shaders/rite_motes.wesl";

/// The most positions streams are drawn from, and stars round the heart.
pub const MOST: usize = 24;
pub const MOST_SIGNS: u32 = 12;

// --- When ------------------------------------------------------------------------------------

/// When the first and the last of the positions kindle, and how long a stream takes to the heart.
const KINDLES: (f32, f32) = (0.25, 1.05);
const STREAMS: f32 = 1.25;
/// From when until when the sign on the ground is drawn, and the heart grows.
const DRAWN: (f32, f32) = (0.3, 2.5);
const GROWS: (f32, f32) = (1.4, 3.5);
/// When the heart falls in on itself, and when it has, and comes down.
pub const FALLS: f32 = 3.7;
pub const STRIKES: f32 = 4.25;
/// How long the wave takes to the farthest corner of the map.
const WAVE: f32 = 1.2;
/// How long the next move waits, and how long the whole lasts.
pub const HOLDS: f32 = 5.8;
pub const LENGTH: f32 = 7.2;

const DARK: Swell = Swell(0.0, 1.0, STRIKES + 0.7, LENGTH - 0.3);
const SIGN: Swell = Swell(DRAWN.0, DRAWN.0 + 0.5, STRIKES + 0.2, STRIKES + 1.0);
const BREAK: Swell = Swell(
    STRIKES - 0.12,
    STRIKES + 0.18,
    STRIKES + 0.25,
    STRIKES + 1.9,
);
const STARS: Swell = Swell(GROWS.0 + 0.4, GROWS.0 + 1.2, STRIKES + 1.3, LENGTH - 0.3);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hour {
    /// How far the room's lights are down.
    pub dark: f32,
    /// How much of the sign on the ground is drawn, and how bright it is.
    pub drawn: f32,
    pub sign: f32,
    /// How large the heart is, and how far it has fallen in on itself.
    pub heart: f32,
    pub falls: f32,
    /// The light as it breaks.
    pub breaks: f32,
    /// How far the wave has run, as a share of the way to the farthest corner: past it, more than 1.
    pub wave: f32,
    /// How bright the stars are.
    pub stars: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Hour {
    /// `secs` after it began, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Hour {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        Hour {
            dark: DARK.at(then) * left,
            drawn: ((then - DRAWN.0) / (DRAWN.1 - DRAWN.0)).clamp(0.0, 1.0),
            sign: SIGN.at(then) * left,
            heart: smooth(GROWS.0, GROWS.1, then),
            falls: smooth(FALLS, STRIKES, then),
            breaks: BREAK.at(then) * left,
            wave: ((then - STRIKES) / WAVE).max(0.0),
            stars: STARS.at(then) * left,
            left,
        }
    }
}

/// When each of so many positions kindles: one after another.
fn kindles(nth: usize, of: usize) -> f32 {
    let (first, last) = KINDLES;
    first + (last - first) * nth as f32 / of.max(2).saturating_sub(1) as f32
}

// --- What was performed ------------------------------------------------------------------------

/// A rite, as the view tells of it: the color of who performed it, the positions it draws on and how many
/// signs it earned.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Performed {
    pub color: String,
    pub at: Vec<String>,
    pub signs: u32,
}

/// The one a position says its last selection was, if it was one.
pub fn performed(position: &Position) -> Option<Performed> {
    let rite = &position.ext["view"]["rite"];
    rite.is_object()
        .then(|| serde_json::from_value(rite.clone()).ok())
        .flatten()
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it). Lengths are the map's own metres,
/// from its middle.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Rites {
    /// The clock in seconds, what is left of all of it, how many positions it draws on, and how long a
    /// stream takes to the heart.
    pub now: Vec4,
    /// How much of the sign is drawn, how bright it is, how bright the stars are, and how many.
    pub sign: Vec4,
    /// Where the heart hangs, and how far from its middle it reaches now.
    pub heart: Vec4,
    /// How far it has fallen in on itself, the light as it breaks, how far out the wave is and how far the
    /// farthest corner of the map.
    pub goes: Vec4,
    /// Half the map (x, z), how far out the sign reaches, and when the heart comes down.
    pub map: Vec4,
    /// The seat's paint and the light of the heart, linear, as bright as any color is; and in the first's
    /// last how long the wave takes to that corner.
    pub paint: Vec4,
    pub pale: Vec4,
    /// Where each position it draws on is, and when it kindles.
    pub begins: [Vec4; MOST],
}

scene_material!(
    /// What lies on the ground.
    GroundMaterial,
    rite: Rites,
    false,
    GROUND_SHADER,
    3.0,
    None,
    false
);
scene_material!(
    /// The heart's.
    SkyMaterial,
    rite: Rites,
    true,
    SKY_SHADER,
    6.0,
    None,
    false
);
scene_material!(
    /// The streams', the stars', the shaft's and the embers'.
    MotesMaterial,
    rite: Rites,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false
);

// --- Shapes ----------------------------------------------------------------------------------

/// What there is of each kind in the air, in the order the shader has them: the pieces of each stream's
/// strands, the motes in each stream, the embers, the stars and the shaft.
const STRANDS: u32 = 2;
const PIECES: u32 = 28;
const MOTES: u32 = 26;
const EMBERS: u32 = 620;

/// The mesh of what is in the air: quads, each placed by the shader. A quad's first texture coordinates say
/// which corner this is (0 or 1 each way) and its second what kind it is of and a number of its own; its
/// position is, for a piece of a strand, how far along it this corner is, which strand and which position's;
/// for a mote two more numbers and which position's; for an ember where on the map it starts (-1 to 1 each
/// way) and a number; and for a star which it is.
fn air() -> Mesh {
    let (mut own, mut corners, mut kinds, mut indices) = (vec![], vec![], vec![], vec![]);
    let mut quad = |at: [[f32; 3]; 2], kind: f32, who: f32| {
        let first = own.len() as u32;
        for [x, y] in [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            own.push(at[x as usize]);
            corners.push([x, y]);
            kinds.push([kind, who]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    };
    for from in 0..MOST as u32 {
        for strand in 0..STRANDS {
            for piece in 0..PIECES {
                let along = [piece, piece + 1].map(|p| p as f32 / PIECES as f32);
                let at = along.map(|u| [u, strand as f32, from as f32]);
                quad(at, 0.0, chance(7 * from + strand));
            }
        }
        for mote in 0..MOTES {
            let n = 40_000 + 4 * (from * MOTES + mote);
            quad(
                [[chance(n), chance(n + 1), from as f32]; 2],
                1.0,
                chance(n + 2),
            );
        }
    }
    for ember in 0..EMBERS {
        let n = 90_000 + 4 * ember;
        let at = [
            chance(n) * 2.0 - 1.0,
            chance(n + 1) * 2.0 - 1.0,
            chance(n + 2),
        ];
        quad([at; 2], 2.0, chance(n + 3));
    }
    for star in 0..MOST_SIGNS {
        quad([[star as f32, 0.0, 0.0]; 2], 3.0, chance(200 + star));
    }
    quad([[0.0; 3]; 2], 4.0, 0.0);
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, own)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, kinds)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

/// The ground it lies on: the outline of each area (x, z from the middle of the map) and how high that
/// stands over the map, as one mesh whose texture coordinates are where on the map a place is.
fn ground(areas: &[(Vec<Vec2>, f32)]) -> Mesh {
    let (mut at, mut uvs, mut indices): (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) =
        (vec![], vec![], vec![]);
    for (polygon, high) in areas {
        let polygon = crate::relief::crown(polygon, *high);
        let first = at.len() as u32;
        at.extend(polygon.iter().map(|p| [p.x, high + OVER, p.y]));
        uvs.extend(polygon.iter().map(|p| p.to_array()));
        for corners in crate::areas::triangles(&polygon) {
            indices.extend(corners.map(|i| first + i as u32));
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; at.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

// --- The scene -------------------------------------------------------------------------------

/// How far over the ground what lies on it is drawn, in metres.
const OVER: f32 = 0.0011;
/// How high the heart hangs over the map, how large it grows, and how far out the sign reaches, as a share of
/// half the map's shorter side.
const HIGH: f32 = 0.105;
const LARGE: f32 = 0.021;
const REACH: f32 = 0.70;
/// The heart's light, where a look gives none.
const PALE: [f32; 3] = [0.80, 0.94, 1.0];
/// How bright the heart and the break are on the map, against the environment's own light there.
const LIT: f32 = 0.30;
const BREAKS: f32 = 1.1;

/// A rite being shown, a child of the board's root at the middle of its map.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Rite {
    /// The selection it is of (its event's `seq`).
    pub seq: u64,
    pub secs: f32,
    pub cut: Option<f32>,
    /// The seat's paint, linear.
    pub paint: Vec3,
    told: usize,
    sounds: [Option<String>; 2],
    /// What the shaders are told that stays as it is.
    rite: Rites,
}

impl Rite {
    /// How far the room's lights are down for it, and the paint they take.
    pub fn light(&self) -> (f32, Vec3) {
        (0.92 * Hour::at(self.secs, self.cut).dark, self.paint)
    }

    /// Whether what comes next waits for it still, and the map is seen whole for it.
    pub fn plays(&self) -> bool {
        self.cut.is_none() && self.secs < HOLDS
    }

    /// What its shaders are told now.
    fn now(&self) -> Rites {
        let hour = Hour::at(self.secs, self.cut);
        let clock = self.cut.unwrap_or(self.secs);
        let mut rite = self.rite;
        rite.now.x = clock;
        rite.now.y = hour.left;
        rite.sign = Vec4::new(hour.drawn, hour.sign, hour.stars, rite.sign.w);
        // A little larger and smaller as it feeds, until it falls in.
        let beats = 1.0 + 0.05 * (clock * 5.2).sin();
        rite.heart.w = LARGE * hour.heart * beats * (1.0 - hour.falls);
        rite.goes.x = hour.falls;
        rite.goes.y = hour.breaks;
        rite.goes.z = hour.wave * rite.goes.w;
        rite
    }
}

#[derive(Component, Debug, Clone)]
enum Part {
    Ground(Handle<GroundMaterial>),
    Sky(Handle<SkyMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The heart's light, with its intensity at its brightest, and the break's.
    Lamp(f32),
    Burst(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    grounds: ResMut<'w, Assets<GroundMaterial>>,
    skies: ResMut<'w, Assets<SkyMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
    shared: Res<'w, Shared>,
}

/// What of the board a rite is laid out by: its root, its areas, and what stands on the positions.
#[derive(bevy::ecs::system::SystemParam)]
struct Boards<'w, 's> {
    roots: Query<'w, 's, (Entity, &'static Zooms)>,
    areas: Query<
        'w,
        's,
        (
            &'static Spot,
            &'static Outline,
            &'static Transform,
            &'static ChildOf,
        ),
    >,
    pieces: Query<
        'w,
        's,
        (
            Entity,
            &'static PieceAt,
            &'static Transform,
            &'static Mesh3d,
        ),
    >,
    badges: Query<'w, 's, (&'static BadgeAt, &'static Transform)>,
}

impl Boards<'_, '_> {
    /// Where a position of the board is that a stream rises from: at the foot of who of this color keeps what
    /// is built there, or of what is, or else the middle of its area.
    fn place(&self, cell: &str, color: &str) -> Option<Vec3> {
        let keeper = self
            .pieces
            .iter()
            .find(|(_, at, ..)| at.cell == cell && at.piece.color == color && at.is_on_badge());
        let built = || self.badges.iter().find(|(at, _)| at.cell == cell);
        let area = || {
            let (_, outline, at, _) = self.areas.iter().find(|(spot, ..)| spot.0 == cell)?;
            let sum: Vec2 = outline.corners.iter().sum();
            let middle = sum / outline.corners.len().max(1) as f32;
            Some(at.translation + Vec3::new(middle.x, outline.top, middle.y))
        };
        keeper
            .map(|(_, _, at, _)| at.translation)
            .or_else(|| built().map(|(_, at)| at.translation))
            .or_else(area)
    }
}

/// Begins the rite the selection shown is, if it is one.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn begin(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    boards: Boards,
    rigs: Option<Res<rig::Rigs>>,
    makers: Option<Makers>,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
    mut seen: Local<Option<(String, Option<u64>)>>,
) {
    let Some(table) = watch.table.as_ref() else {
        *seen = None;
        return;
    };
    let of = (table.room_code.clone(), table.tick().map(|t| t.seq));
    if seen.as_ref() == Some(&of) {
        return;
    }
    let Ok((root, map)) = boards.roots.single() else {
        return; // not laid yet
    };
    // Not of a move made before the game was opened, nor of an earlier position looked at.
    let opened = seen.as_ref().is_none_or(|(room, _)| *room != of.0);
    let seq = of.1;
    *seen = Some(of);
    if opened || table.again.is_some() || graphics.is_some_and(|g| g.still_pieces) {
        return;
    }
    let all = appearances
        .as_ref()
        .and_then(|a| a.for_game(&table.info.id));
    let (Some(seq), Some(look), Some(performed)) = (
        seq,
        all.and_then(|l| l.rite.as_ref()),
        performed(&table.state.state),
    ) else {
        return;
    };
    let seat = (table.info.seats.iter()).find(|s| s.color == performed.color);
    let paint = appearance::seat_paint(all, &performed.color, seat.map_or(1, |s| s.seat));
    let paint = paint.to_linear().to_vec3();
    // As bright as any, however dark the seat's paint is.
    let light = paint / paint.max_element().max(1e-3);
    let (half, middle) = (map.map.half_size(), map.map.center());
    let foot = Vec3::new(middle.x, map.ground, middle.y);
    let mut begins = [Vec4::ZERO; MOST];
    let places: Vec<Vec3> = (performed.at.iter())
        .filter_map(|cell| boards.place(cell, &performed.color))
        .take(MOST)
        .collect();
    for (nth, at) in places.iter().enumerate() {
        begins[nth] = (*at - foot).extend(kindles(nth, places.len()));
    }
    // Who keeps those positions raises a hand.
    for (entity, at, _, mesh) in &boards.pieces {
        let keeps = at.is_on_badge() && at.piece.color == performed.color;
        let can = (rigs.as_ref()).is_some_and(|r| r.has_moment(mesh.id(), rig::CALLS));
        if keeps && can && performed.at.contains(&at.cell) {
            commands.entity(entity).insert(rig::Play(rig::CALLS.into()));
        }
    }
    let rite = Rites {
        now: Vec4::new(0.0, 1.0, places.len() as f32, STREAMS),
        sign: Vec4::new(0.0, 0.0, 0.0, performed.signs.min(MOST_SIGNS) as f32),
        heart: Vec4::new(0.0, HIGH, 0.0, 0.0),
        goes: Vec4::new(0.0, 0.0, 0.0, half.length()),
        map: Vec4::new(half.x, half.y, half.min_element() * REACH, STRIKES),
        paint: light.extend(WAVE),
        pale: linear(look.light.unwrap_or(PALE)).extend(0.0),
        begins,
    };
    let entity = commands
        .spawn((
            Name::new("A rite"),
            Rite {
                seq,
                secs: 0.0,
                cut: None,
                paint,
                told: 0,
                sounds: [look.sounds.gathers.clone(), look.sounds.breaks.clone()],
                rite,
            },
            Transform::from_translation(foot),
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    let Some(mut makers) = makers else { return };
    let areas: Vec<(Vec<Vec2>, f32)> = (boards.areas.iter())
        .filter(|(_, outline, _, on)| outline.trace == Trace::Area && on.0 == root)
        .map(|(_, outline, at, _)| {
            let by = at.translation - foot;
            let corners = outline.corners.iter().map(|p| *p + by.xz());
            (corners.collect(), by.y.max(0.0))
        })
        .collect();
    let lux = rooms
        .as_ref()
        .zip(room.as_ref())
        .and_then(|(all, one)| all.chosen(one))
        .map_or(0.0, |room| room.key_light().illuminance);
    lay_out(&mut commands, &mut makers, entity, rite, look, &areas, lux);
}

/// Puts what a rite is drawn with under it: what lies on these areas, the heart, the streams, and its lights,
/// in a room so bright.
fn lay_out(
    commands: &mut Commands,
    makers: &mut Makers,
    entity: Entity,
    rite: Rites,
    look: &RiteLook,
    areas: &[(Vec<Vec2>, f32)],
    lux: f32,
) {
    let (light, half) = (rite.paint.truncate(), rite.map.xy());
    let noise = makers.shared.noise.clone();
    let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
    let on_ground = makers.grounds.add(GroundMaterial {
        rite,
        noise: noise.clone(),
    });
    commands.spawn((
        Name::new("The sign and the wave"),
        Part::Ground(on_ground.clone()),
        Mesh3d(makers.meshes.add(ground(areas))),
        MeshMaterial3d(on_ground),
        Transform::default(),
        unseen.clone(),
        ChildOf(entity),
    ));
    let sky = makers.skies.add(SkyMaterial {
        rite,
        noise: noise.clone(),
    });
    commands.spawn((
        Name::new("The heart"),
        Part::Sky(sky.clone()),
        Mesh3d(makers.meshes.add(crate::sea::quads(&[1]))),
        MeshMaterial3d(sky),
        Transform::default(),
        unseen.clone(),
        ChildOf(entity),
    ));
    let motes = makers.motes.add(MotesMaterial { rite, noise });
    commands.spawn((
        Name::new("Streams, stars and embers"),
        Part::Motes(motes.clone()),
        Mesh3d(makers.meshes.add(air())),
        MeshMaterial3d(motes),
        Transform::default(),
        unseen,
        ChildOf(entity),
    ));
    // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
    let lumens = lux * 2.0 * std::f32::consts::TAU * HIGH * HIGH;
    let pale = look.light.unwrap_or(PALE);
    for (name, part, color) in [
        (
            "The heart's light",
            Part::Lamp(lumens * LIT),
            Color::linear_rgb(light.x, light.y, light.z),
        ),
        (
            "The break's light",
            Part::Burst(lumens * BREAKS),
            Color::srgb(pale[0], pale[1], pale[2]),
        ),
    ] {
        commands.spawn((
            Name::new(name),
            part,
            PointLight {
                color,
                intensity: 0.0,
                range: half.length() * 1.6,
                ..default()
            },
            Transform::from_xyz(0.0, HIGH, 0.0),
            ChildOf(entity),
        ));
    }
}

/// Lays one out behind the loading screen, for its shaders (`loading.rs`): nothing goes on with it.
fn rehearse(mut commands: Commands, stage: Stage, makers: Option<Makers>) {
    let (Some(look), Some((root, middle)), Some(mut makers)) = (
        stage.look().and_then(|l| l.rite.as_ref()),
        stage.board(),
        makers,
    ) else {
        return;
    };
    let entity = commands
        .spawn((
            Name::new("A rite rehearsed"),
            Rehearsal,
            Transform::from_translation(middle),
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    let rite = Rites {
        now: Vec4::new(0.0, 1.0, 0.0, STREAMS),
        map: Vec4::new(0.1, 0.1, 0.1, STRIKES),
        paint: Vec4::ONE,
        ..default()
    };
    let area = vec![(crate::portal::round(0.05), 0.0)];
    lay_out(&mut commands, &mut makers, entity, rite, look, &area, 0.0);
}

/// Goes on with it: its sounds as they fall due, the next move held back, what its shaders are told; cuts it
/// short once the table has gone on; and takes it away once it is over.
fn pass(
    mut commands: Commands,
    (time, watch): (Res<Time>, Res<WatchStatus>),
    (pace, paced): (Option<Res<MovePace>>, Option<ResMut<Paced>>),
    mut rites: Query<(Entity, &mut Rite)>,
    mut parts: Query<(&Part, &ChildOf, Option<&mut PointLight>)>,
    makers: Option<Makers>,
    (mut sounds, mut hushed): (MessageWriter<Own>, MessageWriter<Hush>),
) {
    let shown = watch.table.as_ref().filter(|t| t.again.is_none());
    let seq = shown.and_then(|t| t.tick()).map(|t| t.seq);
    let mut left: f32 = 0.0;
    for (entity, mut rite) in &mut rites {
        rite.secs += time.delta_secs();
        if rite.plays() && seq != Some(rite.seq) {
            rite.cut = Some(rite.secs);
            for file in rite.sounds.iter().flatten() {
                hushed.write(Hush(file.clone()));
            }
        }
        if rite.secs >= LENGTH || rite.cut.is_some_and(|cut| rite.secs - cut >= CUT) {
            commands.entity(entity).despawn();
            continue;
        }
        while rite.cut.is_none()
            && let Some(at) = SOUNDS.get(rite.told)
            && *at <= rite.secs
        {
            if let Some(file) = rite.sounds[rite.told].clone() {
                sounds.write(Own(file));
            }
            rite.told += 1;
        }
        if rite.plays() {
            left = left.max(HOLDS - rite.secs);
        }
    }
    // Moves shown at once wait for nothing.
    if left > 0.0
        && pace.map_or(Pace::Normal, |p| p.0) != Pace::Off
        && let Some(mut paced) = paced
    {
        paced.hold(left);
    }
    let Some(mut makers) = makers else { return };
    for (part, of, lamp) in &mut parts {
        let Ok((_, rite)) = rites.get(of.0) else {
            continue;
        };
        let hour = Hour::at(rite.secs, rite.cut);
        let bright = match part {
            Part::Ground(h) => {
                if let Some(mut m) = makers.grounds.get_mut(h) {
                    m.rite = rite.now();
                }
                continue;
            }
            Part::Sky(h) => {
                if let Some(mut m) = makers.skies.get_mut(h) {
                    m.rite = rite.now();
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(h) {
                    m.rite = rite.now();
                }
                continue;
            }
            Part::Lamp(lumens) => lumens * hour.heart * (1.0 - hour.falls) * hour.left,
            Part::Burst(lumens) => lumens * hour.breaks,
        };
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

/// When its two sounds begin: as it gathers, and as the heart falls in.
const SOUNDS: [f32; 2] = [0.0, FALLS];

pub struct RitePlugin;

impl Plugin for RitePlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (GROUND_SHADER, include_bytes!("rite/ground.wesl").as_slice()),
            (SKY_SHADER, include_bytes!("rite/sky.wesl").as_slice()),
            (MOTES_SHADER, include_bytes!("rite/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<GroundMaterial>::default(),
            MaterialPlugin::<SkyMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
            RiteSystems,
        ));
    }
}

/// Its coming and going, without its light: what a test with no window adds.
pub struct RiteSystems;

impl Plugin for RiteSystems {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (begin, pass).chain())
            .add_systems(Rehearse, rehearse);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn a_position_says_who_performed_a_rite_and_from_where() {
        let of = |view: serde_json::Value| {
            performed(&Position {
                ext: json!({ "view": view }),
                ..default()
            })
        };
        let told = json!({"rite": {"seat": 2, "color": "red", "at": ["mill", "ford"], "signs": 1}});
        let rite = Performed {
            color: "red".into(),
            at: vec!["mill".into(), "ford".into()],
            signs: 1,
        };
        assert_eq!(of(told), Some(rite));
        assert_eq!(of(json!({})), None);
        assert_eq!(of(json!({"rite": null})), None);
        assert_eq!(of(json!({"rite": "none"})), None);
    }

    #[test]
    fn the_heart_is_fed_before_it_falls_and_nothing_of_it_is_left() {
        // The last stream is there before the heart is whole, and that before it falls.
        const { assert!(KINDLES.1 + STREAMS < GROWS.1 && GROWS.1 < FALLS && FALLS < STRIKES) };
        // The wave has run out over the whole map before the next move is shown.
        const { assert!(STRIKES + WAVE < HOLDS && HOLDS < LENGTH) };
        let start = Hour::at(0.0, None);
        assert_eq!(
            start,
            Hour {
                left: 1.0,
                ..default()
            }
        );
        let whole = Hour::at(FALLS, None);
        assert_eq!((whole.dark, whole.heart, whole.drawn), (1.0, 1.0, 1.0));
        assert_eq!((whole.falls, whole.breaks, whole.wave), (0.0, 0.0, 0.0));
        let end = Hour::at(LENGTH, None);
        assert_eq!((end.dark, end.sign, end.stars), (0.0, 0.0, 0.0));
        assert_eq!((end.breaks, end.falls), (0.0, 1.0));
    }

    #[test]
    fn nothing_in_it_flashes() {
        // The light of the break comes up once, and dies down slower than it came.
        let light: Vec<f32> = moments().map(|t| Hour::at(t, None).breaks).collect();
        let turns = light
            .windows(3)
            .filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0)
            .count();
        assert!(turns <= 1, "{turns}");
        assert!(light.windows(2).all(|w| w[0] - w[1] < 0.02));
    }

    #[test]
    fn cut_short_it_fades_from_where_it_was() {
        let mut last = Hour::at(4.4, Some(4.4));
        assert_eq!(last, Hour::at(4.4, None));
        for i in 1..=20 {
            let now = Hour::at(4.4 + CUT * i as f32 / 20.0, Some(4.4));
            assert!(now.dark <= last.dark && now.left <= last.left && now.breaks <= last.breaks);
            assert_eq!((now.heart, now.wave), (last.heart, last.wave));
            last = now;
        }
        assert_eq!((last.dark, last.left, last.breaks), (0.0, 0.0, 0.0));
    }

    #[test]
    fn its_positions_kindle_one_after_another() {
        assert_eq!(kindles(0, 1), KINDLES.0);
        assert_eq!((kindles(0, 4), kindles(3, 4)), KINDLES);
        assert!((1..4).all(|i| kindles(i, 4) > kindles(i - 1, 4)));
    }

    #[test]
    fn it_lies_on_each_area_as_high_as_that_stands() {
        let square = |at: Vec2| {
            [(0.0, 0.0), (0.0, 0.1), (0.1, 0.1), (0.1, 0.0)]
                .map(|(x, y)| at + Vec2::new(x, y))
                .to_vec()
        };
        let mesh = ground(&[(square(Vec2::ZERO), 0.0), (square(Vec2::X * 0.1), 0.01)]);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        let high = |over: f32| {
            at.iter()
                .filter(|p| (p[1] - over - OVER).abs() < 1e-6)
                .count()
        };
        assert_eq!(high(0.0), 4);
        assert!(high(0.01) >= 4 && high(0.0) + high(0.01) == at.len());
        assert!(mesh.indices().unwrap().len() >= 12);
    }

    #[test]
    fn there_is_a_star_for_each_sign_and_a_stream_for_each_position() {
        let mesh = air();
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO, "where it stands");
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(kinds)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("no kinds");
        };
        let many = |kind: f32| kinds.iter().filter(|k| k[0] == kind).count() as u32 / 4;
        let most = MOST as u32;
        assert_eq!(many(0.0), most * STRANDS * PIECES);
        assert_eq!((many(1.0), many(2.0)), (most * MOTES, EMBERS));
        assert_eq!((many(3.0), many(4.0)), (MOST_SIGNS, 1));
    }
}
