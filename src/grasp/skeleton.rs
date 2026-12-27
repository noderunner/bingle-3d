//! The skeleton of the hand that takes hold of figures (`grasp.rs`): where its joints are in the model
//! (`assets/models/grab_hand.glb`, whose shape has them at the same places:
//! `assets-src/sculta/grab_hand.sculta`), which of them each vertex goes with, and how they are bent for a
//! hand that is so far closed, or that is as the player's own (`grasp/fingers.rs`). No Bevy systems in it.
//!
//! The model is a right hand as large as a real one, in metres: its wrist at the origin, its fingers
//! straight along −z, its palm down and its thumb out to −x. A left hand is that one seen in a mirror.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use super::fingers::{Fingers, held_out};

/// The thumb and the four fingers.
pub const FINGERS: usize = 5;
/// How many joints bend in each; the wrist's comes before them all.
pub const BENDS: usize = 3;

/// Each finger's joints and its tip, in millimetres, as the model's script has them (x, y, z there: the
/// fingers along +y, the palm to −z).
const SHAPE: [[[f32; 3]; BENDS + 1]; FINGERS] = [
    [
        [-20.0, 24.0, -8.0],
        [-46.0, 60.0, -14.0],
        [-61.0, 92.0, -17.0],
        [-69.0, 116.0, -18.0],
    ],
    [
        [-29.0, 93.0, 3.0],
        [-32.0, 136.0, 3.0],
        [-33.5, 162.0, 2.0],
        [-34.5, 182.0, 1.0],
    ],
    [
        [-8.0, 97.0, 5.0],
        [-8.5, 144.0, 5.0],
        [-8.5, 173.0, 4.0],
        [-8.5, 194.0, 3.0],
    ],
    [
        [13.0, 92.0, 3.0],
        [15.5, 135.0, 3.0],
        [17.0, 163.0, 2.0],
        [18.0, 183.0, 1.0],
    ],
    [
        [32.0, 82.0, -1.0],
        [37.0, 115.0, -1.0],
        [39.5, 135.0, -2.0],
        [41.5, 152.0, -3.0],
    ],
];

/// How a finger is bent, in degrees: each of its joints towards the palm, and all of it about the first,
/// towards the little finger's side.
pub(super) type Bent = [f32; BENDS + 1];

/// How each joint of a finger is turned from the one before it, and the first from the palm.
pub(super) type Finger = [Quat; BENDS];

/// An open hand, at ease, and one whose fingers and thumb are about something small.
const OPEN: [Bent; FINGERS] = [
    [4.0, 5.0, 10.0, 6.0],
    [9.0, 13.0, 7.0, 0.0],
    [11.0, 15.0, 8.0, 0.0],
    [14.0, 18.0, 10.0, 0.0],
    [17.0, 21.0, 12.0, 0.0],
];
const PINCHING: [Bent; FINGERS] = [
    [14.8, 15.9, 39.3, -16.4],
    [33.7, 49.0, 21.9, 2.6],
    [30.0, 58.9, 26.8, 8.0],
    [24.7, 65.5, 29.2, 11.1],
    [27.3, 58.9, 25.3, 21.1],
];

/// One that points with its first finger: the others are in the palm, the thumb along them. The first is said
/// by where it points ([`Pointing`]).
const FIST: [Bent; FINGERS] = [
    [16.0, 30.0, 34.0, -8.0],
    [0.0, 0.0, 0.0, 0.0],
    [58.0, 78.0, 44.0, 2.0],
    [60.0, 80.0, 44.0, 0.0],
    [58.0, 78.0, 42.0, -4.0],
];
/// The finger that points, and how far it turns from straight ahead to do so at the most.
const POINTS: usize = 1;
const TURNS: f32 = 0.7;

/// A hand that points: which way, in the hand's own space, and how far it does (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointing {
    pub to: Vec3,
    pub so_far: f32,
}

impl Default for Pointing {
    fn default() -> Self {
        Pointing {
            to: Vec3::NEG_Z,
            so_far: 0.0,
        }
    }
}

