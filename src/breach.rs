//! A piece that breaks up through the ground where it goes and destroys what stands there, for a piece
//! whose look says `breach` (format 82). What a selection brings about may be shown in stages
//! (`stages.rs`); where one moves such a piece to a position and the next has something fewer standing
//! there, the piece is not carried across: it goes down into the ground where it was, and where it goes
//! the ground trembles, and all on it; cracks run out, and it heaves up. Then the piece bursts out of it
//! (`BURSTS`): the ground is thrown up in slabs, what was built there flies to pieces, and whatever
//! stood on that is thrown up and comes down into its maw (`GULPS`). The slabs sink, the ground closes
//! (`MENDS`), and the piece stands there. It is told, waited for and looked at as a piece awakening is
//! (`sea::Rising`, whose `Element` this is), and a player who has turned the pieces' motion off sees
//! none of it.
//!
//! **The table goes on to the next stage as the piece bursts out** (`stages::run`, by [`Struck`]), so
//! what it destroys is there until then, and its going is seen: the board gives what was taken off
//! there a [`Swallowed`] in place of its own fall, and has the wreck fly in place of what was built
//! (`board::begin_breach`, `board::take_in`). The banners' words come as the scene has been seen.
//!
//! **The slabs are the board's own**: the ground there is cut into plates ([`plates`]), each with the
//! board's picture on it where it lies and what is printed over the picture ([`Printed`]), so nothing
//! of it is seen until it moves. Under them lies a sheet with a pit in it (`breach/pit.wesl`), which is
//! seen where they part. Dust, pebbles and clods are `breach/dust.wesl`. Nothing in it flashes.
//!
//! [`Quake`], [`plates`], [`Plate::placed`], [`swallowed`] and [`risen`] have no systems in them.

use std::f32::consts::{PI, TAU};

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

use crate::cast::{self, Cast, UNSEEN};
use crate::hand::{Hands, Rest};
use crate::look::MaterialSpec;
use crate::rig;
use crate::sea::{CUT, Element, Rising, Shared, Swell, chance, linear, quads, smooth};
use crate::table::Tick;
use crate::toon::Toons;
use crate::umbra::scene_material;

const PIT_SHADER: &str = "shaders/breach_pit.wesl";
const DUST_SHADER: &str = "shaders/breach_dust.wesl";

// --- When ------------------------------------------------------------------------------------

/// What a breach is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// A piece that destroys what stands where it goes.
    Takes,
    /// One that goes where there is nothing for it to destroy: the same, in half the time, and its maw
    /// shuts on nothing.
    Comes,
    /// A small one that springs up out of the ground as it comes onto the board.
    Springs,
}

/// When each thing of an act happens, in seconds from the move being shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Times {
    /// When the ground trembles before the piece is out of it, and as it closes; and how brightly it is
    /// lit from under.
    rolls: Swell,
    closing: Swell,
    glows: Swell,
    lit: f32,
    /// When cracks start to run out, and when they have; and when the ground starts to heave up.
    cracks: (f32, f32),
    heaves: f32,
    /// When the piece bursts out, and how long it takes to come up.
    pub bursts: f32,
    pub raise: f32,
    /// When the slabs that came down sink, and when the ground starts to close.
    sinks: f32,
    pub mends: f32,
    /// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
    pub plays: f32,
    pub holds: f32,
    pub length: f32,
    /// How long one slab takes to crack loose, to sink and to close, against `Takes`.
    slab: f32,
}

/// How long the piece takes to go down where it was.
pub const DIVES: f32 = 1.1;
/// How long before it bursts out its clip begins, and the wreck's, so that they are faded into.
pub const LEAD: f32 = 0.25;
/// When it has what it destroys: when it bursts out, and when what it threw up has come down into its
/// maw; and when the ground closes.
pub const BURSTS: f32 = 3.2;
pub const GULPS: f32 = BURSTS + 1.25;
const MENDS: f32 = BURSTS + 2.5;
pub const LENGTH: f32 = MENDS + 1.5;

const TAKES: Times = Times {
    rolls: Swell(0.3, 1.5, BURSTS + 0.05, BURSTS + 0.9),
    closing: Swell(MENDS, MENDS + 0.4, LENGTH - 0.6, LENGTH - 0.1),
    glows: Swell(1.8, BURSTS, BURSTS + 0.3, BURSTS + 1.6),
    lit: 1.0,
    cracks: (1.1, 2.9),
    heaves: 1.4,
    bursts: BURSTS,
    raise: 0.42,
    sinks: BURSTS + 1.9,
    mends: MENDS,
    plays: MENDS + 0.8,
    holds: MENDS + 1.0,
    length: LENGTH,
    slab: 1.0,
};
const COMES: Times = Times {
    rolls: Swell(0.0, 0.7, 1.45, 2.1),
    closing: Swell(2.75, 3.0, 3.4, 3.8),
    glows: Swell(0.5, 1.4, 1.7, 2.6),
    lit: 1.0,
    cracks: (0.25, 1.25),
    heaves: 0.4,
    bursts: 1.4,
    raise: 0.36,
    sinks: 2.3,
    mends: 2.75,
    plays: 3.2,
    holds: 3.3,
    length: 3.9,
    slab: 0.5,
};
const SPRINGS: Times = Times {
    rolls: Swell(0.0, 0.25, 0.55, 0.8),
    closing: Swell(1.25, 1.4, 1.6, 1.9),
    glows: Swell(0.0, 0.4, 0.5, 0.9),
    lit: 0.0,
    cracks: (0.05, 0.45),
    heaves: 0.1,
    bursts: 0.5,
    raise: 0.16,
    sinks: 0.95,
    mends: 1.25,
    plays: 1.7,
    holds: 1.7,
    length: 2.0,
    slab: 0.34,
};

