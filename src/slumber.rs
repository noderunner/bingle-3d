//! A piece that has slept under a heap of stone and is woken, for a piece whose look says `slumber` (format
//! 99): columns of black rock push up out of the ground, from its middle out (`GROWS`), and heap themselves up
//! where the piece is to stand (`HEAPS`), a light deep in the cracks between them; the heap breathes, twice,
//! slowly, the light swelling as it fills and steam going up out of the cracks as it sinks (`BREATHS`);
//! something black wells up out of the rock round it, stands up and opens its eyes (`OOZES`); then the heap
//! opens as a flower does ([`OPENS`]) and the piece is carried up through it on a seat of the same columns
//! (`RISE_AT`, for `RISE` seconds, its own `rises` clip playing), asleep; it yawns, and all there is about it
//! is drawn in to its mouth, dust, steam, sparks and at last the light itself ([`YAWNS`]); and it breathes out
//! (`WAKES`): a warm wind rolls out over the stones, which leap as it goes by, what stood round it is blown
//! flat and then bows, the light is back, and its eyes are open. Then the columns sink away from the
//! outline in, its seat the last of them (`CLOSES`), until nothing of it is left. It is told, waited for and
//! looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element` this is): a move played
//! meanwhile cuts it short, the camera is carried to it where it follows what is played, and a player who has
//! turned the pieces' motion off sees none of it.
//!
//! **All of it keeps to the area** (`plot.rs`): the columns are cut out of the area's own outline
//! ([`columns`]), and what stands and flies round the piece is within it, or over all that stands beside it.
//! Drawn by three shaders of our own: the stones and the light under them (`slumber/stones.wesl`), one mesh of
//! columns that are moved in its vertex shader and lit as anything on the table is; what wells up out of them
//! (`slumber/ooze.wesl`), whose shape is worked out in its own; and the steam, the sparks and the breath
//! (`slumber/motes.wesl`). The haze over it is air (`air.rs`).
//!
//! **Nothing in it flashes**: the light goes as it yawns, and comes back once as it breathes out.
//!
//! What is how strong when ([`Sleep`]), what each of those round it does ([`Ooze`]), and the meshes have no
//! systems in them.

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

use crate::air::{AirMaterial, Airs};
use crate::cast::{Faces, Looker};
use crate::environment::{Chosen, Environments};
use crate::masque::counted;
use crate::plot::{Plot, Plots};
use crate::sea::{CUT, Element, Rising, Shared, Swell, about_its_foot, chance, linear, smooth};
use crate::umbra::scene_material;

const STONES_SHADER: &str = "shaders/slumber_stones.wesl";
const OOZE_SHADER: &str = "shaders/slumber_ooze.wesl";
const MOTES_SHADER: &str = "shaders/slumber_motes.wesl";

/// How many eyes a look may give it.
pub const EYES: usize = 2;

// --- When ------------------------------------------------------------------------------------

/// From when until when the columns come up, and they heap themselves up (their shader's to do).
#[cfg(test)]
const GROWS: (f32, f32) = (0.15, 1.9);
#[cfg(test)]
const HEAPS: (f32, f32) = (0.9, 2.3);
/// When the heap breathes in, how long that takes, and how long it takes to breathe out again.
const BREATHS: [f32; 2] = [2.2, 3.55];
const BREATH: f32 = 0.66;
/// When the first of what stands round it wells up.
const OOZES: f32 = 2.7;
/// When the heap opens.
pub const OPENS: f32 = 4.7;
/// When the piece starts to be raised through it, and how long that takes.
pub const RISE_AT: f32 = 4.95;
pub const RISE: f32 = 1.6;
/// When it starts to draw breath, and when it lets that out, which is when it is awake.
pub const YAWNS: f32 = 7.0;
pub const WAKES: f32 = 8.8;
/// When the columns start to go.
pub const CLOSES: f32 = 11.0;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
pub const PLAYS: f32 = CLOSES + 1.6;
pub const HOLDS: f32 = CLOSES + 1.4;
pub const LENGTH: f32 = CLOSES + 2.0;