/// How the fingers of a hand are: `closed` so far (0 open, 1 about something small, a little more with nothing
/// between them) and pointing, as they are made to be; and as the player's `own` are, as far as that is said
/// (0 to 1).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pose {
    pub closed: f32,
    pub pointing: Pointing,
    pub own: Option<(Fingers, f32)>,
}

impl Pose {
    /// The same without the player's own.
    pub fn as_made(self) -> Self {
        Pose { own: None, ..self }
    }
}

/// The way the palm looks, which the fingers bend towards, and the way the thumb does: across it.
const PALM: Vec3 = Vec3::NEG_Y;
const ACROSS: Vec3 = Vec3::new(0.25, -1.0, 0.0);

/// How far to each side of a joint what bends with it is shared with the length before it, in metres.
const SHARED: f32 = 0.008;
/// How far from a finger's middle a vertex is still the finger's, and from where on it is only the palm's.
const THICK: [f32; 2] = [0.014, 0.024];

/// Which hand it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    // The window's one hand is a right one (`--vr-hand`).
    #[cfg_attr(not(any(feature = "vr", test)), allow(dead_code))]
    Left,
    Right,
}

impl Side {
    /// +1 for the right hand, −1 for the left: what the model's x is taken times.
    pub fn sign(self) -> f32 {
        match self {
            Side::Left => -1.0,
            Side::Right => 1.0,
        }
    }

    fn mirror(self, at: Vec3) -> Vec3 {
        Vec3::new(at.x * self.sign(), at.y, at.z)
    }
}

/// Where a finger's joints and its tip are with the hand straight, in the client's axes, of the right hand.
fn finger(which: usize) -> [Vec3; BENDS + 1] {
    SHAPE[which].map(|[x, y, z]| Vec3::new(x, z, -y) * 1e-3)
}

/// The same of either hand.
pub(super) fn joints(side: Side, which: usize) -> [Vec3; BENDS + 1] {
    finger(which).map(|at| side.mirror(at))
}

/// Where each joint is with the hand straight, for the matrices a skin is bound by.
pub fn rest(side: Side) -> Vec<Vec3> {
    std::iter::once(Vec3::ZERO)
        .chain((0..FINGERS).flat_map(|f| joints(side, f).into_iter().take(BENDS)))
        .collect()
}

/// Where each joint is, and how it is turned, in a hand that is so. In the hand's own space, not each in the one
/// before.
pub fn posed(side: Side, pose: &Pose) -> Vec<Transform> {
    let mut out = vec![Transform::IDENTITY];
    for which in 0..FINGERS {
        out.extend(bent(side, which, pose).0);
    }
    out
}

/// Where the tip of the first finger is in such a hand: what it points with.
pub fn fingertip(side: Side, pose: &Pose) -> Vec3 {
    bent(side, POINTS, pose).1
}

/// How the joints of a finger are turned that is bent so.
pub(super) fn made(side: Side, which: usize, bent: Bent) -> Finger {
    let straight = finger(which);
    let towards = if which == 0 { ACROSS } else { PALM };
    let along = (straight[1] - straight[0]).normalize();
    // About this, what points along the finger goes towards the palm.
    let hinge = side_axis(side, along.cross(towards).normalize());
    let mut turns = [0, 1, 2].map(|i| Quat::from_axis_angle(hinge, bent[i].to_radians()));
    turns[0] = Quat::from_rotation_y(bent[BENDS].to_radians() * side.sign()) * turns[0];
    turns
}

/// The first joint of the finger that points, turned from `turn` so far towards where that finger lies along
/// `to` from its root to its tip.
fn aimed(side: Side, turn: Quat, to: Vec3, so_far: f32) -> Quat {
    let straight = joints(side, POINTS);
    let whole = (straight[BENDS] - straight[0]).normalize();
    let wanted = Quat::from_rotation_arc(whole, to.normalize_or(whole));
    let wanted = Quat::IDENTITY.rotate_towards(wanted, TURNS);
    turn.slerp(wanted, so_far)
}

