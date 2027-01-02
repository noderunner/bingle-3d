//! A piece that comes through a gateway as it awakens, for a piece whose look says `gateway` (format 98):
//! the light fails, and a great lock draws itself on the ground, ring within ring, each cut with signs and
//! each falling a little nearer its place like a tumbler (`SEAL`); a key comes down out of the air into the
//! middle of it (`KEY`) and turns a quarter (`TURNS`), and the rings fall in line, the inmost first; they
//! leave the ground and whirl about one another ([`OPENS`]), and between them a ball of another sky swells
//! up out of the keyhole: a hole in the air that is as round from every side, with stars, clouds and great
//! globes in it, as deep as they look; the piece is raised within it (`RISE_AT`, for `RISE` seconds, its own
//! `rises` clip playing), unseen; the skin of the ball bursts as a bubble's does, from the crown down
//! (`WAKES`), and what is left of it hangs about the piece as globes, each with a little of that sky in it,
//! while the rings lie down again about it; then the globes burst one after another and the lock goes out
//! (`CLOSES`), until nothing of it is left. It is told, waited for and looked at as a piece
//! raised out of a sea is (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it short,
//! the camera is carried to it where it follows what is played, and a player who has turned the pieces'
//! motion off sees none of it.
//!
//! **What lies on the board keeps to the area** (`plot.rs`), and what stands in the air goes past it only
//! where that is clear. Drawn by four shaders of our own: the ground (`gateway/ground.wesl`); the rings and
//! the key, solid (`gateway/works.wesl`); the ball (`gateway/sky.wesl`), a sphere of which each point looks
//! on along its own line of sight; and the globes, the dust drawn in and the light about the ball
//! (`gateway/globes.wesl`). The mist about its foot is air (`air.rs`).
//!
//! **Nothing in it flashes**: the burst's light comes up once and dies down slowly.
//!
//! What is how strong when ([`Hinge`]), where each ring and the key are ([`ring`], [`key`]) and the meshes
//! have no systems in them.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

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
use crate::plot::Plots;
use crate::sea::{CUT, Element, Rising, Shared, Swell, about_its_foot, linear, quads, smooth};
use crate::umbra::scene_material;

const GROUND_SHADER: &str = "shaders/gateway_ground.wesl";
const WORKS_SHADER: &str = "shaders/gateway_works.wesl";
const SKY_SHADER: &str = "shaders/gateway_sky.wesl";
const GLOBES_SHADER: &str = "shaders/gateway_globes.wesl";

// --- When ------------------------------------------------------------------------------------

/// From when until when the rings draw themselves on the ground, the key comes down, and it turns.
const SEAL: (f32, f32) = (0.1, 1.8);
const KEY: (f32, f32) = (0.9, 2.7);
pub const TURNS: f32 = 2.9;
const TURNING: f32 = 0.55;
/// When the rings leave the ground and the ball starts to swell, and how long that takes.
pub const OPENS: f32 = 3.8;
const SWELLS: f32 = 1.8;
/// When the piece starts to be raised within it, and how long that takes.
pub const RISE_AT: f32 = 5.0;
pub const RISE: f32 = 1.9;
/// When its skin bursts, which is when the piece is awake, and how long that takes to run down it.
pub const WAKES: f32 = 7.5;
const BURSTS: f32 = 1.15;
/// When what is left of it starts to go.
pub const CLOSES: f32 = 10.2;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
pub const PLAYS: f32 = CLOSES + 1.6;
pub const HOLDS: f32 = CLOSES + 1.4;
pub const LENGTH: f32 = CLOSES + 2.1;

