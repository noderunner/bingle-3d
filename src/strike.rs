//! An area of a picture board that burns away is struck from above first, where the game's look says so
//! (`[board.areas.pit.strike]`, format 111): the ground glows and sparks are drawn up into a knot of heat
//! over it, a short, thick beam of molten rock comes down out of that, with strands of light wound about it,
//! and bursts where it lands; and out of the burst the area falls apart as it ever did (`pit.rs`). Which
//! areas burn away, and when, is the server's (the badge a pit opens by); nothing here names a game.
//!
//! **What stands there stands until it lands.** A game that burns an area tells it as a stage of its own
//! (`stages.rs`), so the table goes on showing the stage *before* that while the beam comes down
//! ([`Strikes::holds`], which `stages::run` asks), and goes on to it as the beam lands: the pieces there, what is
//! built there, the pit, the sounds and the banners all follow from that alone, and know nothing of a strike.
//! The camera goes to the area as the ground starts to glow ([`Strikes::coming`], `follow.rs`). Where the
//! table did not wait (a burnt area that is no stage, a player who hurries the moves on), the strike starts as
//! the beam falls ([`FALLS`]), the pit already opening under it.
//!
//! Everything of it is over the largest of the area's polygons, about the point deepest in that, and as
//! large as the room there: a length here is a share of how far that point is from the outline. Low down
//! none of it goes past that, so nothing of it goes through what stands beside the area. It is a child of the
//! board's root and is drawn as large as the map is (`map_zoom.rs`): its shaders take where it is, and how
//! large, from its own matrix.
//!
//! - `strike/beam.wesl`: the beam, a solid tube bent in its vertex shader, right from above too.
//! - `strike/blast.wesl`: the burst, a ball of fire followed along each line of sight, so that it is as deep as
//!   it looks from every side and to each eye of a headset.
//! - `strike/motes.wesl`: all that flies and glows about the two.
//!
//! **Nothing in it flashes**: its light comes up once, in a fifth of a second or more, and dies down slowly.
//! A player whose pieces are still sees none of it: the pit opens by itself. [`Now::at`], [`Strikes`],
//! [`burns`] and [`large`] have no Bevy systems in them.

use std::collections::BTreeSet;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::appearance::{Appearances, StrikeSounds};
use crate::badges::Told;
use crate::board::{Footing, PICTURE_LIFT};
use crate::highlight::{Outline, Trace};
use crate::ice::field;
use crate::loading::{Rehearse, Stage, speck};
use crate::net::api::{GameState, Position};
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::play::Spot;
use crate::sea::{Shared, Swell, about_its_foot, chance, quads, smooth};
use crate::sounds::Own;
use crate::table::Tick;
use crate::umbra::scene_material;

const BEAM_SHADER: &str = "shaders/strike_beam.wesl";
const BLAST_SHADER: &str = "shaders/strike_blast.wesl";
const MOTES_SHADER: &str = "shaders/strike_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the beam leaves the knot of heat over the area, and when it lands, in seconds from when the ground
/// starts to glow: the camera has come there by then.
pub const FALLS: f32 = 0.90;
pub const LANDS: f32 = 1.10;
/// Where one starts that the table did not wait for: its fall is still to be heard.
const ABOUT_TO_FALL: f32 = FALLS - 0.001;
/// Until when it pours, and when the last of it is down.
const POURS: f32 = 1.50;
const SPENT: f32 = 1.85;
/// When all of it is gone.
pub const LENGTH: f32 = 4.0;
/// How long the next move waits for it, where no stage of the game's is shown for it.
const HOLDS: f32 = LANDS + 1.4;

/// How strong each part of it is at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    /// The glow of the ground and the heat gathered over it (0 to 1).
    pub gathers: f32,
    /// How far down the beam's tip and its tail are (1 where it starts, 0 on the ground).
    pub tip: f32,
    pub tail: f32,
    /// How thick it is, against how thick it is as it pours.
    pub thick: f32,
    /// How long since it landed, in seconds: none before.
    pub since: f32,
    /// The light all of it throws on the table (0 to 1).
    pub light: f32,
    /// How much of all of it is left: 1 until the end.
    pub left: f32,
}