const DARK: Swell = Swell(0.0, 1.9, CLOSES - 0.2, LENGTH - 0.1);
const LIGHT_IN: Swell = Swell(0.3, 1.8, CLOSES + 0.1, CLOSES + 1.3);
const DRAWS: Swell = Swell(YAWNS + 0.1, YAWNS + 1.3, WAKES - 0.1, WAKES + 0.35);
const OUT: Swell = Swell(WAKES, WAKES + 0.42, WAKES + 0.5, WAKES + 2.2);
const AWAKE: Swell = Swell(WAKES + 0.15, WAKES + 0.75, CLOSES + 0.2, CLOSES + 1.4);
const MIST: Swell = Swell(0.6, 2.4, CLOSES, LENGTH - 0.2);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sleep {
    /// How far the room's light is let down.
    pub dark: f32,
    /// The light in the cracks.
    pub glow: f32,
    /// How full of breath the heap is.
    pub breath: f32,
    /// How hard the piece draws all there is in to its mouth.
    pub draws: f32,
    /// The light as it breathes out, and that of its eyes.
    pub out: f32,
    pub awake: f32,
    pub mist: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

/// Until when it goes on, and what is left of it, `secs` after the move was shown: cut short, it stays as
/// it was and fades.
fn then(secs: f32, cut: Option<f32>) -> (f32, f32) {
    match cut {
        Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
        None => (secs, 1.0),
    }
}

impl Sleep {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Sleep {
        let (then, left) = then(secs, cut);
        let breath: f32 = BREATHS
            .iter()
            .map(|at| Swell(*at, at + BREATH, at + BREATH, at + 2.0 * BREATH).at(then))
            .sum();
        let draws = DRAWS.at(then);
        // Dim while the heap is empty, and out as the breath is drawn; brighter as it is let go.
        let out = OUT.at(then);
        let asleep = 1.0 - smooth(OPENS, OPENS + 0.8, then);
        let stirs = 1.0 - 0.55 * asleep * (1.0 - breath);
        Sleep {
            dark: DARK.at(then) * (0.52 + 0.48 * draws) * left,
            glow: LIGHT_IN.at(then) * stirs * (1.0 - 0.94 * draws) * left,
            breath,
            draws: draws * left,
            out: out * left,
            awake: AWAKE.at(then) * left,
            mist: MIST.at(then) * (1.0 - 0.75 * draws) * left,
            left,
        }
    }
}

/// When it lets its breath out, as the shaders are told, whose clock goes on as the scene fades: what had not
/// come when that was cut short never does.
fn comes(cut: Option<f32>) -> f32 {
    const NEVER: f32 = 1e6;
    match cut {
        Some(cut) if cut < WAKES => NEVER,
        _ => WAKES,
    }
}

// --- Where -----------------------------------------------------------------------------------

/// How high its seat of columns carries it, against how tall it is. **Its `rises` clip is to stand it so much
/// higher, from its first moment until `CLOSES`, and let it down again over [`DOWN`] seconds.**
pub const LIFT: f32 = 0.12;
pub const DOWN: f32 = 1.2;

/// How high its seat carries it at a moment, against all it does.
fn lifted(secs: f32) -> f32 {
    1.0 - smooth(CLOSES, CLOSES + DOWN, secs)
}

/// How far out the columns go for a piece that reaches so far, in an area whose farthest corner is so far off.
fn spreads(reach: f32, farthest: f32) -> f32 {
    farthest.clamp(reach * 1.6, reach * 3.1)
}

/// How many stand up round it.
pub const ROUND: usize = 6;

/// One of what wells up out of the stones round it: where (x, z from the foot), how thick and how tall it
/// stands, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Spot {
    at: Vec2,
    thick: f32,
    tall: f32,
}

/// Where they stand about a piece that reaches so far and is so tall, seen from there: to its sides and
/// behind it as well, never right before it, each where its area has room for it.
fn spots(plot: &Plot, faces: Vec2, (reach, tall): (f32, f32)) -> [Spot; ROUND] {
    const WAYS: [f32; ROUND] = [0.72, -0.86, 1.62, -1.78, 2.55, -2.72];
    std::array::from_fn(|i| {
        let own = chance(601 + i as u32);
        let way = Vec2::from_angle(faces.to_angle() + WAYS[i]);
        let ends = plot.ends(way);
        let far = (ends * 0.70).clamp(reach * 1.35, reach * (1.75 + 0.45 * own));
        let at = way * far;
        // As large as the area is deep there, and none at all where it is not.
        let room = plot.depth(at).max(0.0) / (reach * 0.42);
        let size = if room < 0.4 { 0.0 } else { room.min(1.0) };
        Spot {
            at,
            thick: tall * (0.105 + 0.035 * own) * size,
            tall: tall * (0.42 + 0.18 * chance(701 + i as u32)) * size,
        }
    })
}

/// How one of them stands at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ooze {
    /// How much of it has welled up.
    pub grown: f32,
    /// How far it leans in to the piece, or (less than nought) away from it.
    pub bent: f32,
    /// How tall it stands against how it would.
    pub drawn: f32,
    /// How far its eyes are open.
    pub sees: f32,
}