const DARK: Swell = Swell(0.0, 1.9, CLOSES - 0.2, LENGTH);
const LINES: Swell = Swell(0.2, 1.7, CLOSES, LENGTH - 0.2);
const GATE: Swell = Swell(OPENS, OPENS + 1.6, WAKES + 0.8, CLOSES + 1.0);
const BURST: Swell = Swell(WAKES, WAKES + 0.35, WAKES + 0.4, WAKES + 2.4);
const MIST: Swell = Swell(OPENS - 0.6, OPENS + 1.4, CLOSES, LENGTH - 0.2);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hinge {
    /// How far the room's light is let down.
    pub dark: f32,
    /// The light of the lines on the ground.
    pub lines: f32,
    /// How far the ball has swelled, how far the globes in it have come, and how far its skin has gone.
    pub ball: f32,
    pub within: f32,
    pub gone: f32,
    /// The light out of it, and the light as it bursts.
    pub gate: f32,
    pub burst: f32,
    pub mist: f32,
    /// How far what is on the ground has gone out again.
    pub closes: f32,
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

impl Hinge {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Hinge {
        let (then, left) = then(secs, cut);
        Hinge {
            dark: DARK.at(then) * left,
            lines: LINES.at(then) * left,
            ball: smooth(OPENS + 0.1, OPENS + SWELLS, then),
            within: smooth(OPENS + 0.7, WAKES - 0.4, then),
            gone: ((then - WAKES) / BURSTS).clamp(0.0, 1.0),
            gate: GATE.at(then) * left,
            burst: BURST.at(then) * left,
            mist: MIST.at(then) * left,
            closes: smooth(CLOSES, LENGTH - 0.1, then),
            left,
        }
    }
}

/// When its skin bursts, the key turns and the gateway opens, as the shaders are told, whose clock goes on as
/// the scene fades: what had not come when that was cut short never does.
fn comes(cut: Option<f32>) -> [f32; 3] {
    const NEVER: f32 = 1e6;
    [WAKES, TURNS, OPENS].map(|at| match cut {
        Some(cut) if cut < at => NEVER,
        _ => at,
    })
}

// --- Where -----------------------------------------------------------------------------------

/// How many rings the lock has.
pub const RINGS: usize = 5;

/// How large the ball and the lock are, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Size {
    /// How far the piece reaches and how tall it is.
    reach: f32,
    tall: f32,
    /// How far the ball reaches from its middle, full.
    ball: f32,
    /// How far the outmost ring reaches as it lies on the ground.
    seal: f32,
}

/// How high the ball's middle is, against how far it reaches: it stands on the ground, a little in it.
const STANDS: f32 = 0.89;

impl Size {
    /// Round a piece that reaches so far and is so tall, in an area so deep.
    fn of(reach: f32, tall: f32, deepest: f32) -> Size {
        Size {
            reach,
            tall,
            ball: (tall * 0.62).max(reach * 1.25),
            seal: (deepest * 0.95).clamp(reach * 1.1, (tall * 0.8).max(reach * 1.2)),
        }
    }
}

/// How far a tumbler has fallen so long after it was let go: all the way, a little too far, and back.
fn falls(since: f32) -> f32 {
    let x = (since / 0.26).max(0.0);
    1.0 - (-4.2 * x).exp() * (4.0 * x).cos()
}

/// How far something has gone that comes up to speed from `from` to `to`, at a speed of 1 from then on.
fn runs(from: f32, to: f32, at: f32) -> f32 {
    let x = ((at - from) / (to - from)).clamp(0.0, 1.0);
    (to - from) * (x * x * x - 0.5 * x * x * x * x) + (at - to).max(0.0)
}

/// From when the rings whirl, are at their fastest, slow down again, and are still.
const WHIRL: [f32; 4] = [OPENS + 0.1, OPENS + 2.3, WAKES - 0.3, WAKES + 1.5];

/// How far the rings have whirled, of all that they do (0 to 1).
fn whirled(secs: f32) -> f32 {
    let [from, fast, slows, still] = WHIRL;
    let ran = |t: f32| runs(from, fast, t) - runs(slows, still, t);
    ran(secs) / ran(still)
}

/// Where a ring is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Ring {
    /// How far round it has yet to turn to where its mark is in line (radians).
    turned: f32,
    /// How far it is tilted over (radians), and over which way (the way the axis lies it tilts about).
    tilted: f32,
    about: f32,
    /// How high its middle is and how far it reaches, in metres, and half how wide its band is.
    high: f32,
    reach: f32,
    band: f32,
    /// How much of the way round it is there, and how much of it is seen.
    drawn: f32,
    seen: f32,
}

/// How far from its place each ring starts (radians), and how many half turns it tumbles over in all: it
/// ends as level as it began.
const ASTRAY: [f32; RINGS] = [2.3, -2.9, 1.8, -2.5, 3.0];
const TUMBLES: [f32; RINGS] = [5.0, -4.0, 4.0, -3.0, 3.0];