impl Now {
    /// At `secs`, of one that started at `came` (0, or as it falls where the table did not wait for it): what
    /// is there already then comes up in a moment too.
    pub fn at(secs: f32, came: f32) -> Now {
        const GATHERS: Swell = Swell(0.0, 0.75, LANDS, LANDS + 0.45);
        const GLOWS: Swell = Swell(0.05, 0.80, LANDS, LANDS + 0.60);
        const BURNS: Swell = Swell(FALLS, LANDS + 0.15, LANDS + 0.25, LANDS + 1.9);
        let comes = if came > 0.0 {
            smooth(came, came + 0.30, secs)
        } else {
            1.0
        };
        let falls = ((secs - FALLS) / (LANDS - FALLS)).clamp(0.0, 1.0);
        let ends = ((secs - POURS) / (SPENT - POURS)).clamp(0.0, 1.0);
        Now {
            gathers: GATHERS.at(secs) * comes,
            // It sets off, and its tail after it, as something that falls does.
            tip: 1.0 - falls.powf(1.5),
            tail: 1.0 - ends.powf(1.6),
            thick: smooth(FALLS - 0.12, FALLS + 0.10, secs)
                * (1.0 + 0.28 * Swell(LANDS, LANDS + 0.14, LANDS + 0.16, POURS).at(secs))
                * (1.0 - 0.45 * ends),
            since: (secs - LANDS).max(0.0),
            light: (0.22 * GLOWS.at(secs)).max(BURNS.at(secs)) * comes,
            left: 1.0 - smooth(LENGTH - 0.6, LENGTH, secs),
        }
    }
}

// --- What the table waits for ------------------------------------------------------------------

/// The positions a badge comes to between one position and another, in their order.
pub fn burns(badge: &str, now: &Position, next: &Position) -> Vec<String> {
    let (was, is) = (now.badges(), next.badges());
    let marked = |all: &std::collections::BTreeMap<String, Vec<String>>, cell: &str| {
        all.get(cell).is_some_and(|b| b.iter().any(|k| k == badge))
    };
    (is.keys().filter(|c| marked(&is, c) && !marked(&was, c)))
        .cloned()
        .collect()
}

/// What the table is waiting for: the beam on its way down to these positions, which burn away in the next
/// stage.
#[derive(Debug, Clone, PartialEq)]
struct Lead {
    /// The watch and what it shows meanwhile.
    of: (u64, Tick),
    cells: Vec<String>,
    began: f64,
}

/// Which areas are struck before they burn away, in the game watched.
#[derive(Resource, Debug, Default)]
pub struct Strikes {
    /// The view's badge of an area burnt away, where the look has such an area struck and the player's pieces
    /// move.
    badge: Option<String>,
    /// The area that hangs over the board as a globe (`globe.rs`), which nothing comes down on.
    hangs: Option<String>,
    lead: Option<Lead>,
}

impl Strikes {
    /// Whether the table stays at the stage it shows (`of`: the watch and its tick) for a while yet, for what
    /// strikes the areas that burn away in the next: from when it is first asked until the beam lands.
    pub fn holds(
        &mut self,
        of: (u64, Tick),
        now: &Position,
        next: impl FnOnce() -> GameState,
        secs: f64,
    ) -> bool {
        if let Some(lead) = self.lead.as_ref().filter(|l| l.of == of) {
            return secs < lead.began + f64::from(LANDS);
        }
        let Some(badge) = &self.badge else {
            return false;
        };
        let mut cells = burns(badge, now, &next().state);
        cells.retain(|c| self.hangs.as_ref() != Some(c));
        if cells.is_empty() {
            return false;
        }
        self.lead = Some(Lead {
            of,
            cells,
            began: secs,
        });
        true
    }

    /// The positions something is on its way down to while the table waits at this stage.
    pub fn coming(&self, of: (u64, Tick)) -> &[String] {
        let lead = self.lead.as_ref().filter(|l| l.of == of);
        lead.map_or(&[], |l| &l.cells)
    }
}