impl Ooze {
    /// The `which`th, so long after the move was shown.
    pub fn at(which: usize, secs: f32) -> Ooze {
        // Not one after another round it.
        let turn = [0.0, 3.0, 4.0, 1.0, 2.0, 5.0][which % ROUND];
        let starts = OOZES + 0.24 * turn;
        let goes = CLOSES - 0.3 + 0.10 * turn;
        let drawn =
            smooth(YAWNS + 0.2, WAKES - 0.3, secs) * (1.0 - smooth(WAKES, WAKES + 0.16, secs));
        let blown = Swell(WAKES + 0.03, WAKES + 0.22, WAKES + 0.35, WAKES + 1.15).at(secs);
        let bows = smooth(WAKES + 0.75, WAKES + 1.6, secs);
        Ooze {
            grown: smooth(starts, starts + 1.5, secs) * (1.0 - smooth(goes, goes + 1.2, secs)),
            bent: 0.10 + 0.55 * drawn - 1.15 * blown + 0.95 * bows,
            drawn: 1.0 + 0.28 * drawn - 0.38 * blown - 0.30 * bows,
            sees: smooth(starts + 1.0, starts + 1.5, secs) * (1.0 - smooth(goes, goes + 0.5, secs)),
        }
    }
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Slumber {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far out the columns go, and how high its seat
    /// carries it now.
    pub size: Vec4,
    /// The clock of what moves, which stops where the scene is cut short; what is left of all of it; how full
    /// of breath the heap is; and how hard the piece draws its breath.
    pub now: Vec4,
    /// The light in the cracks, the light as it breathes out, how far its eyes are open, and when it lets its
    /// breath out.
    pub goes: Vec4,
    /// The way its mouth is from its middle (x, z).
    pub ahead: Vec4,
    /// The light in the cracks, and that of the eyes, linear.
    pub light: Vec4,
    pub gaze: Vec4,
    /// Where its mouth is from the foot, as high as its seat has it now.
    pub mouth: Vec4,
    /// Where its eyes are, the same (0 for the fourth: none).
    pub eyes: [Vec4; EYES],
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
    /// Of each that stands round it: where (x, z), how thick and how tall it is.
    pub spots: [Vec4; ROUND],
    /// And how much of it is there, how far it leans in, how it is drawn out, and how far its eyes are open.
    pub oozes: [Vec4; ROUND],
}

scene_material!(
    /// The columns', and the light under them: solid, so drawn before the rest and into the depth buffer.
    StonesMaterial,
    slumber: Slumber,
    true,
    STONES_SHADER,
    1.0,
    Some(Face::Back),
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// That of what wells up out of them, as solid.
    OozeMaterial,
    slumber: Slumber,
    true,
    OOZE_SHADER,
    2.0,
    Some(Face::Back),
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The steam's, the sparks', the breath's and the light's of its eyes.
    MotesMaterial,
    slumber: Slumber,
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

/// How far apart the columns stand, against how far the piece reaches; and the gap between two, against that.
const APART: f32 = 0.29;
const GAP: f32 = 0.085;

/// The part of a polygon on the side of the line through `at` that `off` points away from.
fn halved(polygon: &[Vec2], at: Vec2, off: Vec2) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(polygon.len() + 2);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = ((*a - at).dot(off), (b - at).dot(off));
        if da <= 0.0 {
            out.push(*a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}

/// Twice the area of a polygon, less than nought where it runs the other way round.
fn twice(polygon: &[Vec2]) -> f32 {
    let next = polygon.iter().cycle().skip(1);
    polygon.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum()
}

/// The most of a polygon that has no hollow in it. Cut by a coast, a column may have one: it would be drawn
/// over what is in that, and go past the outline there as it is made smaller for its gap.
fn hollowless(mut polygon: Vec<Vec2>) -> Vec<Vec2> {
    // Each time round it has a corner less, or is cut along a side of its own.
    for _ in 0..64 {
        let n = polygon.len();
        if n < 3 {
            break;
        }
        let turns = |i: usize| {
            let (a, b) = (polygon[(i + n - 1) % n], polygon[i]);
            let (along, on) = (b - a, polygon[(i + 1) % n] - b);
            along.perp_dot(on) / (along.length() * on.length()).max(1e-12)
        };
        // Straight on, or straight back: no corner.
        if let Some(i) = (0..n).find(|i| turns(*i).abs() < 1e-3) {
            polygon.remove(i);
            continue;
        }
        let Some(i) = (0..n).find(|i| turns(*i) < 0.0) else {
            break;
        };
        let (a, b) = (polygon[(i + n - 1) % n], polygon[i]);
        let off = (b - a).perp();
        let (one, other) = (halved(&polygon, b, off), halved(&polygon, b, -off));
        polygon = if twice(&one) > twice(&other) {
            one
        } else {
            other
        };
    }
    polygon
}

/// A column: its middle (x, z from the foot) and its outline from there, one way round.
#[derive(Debug, Clone, PartialEq)]
struct Column {
    middle: Vec2,
    corners: Vec<Vec2>,
}

/// The columns the ground breaks into, out to so far from the foot: what of the area is nearest each of a
/// field of points that is almost as regular as a honeycomb.
fn columns(plot: &Plot, reach: f32, out_to: f32) -> Vec<Column> {
    let apart = reach * APART;
    let rows = (out_to / (apart * 0.866)).ceil() as i32 + 1;
    let along = (out_to / apart).ceil() as i32 + 1;
    let mut points = Vec::new();
    for row in -rows..=rows {
        for i in -along..=along {
            let n = ((row + 512) * 1024 + i + 512) as u32;
            let by = Vec2::new(chance(2 * n) - 0.5, chance(2 * n + 1) - 0.5) * 0.52;
            let odd = 0.5 * (row & 1) as f32;
            let at = (Vec2::new(i as f32 + odd, row as f32 * 0.866) + by) * apart;
            if at.length() < out_to + apart {
                points.push(at);
            }
        }
    }
    let mut out = Vec::new();
    for p in points.iter().filter(|p| p.length() < out_to) {
        let depth = plot.depth(*p);
        if depth < -apart {
            continue;
        }
        // Well inside it none of the area's own sides is near.
        let whole = depth > apart * 1.5;
        let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let square: Vec<Vec2> = (square.iter())
            .map(|(x, y)| *p + Vec2::new(*x, *y) * apart * 1.4)
            .collect();
        let grounds = if whole {
            std::slice::from_ref(&square)
        } else {
            plot.polygons.as_slice()
        };
        for ground in grounds {
            let mut cell = ground.clone();
            for q in &points {
                if q != p && q.distance(*p) < apart * 2.6 && !cell.is_empty() {
                    cell = halved(&cell, (*p + *q) / 2.0, *q - *p);
                }
            }
            if twice(&cell) < 0.0 {
                cell.reverse();
            }
            cell.dedup_by(|a, b| a.distance(*b) < apart * 0.04);
            let cell = hollowless(cell);
            // No slivers.
            if cell.len() < 3 || twice(&cell) < 0.30 * apart * apart {
                continue;
            }
            let middle = cell.iter().sum::<Vec2>() / cell.len() as f32;
            let corners = cell.iter().map(|c| (*c - middle) * (1.0 - GAP)).collect();
            out.push(Column { middle, corners });
        }
    }
    out
}

/// Marks in the third of a corner's numbers: a column's foot, and the ground under them all.
const FOOT: f32 = 2.0;
const GROUND: f32 = 4.0;

/// All of them in one mesh, with the ground under them. A corner is where it is from its column's middle (x,
/// z) and from that one's top (y); its first texture coordinates are that middle, and its second a number of
/// the column's own (0 to 1; [`FOOT`] more at its foot, [`GROUND`] more on the ground) and how near the rim of
/// the top it is (1 there).
fn stones(columns: &[Column], (middle, half): (Vec2, Vec2), apart: f32) -> Mesh {
    let (mut at, mut turned, mut whose, mut own) = (vec![], vec![], vec![], vec![]);
    let mut face = |corners: &[(Vec3, f32, f32)], normal: Vec3, of: Vec2| {
        for i in 1..corners.len() - 1 {
            for (p, number, rim) in [corners[0], corners[i], corners[i + 1]] {
                at.push(p.to_array());
                turned.push(normal.to_array());
                whose.push(of.to_array());
                own.push([number, rim]);
            }
        }
    };
    let bevel = apart * 0.075;
    for (n, column) in columns.iter().enumerate() {
        // In so many parts that a foot's `FOOT` more is taken off again without a loss: its shader makes other
        // numbers of it.
        let number = (chance(9001 + n as u32) * 1023.0).round() / 1024.0;
        let wide = column
            .corners
            .iter()
            .map(|c| c.length())
            .fold(1e-5, f32::max);
        let slopes = Vec2::from_angle(TAU * chance(12_001 + n as u32)) * 0.09;
        let top = |c: Vec2| {
            let c = c * (1.0 - bevel / wide);
            Vec3::new(c.x, c.dot(slopes), c.y)
        };
        let side = |c: Vec2| Vec3::new(c.x, c.dot(slopes) - bevel, c.y);
        let foot = |c: Vec2| Vec3::new(c.x, 0.0, c.y);
        let count = column.corners.len();
        for i in 0..count {
            let (a, b) = (column.corners[i], column.corners[(i + 1) % count]);
            // Which way round it runs, seen from above, x to the right and z to the viewer.
            let out = Vec2::new(b.y - a.y, a.x - b.x).normalize_or(Vec2::X);
            let out = Vec3::new(out.x, 0.0, out.y);
            let wall = [
                (foot(a), number + FOOT, 0.0),
                (side(a), number, 1.0),
                (side(b), number, 1.0),
                (foot(b), number + FOOT, 0.0),
            ];
            face(&wall, out, column.middle);
            let worn = [
                (side(a), number, 1.0),
                (top(a), number, 1.0),
                (top(b), number, 1.0),
                (side(b), number, 1.0),
            ];
            face(&worn, (out + Vec3::Y).normalize(), column.middle);
            let up = Vec3::new(-slopes.x, 1.0, -slopes.y).normalize();
            let slab = [
                (Vec3::ZERO, number, 0.0),
                (top(b), number, 1.0),
                (top(a), number, 1.0),
            ];
            face(&slab, up, column.middle);
        }
    }
    let corner = |x: f32, y: f32| {
        let p = middle + half * Vec2::new(x, y);
        (Vec3::new(p.x, 0.0, p.y), GROUND, 0.0)
    };
    let ground = [
        corner(-1.0, -1.0),
        corner(-1.0, 1.0),
        corner(1.0, 1.0),
        corner(1.0, -1.0),
    ];
    face(&ground, Vec3::Y, Vec2::ZERO);
    let indices = (0..at.len() as u32).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, turned)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, whose)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, own)
    .with_inserted_indices(Indices::U32(indices))
}

