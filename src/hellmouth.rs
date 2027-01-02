//! A piece that is raised out of a burning shaft as it awakens, for a piece whose look says `hellmouth`
//! (format 110): the light fails to a dull red, five fires catch round the area one after another, and from
//! each a line of fire runs to the next but one, until a star of five points burns in a ring on the ground,
//! one point toward whoever looks. What the star has cut is stone, and it gives way ([`FALLS`]): the five
//! points of it first, each tipping in off its own tip, then the five-sided middle, down a shaft with a fire
//! far below. The middle comes up again out of that on a pillar, the piece standing on it, dark against the
//! fire (`RISE_AT`, for `RISE` seconds); its own `rises` clip plays as it comes level ([`STIRS`]), and it is
//! awake as the stone locks (`WAKES`): its torch is lit, where its look has one, a ring of fire rolls out
//! over the ground once and dies, and its shadow stands large in the smoke behind it. Then the points come
//! up into their places (`CLOSES`), the lines burn out, and nothing of it is left. It is told, waited for and
//! looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element` this is): a move played
//! meanwhile cuts it short, the camera is carried to it where it follows what is played, and a player who has
//! turned the pieces' motion off sees none of it.
//!
//! **Nothing is cut out of the board**, which is drawn whole and hides all that is under it. What is in the
//! shaft is where it is, as deep as it looks from everywhere and to each eye by itself, but is drawn *as if*
//! it lay just over the board, what is deeper under what is not (`over_board` in the shaders), and only where
//! the line of sight to it goes in at the mouth. The piece itself is hidden there, so its model is drawn a
//! second time for what of it is still under the ground ([`Shade`]), its skeleton and all; and a third, larger,
//! for its shadow.
//!
//! The stones are the board's own ground, its picture on them where they lie (`breach::Printed`).
//!
//! **What lies on the board keeps to the area** (`plot.rs`), and what stands in the air goes past it only
//! where that is clear. Drawn by three shaders of our own: the ground, the stones and the shaft, solid and one
//! mesh (`hellmouth/stone.wesl`); the piece under the ground, and its shadow (`hellmouth/shade.wesl`); and the
//! flames, the embers, the torch and the ring that rolls out (`hellmouth/fire.wesl`). The smoke is air
//! (`air.rs`).
//!
//! **Nothing in it flashes**: every light comes up once and dies down slowly.
//!
//! What is how strong when ([`Burning`]), the star's points and the stones' outlines ([`tip`], [`corner`],
//! [`slab`]), how a stone falls and comes up again ([`placed`]) and the meshes have no systems in them.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::air::{AirMaterial, Airs};
use crate::breach::Printed;
use crate::cast::{Faces, Looker};
use crate::environment::{Chosen, Environments};
use crate::masque::counted;
use crate::plot::{Plot, Plots};
use crate::rig::Rigs;
use crate::sea::{
    CUT, Element, Raises, Rising, Shared, Swell, about_its_foot, chance, linear, smooth,
};
use crate::umbra::scene_material;

const STONE_SHADER: &str = "shaders/hellmouth_stone.wesl";
const SHADE_SHADER: &str = "shaders/hellmouth_shade.wesl";
const FIRE_SHADER: &str = "shaders/hellmouth_fire.wesl";

// --- When ------------------------------------------------------------------------------------

/// How many points the star has.
pub const POINTS: usize = 5;
/// How many stones it cuts the ground into: its points, and its middle, the last.
pub const SLABS: usize = POINTS + 1;

/// When the first of the fires catches, how long after it the next does, and how long one takes.
const KINDLES: (f32, f32) = (0.35, 0.26);
const KINDLING: f32 = 0.7;
/// When the first line starts to run, how long after it the next does, and how long one runs.
const RUNS: (f32, f32) = (1.5, 0.13);
const RUNNING: f32 = 0.85;
/// From when until when the ring closes.
const RING: (f32, f32) = (1.9, 3.0);
/// When the first of the points gives way, how long after it the next does, and how long one falls.
pub const FALLS: f32 = 3.5;
const APART: f32 = 0.20;
const FALLING: f32 = 1.25;
/// When the middle does.
const MIDDLE: f32 = 4.65;
/// When the piece starts to be raised on it, and how long that takes.
pub const RISE_AT: f32 = 6.0;
pub const RISE: f32 = 2.4;
/// When the stone is level, which is when the piece is awake.
pub const WAKES: f32 = RISE_AT + RISE;
/// How long after it starts to be raised its own `rises` clip starts, which is a second or so long and would be
/// over while it is still deep in the shaft.
pub const STIRS: f32 = WAKES - 0.7 - RISE_AT;
/// How far down it is raised from, against how tall it is: 1 is just under the ground.
pub const DEEP: f32 = 1.65;
/// When the points start to come up again, how long after each the next does, and how long one takes.
pub const CLOSES: f32 = 10.7;
const RETURNS: (f32, f32) = (0.11, 1.05);
/// When the last of them is in its place.
const CLOSED: f32 = CLOSES + RETURNS.0 * (POINTS as f32 - 1.0) + RETURNS.1;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
pub const PLAYS: f32 = CLOSES + 1.7;
pub const HOLDS: f32 = CLOSES + 1.5;
pub const LENGTH: f32 = CLOSES + 2.3;

