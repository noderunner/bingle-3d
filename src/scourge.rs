//! An area that a seat scourges: the air over it cracks and is torn open, a small way, on somewhere else; what
//! burns there gathers in the tear, and comes down through it as a beam ([`STRIKES`]), which is drawn over the
//! ground from its edge in to its middle, along a coil ([`path`]). Behind it the ground is molten, and a moment
//! after it has gone by bursts into flame ([`ERUPTS`]), until all of the area is burnt black. Then the beam is cut
//! off ([`SEVERS`]), a wave of light runs out from where it ended, behind which the ground is itself again and
//! clean, and the tear shuts.
//!
//! A game's view says that its last selection was one, whose, where and how hard (`ext.view.scourge`, [`Cast`]), and
//! its look that it is shown so, in what light and with what sounds (`[scourge]`, format 103). Nothing here names a
//! game. It is told, waited for and looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element` this
//! is), though no piece comes of it, and a stage is set for it as for one (`awakening.rs`): a move played meanwhile
//! cuts it short, and a player who has turned the pieces' motion off sees none of it. **What stands in the area stays
//! there**, and trembles as the beam goes by ([`shiver`]). Whom it takes, the game says after it; where it says so
//! at once, by a stage before the position it led to (`stages.rs`), they are gone as the light breaks up ([`TAKES`]).
//!
//! **What lies on the board keeps to the area** (`plot.rs`), and what is in the air goes past it only where that
//! is clear. Drawn by three shaders of our own: the ground (`scourge/ground.wesl`), the tear (`scourge/tear.wesl`)
//! and all that is in the air, the beam too (`scourge/motes.wesl`). The smoke that its light falls in is `air.rs`'s.
//!
//! **Nothing in it flashes**: each light comes up once, in no less than a fifth of a second, and dies down slowly.
//!
//! What is how strong when ([`Now`]) and where the beam goes ([`path`], [`lands`]) have no systems in them.

use std::f32::consts::TAU;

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
use serde::Deserialize;

use crate::air::{AirMaterial, Airs};
use crate::appearance::{self, Appearances};
use crate::areas;
use crate::awakening::Director;
use crate::board::PieceAt;
use crate::breach::Shaken;
use crate::cast::Looker;
use crate::clearing;
use crate::environment::{Chosen, Environments};
use crate::graphics::HeadsetRun;
use crate::hand::Rest;
use crate::highlight::{Outline, Trace};
use crate::map_zoom::Zooms;
use crate::masque::counted;
use crate::net::WatchStatus;
use crate::net::api::Position;
use crate::play::Spot;
use crate::plot::{Plot, Plots};
use crate::sea::{CUT, Element, Rising, Shared, Swell, chance, linear, quads, smooth};
use crate::table::Tick;
use crate::umbra::scene_material;

const GROUND_SHADER: &str = "shaders/scourge_ground.wesl";
const TEAR_SHADER: &str = "shaders/scourge_tear.wesl";
const MOTES_SHADER: &str = "shaders/scourge_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the first crack is seen, when the tear begins to be ripped open, and when it is.
const CRACKS: f32 = 0.10;
const RIPS: (f32, f32) = (0.50, 1.10);
/// The same, as when it starts and how long it takes.
pub const OPENS: (f32, f32) = (RIPS.0, RIPS.1 - RIPS.0);
/// When the beam comes down, how long it is drawn over the ground, and when it is cut off.
pub const STRIKES: f32 = 1.75;
const SWEEP: f32 = 2.15;
pub const SEVERS: f32 = STRIKES + SWEEP + 0.30;
/// When whoever it kills outright is gone: in the light it breaks up in.
pub const TAKES: f32 = SEVERS + 0.12;
/// How long after the beam has gone by the ground bursts into flame.
const ERUPTS: f32 = 0.34;
/// How long the wave takes to the farthest corner of the area, and the tear to shut.
const PURGES: f32 = 0.85;
const SHUTS: f32 = 0.55;
/// How long it is to be looked at, how long the next move waits for it, and how long the whole lasts.
pub const PLAYS: f32 = SEVERS + 1.05;
pub const HOLDS: f32 = PLAYS;
pub const LENGTH: f32 = SEVERS + 2.4;

const DARK: Swell = Swell(0.0, 0.9, SEVERS + 0.3, SEVERS + 1.6);
/// What burns in the tear, as it gathers.
const HEART: Swell = Swell(RIPS.0 + 0.25, STRIKES - 0.05, SEVERS, SEVERS + 0.35);
const BEAM: Swell = Swell(STRIKES, STRIKES + 0.24, SEVERS, SEVERS + 0.26);
/// It pours at its last, where it ends.
const POURS: Swell = Swell(STRIKES + SWEEP - 0.20, SEVERS - 0.02, SEVERS, SEVERS + 0.30);
const WAVE: Swell = Swell(
    SEVERS - 0.06,
    SEVERS + 0.18,
    SEVERS + 0.25,
    SEVERS + PURGES + 0.35,
);
const SMOKE: Swell = Swell(STRIKES + 0.1, STRIKES + 1.5, SEVERS + 0.2, LENGTH - 0.4);

