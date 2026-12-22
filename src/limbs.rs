//! What lives about a seat of the room (`environment::Pedestal::alive`): the limb at its back and
//! the roots it stands on, which move, the suckers on it, and the slime that hangs from it.
//!
//! - **It moves a little all the time**, a slow wave going up it, and now and then does something
//!   ([`Act`]): curls its tip tighter, lifts it, looks round one side of whoever sits there and
//!   then the other, swallows, flexes its suckers one after another, stirs its roots. Each seat's
//!   does so in its own time, and none does the same twice running.
//! - **It is wet**: drawn by a shader of ours (`limbs/wet.wesl`), a film of slime creeping down it
//!   and the room's lamps glinting hard on that. Strands of slime cling to two places of it each
//!   and are drawn out as those part; drops gather on a thread, stretch it, let go and fall.
//!
//! The place's model has it at rest, and says of each vertex how far along its limb it is and
//! which limb that is (`assets-src/blender/sanctum_stone.py`, `grown`). [`Anatomy`] finds the
//! joints from that, and the mesh is bound to them here: from then on it is a skinned mesh as any
//! other, its shadows and all. What the joints do is worked out without the scene ([`pose`],
//! [`drop_at`]). While the pieces are to be still (`Graphics::still_pieces`), so is all of this.

use std::f32::consts::TAU;
use std::ops::Range;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use crate::graphics::Graphics;
use crate::sitters::chance;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/wet.wesl";

/// What is alive about a seat, as the place's file says it: the materials of its skin, of its
/// suckers and of the slime about it, and where drops fall from.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alive {
    pub limbs: String,
    pub cups: String,
    pub slime: String,
    #[serde(default)]
    pub drips: Vec<Drip>,
}

/// Where a drop gathers and falls: a point of the seat and how far along its back that is (0 on
/// the stone, which keeps still), how long its thread is drawn before the drop lets go, and the
/// height it falls to. In metres, from the seat's origin.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drip {
    pub at: [f32; 3],
    pub along: f32,
    pub long: f32,
    pub falls: f32,
}

impl Alive {
    /// The part drawn in a material, if it is one of these.
    pub fn part(&self, material: &str) -> Option<Part> {
        [
            (&self.limbs, Part::Limbs),
            (&self.cups, Part::Cups),
            (&self.slime, Part::Slime),
        ]
        .into_iter()
        .find_map(|(name, part)| (name == material).then_some(part))
    }

    /// The materials it names.
    pub fn materials(&self) -> [&String; 3] {
        [&self.limbs, &self.cups, &self.slime]
    }

    /// What is wrong with it, if anything.
    pub fn problems(&self) -> Vec<String> {
        let fine =
            |d: &Drip| (0.0..=1.0).contains(&d.along) && d.long > 0.0 && d.falls < d.at[1] - d.long;
        self.drips
            .iter()
            .filter(|d| !fine(d))
            .map(|d| format!("a drop that cannot fall: {d:?}"))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Limbs,
    Cups,
    Slime,
}

pub struct LimbsPlugin;

impl Plugin for LimbsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("limbs/wet.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<WetMaterial>::default())
            .init_resource::<Bound>()
            .add_systems(Update, (live, shine));
    }
}

// --- What it is made of ----------------------------------------------------------------------

pub type WetMaterial = ExtendedMaterial<StandardMaterial, Film>;

/// What the film of slime adds to a `StandardMaterial`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Film {
    #[uniform(100)]
    pub wet: Wet,
}

/// The film as the shader is told it.
#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct Wet {
    /// The lamps that glint on it: where each is, and how strongly (w).
    lamps: [Vec4; LAMPS],
    /// The glint's color, linear, and how bright (w).
    light: Vec4,
    /// How fast it runs, how much of it there is, and whether this is the slime itself.
    film: Vec4,
}

impl MaterialExtension for Film {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

/// How many lamps glint on it: the nearest and strongest.
const LAMPS: usize = 4;
/// How bright a glint is, in the light a lit thing gives off (1 is about white), and how much of
/// it is its lamp's own warm white and not the paint of what it shines on.
const GLINT: f32 = 0.85;
const WHITE: f32 = 0.62;
const WARM: LinearRgba = LinearRgba::rgb(1.0, 0.93, 0.80);

/// A material wet: `of`, its film, and the light that is seen in it.
fn wetted(mut of: StandardMaterial, part: Part) -> WetMaterial {
    if part == Part::Slime {
        // Its films are seen from both sides.
        (of.double_sided, of.cull_mode) = (true, None);
    }
    let own = of.base_color.to_linear();
    let most = own.red.max(own.green).max(own.blue).max(1e-3);
    let light = (own * (1.0 / most)).mix(&WARM, WHITE);
    let (amount, slime, bright) = match part {
        Part::Limbs => (0.55, 0.0, 1.0),
        Part::Cups => (0.70, 0.0, 0.8),
        Part::Slime => (0.60, 1.0, 1.0),
    };
    WetMaterial {
        base: of,
        extension: Film {
            wet: Wet {
                lamps: [Vec4::ZERO; LAMPS],
                light: Vec4::new(light.red, light.green, light.blue, GLINT * bright),
                film: Vec4::new(1.0, amount, slime, 0.0),
            },
        },
    }
}

// --- Its joints ------------------------------------------------------------------------------

/// How many joints the limb at the back has, and a root.
const BACK: usize = 13;
const ROOT: usize = 5;
const ROOTS: usize = 4;

/// The joints of all of it at rest: the back's from the floor to its tip, each root's from under
/// the seat to its tip, and the back's again for the suckers, which move with it and by
/// themselves. A point is where a joint is, from the seat's origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Anatomy {
    rest: Vec<Vec3>,
}