/// How a finger's joints are turned in a hand that is so.
fn turns(side: Side, which: usize, pose: &Pose) -> Finger {
    let Pointing { to, so_far } = pose.pointing;
    let points = which == POINTS && so_far > 0.0;
    let bent = std::array::from_fn(|i| {
        let (open, shut) = (OPEN[which][i], PINCHING[which][i]);
        let bent = open + (shut - open) * pose.closed;
        bent + (FIST[which][i] - bent) * so_far
    });
    let mut turns = made(side, which, bent);
    if points {
        turns[0] = aimed(side, turns[0], to, so_far);
    }
    if let Some((own, share)) = pose.own.filter(|(_, share)| *share > 0.0) {
        let mut own = own.0[which];
        if points {
            // Held out, it lies along what it points at; on its trigger it is where the player has it.
            let so_far = so_far * held_out(&own);
            for joint in &mut own[1..] {
                *joint = joint.slerp(Quat::IDENTITY, so_far);
            }
            own[0] = aimed(side, own[0], to, so_far);
        }
        for (turn, own) in turns.iter_mut().zip(own) {
            *turn = turn.slerp(own, share);
        }
    }
    turns
}

/// A finger's joints in a hand that is so, and where its tip is then.
fn bent(side: Side, which: usize, pose: &Pose) -> ([Transform; BENDS], Vec3) {
    let straight = joints(side, which);
    let mut at = straight[0];
    let mut turn = Quat::IDENTITY;
    let mut all = [Transform::IDENTITY; BENDS];
    for (i, by) in turns(side, which, pose).into_iter().enumerate() {
        turn *= by;
        all[i] = Transform::from_translation(at).with_rotation(turn);
        at += turn * (straight[i + 1] - straight[i]);
    }
    (all, at)
}

/// An axis of the right hand, about which a turn is the mirrored one in the left.
fn side_axis(side: Side, axis: Vec3) -> Vec3 {
    match side {
        Side::Right => axis,
        // A mirror across x turns a rotation about (x, y, z) into one about (x, −y, −z).
        Side::Left => Vec3::new(axis.x, -axis.y, -axis.z),
    }
}

/// Between the tips of the thumb and the two fingers beside it, in a hand `closed` so far: what it holds is
/// there.
pub fn between_tips(side: Side, closed: f32) -> Vec3 {
    let pose = Pose {
        closed,
        ..default()
    };
    let tip = |which: usize| bent(side, which, &pose).1;
    (tip(0) + (tip(1) + tip(2)) / 2.0) / 2.0
}

/// What a vertex of the right hand goes with: which joints, and how much with each.
fn holds(at: Vec3) -> [(usize, f32); 4] {
    let mut best: Option<(f32, usize, f32)> = None;
    for which in 0..FINGERS {
        let (along, off) = place(&finger(which), at);
        let share = smooth(-SHARED, SHARED, along) * (1.0 - smooth(THICK[0], THICK[1], off));
        // Of two it is near, the one whose middle it is nearer to.
        if share > 0.0 && best.is_none_or(|(o, ..)| off < o) {
            best = Some((off, which, share));
        }
    }
    let Some((_, which, share)) = best else {
        return [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)];
    };
    let straight = finger(which);
    let (along, _) = place(&straight, at);
    let first = straight[0].distance(straight[1]);
    let second = first + straight[1].distance(straight[2]);
    // How much of it is past the second joint, and past the third.
    let past = [first, second].map(|j| smooth(j - SHARED, j + SHARED, along));
    let joint = 1 + which * BENDS;
    [
        (0, 1.0 - share),
        (joint, share * (1.0 - past[0])),
        (joint + 1, share * (past[0] - past[1]).max(0.0)),
        (joint + 2, share * past[1]),
    ]
}

