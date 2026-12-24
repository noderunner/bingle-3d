//! A piece that awakens out of the ice, for a piece whose look says `icebound` (format 69): a
//! layer of glacier grows over its area, block by block from the outline in, and heaps up where
//! the piece is to stand (`FORMS`); it cracks, three times, each time wider and further, with a
//! light in the cracks (`CRACKS`); then the heap bursts, its blocks are thrown off, and the piece
//! comes up out of the opening (`BURSTS`); and what is left of the ice sinks away in a cold mist
//! (`THAWS`). It is told, waited for and looked at as a piece raised out of a sea is
//! (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it short, the camera is
//! carried to it where it follows what is played, and a player who has turned the pieces' motion
//! off sees none of it.
//!
//! **None of it is on anything but its area** (`plot.rs`): what is thrown off flies up more than out, and
//! is gone to splinters before it would come down on what stands beside that ([`Room`]); and the mist
//! is air (`air.rs`), lying in the area until it is over all that.
//!
//! The ice is solid: the area's polygon is broken into blocks (`blocks`), small where the piece
//! comes up and larger further off, each a mesh of its own that is moved, turned and shrunk here
//! (`Block::placed`) and painted by `icebound/floe.wesl`. Splinters fly with them (`Splinter`),
//! and one mesh of quads is the flakes thrown up and the glitter in the air (`icebound/frost.wesl`).
//!
//! **Nothing in it flashes**: the light in the ice grows a step with each crack and dies away
//! once, after the last.
//!
//! What is where when (`Frost`, `Block`) has no systems in it.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::air::{AirMaterial, Airs};
use crate::plot::{Plot, Plots};
use crate::sea::{CUT, Element, Rising, Shared, Swell, chance, linear, quads, smooth};
use crate::umbra::scene_material;

const FLOE_SHADER: &str = "shaders/floe.wesl";
const FROST_SHADER: &str = "shaders/frost.wesl";

// --- When ------------------------------------------------------------------------------------

/// From when until when the ice grows over the area.
const FORMS: (f32, f32) = (0.1, 3.0);
/// How long one block of it takes to grow.
const GROWS: f32 = 0.9;
/// When it cracks.
pub const CRACKS: [f32; 3] = [3.5, 4.3, 5.0];
/// When it bursts, the piece starting up in the same moment, and how long that takes.
pub const BURSTS: f32 = 5.7;
pub const RISE_AT: f32 = BURSTS + 0.05;
pub const RISE: f32 = 1.2;
/// When what is left of it starts to go, and how long one block takes to.
pub const THAWS: f32 = 8.0;
const GOES: f32 = 1.3;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = THAWS + 2.4;
pub const HOLDS: f32 = THAWS + 2.2;
pub const LENGTH: f32 = THAWS + 2.6;

const DARK: Swell = Swell(0.0, 2.4, BURSTS + 0.4, THAWS + 1.6);
const MIST: Swell = Swell(0.2, 2.2, THAWS + 0.8, LENGTH);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frost {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How much mist lies on the ice.
    pub mist: f32,
    /// How far the cracks have run, and how bright it is in them.
    pub cracks: f32,
    pub glow: f32,
    /// How far what is left of the ice has gone.
    pub thaw: f32,
}

impl Frost {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Frost {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let cracks = cracked(then);
        Frost {
            dark: DARK.at(then) * left,
            mist: MIST.at(then) * left,
            cracks,
            // It dies away once it is let out.
            glow: cracks * (1.0 - smooth(BURSTS + 0.3, BURSTS + 1.7, then)) * left,
            thaw: smooth(THAWS, LENGTH - 0.2, then).max(1.0 - left),
        }
    }
}

/// How far it has cracked at `secs`: a step up with each crack, the last to 1.
fn cracked(secs: f32) -> f32 {
    let step = 1.0 / CRACKS.len() as f32;
    CRACKS
        .iter()
        .map(|at| step * smooth(*at, at + 0.35, secs))
        .sum()
}

// --- The ice ---------------------------------------------------------------------------------

/// How fast what is thrown off falls (metres in a second, each second): slower than on a table,
/// as something far larger would.
const FALLS: f32 = 2.4;
/// The most blocks an area is broken into.
const MOST_BLOCKS: usize = 170;

/// A block of the ice, on the board's own scale: lengths in metres, from the foot of the piece
/// that is in it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Block {
    pub middle: Vec2,
    /// Its outline, from its middle, one way round.
    pub corners: Vec<Vec2>,
    pub high: f32,
    /// How far from the outline it is against the middle of the ice: 0 there, 1 at its farthest.
    pub away: f32,
    /// How it is thrown off as the ice bursts, if it is, and how far it is tilted and pushed
    /// aside if not.
    pub thrown: Option<Vec3>,
    pub pushed: f32,
    /// How far it may go the way it goes.
    pub room: Room,
    /// A number of its own, 0 to 1.
    pub own: f32,
}