impl Anatomy {
    const JOINTS: usize = 2 * BACK + ROOTS * ROOT;

    /// The joints of the `limb`th limb: the back, then the roots.
    fn limb(limb: usize) -> Range<usize> {
        match limb {
            0 => 0..BACK,
            n => {
                let first = BACK + (n - 1) * ROOT;
                first..first + ROOT
            }
        }
    }

    fn cups() -> Range<usize> {
        let first = BACK + ROOTS * ROOT;
        first..first + BACK
    }

    /// Finds them in the mesh of the limbs, by where each vertex says it is: a joint is in the
    /// middle of the ring of vertices nearest its place along the limb.
    pub fn of(mesh: &Mesh) -> Option<Anatomy> {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
        let grown = said(mesh, Mesh::ATTRIBUTE_UV_1)?;
        let mut rest = Vec::with_capacity(Self::JOINTS);
        for limb in 0..=ROOTS {
            let joints = Self::limb(limb).len();
            let mine: Vec<(f32, Vec3)> = points
                .iter()
                .zip(grown)
                .filter(|(_, said)| (said[1] * 8.0).round() as usize == limb)
                .map(|(p, said)| (said[0], Vec3::from_array(*p)))
                .collect();
            for joint in 0..joints {
                let along = joint as f32 / (joints - 1) as f32;
                let near = mine
                    .iter()
                    .map(|(at, _)| (at - along).abs())
                    .min_by(f32::total_cmp)?;
                let ring: Vec<Vec3> = mine
                    .iter()
                    .filter(|(at, _)| (at - along).abs() < near + 1e-4)
                    .map(|(_, p)| *p)
                    .collect();
                rest.push(ring.iter().sum::<Vec3>() / ring.len() as f32);
            }
        }
        rest.extend_from_within(Self::limb(0));
        Some(Anatomy { rest })
    }

    /// The two joints a point so far along a run of them lies between, and how much it goes with
    /// each.
    fn between(joints: Range<usize>, along: f32) -> [(usize, f32); 2] {
        let last = joints.len() - 1;
        let at = along.clamp(0.0, 1.0) * last as f32;
        let first = (at as usize).min(last - 1);
        let f = at - first as f32;
        [
            (joints.start + first, 1.0 - f),
            (joints.start + first + 1, f),
        ]
    }

    /// What a vertex goes with: which joints, and how much with each. `uv` and `grown` are its
    /// two texture coordinates.
    fn holds(part: Part, uv: [f32; 2], grown: [f32; 2]) -> [(usize, f32); 4] {
        let none = (0, 0.0);
        match part {
            Part::Limbs => {
                let limb = ((grown[1] * 8.0).round() as usize).min(ROOTS);
                let [a, b] = Self::between(Self::limb(limb), grown[0]);
                [a, b, none, none]
            }
            Part::Cups => {
                let [a, b] = Self::between(Self::cups(), grown[0]);
                [a, b, none, none]
            }
            // A strand goes with where it clings at one end, less and less, and then with where
            // it does at the other.
            Part::Slime => {
                let s = smooth(0.04, 0.96, uv[1]);
                let [a, b] = Self::between(Self::limb(0), grown[0]);
                let [c, d] = Self::between(Self::limb(0), grown[1]);
                [
                    (a.0, a.1 * (1.0 - s)),
                    (b.0, b.1 * (1.0 - s)),
                    (c.0, c.1 * s),
                    (d.0, d.1 * s),
                ]
            }
        }
    }

    /// A mesh of the model bound to these joints.
    fn bind(&self, mesh: &Mesh, part: Part) -> Option<Mesh> {
        let uvs = said(mesh, Mesh::ATTRIBUTE_UV_0)?;
        let grown = said(mesh, Mesh::ATTRIBUTE_UV_1)?;
        let holds: Vec<[(usize, f32); 4]> = uvs
            .iter()
            .zip(grown)
            .map(|(uv, grown)| Self::holds(part, *uv, *grown))
            .collect();
        let mut bound = mesh.clone();
        bound.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(
                holds.iter().map(|h| h.map(|(j, _)| j as u16)).collect(),
            ),
        );
        bound.insert_attribute(
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
            holds.iter().map(|h| h.map(|(_, w)| w)).collect::<Vec<_>>(),
        );
        Some(bound)
    }
}

