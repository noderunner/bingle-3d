//! A piece that is born of the first slime as it awakens, for a piece whose look says `genesis` (format
//! 99): the light goes grey, as it was before there was any life to see it, and slime wells up out of the
//! ground in spots that run together (`WELLS`); great stones older than that are thrust up out of it all
//! round (`STONES_AT`), and the signs on them write themselves and burn; the piece's own stone comes up in
//! the middle (`RISE_AT`, for `RISE` seconds, its own `rises` clip playing), and round it, out of the
//! slime, swells an egg as large as the piece, with one eye in it for a heart ([`EGG`]), which opens and
//! looks about; to the beat of that heart the eye divides, and the egg with it, into two, four, eight,
//! until it is a heap of thirty-two (`DIVIDES`), each with an eye of its own. The heart stops, and all of
//! them look at whoever looks at them. Then they shut, and the heap is torn open from within
//! (`WAKES`): the piece stands there, and the cells slough off it, fall into the slime and creep away over
//! it, the first things that lived; until all of them are called back (`RETURNS`), and the slime with
//! them, and it has them in again, and nothing of it is left. It is told, waited for and looked at as a
//! piece raised out of a sea is (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it
//! short, the camera is carried to it where it follows what is played, and a player who has turned the
//! pieces' motion off sees none of it.
//!
//! **All of it keeps to the area** (`plot.rs`): the slime ends at its outline, the stones stand in it and
//! are cut off there, and no cell creeps past it.
//!
//! What stands round it is a model of the look's (`cast.rs`), moved here, for a stone has no joints. The
//! mist is a body of air (`air.rs`). The rest is drawn by four shaders of our own: the slime, a sheet
//! raised in its vertex shader (`genesis/slime.wesl`); the cells, each a ball that is flat where it is
//! pressed to another (`genesis/cells.wesl`); the signs on the stones (`genesis/signs.wesl`); and the
//! bubbles, what is thrown up and the specks that are drawn in (`genesis/motes.wesl`).
//!
//! **Nothing in it flashes**: the heart beats no more than three times in any second and its light only
//! swells with it, and the light as the heap opens comes up once. Before that all of it but the eyes sinks
//! (`HUSH`).
//!
//! What is how strong when ([`Dawn`]), where each cell is ([`Brood`]) and where each stone stands
//! ([`stone`]) have no systems in them.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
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
use crate::mire::{Place, stood};
use crate::plot::{Plot, Plots};
use crate::sea::{
    CUT, Element, Rising, Shared, Swell, about_its_foot, chance, floor_from, linear, quads, smooth,
};
use crate::umbra::scene_material;

const SLIME_SHADER: &str = "shaders/genesis_slime.wesl";
const CELLS_SHADER: &str = "shaders/genesis_cells.wesl";
const SIGNS_SHADER: &str = "shaders/genesis_signs.wesl";
const MOTES_SHADER: &str = "shaders/genesis_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// From when until when the slime wells up.
const WELLS: (f32, f32) = (0.1, 2.3);
/// When the first of the stones is thrust up, how much later the farthest is, and how long that takes; and
/// when, from then, its signs begin to write themselves.
pub const STONES_AT: f32 = 0.9;
const LATEST: f32 = 0.7;
const THRUST: f32 = 1.1;
const KINDLES: f32 = 0.8;
/// When the piece starts to be raised, and how long that takes.
pub const RISE_AT: f32 = 2.0;
pub const RISE: f32 = 2.2;
/// From when until when the egg swells up out of the slime, and when its eye opens.
pub const EGG: (f32, f32) = (2.6, 3.8);
pub const OPENS: f32 = 3.75;
/// When it divides, and all that came of it each time after; and how long each takes.
pub const DIVIDES: [f32; 5] = [4.75, 5.55, 6.2, 6.7, 7.1];
const PARTING: [f32; 5] = [0.82, 0.68, 0.54, 0.44, 0.40];
/// The heart's beats: as the egg swells, as the eye looks about, and with each division; and the last.
pub const BEATS: [f32; 9] = [2.75, 3.45, 4.1, 4.75, 5.55, 6.2, 6.7, 7.1, 7.45];
/// When all of them look at whoever looks, and when they shut and it is torn open, which is when the
/// piece is awake.
const STARES: f32 = 7.45;
pub const WAKES: f32 = 8.15;
/// When they are called back, and the slime with them.
pub const RETURNS: f32 = 11.0;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
pub const PLAYS: f32 = RETURNS + 1.6;
pub const HOLDS: f32 = RETURNS + 1.4;
pub const LENGTH: f32 = RETURNS + 2.1;