/// How far from the piece's foot its area goes one way, and how high over that the air is clear of what
/// stands beside it: as far and as high as you like, until it is told (`Room::of`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    ends: f32,
    clear: f32,
}

impl Default for Room {
    fn default() -> Room {
        Room {
            ends: f32::MAX,
            clear: 0.0,
        }
    }
}

impl Room {
    fn of(plot: &Plot, way: Vec2) -> Room {
        Room {
            ends: plot.ends(way.normalize_or(Vec2::X)),
            clear: plot.clear(),
        }
    }

    /// How much is left of what has flown so far: all of it over the area, and past that only as long as it
    /// is over what stands there.
    fn left(&self, at: Vec3) -> f32 {
        let past = smooth(self.ends * 0.8, self.ends, at.xz().length());
        1.0 - past * (1.0 - smooth(self.clear, self.clear * 2.0 + 1e-6, at.y))
    }
}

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

/// Twice a polygon's area, and its middle.
fn measured(polygon: &[Vec2]) -> (f32, Vec2) {
    let (mut twice, mut sum) = (0.0, Vec2::ZERO);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let cross = a.perp_dot(b);
        twice += cross;
        sum += (*a + b) * cross;
    }
    if twice.abs() < 1e-9 {
        return (0.0, Vec2::ZERO);
    }
    (twice.abs(), sum / (3.0 * twice))
}

/// An area's polygon (from the piece's foot) broken into blocks for a piece that reaches so far
/// and stands so tall: what is nearest each of a spiral of points, closer together the nearer
/// they are to the foot.
pub fn blocks(polygon: &[Vec2], reach: f32, tall: f32) -> Vec<Block> {
    let farthest = polygon.iter().map(|p| p.length()).fold(reach, f32::max);
    let mut points: Vec<Vec2> = Vec::new();
    let mut r = 0.0f32;
    while r < farthest * 1.1 && points.len() < 4 * MOST_BLOCKS {
        let n = points.len() as u32;
        let turn = 2.399_963 * n as f32 + 0.9 * (chance(3 * n + 1) - 0.5);
        points.push(Vec2::from_angle(turn) * r * (0.94 + 0.12 * chance(3 * n + 2)));
        let apart = 0.36 * reach + 0.24 * r;
        r = (r * r + apart * apart / std::f32::consts::PI).sqrt();
    }
    let mut out = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let mut cell = polygon.to_vec();
        for (j, q) in points.iter().enumerate() {
            if i != j && !cell.is_empty() {
                cell = halved(&cell, (*p + *q) / 2.0, *q - *p);
            }
        }
        cell.dedup_by(|a, b| a.distance_squared(*b) < 1e-9);
        let (twice, middle) = measured(&cell);
        // No slivers.
        if cell.len() < 3 || twice < 2.0 * (0.05 * reach).powi(2) {
            continue;
        }
        let own = chance(7919 + i as u32);
        let r = middle.length();
        let heaped = 1.0 - smooth(0.25 * reach, 1.75 * reach, r);
        let low = (0.15 * tall).clamp(0.004, 0.011);
        let high = low * (0.65 + 0.7 * own) + 0.62 * tall * heaped * (0.72 + 0.28 * own);
        let out_from = middle.normalize_or(Vec2::from_angle(TAU * own));
        let throws = 1.0 - smooth(0.9 * reach, 1.5 * reach, r);
        let thrown = (throws > 0.02 + 0.5 * own).then(|| {
            let fast = (2.0 * FALLS * tall).sqrt();
            let side = out_from * fast * (0.20 + 0.40 * chance(31 * i as u32 + 5));
            Vec3::new(side.x, fast * (0.85 + 0.45 * own), side.y)
        });
        out.push(Block {
            middle,
            corners: cell.iter().map(|c| *c - middle).collect(),
            high,
            away: (r / farthest).min(1.0),
            thrown,
            pushed: 1.0 - smooth(1.2 * reach, 3.2 * reach, r),
            room: Room::default(),
            own,
        });
    }
    out.truncate(MOST_BLOCKS);
    out
}

/// Where something thrown from `from` at `speed` is `secs` later, lying where it has come down.
fn flown(from: Vec3, speed: Vec3, secs: f32) -> Vec3 {
    let mut at = from + speed * secs - Vec3::Y * 0.5 * FALLS * secs * secs;
    let lands = (speed.y + (speed.y * speed.y + 2.0 * FALLS * from.y.max(0.0)).sqrt()) / FALLS;
    if secs > lands {
        at = from + speed * lands;
        at.y = 0.0;
    }
    at
}