/// The ring that is the `which`th from the inmost, so long after the move was shown.
fn ring(which: usize, secs: f32, size: Size) -> Ring {
    let i = which as f32;
    let starts = SEAL.0 + 0.16 * i;
    // Twice it falls a little nearer to its place, and as the key turns it falls into it.
    let near = 0.30 * falls(secs - 1.30 - 0.13 * i) + 0.32 * falls(secs - 2.05 - 0.09 * (4.0 - i));
    let locks = 0.38 * falls(secs - TURNS - 0.14 * (i + 1.0));
    let whirled = whirled(secs);
    let up = smooth(
        OPENS + 0.10 * (4.0 - i),
        OPENS + 1.5 + 0.10 * (4.0 - i),
        secs,
    );
    // Level again they lie down one after another, the outmost first, about the piece and not under it.
    let rests = smooth(
        WAKES + 1.0 + 0.13 * (4.0 - i),
        WAKES + 2.0 + 0.13 * (4.0 - i),
        secs,
    );
    let flat = size.seal * (0.36 + 0.16 * i);
    let last = size.reach * 1.22 + (size.seal.max(size.reach * 1.9) - size.reach * 1.22) * i / 4.0;
    let wide = size.ball * (1.12 + 0.095 * i);
    let ball = size.ball * STANDS;
    Ring {
        turned: ASTRAY[which] * (1.0 - near - locks) + whirled * (2.6 - 0.9 * i),
        tilted: TUMBLES[which] * PI * whirled,
        about: 0.9 + 2.4 * i + 1.6 * whirled,
        high: ball * up * (1.0 - rests),
        reach: flat + (wide - flat) * up + (last - wide) * rests,
        band: size.seal * 0.058
            + (size.tall * 0.030 - size.seal * 0.058) * up * (1.0 - 0.6 * rests),
        drawn: smooth(starts, starts + 0.95, secs),
        seen: 1.0 - smooth(CLOSES, LENGTH - 0.3, secs),
    }
}

/// Where the key is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Key {
    /// How high its tip is, in metres: under the ground once it is in the lock.
    tip: f32,
    /// How far it is turned from how it goes in, its bit over the slot (radians).
    turned: f32,
    seen: f32,
    /// How long it is.
    long: f32,
}