/// A mesh's texture coordinates of one set.
fn said(mesh: &Mesh, which: bevy::mesh::MeshVertexAttribute) -> Option<&Vec<[f32; 2]>> {
    match mesh.attribute(which)? {
        VertexAttributeValues::Float32x2(uvs) => Some(uvs),
        _ => None,
    }
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let f = ((at - from) / (to - from)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

// --- What it does ----------------------------------------------------------------------------

/// Something it does now and then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Draws its tip in under itself, and lets it out again.
    Curl,
    /// Lifts its tip, quivering, as if it tasted the air.
    Lift,
    /// Leans round one side of whoever sits there, then the other.
    Look,
    /// Swallows: a swelling goes up it.
    Swallow,
    /// Its suckers reach out and draw back, one after another.
    Flex,
    /// Its roots stir on the floor.
    Stir,
}

const ACTS: [Act; 6] = [
    Act::Curl,
    Act::Lift,
    Act::Look,
    Act::Swallow,
    Act::Flex,
    Act::Stir,
];

impl Act {
    /// How long it takes, in seconds.
    fn lasts(self) -> f32 {
        match self {
            Act::Curl => 6.5,
            Act::Lift => 6.0,
            Act::Look => 9.0,
            Act::Swallow => 4.5,
            Act::Flex => 5.0,
            Act::Stir => 5.5,
        }
    }

    /// How far it is into what it does, from 0 to 1 and back to 0, `f` of the way through it:
    /// slower to let go than to take hold.
    fn held(f: f32) -> f32 {
        smooth(0.0, 0.32, f) * (1.0 - smooth(0.62, 1.0, f))
    }
}

/// The shortest and the longest it rests between two things it does, in seconds.
const RESTS: [f32; 2] = [2.5, 9.0];

/// What it does as its `nth`: any, but never the one before again.
fn act(seat: u32, nth: u32) -> Act {
    ACTS[crate::sitters::gesture(seat ^ OWN, nth, ACTS.len())]
}

/// Set apart from whoever sits there, whose chances are drawn the same way.
const OWN: u32 = 0x5EA7;

/// A joint's turn from its rest, in degrees about the seat's own axes (x to its right, y up, z
/// back), and how swollen it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bend {
    turn: Vec3,
    swell: f32,
}

/// How the back's joint `f` of the way along it is bent at `t` seconds, doing `now` (what, how
/// far through it, and to which side).
fn bent(f: f32, t: f32, seat: u32, now: Option<(Act, f32, f32)>) -> Bend {
    let own = chance(seat ^ OWN, 0, 7) * TAU;
    let free = smooth(0.30, 0.70, f);
    let crook = smooth(0.52, 0.76, f);
    let neck = smooth(0.26, 0.42, f) * (1.0 - smooth(0.58, 0.72, f));
    let tip = smooth(0.80, 1.0, f);
    // A slow wave up it, never quite the same twice.
    let mut turn = Vec3::new(
        1.2 * (0.53 * t - 4.0 * f + own).sin() * free
            + 1.9 * (0.83 * t - 7.0 * f + 2.0 * own).sin() * crook,
        1.0 * (0.31 * t + own).sin() * neck,
        1.3 * (0.41 * t - 3.5 * f + 1.7 * own).sin() * free,
    );
    let mut swell = 1.0 + 0.012 * (1.1 * t - 5.0 * f + own).sin();
    if let Some((act, through, hand)) = now {
        let held = Act::held(through);
        match act {
            Act::Curl => {
                // Tighter, and tighter once more before it lets go.
                let again = 1.0 + 0.25 * smooth(0.40, 0.55, through);
                turn.x -= 9.5 * crook * held * again;
                turn.z += 1.5 * hand * free * held;
            }
            Act::Lift => {
                let quiver = (TAU * 2.1 * t - 9.0 * f).sin() * tip;
                turn.x += held * (12.5 * smooth(0.66, 0.84, f) + 1.8 * neck + 2.2 * quiver);
                turn.y += held * hand * 7.0 * neck;
            }
            Act::Look => {
                // To one side, and over to the other.
                let side = smooth(0.0, 0.25, through) - 2.0 * smooth(0.42, 0.66, through)
                    + smooth(0.80, 1.0, through);
                turn.y += hand * side * 10.5 * neck;
                turn.z -= hand * side * 1.6 * free;
                turn.x += side.abs() * 4.0 * crook;
            }
            Act::Swallow => {
                let at = -0.1 + 1.25 * through;
                swell += 0.26 * (-((f - at) / 0.085).powi(2)).exp() * (1.0 - 0.5 * f);
            }
            Act::Flex | Act::Stir => {}
        }
    }
    Bend { turn, swell }
}

/// How the `root`th root's joint `f` of the way along it is turned about the vertical.
fn stirred(root: usize, f: f32, t: f32, seat: u32, now: Option<(Act, f32, f32)>) -> f32 {
    let own = chance(seat ^ OWN, 1 + root as u32, 7) * TAU;
    let loose = smooth(0.1, 0.6, f);
    let much = match now {
        Some((Act::Stir, through, _)) => 9.0 * Act::held(through),
        _ => 0.0,
    };
    let slow = 2.4 * (0.47 * t - 4.0 * f + own).sin();
    loose * (slow + much * (2.6 * t - 6.0 * f + own).sin())
}

