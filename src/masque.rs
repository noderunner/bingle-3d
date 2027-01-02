//! A piece that awakens in a masque, for a piece whose look says `masque` (format 77): the room goes
//! dark, and a rotting stage comes up out of the area (`cast.rs`), as small as it must be to stand in
//! it; its footlights catch, one after another; its curtain parts on a country that is not this one,
//! under two suns and black stars; the trap opens in the boards and the piece is raised through it,
//! slowly, its back to that light, no larger than one who plays on such a stage. For a moment nothing
//! moves. Then a sign burns behind it (`WAKES`) and its eyes light. It bows (`BOWS`); the curtain
//! closes (`CLOSES`), the footlights go out one by one, and the stage goes down again; and the piece,
//! left standing alone in the light of the sign, grows until it is as large as it is (`GROWS`). It is
//! told, waited for and looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element`
//! this is): a move played meanwhile cuts it short, the camera is carried to it where it follows what
//! is played, and a player who has turned the pieces' motion off sees none of it.
//!
//! **The stage fits its area** ([`stands`], `plot.rs`): it is turned once, as it begins, to where it is
//! to be looked at from ([`cast::Looker`]), or a little aside of that where it has more room so, and is
//! as large as there is room for, never larger than the piece asks for; where even the smallest has no
//! room it is cut off at the area's outline. Everything here is said in its own frame (x to the right
//! of whoever looks at it, y up, z toward them), and in heights of the piece's as it stands on it
//! ([`OPENING`] is how large the opening is that its curtain hangs in). The board draws the piece as
//! small as that until it grows ([`Play::sized`], through `sea::Rising::sized`).
//!
//! **Nothing in it is a picture stood up**: the other country is towers and two suns behind the opening
//! ([`country`]), in golden air (`air.rs`), and is there from behind and from above as well. The stage
//! is a model of the look's, made for a piece 40 mm tall, with one clip made to the times here: its
//! footlights and its sign are its own. The rest is drawn by three shaders of our own: the boards and
//! the trap in them (`masque/boards.wesl`), the curtain, bent in its vertex shader
//! (`masque/curtain.wesl`), and what is light: the dust, the smoke of the trap, the black stars, the
//! glow of the footlights, of the sign and of its eyes (`masque/motes.wesl`).
//!
//! **Nothing in it flashes**: each light comes up once, wavers a little and goes out.
//!
//! What is how strong when ([`Play`]) has no systems in it.

use std::f32::consts::{PI, TAU};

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
use crate::board::BoardFloor;
use crate::cast::{self, Cast, Cut, Cutter, Faces, Looker, UNSEEN};
use crate::environment::{Chosen, Environments};
use crate::plot::{Plot, Plots};
use crate::sea::{
    CUT, Element, Rising, Shared, Swell, about_its_foot, chance, floor_from, linear, quads, smooth,
};
use crate::umbra::scene_material;

const BOARDS_SHADER: &str = "shaders/masque_boards.wesl";
const CURTAIN_SHADER: &str = "shaders/masque_curtain.wesl";
const MOTES_SHADER: &str = "shaders/masque_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the stage starts to come up: when its clip starts. And when it stands there.
pub const STAGE_AT: f32 = 0.2;
pub const STANDS: f32 = 1.9;
/// When its footlights catch, the first of them and the last.
pub const LIGHTS: (f32, f32) = (1.6, 2.3);
/// When its curtain parts, and when it has.
pub const PARTS: (f32, f32) = (2.4, 3.9);
/// When the trap opens, and when it has.
const TRAP: (f32, f32) = (3.3, 3.9);
/// When the piece starts to be raised through it, and how long that takes.
pub const RISE_AT: f32 = 3.9;
pub const RISE: f32 = 2.6;
/// When the sign burns and its eyes light, and when it bows.
pub const WAKES: f32 = 7.1;
pub const BOWS: f32 = 9.0;
/// When the curtain starts to close.
pub const CLOSES: f32 = 9.9;
/// When the footlights go out, the first of them and the last; and when the stage goes down.
pub const DARKENS: (f32, f32) = (CLOSES + 0.7, CLOSES + 1.4);
const LEAVES: (f32, f32) = (CLOSES + 1.0, CLOSES + 1.9);
/// When the piece starts to grow, and when it is as large as it is.
pub const GROWS: (f32, f32) = (CLOSES + 1.7, CLOSES + 3.2);
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = GROWS.1 + 0.3;
pub const HOLDS: f32 = GROWS.1 + 0.1;
pub const LENGTH: f32 = GROWS.1 + 0.9;