const DARK: Swell = Swell(0.0, 2.0, RETURNS + 0.4, LENGTH);
const MIST: Swell = Swell(0.4, 2.6, RETURNS + 0.2, LENGTH - 0.2);
const SIGNS: Swell = Swell(
    STONES_AT + KINDLES,
    STONES_AT + KINDLES + LATEST + 1.0,
    RETURNS,
    RETURNS + 1.1,
);
const WOMB: Swell = Swell(EGG.0, EGG.1 + 0.3, WAKES - 0.05, WAKES + 0.7);
/// The heart stops, and what light there is sinks but for that in their eyes, until it is born.
const HUSH: Swell = Swell(STARES, STARES + 0.35, WAKES - 0.02, WAKES + 0.4);
const FIRST_LIGHT: Swell = Swell(WAKES, WAKES + 0.45, RETURNS + 0.5, LENGTH - 0.2);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dawn {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How far the slime has come, and how far it has gone back.
    pub wells: f32,
    pub returns: f32,
    pub mist: f32,
    /// How bright the stones' signs burn.
    pub signs: f32,
    /// How bright it is in the egg, and in the heap it comes to be; and how hard the heart beats just now.
    pub womb: f32,
    pub heart: f32,
    /// How much of their looking is at whoever looks.
    pub stares: f32,
    /// The light the piece is first seen in.
    pub first_light: f32,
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

/// When something is that never comes.
const NEVER: f32 = 1e6;

/// When it is torn open, when all is called back, when the first stone comes and when its signs begin, as its
/// shaders are told: their clock goes on while a scene that was cut short fades, and what had not come by then
/// never does.
fn comes(cut: Option<f32>) -> [f32; 4] {
    [WAKES, RETURNS, STONES_AT, STONES_AT + KINDLES].map(|at| match cut {
        Some(cut) if cut < at => NEVER,
        _ => at,
    })
}

/// How hard the heart beats: twice each time, the second time softer.
fn heart(secs: f32) -> f32 {
    let one = |since: f32| smooth(0.0, 0.07, since) * (-(since - 0.07).max(0.0) * 7.5).exp();
    BEATS
        .iter()
        .map(|at| one(secs - at).max(0.55 * one(secs - at - 0.19)))
        .fold(0.0, f32::max)
}

impl Dawn {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Dawn {
        let (then, left) = then(secs, cut);
        let hush = HUSH.at(then);
        Dawn {
            dark: DARK.at(then) * (0.84 + 0.13 * hush) * left,
            wells: ((then - WELLS.0) / (WELLS.1 - WELLS.0)).clamp(0.0, 1.0),
            returns: smooth(RETURNS, LENGTH - 0.15, then),
            mist: MIST.at(then) * left,
            signs: SIGNS.at(then) * (1.0 - 0.65 * hush) * left,
            womb: WOMB.at(then) * (1.0 - 0.85 * hush) * left,
            heart: heart(then) * left,
            stares: smooth(STARES - 0.35, STARES, then) * (1.0 - smooth(WAKES, WAKES + 0.6, then)),
            first_light: FIRST_LIGHT.at(then) * left,
            left,
        }
    }
}

// --- The brood -------------------------------------------------------------------------------

/// How many cells it comes to: twice as many each time it divides.
pub const CELLS: usize = 1 << DIVIDES.len();

/// How large the egg is against how tall the piece is (its radius), and how much larger all of it is each
/// time it has divided.
const EGG_SIZE: f32 = 0.315;
const GROWS: f32 = 1.030;
/// The heap the cells are pressed into: half how wide it is and half how high, against how tall the piece
/// is.
const HEAP: Vec2 = Vec2::new(0.36, 0.47);
/// How long a cell that has sloughed off takes to come down on the slime, and how flat it lies there.
const FALLS: f32 = 0.55;
const FLAT: f32 = 0.62;

/// One cell.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cell {
    /// Where its middle is, from the piece's foot, and how far it reaches from there: nothing for one that is
    /// not there.
    pub at: Vec3,
    pub reach: f32,
    /// The way it is about to divide, and how far that has come (0 to 1).
    pub way: Vec3,
    pub parts: f32,
    /// Where its eye is, from its middle, and how far open.
    pub eye: Vec3,
    pub open: f32,
    /// How flat it lies: 1 for a ball.
    pub flat: f32,
    /// How far it has gone back into what it came of.
    pub gone: f32,
}

/// Where the cells of an egg go each time it divides, and where each creeps to at the last: worked out once,
/// as the scene begins.
#[derive(Component, Debug, Clone)]
pub struct Brood {
    tall: f32,
    /// Where each is once it has divided so often.
    heaps: [[Vec3; CELLS]; DIVIDES.len() + 1],
    /// How long after the heap opens each sloughs off, which way it goes from the piece (level, 1 long), and
    /// how far off it comes down and creeps.
    leaves: [(f32, Vec2, f32, f32); CELLS],
}

/// How far a cell reaches once the egg has divided so often.
fn sized(tall: f32, divided: usize) -> f32 {
    let n = divided as i32;
    tall * EGG_SIZE * GROWS.powi(n) * 2f32.powf(-n as f32 / 3.0)
}

impl Brood {
    /// Of a piece that reaches so far and is so tall, seen from `toward` (level, 1 long), on this ground.
    pub fn new((reach, tall): (f32, f32), toward: Vec2, plot: &Plot) -> Brood {
        let mut heaps = [[Vec3::ZERO; CELLS]; DIVIDES.len() + 1];
        heaps[0][0] = Vec3::Y * sized(tall, 0) * 0.93;
        let aside = Vec3::new(toward.y, 0.0, -toward.x);
        let ahead = Vec3::new(toward.x, 0.0, toward.y);
        for divided in 1..heaps.len() {
            let many = 1 << divided;
            let r = sized(tall, divided);
            let mut at = heaps[divided - 1];
            for i in 0..many / 2 {
                // First side by side for whoever looks, then one over another, then one behind another, each
                // a little aslant.
                let way = match divided {
                    1 => aside + Vec3::Y * 0.22,
                    2 => Vec3::Y + aside * if i == 0 { 0.35 } else { -0.30 } + ahead * 0.2,
                    3 => ahead + aside * (chance(91_001 + i as u32) - 0.5),
                    _ => Vec3::from([0, 1, 2].map(|k| chance(91_100 + 97 * i as u32 + k) - 0.5)),
                };
                let way = way.normalize_or(Vec3::Y) * r * 0.62;
                at[i + many / 2] = at[i] + way;
                at[i] -= way;
            }
            pressed(&mut at[..many], r, tall);
            heaps[divided] = at;
        }
        let whole = heaps[DIVIDES.len()];
        let r = sized(tall, DIVIDES.len());
        let top = whole.iter().map(|p| p.y).fold(0.0, f32::max);
        let mut leaves = [(0.0, Vec2::X, 0.0, 0.0); CELLS];
        for (i, one) in leaves.iter_mut().enumerate() {
            let n = 92_000 + 7 * i as u32;
            // Those over its middle go any way; and none stays long before it.
            let any = Vec2::from_angle(i as f32 * 2.399_963);
            let mut way = (whole[i].xz() / (reach * 0.5) + any * 0.35).normalize_or(any);
            let before = way.dot(toward);
            if before > 0.80 {
                let side = if way.perp_dot(toward) > 0.0 {
                    -1.0
                } else {
                    1.0
                };
                way = Vec2::from_angle(side * 0.65).rotate(way);
            }
            let room = (plot.ends(way) - r * 1.25).max(0.0);
            let lands = (reach * (1.12 + 0.55 * chance(n))).min(room * 0.86);
            let creeps = (lands + reach * (0.5 + 1.3 * chance(n + 1))).min(room);
            // From the crown down.
            let late = 0.05 + 0.50 * (1.0 - whole[i].y / top) + 0.16 * chance(n + 2);
            *one = (late, way, lands, creeps);
        }
        Brood {
            tall,
            heaps,
            leaves,
        }
    }