impl Block {
    /// The same, on this ground.
    fn on(self, plot: &Plot) -> Block {
        let room = Room::of(plot, self.middle);
        // One at the outline is not pushed over it.
        let wide = self.corners.iter().map(|c| c.length()).fold(0.0, f32::max);
        let free = smooth(0.0, 0.014, room.ends - self.middle.length() - wide);
        Block {
            pushed: self.pushed * free,
            room,
            ..self
        }
    }

    /// Where it is, how it is turned and how large it is `secs` into the scene, or once that was
    /// cut short.
    pub fn placed(&self, secs: f32, cut: Option<f32>) -> Transform {
        let then = cut.unwrap_or(secs);
        let out = self.middle.normalize_or_zero();
        // It grows, the outline's blocks first, and a little past its height before it settles.
        let begins =
            FORMS.0 + (FORMS.1 - FORMS.0 - GROWS) * (0.78 * (1.0 - self.away) + 0.22 * self.own);
        let grown = smooth(begins, begins + GROWS, then);
        let over = 0.10
            * (std::f32::consts::PI * smooth(begins + 0.5 * GROWS, begins + 1.5 * GROWS, then))
                .sin();
        let mut size = Vec3::new(
            0.55 + 0.45 * grown,
            grown + over * grown,
            0.55 + 0.45 * grown,
        );
        // With each crack the heap starts, and its blocks come apart.
        let near = self.pushed;
        let mut apart = 0.0;
        let mut starts = 0.0;
        for at in CRACKS {
            apart += smooth(at, at + 0.16, then);
            let since = then - at;
            if since > 0.0 {
                starts += (-9.0 * since).exp() * (55.0 * since).sin();
            }
        }
        let scale = self.high.max(0.004);
        let aside = out * near * scale * (0.035 * apart + 0.02 * starts);
        let mut at = Vec3::new(
            self.middle.x + aside.x,
            near * scale * 0.03 * (apart * self.own + starts),
            self.middle.y + aside.y,
        );
        let axis = Vec3::new(out.y, 0.0, -out.x).normalize_or(Vec3::X);
        let mut tilt = -near * (0.4 + 0.6 * self.own) * 0.045 * apart;
        let mut spin = Quat::IDENTITY;
        let since = then - BURSTS;
        if since > 0.0 {
            if let Some(speed) = self.thrown {
                at = flown(at, speed, since);
                let whirl = Vec3::new(self.own - 0.5, 0.3, 0.5 - chance((self.own * 1e6) as u32));
                let turns = (since * (3.5 + 5.0 * self.own)).min(6.0);
                spin = Quat::from_axis_angle(whirl.normalize(), turns);
                // Gone to splinters as it comes down.
                size *= (1.0 - smooth(0.45, 1.25, since)) * self.room.left(at);
            } else {
                // Those round the opening are pushed out and over.
                let shoved = smooth(0.0, 0.28, since);
                tilt -= near * (0.25 + 0.4 * self.own) * shoved;
                at.x += out.x * near * 0.010 * shoved;
                at.z += out.y * near * 0.010 * shoved;
            }
        }
        // What is left sinks, from the opening out.
        let goes = THAWS + (LENGTH - THAWS - GOES - 0.1) * (0.65 * self.away + 0.35 * self.own);
        let gone = match cut {
            Some(cut) => smooth(0.0, CUT, secs - cut),
            None => smooth(goes, goes + GOES, secs),
        };
        size.y *= 1.0 - gone;
        size.x *= 1.0 - 0.25 * gone;
        size.z *= 1.0 - 0.25 * gone;
        if size.y <= 0.004 {
            size = Vec3::ZERO;
        }
        Transform {
            translation: at,
            rotation: spin * Quat::from_axis_angle(axis, tilt),
            scale: size,
        }
    }