/// How far a sucker `f` of the way along reaches out, against how it rests.
fn reaches(f: f32, t: f32, seat: u32, now: Option<(Act, f32, f32)>) -> f32 {
    let own = chance(seat ^ OWN, 0, 8) * TAU;
    let mut out = 1.0 + 0.022 * (1.3 * t - 9.0 * f + own).sin();
    if let Some((Act::Flex, through, _)) = now {
        // Three waves up it.
        let wave = (TAU * (3.0 * through - 1.6 * f)).sin();
        out += 0.11 * wave * Act::held(through);
    }
    out
}

/// Where every joint is, `t` seconds in and doing `now`, or at rest without `t`.
fn pose(rest: &Anatomy, seat: u32, t: f32, now: Option<(Act, f32, f32)>) -> Vec<Transform> {
    let mut out: Vec<Transform> = Vec::with_capacity(Anatomy::JOINTS);
    for limb in 0..=ROOTS {
        let joints = Anatomy::limb(limb);
        let first = joints.start;
        let mut turned = Quat::IDENTITY;
        for joint in joints.clone() {
            let f = (joint - first) as f32 / (joints.len() - 1) as f32;
            let at = match joint.checked_sub(1).filter(|_| joint > first) {
                Some(before) => {
                    out[before].translation + turned * (rest.rest[joint] - rest.rest[before])
                }
                None => rest.rest[joint],
            };
            let bend = if limb == 0 {
                bent(f, t, seat, now)
            } else {
                Bend {
                    turn: Vec3::Y * stirred(limb - 1, f, t, seat, now),
                    swell: 1.0,
                }
            };
            let [x, y, z] = bend.turn.to_array().map(f32::to_radians);
            turned *= Quat::from_euler(EulerRot::YZX, y, z, x);
            out.push(Transform {
                translation: at,
                rotation: turned,
                scale: Vec3::splat(bend.swell),
            });
        }
    }
    for joint in Anatomy::limb(0) {
        let f = joint as f32 / (BACK - 1) as f32;
        let mut cup = out[joint];
        cup.scale *= reaches(f, t, seat, now);
        out.push(cup);
    }
    out
}

/// Where a point of the back that rests at `at`, `along` of the way up it, is in a pose.
fn carried(rest: &Anatomy, posed: &[Transform], at: Vec3, along: f32) -> Vec3 {
    Anatomy::between(Anatomy::limb(0), along)
        .into_iter()
        .map(|(joint, share)| posed[joint].transform_point(at - rest.rest[joint]) * share)
        .sum()
}

// --- Its drops -------------------------------------------------------------------------------

/// How a drop is: how long its thread is, against how long that is drawn at the most; how large
/// the drop is, against its largest; and how far it has fallen from the thread's end, in metres,
/// once it has let go.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hanging {
    thread: f32,
    drop: f32,
    fallen: Option<f32>,
}

/// How long a drop takes to gather and fall, the least and the most, in seconds; and how much of
/// that it gathers.
const GATHERS: [f32; 2] = [6.0, 11.0];
const GATHERING: f32 = 0.74;
/// How fast slime falls, in metres a second each second: slower than water, being stringy.
const FALLS: f32 = 4.0;
/// How long a thread is that no drop hangs from, against its longest.
const STUB: f32 = 0.16;

/// How the `which`th drop of a seat is, `t` seconds in.
fn drop_at(seat: u32, which: u32, t: f32) -> Hanging {
    let own = |n: u32| chance(seat ^ OWN, 40 + which, n);
    let takes = GATHERS[0] + (GATHERS[1] - GATHERS[0]) * own(1);
    let f = (t / takes + own(2)).fract();
    if f < GATHERING {
        // Slowly, and then under its own weight.
        let g = f / GATHERING;
        return Hanging {
            thread: STUB + (1.0 - STUB) * (0.25 * g + 0.75 * g.powi(4)),
            drop: 0.35 + 0.65 * smooth(0.0, 0.85, g),
            fallen: None,
        };
    }
    let since = (f - GATHERING) * takes;
    // The thread springs back, and a new drop has begun by the time it is still.
    let back = (-4.5 * since).exp() * (0.5 + 0.5 * (11.0 * since).cos());
    Hanging {
        thread: STUB + (1.0 - STUB) * back,
        drop: 1.0,
        fallen: Some(0.5 * FALLS * since * since),
    }
}

/// How large a drop is that has fallen and is gone, and one that begins: 0 as it lands, and as
/// large as one starts by the end of its turn.
fn begun(seat: u32, which: u32, t: f32) -> f32 {
    let own = |n: u32| chance(seat ^ OWN, 40 + which, n);
    let takes = GATHERS[0] + (GATHERS[1] - GATHERS[0]) * own(1);
    let f = (t / takes + own(2)).fract();
    0.35 * smooth(0.90, 1.0, f)
}

/// How thick a thread is where it hangs from, and how large the largest drop, in metres.
const THREAD: f32 = 0.0085;
const DROP: f32 = 0.0120;