/// How strong each part of it is at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Now {
    /// How far the room's light is let down (0 to 1).
    pub dark: f32,
    /// How far the air has cracked round the tear (0 to 1), and how far that is open: 1, and a little more as the
    /// beam bursts out of it.
    pub cracked: f32,
    pub opens: f32,
    /// How bright what burns in it is, the beam, and what more of that there is at its last (0 to 1).
    pub heart: f32,
    pub beam: f32,
    pub pours: f32,
    /// How far down the beam has come (0 to 1).
    pub falls: f32,
    /// How bright the wave is, and how far out as a share of the way to the farthest corner: past it, more than 1.
    pub wave: f32,
    pub front: f32,
    pub smoke: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Now {
    /// `secs` after it began, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Now {
        let (then, left) = then(secs, cut);
        let shut = smooth(SEVERS + 0.10, SEVERS + SHUTS, then);
        // A hair at first, then ripped; it narrows as what is behind it gathers, and is burst open by the beam.
        let hair = 0.10 * smooth(CRACKS, RIPS.0, then);
        let ripped = 0.90 * smooth(RIPS.0, RIPS.1, then).powf(0.8);
        let drawn = -0.30 * Swell(RIPS.1, STRIKES - 0.12, STRIKES, STRIKES + 0.16).at(then);
        let burst = 0.22 * BEAM.at(then) + 0.16 * POURS.at(then);
        Now {
            dark: DARK.at(then) * left,
            cracked: smooth(CRACKS, RIPS.1 + 0.25, then) * (1.0 - shut),
            opens: (hair + ripped + drawn + burst) * (1.0 - shut),
            heart: HEART.at(then) * left,
            beam: BEAM.at(then) * left,
            pours: POURS.at(then) * left,
            falls: smooth(STRIKES - 0.02, STRIKES + 0.12, then),
            wave: WAVE.at(then) * left,
            front: ((then - SEVERS) / PURGES).max(0.0),
            smoke: SMOKE.at(then) * left,
            left,
        }
    }
}

/// The clock of what moves, which stops where it is cut short, and what is left of all of it.
fn then(secs: f32, cut: Option<f32>) -> (f32, f32) {
    match cut {
        Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
        None => (secs, 1.0),
    }
}

// --- What was cast ----------------------------------------------------------------------------

/// One, as the view tells of it: the color of who did it, the area, and the dice they threw for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Cast {
    pub color: String,
    pub at: String,
    pub dice: u32,
}

/// The one a position says its last selection was, if it was one.
pub fn cast(position: &Position) -> Option<Cast> {
    let told = &position.ext["view"]["scourge"];
    told.is_object()
        .then(|| serde_json::from_value(told.clone()).ok())
        .flatten()
}

/// What of it the scene is told: the seat's paint, linear, and how hard it is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wrath {
    pub paint: Vec3,
    pub might: f32,
}

/// How hard one of so many dice is: how thick the beam is, against one of a few.
fn might(dice: u32) -> f32 {
    0.80 + 0.55 * (1.0 - (-(dice.max(1) as f32 - 1.0) / 5.0).exp())
}

// --- Where -----------------------------------------------------------------------------------

/// How many places of the beam's way the shaders are told.
pub const STEPS: usize = 32;
/// How far round it goes as it comes in to the middle, and how far out it starts, as a share of the way there is.
const TURNS: f32 = 1.35;
const OUT: f32 = 0.80;