    /// Where the `i`th is while they are together, `secs` after the move was shown; how far it reaches, how
    /// often it has divided, and how long ago it last did.
    fn heaped(&self, i: usize, secs: f32) -> (Vec3, f32, usize, f32) {
        let mut at = self.heaps[0][0];
        let mut reach = sized(self.tall, 0);
        let (mut often, mut since) = (0, f32::MAX);
        for (k, begins) in DIVIDES.iter().enumerate() {
            if secs < *begins {
                break;
            }
            let x = (secs - begins) / PARTING[k];
            // Its own of this time: one of the two that came of the one before.
            let there = self.heaps[k + 1][i % (2 << k)];
            // Slowly, then all at once, a little too far, and back.
            let gone = smooth(0.0, 1.0, x) + 0.10 * (-1.6 * x).exp() * (4.2 * x).sin() * x.min(1.0);
            at = at.lerp(there, gone);
            reach += (sized(self.tall, k + 1) - reach) * smooth(0.0, 1.0, x);
            (often, since) = (k + 1, secs - begins);
        }
        (at, reach, often, since)
    }

    /// Each of them, `secs` after the move was shown.
    pub fn at(&self, secs: f32) -> [Cell; CELLS] {
        let often = DIVIDES.iter().filter(|at| secs >= **at).count();
        let mut out = [Cell::default(); CELLS];
        if secs < EGG.0 {
            return out;
        }
        for (i, cell) in out.iter_mut().enumerate().take(1 << often) {
            let (at, reach, _, since) = self.heaped(i, secs);
            *cell = Cell {
                at,
                reach,
                flat: 1.0,
                ..default()
            };
            // The next time: its eye divides before it does.
            if let Some(next) = DIVIDES.get(often) {
                let other = self.heaps[often + 1][i + (1 << often)];
                cell.way = (other - self.heaps[often + 1][i]).normalize_or(Vec3::Y);
                let takes = PARTING[often] * 0.75;
                cell.parts = smooth(next - takes, *next, secs);
            }
            // And the last: it was a half of that eye.
            if often > 0 {
                let half = 1 << (often - 1);
                let of = &self.heaps[often];
                let apart = (of[i % half + half] - of[i % half]).normalize_or(Vec3::Y);
                let side = if i >= half { 1.0 } else { -1.0 };
                let left = 1.0 - smooth(0.0, 0.8, since / PARTING[often - 1]);
                cell.eye = apart * side * PARTED * sized(self.tall, often - 1) * left;
            }
            let blinks = smooth(0.0, 0.10, secs - OPENS - 0.62)
                * (1.0 - smooth(0.10, 0.24, secs - OPENS - 0.62));
            cell.open = smooth(OPENS, OPENS + 0.28, secs) * (1.0 - blinks);
        }
        // Up out of the slime at first.
        if secs < EGG.1 + 1.0 {
            let up = smooth(EGG.0, EGG.1, secs);
            let r = out[0].reach;
            out[0].reach = r * (0.30 + 0.70 * up);
            out[0].at.y = (out[0].at.y + r) * up - out[0].reach - 0.02 * r * (1.0 - up);
        }
        if secs >= WAKES - 0.2 {
            for (i, cell) in out.iter_mut().enumerate() {
                self.slough(i, secs, cell);
            }
        }
        out
    }

    /// What becomes of the `i`th once the heap is torn open.
    fn slough(&self, i: usize, secs: f32, cell: &mut Cell) {
        let (late, way, lands, creeps) = self.leaves[i];
        cell.open = 1.0 - smooth(WAKES - 0.14, WAKES - 0.02, secs);
        let since = secs - WAKES;
        if since <= 0.0 {
            return;
        }
        let from = cell.at;
        let r = cell.reach;
        let out = from.xz().length();
        // Pushed out by what swells within, the more the nearer its middle.
        let swells =
            smooth(0.0, 0.42, since) * (self.tall * 0.10 + (self.tall * 0.20 - out).max(0.0));
        let since = since - late;
        let falls = (since / FALLS).clamp(0.0, 1.0);
        // Then off, and down: it slides at first, and lets go.
        let gone = smooth(0.0, 1.0, falls) * 0.65 + falls * 0.35;
        let lies = r * FLAT * 0.80;
        let start = out + swells;
        let mut far = start + (lands - start) * gone;
        let hop = self.tall * 0.05 * (falls * std::f32::consts::PI).sin();
        let high = lies + (from.y + swells * 0.35 - lies) * (1.0 - falls * falls) + hop;
        // It lands, and quakes.
        let after = (since - FALLS).max(0.0);
        let quakes = (-5.0 * after).exp() * (15.0 * after).cos();
        let landed = smooth(0.85, 1.0, falls);
        cell.flat = 1.0 + (FLAT - 1.0) * landed * (1.0 + 0.38 * quakes * smooth(0.0, 0.05, after));
        // And it creeps away, in pulls.
        let own = chance(93_000 + i as u32);
        let creeping = (secs.min(RETURNS) - WAKES - late - FALLS - 0.25).max(0.0);
        let pulls = creeping - 0.11 * (creeping * 6.0 + own * 6.0).sin() * creeping.min(1.0);
        far += (creeps - lands) * (1.0 - (-0.85 * pulls.max(0.0)).exp());
        let winds = 0.30 * (own - 0.5) * creeping.min(1.0) * (creeping * 1.7 + own * 9.0).sin();
        cell.open = smooth(0.35, 0.75, after + 0.3 * own) * landed;
        // Called back.
        let calls = ((secs - RETURNS - 0.30 * (1.0 - far / self.tall).clamp(0.0, 1.0)) / 1.25)
            .clamp(0.0, 1.0);
        let back = calls * calls * calls;
        far *= 1.0 - 0.82 * back;
        cell.gone = smooth(0.45, 0.98, calls);
        cell.reach = r * (1.0 - 0.55 * cell.gone);
        let level = Vec2::from_angle(winds).rotate(way) * far;
        // From where it was over the middle to its own way out.
        let level = from
            .xz()
            .normalize_or(way)
            .lerp(way, smooth(0.0, 0.5, falls))
            .normalize_or(way)
            * far
            * (1.0 - landed)
            + level * landed;
        cell.at = Vec3::new(level.x, high - cell.gone * r * 1.3, level.y);
        cell.parts = 0.0;
        cell.eye = Vec3::Y * r * 0.18 * landed;
    }
}