/// How a drop's thread and the drop itself are laid, the thread hanging from `from`; `next` is how
/// large the drop after it has begun to be.
fn hung(drip: &Drip, from: Vec3, hangs: Hanging, next: f32) -> (Transform, Transform) {
    let long = drip.long * hangs.thread;
    // Drawn thinner the longer it is.
    let thick = THREAD * (1.25 - 0.55 * hangs.thread);
    let thread = Transform::from_translation(from).with_scale(Vec3::new(thick, long, thick));
    let (y, size) = match hangs.fallen.map(|by| from.y - drip.long - by) {
        Some(y) if y > drip.falls => (y, hangs.drop),
        Some(_) => (from.y - long, next),
        None => (from.y - long, hangs.drop),
    };
    let drop =
        Transform::from_translation(from.with_y(y)).with_scale(Vec3::splat(DROP * size.max(0.02)));
    (thread, drop)
}

/// A thread of slime one unit long, hanging from the origin and one unit thick there; and a drop
/// one unit about, its middle at the origin.
fn thread_mesh() -> Mesh {
    lathed(&[
        (1.0, 0.03),
        (0.86, -0.02),
        (0.55, -0.08),
        (0.36, -0.20),
        (0.27, -0.45),
        (0.24, -0.75),
        (0.30, -0.94),
        (0.0, -1.0),
    ])
}

fn drop_mesh() -> Mesh {
    lathed(&[
        (0.0, 1.9),
        (0.16, 1.45),
        (0.42, 0.95),
        (0.78, 0.45),
        (1.0, -0.05),
        (0.93, -0.45),
        (0.62, -0.84),
        (0.0, -1.0),
    ])
}

/// A solid turned about the vertical from its outline, from the top down.
fn lathed(outline: &[(f32, f32)]) -> Mesh {
    const AROUND: usize = 9;
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    for (i, (r, y)) in outline.iter().enumerate() {
        let (above, under) = (
            outline[i.saturating_sub(1)],
            outline[(i + 1).min(outline.len() - 1)],
        );
        // Out from the outline as it runs past this point.
        let out = Vec2::new(above.1 - under.1, under.0 - above.0).normalize_or(Vec2::X);
        for k in 0..=AROUND {
            let (sin, cos) = (TAU * k as f32 / AROUND as f32).sin_cos();
            points.push([r * cos, *y, r * sin]);
            normals.push([out.x * cos, out.y, out.x * sin]);
            uvs.push([k as f32 / AROUND as f32, i as f32]);
        }
    }
    let row = AROUND as u32 + 1;
    let mut faces = Vec::new();
    for i in 0..outline.len() as u32 - 1 {
        for k in 0..AROUND as u32 {
            let (a, b) = (i * row + k, (i + 1) * row + k);
            faces.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(faces))
}

// --- In the scene ----------------------------------------------------------------------------

/// The meshes of the place's seats once they are bound to their joints, kept while the place is:
/// every seat's are the same.
#[derive(Resource, Default)]
pub struct Bound(Option<Rigged>);

struct Rigged {
    /// The mesh of the limbs these are made from.
    of: AssetId<Mesh>,
    anatomy: Anatomy,
    binds: Handle<SkinnedMeshInverseBindposes>,
    meshes: Vec<(AssetId<Mesh>, Handle<Mesh>)>,
    thread: Handle<Mesh>,
    drop: Handle<Mesh>,
}

/// What a living seat is made with.
#[derive(SystemParam)]
pub struct Growing<'w> {
    bound: ResMut<'w, Bound>,
    meshes: ResMut<'w, Assets<Mesh>>,
    binds: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
    materials: ResMut<'w, Assets<WetMaterial>>,
}

/// A seat's limbs: whose, their joints in the order of [`Anatomy`], its drops, and what it does.
#[derive(Component)]
struct Living {
    seat: u32,
    joints: Vec<Entity>,
    /// Each drop's place, thread and drop.
    drips: Vec<(Drip, Entity, Entity)>,
    /// How long it has lived, in seconds, and what it does now: since when, and to which side.
    age: f32,
    now: Option<(Act, f32, f32)>,
    wait: f32,
    done: u32,
}