// --- Drawing ---------------------------------------------------------------------------------

/// The room round the point a strike lands on, from which everything of it is measured, in metres: as much
/// as the area has there, within what one may be.
pub fn large(deepest: f32) -> f32 {
    deepest.clamp(0.012, 0.075)
}

/// How high over the ground the beam starts and how thick it is as it pours (from its middle), against the
/// room there is.
const HIGH: f32 = 4.4;
const THICK: f32 = 0.34;
/// The ball the burst is followed through: how high its middle is, and how far it reaches.
const BALL: (f32, f32) = (1.05, 1.75);

/// Its light: its color, how bright it is at its brightest (lumens, where the room is 1 m: by the square of
/// that), how high it hangs and how far it reaches.
const GLOW: Color = Color::srgb(1.0, 0.45, 0.12);
const LUMENS: f32 = 95_000.0;
const HANGS: f32 = 1.1;
const REACHES: f32 = 7.0;

/// What its shaders are told. Lengths are against the room there is.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Blow {
    /// The clock in seconds, how long since it landed, how much of all of it is left, and how much heat is
    /// gathered.
    pub now: Vec4,
    /// How high the beam's tip and its tail are, how thick it is from its middle, and how high it starts.
    pub beam: Vec4,
    /// A number of its own, so that no two are alike; when it falls, lands and is spent.
    pub own: Vec4,
}

impl Blow {
    fn of(strike: &Strike) -> Blow {
        let now = Now::at(strike.secs, strike.came);
        // Past the ground, so that its end is not seen.
        let down = |k: f32| (HIGH + 0.5) * k - 0.5;
        Blow {
            now: Vec4::new(strike.secs, now.since, now.left, now.gathers),
            beam: Vec4::new(down(now.tip), down(now.tail), THICK * now.thick, HIGH),
            own: Vec4::new(strike.seed, FALLS, LANDS, SPENT),
        }
    }
}

scene_material!(
    /// The beam's: solid, so that its near side hides its far one.
    BeamMaterial,
    blow: Blow,
    true,
    BEAM_SHADER,
    2.0,
    Some(Face::Back),
    true
);
scene_material!(
    /// The burst's.
    BlastMaterial,
    blow: Blow,
    true,
    BLAST_SHADER,
    4.0,
    Some(Face::Back),
    false
);
scene_material!(
    /// What flies and glows.
    MotesMaterial,
    blow: Blow,
    true,
    MOTES_SHADER,
    6.0,
    None,
    false
);

/// How finely the beam's tube is cut, round it and along it.
const ROUND: u32 = 40;
const ALONG: u32 = 64;

/// The beam's tube: each corner tells the shader how far along it is and how far round (0 to 1).
fn tube() -> Mesh {
    let (mut own, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=ALONG {
        for j in 0..=ROUND {
            let (k, a) = (i as f32 / ALONG as f32, j as f32 / ROUND as f32);
            own.push([k, a, 0.0]);
            uvs.push([a, k]);
        }
    }
    for i in 0..ALONG {
        for j in 0..ROUND {
            let at = i * (ROUND + 1) + j;
            let over = at + ROUND + 1;
            indices.extend([at, over, at + 1, at + 1, over, over + 1]);
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; own.len()];
    about_its_foot(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, own)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices)),
    )
}

/// The ball the burst is seen through, where it is.
fn ball() -> Mesh {
    Sphere::new(BALL.1)
        .mesh()
        .uv(48, 24)
        .translated_by(Vec3::Y * BALL.0)
}

/// How many there are of each kind of what flies and glows, in the order `strike/motes.wesl` names them.
const GLOWS: u32 = 3;
const AURA: u32 = 1;
const STRANDS: u32 = 5 * 48;
const CRAWLS: u32 = 9 * 16;
const RING: u32 = 1;
const DRAWN: u32 = 110;
const SPARKS: u32 = 230;
const GOBS: u32 = 46;
const EMBERS: u32 = 120;