impl Act {
    pub const fn times(self) -> &'static Times {
        match self {
            Act::Takes => &TAKES,
            Act::Comes => &COMES,
            Act::Springs => &SPRINGS,
        }
    }

    /// The moments of the piece's own clip as it comes up: the first it has a clip for.
    fn moments(self) -> &'static [&'static str] {
        match self {
            Act::Takes => &[rig::BREACHES],
            Act::Comes => &[rig::SURFACES, rig::BREACHES],
            Act::Springs => &[rig::SPRINGS],
        }
    }
}

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Quake {
    /// How hard the ground trembles.
    pub shakes: f32,
    /// How far up it has heaved.
    pub heaves: f32,
    /// How far out it has cracked.
    pub cracks: f32,
    /// How far it has been torn open.
    pub torn: f32,
    /// How far it has closed again.
    pub mends: f32,
    /// The light from under it.
    pub glows: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Quake {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(when: &Times, secs: f32, cut: Option<f32>) -> Quake {
        let bursts = when.bursts;
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        // It comes on in surges, each harder than the last.
        let surge = 0.72 + 0.28 * (then * 4.3).sin() * (1.0 - smooth(bursts - 0.7, bursts, then));
        let rolls =
            when.rolls.at(then) * surge * (0.35 + 0.65 * smooth(when.rolls.0, bursts, then));
        Quake {
            shakes: (rolls + 0.22 * when.closing.at(then)) * left,
            heaves: smooth(when.heaves, bursts, then).powi(2),
            cracks: smooth(when.cracks.0, when.cracks.1, then),
            torn: smooth(bursts, bursts + 0.14, then),
            mends: smooth(when.mends, when.length - 0.15, then),
            glows: when.glows.at(then) * when.lit * left,
            left,
        }
    }
}

// --- What moves ------------------------------------------------------------------------------

/// How fast what is thrown comes down again, in metres a second each second: slower than it would, so
/// that so small a thing seems large.
const FALLS: f32 = 0.9;
/// How far the ground is torn open, and how far out it is broken at all, against how far the piece
/// reaches; how thick its plates are, and how far over the board's surface they lie.
const TORN: f32 = 0.86;
const GROUND: f32 = 1.7;
const THICK: f32 = 0.13;
/// Over what is printed on the board, the pit; and over that the plates.
const PIT_LIES: f32 = 0.0004;
const PLATES_LIE: f32 = 0.0006;

/// Where something thrown from `from` at `speed` is `secs` later, lying where it has come down; and how
/// long that takes it.
fn flown(from: Vec3, speed: Vec3, secs: f32) -> (Vec3, f32) {
    let lands = (speed.y + (speed.y * speed.y + 2.0 * FALLS * from.y.max(0.0)).sqrt()) / FALLS;
    let mut at = from + speed * secs - Vec3::Y * 0.5 * FALLS * secs * secs;
    if secs > lands {
        at = from + speed * lands;
        at.y = 0.0;
    }
    (at, lands)
}

/// A piece of the ground, convex: where its middle is from where the piece comes up, its corners from
/// there, how near that it is (1 there, 0 at the edge of what is broken), a number of its own, and how
/// fast it is thrown, if it is.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Plate {
    pub middle: Vec2,
    pub corners: Vec<Vec2>,
    pub near: f32,
    pub own: f32,
    pub thrown: Option<Vec3>,
    /// How far the piece reaches, by which everything is measured.
    pub reach: f32,
}

/// The part of a convex polygon on `at`'s side of the line across `off` there.
fn halved(polygon: &[Vec2], at: Vec2, off: Vec2) -> Vec<Vec2> {
    let side = |p: Vec2| (p - at).dot(off);
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (side(*a), side(b));
        if da <= 0.0 {
            out.push(*a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            out.push(a.lerp(b, da / (da - db)));
        }
    }
    out
}

/// The part of a convex polygon within a box.
pub fn within(polygon: &[Vec2], room: Rect) -> Vec<Vec2> {
    let mut out = polygon.to_vec();
    for (at, off) in [
        (room.min, Vec2::NEG_X),
        (room.min, Vec2::NEG_Y),
        (room.max, Vec2::X),
        (room.max, Vec2::Y),
    ] {
        out = halved(&out, at, off);
    }
    out
}

/// Twice a polygon's area, and its middle.
fn measured(polygon: &[Vec2]) -> (f32, Vec2) {
    let (mut twice, mut sum) = (0.0, Vec2::ZERO);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let cross = a.perp_dot(b);
        twice += cross;
        sum += (*a + b) * cross;
    }
    if twice.abs() < 1e-12 {
        return (0.0, Vec2::ZERO);
    }
    (twice.abs(), sum / (3.0 * twice))
}

/// The ground that is broken for a piece that reaches so far, from where it comes up: round, but no
/// farther than the board's picture goes (`room`), if it has one; nor, where areas stand at heights of
/// their own (`relief.rs`), than the `edge` of the one it comes up in.
pub fn ground(reach: f32, room: Option<Rect>, edge: &[Vec<Vec2>]) -> Vec<Vec2> {
    let mut ground: Vec<Vec2> = (0..28)
        .map(|i| Vec2::from_angle(TAU * i as f32 / 28.0) * reach * GROUND)
        .collect();
    // Cut off square to the nearest there is of each side: all of that side is then beyond the cut, and
    // what is left has no dent in it.
    for polygon in edge {
        for (i, a) in polygon.iter().enumerate() {
            let side = polygon[(i + 1) % polygon.len()] - *a;
            let along = (-a.dot(side) / side.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let nearest = *a + side * along;
            if nearest.length() < reach * GROUND {
                ground = halved(&ground, nearest, nearest);
            }
        }
    }
    room.map_or(ground.clone(), |room| within(&ground, room))
}

/// That ground cut into plates: what is nearest each of a spiral of points, closer together the nearer
/// they are to the middle. What lies over where the piece comes up is thrown, no higher than a share of
/// `tall`.
pub fn plates(ground: &[Vec2], reach: f32, tall: f32) -> Vec<Plate> {
    let farthest = reach * GROUND;
    let mut points: Vec<Vec2> = Vec::new();
    let mut r = 0.0f32;
    while r < farthest * 1.1 && points.len() < 200 {
        let n = points.len() as u32;
        let turn = 2.399_963 * n as f32 + 1.1 * (chance(3 * n + 901) - 0.5);
        points.push(Vec2::from_angle(turn) * r * (0.90 + 0.20 * chance(3 * n + 902)));
        let apart = 0.30 * reach + 0.26 * r;
        r = (r * r + apart * apart / PI).sqrt();
    }
    let mut out = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let mut cell = ground.to_vec();
        for (j, q) in points.iter().enumerate() {
            if i != j && !cell.is_empty() {
                cell = halved(&cell, (*p + *q) / 2.0, *q - *p);
            }
        }
        cell.dedup_by(|a, b| a.distance_squared(*b) < 1e-10);
        let (twice, middle) = measured(&cell);
        if cell.len() < 3 || twice < 1e-9 {
            continue;
        }
        let own = chance(7919 + i as u32);
        let r = middle.length();
        let out_from = middle.normalize_or(Vec2::from_angle(TAU * own));
        let thrown = (r < reach * TORN * (0.86 + 0.14 * own)).then(|| {
            let high = tall * (0.22 + 0.62 * chance(31 * i as u32 + 5));
            let up = (2.0 * FALLS * high).sqrt();
            // To lie beyond what is torn open.
            let lands = reach * (TORN + 0.20 + 0.75 * chance(17 * i as u32 + 3));
            let level = out_from * (lands - r) / (2.0 * up / FALLS);
            Vec3::new(level.x, up, level.y)
        });
        out.push(Plate {
            middle,
            corners: cell.iter().map(|c| *c - middle).collect(),
            near: 1.0 - smooth(0.25 * reach, 0.86 * farthest, r),
            own,
            thrown,
            reach,
        });
    }
    out
}