/// Gives a seat its living parts, `parts`: which each is, its mesh in the model and its material.
/// Without the mesh of the limbs, or if that says nothing of where its joints are, none of them
/// is drawn.
pub fn grow(
    commands: &mut Commands,
    growing: &mut Growing,
    seat: Entity,
    player: u32,
    alive: &Alive,
    parts: Vec<(Part, Handle<Mesh>, StandardMaterial)>,
) {
    let Some((_, limbs, _)) = parts.iter().find(|(part, ..)| *part == Part::Limbs) else {
        return;
    };
    if growing.bound.0.as_ref().is_none_or(|b| b.of != limbs.id()) {
        let Some(anatomy) = growing.meshes.get(limbs).and_then(Anatomy::of) else {
            warn!("the seats' limbs do not say where their joints are");
            return;
        };
        let bound: Vec<(AssetId<Mesh>, Mesh)> = parts
            .iter()
            .filter_map(|(part, mesh, _)| {
                let made = anatomy.bind(growing.meshes.get(mesh)?, *part)?;
                Some((mesh.id(), made))
            })
            .collect();
        let binds: Vec<Mat4> = anatomy
            .rest
            .iter()
            .map(|at| Mat4::from_translation(-*at))
            .collect();
        growing.bound.0 = Some(Rigged {
            of: limbs.id(),
            anatomy,
            binds: growing.binds.add(SkinnedMeshInverseBindposes::from(binds)),
            meshes: bound
                .into_iter()
                .map(|(of, mesh)| (of, growing.meshes.add(mesh)))
                .collect(),
            thread: growing.meshes.add(thread_mesh()),
            drop: growing.meshes.add(drop_mesh()),
        });
    }
    let Some(bound) = &growing.bound.0 else {
        return;
    };
    let joints: Vec<Entity> = bound
        .anatomy
        .rest
        .iter()
        .map(|at| {
            commands
                .spawn((Transform::from_translation(*at), ChildOf(seat)))
                .id()
        })
        .collect();
    let mut slime = None;
    for (part, mesh, material) in parts {
        let Some((_, mesh)) = bound.meshes.iter().find(|(of, _)| *of == mesh.id()) else {
            continue;
        };
        let material = growing.materials.add(wetted(material, part));
        let mut entity = commands.spawn((
            Name::new(format!("{part:?}")),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            SkinnedMesh {
                inverse_bindposes: bound.binds.clone(),
                joints: joints.clone(),
            },
            ChildOf(seat),
        ));
        if part == Part::Slime {
            entity.insert(NotShadowCaster);
            slime = Some(material);
        }
    }
    // Each as if it had been here a while.
    let age = 60.0 * chance(player ^ OWN, 0, 9);
    let mut drips = Vec::new();
    for (which, drip) in alive.drips.iter().enumerate() {
        let Some(slime) = &slime else { break };
        let which = which as u32;
        let from = Vec3::from_array(drip.at);
        let hangs = drop_at(player, which, age);
        let (thread, drop) = hung(drip, from, hangs, begun(player, which, age));
        let mut made = |mesh: &Handle<Mesh>, at: Transform| {
            commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(slime.clone()),
                    at,
                    NotShadowCaster,
                    ChildOf(seat),
                ))
                .id()
        };
        drips.push((*drip, made(&bound.thread, thread), made(&bound.drop, drop)));
    }
    commands.entity(seat).insert(Living {
        seat: player,
        joints,
        drips,
        age,
        now: None,
        wait: RESTS[1] * chance(player ^ OWN, 0, 3),
        done: 0,
    });
}

impl Living {
    /// Goes on for `secs` seconds: into and through whatever it does.
    fn pass(&mut self, secs: f32) {
        self.age += secs;
        if let Some((act, since, hand)) = self.now {
            let since = since + secs;
            self.now = (since < act.lasts()).then_some((act, since, hand));
            return;
        }
        self.wait -= secs;
        if self.wait > 0.0 {
            return;
        }
        let own = |which| chance(self.seat ^ OWN, self.done, which);
        let hand = if own(4) < 0.5 { -1.0 } else { 1.0 };
        self.now = Some((act(self.seat, self.done), 0.0, hand));
        self.wait = RESTS[0] + (RESTS[1] - RESTS[0]) * own(5);
        self.done += 1;
    }

    /// What it does, how far through it is, and to which side.
    fn doing(&self) -> Option<(Act, f32, f32)> {
        self.now
            .map(|(act, since, hand)| (act, since / act.lasts(), hand))
    }
}

/// Moves every seat's limbs and drops; none while pieces are to be still, or while the seat is
/// not drawn.
fn live(
    time: Res<Time>,
    graphics: Option<Res<Graphics>>,
    bound: Res<Bound>,
    mut seats: Query<(&mut Living, &InheritedVisibility)>,
    mut parts: Query<&mut Transform>,
) {
    let Some(bound) = &bound.0 else {
        return;
    };
    if graphics.is_some_and(|g| g.still_pieces) {
        return;
    }
    for (mut living, seen) in &mut seats {
        living.pass(time.delta_secs());
        if !seen.get() {
            continue;
        }
        let (t, seat) = (living.age, living.seat);
        let posed = pose(&bound.anatomy, seat, t, living.doing());
        for (joint, to) in living.joints.iter().zip(&posed) {
            if let Ok(mut at) = parts.get_mut(*joint) {
                *at = *to;
            }
        }
        for (which, (drip, thread, drop)) in living.drips.iter().enumerate() {
            let which = which as u32;
            let from = carried(
                &bound.anatomy,
                &posed,
                Vec3::from_array(drip.at),
                drip.along,
            );
            let (threads, drops) = hung(drip, from, drop_at(seat, which, t), begun(seat, which, t));
            for (entity, to) in [(thread, threads), (drop, drops)] {
                if let Ok(mut at) = parts.get_mut(*entity) {
                    *at = to;
                }
            }
        }
    }
}