/// As [`quads`], but what of them is one of a few, or a part of a line, is told which it is.
fn motes() -> Mesh {
    use bevy::mesh::VertexAttributeValues;
    let kinds = [
        GLOWS, AURA, STRANDS, CRAWLS, RING, DRAWN, SPARKS, GOBS, EMBERS,
    ];
    let mut mesh = quads(&kinds);
    if let Some(VertexAttributeValues::Float32x2(all)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_1) {
        let mut first = 0;
        for (kind, many) in kinds.iter().enumerate() {
            let counted = [GLOWS, AURA, STRANDS, CRAWLS, RING].len() > kind;
            for n in (0..*many).filter(|_| counted) {
                for corner in 0..4 {
                    all[(4 * (first + n) + corner) as usize][1] = (n as f32 + 0.5) / *many as f32;
                }
            }
            first += many;
        }
    }
    about_its_foot(mesh)
}

/// A strike on an area (named `Strike on <position>`), its foot where it lands.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Strike {
    pub cell: String,
    pub secs: f32,
    /// Where in it it started.
    came: f32,
    seed: f32,
}

/// What the parts of one are drawn with.
#[derive(Component, Debug, Clone)]
struct Drawn {
    beam: Handle<BeamMaterial>,
    blast: Handle<BlastMaterial>,
    motes: Handle<MotesMaterial>,
}

/// Its light, and how bright that is at its brightest.
#[derive(Component)]
struct Lamp(f32);

/// What one is made with: nothing in a test with no renderer.
#[derive(SystemParam)]
struct Makers<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    beams: Option<ResMut<'w, Assets<BeamMaterial>>>,
    blasts: Option<ResMut<'w, Assets<BlastMaterial>>>,
    motes: Option<ResMut<'w, Assets<MotesMaterial>>>,
    shared: Option<Res<'w, Shared>>,
}

impl Makers<'_> {
    /// Puts all of one that is drawn under it.
    fn lay_out(&mut self, commands: &mut Commands, on: Entity, blow: Blow) {
        let (Some(beams), Some(blasts), Some(motes_of), Some(shared)) = (
            &mut self.beams,
            &mut self.blasts,
            &mut self.motes,
            &self.shared,
        ) else {
            return;
        };
        let noise = || shared.noise.clone();
        let drawn = Drawn {
            beam: beams.add(BeamMaterial {
                blow,
                noise: noise(),
            }),
            blast: blasts.add(BlastMaterial {
                blow,
                noise: noise(),
            }),
            motes: motes_of.add(MotesMaterial {
                blow,
                noise: noise(),
            }),
        };
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        commands.spawn((
            Name::new("The beam"),
            Mesh3d(self.meshes.add(tube())),
            MeshMaterial3d(drawn.beam.clone()),
            unseen.clone(),
            ChildOf(on),
        ));
        commands.spawn((
            Name::new("The burst"),
            Mesh3d(self.meshes.add(ball())),
            MeshMaterial3d(drawn.blast.clone()),
            unseen.clone(),
            ChildOf(on),
        ));
        commands.spawn((
            Name::new("What flies"),
            Mesh3d(self.meshes.add(motes())),
            MeshMaterial3d(drawn.motes.clone()),
            unseen,
            ChildOf(on),
        ));
        commands.entity(on).insert(drawn);
    }

    fn tell(&mut self, drawn: &Drawn, blow: Blow) {
        if let Some(all) = &mut self.beams
            && let Some(mut m) = all.get_mut(&drawn.beam)
        {
            m.blow = blow;
        }
        if let Some(all) = &mut self.blasts
            && let Some(mut m) = all.get_mut(&drawn.blast)
        {
            m.blow = blow;
        }
        if let Some(all) = &mut self.motes
            && let Some(mut m) = all.get_mut(&drawn.motes)
        {
            m.blow = blow;
        }
    }
}