    /// Its shape: its walls leaning in a little to a top of facets round a point. Each corner has
    /// where it is in the ice as its texture coordinates (x and z; then its height, and 1 at an
    /// edge, 0 at the top's point), so that what is painted goes on from block to block.
    fn mesh(&self) -> Mesh {
        let (mut at, mut turned, mut lies, mut up) = (vec![], vec![], vec![], vec![]);
        let mut face = |points: [Vec3; 3], edges: [f32; 3]| {
            let n = (points[1] - points[0]).cross(points[2] - points[0]);
            let n = n.normalize_or(Vec3::Y);
            for (p, e) in points.iter().zip(edges) {
                at.push(p.to_array());
                turned.push(n.to_array());
                lies.push([p.x + self.middle.x, p.z + self.middle.y]);
                up.push([p.y, e]);
            }
        };
        let own = |k: usize| chance((self.own * 65_536.0) as u32 * 31 + k as u32);
        let count = self.corners.len();
        // Which way round: its faces are to look out.
        let turns: f32 = (0..count)
            .map(|i| self.corners[i].perp_dot(self.corners[(i + 1) % count]))
            .sum();
        let corner = |i: usize| {
            let i = i % count;
            self.corners[if turns > 0.0 { count - 1 - i } else { i }]
        };
        let lean = Vec2::from_angle(TAU * own(1)) * 0.22;
        let wide = self.corners.iter().map(|c| c.length()).fold(1e-4, f32::max);
        let top = |i: usize| {
            let c = corner(i) * 0.86;
            let slope = 1.0 + lean.dot(c / wide) - 0.16 * own(i % count + 3);
            Vec3::new(c.x, self.high * slope * 0.86, c.y)
        };
        let foot = |i: usize| Vec3::new(corner(i).x, -0.001, corner(i).y);
        let point = Vec2::from_angle(TAU * own(2)) * 0.22 * wide;
        let point = Vec3::new(point.x, self.high, point.y);
        for i in 0..count {
            let (a, b) = (foot(i), foot(i + 1));
            let (c, d) = (top(i), top(i + 1));
            face([a, b, c], [1.0, 1.0, 1.0]);
            face([b, d, c], [1.0, 1.0, 1.0]);
            face([c, d, point], [1.0, 1.0, 0.0]);
        }
        let indices = (0..at.len() as u32).collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, turned)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lies)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, up)
        .with_inserted_indices(Indices::U32(indices))
    }
}

/// A splinter of the ice, thrown as it cracks or as it bursts.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Splinter {
    from: Vec3,
    speed: Vec3,
    when: f32,
    size: f32,
    own: f32,
    room: Room,
}

/// How many splinters fly with each crack, and as it bursts.
const CHIPS: usize = 9;
const SPLINTERS: usize = 78;

/// The splinters of a piece's ice that reaches so far and stands so tall.
fn splinters(reach: f32, tall: f32) -> Vec<Splinter> {
    let mut out = Vec::new();
    let cracks = CRACKS.iter().flat_map(|at| std::iter::repeat_n(*at, CHIPS));
    for (n, when) in cracks
        .chain(std::iter::repeat_n(BURSTS, SPLINTERS))
        .enumerate()
    {
        let number = |k: u32| chance(40_009 + 8 * n as u32 + k);
        let way = Vec2::from_angle(TAU * number(0));
        let bursts = when == BURSTS;
        let fast = (2.0 * FALLS * tall).sqrt()
            * if bursts {
                0.7 + 0.9 * number(1)
            } else {
                0.3 + 0.35 * number(1)
            };
        let (side, up) = (0.16 + 0.42 * number(2), 0.75 + 0.5 * number(3));
        let far = reach * (0.2 + if bursts { 0.7 } else { 1.0 } * number(4));
        out.push(Splinter {
            from: Vec3::new(
                way.x * far,
                tall * 0.45 * (1.0 - 0.5 * far / reach),
                way.y * far,
            ),
            speed: Vec3::new(way.x * fast * side, fast * up, way.y * fast * side),
            when,
            size: reach
                * if bursts {
                    0.05 + 0.13 * number(5) * number(5)
                } else {
                    0.03 + 0.05 * number(5)
                },
            own: number(6),
            room: Room::default(),
        });
    }
    out
}

impl Splinter {
    /// The same, on this ground.
    fn on(self, plot: &Plot) -> Splinter {
        Splinter {
            room: Room::of(plot, self.from.xz()),
            ..self
        }
    }

    pub fn placed(&self, secs: f32, cut: Option<f32>) -> Transform {
        let then = cut.unwrap_or(secs);
        let since = then - self.when;
        let left = cut.map_or(1.0, |cut| 1.0 - smooth(0.0, CUT, secs - cut));
        // It lies a moment where it came down, and is gone.
        let size =
            self.size * (1.0 - smooth(1.1 + 0.8 * self.own, 1.9 + 0.8 * self.own, since)) * left;
        let at = flown(self.from, self.speed, since.max(0.0));
        let size = size * self.room.left(at);
        if since <= 0.0 || size <= 0.0 {
            return Transform::from_scale(Vec3::ZERO);
        }
        let turns = (since * (6.0 + 9.0 * self.own)).min(9.0 + 4.0 * self.own);
        let whirl = Vec3::new(self.own - 0.4, 0.5, 0.6 - self.own).normalize();
        Transform {
            translation: at,
            rotation: Quat::from_axis_angle(whirl, turns),
            scale: Vec3::splat(size),
        }
    }
}