/// How far up the ground has heaved where it is so near (`Plate::near`), and how it trembles there, for
/// a piece that reaches so far: what stands on it moves with it. It trembles all as one until it has
/// cracked, and each part of it in its own time after.
pub fn lifted(quake: &Quake, near: f32, own: f32, reach: f32, secs: f32) -> f32 {
    let heave = 0.17 * reach * near * near * quake.heaves * (1.0 - quake.torn);
    let apart = quake.cracks * quake.cracks;
    let own = (secs * (39.0 + 15.0 * own) + 40.0 * own).sin();
    let beat = (secs * 43.0).sin() * (1.0 - apart) + own * apart;
    heave + 0.014 * reach * quake.shakes * (0.25 + 0.75 * near) * beat
}

impl Plate {
    /// Where it is, how it is turned and how large it is `secs` into the scene, or once that was cut
    /// short: from where the piece comes up, its top's middle.
    pub fn placed(&self, when: &Times, secs: f32, cut: Option<f32>) -> Transform {
        let then = cut.unwrap_or(secs);
        let quake = Quake::at(when, then, None);
        let takes = when.slab;
        let (near, own, reach) = (self.near, self.own, self.reach);
        let home = Vec3::new(self.middle.x, 0.0, self.middle.y);
        let out = self.middle.normalize_or(Vec2::from_angle(TAU * own));
        // Turned about this, its inner side is raised.
        let hinge = Vec3::new(out.y, 0.0, -out.x);
        // The cracks run out from the middle, and it stands a little apart from the next.
        let (first, last) = when.cracks;
        let begins = first + (last - first - 0.5 * takes) * (1.0 - near);
        let parted = smooth(begins, begins + 0.5 * takes, then) * (4.0 * near).min(1.0);
        let mut size = 1.0 - (0.030 + 0.035 * own) * parted;
        let mut at = home + Vec3::Y * lifted(&quake, near, own, reach, then).max(0.0);
        let mut tilt = 0.30 * near * (1.0 - near) * quake.heaves * (1.0 - quake.torn)
            + 0.05 * quake.shakes * quake.cracks * near * (then * 31.0 + 50.0 * own).sin();
        let mut spin = Quat::IDENTITY;
        let since = then - when.bursts;
        // It is drawn back in, the outer first.
        let spread = when.length - when.mends - 0.6 * takes - 0.15;
        let closes = when.mends + spread * (0.75 * near + 0.25 * own);
        let back = smooth(closes, closes + 0.6 * takes, then);
        if since > 0.0 {
            if let Some(speed) = self.thrown {
                if then < closes {
                    let (now, lands) = flown(at, speed, since);
                    at = now;
                    // Over, once, and to rest a little askew.
                    let whirl = Vec3::new(out.y + own - 0.5, 0.4 * (own - 0.5), -out.x).normalize();
                    let turns = TAU + 0.5 * (chance((own * 1e6) as u32) - 0.5);
                    spin = Quat::from_axis_angle(whirl, -turns * (since / lands).min(1.0));
                    tilt = 0.0;
                    let from = when.sinks + 0.35 * takes * own;
                    at.y -= 2.2 * THICK * reach * smooth(from, from + 0.5 * takes, then);
                } else {
                    // Up again from below, where it belongs.
                    at = home - Vec3::Y * 1.6 * THICK * reach * (1.0 - back);
                    size = 0.94 + 0.06 * back;
                    tilt = 0.0;
                }
            } else {
                // Those round the opening are thrown open like a flower, and settle.
                let opens = smooth(0.0, 0.16, since) * (1.0 + 0.35 * (-5.0 * since).exp());
                let raised = near.powf(0.8) * (0.55 + 0.5 * own) * opens * (1.0 - back);
                tilt += 0.80 * raised;
                let across = self.corners.iter().map(|c| -c.dot(out)).fold(0.0, f32::max);
                at.y += across * (0.80 * raised).sin();
                size += (1.0 - size) * back;
            }
        }
        let mut now = Transform {
            translation: at,
            rotation: spin * Quat::from_axis_angle(hinge, tilt),
            scale: Vec3::splat(size),
        };
        if let Some(cut) = cut {
            let gone = smooth(0.0, CUT, secs - cut);
            now.translation = now.translation.lerp(home, gone);
            now.rotation = now.rotation.slerp(Quat::IDENTITY, gone);
            now.scale = now.scale.lerp(Vec3::ONE, gone);
        }
        now
    }

    /// Its corners the way round that has its top face up.
    fn round(&self) -> Vec<Vec2> {
        let mut round = self.corners.clone();
        if signed(&round) > 0.0 {
            round.reverse();
        }
        round
    }

    /// Its sides and its underside; and its top, where nothing is printed on it (`bare`). It has no side
    /// along the edge of what is broken (`ground`), where it hardly moves and one would be a dark line.
    fn body(&self, bare: bool, ground: &[Vec2]) -> Mesh {
        let round = self.round();
        let rim = |p: Vec2| {
            let p = p + self.middle;
            (0..ground.len()).any(|i| {
                let (a, b) = (ground[i], ground[(i + 1) % ground.len()]);
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                a.lerp(b, t).distance(p) < 1e-3 * self.reach
            })
        };
        let deep = THICK * self.reach;
        // Narrower below, as broken stone is.
        let low = |p: Vec2| Vec3::new(p.x * 0.80, -deep * (0.8 + 0.4 * self.own), p.y * 0.80);
        let top = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
        let mut faces: Vec<[Vec3; 3]> = Vec::new();
        for (i, a) in round.iter().enumerate() {
            let b = round[(i + 1) % round.len()];
            if !(rim(*a) && rim(b) && rim((*a + b) / 2.0)) {
                faces.push([top(*a), low(*a), top(b)]);
                faces.push([top(b), low(*a), low(b)]);
            }
            faces.push([low(b), low(*a), low(Vec2::ZERO)]);
            if bare {
                faces.push([top(*a), top(b), top(Vec2::ZERO)]);
            }
        }
        flat_faces(&faces, self.middle)
    }

    /// What of a sheet printed on the board lies on its top, if any of it does: `from` is where the
    /// piece comes up on the table.
    fn printed(&self, sheet: &Printed, from: Vec2) -> Option<Mesh> {
        let (mut at, mut uvs, mut indices) = (vec![], vec![], vec![]);
        let whole: Vec<Vec2> = self
            .round()
            .iter()
            .map(|c| *c + self.middle + from)
            .collect();
        for (corners, shows) in &sheet.on {
            let low = corners
                .iter()
                .copied()
                .reduce(Vec2::min)
                .unwrap_or_default();
            let high = corners
                .iter()
                .copied()
                .reduce(Vec2::max)
                .unwrap_or_default();
            let part = within(&whole, Rect::from_corners(low, high));
            if part.len() < 3 || measured(&part).0 < 1e-11 {
                continue;
            }
            let first = at.len() as u32;
            for p in &part {
                let on = (*p - low) / (high - low).max(Vec2::splat(1e-6));
                uvs.push((shows.min + on * shows.size()).to_array());
                let p = *p - self.middle - from;
                at.push([p.x, 0.0, p.y]);
            }
            indices
                .extend((1..part.len() as u32 - 1).flat_map(|i| [0, i, i + 1].map(|k| first + k)));
        }
        (!at.is_empty()).then(|| {
            let up = vec![[0.0, 1.0, 0.0]; at.len()];
            let mut top = mesh(at, up, uvs, indices);
            // Of the same attributes as the sheet itself (`areas::sheets`), so that it is drawn with
            // the pipeline that has been made for that: another would leave it black for a moment.
            let _ = top.generate_tangents();
            top
        })
    }
}