/// What the watched game's look has of a strike: the badge it comes before, the area that is a globe, and
/// its sounds.
fn said<'a>(
    watch: &WatchStatus,
    appearances: &'a Appearances,
) -> Option<(&'a str, Option<&'a str>, &'a StrikeSounds)> {
    let table = watch.table.as_ref()?;
    let areas = appearances.for_game(&table.info.id)?.board.areas()?;
    let pit = areas.pit.as_ref()?;
    let globe = (areas.globe.as_ref()).filter(|_| areas.flat.is_some());
    let strike = pit.strike.as_ref()?;
    Some((&pit.badge, globe.map(|g| g.at.as_str()), &strike.sounds))
}

/// Knows what the game watched strikes.
fn know(
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    mut strikes: ResMut<Strikes>,
) {
    let still = graphics.is_some_and(|g| g.still_pieces);
    let said = (appearances.as_deref().filter(|_| !still)).and_then(|a| said(&watch, a));
    let (badge, hangs) = said.map_or((None, None), |(badge, hangs, _)| (Some(badge), hangs));
    if strikes.badge.as_deref() != badge || strikes.hangs.as_deref() != hangs {
        strikes.badge = badge.map(str::to_string);
        strikes.hangs = hangs.map(str::to_string);
    }
}

/// The areas burnt away as the table was last seen, and of which game.
type Seen = Option<(String, BTreeSet<String>)>;

/// Starts a strike on each area the table waits for, and on each that a move has just burnt away without it;
/// and takes away one whose area does not burn after all, or whose game is no longer shown.
#[allow(clippy::too_many_arguments)]
fn come(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    known: Res<Strikes>,
    roots: Query<Entity, With<Footing>>,
    areas: Query<(&Spot, &Outline, &Transform, &ChildOf)>,
    mut struck: Query<(Entity, &mut Strike)>,
    (mut told, mut seen): (Local<Told>, Local<Seen>),
    mut makers: Makers,
    mut heard: MessageWriter<Own>,
) {
    let said = (appearances.as_deref()).and_then(|a| said(&watch, a));
    let (Ok(root), Some(table), Some((badge, _, sounds)), true) = (
        roots.single(),
        watch.table.as_ref(),
        said,
        known.badge.is_some(),
    ) else {
        for (e, _) in &struck {
            commands.entity(e).despawn();
        }
        *seen = None;
        return;
    };
    if table.again.is_some() {
        // An earlier position is shown, where none of it happens.
        for (e, _) in &struck {
            commands.entity(e).despawn();
        }
        return;
    }
    let played = told.just_played(&table.room_code, table.tick());
    let marked = table.state.state.badges();
    let burnt: BTreeSet<String> = (marked.iter())
        .filter(|(_, badges)| badges.iter().any(|b| b == badge))
        .map(|(cell, _)| cell.clone())
        .collect();
    let before = (seen.take()).filter(|(room, _)| *room == table.room_code);
    let fresh: Vec<&String> = match &before {
        Some((_, before)) if played => burnt.difference(before).collect(),
        _ => Vec::new(),
    };
    let coming = table
        .tick()
        .map_or(&[][..], |tick| known.coming((watch.id(), tick)));
    let mut under_way = BTreeSet::new();
    for (e, mut strike) in &mut struck {
        if !coming.contains(&strike.cell) && !burnt.contains(&strike.cell) {
            commands.entity(e).despawn();
            continue;
        }
        // The table did not wait for it.
        if fresh.contains(&&strike.cell) && strike.secs < ABOUT_TO_FALL {
            strike.secs = ABOUT_TO_FALL;
        }
        under_way.insert(strike.cell.clone());
    }
    let starts = (coming.iter().map(|cell| (cell, 0.0)))
        .chain(fresh.into_iter().map(|cell| (cell, ABOUT_TO_FALL)))
        .filter(|(cell, _)| !under_way.contains(*cell));
    for (cell, came) in starts {
        if known.hangs.as_ref() == Some(cell) {
            continue;
        }
        // Where there is most room: of several polygons, the one with the deepest point.
        let room = (areas.iter())
            .filter(|(spot, outline, _, parent)| {
                spot.0 == *cell && outline.trace == Trace::Area && parent.parent() == root
            })
            .map(|(_, outline, at, _)| (field(&outline.corners), at.translation.y))
            .max_by(|(a, _), (b, _)| a.deepest.total_cmp(&b.deepest));
        let Some((field, high)) = room else {
            continue;
        };
        let (at, large) = (crate::pit::middle(&field), large(field.deepest));
        let strike = Strike {
            cell: cell.clone(),
            secs: came,
            came,
            seed: chance(
                cell.bytes()
                    .fold(7, |n: u32, b| n.wrapping_mul(31).wrapping_add(u32::from(b))),
            ),
        };
        let blow = Blow::of(&strike);
        let on = commands
            .spawn((
                Name::new(format!("Strike on {cell}")),
                strike,
                Transform::from_xyz(at.x, high + PICTURE_LIFT, at.y).with_scale(Vec3::splat(large)),
                Visibility::default(),
                ChildOf(root),
            ))
            .id();
        makers.lay_out(&mut commands, on, blow);
        commands.spawn((
            Name::new("The strike's light"),
            Lamp(LUMENS * large * large),
            PointLight {
                color: GLOW,
                intensity: 0.0,
                range: large * REACHES,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, HANGS, 0.0),
            ChildOf(on),
        ));
        if came == 0.0 {
            heard.write_batch(sounds.gathers.clone().map(Own));
        }
    }
    *seen = Some((table.room_code.clone(), burnt));
}