// --- Materials -------------------------------------------------------------------------------

/// The ice's material.
pub type FloeMaterial = ExtendedMaterial<StandardMaterial, Floe>;

/// What it adds to a `StandardMaterial` (`floe.wesl` says what each number means).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Floe {
    #[uniform(100)]
    pub ice: Ice,
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    pub noise: Handle<Image>,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct Ice {
    pub now: Vec4,
    pub size: Vec4,
    pub glow: Vec4,
}

impl MaterialExtension for Floe {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(FLOE_SHADER).into())
    }
}

/// What flies in the air over it (`frost.wesl` says what each number means).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Cold {
    pub now: Vec4,
    pub size: Vec4,
    pub when: Vec4,
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// The flakes' and the glitter's.
    FrostMaterial,
    cold: Cold,
    true,
    FROST_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- The scene ---------------------------------------------------------------------------------

/// How many flakes are thrown up as it bursts, and how many points of glitter hang in the air.
const FLAKES: u32 = 420;
const GLITTER: u32 = 260;
/// The mist: how thick it is (how much of the light through as much of it as it reaches is lost, as a
/// power of e), its color where only the room lights it, and how bright the light in the ice is in it.
const THICK: f32 = 6.5;
const MISTY: Vec3 = Vec3::new(0.110, 0.150, 0.180);
const IN_MIST: f32 = 0.34;
/// The light in the cracks where a look gives none.
const COLD: [f32; 3] = [0.45, 0.85, 1.0];
/// How bright that is on what stands round, against the room's own light.
const SHINES: f32 = 0.5;

/// The parts of the ice that are one of a kind, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Mist(Handle<AirMaterial>),
    Flakes(Handle<FrostMaterial>),
    Lamp(f32),
}

/// What all of a piece's ice is painted with, on its `Rising`.
#[derive(Component, Debug, Clone)]
struct Painted(Handle<FloeMaterial>);

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    floes: ResMut<'w, Assets<FloeMaterial>>,
    frosts: ResMut<'w, Assets<FrostMaterial>>,
}

/// A splinter's shape, 1 across: a long wedge.
fn splinter() -> Mesh {
    let points = [
        Vec3::new(0.0, -0.7, 0.05),
        Vec3::new(0.34, 0.1, 0.24),
        Vec3::new(-0.30, 0.0, 0.26),
        Vec3::new(0.04, 0.12, -0.32),
        Vec3::new(-0.05, 0.8, 0.0),
    ];
    let faces = [
        [0, 1, 2],
        [0, 3, 1],
        [0, 2, 3],
        [4, 2, 1],
        [4, 1, 3],
        [4, 3, 2],
    ];
    let (mut at, mut turned, mut lies, mut up) = (vec![], vec![], vec![], vec![]);
    for face in faces {
        let [a, b, c] = face.map(|i: usize| points[i]);
        let n = (b - a).cross(c - a).normalize();
        for p in [a, b, c] {
            at.push(p.to_array());
            turned.push(n.to_array());
            lies.push([p.x * 0.02, p.z * 0.02]);
            up.push([0.02 + 0.01 * p.y, 0.6]);
        }
    }
    let indices = (0..at.len() as u32).collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, turned)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lies)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, up)
    .with_inserted_indices(Indices::U32(indices))
}