/// A polygon's area twice over, by which way round it goes.
fn signed(polygon: &[Vec2]) -> f32 {
    (0..polygon.len())
        .map(|i| polygon[i].perp_dot(polygon[(i + 1) % polygon.len()]))
        .sum()
}

fn mesh(at: Vec<[f32; 3]>, up: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Triangles each lit as the flat face it is, their texture coordinates in metres.
fn flat_faces(faces: &[[Vec3; 3]], from: Vec2) -> Mesh {
    let (mut at, mut up, mut uvs) = (vec![], vec![], vec![]);
    for face in faces {
        let n = (face[1] - face[0])
            .cross(face[2] - face[0])
            .normalize_or(Vec3::Y);
        for p in face {
            at.push(p.to_array());
            up.push(n.to_array());
            uvs.push([p.x + from.x, p.z + from.y + p.y]);
        }
    }
    let indices = (0..at.len() as u32).collect();
    mesh(at, up, uvs, indices)
}

/// How far under the ground the piece still is, against how tall it is (1 and less, 0 once it is up);
/// none before it bursts out.
pub fn risen(when: &Times, secs: f32) -> Option<f32> {
    let t = (secs - when.bursts) / when.raise;
    (t >= 0.0).then(|| (1.0 - t.min(1.0)).powi(3))
}

/// Where something that stood at `from` is `since` the piece burst out from under it: thrown up over
/// its maw and down into it, over and over, smaller as it goes in; none once it is gone. `apart` is how
/// far over the maw it is thrown.
pub fn swallowed(from: Vec3, maw: Vec3, apart: f32, own: f32, since: f32) -> Option<Transform> {
    let takes = GULPS - BURSTS;
    if since >= takes {
        return None;
    }
    let t = since.max(0.0);
    // As fast as takes it that high and down again in that time.
    let climbs = maw.y - from.y;
    let high = climbs.max(0.0) + apart;
    let g = 2.0 * ((high.sqrt() + (high - climbs).max(0.0).sqrt()) / takes).powi(2);
    let up = (2.0 * g * high).sqrt();
    let level = from.lerp(maw, smooth(0.0, 0.85 * takes, t));
    let whirl = Vec3::new((TAU * own).cos(), 0.25, (TAU * own).sin()).normalize();
    Some(Transform {
        translation: Vec3::new(level.x, from.y + up * t - 0.5 * g * t * t, level.z),
        rotation: Quat::from_axis_angle(whirl, 7.5 * t / takes),
        scale: Vec3::splat(1.0 - 0.55 * smooth(0.80 * takes, takes, t)),
    })
}

// --- On the board ----------------------------------------------------------------------------

/// Something printed flat on the board, by whoever drew it there: rectangles of it, each by its
/// corners on the table (x, z) and the part of the texture it shows; and which lies over which.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Printed {
    pub on: Vec<([Vec2; 4], Rect)>,
    pub over: usize,
}

/// Beside a scene's `Rising`: the stage it is of, after which the table goes on as the piece bursts out;
/// where what was built there stands, for its wreck to be drawn in its place; how far the board's
/// picture goes; and the edge of the area it is in, where that stands at a height of its own.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Struck {
    pub tick: Tick,
    pub built: Option<Transform>,
    pub room: Option<Rect>,
    pub edge: Vec<Vec<Vec2>>,
}

/// The piece that bursts out in that scene, unseen until it does.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Breaching {
    pub scene: Entity,
    /// Where it comes up, and as what.
    pub at: Transform,
    pub depth: f32,
    /// Whether its clip has been asked for.
    pub begun: bool,
}

/// A copy of it where it was, going down into the ground.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Diving {
    pub from: Transform,
    pub depth: f32,
    pub secs: f32,
}

/// Something taken off the board there: thrown up as the piece bursts out, and into its maw.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Swallowed {
    pub scene: Entity,
    pub from: Transform,
    pub own: f32,
}

/// How far something resting on ground that moves (trembling here, or sinking under a scene:
/// `relief.rs`) has been moved off where it is, put back before anything else looks at it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Shaken(pub f32);

/// Whether the table is to go on to the stage after `tick`, or to wait: none where no scene is of it that
/// destroys something. Any other is seen to its end first, as a piece awakening is.
pub fn goes_on<'a>(
    mut scenes: impl Iterator<Item = (&'a Rising, &'a Struck)>,
    tick: Tick,
) -> Option<bool> {
    let (rising, _) = scenes.find(|(rising, struck)| {
        struck.tick == tick && matches!(rising.element, Element::Breach(_, Act::Takes))
    })?;
    Some(rising.secs >= BURSTS || rising.cut.is_some())
}

/// What the scene is of, if it is a breach.
pub fn act_of(rising: &Rising) -> Option<Act> {
    match rising.element {
        Element::Breach(_, act) => Some(act),
        _ => None,
    }
}