/// The way the beam goes over the ground: from near the outline, far off to the left of whoever looks from
/// `toward`, before them and round, in to the foot; as fast everywhere, but for its start. Each place (x, z from
/// the foot) with when the beam is there.
pub fn path(plot: &Plot, toward: Vec2) -> [Vec4; STEPS] {
    const WAYS: usize = 72;
    const FINE: usize = 360;
    // How far the area goes each way, evened out: a bay in its outline is gone round, not into.
    let ends: Vec<f32> = (0..WAYS)
        .map(|i| plot.ends(Vec2::from_angle(TAU * i as f32 / WAYS as f32)))
        .collect();
    let near = |i: i32, by: i32| (-by..=by).map(move |k| (i + k).rem_euclid(WAYS as i32) as usize);
    let least: Vec<f32> = (0..WAYS as i32)
        .map(|i| near(i, 3).map(|k| ends[k]).fold(f32::MAX, f32::min))
        .collect();
    let even: Vec<f32> = (0..WAYS as i32)
        .map(|i| near(i, 3).map(|k| least[k]).sum::<f32>() / 7.0)
        .collect();
    let reaches = |a: f32| {
        let at = (a / TAU).rem_euclid(1.0) * WAYS as f32;
        let (i, f) = (at as usize % WAYS, at.fract());
        even[i] + (even[(i + 1) % WAYS] - even[i]) * f
    };
    let starts = toward.to_angle() + 2.3;
    let fine: Vec<Vec2> = (0..=FINE)
        .map(|i| {
            let s = i as f32 / FINE as f32;
            let a = starts - TURNS * TAU * s;
            Vec2::from_angle(a) * reaches(a) * OUT * (1.0 - s).powf(0.8)
        })
        .collect();
    let mut gone = vec![0.0f32];
    for pair in fine.windows(2) {
        gone.push(gone[gone.len() - 1] + pair[0].distance(pair[1]));
    }
    let whole = gone[FINE].max(1e-6);
    std::array::from_fn(|i| {
        let k = i as f32 / (STEPS - 1) as f32;
        // It lingers where it lands.
        let far = whole * (0.55 * k + 0.45 * k * k * (3.0 - 2.0 * k));
        let after = gone.partition_point(|g| *g < far).clamp(1, FINE);
        let (from, to) = (gone[after - 1], gone[after]);
        let share = ((far - from) / (to - from).max(1e-9)).clamp(0.0, 1.0);
        let at = fine[after - 1].lerp(fine[after], share);
        Vec4::new(at.x, at.y, STRIKES + 0.08 + SWEEP * k, 0.0)
    })
}

/// Where on it the beam meets the ground at a moment.
pub fn lands(path: &[Vec4; STEPS], at: f32) -> Vec2 {
    let (first, last) = (path[0], path[STEPS - 1]);
    if at <= first.z {
        return first.xy();
    }
    path.windows(2)
        .find(|pair| at < pair[1].z)
        .map_or(last.xy(), |pair| {
            let share = (at - pair[0].z) / (pair[1].z - pair[0].z).max(1e-6);
            pair[0].xy().lerp(pair[1].xy(), share)
        })
}

/// How the scene lies over its area.
#[derive(Component, Debug, Clone)]
struct Lay {
    path: [Vec4; STEPS],
    /// Where the tear is from the foot, and half how tall it is.
    tear: Vec3,
    large: f32,
    /// How thick the beam is at the ground, half across.
    thick: f32,
    /// How far off the farthest corner of the area is.
    far: f32,
    /// Where the tear's light on what stands under it comes from: before it, or whoever looks would see the side of
    /// that which is dark.
    shines: Vec3,
}

/// How high the tear is over what stands under it, and behind the middle for whoever looks; and half how tall it
/// is: as shares of how high it is.
const OVER: f32 = 0.30;
const BEHIND: f32 = 0.16;
const LARGE: f32 = 0.33;
/// How far before the middle its light on the pieces is, as such a share.
const AHEAD: f32 = 0.55;