/// How far along a finger a point is from its first joint (before it, below 0), and how far from its middle.
fn place(joints: &[Vec3; BENDS + 1], at: Vec3) -> (f32, f32) {
    let mut before = 0.0;
    let mut best = (0.0, f32::MAX);
    for i in 0..BENDS {
        let way = joints[i + 1] - joints[i];
        let long = way.length();
        let mut t = (at - joints[i]).dot(way) / long;
        // The first goes on back into the palm.
        if i > 0 {
            t = t.max(0.0);
        }
        if i + 1 < BENDS {
            t = t.min(long);
        }
        let off = (joints[i] + way / long * t).distance(at);
        // Its end is round: past the tip it is as far off as from the tip.
        if off < best.1 {
            best = (before + t, off);
        }
        before += long;
    }
    best
}

/// 0 up to `from`, 1 past `to`, and smoothly between.
pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let f = ((at - from) / (to - from)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

/// A mesh of the model as this hand's: the left's is mirrored, and its triangles turned to face out again.
fn sided(mesh: &Mesh, side: Side) -> Mesh {
    let mut out = mesh.clone();
    if side == Side::Right {
        return out;
    }
    for which in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL] {
        if let Some(VertexAttributeValues::Float32x3(all)) = out.attribute_mut(which) {
            for v in all {
                v[0] = -v[0];
            }
        }
    }
    // The material does not read them, and mirrored they would be wrong.
    out.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
    let _ = out.invert_winding();
    out
}

/// Where along the wrist the hand begins to fade, up the arm, and where nothing of it is left, in metres.
const FADES: [f32; 2] = [-0.004, 0.056];