/// Brings each piece up out of the ground once its scene has it burst out, playing its `breaches` (`Act::moments`); and
/// lets it go where it rests once that is over, or at once where it was cut short. After whatever
/// carries it there (`Hands`).
#[allow(clippy::type_complexity)]
fn bring_up(
    mut commands: Commands,
    scenes: Query<&Rising>,
    rigs: Res<rig::Rigs>,
    mut pieces: Query<(
        Entity,
        &mut Breaching,
        &mut Transform,
        &mut Visibility,
        Option<&Rest>,
        &Mesh3d,
    )>,
) {
    for (entity, mut breaching, mut t, mut seen, rest, mesh) in &mut pieces {
        let scene = scenes.get(breaching.scene).ok();
        let Some((rising, act)) = scene
            .filter(|s| s.cut.is_none())
            .and_then(|s| Some((s, act_of(s)?)))
            .filter(|(s, act)| s.secs < act.times().holds)
        else {
            seen.set_if_neq(Visibility::Inherited);
            commands.entity(entity).remove::<Breaching>();
            continue;
        };
        if rising.secs >= act.times().bursts - LEAD && !breaching.begun {
            breaching.begun = true;
            let mut clips = act.moments().iter();
            if let Some(clip) = clips.find(|clip| rigs.has_moment(mesh.id(), clip)) {
                commands.entity(entity).insert(rig::Play((*clip).into()));
            }
        }
        let mut at = breaching.at;
        // As large as it is to be where it goes, which may have changed.
        if let Some(rest) = rest {
            at.scale = rest.0.scale;
        }
        let under = risen(act.times(), rising.secs);
        at.translation.y -= breaching.depth * under.unwrap_or(1.0);
        t.set_if_neq(at);
        seen.set_if_neq(if under.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Takes each piece going down where it was into the ground, playing its `dives`.
fn go_down(
    mut commands: Commands,
    time: Res<Time>,
    rigs: Res<rig::Rigs>,
    mut pieces: Query<(Entity, &mut Diving, &mut Transform, &Mesh3d)>,
) {
    for (entity, mut diving, mut t, mesh) in &mut pieces {
        if diving.secs == 0.0 && rigs.has_moment(mesh.id(), rig::DIVES) {
            commands.entity(entity).insert(rig::Play(rig::DIVES.into()));
        }
        diving.secs += time.delta_secs();
        if diving.secs >= DIVES {
            commands.entity(entity).despawn();
            continue;
        }
        *t = diving.from;
        t.translation.y -= diving.depth * smooth(0.25 * DIVES, DIVES, diving.secs).powi(2);
    }
}

/// Throws up what is swallowed, and takes it away once it is.
fn throw_up(
    mut commands: Commands,
    scenes: Query<(&Rising, &Transform), Without<Swallowed>>,
    mut thrown: Query<(Entity, &Swallowed, &mut Transform)>,
) {
    for (entity, swallowed_, mut t) in &mut thrown {
        let now = scenes
            .get(swallowed_.scene)
            .ok()
            .and_then(|(rising, foot)| {
                let maw = rising.eyes.first().copied();
                let maw = maw.unwrap_or(Vec3::Y * rising.tall * 0.8) + foot.translation;
                let (from, own) = (swallowed_.from, swallowed_.own);
                let since = rising.secs - BURSTS;
                let by = swallowed(from.translation, maw, 0.55 * rising.tall, own, since)?;
                Some(Transform {
                    translation: by.translation,
                    rotation: by.rotation * from.rotation,
                    scale: by.scale * from.scale,
                })
            });
        match now {
            Some(now) => *t = now,
            None => commands.entity(entity).despawn(),
        }
    }
}

/// Has what rests on the ground near a breach tremble and rise with it.
#[allow(clippy::type_complexity)]
pub fn shake(
    mut commands: Commands,
    scenes: Query<(&Rising, &Transform), With<Struck>>,
    mut pieces: Query<
        (Entity, &mut Transform, Option<&mut Shaken>),
        (With<Rest>, Without<Rising>, Without<Breaching>),
    >,
) {
    for (rising, foot) in &scenes {
        let Some(act) = act_of(rising) else {
            continue;
        };
        let quake = Quake::at(act.times(), rising.secs, rising.cut);
        if quake.shakes <= 0.0 && quake.heaves * (1.0 - quake.torn) <= 0.0 {
            continue;
        }
        for (entity, mut t, shaken) in &mut pieces {
            let off = (t.translation - foot.translation).xz();
            let near = 1.0 - smooth(0.25, 0.86 * GROUND, off.length() / rising.reach);
            // On a trembling table all of it trembles a little.
            let far = (-off.length() / (6.0 * rising.reach)).exp();
            let own = chance((off.x * 1e4) as i32 as u32 ^ ((off.y * 1e4) as i32 as u32) << 9);
            let by = lifted(&quake, near, own, rising.reach, rising.secs);
            let by = (by * (0.3 + 0.7 * near) * far).max(0.0);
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

/// Puts back what was shaken, before anything reads where it is.
pub fn unshake(mut pieces: Query<(&mut Transform, &mut Shaken)>) {
    for (mut t, mut shaken) in &mut pieces {
        if shaken.0 != 0.0 {
            t.translation.y -= shaken.0;
            shaken.0 = 0.0;
        }
    }
}

// --- The scene -------------------------------------------------------------------------------

/// What both shaders are told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Breach {
    /// Where the piece comes up in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far out the ground is torn open and how far
    /// it is broken at all.
    pub size: Vec4,
    /// How hard the ground trembles, how far it has cracked, how far it is torn open and how far it has
    /// closed again.
    pub now: Vec4,
    /// When the piece bursts out, how long the whole lasts, the light from under it now, and what is
    /// left of all of it.
    pub when: Vec4,
    /// The earth's paint, the dust's, and the light from under it, linear.
    pub earth: Vec4,
    pub dust: Vec4,
    pub glow: Vec4,
}

scene_material!(
    /// The pit's.
    PitMaterial,
    breach: Breach,
    false,
    PIT_SHADER,
    3.0,
    None,
    false
);
scene_material!(
    /// The dust's, the pebbles' and the clods'.
    DustMaterial,
    breach: Breach,
    true,
    DUST_SHADER,
    5.0,
    None,
    false
);

/// How many pebbles hop on the ground, how many clods are thrown up, and how many clouds of dust there
/// are.
const DUST: [u32; 3] = [150, 210, 96];
/// The earth's paint, the dust's and the light from under it, where a look gives none.
const EARTH: [f32; 3] = [0.24, 0.17, 0.13];
const PALE: [f32; 3] = [0.66, 0.56, 0.45];
const DEEP: [f32; 3] = [0.45, 0.85, 0.80];

/// A part of a breach, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Pit(Handle<PitMaterial>),
    Dust(Handle<DustMaterial>),
    /// What was built there, flying to pieces, and whether it has begun its clip.
    Wreck(bool),
}

#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    pits: ResMut<'w, Assets<PitMaterial>>,
    dusts: ResMut<'w, Assets<DustMaterial>>,
    plain: ResMut<'w, Assets<StandardMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    toons: ResMut<'w, Toons>,
}

/// Gives a breach that has just begun its parts, none of them to be seen yet.
#[allow(clippy::type_complexity)]
fn gather(
    mut commands: Commands,
    (shared, makers): (Option<Res<Shared>>, Option<Makers>),
    (cast, server): (Res<Cast>, Res<AssetServer>),
    begun: Query<(Entity, &Rising, &Struck, &Transform), Added<Rising>>,
    printed: Query<(
        &Printed,
        &MeshMaterial3d<StandardMaterial>,
        Option<&Visibility>,
    )>,
) {
    let (Some(shared), Some(mut makers)) = (shared, makers) else {
        return;
    };
    for (entity, rising, struck, foot) in &begun {
        let Element::Breach(look, act) = &rising.element else {
            continue;
        };
        let when = act.times();
        let (reach, tall) = (rising.reach, rising.tall);
        let middle = foot.translation.xz();
        let room = struck
            .room
            .map(|r| Rect::from_corners(r.min - middle, r.max - middle));
        let edge: Vec<Vec<Vec2>> = (struck.edge.iter())
            .map(|polygon| polygon.iter().map(|p| (*p - middle) * 0.96).collect())
            .collect();
        let ground = ground(reach, room, &edge);
        let paint = |c: Option<[f32; 3]>, or: [f32; 3]| linear(c.unwrap_or(or)).extend(0.0);
        let breach = Breach {
            size: Vec4::new(reach, tall, reach * TORN, reach * GROUND),
            when: Vec4::new(when.bursts, when.length, 0.0, 1.0),
            earth: paint(look.earth, EARTH),
            dust: paint(look.dust, PALE),
            glow: paint(look.glow, DEEP),
            ..default()
        };
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let pit = makers.pits.add(PitMaterial {
            breach,
            noise: shared.noise.clone(),
        });
        // Not quite as far as the plates go, which lie over it.
        let bed: Vec<[Vec3; 3]> = (0..ground.len())
            .map(|i| {
                let [a, b] = [ground[(i + 1) % ground.len()], ground[i]].map(|p| p * 0.97);
                [
                    Vec3::ZERO,
                    Vec3::new(a.x, 0.0, a.y),
                    Vec3::new(b.x, 0.0, b.y),
                ]
            })
            .collect();
        commands.spawn((
            Name::new("The pit"),
            Part::Pit(pit.clone()),
            Mesh3d(makers.meshes.add(flat_faces(&bed, Vec2::ZERO))),
            MeshMaterial3d(pit),
            Transform::from_xyz(0.0, PIT_LIES, 0.0),
            unseen.clone(),
            ChildOf(entity),
        ));
        let mut sheets: Vec<_> = printed
            .iter()
            .filter(|(.., seen)| seen.is_none_or(|v| *v != Visibility::Hidden))
            .collect();
        sheets.sort_by_key(|(sheet, ..)| sheet.over);
        let earth = look.earth.unwrap_or(EARTH);
        let spec = MaterialSpec {
            tint: Some(earth),
            roughness: Some(1.0),
            shading: Some(crate::look::Shading::Toon),
            ..default()
        };
        let earth = makers.toons.add(&mut makers.plain, &server, &spec);
        for plate in plates(&ground, reach, tall) {
            let body = commands
                .spawn((
                    Name::new("A slab of the ground"),
                    Mesh3d(makers.meshes.add(plate.body(sheets.is_empty(), &ground))),
                    MeshMaterial3d(earth.clone()),
                    Transform::from_xyz(plate.middle.x, PLATES_LIE, plate.middle.y),
                    Pickable::IGNORE,
                    ChildOf(entity),
                ))
                .id();
            for (i, (sheet, material, _)) in sheets.iter().enumerate() {
                let Some(top) = plate.printed(sheet, middle) else {
                    continue;
                };
                commands.spawn((
                    Mesh3d(makers.meshes.add(top)),
                    MeshMaterial3d(material.0.clone()),
                    Transform::from_xyz(0.0, 0.00006 * i as f32, 0.0),
                    Pickable::IGNORE,
                    ChildOf(body),
                ));
            }
            commands.entity(body).insert(plate);
        }
        let dust = makers.dusts.add(DustMaterial {
            breach,
            noise: shared.noise.clone(),
        });
        commands.spawn((
            Name::new("Dust, pebbles and clods"),
            Part::Dust(dust.clone()),
            Mesh3d(makers.meshes.add(quads(&DUST))),
            MeshMaterial3d(dust),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
        let wreck = look.wreck.as_ref().and_then(|asked| cast.of(asked));
        if let Some(wreck) = wreck.filter(|_| struck.built.is_some()) {
            let at = hidden();
            wreck.spawn(&mut commands, "Wreck", Part::Wreck(false), at, entity);
        }
    }
}

/// The wreck where it is not seen: under the board, and all but nothing.
fn hidden() -> Transform {
    Transform::from_xyz(0.0, -0.004, 0.0).with_scale(Vec3::splat(UNSEEN))
}

/// A slab of the ground, and neither a sheet of the scene's nor the scene.
type OnlyPlates = (Without<Part>, Without<Rising>);

/// Draws each breach as it is now.
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    scenes: Query<(&Rising, &Struck, &GlobalTransform, &Transform)>,
    mut parts: Query<(Entity, &mut Part, &ChildOf, &mut Transform), Without<Rising>>,
    mut plates: Query<(&Plate, &ChildOf, &mut Transform), OnlyPlates>,
) {
    for (plate, of, mut at) in &mut plates {
        if let Ok((rising, ..)) = scenes.get(of.0)
            && let Some(act) = act_of(rising)
        {
            let mut now = plate.placed(act.times(), rising.secs, rising.cut);
            now.translation.y += PLATES_LIE;
            at.set_if_neq(now);
        }
    }
    let Some(mut makers) = makers else {
        return;
    };
    for (entity, mut part, of, mut at) in &mut parts {
        let Ok((rising, struck, foot, stands)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Breach(look, act) = &rising.element else {
            continue;
        };
        let when = act.times();
        let quake = Quake::at(when, rising.secs, rising.cut);
        // What dust still hangs in the air as it ends has gone by then.
        let clears = 1.0 - smooth(when.length - 0.5, when.length, rising.secs);
        let now = |b: &mut Breach| {
            b.foot = foot.translation().extend(rising.secs);
            b.now = Vec4::new(quake.shakes, quake.cracks, quake.torn, quake.mends);
            b.when.z = quake.glows;
            b.when.w = quake.left;
        };
        match &mut *part {
            Part::Pit(h) => {
                if let Some(mut m) = makers.pits.get_mut(&*h) {
                    now(&mut m.breach);
                }
            }
            Part::Dust(h) => {
                if let Some(mut m) = makers.dusts.get_mut(&*h) {
                    now(&mut m.breach);
                    m.breach.when.w *= clears;
                }
            }
            Part::Wreck(begun) => {
                let since = rising.secs - (when.bursts - LEAD);
                let wreck = look.wreck.as_ref().and_then(|asked| cast.of(asked));
                let seen = rising.cut.is_none()
                    && wreck.is_some_and(|wreck| {
                        wreck.plays(&mut commands, clips.as_deref(), entity, begun, since)
                    });
                *at = match struck.built.filter(|_| seen) {
                    Some(built) => Transform {
                        translation: built.translation - stands.translation,
                        ..built
                    },
                    None => hidden(),
                };
            }
        }
    }
}

pub struct BreachPlugin;

impl Plugin for BreachPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (PIT_SHADER, include_bytes!("breach/pit.wesl").as_slice()),
            (DUST_SHADER, include_bytes!("breach/dust.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<PitMaterial>::default(),
            MaterialPlugin::<DustMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain().after(cast::Ready));
    }
}

/// What moves the pieces, without the scene round them: what a test with no window adds (and the board
/// always does).
pub struct BreachSystems;

impl Plugin for BreachSystems {
    fn build(&self, app: &mut App) {
        app.add_systems(First, unshake)
            .add_systems(Update, (bring_up, go_down, throw_up).after(Hands))
            .add_systems(
                PostUpdate,
                shake.before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    const REACH: f32 = 0.025;
    const TALL: f32 = 0.075;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    fn slabs() -> Vec<Plate> {
        plates(&ground(REACH, None, &[]), REACH, TALL)
    }

    #[test]
    fn the_ground_trembles_cracks_is_torn_open_and_closes() {
        let start = Quake::at(&TAKES, 0.0, None);
        assert_eq!(
            start,
            Quake {
                left: 1.0,
                ..default()
            }
        );
        // Harder and harder until it bursts, and cracked by then; not torn open before.
        let (early, late) = (
            Quake::at(&TAKES, 1.0, None),
            Quake::at(&TAKES, BURSTS - 0.05, None),
        );
        assert!(early.shakes > 0.1 && late.shakes > 1.8 * early.shakes);
        assert_eq!((early.torn, late.torn, late.cracks), (0.0, 0.0, 1.0));
        assert!(late.heaves > 0.9);
        assert_eq!(Quake::at(&TAKES, BURSTS + 0.2, None).torn, 1.0);
        let end = Quake::at(&TAKES, LENGTH, None);
        assert_eq!((end.shakes, end.glows, end.mends), (0.0, 0.0, 1.0));
        const { assert!(DIVES < BURSTS && LEAD < BURSTS) };
        const { assert!(GULPS < TAKES.sinks + 1.0 && TAKES.sinks < MENDS) };
        const { assert!(MENDS < TAKES.plays && TAKES.plays < TAKES.holds && TAKES.holds < LENGTH) };
        // The light from under it comes up once and goes: nothing flashes.
        for t in moments() {
            let (a, b) = (
                Quake::at(&TAKES, t, None),
                Quake::at(&TAKES, t + 0.01, None),
            );
            assert!((a.glows - b.glows).abs() < 0.06, "{t}");
        }
        // Cut short, it fades from where it was.
        let cut = Quake::at(&TAKES, 2.8 + CUT, Some(2.8));
        assert_eq!((cut.left, cut.shakes, cut.glows), (0.0, 0.0, 0.0));
        assert_eq!(cut.cracks, Quake::at(&TAKES, 2.8, None).cracks);
    }

    #[test]
    fn each_act_is_in_order_and_its_ground_is_whole_again_at_its_end() {
        for act in [Act::Takes, Act::Comes, Act::Springs] {
            let when = act.times();
            assert!(LEAD < when.bursts && when.cracks.1 < when.bursts, "{act:?}");
            assert!(when.bursts + when.raise < when.sinks, "{act:?}");
            // What is thrown has sunk before the ground closes over it.
            assert!(when.sinks + 0.6 * when.slab <= when.mends, "{act:?}");
            assert!(
                when.mends < when.plays && when.plays <= when.holds,
                "{act:?}"
            );
            assert!(when.holds < when.length, "{act:?}");
            let steps = || (0..=(when.length * 100.0) as u32).map(|i| i as f32 / 100.0);
            for t in steps() {
                let (a, b) = (Quake::at(when, t, None), Quake::at(when, t + 0.01, None));
                assert!((a.glows - b.glows).abs() < 0.06, "{act:?} {t}");
            }
            for plate in slabs() {
                let home = Vec3::new(plate.middle.x, 0.0, plate.middle.y);
                for secs in [-0.2, 0.0, when.length] {
                    let at = plate.placed(when, secs, None);
                    assert!(
                        at.translation.distance(home) < 1e-5,
                        "{act:?} {at:?} at {secs}"
                    );
                    assert!(at.rotation.angle_between(Quat::IDENTITY) < 2e-3, "{act:?}");
                }
                // Down before it sinks.
                if plate.thrown.is_some() {
                    let lies = plate.placed(when, when.sinks - 0.02, None).translation;
                    assert!(act == Act::Springs || lies.y.abs() < 1e-6, "{act:?} {lies}");
                }
            }
        }
        // A small one's: thrown no higher than it is tall, it is down as soon.
        let small = plates(&ground(0.008, None, &[]), 0.008, 0.024);
        let when = Act::Springs.times();
        for plate in small.iter().filter(|p| p.thrown.is_some()) {
            let lies = plate.placed(when, when.sinks, None).translation;
            assert!(lies.y.abs() < 1e-6, "{lies}");
        }
        assert!(Act::Comes.times().length < 0.6 * LENGTH);
    }

    #[test]
    fn its_plates_are_the_whole_of_the_ground_and_no_more() {
        let area = |p: &[Vec2]| measured(p).0;
        for room in [
            None,
            Some(Rect::new(-0.2, -0.01, 0.2, 0.2)),
            Some(Rect::new(-0.02, -0.2, 0.2, 0.03)),
        ] {
            let ground = ground(REACH, room, &[]);
            let plates = plates(&ground, REACH, TALL);
            assert!((20..90).contains(&plates.len()), "{}", plates.len());
            let all: f32 = plates.iter().map(|p| area(&p.corners)).sum();
            assert!((all / area(&ground) - 1.0).abs() < 1e-3, "{all}");
            if let Some(room) = room {
                let corners = plates
                    .iter()
                    .flat_map(|p| p.corners.iter().map(|c| *c + p.middle));
                for c in corners {
                    assert!(room.inflate(1e-6).contains(c), "{c}");
                }
            }
        }
    }

    /// Where areas stand at heights of their own, none of the ground broken is beyond the edge of the one
    /// it is in, and what is broken has no dent in it (`halved` cuts plates out of it).
    #[test]
    fn the_ground_broken_keeps_inside_an_area_with_an_edge() {
        let hook: Vec<Vec2> = [(-1, -1), (4, -1), (4, 1), (1, 1), (1, 4), (-1, 4)]
            .map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.012)
            .to_vec();
        for edge in [hook.clone(), hook.into_iter().rev().collect()] {
            let edge = [edge];
            let ground = ground(REACH, None, &edge);
            assert!(measured(&ground).0 / 2.0 > 0.0004);
            let n = ground.len();
            for (i, p) in ground.iter().enumerate() {
                assert!(crate::areas::holds(&edge, *p * 0.999), "{p}");
                let (a, b) = (ground[(i + 1) % n] - *p, ground[(i + 2) % n] - *p);
                assert!(a.perp_dot(b) >= -1e-9);
            }
        }
        // One with room for all of it is as without an edge.
        let far = [
            Vec2::NEG_ONE,
            Vec2::new(1.0, -1.0),
            Vec2::ONE,
            Vec2::new(-1.0, 1.0),
        ];
        assert_eq!(
            ground(REACH, None, &[far.to_vec()]),
            ground(REACH, None, &[])
        );
    }

    #[test]
    fn a_plate_lies_where_it_belongs_before_and_after() {
        let all = slabs();
        for plate in &all {
            let home = Vec3::new(plate.middle.x, 0.0, plate.middle.y);
            for (secs, cut) in [(0.0, None), (LENGTH, None), (3.9 + CUT, Some(3.9))] {
                let at = plate.placed(&TAKES, secs, cut);
                assert!(at.translation.distance(home) < 1e-5, "{at:?} at {secs}");
                assert!(at.rotation.angle_between(Quat::IDENTITY) < 2e-3, "{secs}");
                assert!((at.scale - 1.0).length() < 1e-4, "{secs}");
            }
        }
        // Those at the edge of it are hardly moved, so that no edge is seen.
        let shy: Vec<_> = all.iter().filter(|p| p.near == 0.0).collect();
        assert!(!shy.is_empty());
        for (plate, t) in shy.iter().flat_map(|p| moments().map(move |t| (p, t))) {
            let at = plate.placed(&TAKES, t, None);
            assert!(at.translation.y < 0.02 * REACH && at.scale.x == 1.0, "{t}");
        }
    }

    #[test]
    fn what_is_thrown_leaves_the_opening_and_comes_back_from_under_it() {
        let (thrown, left): (Vec<_>, Vec<_>) =
            slabs().into_iter().partition(|p| p.thrown.is_some());
        assert!(thrown.len() >= 8 && left.len() >= 8);
        for plate in &thrown {
            let high = moments()
                .map(|t| plate.placed(&TAKES, t, None).translation.y)
                .fold(0.0, f32::max);
            assert!(high > 0.15 * TALL && high < 1.2 * TALL, "{high}");
            // Down, beyond the opening, before the rest of it sinks; and under before it closes.
            let lies = plate.placed(&TAKES, TAKES.sinks - 0.05, None).translation;
            assert!(lies.y.abs() < 1e-6 && lies.xz().length() > TORN * REACH);
            let under = plate.placed(&TAKES, MENDS, None).translation.y;
            assert!(under < -THICK * REACH, "{under}");
        }
        // The others are thrown open round it: their inner side is raised.
        let near = left
            .iter()
            .max_by(|a, b| a.near.total_cmp(&b.near))
            .unwrap();
        let open = near.placed(&TAKES, BURSTS + 0.8, None);
        let out = near.middle.normalize();
        assert!((open.rotation * Vec3::new(-out.x, 0.0, -out.y)).y > 0.2);
        // Nothing jumps while it is seen.
        for plate in thrown.iter().chain(&left) {
            for t in moments().filter(|t| *t < TAKES.sinks) {
                let (a, b) = (
                    plate.placed(&TAKES, t, None),
                    plate.placed(&TAKES, t + 0.01, None),
                );
                assert!(a.translation.distance(b.translation) < 0.012, "{t}");
            }
        }
    }

    /// A mesh's triangles, as they are wound.
    fn triangles(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        let all: Vec<usize> = mesh.indices().unwrap().iter().collect();
        all.chunks(3)
            .map(|t| [t[0], t[1], t[2]].map(|i| Vec3::from_array(at[i])))
            .collect()
    }

    #[test]
    fn a_plate_has_on_it_what_is_printed_where_it_lies() {
        let from = Vec2::new(0.3, -0.1);
        let sheet = |a: Vec2, b: Vec2| Printed {
            on: vec![(
                [a, Vec2::new(a.x, b.y), b, Vec2::new(b.x, a.y)],
                Rect::new(0.0, 0.0, 1.0, 1.0),
            )],
            over: 0,
        };
        let picture = sheet(Vec2::new(-0.5, -0.5), Vec2::new(0.5, 0.5));
        let ground = ground(REACH, None, &[]);
        for plate in slabs() {
            let top = plate.printed(&picture, from).unwrap();
            let Some(VertexAttributeValues::Float32x2(uvs)) = top.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!()
            };
            let Some(VertexAttributeValues::Float32x3(at)) =
                top.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            for (uv, p) in uvs.iter().zip(at) {
                let on = Vec2::new(p[0], p[2]) + plate.middle + from;
                assert!((Vec2::from_array(*uv) - on - 0.5).length() < 1e-5);
            }
            assert!(top.attribute(Mesh::ATTRIBUTE_TANGENT).is_some());
            // It faces up, and the sides out.
            for [a, b, c] in triangles(&top) {
                assert!((b - a).cross(c - a).y > 0.0);
            }
            let middle = Vec3::NEG_Y * 0.4 * THICK * REACH;
            for [a, b, c] in triangles(&plate.body(true, &ground)) {
                let n = (b - a).cross(c - a);
                assert!(n.dot((a + b + c) / 3.0 - middle) > 0.0, "{a} {b} {c}");
            }
        }
        // Along the edge of what is broken there is no side, which would be a line round it.
        let sides = |p: &Plate, ground: &[Vec2]| triangles(&p.body(false, ground)).len();
        let outer = slabs().iter().map(|p| sides(p, &ground)).sum::<usize>();
        let all = slabs().iter().map(|p| sides(p, &[])).sum::<usize>();
        assert!(all >= outer + 2 * 28, "{all} {outer}");
        // Nothing of what is printed elsewhere.
        let elsewhere = sheet(Vec2::new(-0.5, -0.5), Vec2::new(-0.4, 0.5));
        assert!(
            slabs()
                .iter()
                .all(|p| p.printed(&elsewhere, from).is_none())
        );
    }

    #[test]
    fn what_stood_there_is_thrown_over_the_maw_and_comes_down_into_it() {
        let (from, maw) = (Vec3::new(0.002, 0.004, 0.0), Vec3::new(0.0, 0.07, 0.01));
        let at = |since: f32| swallowed(from, maw, 0.5 * TALL, 0.3, since);
        assert!(at(0.0).unwrap().translation.distance(from) < 1e-6);
        let takes = GULPS - BURSTS;
        let last = at(takes - 1e-4).unwrap();
        assert!(last.translation.distance(maw) < 1e-3, "{last:?}");
        assert!(last.scale.x < 0.5 && at(takes).is_none());
        let high = (0..100)
            .filter_map(|i| at(takes * i as f32 / 100.0))
            .map(|t| t.translation.y)
            .fold(0.0, f32::max);
        assert!((high - maw.y - 0.5 * TALL).abs() < 1e-3, "{high}");
        // Before the piece's head all the way up.
        for i in 0..=40 {
            let secs = BURSTS + TAKES.raise * i as f32 / 40.0;
            let head = maw.y * (1.0 - risen(&TAKES, secs).unwrap());
            assert!(
                at(secs - BURSTS).unwrap().translation.y > head - 0.02,
                "{i}"
            );
        }
    }

    #[test]
    fn the_piece_is_under_the_ground_until_it_bursts_out() {
        assert_eq!(risen(&TAKES, BURSTS - 0.01), None);
        assert_eq!(risen(&TAKES, BURSTS), Some(1.0));
        assert_eq!(risen(&TAKES, BURSTS + TAKES.raise), Some(0.0));
    }

    #[test]
    fn the_table_goes_on_as_the_piece_bursts_out_and_not_before() {
        let tick = Tick { seq: 4, stage: 2 };
        let scene = |secs, cut| {
            let element = Element::Breach(default(), Act::Takes);
            let mut rising = Rising::new("a".into(), REACH, TALL, element, 1);
            (rising.secs, rising.cut) = (secs, cut);
            let struck = Struck {
                tick,
                built: None,
                room: None,
                edge: Vec::new(),
            };
            (rising, struck)
        };
        let asks = |(rising, struck): &(Rising, Struck), tick| {
            goes_on(std::iter::once((rising, struck)), tick)
        };
        assert_eq!(asks(&scene(1.0, None), tick), Some(false));
        assert_eq!(asks(&scene(BURSTS, None), tick), Some(true));
        assert_eq!(asks(&scene(1.0, Some(0.9)), tick), Some(true));
        // Another stage is no business of its.
        assert_eq!(asks(&scene(1.0, None), Tick { seq: 4, stage: 3 }), None);
        assert_eq!(goes_on(std::iter::empty(), tick), None);
    }
}