/// Goes on with each, and takes it away once it is over.
#[allow(clippy::too_many_arguments)]
fn go(
    mut commands: Commands,
    time: Res<Time>,
    (watch, appearances): (Res<WatchStatus>, Option<Res<Appearances>>),
    (pace, paced): (Option<Res<MovePace>>, Option<ResMut<Paced>>),
    mut struck: Query<(Entity, &mut Strike, Option<&Drawn>)>,
    mut lamps: Query<(&Lamp, &ChildOf, &mut PointLight)>,
    mut makers: Makers,
    mut heard: MessageWriter<Own>,
) {
    let mut left: f32 = 0.0;
    for (e, mut strike, drawn) in &mut struck {
        let was = strike.secs;
        strike.secs += time.delta_secs();
        if was < FALLS && strike.secs >= FALLS {
            let sounds = (appearances.as_deref()).and_then(|a| said(&watch, a));
            heard.write_batch(sounds.and_then(|(.., s)| s.falls.clone()).map(Own));
        }
        if strike.secs >= LENGTH {
            commands.entity(e).despawn();
            continue;
        }
        left = left.max(HOLDS - strike.secs);
        if let Some(drawn) = drawn {
            makers.tell(drawn, Blow::of(&strike));
        }
    }
    for (lamp, of, mut light) in &mut lamps {
        if let Ok((_, strike, _)) = struck.get(of.parent()) {
            light.intensity = lamp.0 * Now::at(strike.secs, strike.came).light;
        }
    }
    // A stage of its own is seen for as long as any is. Moves shown at once wait for nothing.
    let staged = (watch.table.as_ref()).is_some_and(|t| t.staged().is_some());
    if left > 0.0
        && !staged
        && pace.map_or(Pace::Normal, |p| p.0) != Pace::Off
        && let Some(mut paced) = paced
    {
        paced.hold(left);
    }
}

/// Lays one out behind the loading screen, for its shaders (`loading.rs`).
fn rehearse(mut commands: Commands, stage: Stage, mut makers: Makers) {
    let pit = (stage.look())
        .and_then(|l| l.board.areas())
        .and_then(|a| a.pit.as_ref());
    if pit.is_none_or(|p| p.strike.is_none()) {
        return;
    }
    let on = speck(&mut commands);
    let strike = Strike {
        cell: String::new(),
        secs: LANDS + 0.2,
        came: 0.0,
        seed: 0.5,
    };
    makers.lay_out(&mut commands, on, Blow::of(&strike));
}

pub struct StrikePlugin;