/// What stands round it, in one mesh: a sheet for each, a corner of it how far round it is and how far up
/// (0 to 1), and which it is.
fn sheets() -> Mesh {
    const UP: u32 = 44;
    const ABOUT: u32 = 36;
    let (mut at, mut indices) = (vec![], vec![]);
    for which in 0..ROUND as u32 {
        let first = at.len() as u32;
        for i in 0..=UP {
            for k in 0..=ABOUT {
                at.push([k as f32 / ABOUT as f32, i as f32 / UP as f32, which as f32]);
            }
        }
        for i in 0..UP {
            for k in 0..ABOUT {
                let a = first + i * (ABOUT + 1) + k;
                let (b, c, d) = (a + 1, a + ABOUT + 1, a + ABOUT + 2);
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

// --- The scene -------------------------------------------------------------------------------

/// How many sparks there are, puffs of steam out of the cracks, streaks drawn in to its mouth, puffs of the
/// breath it lets out, puffs of dust that roll out over the stones, and lights of its eyes and its mouth.
const MOTES: [u32; 6] = [300, 90, 420, 90, 110, 3];
/// Those of them that are told which they are.
const COUNTED: [usize; 1] = [5];
/// The light in the cracks and that of the eyes where a look gives none.
const LIGHT: [f32; 3] = [1.0, 0.46, 0.10];
const GAZE: [f32; 3] = [0.98, 0.80, 0.20];
/// The light of the place it slept in, which falls on it from behind.
const COLD: [f32; 3] = [0.50, 0.68, 1.0];
/// How bright the light in the cracks is on the piece, against the environment's own light on the table; the
/// light of its breath as it is let out; and the cold one.
const LIT: f32 = 0.24;
const BRIGHT: f32 = 0.40;
const RIM: f32 = 0.46;
/// The haze: how high it stands against how tall the piece is, how thick (how much of the light through as
/// much of it as it reaches is lost, as a power of e), and its color.
const HIGH: f32 = 0.85;
const THICK: f32 = 1.9;
const HAZE: Vec3 = Vec3::new(0.0055, 0.0068, 0.0090);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Haze(Handle<AirMaterial>),
    Stones(Handle<StonesMaterial>),
    Ooze(Handle<OozeMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The light in the cracks, to the left (-1) or the right (1) before the piece, with its intensity at its
    /// brightest.
    Deep(f32, f32),
    /// The cold one behind it, and that of the breath it lets out.
    Cold(f32),
    Breath(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    stones: ResMut<'w, Assets<StonesMaterial>>,
    oozes: ResMut<'w, Assets<OozeMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// Its eyes and its mouth, from its foot as it stands there awake: the look's, or where most have them.
fn features(rising: &Rising, eyes: usize) -> ([Vec4; EYES], Vec3) {
    let mut of = [Vec4::ZERO; EYES];
    for (to, at) in of.iter_mut().zip(rising.eyes.iter().take(eyes)) {
        *to = at.extend(1.0);
    }
    let mouth = rising.eyes.get(eyes).copied();
    (
        of,
        mouth.unwrap_or(Vec3::new(0.0, rising.tall * 0.55, rising.reach * 0.4)),
    )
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
        let Element::Slumber(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        let faces = looker.faces(world);
        let (reach, tall) = (rising.reach, rising.tall);
        let out_to = spreads(reach, plot.keeps.y);
        let (eyes, mouth) = features(rising, look.eyes.len());
        let ahead = mouth.xz().normalize_or(faces.0);
        let slumber = Slumber {
            size: Vec4::new(reach, tall, out_to, 0.0),
            ahead: ahead.extend(0.0).extend(0.0),
            light: linear(look.light.unwrap_or(LIGHT)).extend(0.0),
            gaze: linear(look.gaze.unwrap_or(GAZE)).extend(0.0),
            mouth: mouth.extend(0.0),
            eyes,
            lies: plot.lies,
            keeps: plot.keeps,
            spots: spots(&plot, faces.0, (reach, tall))
                .map(|s| Vec4::new(s.at.x, s.at.y, s.thick, s.tall)),
            ..default()
        };
        commands.entity(entity).insert(faces);
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || {
            (
                Transform::default(),
                NotShadowCaster,
                NoFrustumCulling,
                Pickable::IGNORE,
            )
        };
        let (haze, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Haze"), Part::Haze(haze), air, ChildOf(entity)));
        let rock = makers.stones.add(StonesMaterial {
            slumber,
            noise: noise(),
            inside: inside(),
        });
        let broken = columns(&plot, reach, out_to);
        commands.spawn((
            Name::new("Columns of rock"),
            Part::Stones(rock.clone()),
            Mesh3d(meshes.add(stones(&broken, plot.sheet(), reach * APART))),
            MeshMaterial3d(rock),
            unseen(),
            ChildOf(entity),
        ));
        let ooze = makers.oozes.add(OozeMaterial {
            slumber,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("What wells up round it"),
            Part::Ooze(ooze.clone()),
            Mesh3d(meshes.add(sheets())),
            MeshMaterial3d(ooze),
            unseen(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            slumber,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Steam, sparks and breath"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(counted(&MOTES, &COUNTED))),
            MeshMaterial3d(motes),
            unseen(),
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
        let light = look.light.unwrap_or(LIGHT);
        for side in [-1.0, 1.0] {
            let part = Part::Deep(side, lumens * LIT);
            lamp("The light in the cracks", part, light);
        }
        lamp(
            "A cold light behind it",
            Part::Cold(lumens * RIM * 2.0),
            COLD,
        );
        lamp(
            "The light of its breath",
            Part::Breath(lumens * BRIGHT),
            light,
        );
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
        let Element::Slumber(look) = &rising.element else {
            continue;
        };
        let sleep = Sleep::at(rising.secs, rising.cut);
        let (then, left) = then(rising.secs, rising.cut);
        let foot = foot.translation();
        let (reach, tall) = (rising.reach, rising.tall);
        let up = LIFT * tall * lifted(then);
        let now = |s: &mut Slumber| {
            let (eyes, mouth) = features(rising, look.eyes.len());
            s.foot = foot.extend(rising.secs);
            s.size.w = up;
            s.now = Vec4::new(then, left, sleep.breath, sleep.draws);
            s.goes = Vec4::new(sleep.glow, sleep.out, sleep.awake, comes(rising.cut));
            s.mouth = (mouth + Vec3::Y * up).extend(0.0);
            s.eyes = eyes.map(|e| e + Vec4::Y * up);
            for (which, ooze) in s.oozes.iter_mut().enumerate() {
                let is = Ooze::at(which, then);
                *ooze = Vec4::new(is.grown * left, is.bent, is.drawn, is.sees * left);
            }
        };
        let toward = faces.0;
        let (bright, to) = match part {
            Part::Haze(h) => {
                let light = linear(look.light.unwrap_or(LIGHT));
                airs.now(h, foot, rising.secs, |air| {
                    let wide = air.fills(reach) * (1.0 - 0.35 * sleep.draws);
                    air.shape = Vec4::new(wide, wide * 0.85, 0.0, tall * HIGH);
                    air.body = HAZE.extend(THICK * sleep.mist / wide);
                    air.moves = Vec4::new(0.10 * then + 1.1 * sleep.draws, 0.0, 1.0 / wide, 0.7);
                    air.grain.y = 2.0;
                    air.lays = Vec4::new(0.9, 0.0, 0.0, 0.0);
                    let glows = 0.050 * sleep.glow + 0.10 * sleep.out;
                    air.lit(0, Vec3::Y * tall * 0.12, reach * 2.2, light * glows);
                    let breath = Vec3::new(toward.x, 0.0, toward.y) * reach + Vec3::Y * tall * 0.5;
                    air.lit(1, breath, reach * 1.6, light * 0.07 * sleep.out);
                });
                continue;
            }
            Part::Stones(h) => {
                if let Some(mut m) = makers.stones.get_mut(h) {
                    now(&mut m.slumber);
                }
                continue;
            }
            Part::Ooze(h) => {
                if let Some(mut m) = makers.oozes.get_mut(h) {
                    now(&mut m.slumber);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(h) {
                    now(&mut m.slumber);
                }
                continue;
            }
            Part::Deep(side, lumens) => {
                // Low before it, to either side, whoever looks from wherever.
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.05 + toward * 0.95) * reach.max(tall * 0.5);
                let at = Vec3::new(level.x, tall * 0.22, level.y);
                (lumens * sleep.glow, at)
            }
            Part::Cold(lumens) => {
                let aside = Vec2::new(toward.y, -toward.x);
                let level = (aside * 0.8 - toward * 1.0) * reach.max(tall * 0.5);
                let there = Swell(OPENS, RISE_AT + RISE, CLOSES, CLOSES + 1.2).at(then) * left;
                let at = Vec3::new(level.x, tall * 1.35, level.y);
                (lumens * there * (1.0 - 0.55 * sleep.draws), at)
            }
            Part::Breath(lumens) => {
                let out = Vec3::new(toward.x, 0.0, toward.y) * reach * 1.8;
                let bright = (0.30 * sleep.awake).max(sleep.out);
                (lumens * bright, out + Vec3::Y * tall * 0.9)
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct SlumberPlugin;

impl Plugin for SlumberPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                STONES_SHADER,
                include_bytes!("slumber/stones.wesl").as_slice(),
            ),
            (OOZE_SHADER, include_bytes!("slumber/ooze.wesl").as_slice()),
            (
                MOTES_SHADER,
                include_bytes!("slumber/motes.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<StonesMaterial>::default(),
            MaterialPlugin::<OozeMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    const REACH: f32 = 0.028;
    const TALL: f32 = 0.076;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// A strait, narrow behind the foot, and a bay cut into it to one side.
    fn strait() -> Plot {
        let on = [(-9, -3), (9, -3), (9, 5), (3, 5), (2, 2), (1, 5), (-9, 5)];
        Plot {
            polygons: vec![on.map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.01).into()],
            ..default()
        }
    }

    fn all() -> Vec<Column> {
        columns(&strait(), REACH, spreads(REACH, 0.1))
    }

    #[test]
    fn it_breathes_and_opens_and_yawns_and_nothing_of_it_is_left() {
        let start = Sleep::at(0.0, None);
        assert_eq!(
            start,
            Sleep {
                left: 1.0,
                ..default()
            }
        );
        // The heap is there before it breathes, and has breathed out before it opens; what is in it is up
        // before it yawns, and has done with that before the stones go.
        const { assert!(GROWS.1 < HEAPS.1 && HEAPS.0 < GROWS.1 && HEAPS.1 < BREATHS[0] + BREATH) };
        const { assert!(BREATHS[0] + 2.0 * BREATH < BREATHS[1]) };
        const { assert!(BREATHS[1] + 2.0 * BREATH < OPENS + 0.3 && OPENS < RISE_AT) };
        const { assert!(RISE_AT + RISE < YAWNS && WAKES + 1.6 < CLOSES) };
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH && CLOSES + DOWN < LENGTH) };
        // Full of breath, and dark but for that.
        let held = Sleep::at(WAKES - 0.12, None);
        assert_eq!((held.dark, held.draws, held.out), (1.0, 1.0, 0.0));
        assert!(held.glow < 0.1 && held.dark > 1.5 * Sleep::at(5.5, None).dark);
        for at in BREATHS {
            assert!(Sleep::at(at + BREATH, None).breath > 0.99);
            assert!(Sleep::at(at, None).breath < 0.01);
        }
        let end = Sleep::at(LENGTH, None);
        assert_eq!((end.dark, end.glow, end.breath), (0.0, 0.0, 0.0));
        assert_eq!((end.draws, end.out), (0.0, 0.0));
        assert_eq!((end.awake, end.mist), (0.0, 0.0));
    }

    #[test]
    fn the_scene_cut_short_fades_from_where_it_was() {
        let cut = WAKES - 0.4;
        let mut last = Sleep::at(cut, Some(cut));
        assert_eq!(last, Sleep::at(cut, None));
        for i in 1..=20 {
            let now = Sleep::at(cut + CUT * i as f32 / 20.0, Some(cut));
            assert!(now.dark <= last.dark && now.left <= last.left && now.draws <= last.draws);
            assert_eq!((now.breath, now.out), (last.breath, 0.0));
            last = now;
        }
        assert_eq!((last.dark, last.left, last.glow), (0.0, 0.0, 0.0));
        // And one that had not let its breath go never does.
        assert_eq!((comes(None), comes(Some(WAKES + 0.1))), (WAKES, WAKES));
        assert!(comes(Some(cut)) > LENGTH + CUT);
    }

    #[test]
    fn nothing_in_it_flashes() {
        for t in moments() {
            let (a, b) = (Sleep::at(t, None), Sleep::at(t + 0.01, None));
            for (was, is) in [(a.dark, b.dark), (a.glow, b.glow), (a.out, b.out)] {
                assert!((is - was).abs() < 0.06, "at {t}");
            }
            assert!((a.awake - b.awake).abs() < 0.06, "at {t}");
        }
        // The light of its breath comes up once.
        let out = |t: f32| Sleep::at(t, None).out;
        let ups = moments().filter(|t| out(*t) == 0.0 && out(t + 0.01) > 0.0);
        assert_eq!(ups.count(), 1);
    }

    #[test]
    fn its_seat_is_there_as_it_rises_and_lets_it_down_on_the_board() {
        for t in [0.0, RISE_AT, WAKES, CLOSES] {
            assert_eq!(lifted(t), 1.0, "at {t}");
        }
        assert_eq!(lifted(CLOSES + DOWN), 0.0);
        assert!(moments().all(|t| (lifted(t + 0.01) - lifted(t)).abs() < 0.02));
    }

    #[test]
    fn the_columns_are_in_the_area_and_leave_no_hole_in_it() {
        let (plot, all) = (strait(), all());
        assert!((60..700).contains(&all.len()), "{}", all.len());
        for column in &all {
            // All of one, not only its middle; and it goes the way round its walls take it to.
            for corner in &column.corners {
                assert!(plot.depth(column.middle + *corner) > -1e-4);
            }
            assert!(twice(&column.corners) > 0.0 && column.corners.len() >= 3);
        }
        // And one with a hollow in it keeps the most of itself that has none.
        let notched = [(0, 0), (4, 0), (4, 4), (2, 1), (0, 4)];
        let notched = notched.map(|(x, y)| Vec2::new(x as f32, y as f32)).to_vec();
        let whole = hollowless(notched);
        assert!(whole.len() >= 3 && (4.0..11.0).contains(&twice(&whole)));
        let square = [(0, 0), (2, 0), (4, 0), (4, 4), (0, 4)];
        let square = square.map(|(x, y)| Vec2::new(x as f32, y as f32)).to_vec();
        assert_eq!(hollowless(square).len(), 4);
        // What of the ground they stand on is not under one is the cracks between them, and slivers.
        let covered: f32 = all.iter().map(|c| twice(&c.corners) / 2.0).sum();
        let near = |c: &&Column| c.middle.length() < REACH;
        assert!(all.iter().filter(near).count() > 30);
        let area = 0.18 * 0.08 - 0.5 * 0.02 * 0.03;
        let of = covered / area;
        assert!((0.6..0.9).contains(&of), "{of}");
    }

    #[test]
    fn every_face_of_a_column_faces_out() {
        let all = all();
        let mesh = stones(&all, (Vec2::ZERO, Vec2::splat(0.1)), REACH * APART);
        let (
            Some(VertexAttributeValues::Float32x3(at)),
            Some(VertexAttributeValues::Float32x3(normals)),
            Some(VertexAttributeValues::Float32x2(own)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
            mesh.attribute(Mesh::ATTRIBUTE_UV_1),
        )
        else {
            panic!("positions, normals and whose each is");
        };
        for (t, of) in at.chunks(3).enumerate() {
            // A foot is as far down as its column is high, which is its shader's to say.
            let [a, b, c] = [0, 1, 2].map(|i| {
                let foot = (FOOT..GROUND).contains(&own[3 * t + i][0]);
                Vec3::from(of[i]) - Vec3::Y * if foot { 0.05 } else { 0.0 }
            });
            let out = (b - a).cross(c - a);
            assert!(out.dot(Vec3::from(normals[3 * t])) >= 0.0, "face {t}");
        }
        // A column is told by one number, at its foot as at its top.
        for (number, rim) in own.iter().map(|o| (o[0], o[1])) {
            assert!((0.0..=1.0).contains(&rim));
            let its = number % FOOT;
            assert_eq!((its * 1024.0).fract(), 0.0);
        }
    }

    #[test]
    fn what_wells_up_does_so_after_the_heap_and_is_gone_with_it() {
        for which in 0..ROUND {
            assert_eq!(Ooze::at(which, OOZES).grown, 0.0);
            assert_eq!(Ooze::at(which, LENGTH).grown, 0.0, "{which}");
            let sees = |t: f32| Ooze::at(which, t).sees;
            assert!(sees(OPENS + 0.7) == 1.0 && sees(OOZES + 0.9) == 0.0);
            // In to its mouth as it draws breath, away as it lets that go, and bowed to it after.
            let bent = |t: f32| Ooze::at(which, t).bent;
            assert!(bent(WAKES - 0.1) > bent(YAWNS) + 0.3);
            assert!(bent(WAKES + 0.3) < -0.2 && bent(CLOSES - 0.4) > 0.8);
            assert!(moments().all(|t| (bent(t + 0.01) - bent(t)).abs() < 0.14));
        }
        // None through the piece, nor where the area has no room for one.
        for spot in spots(&strait(), Vec2::Y, (REACH, TALL)) {
            assert!(spot.at.length() > REACH * 1.3);
            assert!(spot.thick == 0.0 || strait().depth(spot.at) > 0.0);
        }
    }

    #[test]
    fn its_shaders_have_its_numbers() {
        let stones = include_str!("slumber/stones.wesl");
        let motes = include_str!("slumber/motes.wesl");
        let two = |name: &str, (a, b): (f32, f32)| {
            format!("const {name}: vec2<f32> = vec2<f32>({a:?}, {b:?});")
        };
        let one = |name: &str, a: f32| format!("const {name}: f32 = {a:?};");
        for said in [
            two("GROWS", GROWS),
            two("HEAPS", HEAPS),
            one("OPENS", OPENS),
            one("CLOSES", CLOSES),
            one("DOWN", DOWN),
        ] {
            assert!(stones.contains(&said), "{said}");
        }
        let full = BREATHS.map(|at| ((at + BREATH) * 100.0).round() / 100.0);
        for said in [
            two("FULL", (full[0], full[1])),
            one("BREATH", BREATH),
            one("OPENS", OPENS),
            one("YAWNS", YAWNS),
            one("WAKES", WAKES),
        ] {
            assert!(motes.contains(&said), "{said}");
        }
        for shader in [stones, motes, include_str!("slumber/ooze.wesl")] {
            assert!(shader.contains(&format!("array<vec4<f32>, {ROUND}>")));
        }
    }
}