const DARK: Swell = Swell(0.0, 1.9, CLOSES + 0.3, LENGTH);
const STONE: Swell = Swell(1.7, FALLS - 0.2, CLOSED, LENGTH - 0.1);
const LINES: Swell = Swell(KINDLES.0, 1.6, CLOSES + 0.7, LENGTH - 0.2);
const GLOWS: Swell = Swell(FALLS, MIDDLE + 0.9, CLOSES + 0.1, CLOSED);
const TORCH: Swell = Swell(WAKES - 0.05, WAKES + 0.8, CLOSES + 0.2, LENGTH - 0.3);
const LOOMS: Swell = Swell(WAKES - 0.2, WAKES + 0.9, CLOSES - 0.1, CLOSES + 1.2);
const SMOKE: Swell = Swell(1.2, RISE_AT, CLOSES, LENGTH - 0.2);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Burning {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How far the ground has burned to stone.
    pub stone: f32,
    /// The fire of the star's lines and the ring; of the shaft; and of the torch.
    pub lines: f32,
    pub glows: f32,
    pub torch: f32,
    /// The ring that rolls out: how far it has (of all the way), and how strong it is.
    pub rolled: f32,
    pub rolls: f32,
    /// The piece's shadow in the smoke, and the smoke.
    pub looms: f32,
    pub smoke: f32,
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

/// How long the ring of fire takes to roll out.
const ROLLING: f32 = 1.7;

impl Burning {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Burning {
        let (then, left) = then(secs, cut);
        let since = (then - WAKES) / ROLLING;
        let out = (1.0 - since).clamp(0.0, 1.0);
        Burning {
            dark: DARK.at(then) * left,
            stone: STONE.at(then) * left,
            lines: LINES.at(then) * left,
            glows: GLOWS.at(then) * left,
            torch: TORCH.at(then) * left,
            // Fast at first, and slower as it dies.
            rolled: 1.0 - out * out,
            rolls: smooth(0.0, 0.16, since) * (1.0 - smooth(0.35, 1.0, since)) * left,
            looms: LOOMS.at(then) * left,
            smoke: SMOKE.at(then) * left,
            left,
        }
    }
}

/// How far the `which`th fire has caught, and how far the line from it has run.
fn kindled(which: usize, secs: f32) -> (f32, f32) {
    let i = which as f32;
    let (catches, runs) = (KINDLES.0 + KINDLES.1 * i, RUNS.0 + RUNS.1 * i);
    (
        smooth(catches, catches + KINDLING, secs),
        smooth(runs, runs + RUNNING, secs),
    )
}

/// The order the points fall in: as a pen would draw the star, from each to the next but one. They come up
/// again in the other.
const ORDER: [usize; POINTS] = [0, 3, 1, 4, 2];

/// When that stone gives way, and when it is on its way up again: none for the middle, which comes up with the
/// piece and stays.
fn moves(which: usize) -> (f32, Option<f32>) {
    match ORDER.get(which) {
        Some(nth) => (
            FALLS + APART * *nth as f32,
            Some(CLOSES + RETURNS.0 * (POINTS - 1 - nth) as f32),
        ),
        None => (MIDDLE, None),
    }
}

/// Whether any of it is out of its place, and the shaft is to be seen.
fn open(secs: f32) -> bool {
    (FALLS..CLOSED).contains(&secs)
}

// --- Where -----------------------------------------------------------------------------------

/// How far from the star's middle the five corners between its points are, its points being 1 from it.
const INNER: f32 = 0.381_966;

/// One of the star's points, 1 from its middle: the first is along x, which is toward whoever looks.
pub fn tip(which: usize) -> Vec2 {
    Vec2::from_angle(TAU * which as f32 / POINTS as f32)
}

/// The corner between that point and the next, where two lines cross.
pub fn corner(which: usize) -> Vec2 {
    Vec2::from_angle(TAU * (which as f32 + 0.5) / POINTS as f32) * INNER
}

/// The outline of one of the stones: a point's three corners, the one at its tip first; or the middle's five.
pub fn slab(which: usize) -> Vec<Vec2> {
    if which < POINTS {
        vec![tip(which), corner(which), corner(which + POINTS - 1)]
    } else {
        (0..POINTS).map(corner).collect()
    }
}

/// The edge of all of it, point by point and the corners between.
pub fn outline() -> Vec<Vec2> {
    (0..POINTS).flat_map(|i| [tip(i), corner(i)]).collect()
}

/// How large it is, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Size {
    /// How tall the piece is.
    tall: f32,
    /// How far the star's points are from its middle.
    star: f32,
    /// How deep the shaft is, and how thick the stones are.
    deep: f32,
    thick: f32,
}

impl Size {
    /// For a piece that reaches so far and is so tall, where the nearest of the star's points would come to the
    /// edge of the area so far out: as large as fits, but the piece is to stand on the middle of it, and no
    /// larger than a star is still seen whole.
    fn of(reach: f32, tall: f32, room: f32) -> Size {
        let least = reach * 2.1;
        Size {
            tall,
            star: (room * 0.95).clamp(least, (tall * 0.95).max(least)),
            deep: tall * 1.75,
            thick: tall * 0.10,
        }
    }
}

/// How far out of an area a star of five points may go, one of them this way.
fn fits(plot: &Plot, way: Vec2) -> f32 {
    (0..POINTS)
        .map(|i| plot.ends(way.rotate(tip(i))))
        .fold(f32::MAX, f32::min)
}

/// How far something has fallen `since` it gave way that is `deep` down after `FALLING`: it starts down a
/// little, holds, and then goes, faster and faster.
fn fallen(since: f32, deep: f32) -> f32 {
    const HOLDS: f32 = 0.28;
    let gives = 0.008 * deep * smooth(0.0, 0.10, since);
    let goes = ((since - HOLDS) / (FALLING - HOLDS)).clamp(0.0, 1.0);
    gives + (deep - 0.008 * deep) * goes * goes
}

/// How far a point tips, at the most (radians).
const TIPS: f32 = 1.15;

/// How far down one of the stones is, and how far it is tipped (radians).
fn sunk(which: usize, secs: f32, size: Size) -> (f32, f32) {
    let (gives, returns) = moves(which);
    let since = (secs - gives).max(0.0);
    let Some(returns) = returns else {
        // The middle: down level but for a lurch, and up again under the piece.
        if secs >= RISE_AT {
            let up = smooth(RISE_AT, RISE_AT + RISE, secs);
            return (size.tall * DEEP * (1.0 - up), 0.0);
        }
        return (
            fallen(since, size.deep),
            0.34 * smooth(0.20, FALLING, since),
        );
    };
    if secs >= returns {
        let to_go = 1.0 - ((secs - returns) / RETURNS.1).clamp(0.0, 1.0);
        // It slows as it comes, and levels last.
        return (size.deep * to_go.powf(2.2), TIPS * to_go.powf(1.5));
    }
    (
        fallen(since, size.deep),
        TIPS * smooth(0.0, FALLING * 0.85, since),
    )
}