fn key(secs: f32, size: Size) -> Key {
    let long = size.tall * 0.86;
    let comes = smooth(KEY.0, KEY.1, secs);
    let turns = smooth(TURNS, TURNS + TURNING, secs);
    let sinks = smooth(OPENS - 0.1, OPENS + 1.2, secs);
    Key {
        tip: long * (0.80 * (1.0 - comes) - 0.20 * comes - 0.9 * sinks),
        turned: FRAC_PI_2 * turns - 2.6 * (1.0 - smooth(KEY.0, KEY.1 - 0.1, secs)),
        seen: smooth(KEY.0, KEY.0 + 0.7, secs) * (1.0 - smooth(OPENS + 1.0, OPENS + 1.3, secs)),
        long,
    }
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Gateway {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far the ball reaches when it is full, and how far
    /// the lock does on the ground.
    pub size: Vec4,
    /// How high the key's tip is, how far it is turned, how much of it is seen, and how long it is.
    pub key: Vec4,
    /// How high the ball's middle is and how far it reaches now, how far its skin has gone, and how far the
    /// globes in it have come.
    pub ball: Vec4,
    /// The light of the lines, the burst's light, how far what is on the ground has gone out again, and
    /// what is left of all of it.
    pub goes: Vec4,
    /// When its skin bursts, when the key turns, when the gateway opens, and which way the rings' marks are
    /// in line (radians).
    pub when: Vec4,
    /// The light of the lock, and the color of the sky in the ball, linear.
    pub light: Vec4,
    pub sky: Vec4,
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
    /// Of each ring: how far it is turned and tilted, how high its middle is, and how far it reaches.
    pub rings: [Vec4; RINGS],
    /// And which way the axis lies it tilts about, half how wide it is, how much of it is there, and how
    /// much is seen.
    pub ways: [Vec4; RINGS],
}

scene_material!(
    /// The ground's.
    GroundMaterial,
    gateway: Gateway,
    false,
    GROUND_SHADER,
    3.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The rings' and the key's: solid, so drawn before the rest and into the depth buffer.
    WorksMaterial,
    gateway: Gateway,
    true,
    WORKS_SHADER,
    1.0,
    None,
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The ball's: its far side seen from within first, and its near side over that.
    SkyMaterial,
    gateway: Gateway,
    true,
    SKY_SHADER,
    4.0,
    Some(Face::Back),
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The globes', the dust's, the drops' and the light's about the ball.
    GlobesMaterial,
    gateway: Gateway,
    true,
    GLOBES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many pieces a ring is laid in.
const ROUND: u32 = 120;
/// How much dust is drawn in, how many drops the skin breaks into, how many globes wheel about the ball and
/// go into the piece, how many are left hanging, and the light about the ball.
const MOTES: [u32; 5] = [320, 420, 16, 46, 1];

/// Corners of a mesh as it is built: where each is, which way it faces, what it is of (`KIND_...` in
/// `works.wesl`) and which of those.
#[derive(Default)]
struct Shape {
    at: Vec<[f32; 3]>,
    faces: Vec<[f32; 3]>,
    kinds: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

const KIND_RING: f32 = 0.0;
const KIND_KEY: f32 = 1.0;
const KIND_PEARL: f32 = 2.0;

impl Shape {
    fn corner(&mut self, at: Vec3, faces: Vec3, kind: [f32; 2]) {
        self.at.push(at.to_array());
        self.faces.push(faces.to_array());
        self.kinds.push(kind);
    }

    /// A sheet of so many corners by so many, each where `of` says and facing as it says.
    fn sheet(
        &mut self,
        (along, across): (u32, u32),
        kind: [f32; 2],
        of: impl Fn(u32, u32) -> (Vec3, Vec3),
    ) {
        let first = self.at.len() as u32;
        for i in 0..along {
            for k in 0..across {
                let (at, faces) = of(i, k);
                self.corner(at, faces, kind);
            }
        }
        for i in 0..along - 1 {
            for k in 0..across - 1 {
                let a = first + i * across + k;
                let (b, c, d) = (a + 1, a + across, a + across + 1);
                self.indices.extend([a, c, b, b, c, d]);
            }
        }
    }

    /// What a line of (height, radius) turned about the upright through `foot` makes.
    fn turned(&mut self, foot: Vec3, line: &[(f32, f32)], kind: [f32; 2]) {
        const SIDES: u32 = 20;
        self.sheet((line.len() as u32, SIDES + 1), kind, |i, k| {
            let i = i as usize;
            let (before, after) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
            let way = Vec2::from_angle(TAU * k as f32 / SIDES as f32);
            let (up, out) = (after.0 - before.0, after.1 - before.1);
            let faces = Vec3::new(way.x * up, -out, way.y * up).normalize_or(Vec3::Y);
            let (high, r) = line[i];
            (foot + Vec3::new(way.x * r, high, way.y * r), faces)
        });
    }

    /// A ring of wire, upright, square to z.
    fn hoop(&mut self, middle: Vec3, reach: f32, thick: f32, kind: [f32; 2]) {
        const SIDES: u32 = 10;
        const ALONG: u32 = 40;
        self.sheet((ALONG + 1, SIDES + 1), kind, |i, k| {
            let out = Vec2::from_angle(TAU * i as f32 / ALONG as f32).extend(0.0);
            let round = Vec2::from_angle(TAU * k as f32 / SIDES as f32);
            let faces = out * round.x + Vec3::Z * round.y;
            (middle + out * reach + faces * thick, faces)
        });
    }

    fn block(&mut self, low: Vec3, high: Vec3, kind: [f32; 2]) {
        let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
        for (out, one, other) in [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
        ] {
            for side in [-1.0, 1.0] {
                self.sheet((2, 2), kind, |i, k| {
                    let (a, b) = (i as f32 * 2.0 - 1.0, k as f32 * 2.0 - 1.0);
                    let at = out * side + one * a + other * b;
                    (middle + at * half, out * side)
                });
            }
        }
    }

    fn mesh(self) -> Mesh {
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.faces)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.kinds)
        .with_inserted_indices(Indices::U32(self.indices));
        about_its_foot(mesh)
    }
}

/// The rings and the key in one mesh. A ring's corner is how far round it is (0 to 1), how far across its
/// band (-1 to 1) and on which side of it (-1 or 1), and faces so much outward and so much up, as it lies;
/// the key's are where they are on it, its tip at the origin, 1 long, its bit toward x.
fn works() -> Mesh {
    let mut shape = Shape::default();
    for which in 0..RINGS {
        let kind = [KIND_RING, which as f32];
        // Its top and its underside, and its outer and its inner edge.
        for (faces, [from, to]) in [
            (Vec3::Y, [(-1.0, 1.0), (1.0, 1.0)]),
            (Vec3::NEG_Y, [(1.0, -1.0), (-1.0, -1.0)]),
            (Vec3::X, [(1.0, 1.0), (1.0, -1.0)]),
            (Vec3::NEG_X, [(-1.0, -1.0), (-1.0, 1.0)]),
        ] {
            shape.sheet((ROUND + 1, 2), kind, |i, k| {
                let (across, side): (f32, f32) = if k == 0 { from } else { to };
                (Vec3::new(i as f32 / ROUND as f32, across, side), faces)
            });
        }
    }
    let kind = [KIND_KEY, 0.0];
    // Its stem, with its collars, and the pin it ends in.
    let stem = [
        (0.0, 0.0),
        (0.012, 0.016),
        (0.045, 0.021),
        (0.055, 0.028),
        (0.205, 0.028),
        (0.212, 0.040),
        (0.228, 0.040),
        (0.235, 0.024),
        (0.520, 0.020),
        (0.535, 0.036),
        (0.552, 0.036),
        (0.565, 0.026),
        (0.585, 0.046),
        (0.612, 0.050),
        (0.636, 0.034),
        (0.660, 0.022),
        (0.700, 0.018),
    ];
    shape.turned(Vec3::ZERO, &stem, kind);
    // Its bit: a plate with a way cut in it, and its teeth.
    for (low, high) in [
        ([0.02, 0.062], [0.080, 0.198]),
        ([0.080, 0.062], [0.150, 0.088]),
        ([0.080, 0.106], [0.128, 0.130]),
        ([0.080, 0.148], [0.150, 0.198]),
        ([0.150, 0.166], [0.168, 0.198]),
    ] {
        let [low, high] = [(low, -0.011), (high, 0.011)].map(|([x, y], z)| Vec3::new(x, y, z));
        shape.block(low, high, kind);
    }
    // Its bow: three hoops about a small one, and a pearl in each.
    let middle = Vec3::Y * 0.800;
    shape.hoop(middle, 0.034, 0.011, kind);
    for third in 0..3 {
        let way = Vec2::from_angle(FRAC_PI_2 + TAU * third as f32 / 3.0).extend(0.0);
        shape.hoop(middle + way * 0.112, 0.074, 0.0145, kind);
        let pearl: Vec<(f32, f32)> = (0..=12)
            .map(|i| PI * i as f32 / 12.0)
            .map(|a| (-0.036 * a.cos(), 0.036 * a.sin()))
            .collect();
        shape.turned(
            middle + way * 0.112,
            &pearl,
            [KIND_PEARL, third as f32 / 3.0],
        );
    }
    shape.mesh()
}

/// A ball that reaches 1, twice over: first as it is seen from within (its first texture coordinate 0), and
/// then from without (1).
fn ball() -> Mesh {
    const ROWS: u32 = 48;
    const AROUND: u32 = 72;
    let mut shape = Shape::default();
    for without in [0.0, 1.0f32] {
        let first = shape.indices.len();
        shape.sheet((ROWS + 1, AROUND + 1), [without, 0.0], |i, k| {
            let up = PI * i as f32 / ROWS as f32;
            let way = Vec2::from_angle(TAU * k as f32 / AROUND as f32) * up.sin();
            let at = Vec3::new(way.x, up.cos(), way.y);
            (at, at)
        });
        if without == 1.0 {
            for corners in shape.indices[first..].chunks_mut(3) {
                corners.swap(1, 2);
            }
        }
    }
    shape.mesh()
}

// --- The scene -------------------------------------------------------------------------------

/// The light of the lock, and the color of the sky in the ball, where a look gives none.
const LIGHT: [f32; 3] = [0.98, 0.78, 0.42];
const SKY: [f32; 3] = [0.42, 0.20, 0.98];
/// How bright the light of the gateway is on the piece, against the environment's own light on the table;
/// and the burst's.
const LIT: f32 = 0.36;
const BRIGHT: f32 = 0.62;
/// The mist: how high it stands against how tall the piece is, how thick (how much of the light through as
/// much of it as it reaches is lost, as a power of e), and its color.
const HIGH: f32 = 0.7;
const THICK: f32 = 1.7;
const HAZE: Vec3 = Vec3::new(0.0060, 0.0045, 0.0120);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Mist(Handle<AirMaterial>),
    Ground(Handle<GroundMaterial>),
    Works(Handle<WorksMaterial>),
    Sky(Handle<SkyMaterial>),
    Globes(Handle<GlobesMaterial>),
    /// The gateway's light, to the left (-1) or the right (1) behind the piece, with its intensity at its
    /// brightest.
    Gate(f32, f32),
    /// The burst's, before the piece and over it, with its intensity.
    Burst(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    grounds: ResMut<'w, Assets<GroundMaterial>>,
    works: ResMut<'w, Assets<WorksMaterial>>,
    skies: ResMut<'w, Assets<SkyMaterial>>,
    globes: ResMut<'w, Assets<GlobesMaterial>>,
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
        let Element::Gateway(look) = &rising.element else {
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
        let size = Size::of(reach, tall, plot.keeps.x);
        let gateway = Gateway {
            size: Vec4::new(reach, tall, size.ball, size.seal),
            when: Vec4::new(WAKES, TURNS, OPENS, faces.0.to_angle()),
            light: linear(look.light.unwrap_or(LIGHT)).extend(0.0),
            sky: linear(look.sky.unwrap_or(SKY)).extend(0.0),
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        commands.entity(entity).insert(faces);
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (mist, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Mist"), Part::Mist(mist), air, ChildOf(entity)));
        let (middle, sheet) = plot.sheet();
        let middle = Vec3::new(middle.x, 0.0, middle.y);
        let ground = makers.grounds.add(GroundMaterial {
            gateway,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The lock's lines"),
            Part::Ground(ground.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, sheet))),
            MeshMaterial3d(ground),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen(),
            ChildOf(entity),
        ));
        let rings = makers.works.add(WorksMaterial {
            gateway,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The lock's rings and its key"),
            Part::Works(rings.clone()),
            Mesh3d(meshes.add(works())),
            MeshMaterial3d(rings),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let sky = makers.skies.add(SkyMaterial {
            gateway,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The gateway"),
            Part::Sky(sky.clone()),
            Mesh3d(meshes.add(ball())),
            MeshMaterial3d(sky),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let globes = makers.globes.add(GlobesMaterial {
            gateway,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Globes and dust"),
            Part::Globes(globes.clone()),
            Mesh3d(meshes.add(quads(&MOTES))),
            MeshMaterial3d(globes),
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
        let (light, sky) = (look.light.unwrap_or(LIGHT), look.sky.unwrap_or(SKY));
        lamp(
            "The gateway's light",
            Part::Gate(-1.0, lumens * LIT * 2.0),
            sky,
        );
        lamp(
            "The gateway's light",
            Part::Gate(1.0, lumens * LIT * 2.0),
            light,
        );
        lamp("The burst's light", Part::Burst(lumens * BRIGHT), light);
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
        let Element::Gateway(look) = &rising.element else {
            continue;
        };
        let hinge = Hinge::at(rising.secs, rising.cut);
        let (then, left) = then(rising.secs, rising.cut);
        let foot = foot.translation();
        let (reach, tall) = (rising.reach, rising.tall);
        let now = |g: &mut Gateway| {
            let size = Size {
                reach,
                tall,
                ball: g.size.z,
                seal: g.size.w,
            };
            g.foot = foot.extend(rising.secs);
            let is = key(then, size);
            g.key = Vec4::new(is.tip, is.turned, is.seen * left, is.long);
            let ball = size.ball * hinge.ball;
            g.ball = Vec4::new(ball * STANDS, ball, hinge.gone, hinge.within);
            g.goes = Vec4::new(hinge.lines, hinge.burst, hinge.closes, left);
            g.when = Vec3::from(comes(rising.cut)).extend(g.when.w);
            for which in 0..RINGS {
                let is = ring(which, then, size);
                g.rings[which] = Vec4::new(is.turned, is.tilted, is.high, is.reach);
                g.ways[which] = Vec4::new(is.about, is.band, is.drawn, is.seen * left);
            }
        };
        let (bright, to) = match part {
            Part::Mist(h) => {
                airs.now(h, foot, rising.secs, |air| {
                    let wide = air.fills(reach);
                    air.shape = Vec4::new(wide, wide * 0.9, 0.0, tall * HIGH);
                    air.body = HAZE.extend(THICK * hinge.mist / wide);
                    air.moves = Vec4::new(0.14 * rising.secs, 0.0, 1.1 / wide, 0.75);
                    air.grain.y = 1.8;
                    air.lays = Vec4::new(0.85, 0.35, 0.0, 0.0);
                    let sky = linear(look.sky.unwrap_or(SKY));
                    let glows = 0.16 * hinge.gate + 0.16 * hinge.burst;
                    air.lit(0, Vec3::Y * tall * 0.3, reach * 2.6, sky * glows);
                    let light = linear(look.light.unwrap_or(LIGHT));
                    air.lit(1, Vec3::ZERO, reach * 1.2, light * 0.05 * hinge.lines);
                });
                continue;
            }
            Part::Ground(h) => {
                if let Some(mut m) = makers.grounds.get_mut(h) {
                    now(&mut m.gateway);
                }
                continue;
            }
            Part::Works(h) => {
                if let Some(mut m) = makers.works.get_mut(h) {
                    now(&mut m.gateway);
                }
                continue;
            }
            Part::Sky(h) => {
                if let Some(mut m) = makers.skies.get_mut(h) {
                    now(&mut m.gateway);
                }
                continue;
            }
            Part::Globes(h) => {
                if let Some(mut m) = makers.globes.get_mut(h) {
                    now(&mut m.gateway);
                }
                continue;
            }
            Part::Gate(side, lumens) => {
                // Behind its shoulders, whoever looks from wherever: it is drawn by its edges.
                let toward = faces.0;
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.25 - toward * 0.8) * reach.max(tall * 0.45);
                (lumens * hinge.gate, Vec3::new(level.x, tall * 0.8, level.y))
            }
            Part::Burst(lumens) => {
                let out = Vec3::new(faces.0.x, 0.0, faces.0.y) * reach * 1.1;
                (lumens * hinge.burst, out + Vec3::Y * tall * 1.1)
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct GatewayPlugin;

impl Plugin for GatewayPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                GROUND_SHADER,
                include_bytes!("gateway/ground.wesl").as_slice(),
            ),
            (
                WORKS_SHADER,
                include_bytes!("gateway/works.wesl").as_slice(),
            ),
            (SKY_SHADER, include_bytes!("gateway/sky.wesl").as_slice()),
            (
                GLOBES_SHADER,
                include_bytes!("gateway/globes.wesl").as_slice(),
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
            MaterialPlugin::<WorksMaterial>::default(),
            MaterialPlugin::<SkyMaterial>::default(),
            MaterialPlugin::<GlobesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// Round a piece that stands 80 mm tall, in an area with room for it.
    fn size() -> Size {
        Size::of(0.026, 0.08, 0.07)
    }

    #[test]
    fn the_lock_is_open_before_the_ball_is_there_and_nothing_of_it_is_left() {
        let start = Hinge::at(0.0, None);
        assert_eq!(
            start,
            Hinge {
                left: 1.0,
                ..default()
            }
        );
        // The rings are there as the key comes down, which is in before it turns, and it has turned before the
        // ball swells; the ball is full before the piece is up, and that is up before it bursts.
        const { assert!(SEAL.1 < KEY.1 && KEY.1 < TURNS && TURNS + TURNING < OPENS) };
        const { assert!(OPENS + SWELLS < RISE_AT + RISE && RISE_AT + RISE < WAKES) };
        const { assert!(WAKES + BURSTS < CLOSES && HOLDS < PLAYS && PLAYS < LENGTH) };
        let whole = Hinge::at(WAKES, None);
        assert_eq!((whole.dark, whole.lines, whole.ball), (1.0, 1.0, 1.0));
        assert_eq!((whole.within, whole.gone, whole.burst), (1.0, 0.0, 0.0));
        let end = Hinge::at(LENGTH, None);
        assert_eq!((end.dark, end.lines, end.gate), (0.0, 0.0, 0.0));
        assert_eq!((end.burst, end.mist), (0.0, 0.0));
        assert_eq!((end.gone, end.closes), (1.0, 1.0));
    }

    #[test]
    fn the_scene_cut_short_fades_from_where_it_was() {
        let cut = WAKES + 0.4;
        let mut last = Hinge::at(cut, Some(cut));
        assert_eq!(last, Hinge::at(cut, None));
        for i in 1..=20 {
            let now = Hinge::at(cut + CUT * i as f32 / 20.0, Some(cut));
            assert!(now.dark <= last.dark && now.left <= last.left && now.burst <= last.burst);
            assert_eq!((now.ball, now.gone), (last.ball, last.gone));
            last = now;
        }
        assert_eq!((last.dark, last.left, last.gate), (0.0, 0.0, 0.0));
    }

    #[test]
    fn what_had_not_come_when_it_was_cut_short_never_does() {
        assert_eq!(comes(None), [WAKES, TURNS, OPENS]);
        assert_eq!(comes(Some(WAKES + 0.1)), [WAKES, TURNS, OPENS]);
        let [bursts, turns, opens] = comes(Some(WAKES - 0.1));
        assert!(bursts > LENGTH + CUT && (turns, opens) == (TURNS, OPENS));
        assert!(comes(Some(1.0)).iter().all(|at| *at > LENGTH + CUT));
    }

    #[test]
    fn nothing_in_it_flashes() {
        for t in moments() {
            let (a, b) = (Hinge::at(t, None), Hinge::at(t + 0.01, None));
            for (was, is) in [(a.gate, b.gate), (a.burst, b.burst), (a.lines, b.lines)] {
                assert!((is - was).abs() < 0.06, "at {t}");
            }
        }
        // The burst's light comes up once.
        let bursts = |t: f32| Hinge::at(t, None).burst;
        let ups = moments().filter(|t| bursts(*t) == 0.0 && bursts(t + 0.01) > 0.0);
        assert_eq!(ups.count(), 1);
    }

    #[test]
    fn the_rings_marks_fall_into_line_as_the_key_turns() {
        for (which, astray) in ASTRAY.into_iter().enumerate() {
            let at = |t: f32| ring(which, t, size());
            assert_eq!((at(0.0).turned, at(0.0).drawn), (astray, 0.0));
            // Twice nearer, and not in line before the key turns.
            assert!(at(2.0).turned.abs() < at(1.0).turned.abs() && at(TURNS).turned.abs() > 0.5);
            assert!(at(OPENS + 0.1).turned.abs() < 0.06, "{which}");
            // Nothing jumps: no faster than a tumbler falls.
            assert!(moments().all(|t| (at(t + 0.01).turned - at(t).turned).abs() < 0.2));
        }
    }

    #[test]
    fn the_rings_go_round_the_ball_and_lie_down_again_about_the_piece() {
        let size = size();
        for which in 0..RINGS {
            let at = |t: f32| ring(which, t, size);
            // They lie level until they leave the ground, and at the end.
            for t in [0.0, OPENS, LENGTH] {
                let is = at(t);
                assert!(is.tilted.sin().abs() < 1e-3 && is.high.abs() < 1e-4, "{t}");
            }
            // Round the ball while that is whole, and never through the piece.
            for t in moments().filter(|t| *t > RISE_AT + 0.6) {
                let is = at(t);
                let clear = if t < WAKES + BURSTS {
                    size.ball
                } else {
                    size.reach
                };
                assert!(is.reach - is.band * 0.3 > clear, "{which} at {t}");
            }
            // The outmost lies down first.
            if which > 0 {
                let (one, other) = (ring(which - 1, WAKES + 1.6, size), at(WAKES + 1.6));
                assert!(other.high < one.high);
            }
            assert_eq!(at(LENGTH).seen, 0.0);
        }
    }

    #[test]
    fn the_key_is_in_the_lock_before_it_turns_and_gone_before_the_piece_comes() {
        let at = |t: f32| key(t, size());
        assert!(at(KEY.0).tip > 0.0 && at(KEY.0).seen == 0.0);
        let there = at(TURNS);
        assert!(there.tip < 0.0 && there.seen == 1.0);
        // Its bit over the slot, which is toward whoever looks; and turned, its bow broad to them.
        assert!(there.turned.abs() < 1e-5);
        assert!((at(TURNS + TURNING).turned - FRAC_PI_2).abs() < 1e-5);
        assert_eq!(at(OPENS + 1.3).seen, 0.0);
    }

    #[test]
    fn the_ball_hides_the_piece_and_the_lock_is_no_larger_than_its_area() {
        let of = size();
        let (middle, high) = (of.ball * STANDS, of.tall);
        assert!(middle + of.ball > high * 1.1 && of.ball > of.reach);
        // In a great area no larger than it need be, and in a strait still about it.
        assert!(Size::of(0.026, 0.08, 0.3).seal < 0.07);
        assert!(Size::of(0.026, 0.08, 0.005).seal > 0.026);
    }

    #[test]
    fn the_ball_faces_out_as_it_is_seen_from_without_and_in_from_within() {
        let mesh = ball();
        let (
            Some(VertexAttributeValues::Float32x3(at)),
            Some(VertexAttributeValues::Float32x2(of)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        )
        else {
            panic!("positions and what each is of");
        };
        let corners: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in corners.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(at[t[i]]));
            let out = (b - a).cross(c - a).dot(a + b + c);
            let without = of[t[0]][0] == 1.0;
            // (At its poles there is nothing between two of the three.)
            assert!(out.abs() < 1e-6 || (out > 0.0) == without);
        }
        // From within first: it is behind.
        assert_eq!(
            (of[corners[0]][0], of[*corners.last().unwrap()][0]),
            (0.0, 1.0)
        );
    }

    #[test]
    fn its_rings_and_its_key_are_told_apart() {
        let mesh = works();
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO, "where it stands");
        let (
            Some(VertexAttributeValues::Float32x3(at)),
            Some(VertexAttributeValues::Float32x2(of)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_UV_0),
        )
        else {
            panic!("positions and what each is of");
        };
        let at = &at[..crate::sea::drawn(&mesh)];
        for which in 0..RINGS {
            let ring = at
                .iter()
                .zip(of)
                .filter(|(_, k)| **k == [KIND_RING, which as f32]);
            assert!(ring.clone().count() > 0);
            for ([round, across, side], _) in ring {
                assert!((0.0..=1.0).contains(round));
                assert_eq!((across.abs(), side.abs()), (1.0, 1.0));
            }
        }
        // The key is 1 long, from its tip.
        let key = at.iter().zip(of).filter(|(_, k)| k[0] >= KIND_KEY);
        let (low, high) = key.fold((1f32, 0f32), |(low, high), (p, _)| {
            (low.min(p[1]), high.max(p[1]))
        });
        assert!(low.abs() < 1e-5 && (high - 1.0).abs() < 0.02, "{high}");
    }

    #[test]
    fn its_shaders_have_its_numbers() {
        let globes = include_str!("gateway/globes.wesl");
        assert!(globes.contains(&format!("const BURSTS: f32 = {BURSTS};")));
        assert!(globes.contains(&format!("full * {STANDS},")));
        let works = include_str!("gateway/works.wesl");
        assert!(works.contains(&format!("array<vec4<f32>, {RINGS}>")));
    }
}