/// Gives the ice of a piece just called its parts, nothing of them to be seen yet.
#[allow(clippy::type_complexity)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform>,
    (rooms, room): (
        Option<Res<crate::environment::Environments>>,
        Option<Res<crate::environment::Chosen>>,
    ),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes), Some(mut airs)) =
        (shared, makers, meshes, airs)
    else {
        return;
    };
    for (entity, rising, foot, parent) in &begun {
        let Element::Icebound(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(parent.0)
            .map_or(foot.translation, |b| b.transform_point(foot.translation));
        let plot = plots.of(rising, foot.translation, parent.0, world);
        let farthest = plot.keeps.y.max(rising.reach);
        let glow = linear(look.glow.unwrap_or(COLD));
        let size = Vec4::new(rising.reach, rising.tall, farthest, 0.0);
        let floe = makers.floes.add(FloeMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                perceptual_roughness: 0.22,
                reflectance: 0.6,
                ..default()
            },
            extension: Floe {
                ice: Ice {
                    now: Vec4::ZERO,
                    size,
                    glow: glow.extend(0.0),
                },
                noise: shared.noise.clone(),
            },
        });
        commands.entity(entity).insert(Painted(floe.clone()));
        let unseen = Transform::from_scale(Vec3::ZERO);
        let all = (plot.polygons.iter()).flat_map(|p| blocks(p, rising.reach, rising.tall));
        for block in all.map(|block| block.on(&plot)) {
            commands.spawn((
                Name::new("Block of ice"),
                Mesh3d(meshes.add(block.mesh())),
                MeshMaterial3d(floe.clone()),
                unseen,
                Pickable::IGNORE,
                block,
                ChildOf(entity),
            ));
        }
        let wedge = meshes.add(splinter());
        let all = splinters(rising.reach, rising.tall).into_iter();
        for one in all.map(|one| one.on(&plot)) {
            commands.spawn((
                Name::new("Splinter of ice"),
                Mesh3d(wedge.clone()),
                MeshMaterial3d(floe.clone()),
                unseen,
                Pickable::IGNORE,
                NotShadowCaster,
                one,
                ChildOf(entity),
            ));
        }
        let (misty, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((
            Name::new("Cold mist"),
            Part::Mist(misty),
            air,
            ChildOf(entity),
        ));
        let frost = makers.frosts.add(FrostMaterial {
            cold: Cold {
                now: Vec4::ZERO,
                size,
                when: Vec4::new(BURSTS, THAWS, LENGTH, FALLS),
                lies: plot.lies,
                keeps: plot.keeps,
            },
            noise: shared.noise.clone(),
            inside: plot.inside.clone(),
        });
        commands.spawn((
            Name::new("Flakes and glitter"),
            Part::Flakes(frost.clone()),
            Mesh3d(meshes.add(quads(&[FLAKES, GLITTER]))),
            MeshMaterial3d(frost),
            Transform::default(),
            (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE),
            ChildOf(entity),
        ));
        // The light in it, from within the heap: a lamp of so many lumens gives so many lux at a
        // distance, 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = rising.reach * 1.6;
        let color = look.glow.unwrap_or(COLD);
        commands.spawn((
            Name::new("The ice's light"),
            Part::Lamp(lux * SHINES * 2.0 * TAU * away * away),
            PointLight {
                color: Color::srgb(color[0], color[1], color[2]),
                intensity: 0.0,
                range: away * 4.0,
                ..default()
            },
            Transform::from_xyz(0.0, rising.tall * 0.75, 0.0),
            ChildOf(entity),
        ));
    }
}

/// Draws the ice of each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    (makers, airs): (Option<Makers>, Option<Airs>),
    scenes: Query<(&Rising, &GlobalTransform, Option<&Painted>)>,
    mut parts: Query<(&Part, &ChildOf, Option<&mut PointLight>)>,
    mut pieces: Query<(&mut Transform, &ChildOf, AnyOf<(&Block, &Splinter)>)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (rising, foot, painted) in &scenes {
        let Some(painted) = painted else {
            continue;
        };
        let frost = Frost::at(rising.secs, rising.cut);
        if let Some(mut m) = makers.floes.get_mut(&painted.0) {
            let ice = &mut m.extension.ice;
            ice.now = Vec4::new(rising.secs, frost.cracks, frost.glow, frost.thaw);
            // Where it is in the world, for what is painted by where a point is.
            ice.size.w = foot.translation().y;
        }
    }
    for (part, of, lamp) in &mut parts {
        let Ok((rising, foot, _)) = scenes.get(of.0) else {
            continue;
        };
        let frost = Frost::at(rising.secs, rising.cut);
        match part {
            Part::Mist(handle) => {
                let secs = rising.secs;
                airs.now(handle, foot.translation(), secs, |air| {
                    let (reach, tall) = (rising.reach, rising.tall);
                    // Low on the ice; thrown up and out as it bursts; rising as it goes.
                    let then = rising.cut.map_or(secs, |cut| secs.min(cut));
                    let blown = 1.0 - (-(then - BURSTS).max(0.0) * 1.9).exp();
                    let burst = smooth(BURSTS, BURSTS + 0.15, then)
                        * (1.0 - smooth(BURSTS + 0.4, BURSTS + 2.2, then));
                    let wide = air.fills(reach) * 1.1;
                    let high = tall * (0.55 + 1.15 * blown);
                    air.shape = Vec4::new(wide, wide * (0.85 + 0.30 * blown), 0.0, high);
                    air.piece = Vec4::new(tall, reach * 1.3, 0.85 * blown.max(0.5), 0.0);
                    let thick = THICK * frost.mist * (0.55 + 3.2 * burst + 0.4 * frost.thaw);
                    air.body = MISTY.extend(thick / wide);
                    let lifts = tall * (0.04 * secs + 0.5 * blown);
                    air.moves = Vec4::new(0.25 * secs, lifts, 1.1 / wide, 0.6);
                    air.lays.x = 0.75 * (1.0 - 0.5 * blown);
                    let color = match &rising.element {
                        Element::Icebound(look) => look.glow,
                        _ => None,
                    };
                    let light = linear(color.unwrap_or(COLD)) * IN_MIST * frost.glow;
                    air.lit(0, Vec3::Y * tall * 0.3, tall * 0.55, light);
                });
            }
            Part::Flakes(handle) => {
                if let Some(mut m) = makers.frosts.get_mut(handle) {
                    let left = rising
                        .cut
                        .map_or(1.0, |cut| 1.0 - smooth(0.0, CUT, rising.secs - cut));
                    m.cold.now = Vec4::new(rising.secs, frost.mist, frost.glow, left);
                }
            }
            Part::Lamp(lumens) => {
                if let Some(mut lamp) = lamp {
                    lamp.intensity = lumens * frost.glow;
                }
            }
        }
    }
    for (mut at, of, (block, splinter)) in &mut pieces {
        let Ok((rising, _, _)) = scenes.get(of.0) else {
            continue;
        };
        let now = block
            .map(|b| b.placed(rising.secs, rising.cut))
            .or(splinter.map(|s| s.placed(rising.secs, rising.cut)));
        if let Some(now) = now {
            at.set_if_neq(now);
        }
    }
}