/// How one of the stones is turned, and how far it is moved then, in metres from the star's middle, the first of
/// its points being `faces`ward.
fn placed(which: usize, secs: f32, size: Size, faces: Vec2) -> (Quat, Vec3) {
    let (down, tipped) = sunk(which, secs, size);
    let level = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
    let (way, hinge) = if which < POINTS {
        // In off its tip: its other end goes down first.
        let out = faces.rotate(tip(which));
        (level(out), level(out * size.star * 0.94))
    } else {
        (level(faces.rotate(Vec2::from_angle(0.7))), Vec3::ZERO)
    };
    let turned = Quat::from_axis_angle(way.cross(Vec3::Y).normalize_or(Vec3::Z), tipped);
    (turned, hinge - turned * hinge - Vec3::Y * down)
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Mouth {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far the star's points are from its middle, and how deep
    /// the shaft is.
    pub size: Vec4,
    /// How far the ground has burned to stone, how strong the lines burn and the shaft glows, and what is left of
    /// all of it.
    pub goes: Vec4,
    /// Which way the star's first point is (radians), how thick the stones are, whether the shaft is open, and
    /// how dark the room is.
    pub lays: Vec4,
    /// Of each point: how far its fire has caught and its line has run; and, of the first, how far the ring has
    /// closed.
    pub runs: [Vec4; POINTS],
    /// The ring that rolls out: how far from the middle it is, in metres, and how strong; how strong the piece's
    /// shadow in the smoke is; and whether what is drawn is that (1), or the piece under the ground (0).
    pub rolls: Vec4,
    /// Where the torch is from the foot, and how strong it burns.
    pub torch: Vec4,
    /// The paint of the fire, and of the glow in the depth, linear.
    pub light: Vec4,
    pub deep: Vec4,
    /// Where the board's picture is at the foot, and how far it goes on to the metre, along and across; and what
    /// it is tinted, its last 0 where there is none.
    pub print: Vec4,
    pub tint: Vec4,
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
    /// Of each stone: how it is turned (a quaternion); and how far it is moved, and how far it goes on downward
    /// under itself.
    pub turned: [Vec4; SLABS],
    pub moved: [Vec4; SLABS],
}

scene_material!(
    /// The ground's, the stones' and the shaft's: solid, so drawn before the rest and into the depth buffer; but
    /// after the mist that lies over the edge of a map (`map_zoom/veil.rs`), which it burns through.
    StoneMaterial,
    mouth: Mouth,
    true,
    STONE_SHADER,
    3.2,
    None,
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    print: Handle<Image>
);
scene_material!(
    /// The piece's own model's where it is under the ground, and its shadow's in the smoke, which `rolls` says it
    /// is: over the smoke, for that is what it is in.
    ShadeMaterial,
    mouth: Mouth,
    true,
    SHADE_SHADER,
    4.0,
    Some(Face::Back),
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The flames', the embers', the torch's and the sparks'.
    FireMaterial,
    mouth: Mouth,
    true,
    FIRE_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many flames stand along the lines, round the ring, at the points and along the mouth's edge; how many
/// embers and sparks there are; the flames of the torch, and the light about it; and the flames that roll out.
const FIRES: [u32; 9] = [170, 90, 15, 80, 300, 70, 3, 1, 150];
/// Those of them that stand in a row, each told where in it.
const ROWS: [usize; 6] = [0, 1, 2, 3, 6, 8];

/// How far in from its outline the top of a stone is, which is worn round, against how far out the star's points
/// are; and how thick a stone is against that, for which way its faces face.
const WORN: f32 = 0.012;
const THICK: f32 = 0.11;
/// How many pieces each side of a stone is broken in.
const BROKEN: u32 = 6;

/// Corners of a mesh as it is built: where each is, which way it faces, what it is of (`KIND_...` in
/// `stone.wesl`) and which of those, and two numbers of its own.
#[derive(Default)]
struct Shape {
    at: Vec<[f32; 3]>,
    faces: Vec<[f32; 3]>,
    kinds: Vec<[f32; 2]>,
    own: Vec<[f32; 2]>,
}

const KIND_GROUND: f32 = 0.0;
const KIND_WALL: f32 = 1.0;
const KIND_FLOOR: f32 = 2.0;
const KIND_STONE: f32 = 3.0;

impl Shape {
    /// A triangle, each of its corners with its own two numbers.
    fn face(&mut self, corners: [(Vec3, [f32; 2]); 3], faces: Vec3, kind: [f32; 2]) {
        for (at, own) in corners {
            self.at.push(at.to_array());
            self.faces.push(faces.to_array());
            self.kinds.push(kind);
            self.own.push(own);
        }
    }

    /// A stone: its top, worn round at its edge, and its sides and its underside, broken. `own` is 1 for what goes
    /// on downward with it where it stands on a pillar.
    fn stone(&mut self, which: usize) {
        let round = slab(which);
        let middle = incentre(&round);
        // How far its edges are from its middle, all of them alike.
        let side = (round[1] - round[0]).normalize();
        let inner = side.perp_dot(middle - round[0]).abs();
        let inset = |p: Vec2, by: f32| p.lerp(middle, by / inner);
        let edge: Vec<Vec2> = (0..round.len())
            .flat_map(|i| {
                let (a, b) = (round[i], round[(i + 1) % round.len()]);
                (0..BROKEN).map(move |k| a.lerp(b, k as f32 / BROKEN as f32))
            })
            .collect();
        let n = edge.len();
        let rough = |i: usize, row: u32| chance((which * 400 + (i % n) * 4) as u32 + row + 7000);
        let corner = |i: usize, row: u32| {
            let p = edge[i % n];
            match row {
                0 => inset(p, WORN).extend(0.0),
                1 => p.extend(-0.16),
                2 => inset(p, 0.016 * rough(i, 0)).extend(-0.45 - 0.14 * rough(i, 1)),
                _ => inset(p, 0.034 * rough(i, 2)).extend(-0.88 - 0.24 * rough(i, 3)),
            }
            .xzy()
        };
        let kind = [KIND_STONE, which as f32];
        let mut add = |corners: [(Vec3, f32); 3]| {
            let [a, b, c] = corners.map(|(p, _)| p * Vec3::new(1.0, THICK, 1.0));
            let out = (b - a).cross(c - a).normalize_or(Vec3::Y);
            // Outward, whichever way round the outline goes.
            let from = (a + b + c) / 3.0 - Vec3::new(middle.x, -0.5 * THICK, middle.y);
            let out = if out.dot(from) < 0.0 { -out } else { out };
            self.face(corners.map(|(p, low)| (p, [low, 0.0])), out, kind);
        };
        for i in 0..n {
            for row in 0..3 {
                let low = |row: u32| if row == 3 { 1.0 } else { 0.0 };
                let [a, b] = [i, i + 1].map(|i| (corner(i, row), low(row)));
                let [c, d] = [i, i + 1].map(|i| (corner(i, row + 1), low(row + 1)));
                add([a, c, b]);
                add([b, c, d]);
            }
            let [top, under] = [0.0, -1.0].map(|y| Vec3::new(middle.x, y, middle.y));
            add([(corner(i, 0), 0.0), (corner(i + 1, 0), 0.0), (top, 0.0)]);
            add([(corner(i, 3), 1.0), (corner(i + 1, 3), 1.0), (under, 1.0)]);
        }
    }

    fn mesh(self) -> Mesh {
        let indices = (0..self.at.len() as u32).collect();
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.faces)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.kinds)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.own)
        .with_inserted_indices(Indices::U32(indices));
        about_its_foot(mesh)
    }
}