/// The model's mesh bound to this hand's joints. Its first coordinate on a texture is how much of it is there:
/// up the arm it fades.
pub fn bound(mesh: &Mesh, side: Side) -> Option<Mesh> {
    let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let held: Vec<[(usize, f32); 4]> = places.iter().map(|p| holds(Vec3::from_array(*p))).collect();
    let there: Vec<[f32; 2]> = places
        .iter()
        .map(|p| [1.0 - smooth(FADES[0], FADES[1], p[2]), 0.0])
        .collect();
    let mut out = sided(mesh, side);
    out.insert_attribute(Mesh::ATTRIBUTE_UV_0, there);
    out.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(held.iter().map(|h| h.map(|(j, _)| j as u16)).collect()),
    );
    out.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_WEIGHT,
        held.iter().map(|h| h.map(|(_, w)| w)).collect::<Vec<_>>(),
    );
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_joints_are_where_the_models_script_has_them() {
        let script = include_str!("../../assets-src/sculta/grab_hand.sculta");
        for (name, finger) in ["thumb", "index", "middle", "ring", "little"]
            .iter()
            .zip(SHAPE)
        {
            for (i, at) in finger.iter().enumerate() {
                let line = format!("{name}_{} = ({}, {}, {})", i + 1, at[0], at[1], at[2]);
                assert!(script.lines().any(|l| l == line), "{line}");
            }
        }
    }

    #[test]
    fn a_closing_hand_brings_its_fingers_and_its_thumb_about_one_place() {
        for side in [Side::Right, Side::Left] {
            let tip = |which, closed| {
                let pose = Pose {
                    closed,
                    ..default()
                };
                bent(side, which, &pose).1
            };
            // Open, the fingers reach ahead and the thumb is well apart from them.
            assert!(tip(1, 0.0).z < -0.16 && tip(1, 0.0).distance(tip(0, 0.0)) > 0.06);
            // Closed, they are under the palm, with room for a figure between them and the thumb.
            let (thumb, index, middle) = (tip(0, 1.0), tip(1, 1.0), tip(2, 1.0));
            for finger in [index, middle] {
                let apart = finger.distance(thumb);
                assert!(
                    finger.y < -0.055 && (0.018..0.032).contains(&apart),
                    "{apart}"
                );
            }
            assert!(
                (between_tips(side, 1.0) - (thumb + (index + middle) / 2.0) / 2.0).length() < 1e-6
            );
        }
        // One is the other in a mirror.
        let (right, left) = (
            between_tips(Side::Right, 0.7),
            between_tips(Side::Left, 0.7),
        );
        assert!((right * Vec3::new(-1.0, 1.0, 1.0) - left).length() < 1e-6);
    }

    #[test]
    fn a_hand_that_points_has_its_first_finger_along_that_and_the_others_in_its_palm() {
        let up = Vec3::new(0.1, 0.2, -1.0).normalize();
        for side in [Side::Right, Side::Left] {
            let pointing = Pointing {
                to: up,
                so_far: 1.0,
            };
            let pose = |pointing| Pose {
                closed: 0.4,
                pointing,
                own: None,
            };
            let (joints, tip) = bent(side, POINTS, &pose(pointing));
            let way = (tip - joints[0].translation).normalize();
            assert!(way.distance(up) < 1e-4, "{side:?}: {way}");
            assert_eq!(fingertip(side, &pose(pointing)), tip);
            for which in 2..FINGERS {
                let other = bent(side, which, &pose(pointing)).1;
                assert!(
                    other.z > tip.z + 0.07 && other.y < -0.02,
                    "{which}: {other}"
                );
            }
            // Halfway there it is between the two, and it never bends back over the hand.
            let half = Pointing {
                so_far: 0.5,
                ..pointing
            };
            let there = |p| bent(side, POINTS, &pose(p)).1;
            let (from, to) = (there(Pointing::default()), there(half));
            assert!(from.distance(to) > 1e-3 && to.distance(tip) > 1e-3);
            let back = there(Pointing {
                to: Vec3::Z,
                so_far: 1.0,
            });
            assert!(back.z < -0.12, "{back}");
        }
    }

    #[test]
    fn what_bends_is_shared_among_joints_and_the_palm_keeps_still() {
        let sum = |h: [(usize, f32); 4]| h.iter().map(|(_, w)| w).sum::<f32>();
        // The middle of the back of the hand, the wrist, and the tip of each finger.
        assert_eq!(holds(Vec3::new(0.0, 0.014, -0.04))[0], (0, 1.0));
        assert_eq!(holds(Vec3::new(0.02, 0.0, 0.02))[0], (0, 1.0));
        for which in 0..FINGERS {
            let joints = finger(which);
            let tip = holds(joints[BENDS]);
            assert_eq!(tip[3], (1 + which * BENDS + 2, 1.0), "finger {which}");
            // Halfway along each length, it goes with that length alone; at the joint with both.
            let mid = holds((joints[1] + joints[2]) / 2.0);
            assert!(mid[2].1 > 0.9 && (sum(mid) - 1.0).abs() < 1e-5, "{mid:?}");
            let at = holds(joints[1]);
            assert!(
                at[1].1 > 0.3 && at[2].1 > 0.3 && (sum(at) - 1.0).abs() < 1e-5,
                "{at:?}"
            );
        }
        assert_eq!(rest(Side::Left).len(), 1 + FINGERS * BENDS);
        let posed = posed(Side::Right, &Pose::default());
        assert_eq!(posed.len(), 1 + FINGERS * BENDS);
    }

    #[test]
    fn a_left_hand_is_the_right_ones_mesh_in_a_mirror() {
        use bevy::asset::RenderAssetUsages;
        use bevy::mesh::{Indices, PrimitiveTopology};
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let corners = vec![[0.0, 0.0, 0.06], [0.01, 0.0, 0.0], [0.0, 0.0, -0.02]];
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, corners);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.6, 0.8, 0.0]; 3]);
        mesh.insert_indices(Indices::U16(vec![0, 1, 2]));
        let left = bound(&mesh, Side::Left).unwrap();
        let at = left.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        assert_eq!(at.as_float3().unwrap()[1], [-0.01, 0.0, 0.0]);
        let Some(Indices::U16(order)) = left.indices() else {
            panic!("no indices");
        };
        assert_ne!(order, &[0, 1, 2], "turned to face out again");
        assert!(left.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).is_some());
        // Up the arm there is nothing of it, and all of it from the wrist on.
        let Some(VertexAttributeValues::Float32x2(there)) = left.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("not said how much of it is there");
        };
        assert_eq!((there[0][0], there[2][0]), (0.0, 1.0));
        assert!(there[1][0] > 0.9);
    }
}