/// How far from its cell's middle each half of an eye is as that divides, against how far the cell reaches.
const PARTED: f32 = 0.46;

/// Presses cells that reach so far into a heap for a piece so tall: none more into another than flesh gives,
/// none under the slime.
fn pressed(at: &mut [Vec3], r: f32, tall: f32) {
    let middle = Vec3::Y * HEAP.y * tall;
    let half = Vec3::new(HEAP.x, HEAP.y, HEAP.x) * tall;
    let apart = r * 1.52;
    for _ in 0..120 {
        for i in 0..at.len() {
            for j in 0..i {
                let gap = at[i] - at[j];
                let far = gap.length();
                if far < apart {
                    let by = gap / far.max(1e-6) * (apart - far) * 0.35;
                    at[i] += by;
                    at[j] -= by;
                }
            }
        }
        for p in at.iter_mut() {
            // Drawn in where it is past the heap's edge, and always a little.
            let off = (*p - middle) / (half - r * 0.85).max(Vec3::splat(r * 0.25));
            let past = off.length();
            *p = middle + (*p - middle) * (1.0 - 0.008 - 0.14 * (past - 1.0).clamp(0.0, 1.0));
            p.y = p.y.max(r * 0.80);
        }
    }
}

// --- What stands round it --------------------------------------------------------------------

/// The most stones there are.
pub const MOST: usize = 7;

/// Where each stands, as `mire.rs`'s trees: how far round from straight behind the piece (degrees), how far
/// off in reaches of the piece's, and how tall against it.
const STANDS: [(f32, f32, f32); MOST] = [
    (-27.0, 2.45, 0.98),
    (34.0, 2.60, 0.84),
    (-71.0, 2.30, 0.76),
    (80.0, 2.35, 0.92),
    (-113.0, 2.35, 0.56),
    (116.0, 2.50, 0.62),
    (3.0, 3.9, 1.12),
];
/// How far each leans from upright, back and to its side (radians).
const LEANS: [(f32, f32); MOST] = [
    (-0.13, 0.10),
    (-0.09, -0.16),
    (-0.22, 0.07),
    (-0.12, 0.13),
    (-0.38, -0.12),
    (-0.30, 0.20),
    (-0.05, -0.07),
];