const DARK: Swell = Swell(0.0, 1.5, GROWS.1 - 0.4, LENGTH);
const BOARDS: Swell = Swell(0.3, 1.9, CLOSES + 1.3, CLOSES + 2.2);
const AIR: Swell = Swell(0.6, 2.8, GROWS.1 - 0.3, LENGTH - 0.1);
const FOOT: Swell = Swell(LIGHTS.0, LIGHTS.1 + 0.2, DARKENS.0, DARKENS.1);
const BEAMS: Swell = Swell(PARTS.0 + 0.3, PARTS.1, CLOSES + 0.2, CLOSES + 1.1);
const SMOKE: Swell = Swell(TRAP.0, RISE_AT + 0.4, RISE_AT + RISE - 0.4, WAKES + 1.0);
const SIGN: Swell = Swell(WAKES, WAKES + 0.55, CLOSES - 0.1, CLOSES + 0.7);
const EYES_LIT: Swell = Swell(WAKES + 0.15, WAKES + 0.7, BOWS - 0.1, BOWS + 0.4);
const GOLD: Swell = Swell(GROWS.0 - 0.3, GROWS.0 + 0.6, GROWS.1 - 0.1, LENGTH - 0.1);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Play {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How much of the boards is laid, and how thick the air is.
    pub boards: f32,
    pub air: f32,
    /// How far up the stage is.
    pub stands: f32,
    /// How bright the footlights are, and the two beams on the piece.
    pub foot: f32,
    pub beams: f32,
    /// How far the curtain is parted, and how far the trap is open.
    pub parted: f32,
    pub trap: f32,
    pub smoke: f32,
    /// How bright the sign burns, and the piece's eyes.
    pub sign: f32,
    pub eyes: f32,
    /// How far the piece has grown to its own size, and how bright the light is that it grows in.
    pub grown: f32,
    pub gold: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Play {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Play {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let raised = RISE_AT + RISE;
        Play {
            dark: DARK.at(then) * left,
            boards: BOARDS.at(then) * left,
            air: AIR.at(then) * left,
            stands: smooth(STAGE_AT, STANDS, then)
                * (1.0 - smooth(LEAVES.0, LEAVES.1, then))
                * left,
            foot: FOOT.at(then) * left,
            beams: BEAMS.at(then) * left,
            parted: smooth(PARTS.0, PARTS.1, then) * (1.0 - smooth(CLOSES, CLOSES + 1.1, then)),
            // It shuts under the piece once it is up.
            trap: smooth(TRAP.0, TRAP.1, then) * (1.0 - smooth(raised - 0.1, raised + 0.35, then)),
            smoke: SMOKE.at(then) * left,
            sign: SIGN.at(then) * left,
            eyes: EYES_LIT.at(then) * left,
            // Cut short, it is its own size by the time all is gone.
            grown: smooth(GROWS.0, GROWS.1, then).max(1.0 - left),
            gold: GOLD.at(then) * left,
            left,
        }
    }

    /// How large the piece is drawn against its own size, being `small` on the stage.
    pub fn sized(&self, small: f32) -> f32 {
        small + (1.0 - small) * self.grown
    }

    /// How bright the sign burns, wavering.
    pub fn burns(&self, secs: f32) -> f32 {
        self.sign * (0.94 + 0.06 * (secs * 6.0).sin())
    }

    /// How bright the footlights are, wavering: gas.
    pub fn gas(&self, secs: f32) -> f32 {
        self.foot * (0.94 + 0.04 * (secs * 11.0).sin() + 0.02 * (secs * 17.3).sin())
    }
}

// --- Where -----------------------------------------------------------------------------------

/// The opening the curtain hangs in, in heights of the piece's: half how wide it is, how high, and
/// how far behind the piece's middle.
pub const OPENING: Vec3 = Vec3::new(0.82, 1.50, 0.56);
/// How tall a piece the stage's model is made for, in metres.
pub const MADE_FOR: f32 = 0.04;
/// Where the sign burns: how high, how far behind the piece, and how far it reaches.
pub const SIGN_AT: Vec3 = Vec3::new(1.04, 0.36, 0.40);
/// Where the two beams on the piece come from, the one from the right of it.
const BEAMS_FROM: Vec3 = Vec3::new(0.95, 1.75, 0.95);
/// Where the sign's light is.
const SIGN_LIGHT: Vec3 = Vec3::new(0.0, SIGN_AT.x + 0.12, -SIGN_AT.y + 0.10);
/// How far the stage reaches: to either side, behind the piece's middle and before it.
const REACHES: Vec3 = Vec3::new(1.24, 0.92, 1.02);
/// The smallest it is made, and how far (degrees) it is turned aside of whoever looks for more room.
const SMALLEST: f32 = 0.40;
const ASIDE: [f32; 9] = [0.0, 6.0, -6.0, 12.0, -12.0, 18.0, -18.0, 24.0, -24.0];
/// How far down the stage goes to be out of sight, in heights of the piece's: as tall as it is.
const DOWN: f32 = 2.2;
/// The most eyes a piece is given.
pub const EYES: usize = 2;

/// How the stage stands for a piece so tall on this ground, looked at from `toward` (level, 1 long): the
/// way it is turned, and how large, against how large the piece asks for.
pub fn stands(plot: &Plot, tall: f32, toward: Vec2) -> (Vec2, f32) {
    let corners = [
        Vec2::new(REACHES.x, -REACHES.y),
        Vec2::new(REACHES.x, REACHES.z),
        Vec2::new(-REACHES.x, REACHES.z),
        Vec2::new(-REACHES.x, -REACHES.y),
    ];
    let edge: Vec<Vec3> = (0..4)
        .flat_map(|i| (0..8).map(move |k| corners[i].lerp(corners[(i + 1) % 4], k as f32 / 8.0)))
        .map(|p| Vec3::new(p.x, 0.0, p.y) * tall)
        .collect();
    let room = |front: Vec2| {
        edge.iter()
            .map(|p| {
                let at = placed(*p, front).xz();
                plot.ends(at.normalize()) / at.length()
            })
            .fold(1.0, f32::min)
    };
    let (mut best, mut most, mut large) = (toward, f32::MIN, 0.0);
    for aside in ASIDE {
        let front = Vec2::from_angle(f32::to_radians(aside)).rotate(toward);
        let fits = room(front);
        // Turned aside only for what it is worth.
        let worth = fits * (1.0 - 0.006 * f32::abs(aside));
        if worth > most + 1e-4 {
            (best, most, large) = (front, worth, fits);
        }
    }
    (best, large.clamp(SMALLEST, 1.0))
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Masque {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, on the stage, and when the sign burns.
    pub size: Vec4,
    /// The way the stage is turned (x, z), how tall the piece is by itself, and how much of the boards
    /// is laid.
    pub front: Vec4,
    /// The opening: half how wide, how high, how far behind the piece, in metres; and how far up the
    /// stage is.
    pub opening: Vec4,
    /// How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    /// left of all of it.
    pub comes: Vec4,
    /// How bright the footlights are, the beams, the sign and the eyes.
    pub light: Vec4,
    /// The curtain's cloth, linear, and how bright the light is that the piece grows in.
    pub cloth: Vec4,
    /// The sign's light, linear, and how far it reaches, in metres.
    pub sign: Vec4,
    /// Where the piece's eyes are from its foot (0 for the fourth: none).
    pub eyes: [Vec4; EYES],
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// The boards'.
    BoardsMaterial,
    masque: Masque,
    false,
    BOARDS_SHADER,
    3.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The curtain's: solid, whichever fold of it lies before another.
    CurtainMaterial,
    masque: Masque,
    true,
    CURTAIN_SHADER,
    1.5,
    None,
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The dust's, the smoke's, the black stars' and every glow's.
    MotesMaterial,
    masque: Masque,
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

/// How many points a half of the curtain has across, and up.
const ACROSS: u32 = 120;
const UP: u32 = 44;

/// The curtain: its left half, its right half and the valance over them, each a grid whose first
/// texture coordinates are how far along it from its own edge and how far up it a point is (0 to 1),
/// and whose second which of the three it is (-1, 1, and 0 for the valance).
fn curtain() -> Mesh {
    let (mut at, mut lies, mut which, mut indices) = (vec![], vec![], vec![], vec![]);
    for side in [-1.0f32, 1.0, 0.0] {
        let first = at.len() as u32;
        for j in 0..=UP {
            for i in 0..=ACROSS {
                let (u, v) = (i as f32 / ACROSS as f32, j as f32 / UP as f32);
                at.push([u, v, 0.0]);
                lies.push([u, v]);
                which.push([side, 0.0]);
            }
        }
        for j in 0..UP {
            for i in 0..ACROSS {
                let a = first + j * (ACROSS + 1) + i;
                let b = a + ACROSS + 1;
                indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    about_its_foot(grid(at, lies, which, indices))
}

/// Where the two suns of the other country are on the stage, and how large each is.
const SUNS_AT: [(Vec3, f32); 2] = [
    (Vec3::new(-0.40, 0.98, -0.80), 0.115),
    (Vec3::new(0.43, 0.84, -0.76), 0.070),
];

/// The other country's towers: three rows of them behind the opening, the farther the taller, each a
/// stack of narrowing stages with a needle on it, some leaning, some with a stage wider than what bears
/// it. In the frame of the stage's model, whose front is its -z.
fn country() -> Mesh {
    let (mut at, mut up, mut indices) = (vec![], vec![], vec![]);
    for (row, (behind, many, high)) in [(0.66, 6, 0.62), (0.76, 9, 0.86), (0.87, 11, 1.12)]
        .into_iter()
        .enumerate()
    {
        for i in 0..many {
            let own = |k: u32| chance(97_001 + 131 * row as u32 + 11 * i + k);
            let x = ((i as f32 + 0.5 + 0.5 * (own(0) - 0.5)) / many as f32 - 0.5) * 1.56;
            // None of the nearest before the middle, where the piece stands.
            if row == 0 && x.abs() < 0.42 {
                continue;
            }
            let tall = high * (0.42 + 0.58 * own(1));
            let half = (0.040 + 0.030 * own(2)) * if row == 0 { 1.2 } else { 1.0 };
            let leans = (own(3) - 0.5) * 0.16;
            let stages = 4;
            for stage in 0..=stages {
                let (from, to) = (stage as f32, stage as f32 + 1.0);
                let k = |of: f32| (of / (stages as f32 + 1.4)).min(1.0);
                let needle = stage == stages;
                let to = if needle { to + 0.4 } else { to };
                let narrows = |k: f32| half * (1.0 - 0.62 * k);
                let wider = if needle {
                    0.28
                } else {
                    0.72 + 0.55 * own(4 + stage)
                };
                let low = narrows(k(from)) * wider;
                let top = if needle { 0.001 } else { low * 0.90 };
                let middle = |k: f32| Vec3::new(x + leans * k * tall, k * tall, behind);
                block(
                    (&mut at, &mut up, &mut indices),
                    (middle(k(from)), low),
                    (middle(k(to)), top),
                );
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_indices(Indices::U32(indices))
}

/// A block of six sides from one place up to another, half so wide at each.
fn block(
    (at, up, indices): (&mut Vec<[f32; 3]>, &mut Vec<[f32; 3]>, &mut Vec<u32>),
    (low, wide): (Vec3, f32),
    (high, narrow): (Vec3, f32),
) {
    const SIDES: u32 = 6;
    let way = |i: u32| {
        let turn = TAU * (i % SIDES) as f32 / SIDES as f32;
        Vec3::new(turn.cos(), 0.0, turn.sin())
    };
    let mut face = |corners: &[Vec3], faces: Vec3| {
        let first = at.len() as u32;
        at.extend(corners.iter().map(|c| c.to_array()));
        up.extend(corners.iter().map(|_| faces.to_array()));
        let fan = 1..corners.len() as u32 - 1;
        indices.extend(fan.flat_map(|i| [first, first + i, first + i + 1]));
    };
    for i in 0..SIDES {
        let (a, b) = (way(i), way(i + 1));
        let side = [
            low + a * wide,
            high + a * narrow,
            high + b * narrow,
            low + b * wide,
        ];
        face(&side, (a + b).normalize());
    }
    let top: Vec<Vec3> = (0..SIDES).rev().map(|i| high + way(i) * narrow).collect();
    face(&top, Vec3::Y);
}

fn grid(at: Vec<[f32; 3]>, lies: Vec<[f32; 2]>, which: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lies)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, which)
    .with_inserted_indices(Indices::U32(indices))
}

/// How many footlights there are: as many as the stage's model has shells for them.
pub const FOOTLIGHTS: u32 = 9;
/// How many sparks there are that go up round the piece as it grows, motes of dust, puffs of the trap's
/// smoke, footlights' glows, scraps of cloth that whirl about the piece as the sign burns, the sign's own
/// glow, eyes', and black stars.
const MOTES: [u32; 8] = [320, 300, 80, FOOTLIGHTS, 130, 1, EYES as u32, 11];
/// Those of them that stand in a row, and are told which they are.
const COUNTED: [usize; 3] = [3, 6, 7];

/// Their mesh: `sea::quads`, but that the fourth number of one that stands in a row says where in it
/// (0 to 1, the middle of its share).
fn motes() -> Mesh {
    counted(&MOTES, &COUNTED)
}

/// So many quads of each kind, those of the kinds `rows` names told where among their kind they
/// come.
pub fn counted(kinds: &[u32], rows: &[usize]) -> Mesh {
    let mut mesh = quads(kinds);
    if let Some(VertexAttributeValues::Float32x2(all)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_1) {
        let mut first = 0;
        for (kind, many) in kinds.iter().enumerate() {
            let end = first + 4 * *many as usize;
            if rows.contains(&kind) {
                for (i, one) in all[first..end].iter_mut().enumerate() {
                    one[1] = ((i / 4) as f32 + 0.5) / *many as f32;
                }
            }
            first = end;
        }
    }
    mesh
}

// --- The scene -------------------------------------------------------------------------------

/// The curtain's cloth and the sign's light, where a look gives none.
const CLOTH: [f32; 3] = [0.62, 0.45, 0.10];
const LIGHT: [f32; 3] = [1.0, 0.80, 0.16];
/// How bright the inside is of what is cut by the board's border, against the cloth's color.
const CUT_LIGHT: f32 = 0.03;
/// The footlights' light, the beams' and that of the other country's suns.
const GAS: [f32; 3] = [1.0, 0.66, 0.30];
const LIME: [f32; 3] = [0.96, 0.95, 0.78];
const SUNS: [f32; 3] = [0.92, 0.82, 0.50];
/// How bright each is on the piece, against the environment's own light on the table.
const FOOTLIT: f32 = 0.42;
const LIMELIT: f32 = 0.80;
const SUNLIT: f32 = 0.60;
const BURNS: f32 = 1.15;
/// The air: how thick it is (how much of the light through as much of it as it reaches is lost, as a
/// power of e), its color where only the room lights it, and how bright in it are the suns, the light on
/// the piece and the sign.
const THICK: f32 = 3.2;
const THICK_GOLD: f32 = 5.0;
const DUSTY: Vec3 = Vec3::new(0.0075, 0.0050, 0.0024);
const IN_AIR: Vec3 = Vec3::new(0.62, 0.10, 0.34);
/// What the dust takes of a light that falls on it.
const WARM: Vec3 = Vec3::new(1.15, 0.80, 0.48);
/// The towers' stone, and the suns' light, linear.
const STONE: LinearRgba = LinearRgba::new(0.014, 0.008, 0.007, 1.0);
const SUN: LinearRgba = LinearRgba::new(1.7, 0.86, 0.17, 1.0);

/// A part of the masque, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Air(Handle<AirMaterial>),
    Boards(Handle<BoardsMaterial>),
    /// The other country's towers; and one of its suns, by which it is.
    Towers,
    Sun(usize),
    Curtain(Handle<CurtainMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The stage, and whether it has begun its clip.
    Stage(bool),
    /// A lamp, with its intensity at its brightest: the footlights', to the left and the right; the
    /// beams'; the other country's, from behind; and the sign's.
    Foot(f32),
    Beam(f32),
    Suns(f32),
    Sign(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    boards: ResMut<'w, Assets<BoardsMaterial>>,
    curtains: ResMut<'w, Assets<CurtainMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
    cutter: Cutter<'w>,
}

/// A place of the stage's own frame, from the piece's foot in the world's.
fn placed(at: Vec3, front: Vec2) -> Vec3 {
    let right = Vec2::new(front.y, -front.x);
    let level = right * at.x + front * at.z;
    Vec3::new(level.x, at.y, level.y)
}

/// Gives the masque that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    floor: Res<BoardFloor>,
    cast: Res<Cast>,
    (mut plots, airs): (Plots, Option<Airs>),
    mut begun: Query<(Entity, &mut Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<crate::map_zoom::Zooms>>,
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, mut rising, foot, on) in &mut begun {
        let Element::Masque(look) = rising.element.clone() else {
            continue;
        };
        let border = floor_from(floor.0, rising.on_table(foot.translation).xz());
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(&rising, foot.translation, on.0);
        let (front, small) = stands(&plot, rising.tall, looker.faces(world).0);
        // The board draws the piece as small, until it grows.
        rising.small = small;
        let rising = &*rising;
        commands.entity(entity).insert(Faces(front));
        let (reach, tall) = (rising.reach * small, rising.tall * small);
        let mut eyes = [Vec4::ZERO; EYES];
        for (one, eye) in eyes.iter_mut().zip(&rising.eyes) {
            *one = (*eye * small).extend(1.0);
        }
        let masque = Masque {
            size: Vec4::new(reach, tall, 0.0, WAKES),
            front: Vec4::new(front.x, front.y, rising.tall, 0.0),
            opening: (OPENING * tall).extend(0.0),
            cloth: linear(look.cloth.unwrap_or(CLOTH)).extend(0.0),
            sign: linear(look.sign.unwrap_or(LIGHT)).extend(SIGN_AT.z * tall),
            eyes,
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let noise = || shared.noise.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let inside = || plot.inside.clone();
        let (middle, half) = plot.sheet();
        let middle = Vec3::new(middle.x, 0.0, middle.y);
        let (dusty, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Air"), Part::Air(dusty), air, ChildOf(entity)));
        let boards = makers.boards.add(BoardsMaterial {
            masque,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The boards"),
            Part::Boards(boards.clone()),
            Mesh3d(meshes.add(Mesh::from(Plane3d::new(Vec3::Y, half)))),
            MeshMaterial3d(boards),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen.clone(),
            ChildOf(entity),
        ));
        let wood = linear(look.cloth.unwrap_or(CLOTH)) * CUT_LIGHT;
        let cut = Cut::at(border, wood).within(&plot);
        let stone = StandardMaterial {
            base_color: STONE.into(),
            perceptual_roughness: 0.9,
            ..default()
        };
        commands.spawn((
            Name::new("Towers"),
            Part::Towers,
            Mesh3d(meshes.add(country())),
            makers.cutter.keep(stone, &cut),
            hidden(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let burning = makers.cutter.plain.add(StandardMaterial {
            base_color: SUN.into(),
            unlit: true,
            fog_enabled: false,
            ..default()
        });
        for which in 0..SUNS_AT.len() {
            commands.spawn((
                Name::new("A sun"),
                Part::Sun(which),
                Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(32, 20))),
                MeshMaterial3d(burning.clone()),
                hidden(),
                unseen.clone(),
                ChildOf(entity),
            ));
        }
        let cloth = makers.curtains.add(CurtainMaterial {
            masque,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The curtain"),
            Part::Curtain(cloth.clone()),
            Mesh3d(meshes.add(curtain())),
            MeshMaterial3d(cloth),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let air = makers.motes.add(MotesMaterial {
            masque,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Dust, smoke and glows"),
            Part::Motes(air.clone()),
            Mesh3d(meshes.add(motes())),
            MeshMaterial3d(air),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
        if let Some(stage) = look.stage.as_ref().and_then(|asked| cast.of(asked)) {
            stage.spawn_cut(
                &mut commands,
                &mut makers.cutter,
                &cut,
                "The stage",
                Part::Stage(false),
                hidden(),
                entity,
            );
        }
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let mut lamp =
            |name: &str, color: [f32; 3], at: Vec3, bright: f32, part: fn(f32) -> Part| {
                // As bright on the piece's middle from wherever it is.
                let away = (at - Vec3::Y * 0.6).length() * tall;
                let lumens = lux * bright * 4.0 * PI * away * away;
                commands.spawn((
                    Name::new(name.to_string()),
                    part(lumens),
                    PointLight {
                        color: Color::srgb(color[0], color[1], color[2]),
                        intensity: 0.0,
                        range: tall * 12.0,
                        ..default()
                    },
                    Transform::from_translation(placed(at * tall, front)),
                    ChildOf(entity),
                ));
            };
        for side in [-1.0, 1.0] {
            let at = Vec3::new(side * 0.62, 0.10, 0.80);
            lamp("The footlights' light", GAS, at, FOOTLIT, Part::Foot);
            let at = BEAMS_FROM * Vec3::new(side, 1.0, 1.0);
            lamp("The beams' light", LIME, at, LIMELIT * 0.5, Part::Beam);
        }
        let at = Vec3::new(-0.42, 0.95, -0.50);
        lamp("The suns' light", SUNS, at, SUNLIT, Part::Suns);
        let sign = look.sign.unwrap_or(LIGHT);
        lamp("The sign's light", sign, SIGN_LIGHT, BURNS, Part::Sign);
    }
}

/// The stage where it is not seen: under the board, and all but nothing.
fn hidden() -> Transform {
    Transform::from_xyz(0.0, -0.004, 0.0).with_scale(Vec3::splat(UNSEEN))
}

/// Where what stands on the stage is as it comes up and goes down, in heights of the piece's.
fn on_stage(play: &Play, tall: f32, faces: &Faces) -> Transform {
    if play.stands <= 0.0 {
        return hidden();
    }
    Transform::from_xyz(0.0, -(1.0 - play.stands) * tall * DOWN, 0.0)
        .with_rotation(faces.turned())
        .with_scale(Vec3::splat(tall))
}

/// Draws the masque round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    (makers, airs): (Option<Makers>, Option<Airs>),
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    scenes: Query<(&Rising, &GlobalTransform, &Faces)>,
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
        let Ok((rising, foot, faces)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Masque(look) = &rising.element else {
            continue;
        };
        let play = Play::at(rising.secs, rising.cut);
        let foot = foot.translation();
        // As it stands on the stage; and as it is drawn now.
        let tall = rising.tall * rising.small;
        let sized = play.sized(rising.small);
        let (gas, burns) = (play.gas(rising.secs), play.burns(rising.secs));
        let now = |m: &mut Masque| {
            m.foot = foot.extend(rising.secs);
            m.front.w = play.boards;
            m.opening.w = play.stands;
            m.comes = Vec4::new(play.parted, play.trap, play.smoke, play.left);
            m.light = Vec4::new(gas, play.beams, burns, play.eyes);
            m.cloth.w = play.gold;
            for (one, eye) in m.eyes.iter_mut().zip(&rising.eyes) {
                *one = (*eye * sized).extend(1.0);
            }
        };
        let bright = match &mut *part {
            Part::Air(h) => {
                airs.now(h, foot, rising.secs, |air| {
                    let stage = |x: f32, y: f32, z: f32| placed(Vec3::new(x, y, z) * tall, faces.0);
                    // About the stage; and then about the piece, as it grows.
                    let grows = play.gold.max(play.grown);
                    let own = rising.tall * sized;
                    let wide = (tall * 1.30).lerp(rising.reach * 2.3 * sized, grows);
                    air.shape = Vec4::new(wide, wide, 0.0, (tall * 2.35).lerp(own * 1.75, grows));
                    let clear = (tall * 0.55).lerp(rising.reach * 2.0 * sized, grows);
                    air.piece = Vec4::new(own, clear, 0.85 + 0.12 * grows, 0.0);
                    air.body = DUSTY.extend(THICK.lerp(THICK_GOLD, grows) * play.air / wide);
                    air.moves = Vec4::new(
                        0.05 * rising.secs + 3.0 * play.grown,
                        tall * 0.05 * rising.secs + rising.tall * 0.9 * play.grown,
                        1.05 / wide,
                        0.55,
                    );
                    air.lays.x = 0.10;
                    let suns =
                        linear(SUNS) * WARM * IN_AIR.x * play.parted * play.stands * play.left;
                    // Behind the towers, which stand dark against it.
                    air.lit(0, stage(0.0, 0.72, -1.06), tall * 0.50, suns);
                    let sign = linear(look.sign.unwrap_or(LIGHT)) * WARM * IN_AIR.z;
                    let behind = stage(0.0, SIGN_AT.x, -SIGN_AT.y);
                    let (at, reach) = if play.gold > 0.0 {
                        (Vec3::Y * own * 0.5, own * 0.75)
                    } else {
                        (behind, tall * 0.55)
                    };
                    air.lit(1, at, reach, sign * (burns.max(play.gold)));
                    let lime = linear(LIME) * IN_AIR.y * play.beams.max(1.6 * play.gold);
                    let large = sized / rising.small;
                    air.shaft = [
                        (stage(0.10, 2.60, 1.15) * large).extend(tall * large * 0.50),
                        lime.extend(0.0),
                    ];
                });
                continue;
            }
            Part::Boards(h) => {
                if let Some(mut m) = makers.boards.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Towers => {
                *at = on_stage(&play, tall, faces);
                continue;
            }
            Part::Sun(which) => {
                let (place, large) = SUNS_AT[*which];
                let sunk = Vec3::NEG_Y * (1.0 - play.stands) * DOWN;
                // They come up as the curtain parts.
                let up = smooth(0.0, 0.7, play.parted) * play.left;
                *at = Transform::from_translation(placed((place + sunk) * tall, faces.0))
                    // (A ball a metre across: `UNSEEN` of that is not small.)
                    .with_scale(Vec3::splat((large * tall * up).max(1e-5)));
                continue;
            }
            Part::Curtain(h) => {
                if let Some(mut m) = makers.curtains.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Stage(begun) => {
                let since = rising.secs - STAGE_AT;
                let stage = look.stage.as_ref().and_then(|asked| cast.of(asked));
                let seen = stage.is_some_and(|stage| {
                    stage.plays(&mut commands, clips.as_deref(), entity, begun, since)
                });
                *at = if seen && play.stands > 0.0 {
                    let stands = on_stage(&play, tall, faces);
                    stands.with_scale(Vec3::splat(tall / MADE_FOR))
                } else {
                    hidden()
                };
                continue;
            }
            Part::Foot(lumens) => *lumens * gas,
            Part::Beam(lumens) => {
                // They stay on it as it grows, as bright on it from as much farther off.
                let large = sized / rising.small;
                let side = Vec3::new(
                    at.translation.dot(placed(Vec3::X, faces.0)).signum(),
                    1.0,
                    1.0,
                );
                at.translation = placed(BEAMS_FROM * side * tall * large, faces.0);
                let on = (play.beams * (1.0 - 0.35 * burns)).max(play.gold * 1.3);
                *lumens * on * large * large
            }
            Part::Suns(lumens) => *lumens * play.parted * play.stands,
            Part::Sign(lumens) => {
                // With the piece as it grows: as bright on it from as much farther off.
                let large = sized / rising.small;
                at.translation = placed(SIGN_LIGHT * tall * large, faces.0);
                *lumens * burns.max(play.gold) * large * large
            }
        };
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct MasquePlugin;

impl Plugin for MasquePlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (
                BOARDS_SHADER,
                include_bytes!("masque/boards.wesl").as_slice(),
            ),
            (
                CURTAIN_SHADER,
                include_bytes!("masque/curtain.wesl").as_slice(),
            ),
            (MOTES_SHADER, include_bytes!("masque/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<BoardsMaterial>::default(),
            MaterialPlugin::<CurtainMaterial>::default(),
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
    fn the_curtain_parts_the_sign_burns_and_nothing_of_the_stage_is_left() {
        let start = Play::at(0.0, None);
        assert_eq!(
            start,
            Play {
                left: 1.0,
                ..default()
            }
        );
        // The house is dark and the stage lit, its curtain parted and its trap open, as the piece is
        // raised; which is up, with a moment between, before the sign burns.
        let raised = Play::at(RISE_AT, None);
        assert!(raised.dark == 1.0 && raised.boards == 1.0 && raised.stands == 1.0);
        assert!(raised.foot == 1.0 && raised.parted == 1.0 && raised.trap == 1.0);
        assert_eq!((raised.sign, raised.eyes, raised.grown), (0.0, 0.0, 0.0));
        const { assert!(RISE_AT + RISE + 0.4 < WAKES) };
        // The trap has shut under it by then.
        assert_eq!(Play::at(WAKES, None).trap, 0.0);
        // The sign burns until the curtain closes; its eyes until it bows.
        let woken = Play::at(WAKES + 1.0, None);
        assert_eq!((woken.sign, woken.eyes, woken.grown), (1.0, 1.0, 0.0));
        assert_eq!(Play::at(CLOSES - 0.1, None).sign, 1.0);
        const { assert!(WAKES + 1.0 < BOWS && BOWS < CLOSES) };
        // The curtain is closed before the stage has gone, and all of it before the end.
        let shut = Play::at(CLOSES + 1.1, None);
        assert!(shut.parted == 0.0 && shut.stands > 0.85, "{shut:?}");
        // The piece grows once nothing stands on the board about it but itself.
        let alone = Play::at(GROWS.0 + 0.2, None);
        assert_eq!((alone.stands, alone.foot, alone.sign), (0.0, 0.0, 0.0));
        assert!(alone.sized(0.5) < 0.55 && alone.gold > 0.0, "{alone:?}");
        let end = Play::at(LENGTH, None);
        assert_eq!((end.sized(0.5), end.gold), (1.0, 0.0));
        assert_eq!((end.dark, end.air, end.boards), (0.0, 0.0, 0.0));
        assert_eq!((end.stands, end.foot, end.sign), (0.0, 0.0, 0.0));
        assert_eq!((end.beams, end.smoke, end.eyes), (0.0, 0.0, 0.0));
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn the_masque_cut_short_fades_from_where_it_was() {
        let mut last = Play::at(7.6, Some(7.6));
        assert_eq!(last, Play::at(7.6, None));
        for i in 1..=20 {
            let now = Play::at(7.6 + CUT * i as f32 / 20.0, Some(7.6));
            assert!(now.dark <= last.dark && now.left <= last.left && now.stands <= last.stands);
            assert_eq!(now.parted, last.parted);
            assert!(now.sized(0.4) >= last.sized(0.4));
            last = now;
        }
        assert_eq!((last.dark, last.air, last.left), (0.0, 0.0, 0.0));
        assert_eq!(last.sized(0.4), 1.0, "as large as it is");
        assert_eq!((last.burns(8.7), last.gas(8.7)), (0.0, 0.0));
    }

    #[test]
    fn nothing_in_the_masque_flashes() {
        // Each light comes up once, over half a second or so, wavers by no more than an eighth, and
        // goes out once.
        let sign = |t: f32| Play::at(t, None).burns(t);
        let gas = |t: f32| Play::at(t, None).gas(t);
        for t in moments() {
            assert!((sign(t + 0.01) - sign(t)).abs() < 0.05, "the sign at {t}");
            assert!((gas(t + 0.01) - gas(t)).abs() < 0.05, "the gas at {t}");
            let (a, b) = (Play::at(t, None), Play::at(t + 0.01, None));
            assert!((a.beams - b.beams).abs() < 0.03, "the beams at {t}");
            assert!((a.parted - b.parted).abs() < 0.03, "the suns at {t}");
            assert!((a.gold - b.gold).abs() < 0.03, "what it grows in at {t}");
        }
        for t in moments().filter(|t| (WAKES + 0.55..CLOSES - 0.1).contains(t)) {
            assert!((0.87..=1.0).contains(&sign(t)), "{} at {t}", sign(t));
            assert!((0.87..=1.0).contains(&gas(t)), "{} at {t}", gas(t));
        }
    }

    #[test]
    fn what_is_before_the_stage_is_before_whoever_looks() {
        // And its right is theirs.
        let front = Vec2::new(0.0, 1.0);
        assert!(placed(Vec3::Z, front).distance(Vec3::Z) < 1e-6);
        assert!(placed(Vec3::X, front).distance(Vec3::X) < 1e-6);
    }

    /// Ground so far across and so deep, about the piece's foot.
    fn ground(half: Vec2) -> Plot {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        Plot {
            polygons: vec![corners.map(|(x, z)| Vec2::new(x, z) * half).into()],
            ..default()
        }
    }

    #[test]
    fn the_stage_stands_in_its_area_as_large_as_there_is_room_for() {
        // As large as it is asked for where there is room, and looking at whoever looks.
        let (front, small) = stands(&ground(Vec2::splat(0.4)), 0.06, Vec2::Y);
        assert_eq!((front, small), (Vec2::Y, 1.0));
        for half in [
            Vec2::new(0.05, 0.05),
            Vec2::new(0.09, 0.04),
            Vec2::new(0.06, 0.11),
        ] {
            for turn in 0..12 {
                let toward = Vec2::from_angle(TAU * turn as f32 / 12.0);
                let (front, small) = stands(&ground(half), 0.06, toward);
                assert!(front.dot(toward) > 0.9, "its back to them: {front}");
                assert!((SMALLEST..1.0).contains(&small), "{small}");
                for (x, z) in [(1.0, -REACHES.y), (1.0, REACHES.z), (-1.0, REACHES.z)] {
                    let corner = Vec3::new(x * REACHES.x, 0.0, z) * 0.06 * small;
                    let at = placed(corner, front).xz();
                    let within = at.abs().cmple(half + 1e-4).all();
                    assert!(within || small == SMALLEST, "{at} of {half} at {small}");
                }
            }
        }
        // Never smaller than can be seen, however little room there is.
        assert_eq!(
            stands(&ground(Vec2::splat(0.01)), 0.06, Vec2::Y).1,
            SMALLEST
        );
    }

    #[test]
    fn the_other_country_is_behind_the_opening_and_on_the_stage() {
        let mesh = country();
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no places")
        };
        assert!(at.len() > 500);
        for p in at {
            assert!(p[2] > OPENING.z && p[2] < REACHES.y + 0.05, "{p:?}");
            assert!(p[0].abs() < OPENING.x + 0.12, "{p:?}");
            assert!((-1e-6..OPENING.y).contains(&p[1]), "{p:?}");
        }
        assert!(mesh.indices().unwrap().iter().max().unwrap() < at.len());
        for (place, large) in SUNS_AT {
            assert!(-place.z - large > OPENING.z, "{place}");
        }
    }

    #[test]
    fn the_footlights_know_where_in_their_row_they_stand() {
        let mesh = motes();
        let Some(VertexAttributeValues::Float32x2(which)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("no kinds")
        };
        let of = |kind: f32| -> Vec<u32> {
            let ours = which.iter().filter(|w| w[0] == kind);
            let many = MOTES[kind as usize] as f32;
            ours.step_by(4).map(|w| (w[1] * many) as u32).collect()
        };
        assert_eq!(of(3.0), (0..FOOTLIGHTS).collect::<Vec<_>>());
        assert_eq!(of(6.0), vec![0, 1]);
        // The rest keep a number of their own.
        assert_ne!(of(4.0), (0..MOTES[4]).collect::<Vec<_>>());
    }

    #[test]
    fn the_curtain_is_two_halves_and_a_valance() {
        let mesh = curtain();
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO, "where it stands");
        assert_eq!(crate::sea::drawn(&mesh) as u32, 3 * (ACROSS + 1) * (UP + 1));
        assert_eq!(mesh.indices().unwrap().len() as u32, 3 * ACROSS * UP * 6);
    }
}