/// The middle of the round that touches every side of a triangle, or of a polygon whose corners are as far from
/// its middle as each other.
fn incentre(round: &[Vec2]) -> Vec2 {
    if let [a, b, c] = *round {
        let (of_a, of_b, of_c) = (b.distance(c), a.distance(c), a.distance(b));
        return (a * of_a + b * of_b + c * of_c) / (of_a + of_b + of_c);
    }
    round.iter().sum::<Vec2>() / round.len() as f32
}

/// The ground (from corner to corner of the area's picture, 0 to 1), and, the star's points 1 from its middle and
/// its first along x, the shaft's walls and its floor, 1 deep, and the stones, 1 thick. A wall's own two numbers
/// are how far round the edge it is, and how far down.
fn works() -> Mesh {
    let mut shape = Shape::default();
    let level = |x: f32, z: f32| (Vec3::new(x, 0.0, z), [0.0; 2]);
    let [a, b, c, d] = [
        level(0.0, 0.0),
        level(0.0, 1.0),
        level(1.0, 1.0),
        level(1.0, 0.0),
    ];
    let ground = [KIND_GROUND, 0.0];
    shape.face([a, b, c], Vec3::Y, ground);
    shape.face([a, c, d], Vec3::Y, ground);
    let edge = outline();
    let mut round = 0.0;
    for (i, a) in edge.iter().enumerate() {
        let b = edge[(i + 1) % edge.len()];
        let long = a.distance(b);
        let at = |p: Vec2, far: f32, down: f32| (Vec3::new(p.x, -down, p.y), [far, down]);
        let along = (b - *a) / long;
        // Into the shaft.
        let faces = Vec3::new(-along.y, 0.0, along.x);
        let [low, high] = [1.0, 0.0].map(|down| [at(*a, round, down), at(b, round + long, down)]);
        let wall = [KIND_WALL, i as f32];
        shape.face([high[0], low[0], high[1]], faces, wall);
        shape.face([high[1], low[0], low[1]], faces, wall);
        let floor = [low[0], low[1], at(Vec2::ZERO, 0.0, 1.0)];
        shape.face(floor, Vec3::Y, [KIND_FLOOR, 0.0]);
        round += long;
    }
    for which in 0..SLABS {
        shape.stone(which);
    }
    shape.mesh()
}

/// Which joint of its skeleton carries what is at that place of a model: the one that holds the nearest of its
/// corners the most.
fn carries(mesh: &Mesh, at: Vec3) -> Option<usize> {
    let Some(VertexAttributeValues::Float32x3(places)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let Some(VertexAttributeValues::Uint16x4(joints)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
    else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x4(holds)) =
        mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)
    else {
        return None;
    };
    let away = |p: &[f32; 3]| Vec3::from(*p).distance_squared(at);
    let (nearest, _) =
        (places.iter().enumerate()).min_by(|a, b| away(a.1).total_cmp(&away(b.1)))?;
    let (joints, holds) = (joints.get(nearest)?, holds.get(nearest)?);
    let most = (0..4).max_by(|a, b| holds[*a].total_cmp(&holds[*b]))?;
    Some(joints[most] as usize)
}

/// Where the board's picture is at a scene's foot, and how far it goes on to the metre, the map drawn so many
/// times its own size: none where nothing is printed there.
fn lies_on(sheet: &Printed, foot: Vec2, scale: f32) -> Option<Vec4> {
    sheet.on.iter().find_map(|(corners, shows)| {
        let low = corners.iter().copied().reduce(Vec2::min)?;
        let high = corners.iter().copied().reduce(Vec2::max)?;
        let size = (high - low).max(Vec2::splat(1e-6));
        let on = (foot - low) / size;
        let there = on.cmpge(Vec2::ZERO).all() && on.cmple(Vec2::ONE).all();
        let (at, by) = (shows.min + on * shows.size(), shows.size() / size / scale);
        there.then(|| Vec4::new(at.x, at.y, by.x, by.y))
    })
}

// --- The scene -------------------------------------------------------------------------------

/// The fire's light, and that of the glow in the depth, where a look gives none.
const LIGHT: [f32; 3] = [1.0, 0.42, 0.10];
const GLOW: [f32; 3] = [1.0, 0.24, 0.05];
/// What is left of the room's light.
const DULL: [f32; 3] = [1.0, 0.16, 0.08];
/// How bright the fires of the shaft are on the piece, against the environment's own light on the table; the
/// torch's light; and what is left of the room's.
const LIT: f32 = 0.55;
const BRIGHT: f32 = 0.60;
const LEFT: f32 = 0.06;
/// The smoke: how high it stands against how tall the piece is, how thick (how much of the light through as much
/// of it as it reaches is lost, as a power of e), and its color.
const HIGH: f32 = 1.9;
const THICKNESS: f32 = 1.5;
const SMOKY: Vec3 = Vec3::new(0.0085, 0.0040, 0.0034);

/// What a scene is drawn with, on its `Rising`.
#[derive(Component, Debug, Clone)]
struct Told {
    /// What of it does not change.
    base: Mouth,
    size: Size,
    smoke: Handle<AirMaterial>,
    stone: Handle<StoneMaterial>,
    /// The piece under the ground, and its shadow.
    shades: [Handle<ShadeMaterial>; 2],
    fire: Handle<FireMaterial>,
}

/// One of its lamps, with its intensity at its brightest.
#[derive(Component, Debug, Clone, Copy)]
enum Lamp {
    /// The shaft's light, to the left (-1) or the right (1) of the piece.
    Shaft(f32, f32),
    Torch(f32),
    /// What is left of the room's, over it.
    Dull(f32),
}

/// The piece's model drawn a second and a third time (`shade.wesl`), for that scene: under what it is drawn for,
/// so that it is moved with it.
#[derive(Component, Debug, Clone, Copy)]
struct Shade(Entity);

/// A scene whose piece has its [`Shade`]s; and what carries its torch: a joint of its skeleton, and where the
/// torch is from that.
#[derive(Component, Debug, Clone, Copy, Default)]
struct Shaded(Option<(Entity, Vec3)>);

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    stones: ResMut<'w, Assets<StoneMaterial>>,
    shades: ResMut<'w, Assets<ShadeMaterial>>,
    fires: ResMut<'w, Assets<FireMaterial>>,
}