/// Where a stone is, `secs` after the move was shown, for one that stands there: its foot from the piece's,
/// and how it is turned. Under the ground before it comes and once it has gone.
fn stone(which: usize, place: &Place, secs: f32) -> Transform {
    let since = secs - STONES_AT - place.late;
    // Thrust up in two pushes, over its place and down again.
    let up = 0.52 * smooth(0.0, THRUST * 0.42, since) + 0.51 * smooth(THRUST * 0.5, THRUST, since)
        - 0.03 * smooth(THRUST, THRUST + 0.35, since);
    let sinks = ((secs - RETURNS - 0.35 * place.late) / 1.25).clamp(0.0, 1.0);
    let up = up - 1.08 * sinks * sinks;
    let (back, aside) = LEANS[which];
    // It comes up straighter than it stands, is jolted as the heap is torn open, and leans over as it sinks.
    let settles = smooth(THRUST * 0.6, THRUST + 0.5, since);
    let torn = secs - WAKES;
    let jolt = if torn > 0.0 {
        0.05 * (-3.2 * torn).exp() * (17.0 * torn).sin()
    } else {
        0.0
    };
    let lean = settles * 0.75 + 0.25 + 0.7 * sinks;
    let turned = Quat::from_rotation_y(place.yaw)
        * Quat::from_rotation_x(-back * lean + jolt)
        * Quat::from_rotation_z(aside * lean);
    Transform::from_xyz(place.at.x, -place.tall * 1.06 * (1.0 - up), place.at.y)
        .with_rotation(turned)
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Genesis {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, when it is torn open, and when all is called back.
    pub size: Vec4,
    /// How far the slime has come and how far it has gone back, how hard the heart beats, and what is left
    /// of all of it.
    pub comes: Vec4,
    /// How bright the signs burn, how bright it is in the egg, how much they look at whoever looks, and the
    /// light the piece is first seen in.
    pub burns: Vec4,
    /// The colors of its flesh, of its eyes and the signs, and of the slime, linear.
    pub flesh: Vec4,
    pub glow: Vec4,
    pub slime: Vec4,
    /// Which way the piece is looked at from (x, z), and when the first stone comes and its signs begin.
    pub faces: Vec4,
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
    /// The stones: where the foot of each is from the piece's, and how tall it is (0 for none); how it is
    /// turned; and how much later than the first it comes (x), its own number (y), and how long ago one of
    /// the last beats of the heart was (z; the beats are no stone's, but there is room here).
    pub stones: [Vec4; MOST],
    pub turns: [Vec4; MOST],
    pub lates: [Vec4; MOST],
    /// The cells: where the middle of each is, and how far it reaches (0 for none).
    pub cells: [Vec4; CELLS],
    /// Which way it is about to divide, and how far that has come.
    pub ways: [Vec4; CELLS],
    /// Where its eye is from its middle, and how far open.
    pub eyes: [Vec4; CELLS],
    /// How flat it lies, and how far it has gone back.
    pub states: [Vec4; CELLS],
}

scene_material!(
    /// The slime's: solid, so drawn first of them all and into the depth buffer.
    SlimeMaterial,
    genesis: Genesis,
    true,
    SLIME_SHADER,
    1.0,
    None,
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The cells': solid, whichever of them lies before another.
    CellsMaterial,
    genesis: Genesis,
    true,
    CELLS_SHADER,
    1.5,
    None,
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The signs' on the stones.
    SignsMaterial,
    genesis: Genesis,
    true,
    SIGNS_SHADER,
    2.5,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The bubbles', the drops' and the specks'.
    MotesMaterial,
    genesis: Genesis,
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

/// How many rings the slime's sheet has, and how many points round each.
const RINGS: u32 = 120;
const ROUND: u32 = 180;

/// The slime: a sheet round what rises, out to the farthest corner of its area, its rings the closer the
/// nearer to it.
fn sheet(farthest: f32) -> Mesh {
    let (mut at, mut indices) = (vec![], vec![]);
    for ring in 0..=RINGS {
        let k = ring as f32 / RINGS as f32;
        for i in 0..=ROUND {
            let way = Vec2::from_angle(TAU * i as f32 / ROUND as f32);
            let p = way * farthest * (0.55 * k + 0.45 * k * k);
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

/// So many balls that reach 1, each corner told which it is of: the first, which is the egg, of more
/// corners than the rest.
fn balls() -> Mesh {
    let (mut at, mut which, mut indices) = (vec![], vec![], vec![]);
    for i in 0..CELLS {
        let fine = match i {
            0 => 24,
            1..4 => 16,
            _ => 10,
        };
        let ball = Sphere::new(1.0)
            .mesh()
            .ico(fine)
            .expect("a ball of so few corners");
        let first = at.len() as u32;
        if let Some(VertexAttributeValues::Float32x3(corners)) =
            ball.attribute(Mesh::ATTRIBUTE_POSITION)
        {
            at.extend(corners.iter().copied());
            which.extend(corners.iter().map(|_| [i as f32, 0.0]));
        }
        let corners = ball.indices().into_iter().flat_map(|i| i.iter());
        indices.extend(corners.map(|c| first + c as u32));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, which)
    .with_inserted_indices(Indices::U32(indices))
}

/// A stone's two faces, as its model is made: how high on it, and there half how wide the face is and how
/// far before the stone's middle, all against how tall it is.
pub const FACE: [(f32, f32, f32); 5] = [
    (0.10, 0.185, 0.0640),
    (0.40, 0.178, 0.0600),
    (0.70, 0.160, 0.0555),
    (0.86, 0.118, 0.0515),
    (0.965, 0.055, 0.0470),
];

/// The faces of all the stones, in one mesh: each corner where it is on its stone (which is 1 tall, its front
/// its -z), which stone it is of, and which face (0 the front, 1 the back).
fn faces() -> Mesh {
    let (mut at, mut of, mut on, mut indices) = (vec![], vec![], vec![], vec![]);
    for which in 0..MOST {
        for (face, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let first = at.len() as u32;
            for (high, wide, out) in FACE {
                for across in [-1.0f32, 1.0] {
                    at.push([across * wide, high, side * out]);
                    of.push([which as f32, face as f32]);
                    // Read the right way round from either side.
                    on.push([across * wide * -side, high]);
                }
            }
            for k in 0..FACE.len() as u32 - 1 {
                let a = first + 2 * k;
                indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, of)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, on)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

/// How many bubbles there are in the slime, gobs of it thrown up, and specks that rise and are drawn in.
const MOTES: [u32; 3] = [90, 900, 420];

// --- The scene -------------------------------------------------------------------------------

/// The colors where a look gives none.
const FLESH: [f32; 3] = [0.86, 0.46, 0.56];
const GLOW: [f32; 3] = [0.80, 0.98, 0.36];
const SLIME: [f32; 3] = [0.27, 0.35, 0.24];
/// How bright the light in the egg, that of the signs and the first light are on the piece, against the
/// environment's own light on the table.
const WARMS: f32 = 0.55;
const SIGNLIT: f32 = 0.34;
const DAWNS: f32 = 1.25;
/// The mist: how high it stands against how tall the piece is, how thick (as `gateway.rs`), and its color.
const HIGH: f32 = 1.05;
const THICK: f32 = 3.0;
const HAZE: Vec3 = Vec3::new(0.0085, 0.0105, 0.0080);
/// How bright the inside is of a stone cut off at the board's border.
const CUT_LIGHT: Vec3 = Vec3::new(0.006, 0.008, 0.007);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Slime(Handle<SlimeMaterial>),
    Cells(Handle<CellsMaterial>),
    Signs(Handle<SignsMaterial>),
    Motes(Handle<MotesMaterial>),
    Mist(Handle<AirMaterial>),
    /// One of the stones, which it is, how large its model is drawn, and whether it has begun its clip.
    Stone(usize, Place, f32, bool),
    /// The light in the egg, with its intensity at its brightest.
    Womb(f32),
    /// The signs', to the left (-1) or the right (1) behind the piece.
    Burns(f32, f32),
    /// The first light, before the piece and over it.
    Dawn(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    slimes: ResMut<'w, Assets<SlimeMaterial>>,
    cells: ResMut<'w, Assets<CellsMaterial>>,
    signs: ResMut<'w, Assets<SignsMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
    cutter: Cutter<'w>,
}

/// Gives the scene that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (floor, cast): (Res<BoardFloor>, Res<Cast>),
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
        let Element::Genesis(look) = &rising.element else {
            continue;
        };
        let border = floor_from(floor.0, rising.on_table(foot.translation).xz());
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        let faces_to = looker.faces(world);
        let toward = faces_to.0;
        let (reach, tall) = (rising.reach, rising.tall);
        let model = look.stones.as_ref().and_then(|asked| cast.of(asked));
        let stand = match model {
            Some(model) if model.tall > 0.0 => {
                let foot = foot.translation;
                let others: Vec<Vec2> = pieces
                    .iter()
                    .map(|at| (at.translation - foot).xz() * rising.view.scale)
                    // Not itself.
                    .filter(|p| p.length() > reach * 0.2)
                    .collect();
                stood((&STANDS, LATEST), (reach, tall), toward, &plot, &others)
            }
            _ => Vec::new(),
        };
        let mut lates = [Vec4::ZERO; MOST];
        for (i, (one, place)) in lates.iter_mut().zip(&stand).enumerate() {
            *one = Vec4::new(place.late, chance(94_000 + i as u32), 0.0, 0.0);
        }
        commands.entity(entity).insert((
            faces_to,
            Brood::new((reach, tall), toward, &plot),
            Stones(stand.clone()),
        ));
        let genesis = Genesis {
            size: Vec4::new(reach, tall, WAKES, RETURNS),
            flesh: linear(look.flesh.unwrap_or(FLESH)).extend(0.0),
            glow: linear(look.glow.unwrap_or(GLOW)).extend(0.0),
            slime: linear(look.slime.unwrap_or(SLIME)).extend(0.0),
            faces: Vec4::new(toward.x, toward.y, STONES_AT, STONES_AT + KINDLES),
            lies: plot.lies,
            keeps: plot.keeps,
            lates,
            ..default()
        };
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (mist, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Mist"), Part::Mist(mist), air, ChildOf(entity)));
        let slime = makers.slimes.add(SlimeMaterial {
            genesis,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The first slime"),
            Part::Slime(slime.clone()),
            Mesh3d(meshes.add(sheet(plot.keeps.y))),
            MeshMaterial3d(slime),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let cells = makers.cells.add(CellsMaterial {
            genesis,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The egg and what comes of it"),
            Part::Cells(cells.clone()),
            Mesh3d(meshes.add(balls())),
            MeshMaterial3d(cells),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            genesis,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Bubbles, drops and specks"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(quads(&MOTES))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        if let Some(model) = model.filter(|_| !stand.is_empty()) {
            let signs = makers.signs.add(SignsMaterial {
                genesis,
                noise: noise(),
                inside: inside(),
            });
            commands.spawn((
                Name::new("The signs on the stones"),
                Part::Signs(signs.clone()),
                Mesh3d(meshes.add(faces())),
                MeshMaterial3d(signs),
                Transform::default(),
                unseen(),
                ChildOf(entity),
            ));
            let cut = Cut::at(border, CUT_LIGHT).within(&plot);
            for (i, place) in stand.iter().enumerate() {
                model.spawn_cut(
                    &mut commands,
                    &mut makers.cutter,
                    &cut,
                    "One of the stones",
                    Part::Stone(i, *place, place.tall / model.tall, false),
                    hidden(place),
                    entity,
                );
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
        let mut lamp = |name: &'static str, part: Part, color: [f32; 3], range: f32| {
            commands.spawn((
                Name::new(name),
                part,
                PointLight {
                    color: Color::srgb(color[0], color[1], color[2]),
                    intensity: 0.0,
                    range: away * range,
                    ..default()
                },
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        };
        let (flesh, glow) = (look.flesh.unwrap_or(FLESH), look.glow.unwrap_or(GLOW));
        lamp(
            "The light in the egg",
            Part::Womb(lumens * WARMS),
            flesh,
            4.0,
        );
        for side in [-1.0, 1.0] {
            let part = Part::Burns(side, lumens * SIGNLIT);
            lamp("The light of the signs", part, glow, 5.0);
        }
        lamp(
            "The first light",
            Part::Dawn(lumens * DAWNS * 2.0),
            [1.0, 0.93, 0.80],
            6.0,
        );
    }
}

/// Where the stones of a scene stand.
#[derive(Component, Debug, Clone)]
struct Stones(Vec<Place>);

/// A stone where it is not seen: under the board, and all but nothing.
fn hidden(place: &Place) -> Transform {
    Transform::from_xyz(place.at.x, -0.004, place.at.y).with_scale(Vec3::splat(UNSEEN))
}

/// Draws the scene round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces, &Brood, &Stones)>,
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
        let Ok((rising, foot, faces, brood, stones)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Genesis(look) = &rising.element else {
            continue;
        };
        let dawn = Dawn::at(rising.secs, rising.cut);
        let (then, left) = then(rising.secs, rising.cut);
        let foot = foot.translation();
        let toward = faces.0;
        let (reach, tall) = (rising.reach, rising.tall);
        let now = |g: &mut Genesis| {
            g.foot = foot.extend(rising.secs);
            g.comes = Vec4::new(dawn.wells, dawn.returns, dawn.heart, left);
            g.burns = Vec4::new(dawn.signs, dawn.womb, dawn.stares, dawn.first_light);
            [g.size.z, g.size.w, g.faces.z, g.faces.w] = comes(rising.cut);
            for (i, cell) in brood.at(then).into_iter().enumerate() {
                let beats = 1.0 + 0.022 * dawn.heart;
                g.cells[i] = cell.at.extend(cell.reach * beats * left);
                g.ways[i] = cell.way.extend(cell.parts);
                g.eyes[i] = cell.eye.extend(cell.open);
                g.states[i] = Vec4::new(cell.flat, cell.gone, chance(95_000 + i as u32), 0.0);
            }
            for (late, beat) in g.lates.iter_mut().zip(BEATS.iter().rev()) {
                late.z = then - beat;
            }
            for (i, place) in stones.0.iter().enumerate() {
                let is = stone(i, place, then);
                let sinks = place.tall * 1.1 * (1.0 - left);
                g.stones[i] = (is.translation - Vec3::Y * sinks).extend(place.tall);
                g.turns[i] = Vec4::from(is.rotation);
            }
        };
        let (bright, to) = match &mut *part {
            Part::Slime(h) => {
                if let Some(mut m) = makers.slimes.get_mut(&*h) {
                    now(&mut m.genesis);
                }
                continue;
            }
            Part::Cells(h) => {
                if let Some(mut m) = makers.cells.get_mut(&*h) {
                    now(&mut m.genesis);
                }
                continue;
            }
            Part::Signs(h) => {
                if let Some(mut m) = makers.signs.get_mut(&*h) {
                    now(&mut m.genesis);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(&*h) {
                    now(&mut m.genesis);
                }
                continue;
            }
            Part::Mist(h) => {
                airs.now(h, foot, rising.secs, |air| {
                    let wide = air.fills(reach);
                    air.shape = Vec4::new(wide, wide * 0.85, 0.0, tall * HIGH);
                    air.body = HAZE.extend(THICK * dawn.mist / wide);
                    air.moves = Vec4::new(
                        0.07 * rising.secs,
                        0.05 * tall * rising.secs,
                        1.0 / wide,
                        0.80,
                    );
                    air.grain.y = 1.3;
                    air.lays = Vec4::new(0.80, 0.30, 0.0, 0.5);
                    let warm = linear(look.flesh.unwrap_or(FLESH));
                    let warm =
                        warm * (dawn.womb * (0.075 + 0.075 * dawn.heart) + 0.06 * dawn.first_light);
                    air.lit(0, Vec3::Y * tall * 0.35, reach * 1.7, warm);
                    let green = linear(look.glow.unwrap_or(GLOW)) * dawn.signs * 0.045;
                    let behind = -Vec3::new(toward.x, 0.0, toward.y) * reach * 1.9;
                    air.lit(1, behind + Vec3::Y * tall * 0.4, reach * 2.6, green);
                });
                continue;
            }
            Part::Stone(which, place, size, begun) => {
                let model = look.stones.as_ref().and_then(|asked| cast.of(asked));
                let since = rising.secs - STONES_AT;
                let there = model.is_some_and(|model| {
                    model.plays(&mut commands, clips.as_deref(), entity, begun, since)
                });
                *at = if there {
                    let mut is = stone(*which, place, then).with_scale(Vec3::splat(*size));
                    is.translation.y -= place.tall * 1.1 * (1.0 - left);
                    is
                } else {
                    hidden(place)
                };
                continue;
            }
            Part::Womb(lumens) => {
                let out = Vec3::new(toward.x, 0.0, toward.y) * reach * 1.5;
                let bright = dawn.womb * (0.55 + 0.45 * dawn.heart);
                (*lumens * bright, out + Vec3::Y * tall * 0.30)
            }
            Part::Burns(side, lumens) => {
                // Behind its shoulders, whoever looks from wherever: it is drawn by its edges.
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.35 - toward * 0.9) * reach.max(tall * 0.45);
                let flares = 1.0 + 0.6 * dawn.first_light;
                (
                    *lumens * dawn.signs * flares,
                    Vec3::new(level.x, tall * 0.7, level.y),
                )
            }
            Part::Dawn(lumens) => {
                let aside = Vec2::new(toward.y, -toward.x) * 0.55;
                let level = (toward + aside) * reach.max(tall * 0.6) * 1.25;
                (
                    *lumens * dawn.first_light,
                    Vec3::new(level.x, tall * 1.35, level.y),
                )
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct GenesisPlugin;

impl Plugin for GenesisPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                SLIME_SHADER,
                include_bytes!("genesis/slime.wesl").as_slice(),
            ),
            (
                CELLS_SHADER,
                include_bytes!("genesis/cells.wesl").as_slice(),
            ),
            (
                SIGNS_SHADER,
                include_bytes!("genesis/signs.wesl").as_slice(),
            ),
            (
                MOTES_SHADER,
                include_bytes!("genesis/motes.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<SlimeMaterial>::default(),
            MaterialPlugin::<CellsMaterial>::default(),
            MaterialPlugin::<SignsMaterial>::default(),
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

    /// Of a piece 80 mm tall, on ground with room for it, seen from the front.
    fn brood() -> Brood {
        Brood::new((0.032, 0.08), Vec2::Y, &round(0.3))
    }

    /// An area that is round and reaches so far from the piece.
    fn round(far: f32) -> Plot {
        let corners = (0..48).map(|i| Vec2::from_angle(TAU * i as f32 / 48.0) * far);
        Plot {
            polygons: vec![corners.collect()],
            ..default()
        }
    }

    #[test]
    fn each_thing_comes_after_what_it_comes_of_and_nothing_of_it_is_left() {
        let start = Dawn::at(0.0, None);
        assert_eq!(
            start,
            Dawn {
                left: 1.0,
                ..default()
            }
        );
        // The stones stand and the piece's own is up before the egg looks; that divides once it has.
        const { assert!(STONES_AT + LATEST + THRUST < EGG.1 && EGG.0 < EGG.1 && EGG.1 < DIVIDES[0]) };
        const { assert!(RISE_AT < EGG.0 && RISE_AT + RISE < DIVIDES[0]) };
        const { assert!(DIVIDES[4] + PARTING[4] <= STARES + 0.06 && STARES < WAKES) };
        const { assert!(WAKES < RETURNS && RETURNS < HOLDS && HOLDS < PLAYS && PLAYS < LENGTH) };
        // Each time it divides the heart beats.
        assert!(DIVIDES.iter().all(|at| BEATS.contains(at)));
        let whole = Dawn::at(STARES - 0.02, None);
        assert_eq!((whole.wells, whole.returns, whole.womb), (1.0, 0.0, 1.0));
        // As they look, what light there is sinks.
        let hush = Dawn::at(WAKES - 0.1, None);
        assert!(hush.womb < 0.2 && hush.signs < 0.4 && hush.stares == 1.0 && hush.heart < 0.05);
        assert!(hush.dark > whole.dark);
        let end = Dawn::at(LENGTH, None);
        assert_eq!((end.dark, end.mist, end.signs), (0.0, 0.0, 0.0));
        assert_eq!((end.womb, end.first_light, end.returns), (0.0, 0.0, 1.0));
        assert!(end.heart < 1e-6);
    }

    #[test]
    fn the_scene_cut_short_fades_from_where_it_was() {
        let cut = WAKES + 0.4;
        let mut last = Dawn::at(cut, Some(cut));
        assert_eq!(last, Dawn::at(cut, None));
        for i in 1..=20 {
            let now = Dawn::at(cut + CUT * i as f32 / 20.0, Some(cut));
            assert!(now.dark <= last.dark && now.left <= last.left && now.signs <= last.signs);
            assert_eq!((now.wells, now.returns), (last.wells, last.returns));
            last = now;
        }
        assert_eq!((last.dark, last.left, last.first_light), (0.0, 0.0, 0.0));
    }

    #[test]
    fn what_had_not_come_when_it_was_cut_short_never_does() {
        let all = [WAKES, RETURNS, STONES_AT, STONES_AT + KINDLES];
        assert_eq!(comes(None), all);
        assert_eq!(comes(Some(RETURNS)), all);
        let [wakes, returns, stones, kindles] = comes(Some(WAKES - 0.1));
        assert!(wakes > LENGTH + CUT && returns > LENGTH + CUT);
        assert_eq!((stones, kindles), (STONES_AT, STONES_AT + KINDLES));
        assert!(comes(Some(0.5)).iter().all(|at| *at > LENGTH + CUT));
    }

    #[test]
    fn nothing_in_it_flashes() {
        for t in moments() {
            let (a, b) = (Dawn::at(t, None), Dawn::at(t + 0.01, None));
            for (was, is) in [
                (a.dark, b.dark),
                (a.signs, b.signs),
                (a.womb, b.womb),
                (a.first_light, b.first_light),
            ] {
                assert!((is - was).abs() < 0.06, "at {t}");
            }
            // No more beats than three in any second.
            let beats = BEATS.iter().filter(|at| (t..t + 1.0).contains(at));
            assert!(beats.count() <= 3, "from {t}");
        }
        let lights = |t: f32| Dawn::at(t, None).first_light;
        let ups = moments().filter(|t| lights(*t) < 1e-3 && lights(t + 0.01) >= 1e-3);
        assert_eq!(ups.count(), 1);
    }

    #[test]
    fn an_egg_becomes_two_and_four_and_at_last_all_of_them() {
        let brood = brood();
        let there = |t: f32| brood.at(t).iter().filter(|c| c.reach > 0.0).count();
        assert_eq!((there(0.0), there(EGG.0 - 0.01)), (0, 0));
        assert_eq!(there(DIVIDES[0] - 0.01), 1);
        for (k, at) in DIVIDES.iter().enumerate() {
            assert_eq!(there(at + 0.01), 2 << k);
        }
        assert_eq!(there(STARES), CELLS);
        // The egg hides what is raised under it, and the heap what grows in that: about half its size.
        let egg = brood.at(EGG.1 + 1.0)[0];
        assert!(egg.at.y + egg.reach > 0.045 && egg.reach > 0.024);
        let heap = brood.at(WAKES - 0.1);
        let top = heap.iter().map(|c| c.at.y + c.reach).fold(0.0, f32::max);
        let wide = heap.iter().map(|c| c.at.x + c.reach).fold(0.0, f32::max);
        assert!(top > 0.055 && wide > 0.024, "{top} {wide}");
    }

    #[test]
    fn no_cell_jumps_and_each_comes_out_of_the_one_it_was() {
        let brood = brood();
        for t in moments().filter(|t| *t > EGG.0) {
            let (was, is) = (brood.at(t), brood.at(t + 0.01));
            let often = DIVIDES.iter().filter(|at| t >= **at).count();
            for (i, now) in is.iter().enumerate().filter(|(_, c)| c.reach > 0.0) {
                // One that was not there a moment ago was a half of another.
                let before = if was[i].reach > 0.0 {
                    was[i]
                } else {
                    was[i - (1 << often)]
                };
                let far = now.at.distance(before.at);
                assert!(far < 0.0075, "{i} at {t}: {far}");
                assert!((now.reach - before.reach).abs() < 0.002, "{i} at {t}");
            }
        }
    }

    #[test]
    fn what_sloughs_off_lies_on_the_slime_and_is_called_back() {
        let brood = brood();
        let lies = brood.at(RETURNS - 0.1);
        for cell in lies {
            assert!(cell.flat < 0.8 && cell.open > 0.9, "{cell:?}");
            assert!(cell.at.y > 0.0 && cell.at.y < cell.reach);
            // None is left right before the piece, or on it.
            assert!(cell.at.xz().length() > 0.032);
        }
        for cell in brood.at(LENGTH - 0.3) {
            assert_eq!(cell.gone, 1.0);
            assert!(cell.at.y + cell.reach * cell.flat < 0.002, "{cell:?}");
        }
        // Where there is less room they do not creep out of it.
        let narrow = Brood::new((0.032, 0.08), Vec2::Y, &round(0.06));
        for t in moments().filter(|t| *t > WAKES + 1.5) {
            for cell in narrow.at(t) {
                assert!(
                    cell.at.xz().length() + cell.reach < 0.061,
                    "{cell:?} at {t}"
                );
            }
        }
    }

    #[test]
    fn the_stones_come_up_out_of_the_ground_and_go_down_into_it() {
        let place = Place {
            at: Vec2::new(0.05, -0.04),
            yaw: 0.4,
            tall: 0.07,
            late: 0.5,
        };
        for which in 0..MOST {
            // Its top, wherever it leans.
            let top = |t: f32| {
                let is = stone(which, &place, t);
                (is.translation + is.rotation * (Vec3::Y * place.tall)).y
            };
            assert!(top(0.0) < 0.0 && top(LENGTH - 0.1) < 0.0, "{which}");
            assert!(top(EGG.1) > place.tall * 0.85);
            // (Thrust up, but never from one place to another.)
            assert!(moments().all(|t| (top(t + 0.01) - top(t)).abs() < place.tall * 0.05));
        }
    }

    #[test]
    fn each_ball_and_each_face_is_told_which_it_is() {
        let of = |mesh: &Mesh| {
            let Some(VertexAttributeValues::Float32x2(of)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("which each corner is of");
            };
            let of = &of[..crate::sea::drawn(mesh)];
            let mut all: Vec<_> = of.iter().map(|k| (k[0] as usize, k[1] as usize)).collect();
            all.dedup();
            all
        };
        assert_eq!(of(&balls()), (0..CELLS).map(|i| (i, 0)).collect::<Vec<_>>());
        let both: Vec<_> = (0..MOST).flat_map(|i| [(i, 0), (i, 1)]).collect();
        assert_eq!(of(&faces()), both);
        assert_eq!(crate::sea::middle(&faces()), Vec3::ZERO, "where it stands");
    }

    #[test]
    fn its_shaders_have_its_numbers() {
        for shader in [
            include_str!("genesis/slime.wesl"),
            include_str!("genesis/cells.wesl"),
            include_str!("genesis/signs.wesl"),
            include_str!("genesis/motes.wesl"),
        ] {
            assert!(shader.contains(&format!("stones: array<vec4<f32>, {MOST}>")));
            assert!(shader.contains(&format!("cells: array<vec4<f32>, {CELLS}>")));
        }
        let cells = include_str!("genesis/cells.wesl");
        assert!(cells.contains(&format!("const PARTED: f32 = {PARTED};")));
    }
}