pub struct IceboundPlugin;

impl Plugin for IceboundPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (FLOE_SHADER, include_bytes!("icebound/floe.wesl").as_slice()),
            (
                FROST_SHADER,
                include_bytes!("icebound/frost.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<FloeMaterial>::default(),
            MaterialPlugin::<FrostMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// An L, half its box empty, the foot of the piece in its wide end.
    fn area() -> Vec<Vec2> {
        [
            (-0.05, -0.06),
            (0.15, -0.06),
            (0.15, 0.0),
            (0.05, 0.02),
            (0.05, 0.12),
            (-0.05, 0.12),
        ]
        .map(|(x, y)| Vec2::new(x, y))
        .to_vec()
    }

    const REACH: f32 = 0.032;
    const TALL: f32 = 0.06;

    #[test]
    fn the_ice_forms_then_cracks_then_bursts_and_leaves_nothing() {
        assert_eq!(Frost::at(0.0, None), Frost::default());
        let end = Frost::at(LENGTH, None);
        assert_eq!(
            (end.dark, end.mist, end.glow, end.thaw),
            (0.0, 0.0, 0.0, 1.0)
        );
        const { assert!(FORMS.1 < CRACKS[0]) };
        const { assert!(CRACKS[0] < CRACKS[1] && CRACKS[1] < CRACKS[2] && CRACKS[2] < BURSTS) };
        const { assert!(BURSTS < RISE_AT && RISE_AT + RISE < THAWS) };
        const { assert!(THAWS < HOLDS && HOLDS < PLAYS && PLAYS < LENGTH) };
        assert_eq!(Frost::at(CRACKS[0], None).cracks, 0.0);
        assert!(Frost::at(BURSTS, None).cracks > 0.999);
        for block in blocks(&area(), REACH, TALL) {
            assert_eq!(block.placed(0.0, None).scale, Vec3::ZERO);
            let whole = block.placed(CRACKS[0], None);
            assert!((whole.scale - Vec3::ONE).length() < 0.02, "{whole:?}");
            assert_eq!(block.placed(LENGTH, None).scale, Vec3::ZERO);
        }
        for one in splinters(REACH, TALL) {
            assert_eq!(one.placed(LENGTH, None).scale, Vec3::ZERO);
        }
    }

    #[test]
    fn its_light_never_flashes() {
        // It comes in no more than a step a crack, and goes once.
        let (mut last, mut grew, mut steps) = (0.0, false, 0);
        for t in moments() {
            let now = Frost::at(t, None).glow;
            if now > last && !grew {
                steps += 1;
            }
            grew = now > last;
            last = now;
        }
        assert_eq!(steps, CRACKS.len());
        for pair in CRACKS.windows(2) {
            assert!(pair[1] - pair[0] > 0.34, "no more than three in a second");
        }
    }

    #[test]
    fn its_blocks_fill_the_area_and_no_more_and_are_highest_over_the_piece() {
        let polygon = area();
        let all = blocks(&polygon, REACH, TALL);
        assert!((40..=MOST_BLOCKS).contains(&all.len()), "{}", all.len());
        let filled: f32 = all.iter().map(|b| measured(&b.corners).0).sum();
        let whole = measured(&polygon).0;
        assert!(
            (0.97..1.0001).contains(&(filled / whole)),
            "{filled} of {whole}"
        );
        let highest = |from: f32, to: f32| {
            all.iter()
                .filter(|b| (from..to).contains(&b.middle.length()))
                .map(|b| b.high)
                .fold(0.0, f32::max)
        };
        assert!(highest(0.0, 0.4 * REACH) > 0.45 * TALL);
        assert!(highest(2.0 * REACH, 1.0) < 0.3 * TALL);
        // As it bursts those over the piece are thrown off, and none far from it.
        assert!(all.iter().filter(|b| b.thrown.is_some()).count() > 6);
        assert!(
            all.iter()
                .all(|b| b.thrown.is_none() || b.middle.length() < 1.6 * REACH)
        );
        // The same every time.
        assert_eq!(all, blocks(&polygon, REACH, TALL));
    }

    #[test]
    fn an_area_of_any_size_is_no_more_blocks_than_can_be_drawn() {
        for wide in [0.01, 0.1, 0.5, 2.0] {
            let all = blocks(&crate::portal::round(wide), REACH, TALL);
            assert!(
                (1..=MOST_BLOCKS).contains(&all.len()),
                "{} at {wide}",
                all.len()
            );
        }
    }

    #[test]
    fn a_block_is_whole_and_faces_out() {
        for block in blocks(&area(), REACH, TALL).iter().take(40) {
            let mesh = block.mesh();
            let read = |id| match mesh.attribute(id) {
                Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => {
                    v.iter().map(|p| Vec3::from_array(*p)).collect::<Vec<_>>()
                }
                _ => panic!("no such numbers"),
            };
            let at = read(Mesh::ATTRIBUTE_POSITION);
            let turned = read(Mesh::ATTRIBUTE_NORMAL);
            let mut up = 0.0;
            for (face, n) in at.chunks(3).zip(turned.chunks(3)) {
                let cross = (face[1] - face[0]).cross(face[2] - face[0]);
                assert!(cross.dot(n[0]) >= 0.0);
                up += cross.y;
            }
            // Its top is as large as its foot leaves it: all of that faces up.
            assert!(up > 0.0, "{block:?}");
        }
    }

    #[test]
    fn cut_short_it_sinks_from_where_it_was() {
        let all = blocks(&area(), REACH, TALL);
        let cut = 4.0;
        for block in &all {
            assert_eq!(block.placed(cut, Some(cut)), block.placed(cut, None));
            let mut last = block.placed(cut, None).scale.y;
            for i in 1..=20 {
                let now = block.placed(cut + CUT * i as f32 / 20.0, Some(cut)).scale.y;
                assert!(now <= last);
                last = now;
            }
            assert_eq!(last, 0.0);
        }
        let end = Frost::at(cut + CUT, Some(cut));
        assert_eq!(
            (end.dark, end.mist, end.glow, end.thaw),
            (0.0, 0.0, 0.0, 1.0)
        );
    }

    #[test]
    fn what_is_thrown_is_gone_before_it_comes_down_beside_the_area() {
        // Pieces stand all round it, half as tall as this one.
        let plot = Plot {
            polygons: vec![area()],
            keeps: Vec4::new(0.05, 0.16, TALL / 2.0, 0.0),
            ..default()
        };
        let beside = |at: &Transform| {
            let low = at.translation.y < plot.clear();
            low && at.scale != Vec3::ZERO && plot.depth(at.translation.xz()) < 0.0
        };
        let thrown: Vec<Block> = (blocks(&area(), REACH, TALL).into_iter())
            .map(|b| b.on(&plot))
            .filter(|b| b.thrown.is_some())
            .collect();
        let splinters: Vec<Splinter> = (splinters(REACH, TALL).into_iter())
            .map(|s| s.on(&plot))
            .collect();
        let mut over = 0;
        for t in moments().filter(|t| *t > CRACKS[0]) {
            for at in (thrown.iter().map(|b| b.placed(t, None)))
                .chain(splinters.iter().map(|s| s.placed(t, None)))
            {
                assert!(!beside(&at), "{at:?} at {t}");
                over += usize::from(at.translation.y > TALL && at.scale != Vec3::ZERO);
            }
        }
        assert!(over > 100, "it is thrown up");
    }

    #[test]
    fn what_is_thrown_comes_down_and_lies_there() {
        let (from, speed) = (Vec3::new(0.0, 0.03, 0.0), Vec3::new(0.2, 0.4, 0.0));
        assert_eq!(flown(from, speed, 0.0), from);
        let top = flown(from, speed, 0.4 / FALLS);
        assert!(top.y > from.y);
        let lies = flown(from, speed, 3.0);
        assert_eq!(lies.y, 0.0);
        assert_eq!(lies, flown(from, speed, 5.0));
    }
}