/// Tells each wet thing where the lamps are that glint on it, and has its film run, or stand
/// while pieces are to be still.
fn shine(
    graphics: Option<Res<Graphics>>,
    seats: Query<(&GlobalTransform, &Children), With<Living>>,
    wet: Query<&MeshMaterial3d<WetMaterial>, With<SkinnedMesh>>,
    points: Query<(&GlobalTransform, &PointLight)>,
    spots: Query<(&GlobalTransform, &SpotLight)>,
    mut materials: ResMut<Assets<WetMaterial>>,
) {
    let runs = if graphics.is_some_and(|g| g.still_pieces) {
        0.0
    } else {
        1.0
    };
    for (seat, parts) in &seats {
        let middle = seat.transform_point(Vec3::Y * 0.9);
        let points = points
            .iter()
            .map(|(at, l)| (at.translation(), l.range, l.color));
        let spots = spots
            .iter()
            .map(|(at, l)| (at.translation(), l.range, l.color));
        let lamps = glinting(
            middle,
            points.chain(spots).map(|(at, range, _)| (at, range)),
        );
        for part in parts.iter().filter_map(|part| wet.get(part).ok()) {
            let Some(now) = materials.get(&part.0).map(|m| m.extension.wet) else {
                continue;
            };
            let mut then = Wet { lamps, ..now };
            then.film.x = runs;
            if then != now
                && let Some(mut material) = materials.get_mut(&part.0)
            {
                material.extension.wet = then;
            }
        }
    }
}