impl Plugin for StrikePlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (name, bytes) in [
            (BEAM_SHADER, include_bytes!("strike/beam.wesl").as_slice()),
            (BLAST_SHADER, include_bytes!("strike/blast.wesl")),
            (MOTES_SHADER, include_bytes!("strike/motes.wesl")),
        ] {
            files.insert_asset(std::path::PathBuf::new(), std::path::Path::new(name), bytes);
        }
        app.add_plugins((
            MaterialPlugin::<BeamMaterial>::default(),
            MaterialPlugin::<BlastMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
            StrikeSystems,
        ));
    }
}

/// The strikes' coming and going, without what is drawn of them: what a test with no window adds.
pub struct StrikeSystems;

impl Plugin for StrikeSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Strikes>()
            .add_message::<Own>()
            .add_systems(Update, (know, come, go).chain())
            .add_systems(Rehearse, rehearse);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Every moment of one, 120 to the second.
    fn moments(came: f32) -> Vec<(f32, Now)> {
        let first = (came * 120.0).ceil() as u32;
        (first..=(LENGTH * 120.0) as u32)
            .map(|n| n as f32 / 120.0)
            .map(|secs| (secs, Now::at(secs, came)))
            .collect()
    }

    #[test]
    fn the_beam_falls_lands_and_is_spent_and_all_of_it_goes() {
        let at = |secs| Now::at(secs, 0.0);
        assert_eq!((at(0.0).gathers, at(0.0).light), (0.0, 0.0));
        assert_eq!((at(FALLS).tip, at(FALLS).tail), (1.0, 1.0));
        assert!(at(FALLS).gathers > 0.9 && at(FALLS).since == 0.0);
        assert_eq!((at(LANDS).tip, at(LANDS).tail), (0.0, 1.0));
        // It pours, thick, and its tail comes down after it.
        assert!(at(POURS).thick > 0.9 && at(POURS).tail == 1.0);
        assert!(at(SPENT).tail < 1e-4);
        assert!((at(SPENT).since - (SPENT - LANDS)).abs() < 1e-5);
        let end = at(LENGTH);
        assert_eq!((end.left, end.light, end.gathers), (0.0, 0.0, 0.0));
        for pair in moments(0.0).windows(2) {
            let (was, is) = (pair[0].1, pair[1].1);
            assert!(is.tip <= was.tip && is.tail <= was.tail && is.tip <= is.tail);
        }
    }

    #[test]
    fn nothing_in_it_flashes() {
        for came in [0.0, ABOUT_TO_FALL] {
            let all = moments(came);
            let most = |of: fn(&Now) -> f32| all.iter().map(|(_, n)| of(n)).fold(0.0, f32::max);
            for of in [(|n: &Now| n.light) as fn(&Now) -> f32, |n| n.gathers] {
                let most = most(of);
                let first = |share: f32| all.iter().find(|(_, n)| of(n) >= most * share);
                // From nothing to all of it in no less than a fifth of a second.
                let rises = first(0.99).unwrap().0 - first(0.01).unwrap().0;
                assert!(rises >= 0.2, "{came}: in {rises} s");
                // And it dies down once, never up again by more than it had before the beam landed.
                let peak = all.iter().position(|(_, n)| of(n) >= most).unwrap();
                for pair in all[peak..].windows(2) {
                    assert!(of(&pair[1].1) <= of(&pair[0].1) + 1e-5, "{came}: {pair:?}");
                }
            }
            for pair in all.windows(2) {
                let change = (pair[1].1.light - pair[0].1.light).abs() * 120.0;
                assert!(change < 6.0, "{came}: {change} a second at {}", pair[0].0);
            }
        }
    }

    fn position(badges: serde_json::Value) -> GameState {
        serde_json::from_value(json!({
            "status": "active", "move_seq": 1,
            "state": {"cells": {}, "ext": {"view": {"badges": badges}}},
        }))
        .unwrap()
    }

    #[test]
    fn the_areas_that_burn_away_are_those_the_badge_comes_to() {
        let was = position(json!({"mill": ["burnt"], "ford": ["bridge"]}));
        let is = position(json!({"mill": ["burnt"], "ford": ["burnt"], "hill": ["flag", "burnt"]}));
        assert_eq!(burns("burnt", &was.state, &is.state), ["ford", "hill"]);
        assert!(burns("burnt", &is.state, &was.state).is_empty());
        assert_eq!(burns("flag", &was.state, &is.state), ["hill"]);
    }

    #[test]
    fn the_table_waits_for_the_beam_to_land_and_no_longer() {
        let was = position(json!({}));
        let is = position(json!({"ford": ["burnt"], "moon": ["burnt"]}));
        let tick = |stage| (3, Tick { seq: 7, stage });
        let holds =
            |strikes: &mut Strikes, of, secs| strikes.holds(of, &was.state, || is.clone(), secs);
        // Not in a game that strikes nothing.
        let mut strikes = Strikes::default();
        assert!(!holds(&mut strikes, tick(1), 20.0));
        strikes.badge = Some("burnt".into());
        assert!(strikes.coming(tick(1)).is_empty());
        assert!(holds(&mut strikes, tick(1), 20.0));
        assert_eq!(strikes.coming(tick(1)), ["ford", "moon"]);
        assert!(holds(&mut strikes, tick(1), 20.0 + f64::from(FALLS)));
        assert!(!holds(
            &mut strikes,
            tick(1),
            20.0 + f64::from(LANDS) + 0.001
        ));
        // What is shown next waits for nothing, and nothing comes down on it.
        assert!(strikes.coming(tick(2)).is_empty());
        assert!(!strikes.holds(tick(2), &is.state, || is.clone(), 23.0));
        // Nor on what hangs over the board.
        strikes.hangs = Some("moon".into());
        assert!(holds(&mut strikes, tick(4), 30.0));
        assert_eq!(strikes.coming(tick(4)), ["ford"]);
        strikes.hangs = Some("ford".into());
        let only = position(json!({"ford": ["burnt"]}));
        assert!(!strikes.holds(tick(5), &was.state, || only.clone(), 40.0));
    }

    /// The shaders have the numbers of the meshes and the clock that are said here.
    #[test]
    fn the_shaders_know_the_meshes() {
        let said = |text: &str, name: &str| -> f32 {
            let line = (text.lines())
                .find(|l| l.starts_with(&format!("const {name}: ")))
                .unwrap_or_else(|| panic!("no {name}"));
            let value = line.split(" = ").nth(1).unwrap();
            value.trim_end_matches(';').parse().unwrap()
        };
        let blast = include_str!("strike/blast.wesl");
        assert_eq!((said(blast, "MIDDLE"), said(blast, "REACH")), BALL);
        let motes = include_str!("strike/motes.wesl");
        assert_eq!(said(motes, "GLOWS"), GLOWS as f32);
        assert_eq!(
            said(motes, "STRANDS") * said(motes, "STRAND"),
            STRANDS as f32
        );
        assert_eq!(said(motes, "CRAWLS") * said(motes, "CRAWL"), CRAWLS as f32);
    }

    /// Each that is counted is told which of its kind it is, and the rest have a number of their own.
    #[test]
    fn a_piece_of_a_line_knows_which_it_is() {
        use bevy::mesh::VertexAttributeValues;
        let mesh = super::motes();
        let Some(VertexAttributeValues::Float32x2(told)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("no numbers");
        };
        let of = |kind: f32| -> Vec<f32> {
            let all = told.chunks(4).filter(|c| c.len() == 4 && c[0][0] == kind);
            all.map(|c| c[0][1]).collect()
        };
        let strands = of(2.0);
        assert_eq!(strands.len(), STRANDS as usize);
        for (n, who) in strands.iter().enumerate() {
            assert!((who * STRANDS as f32 - 0.5 - n as f32).abs() < 1e-3);
        }
        assert_eq!(of(6.0).len(), SPARKS as usize);
        assert!(of(6.0).windows(2).any(|w| w[1] < w[0]));
    }
}