impl Lay {
    fn of(plot: &Plot, toward: Vec2, (reach, tall): (f32, f32), might: f32) -> Lay {
        let high = tall.max(plot.clear() + tall * OVER);
        let back = -toward * high * BEHIND;
        Lay {
            path: path(plot, toward),
            tear: Vec3::new(back.x, high, back.y),
            shines: Vec3::new(toward.x * high * AHEAD, high, toward.y * high * AHEAD),
            large: tall * LARGE,
            thick: reach * 0.068 * might,
            far: plot.keeps.y.max(reach),
        }
    }
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Scourge {
    /// Where the scene's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// Half how tall the tear is, half how thick the beam, how deep the area is, and how far off its farthest corner.
    pub size: Vec4,
    /// The clock of what moves, which stops where the scene is cut short; what is left of all of it; how far the
    /// tear is open, and how far the air about it has cracked.
    pub now: Vec4,
    /// What burns in the tear, the beam, how far down that has come, and what more of it there is at its last.
    pub goes: Vec4,
    /// How bright the wave is, how far out it is (metres), when the beam is cut off, and how long after it has gone
    /// by the ground bursts into flame.
    pub wave: Vec4,
    /// Where the tear is from the foot; and where the beam meets the ground (x, z).
    pub tear: Vec4,
    pub lands: Vec4,
    /// Its light, linear, and what is hottest of it.
    pub hue: Vec4,
    pub pale: Vec4,
    /// The way the beam goes: places (x, z from the foot), and when it is there.
    pub path: [Vec4; STEPS],
    /// Where the area lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// The ground's.
    GroundMaterial,
    scourge: Scourge,
    false,
    GROUND_SHADER,
    1.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The tear's.
    TearMaterial,
    scourge: Scourge,
    true,
    TEAR_SHADER,
    4.0,
    None,
    false
);
scene_material!(
    /// That of all that is in the air.
    MotesMaterial,
    scourge: Scourge,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- The scene -------------------------------------------------------------------------------

/// How many there are of each kind in the air, in the order the shader has them: the beam, the pieces of the
/// strands wound about it, the sparks it throws, the flames behind it, embers, what is drawn up into the tear, the
/// pieces of the arcs about that, the glows, and what glitters as the wave goes by.
const COILS: u32 = 3 * 36;
const FLAMES: u32 = 150;
const ARCS: u32 = 9 * 14;
const GLOWS: u32 = 3;
const MOTES: [u32; 9] = [1, COILS, 900, FLAMES, 520, 420, ARCS, GLOWS, 520];
/// Those of them that are told which they are.
const COUNTED: [usize; 4] = [1, 3, 6, 7];

/// How bright its lamps are on what stands there at their brightest, against the environment's own light on the
/// table: the tear's, and the beam's where it meets the ground.
const TORN: f32 = 2.4;
const BURNS: f32 = 2.4;
/// The smoke: how much of the light through all of it is lost, as a power of e, and its color.
const THICK: f32 = 1.7;
const SMOKY: Vec3 = Vec3::new(0.0070, 0.0052, 0.0100);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Smoke(Handle<AirMaterial>),
    Ground(Handle<GroundMaterial>),
    Tear(Handle<TearMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The tear's light and the beam's, each with its intensity at its brightest.
    Torn(f32),
    Burns(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    grounds: ResMut<'w, Assets<GroundMaterial>>,
    tears: ResMut<'w, Assets<TearMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// About the middle of an area's largest part, and how much room there is round it.
fn middle(area: &[Vec<Vec2>]) -> Option<(Vec2, f32)> {
    const ACROSS: usize = 24;
    let most = area
        .iter()
        .filter_map(|part| {
            let one = std::slice::from_ref(part);
            let bounds = Rect::from_center_size(*part.first()?, Vec2::ZERO);
            let bounds = part.iter().fold(bounds, |r, p| r.union_point(*p));
            (0..ACROSS * ACROSS)
                .map(|i| Vec2::new((i % ACROSS) as f32, (i / ACROSS) as f32))
                .map(|at| bounds.min + bounds.size() * (at + 0.5) / ACROSS as f32)
                .filter(|p| areas::holds(one, *p))
                .map(|p| (p, areas::room(one, p)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let at = clearing::middle(area, most.0, &[]).unwrap_or(most.0);
    Some((at, areas::room(area, at)))
}

/// How high the tear is over the board, against the room there is in its area; and the least and the most, in metres
/// on the map as it lies whole.
const HIGH: f32 = 1.75;
const LEAST: f32 = 0.060;
const MOST: f32 = 0.105;

/// Begins the scene where the selection shown is one, on the stage that is set for it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn begin(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    roots: Query<(Entity, &Zooms)>,
    grounds: Query<(&Spot, &Outline, &Transform, &ChildOf)>,
    mut director: Option<Director>,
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
    let Ok((root, map)) = roots.single() else {
        return; // not laid yet
    };
    // Not of a move made before the game was opened, nor of an earlier position looked at.
    let opened = seen.as_ref().is_none_or(|(room, _)| *room != of.0);
    let told = of.1.is_some();
    *seen = Some(of);
    if opened || !told || table.again.is_some() || graphics.is_some_and(|g| g.still_pieces) {
        return;
    }
    let all = appearances
        .as_ref()
        .and_then(|a| a.for_game(&table.info.id));
    let (Some(look), Some(cast)) = (
        all.and_then(|l| l.scourge.as_ref()),
        cast(&table.state.state),
    ) else {
        return;
    };
    // The area as the map lies whole, and how high it stands.
    let its: Vec<(Vec<Vec2>, f32)> = grounds
        .iter()
        .filter(|(spot, outline, _, on)| {
            spot.0 == cast.at && outline.trace == Trace::Area && on.0 == root
        })
        .map(|(_, outline, at, _)| {
            let from = at.translation.xz();
            let corners = outline.corners.iter().map(|p| *p + from);
            (corners.collect(), at.translation.y)
        })
        .collect();
    let area: Vec<Vec<Vec2>> = its.iter().map(|(polygon, _)| polygon.clone()).collect();
    let Some((at, room)) = middle(&area) else {
        return;
    };
    let top = its.iter().map(|(_, top)| *top).fold(map.ground, f32::max);
    let foot = Vec3::new(at.x, top + crate::portal::LIFT, at.y);
    let seat = (table.info.seats.iter()).find(|s| s.color == cast.color);
    let paint = appearance::seat_paint(all, &cast.color, seat.map_or(1, |s| s.seat));
    let paint = paint.to_linear().to_vec3();
    let wrath = Wrath {
        // As bright as any, however dark the seat's paint is.
        paint: paint / paint.max_element().max(1e-3),
        might: might(cast.dice),
    };
    let element = Element::Scourge(look.clone(), wrath);
    let staged = director
        .as_mut()
        .map(|d| d.stage(table, (&cast.at, foot), &cast.color, element.lasts()))
        .unwrap_or_default();
    let tall = (room * HIGH).clamp(LEAST, MOST);
    let scene = Rising::new(cast.at, room, tall, element, table.state.move_seq).on(staged);
    commands.spawn((
        Name::new(format!("{} scourged", scene.cell)),
        scene.lies(foot),
        scene,
        Visibility::default(),
        ChildOf(root),
    ));
}

/// Gives the scene that has just begun its parts, nothing of them to be seen yet.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<Zooms>>,
    (looker, headset): (Looker, Option<Res<HeadsetRun>>),
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, rising, foot, on) in &begun {
        let Element::Scourge(look, wrath) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        let toward = looker.faces(world).0;
        let lay = Lay::of(&plot, toward, (rising.reach, rising.tall), wrath.might);
        let hue = look.light.map_or(wrath.paint, linear);
        let scourge = Scourge {
            size: Vec4::new(lay.large, lay.thick, plot.keeps.x, lay.far),
            now: Vec4::new(0.0, 1.0, 0.0, 0.0),
            wave: Vec4::new(0.0, 0.0, SEVERS, ERUPTS),
            tear: lay.tear.extend(0.0),
            hue: hue.extend(0.0),
            pale: hue.lerp(Vec3::ONE, 0.62).extend(0.0),
            path: lay.path,
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (smoke, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Smoke"), Part::Smoke(smoke), air, ChildOf(entity)));
        let (middle, sheet) = plot.sheet();
        let ground = makers.grounds.add(GroundMaterial {
            scourge,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The burnt ground"),
            Part::Ground(ground.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, sheet))),
            MeshMaterial3d(ground),
            Transform::from_xyz(middle.x, 0.0008, middle.y),
            unseen(),
            ChildOf(entity),
        ));
        let tear = makers.tears.add(TearMaterial {
            scourge,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The tear"),
            Part::Tear(tear.clone()),
            Mesh3d(meshes.add(quads(&[1]))),
            MeshMaterial3d(tear),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            scourge,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The beam, sparks and flames"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(counted(&MOTES, &COUNTED))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let lumens = |away: f32| lux * 2.0 * TAU * away * away;
        let mut lamp = |name: &'static str, part: Part, color: Vec3, casts: bool| {
            commands.spawn((
                Name::new(name),
                part,
                PointLight {
                    color: Color::linear_rgb(color.x, color.y, color.z),
                    intensity: 0.0,
                    range: lay.far * 3.0 + lay.tear.y,
                    shadow_maps_enabled: casts,
                    ..default()
                },
                Transform::from_translation(lay.tear),
                ChildOf(entity),
            ));
        };
        let torn = lumens(lay.tear.y) * TORN;
        lamp("The tear's light", Part::Torn(torn), hue, false);
        // What stands there throws long shadows from it, which turn as it goes round; not for a headset, which has
        // a frame's time to keep.
        let burns = lumens(rising.reach * 0.8) * BURNS;
        let hot = hue.lerp(Vec3::ONE, 0.18);
        lamp(
            "The beam's light",
            Part::Burns(burns),
            hot,
            headset.is_none(),
        );
        commands.entity(entity).insert(lay);
    }
}

/// Draws the scene as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    makers: Option<Makers>,
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Lay)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, lay)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Scourge(look, wrath) = &rising.element else {
            continue;
        };
        let (secs, cut) = (rising.secs, rising.cut);
        let now = Now::at(secs, cut);
        let (clock, left) = then(secs, cut);
        let foot = foot.translation();
        let on = lands(&lay.path, clock);
        let tell = |m: &mut Scourge| {
            m.foot = foot.extend(secs);
            m.now = Vec4::new(clock, left, now.opens, now.cracked);
            m.goes = Vec4::new(now.heart, now.beam, now.falls, now.pours);
            m.wave.x = now.wave;
            m.wave.y = now.front * lay.far * 1.08;
            m.lands = Vec4::new(on.x, on.y, 0.0, 0.0);
        };
        // It wavers as a flame does, slowly and by little.
        let wavers = 1.0 + 0.05 * (secs * 9.0).sin() + 0.03 * (secs * 14.3 + 1.0).sin();
        let (bright, to) = match part {
            Part::Smoke(h) => {
                let hue = look.light.map_or(wrath.paint, linear);
                airs.now(h, foot, secs, |air| {
                    let wide = lay.far * 0.85;
                    let top = lay.tear.y * 0.95;
                    air.shape = Vec4::new(wide, wide * 0.55, 0.0, top);
                    air.piece.z = 0.0;
                    air.body = SMOKY.extend(THICK * now.smoke / wide);
                    // It goes up, and round under the tear.
                    air.moves = Vec4::new(0.22 * clock, 0.10 * top * clock, 0.8 / wide, 0.75);
                    air.grain.y = 1.5;
                    air.grain.w = 0.4;
                    air.lays = Vec4::new(0.75, 0.0, 0.5, 1.1);
                    let burning = 0.17 * now.beam + 0.14 * now.wave;
                    let low = Vec3::new(on.x, lay.tear.y * 0.12, on.y);
                    air.lit(0, low, rising.reach * 0.75, hue * burning);
                    air.lit(1, lay.tear, lay.tear.y * 0.5, hue * 0.10 * now.heart);
                });
                continue;
            }
            Part::Ground(h) => {
                if let Some(mut m) = makers.grounds.get_mut(h) {
                    tell(&mut m.scourge);
                }
                continue;
            }
            Part::Tear(h) => {
                if let Some(mut m) = makers.tears.get_mut(h) {
                    tell(&mut m.scourge);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(h) {
                    tell(&mut m.scourge);
                }
                continue;
            }
            Part::Torn(lumens) => {
                let bright = 0.35 * now.opens.min(1.0) * left + 0.65 * now.heart;
                (lumens * bright * wavers, lay.shines)
            }
            Part::Burns(lumens) => {
                let bright = (0.75 * now.beam + 0.25 * now.pours).max(0.9 * now.wave);
                let up = rising.reach * 0.20 * (1.0 + now.pours);
                (lumens * bright * wavers, Vec3::new(on.x, up, on.y))
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

/// How far up something this near the beam jumps at a moment (0 to 1): `off` is how far from where that meets the
/// ground it is, against how deep the area is, and `own` a number of its own.
fn jumps(now: &Now, off: f32, own: f32, secs: f32) -> f32 {
    let near = (-(off / 0.45).powi(2)).exp();
    // The ground hums as the tear opens, too.
    let hums = 0.10 * now.cracked * now.left;
    let hard = hums + (0.25 + 0.75 * near) * now.beam + 0.6 * now.wave * near;
    hard.min(1.0) * (secs * (38.0 + 14.0 * own) + TAU * own).sin().abs()
}

/// Whether the table is to go on from the stage an area was scourged in, or to wait: none where `tick`, of the
/// selection `seq`, is not that. What the game settles with nothing asked is told by the position after it, so it
/// is seen to be done by the light, not once all of that is over.
pub fn goes_on<'a>(
    mut scenes: impl Iterator<Item = &'a Rising>,
    seq: u64,
    tick: Tick,
) -> Option<bool> {
    let ours = |r: &&Rising| r.seq == seq && matches!(r.element, Element::Scourge(..));
    let rising = scenes.find(ours).filter(|_| tick.stage == 0)?;
    Some(rising.secs >= TAKES || rising.cut.is_some())
}

/// Whether this is such a scene, and there is still something of it to be looked at.
pub fn burns(rising: &Rising) -> bool {
    rising.plays() && matches!(rising.element, Element::Scourge(..))
}

/// How high that is at the most, on the map as it lies whole, in metres.
const JUMPS: f32 = 0.0011;

/// Has what stands in the area tremble as the beam goes by, until `breach::unshake` puts it back.
#[allow(clippy::type_complexity)]
fn shiver(
    mut commands: Commands,
    scenes: Query<(&Rising, &Lay, &Transform)>,
    mut pieces: Query<
        (Entity, &PieceAt, &mut Transform, Option<&mut Shaken>),
        (With<Rest>, Without<Rising>),
    >,
) {
    for (rising, lay, foot) in &scenes {
        let now = Now::at(rising.secs, rising.cut);
        if now.cracked <= 0.0 && now.wave <= 0.0 {
            continue;
        }
        let on = lands(&lay.path, then(rising.secs, rising.cut).0);
        for (entity, at, mut t, shaken) in &mut pieces {
            if at.cell != rising.cell {
                continue;
            }
            let stands = (t.translation - foot.translation).xz() * rising.view.scale;
            let own =
                chance((stands.x * 1e4) as i32 as u32 ^ ((stands.y * 1e4) as i32 as u32) << 9);
            let off = stands.distance(on) / rising.reach.max(1e-4);
            let by = JUMPS * jumps(&now, off, own, rising.secs);
            t.translation.y += by;
            match shaken {
                Some(mut shaken) => shaken.0 += by,
                None => {
                    commands.entity(entity).insert(Shaken(by));
                }
            }
        }
    }
}

pub struct ScourgePlugin;

impl Plugin for ScourgePlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                GROUND_SHADER,
                include_bytes!("scourge/ground.wesl").as_slice(),
            ),
            (TEAR_SHADER, include_bytes!("scourge/tear.wesl").as_slice()),
            (
                MOTES_SHADER,
                include_bytes!("scourge/motes.wesl").as_slice(),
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
            MaterialPlugin::<TearMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
            ScourgeSystems,
        ))
        .add_systems(Update, (gather, draw).chain().after(crate::cast::Ready))
        .add_systems(
            PostUpdate,
            shiver
                .after(crate::breach::shake)
                .before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

/// Its beginning, without its light: what a test with no window adds.
pub struct ScourgeSystems;

impl Plugin for ScourgeSystems {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, begin.before(crate::cast::Ready));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::appearance::ScourgeLook;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// An area like an L, 80 mm along and 60 mm deep, about its foot.
    fn hook() -> Plot {
        let on = [(-3, -2), (5, -2), (5, 1), (1, 1), (1, 4), (-3, 4)];
        Plot {
            polygons: vec![on.map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.01).into()],
            ..default()
        }
    }

    #[test]
    fn a_position_says_who_scourged_what_and_how_hard() {
        let of = |view: serde_json::Value| {
            cast(&Position {
                ext: json!({ "view": view }),
                ..default()
            })
        };
        let told = json!({"scourge": {
            "seat": 2, "color": "red", "at": "mill", "dice": 4, "kills": 1, "pains": 2,
        }});
        let one = Cast {
            color: "red".into(),
            at: "mill".into(),
            dice: 4,
        };
        assert_eq!(of(told), Some(one));
        assert_eq!(of(json!({})), None);
        assert_eq!(of(json!({"scourge": null})), None);
        assert_eq!(of(json!({"scourge": "none"})), None);
        // The more dice the harder, and never too thick for its area.
        let mights: Vec<f32> = [0, 1, 2, 6, 40].map(might).into();
        assert!(mights.windows(2).all(|w| w[0] <= w[1]) && mights[4] < 1.4);
    }

    #[test]
    fn the_air_is_torn_open_then_the_beam_comes_down_then_all_of_it_is_gone() {
        let start = Now::at(0.0, None);
        assert_eq!(
            start,
            Now {
                left: 1.0,
                ..default()
            }
        );
        // Open, with what burns in it gathered, before the beam is; and that is down before it moves.
        let gathered = Now::at(STRIKES, None);
        assert!(gathered.opens > 0.6 && gathered.heart > 0.95);
        assert_eq!((gathered.beam, gathered.wave), (0.0, 0.0));
        let burns = Now::at(STRIKES + 0.3, None);
        assert_eq!((burns.beam, burns.falls), (1.0, 1.0));
        // The last of the ground is alight before the beam is cut off, and healed before the next move is shown.
        const { assert!(STRIKES + 0.08 + SWEEP < SEVERS) };
        const { assert!(SEVERS + PURGES < HOLDS && HOLDS < LENGTH) };
        let end = Now::at(LENGTH, None);
        assert_eq!((end.dark, end.opens, end.cracked), (0.0, 0.0, 0.0));
        assert_eq!(
            (end.heart, end.beam, end.wave, end.pours),
            (0.0, 0.0, 0.0, 0.0)
        );
        assert!(end.front > 1.0 && end.smoke == 0.0);
    }

    #[test]
    fn nothing_in_it_flashes() {
        // Each light comes up once, in a fifth of a second or longer.
        let lights: [fn(&Now) -> f32; 4] = [|n| n.heart, |n| n.beam, |n| n.pours, |n| n.wave];
        for (which, light) in lights.into_iter().enumerate() {
            let light: Vec<f32> = moments().map(|t| light(&Now::at(t, None))).collect();
            let rises = light.windows(2).filter(|w| w[1] > w[0]).count();
            assert!(rises >= 20, "{which} is there in {rises} hundredths");
            let climbs: Vec<bool> = light
                .windows(2)
                .filter(|w| w[0] != w[1])
                .map(|w| w[1] > w[0])
                .collect();
            let turns = climbs.windows(2).filter(|w| w[0] != w[1]).count();
            assert_eq!(turns, 1, "{which}");
        }
    }

    #[test]
    fn cut_short_it_fades_from_where_it_was() {
        let at = STRIKES + 1.0;
        let mut last = Now::at(at, Some(at));
        assert_eq!(last, Now::at(at, None));
        for i in 1..=20 {
            let now = Now::at(at + CUT * i as f32 / 20.0, Some(at));
            assert!(now.dark <= last.dark && now.beam <= last.beam && now.left <= last.left);
            assert_eq!((now.opens, now.front), (last.opens, last.front));
            last = now;
        }
        assert_eq!(
            (last.dark, last.beam, last.heart, last.left),
            (0.0, 0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn the_beam_is_drawn_over_the_area_from_its_edge_in_to_its_middle() {
        let plot = hook();
        for toward in [Vec2::Y, Vec2::X, Vec2::new(-0.6, -0.8)] {
            let path = path(&plot, toward);
            assert!(path.iter().all(|p| plot.depth(p.xy()) > 0.0), "{path:?}");
            assert!(path.windows(2).all(|w| w[1].z > w[0].z));
            assert!(path[0].z > STRIKES && path[STEPS - 1].z < SEVERS);
            assert!(path[STEPS - 1].xy().length() < 1e-4);
            assert!(path[0].xy().length() > 0.012);
            // It goes round what stands in the middle, all but once at the least.
            let round: f32 = (path[..STEPS - 1].windows(2))
                .map(|w| w[0].xy().angle_to(w[1].xy()).abs())
                .sum();
            assert!(round > 0.95 * TAU, "{round}");
            // As the shaders ask where it is, by the time alone.
            assert_eq!(lands(&path, 0.0), path[0].xy());
            assert_eq!(lands(&path, LENGTH), path[STEPS - 1].xy());
            for i in 0..STEPS - 1 {
                let half = (path[i].z + path[i + 1].z) / 2.0;
                let between = path[i].xy().midpoint(path[i + 1].xy());
                assert!(lands(&path, half).distance(between) < 1e-5);
            }
        }
    }

    #[test]
    fn what_is_near_the_beam_trembles_the_most_and_none_of_it_afterwards() {
        let most = |now: &Now, off: f32| {
            (0..200)
                .map(|i| jumps(now, off, 0.3, i as f32 / 100.0))
                .fold(0.0, f32::max)
        };
        let now = Now::at(STRIKES + 1.0, None);
        assert!(most(&now, 0.0) > 2.0 * most(&now, 1.5));
        assert!(most(&now, 0.0) <= 1.0);
        assert_eq!(most(&Now::at(LENGTH, None), 0.0), 0.0);
    }

    /// Whom it kills is gone in its light, of the stage it is of alone; and it is looked at for longer than that.
    #[test]
    fn the_table_goes_on_as_the_light_breaks_up_and_the_scene_goes_on_after_that() {
        let element = Element::Scourge(ScourgeLook::default(), Wrath::default());
        let mut rising = Rising::new("mill".into(), 0.05, 0.08, element, 7);
        let of = |rising: &Rising, seq: u64, stage: usize| {
            goes_on(std::iter::once(rising), seq, Tick { seq, stage })
        };
        rising.secs = TAKES - 0.05;
        assert_eq!(of(&rising, 7, 0), Some(false));
        assert_eq!((of(&rising, 8, 0), of(&rising, 7, 1)), (None, None));
        rising.secs = TAKES;
        assert_eq!(of(&rising, 7, 0), Some(true));
        assert!(burns(&rising));
        rising.secs = PLAYS;
        assert!(!burns(&rising));
        // Cut short, there is nothing to wait for.
        (rising.secs, rising.cut) = (1.0, Some(1.0));
        assert_eq!(of(&rising, 7, 0), Some(true));
        assert!(!burns(&rising));
    }

    /// The shaders have the same numbers of things as are made here.
    #[test]
    fn the_shaders_know_how_many_there_are() {
        let motes = include_str!("scourge/motes.wesl");
        for (name, many) in [
            ("STRANDS", 3),
            ("STRAND", COILS / 3),
            ("ARCS", 9),
            ("ARC", ARCS / 9),
            ("GLOWS", GLOWS),
        ] {
            let line = format!("const {name}: f32 = {many}.0;");
            assert!(motes.contains(&line), "{line}");
        }
        let ground = include_str!("scourge/ground.wesl");
        let tear = include_str!("scourge/tear.wesl");
        for shader in [motes, ground, tear] {
            assert!(shader.contains(&format!("path: array<vec4<f32>, {STEPS}>")));
        }
        for shader in [motes, ground] {
            assert!(shader.contains(&format!("const STEPS: i32 = {STEPS};")));
        }
        // When the wave comes by (`Now::front`, `draw`).
        assert!(motes.contains(&format!("- {PURGES} * r / (far * 1.08)")));
    }
}