/// The lamps that glint on what is at `middle`, of all there are (where each is, and how far it
/// reaches): the nearest of those that reach it, each as strongly as it is near.
fn glinting(middle: Vec3, lamps: impl Iterator<Item = (Vec3, f32)>) -> [Vec4; LAMPS] {
    let mut near: Vec<(f32, Vec3)> = lamps
        .map(|(at, range)| (1.0 - at.distance(middle) / range.max(1e-3), at))
        .filter(|(strong, _)| *strong > 0.0)
        .collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out = [Vec4::ZERO; LAMPS];
    for (to, (strong, at)) in out.iter_mut().zip(near) {
        *to = at.extend((strong * 1.6).min(1.0));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A back of 13 rings straight up a metre, and four roots along the floor, as the model says
    /// them.
    fn grown() -> Mesh {
        let mut points = Vec::new();
        let mut said = Vec::new();
        let mut ring = |at: Vec3, along: f32, limb: usize| {
            for k in 0..8 {
                let (sin, cos) = (TAU * k as f32 / 8.0).sin_cos();
                points.push((at + 0.05 * Vec3::new(cos, 0.0, sin)).to_array());
                said.push([along, limb as f32 / 8.0]);
            }
        };
        for i in 0..BACK {
            let f = i as f32 / (BACK - 1) as f32;
            ring(Vec3::Y * f, f, 0);
        }
        for root in 1..=ROOTS {
            for i in 0..ROOT {
                let f = i as f32 / (ROOT - 1) as f32;
                ring(Vec3::X * (root as f32 + f), f, root);
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, said.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, said)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    }

    #[test]
    fn a_limbs_joints_are_in_the_middle_of_it_and_its_skin_is_bound_to_those_beside_it() {
        let mesh = grown();
        let anatomy = Anatomy::of(&mesh).expect("its joints");
        assert_eq!(anatomy.rest.len(), Anatomy::JOINTS);
        const { assert!(Anatomy::JOINTS <= 64, "more than a skeleton may have") };
        assert!(anatomy.rest[6].distance(Vec3::Y * 0.5) < 1e-4);
        assert!(anatomy.rest[Anatomy::limb(3).end - 1].distance(Vec3::X * 4.0) < 1e-4);
        assert_eq!(anatomy.rest[Anatomy::cups().start + 6], anatomy.rest[6]);
        for part in [Part::Limbs, Part::Cups, Part::Slime] {
            for along in [0.0, 0.31, 0.5, 1.0] {
                let holds = Anatomy::holds(part, [0.3, 0.7], [along, 0.0]);
                let whole: f32 = holds.iter().map(|(_, w)| w).sum();
                assert!((whole - 1.0).abs() < 1e-4, "{part:?} {holds:?}");
                assert!(holds.iter().all(|(j, _)| *j < Anatomy::JOINTS));
            }
        }
        let bound = anatomy.bind(&mesh, Part::Limbs).expect("bound");
        assert!(bound.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).is_some());
        // One with nothing said of its joints is none.
        let mut plain = mesh;
        plain.remove_attribute(Mesh::ATTRIBUTE_UV_1);
        assert_eq!(Anatomy::of(&plain), None);
    }

    #[test]
    fn it_stands_where_it_grows_and_goes_smoothly_through_all_it_does() {
        let anatomy = Anatomy::of(&grown()).unwrap();
        for act in ACTS {
            let (mut before, mut most): (Option<Vec<Transform>>, f32) = (None, 0.0);
            let steps = (act.lasts() * 60.0) as usize;
            for i in 0..=steps {
                let t = i as f32 / 60.0;
                let posed = pose(&anatomy, 3, t, Some((act, i as f32 / steps as f32, 1.0)));
                assert_eq!(posed.len(), Anatomy::JOINTS);
                // Its foot and its lower part keep to the seat.
                for joint in 0..4 {
                    let moved = posed[joint].translation.distance(anatomy.rest[joint]);
                    assert!(moved < 0.01, "{act:?}: joint {joint} by {moved}");
                }
                if let Some(before) = &before {
                    for (a, b) in before.iter().zip(&posed) {
                        most = most.max(a.translation.distance(b.translation));
                    }
                }
                before = Some(posed);
            }
            // At no moment faster than a slow thing goes: half a metre a second.
            assert!(most < 0.5 / 60.0, "{act:?} jumps {most}");
        }
        // It ends each where it would have been without it.
        for act in ACTS {
            let (with, without) = (
                pose(&anatomy, 1, 5.0, Some((act, 1.0, -1.0))),
                pose(&anatomy, 1, 5.0, None),
            );
            for (a, b) in with.iter().zip(&without) {
                assert!(a.translation.distance(b.translation) < 0.004, "{act:?}");
            }
        }
    }

    #[test]
    fn each_seats_does_its_own_things_in_its_own_time_and_none_twice_running() {
        let mut all: Vec<Living> = (0..5)
            .map(|seat| Living {
                seat,
                joints: Vec::new(),
                drips: Vec::new(),
                age: 0.0,
                now: None,
                wait: RESTS[1] * chance(seat ^ OWN, 0, 3),
                done: 0,
            })
            .collect();
        let mut done: Vec<Vec<Act>> = vec![Vec::new(); 5];
        let mut together = 0;
        for _ in 0..(300 * 10) {
            for (living, done) in all.iter_mut().zip(&mut done) {
                let was = living.done;
                living.pass(0.1);
                if living.done > was {
                    done.push(living.now.expect("something").0);
                }
            }
            let acts: Vec<_> = all.iter().filter_map(Living::doing).collect();
            together += usize::from(acts.len() == 5 && acts.iter().all(|a| a.0 == acts[0].0));
        }
        for done in &done {
            assert!(done.len() > 15, "{done:?}");
            assert!(done.windows(2).all(|w| w[0] != w[1]), "{done:?}");
            assert!(ACTS.iter().all(|a| done.contains(a)), "{done:?}");
        }
        assert_eq!(together, 0, "all of them at once the same");
        assert!(done.iter().any(|d| d[..4] != done[0][..4]), "all alike");
    }

    #[test]
    fn a_drop_gathers_falls_and_begins_again() {
        let mut fell = 0;
        let mut before = drop_at(2, 1, 0.0);
        for i in 1..(60 * 60) {
            let now = drop_at(2, 1, i as f32 / 60.0);
            assert!((0.0..=1.01).contains(&now.thread), "{now:?}");
            match (before.fallen, now.fallen) {
                (None, Some(by)) => {
                    // It lets go where it hung.
                    assert!(by < 0.01 && before.thread > 0.9 && before.drop > 0.95);
                    fell += 1;
                }
                // The thread has sprung back by the time the next one gathers, and that one starts
                // as large as it had begun to be.
                (Some(_), None) => {
                    assert!(
                        (before.thread - now.thread).abs() < 0.03,
                        "{before:?} {now:?}"
                    );
                    let began = begun(2, 1, (i - 1) as f32 / 60.0);
                    assert!((began - now.drop).abs() < 0.03, "{began} {now:?}");
                }
                _ => assert!((before.drop - now.drop).abs() < 0.02),
            }
            before = now;
        }
        assert!((5..=10).contains(&fell), "{fell} in a minute");
    }

    #[test]
    fn a_thread_and_its_drop_are_small_wherever_in_its_turn_they_are_laid() {
        let drip = Drip {
            at: [0.0, 1.0, 0.0],
            along: 1.0,
            long: 0.15,
            falls: 0.4,
        };
        for i in 0..1200 {
            let t = i as f32 / 60.0;
            let (thread, drop) = hung(&drip, Vec3::Y, drop_at(4, 0, t), begun(4, 0, t));
            assert!(thread.scale.max_element() <= 0.1501, "{thread:?}");
            assert!(thread.scale.min_element() > 0.0 && drop.scale.min_element() > 0.0);
            assert!(drop.scale.max_element() <= DROP, "{drop:?}");
            assert!((0.4..=1.0).contains(&drop.translation.y), "{drop:?}");
        }
    }

    #[test]
    fn the_nearest_lamps_glint_and_one_out_of_reach_does_not() {
        let at = |x: f32| (Vec3::X * x, 5.0);
        let lamps = glinting(Vec3::ZERO, [at(9.0), at(4.0), at(1.0)].into_iter());
        assert_eq!(lamps[0].truncate(), Vec3::X);
        assert_eq!(lamps[1].truncate(), Vec3::X * 4.0);
        assert!(lamps[0].w > lamps[1].w && lamps[1].w > 0.0);
        assert_eq!(lamps[2], Vec4::ZERO);
    }

    #[test]
    fn only_the_places_own_materials_are_alive() {
        let alive = Alive {
            limbs: "skin".into(),
            cups: "rims".into(),
            slime: "goo".into(),
            drips: vec![Drip {
                at: [0.0, 1.0, 0.0],
                along: 1.0,
                long: 0.2,
                falls: 0.5,
            }],
        };
        assert_eq!(alive.part("goo"), Some(Part::Slime));
        assert_eq!(alive.part("stone"), None);
        assert_eq!(alive.problems(), Vec::<String>::new());
        let mut low = alive;
        low.drips[0].falls = 0.9;
        assert_eq!(low.problems().len(), 1);
    }
}