/// What is printed on a board, by whom, in what.
type Prints = (
    &'static Printed,
    &'static MeshMaterial3d<StandardMaterial>,
    &'static ChildOf,
);

/// Gives the scene that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<crate::map_zoom::Zooms>>,
    (prints, plain): (Query<Prints>, Option<Res<Assets<StandardMaterial>>>),
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, rising, foot, on) in &begun {
        let Element::Hellmouth(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        let faces = looker.lies(world, rising);
        let (reach, tall) = (rising.reach, rising.tall);
        let size = Size::of(reach, tall, fits(&plot, faces.0));
        // The board's own picture there, with what it is tinted.
        let print = (prints.iter())
            .filter(|(sheet, _, of)| sheet.over == 0 && of.0 == on.0)
            .find_map(|(sheet, material, _)| {
                let lies = lies_on(sheet, foot.translation.xz(), rising.view.scale)?;
                let material = plain.as_ref()?.get(&material.0)?;
                let tint = material.base_color.to_linear().to_vec3();
                Some((lies, tint, material.base_color_texture.clone()?))
            });
        let base = Mouth {
            size: Vec4::new(reach, tall, size.star, size.deep),
            lays: Vec4::new(faces.0.to_angle(), size.thick, 0.0, 0.0),
            light: linear(look.light.unwrap_or(LIGHT)).extend(0.0),
            deep: linear(look.deep.unwrap_or(GLOW)).extend(0.0),
            print: print.as_ref().map_or(Vec4::ZERO, |(lies, ..)| *lies),
            tint: print
                .as_ref()
                .map_or(Vec4::ZERO, |(_, tint, _)| tint.extend(1.0)),
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (smoke, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Smoke"), air, ChildOf(entity)));
        let stone = makers.stones.add(StoneMaterial {
            mouth: base,
            noise: noise(),
            inside: inside(),
            print: print.map_or_else(Handle::default, |(.., picture)| picture),
        });
        commands.spawn((
            Name::new("The star, its stones and the shaft"),
            Mesh3d(meshes.add(works())),
            MeshMaterial3d(stone.clone()),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let shades = [0.0, 1.0].map(|looms| {
            makers.shades.add(ShadeMaterial {
                mouth: Mouth {
                    rolls: Vec4::new(0.0, 0.0, 0.0, looms),
                    ..base
                },
                noise: noise(),
                inside: inside(),
            })
        });
        let fire = makers.fires.add(FireMaterial {
            mouth: base,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Flames and embers"),
            Mesh3d(meshes.add(counted(&FIRES, &ROWS))),
            MeshMaterial3d(fire.clone()),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        commands.entity(entity).insert((
            faces,
            Told {
                base,
                size,
                smoke,
                stone,
                shades,
                fire,
            },
        ));
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = reach.max(tall * 0.6);
        let lumens = lux * 2.0 * TAU * away * away;
        let mut lamp = |name: &'static str, lamp: Lamp, color: [f32; 3]| {
            commands.spawn((
                Name::new(name),
                lamp,
                PointLight {
                    color: Color::srgb(color[0], color[1], color[2]),
                    intensity: 0.0,
                    range: away * 4.0,
                    ..default()
                },
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        };
        let (light, deep) = (look.light.unwrap_or(LIGHT), look.deep.unwrap_or(GLOW));
        lamp("The shaft's light", Lamp::Shaft(-1.0, lumens * LIT), deep);
        lamp("The shaft's light", Lamp::Shaft(1.0, lumens * LIT), light);
        // As a flame's is, whatever its paint: of the fire's alone, all that is pale on the piece was pink.
        let flame = std::array::from_fn(|i| 0.5 * (light[i] + LIGHT[i]));
        lamp("The torch's light", Lamp::Torch(lumens * BRIGHT), flame);
        // Farther off, so the more of them.
        lamp("What is left", Lamp::Dull(lumens * LEFT * 4.0), DULL);
    }
}

/// What a piece is drawn with: no line round it nor a glow.
type Parts = (&'static Mesh3d, Option<&'static SkinnedMesh>);

/// Draws the piece of a scene again in its shades, once it is there and has its skeleton; and takes them off it
/// as the scene ends.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn shade(
    mut commands: Commands,
    rigs: Option<Res<Rigs>>,
    meshes: Res<Assets<Mesh>>,
    binds: Option<Res<Assets<SkinnedMeshInverseBindposes>>>,
    scenes: Query<(Entity, &Rising, &Told, &Raises), Without<Shaded>>,
    children: Query<&Children>,
    parts: Query<Parts, With<MeshMaterial3d<StandardMaterial>>>,
    shades: Query<(Entity, &Shade)>,
    living: Query<(), With<Told>>,
) {
    for (entity, of) in &shades {
        if !living.contains(of.0) {
            commands.entity(entity).despawn();
        }
    }
    for (scene, rising, told, piece) in &scenes {
        let Element::Hellmouth(look) = &rising.element else {
            continue;
        };
        let drawn: Vec<_> = std::iter::once(piece.0)
            .chain(children.iter_descendants(piece.0))
            .filter_map(|part| Some((part, parts.get(part).ok()?)))
            .collect();
        let bare = |(_, (mesh, skin)): &(Entity, (&Mesh3d, Option<&SkinnedMesh>))| {
            skin.is_none() && rigs.as_ref().is_some_and(|r| r.is_skinned(mesh.id()))
        };
        // Not before it is needed: all of it is there by then.
        if rising.secs < WAKES - RISE - 1.0 || drawn.is_empty() || drawn.iter().any(bare) {
            continue;
        }
        for (part, (mesh, skin)) in &drawn {
            for (name, material) in
                [("Under the ground", 0), ("Its shadow", 1)].map(|(n, i)| (n, &told.shades[i]))
            {
                let mut made = commands.spawn((
                    Name::new(name),
                    Shade(scene),
                    Mesh3d(mesh.0.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::IDENTITY,
                    Visibility::Inherited,
                    NotShadowCaster,
                    NoFrustumCulling,
                    Pickable::IGNORE,
                    ChildOf(*part),
                ));
                if let Some(skin) = skin {
                    made.insert((*skin).clone());
                }
            }
        }
        let carried = look.torch.and_then(|torch| {
            let (_, (mesh, skin)) = drawn.first()?;
            let (skin, torch) = ((*skin)?, Vec3::from(torch));
            let joint = carries(meshes.get(&mesh.0)?, torch)?;
            let bind = binds.as_ref()?.get(&skin.inverse_bindposes)?.get(joint)?;
            Some((*skin.joints.get(joint)?, bind.transform_point3(torch)))
        });
        commands.entity(scene).insert(Shaded(carried));
    }
}

/// What the shaders are told of a scene now: its foot there, its torch so far from that, if it has one.
fn told(rising: &Rising, told: &Told, faces: Vec2, foot: Vec3, torch: Option<Vec3>) -> Mouth {
    let (base, size) = (told.base, told.size);
    let now = Burning::at(rising.secs, rising.cut);
    let (then, _) = then(rising.secs, rising.cut);
    let is_open = if open(then) { 1.0 } else { 0.0 };
    let reached = (base.keeps.y * 0.9).clamp(size.star * 1.3, size.star * 2.2);
    let mut mouth = Mouth {
        foot: foot.extend(rising.secs),
        goes: Vec4::new(now.stone, now.lines, now.glows, now.left),
        lays: Vec4::new(base.lays.x, base.lays.y, is_open, now.dark),
        runs: std::array::from_fn(|i| {
            let (caught, run) = kindled(i, then);
            let round = if i == 0 {
                smooth(RING.0, RING.1, then)
            } else {
                0.0
            };
            Vec4::new(caught, run, round, 0.0)
        }),
        rolls: Vec4::new(
            size.star * INNER + (reached - size.star * INNER) * now.rolled,
            now.rolls,
            now.looms,
            0.0,
        ),
        torch: torch.map_or(Vec4::ZERO, |at| at.extend(now.torch)),
        ..base
    };
    for which in 0..SLABS {
        let (turned, moved) = placed(which, then, size, faces);
        // It stands on a pillar as it comes up, and did not as it fell.
        let goes_on = if which == POINTS && then >= RISE_AT {
            size.deep
        } else {
            0.0
        };
        mouth.turned[which] = Vec4::from(turned);
        mouth.moved[which] = moved.extend(goes_on);
    }
    mouth
}

/// Draws the scene round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    makers: Option<Makers>,
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces, &Told, Option<&Shaded>)>,
    joints: Query<&GlobalTransform, Without<Rising>>,
    mut lamps: Query<(&Lamp, &ChildOf, &mut Transform, &mut PointLight)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    let torch_of = |rising: &Rising, foot: Vec3, shaded: Option<&Shaded>| {
        let carried = shaded.and_then(|s| s.0);
        let held =
            carried.and_then(|(joint, at)| Some(joints.get(joint).ok()?.transform_point(at)));
        held.map(|at| at - foot).or(rising.eyes.first().copied())
    };
    for (rising, foot, faces, scene, shaded) in &scenes {
        let Element::Hellmouth(look) = &rising.element else {
            continue;
        };
        let foot = foot.translation();
        let torch = torch_of(rising, foot, shaded);
        let mouth = told(rising, scene, faces.0, foot, torch);
        if let Some(mut m) = makers.stones.get_mut(&scene.stone) {
            m.mouth = mouth;
        }
        if let Some(mut m) = makers.fires.get_mut(&scene.fire) {
            m.mouth = mouth;
        }
        for (looms, shade) in scene.shades.iter().enumerate() {
            if let Some(mut m) = makers.shades.get_mut(shade) {
                m.mouth = mouth;
                m.mouth.rolls.w = looms as f32;
            }
        }
        let now = Burning::at(rising.secs, rising.cut);
        let (reach, tall) = (rising.reach, rising.tall);
        airs.now(&scene.smoke, foot, rising.secs, |air| {
            let wide = air.fills(reach) * 1.1;
            air.shape = Vec4::new(wide, wide * 1.1, 0.0, tall * HIGH);
            air.body = SMOKY.extend(THICKNESS * now.smoke / wide);
            air.moves = Vec4::new(
                0.05 * rising.secs,
                0.16 * tall * rising.secs,
                1.0 / wide,
                0.62,
            );
            air.grain.y = 0.75;
            air.lays = Vec4::new(0.25, 0.25, 0.0, 0.5);
            let deep = linear(look.deep.unwrap_or(GLOW));
            let under = 0.05 * now.lines + 0.15 * now.glows;
            air.lit(0, Vec3::ZERO, tall * 1.3, deep * under);
            let light = linear(look.light.unwrap_or(LIGHT));
            let at = torch.unwrap_or(Vec3::Y * tall);
            air.lit(1, at, tall * 0.8, light * 0.18 * mouth.torch.w);
        });
    }
    for (lamp, of, mut at, mut light) in &mut lamps {
        let Ok((rising, foot, faces, _, shaded)) = scenes.get(of.0) else {
            continue;
        };
        let now = Burning::at(rising.secs, rising.cut);
        let (reach, tall) = (rising.reach, rising.tall);
        let toward = faces.0;
        let wide = reach.max(tall * 0.45);
        let (bright, to) = match lamp {
            Lamp::Shaft(side, lumens) => {
                // Beside it and a little behind, whoever looks from wherever: it stands dark before them. And under
                // the ground, which is then not lit by it: only what looks down into the shaft is.
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.15 - toward * 0.75) * wide;
                let burns = now.glows.max(0.35 * now.lines);
                (lumens * burns, Vec3::new(level.x, -tall * 0.10, level.y))
            }
            Lamp::Torch(lumens) => {
                let torch = torch_of(rising, foot.translation(), shaded);
                let there = if torch.is_some() { now.torch } else { 0.0 };
                let before = Vec3::new(toward.x, 0.0, toward.y) * wide * 0.5;
                let over = torch.unwrap_or(Vec3::Y * tall) + Vec3::Y * tall * 0.22;
                (lumens * there, over + before)
            }
            Lamp::Dull(lumens) => {
                let level = toward * tall * 0.8;
                (lumens * now.dark, Vec3::new(level.x, tall * 2.4, level.y))
            }
        };
        at.translation = to;
        light.intensity = bright;
    }
}

pub struct HellmouthPlugin;

impl Plugin for HellmouthPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                STONE_SHADER,
                include_bytes!("hellmouth/stone.wesl").as_slice(),
            ),
            (
                SHADE_SHADER,
                include_bytes!("hellmouth/shade.wesl").as_slice(),
            ),
            (
                FIRE_SHADER,
                include_bytes!("hellmouth/fire.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<StoneMaterial>::default(),
            MaterialPlugin::<ShadeMaterial>::default(),
            MaterialPlugin::<FireMaterial>::default(),
        ))
        .add_systems(Update, (gather, shade, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// For a piece that stands 80 mm tall, in an area with room for it.
    fn size() -> Size {
        Size::of(0.030, 0.08, 0.08)
    }

    #[test]
    fn the_star_is_whole_before_its_stones_fall_and_nothing_of_it_is_left() {
        let start = Burning::at(0.0, None);
        assert_eq!(
            start,
            Burning {
                left: 1.0,
                ..default()
            }
        );
        let last = POINTS - 1;
        // The fires catch before the lines run, one after another, and all of it burns before any of it falls.
        assert!(kindled(last, RUNS.0).0 > 0.0 && kindled(0, KINDLES.0 + KINDLING).0 == 1.0);
        for i in 1..POINTS {
            let catches = KINDLES.0 + KINDLES.1 * i as f32;
            assert!(kindled(i, catches).0 == 0.0 && kindled(i - 1, catches).0 > 0.0);
        }
        assert_eq!(kindled(last, FALLS - 0.3), (1.0, 1.0));
        const { assert!(RING.1 < FALLS && FALLS + APART * 4.0 + 0.3 < MIDDLE) };
        // The middle is out of sight before the piece comes up on it; and that is up before the points are.
        const { assert!(MIDDLE + FALLING <= RISE_AT && RISE_AT + STIRS < WAKES && WAKES < CLOSES) };
        const { assert!(CLOSED < LENGTH && HOLDS < PLAYS && PLAYS < LENGTH) };
        let whole = Burning::at(FALLS, None);
        assert_eq!((whole.dark, whole.stone, whole.lines), (1.0, 1.0, 1.0));
        assert_eq!((whole.glows, whole.torch, whole.rolls), (0.0, 0.0, 0.0));
        let end = Burning::at(LENGTH, None);
        assert_eq!((end.dark, end.stone, end.lines), (0.0, 0.0, 0.0));
        assert_eq!((end.glows, end.torch, end.rolls), (0.0, 0.0, 0.0));
        assert_eq!((end.looms, end.smoke), (0.0, 0.0));
    }

    #[test]
    fn the_scene_cut_short_fades_from_where_it_was() {
        let cut = WAKES + 0.5;
        let mut last = Burning::at(cut, Some(cut));
        assert_eq!(last, Burning::at(cut, None));
        for i in 1..=20 {
            let now = Burning::at(cut + CUT * i as f32 / 20.0, Some(cut));
            assert!(now.dark <= last.dark && now.left <= last.left && now.torch <= last.torch);
            assert_eq!(now.rolled, last.rolled);
            last = now;
        }
        assert_eq!((last.dark, last.left, last.glows), (0.0, 0.0, 0.0));
        assert_eq!((last.torch, last.rolls), (0.0, 0.0));
    }

    #[test]
    fn nothing_in_it_flashes() {
        let of = |t: f32| {
            let b = Burning::at(t, None);
            [b.lines, b.glows, b.torch, b.rolls, b.looms]
        };
        let mut ups = [0; 5];
        for (before, t) in moments().zip(moments().skip(1)) {
            for (i, (was, is)) in of(before).into_iter().zip(of(t)).enumerate() {
                assert!((is - was).abs() < 0.08, "{i} at {t}");
                ups[i] += u32::from(was == 0.0 && is > 0.0);
            }
        }
        // Each comes up once.
        assert_eq!(ups, [1; 5]);
    }

    /// The line that runs from that point, as the shaders have it: to the next but one.
    fn line(which: usize) -> (Vec2, Vec2) {
        (tip(which), tip(which + 2))
    }

    #[test]
    fn one_point_is_toward_whoever_looks_and_each_line_runs_to_the_next_but_one() {
        assert!((tip(0) - Vec2::X).length() < 1e-6);
        for i in 0..POINTS {
            let (from, to) = line(i);
            assert_eq!(from, tip(i));
            assert!((to - tip((i + 2) % POINTS)).length() < 1e-5);
            // It goes by both corners that it makes with the others.
            let along = (to - from).normalize();
            for corner in [corner(i), corner(i + 1)] {
                assert!(along.perp_dot(corner - from).abs() < 1e-5, "{i}");
            }
        }
    }

    #[test]
    fn the_stones_are_all_of_the_star_and_lie_beside_one_another() {
        let area = |round: &[Vec2]| {
            let twice: f32 = (0..round.len())
                .map(|i| round[i].perp_dot(round[(i + 1) % round.len()]))
                .sum();
            twice.abs() / 2.0
        };
        let stones: f32 = (0..SLABS).map(|i| area(&slab(i))).sum();
        assert!((stones - area(&outline())).abs() < 1e-5);
        for which in 0..SLABS {
            let round = slab(which);
            // Each is hollow nowhere, and reaches as far from its middle on every side.
            let middle = incentre(&round);
            let turns = (0..round.len()).map(|i| {
                let [a, b, c] = [0, 1, 2].map(|k| round[(i + k) % round.len()]);
                (b - a).perp_dot(c - b)
            });
            assert!(turns.clone().all(|t| t > 0.0) || turns.clone().all(|t| t < 0.0));
            let off = (0..round.len()).map(|i| {
                let (a, b) = (round[i], round[(i + 1) % round.len()]);
                (b - a).normalize().perp_dot(middle - a).abs()
            });
            let (low, high) = off.fold((1f32, 0f32), |(l, h), x| (l.min(x), h.max(x)));
            assert!(high - low < 1e-5 && low > WORN * 2.0, "{which}");
        }
    }

    #[test]
    fn a_stone_falls_out_of_sight_and_is_level_in_its_place_before_and_after() {
        let (size, faces) = (size(), Vec2::from_angle(0.8));
        for which in 0..SLABS {
            let at = |t: f32| placed(which, t, size, faces);
            let (gives, _) = moves(which);
            for t in [0.0, gives, CLOSED, LENGTH] {
                let (turned, moved) = at(t);
                assert!(moved.length() < 1e-5 && turned.angle_between(Quat::IDENTITY) < 1e-3);
            }
            let (down, _) = sunk(which, gives + FALLING, size);
            assert!((down - size.deep).abs() < 1e-5, "{which}: {down}");
            // None of it is ever over the ground, nor outside the mouth.
            for t in moments() {
                let (turned, moved) = at(t);
                for p in slab(which) {
                    let p = faces.rotate(p) * size.star;
                    let now = turned * Vec3::new(p.x, 0.0, p.y) + moved;
                    assert!(now.y < 0.0007, "{which} at {t}: {}", now.y);
                    assert!(now.xz().length() < size.star * 1.001);
                }
            }
        }
        // The points go one after another, and the middle last; and as they come up the last is first.
        let order = |t: f32| (0..SLABS).map(move |i| sunk(i, t, size).0);
        assert_eq!(order(FALLS + 0.1).filter(|d| *d > 0.0).count(), 1);
        assert!(order(MIDDLE - 0.05).take(POINTS).all(|d| d > 0.0));
        assert_eq!(sunk(POINTS, MIDDLE, size).0, 0.0);
    }

    #[test]
    fn the_middle_comes_up_with_the_piece_on_it() {
        let size = size();
        let raised = crate::portal::Emergence {
            lead: RISE_AT - crate::portal::OPENING,
            takes: RISE,
        };
        for t in moments().filter(|t| (RISE_AT + 0.01..WAKES).contains(t)) {
            let crate::portal::Stage::Rising(f) = raised.stage(t) else {
                panic!("it is raised at {t}");
            };
            let (down, tipped) = sunk(POINTS, t, size);
            assert!((down - size.tall * DEEP * (1.0 - f)).abs() < 1e-5 && tipped == 0.0);
        }
        // It is under the haze of the shaft where it turns from one that falls to one that comes up.
        assert!(size.tall * DEEP > size.deep * 0.9 && size.tall * DEEP <= size.deep);
    }

    #[test]
    fn the_star_is_as_large_as_its_area_lets_it_be() {
        // The piece stands on the middle of it even in a strait; and it is no larger than it need be.
        let strait = Size::of(0.030, 0.08, 0.02);
        assert!(strait.star * INNER * (TAU / 10.0).cos() > 0.030 * 0.6);
        assert!(Size::of(0.030, 0.08, 0.5).star < 0.08);
        assert!((Size::of(0.030, 0.08, 0.07).star - 0.0665).abs() < 1e-6);
    }

    #[test]
    fn its_mesh_says_what_each_of_it_is() {
        let mesh = works();
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO, "where it stands");
        let (
            Some(VertexAttributeValues::Float32x3(at)),
            Some(VertexAttributeValues::Float32x3(faces)),
            Some(VertexAttributeValues::Float32x2(of)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        )
        else {
            panic!("positions, normals and what each is of");
        };
        for which in 0..SLABS {
            let one: Vec<usize> = (0..at.len())
                .filter(|i| of[*i] == [KIND_STONE, which as f32])
                .collect();
            // Its top is level and faces up, and none of it is over that.
            let top = one.iter().filter(|i| at[**i][1] == 0.0);
            assert!(top.clone().count() > 0);
            assert!(top.clone().any(|i| faces[*i][1] > 0.99));
            assert!(one.iter().all(|i| (-1.2..=0.0).contains(&at[*i][1])));
            // Its underside faces down.
            assert!(one.iter().any(|i| faces[*i][1] < -0.7));
        }
        // The walls face in.
        for i in (0..at.len()).filter(|i| of[*i][0] == KIND_WALL) {
            let (p, n) = (Vec3::from(at[i]), Vec3::from(faces[i]));
            assert!(n.dot(Vec3::new(-p.x, 0.0, -p.z)) > 0.0);
        }
    }

    #[test]
    fn a_torch_is_carried_by_what_holds_the_model_nearest_to_it() {
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 0.0, 0.0], [0.0, 0.05, 0.0], [0.0, 0.08, 0.0]],
        );
        assert_eq!(carries(&mesh, Vec3::Y), None);
        let mesh = mesh
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(vec![[0, 1, 0, 0], [1, 2, 0, 0], [2, 3, 0, 0]]),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_JOINT_WEIGHT,
                vec![
                    [1.0, 0.0, 0.0, 0.0],
                    [0.4, 0.6, 0.0, 0.0],
                    [0.3, 0.7, 0.0, 0.0],
                ],
            );
        assert_eq!(carries(&mesh, Vec3::new(0.0, 0.1, 0.0)), Some(3));
        assert_eq!(carries(&mesh, Vec3::new(0.0, 0.055, 0.0)), Some(2));
    }

    #[test]
    fn the_stones_have_the_boards_picture_where_they_lie() {
        let low = Vec2::new(-0.4, -0.2);
        let sheet = Printed {
            on: vec![(
                [
                    low,
                    Vec2::new(-0.4, 0.2),
                    Vec2::new(0.4, 0.2),
                    Vec2::new(0.4, -0.2),
                ],
                Rect::new(0.0, 0.0, 1.0, 1.0),
            )],
            over: 0,
        };
        let on = lies_on(&sheet, Vec2::new(0.2, 0.0), 1.0).unwrap();
        assert!((on - Vec4::new(0.75, 0.5, 1.25, 2.5)).length() < 1e-5);
        // A map drawn twice as large goes on half as fast.
        let on = lies_on(&sheet, Vec2::new(0.2, 0.0), 2.0).unwrap();
        assert!((on.zw() - Vec2::new(0.625, 1.25)).length() < 1e-5);
        assert_eq!(lies_on(&sheet, Vec2::new(0.9, 0.0), 1.0), None);
    }

    #[test]
    fn its_shaders_have_its_numbers() {
        let stone = include_str!("hellmouth/stone.wesl");
        let shade = include_str!("hellmouth/shade.wesl");
        let fire = include_str!("hellmouth/fire.wesl");
        for shader in [stone, shade, fire] {
            assert!(shader.contains("const INNER: f32 = 0.381966;"));
            assert!(shader.contains(&format!("array<vec4<f32>, {POINTS}>")));
            assert!(shader.contains(&format!("array<vec4<f32>, {SLABS}>")));
        }
        // Each puts what is under the ground at the same place over the board, and sees the same glow in it.
        let said = |shader: &str, from: &str, to: &str| {
            let at = shader.find(from).expect("it has it");
            shader[at..at + shader[at..].find(to).expect("and its end")].to_string()
        };
        for (from, to) in [
            ("const LIES:", ";"),
            ("const SQUEEZED:", ";"),
            ("fn over_board(", "\n}"),
            ("fn goes_in(", "\n}"),
            ("fn hazy(", "\n}"),
            ("fn glowing(", "\n}"),
        ] {
            let first = said(stone, from, to);
            assert_eq!(said(shade, from, to), first);
            assert_eq!(said(fire, from, to), first);
        }
        assert!((INNER - 0.381_966).abs() < 1e-6);
        // As many kinds of flame as there are numbers of them.
        let kinds = fire.matches("const KIND_").count();
        assert_eq!(kinds, FIRES.len());
    }
}
