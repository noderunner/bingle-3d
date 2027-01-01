//! A piece with a skeleton: its model's animations played as it stands, arrives and acts
//! (#172). A look names which of the model's animations plays at which moment
//! (`PieceLook::clips`); this module builds the skeleton and plays them, and the board says which
//! piece plays what (`board::moments`, `board::choose_standing`).
//!
//! **The skin is built by hand**, not by spawning the file's scene. A piece is its model's first
//! mesh on an entity of its own, which the board dresses, picks and makes see-through by that
//! mesh (`board::dress_parts`, `show_taken`), and a scene would put the mesh on another entity in
//! a material of the file's. So a kind of piece whose model has a skin is registered by its mesh
//! (`Rigs::register`), and every entity drawing that mesh, wherever it was spawned, is dressed
//! (`dress`): its joints as its children, in the file's hierarchy and rest pose, each aimed at by
//! the file's animations as Bevy's glTF loader aims them (`AnimationTargetId::from_names` along
//! the names from the model's top node); `SkinnedMesh` on it and on its parts; an
//! `AnimationPlayer` with a graph of the look's clips. A model with no skin is never registered,
//! and is drawn as it always was.
//!
//! **What plays.** A piece told to stand (`Stand(true)`) loops its `stands` clip; one given a
//! moment (`Play`) plays that clip once and goes back to standing, or to its rest pose, unless it
//! is its last (`Final`). A piece not told to stand holds its rest pose: a ghost, one under
//! another in a stack, one beyond the nearest [`MOST_STANDING`], and every piece while *Still
//! pieces* is on (`graphics::Graphics::still_pieces`). **Holding still costs nothing**: once a piece
//! has faded into its rest pose its clip is stopped (`Dressed::settled`), since one that plays has each
//! joint of the piece written, placed and sent to the graphics card again every frame, though none
//! moves. Animations run on Bevy's virtual time,
//! which a run a script limits steps by a fixed frame, so a picture at a frame is the same on any
//! machine.
//!
//! **Pieces of a kind stand apart** (#191). Each starts its `stands` clip at a place of its own
//! in it ([`phase`]: the first of a kind to stand at the clip's start, each next one a step of
//! the golden ratio further round), so several of one figure do not breathe as one. A moment
//! played once starts at its first frame.

use std::collections::{BTreeMap, HashMap};

use std::time::Duration;

use bevy::animation::animated_field;
use bevy::animation::animation_curves::{AnimatableCurve, AnimatableKeyframeCurve};
use bevy::animation::transition::AnimationTransitions;
use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;

use crate::assets::{self, ModelSkin};
use crate::net::api::Played;

/// The moments the client tells by itself. Any other a look names is an action of the game,
/// by its id, played when a move does it.
pub const STANDS: &str = "stands";
pub const ARRIVES: &str = "arrives";
pub const MOVES: &str = "moves";
pub const TAKEN: &str = "taken";
/// A piece of two sides as it lands, turned over, its new side up (#177).
pub const TURNS: &str = "turns";
/// A piece as it rises out of a portal opened where it arrives (`PieceLook::rises`), and one of
/// its color where it rises, which calls it up: the one on a badge's piece there, if one is.
pub const RISES: &str = "rises";
pub const CALLS: &str = "calls";
/// A piece of the seat's own as the move being built offers it up (`[action_panel] offer`):
/// `offers` once, as it is (kneeling), and then `offered`, going round, until the move takes it
/// or goes back.
pub const OFFERS: &str = "offers";
pub const OFFERED: &str = "offered";
/// A piece where a battle is fought (`[battle]`, `battle.rs`), as its dice are thrown: every
/// piece there that has a clip for it, whoever's.
pub const FIGHTS: &str = "fights";
/// A piece that breaks up through the ground where it goes (`breach.rs`): as it goes down into it where
/// it was, and as it bursts out of it.
pub const DIVES: &str = "dives";
pub const BREACHES: &str = "breaches";
/// As that, where there is nothing for it to destroy (`breach::Act::Comes`); and a piece that springs up
/// out of the ground as it comes onto the board (`breach::Act::Springs`).
pub const SURFACES: &str = "surfaces";
pub const SPRINGS: &str = "springs";
/// A piece in a player's hand, in a headset, to be moved or looked at (`grasp.rs`): round and round, for as long as
/// it is held.
pub const HELD: &str = "held";
/// A piece taking others down under the water with it, and breaking up out of it again (`depths.rs`).
pub const SINKS: &str = "sinks";
pub const SURGES: &str = "surges";
pub const OWN_MOMENTS: [&str; 17] = [
    STANDS, ARRIVES, MOVES, TAKEN, TURNS, RISES, CALLS, OFFERS, OFFERED, FIGHTS, DIVES, BREACHES,
    SURFACES, SPRINGS, HELD, SINKS, SURGES,
];

/// How long a piece takes to go from one clip to the next (#176): into a moment, from one into
/// another, back to standing, and into its rest pose. The old clip fades out as the new one
/// fades in.
pub const FADE: Duration = Duration::from_millis(200);

/// The most joints a model's skeleton may have, and a vertex be weighted to.
pub const MOST_JOINTS: usize = 64;
pub const MOST_PER_VERTEX: usize = 4;
/// The most rigged pieces that stand moving at once: the nearest the camera. The others hold
/// their rest pose; a moment still plays on any.
pub const MOST_STANDING: usize = 24;

pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rigs>()
            .add_systems(
                PostUpdate,
                (make_graphs, dress, dress_parts, play)
                    .chain()
                    .in_set(RigSystems)
                    .before(bevy::app::AnimationSystems)
                    .before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(PostUpdate, rebind.after(bevy::asset::AssetEventSystems));
    }
}

/// Marks changed every skin whose binding matrices changed this frame (Bevy says they changed,
/// many times over, while the models load), so that whatever draws it is
/// sent to the graphics card again with its joints' new place.
///
/// **Bevy does not, by itself**: a skin whose `SkinnedMeshInverseBindposes` changed is given a
/// new place in the buffer of joints, but the mesh drawn with it is sent again only when the
/// mesh changes (it moves, shows or hides, or its `SkinnedMesh` changes), so a mesh that stands
/// still is drawn with the joints at its old place. Those are anybody's once another skin is
/// given that place (a glow or a line round a piece, spawned as a battle lights its units):
/// its vertices go wherever the other skin's joints put them, long black streaks across the
/// table. Marking the `SkinnedMesh` changed in the same frame sends the mesh with its skin.
fn rebind(
    mut changed: MessageReader<AssetEvent<SkinnedMeshInverseBindposes>>,
    mut skins: Query<&mut SkinnedMesh>,
) {
    let ids: Vec<AssetId<SkinnedMeshInverseBindposes>> = changed
        .read()
        .filter_map(|event| match event {
            AssetEvent::Added { id }
            | AssetEvent::Modified { id }
            | AssetEvent::LoadedWithDependencies { id } => Some(*id),
            _ => None,
        })
        .collect();
    if ids.is_empty() {
        return;
    }
    for mut skin in &mut skins {
        if ids.contains(&skin.inverse_bindposes.id()) {
            skin.set_changed();
        }
    }
}

/// Where pieces are dressed and told what to play: after the board's own dressing (its parts),
/// before the animations are applied and where everything is is worked out, so a piece is never
/// drawn without its skeleton.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct RigSystems;

/// What is wrong with a piece's clips, if it names any: its model must have a skeleton within
/// the limits, standing where the model's origin is, and every clip named must be one of its
/// animations. Not on a piece of two sides, or one drawn as a die.
pub fn clip_problems(model: &str, clips: &BTreeMap<String, String>, die: bool) -> Vec<String> {
    let mut out = Vec::new();
    if clips.is_empty() {
        return out;
    }
    // A die lies turned to show a stack's count (`props::die_side`), its model's up any of six
    // ways, so a clip made upright would play on its side; and a die counts, it does not act
    // (#177). A piece of two sides may have clips: it never lies upside down.
    if die {
        out.push("clips and a die: a die lies turned to show its count".into());
    }
    let Some(skin) = assets::model_skin(model) else {
        out.push(format!("clips, but {model} has no skeleton"));
        return out;
    };
    if skin.joints.len() > MOST_JOINTS {
        out.push(format!(
            "{} joints: at most {MOST_JOINTS}",
            skin.joints.len()
        ));
    }
    if skin.per_vertex > MOST_PER_VERTEX {
        out.push(format!(
            "{} joints to a vertex: at most {MOST_PER_VERTEX}",
            skin.per_vertex
        ));
    }
    let roots = skin.joints.iter().filter(|j| j.parent.is_none()).count();
    if roots != 1 {
        out.push(format!("{roots} root joints: one"));
    }
    if !skin.at_origin {
        out.push("its mesh is moved, turned or scaled in the file: its skeleton must be at the model's origin".into());
    }
    let animations = assets::model_animations(model);
    for (moment, clip) in clips {
        if !animations.contains(clip) {
            out.push(format!(
                "{moment}: no animation {clip} in {model}: {animations:?}"
            ));
        }
    }
    out
}

/// A piece on the board as moments are chosen among: where it is, its kind and its color, and
/// its place in its position's list (`board::PieceAt::layer`: in a crowd, the last of those it
/// stands for).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnBoard<'a> {
    pub cell: &'a str,
    pub kind: &'a str,
    pub color: &'a str,
    pub layer: usize,
}

/// Which pieces play which moment for a selection played (`Played`), by their places in
/// `pieces`; `has` says whether a piece's kind has a clip for a moment.
///
/// - An action a look names (any moment but the client's own) plays on the piece the selection
///   names, where it went (`to`, or `from` when it went nowhere); if none there has it (an action
///   that names no piece, as Devour), on each of the acting seat's pieces that has it.
/// - Otherwise the piece where the selection went plays `moves`, if it came from somewhere
///   else, or `arrives`, if it came from nowhere (a placement): the one it put there, the last
///   of its kind and color there, not those that stood there already.
pub fn moments(
    played: &Played,
    pieces: &[OnBoard],
    has: impl Fn(usize, &str) -> bool,
) -> Vec<(usize, String)> {
    let kind_ok = |p: &OnBoard| played.piece.is_empty() || p.kind == played.piece;
    let color_ok = |p: &OnBoard| played.color.is_empty() || p.color == played.color;
    let action = played.action.as_str();
    if !action.is_empty() && !OWN_MOMENTS.contains(&action) {
        let at = if played.to.is_empty() {
            &played.from
        } else {
            &played.to
        };
        let named: Vec<usize> = (0..pieces.len())
            .filter(|&i| {
                let p = &pieces[i];
                !at.is_empty() && p.cell == at && kind_ok(p) && color_ok(p) && has(i, action)
            })
            .collect();
        let chosen = if named.is_empty() {
            (0..pieces.len())
                .filter(|&i| !played.color.is_empty() && color_ok(&pieces[i]) && has(i, action))
                .collect()
        } else {
            named
        };
        if !chosen.is_empty() {
            return chosen
                .into_iter()
                .map(|i| (i, action.to_string()))
                .collect();
        }
    }
    if played.to.is_empty() {
        return Vec::new();
    }
    let moment = if !played.from.is_empty() && played.from != played.to {
        MOVES
    } else {
        ARRIVES
    };
    (0..pieces.len())
        .filter(|&i| {
            let p = &pieces[i];
            p.cell == played.to && kind_ok(p) && color_ok(p) && has(i, moment)
        })
        .max_by_key(|&i| pieces[i].layer)
        .map(|i| (i, moment.to_string()))
        .into_iter()
        .collect()
}

/// Which pieces stand moving, of those that may (each `Some` of its distance from the camera;
/// `None` for one that may not: a ghost, one taken, one under another): the nearest
/// [`MOST_STANDING`] of them, and none at all while `still`.
pub fn who_stands(pieces: &[Option<f32>], still: bool) -> Vec<bool> {
    let mut may: Vec<(usize, f32)> = pieces
        .iter()
        .enumerate()
        .filter_map(|(i, d)| d.filter(|_| !still).map(|d| (i, d)))
        .collect();
    may.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut out = vec![false; pieces.len()];
    for (i, _) in may.into_iter().take(MOST_STANDING) {
        out[i] = true;
    }
    out
}

/// Whether a piece stands moving (its `stands` clip), or holds its rest pose. The board sets it
/// on each rigged piece of the table (`board::choose_standing`), the showcase on its own.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stand(pub bool);

/// A moment for a piece to go round in, by the look's name for it, while it has this: in place
/// of standing or holding still, whatever it is told of those (a piece offered up, kneeling).
/// A moment given once still plays first.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Holds(pub String);

/// A moment for a piece to play once, by the look's name for it: taken off when it starts.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Play(pub String);

/// Ends a moment a piece is playing, by the look's name for it, before it is done: the piece fades to what it
/// does next (`FADE`). Nothing to one that is not playing it. Taken off at once.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Ends(pub String);

/// The moment a piece is given, or is playing, is its last: it stays as that leaves it, rather
/// than going back to standing or to its rest pose (a piece taken off the table, which would come
/// back up out of its own fall as it shrinks away).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Final;

/// A dressed piece: its kind (its joints are its `SkinnedMesh`'s), and the moment playing on it.
#[derive(Component, Debug, Clone)]
pub struct Dressed {
    mesh: AssetId<Mesh>,
    once: Option<AnimationNodeIndex>,
    /// Which piece of its kind it was to stand, from 0, once it has stood: where in the
    /// standing clip it starts ([`phase`]). A piece that never stands (a ghost, a part laid
    /// loose) takes no number.
    nth: Option<u32>,
    /// Whether the standing clip playing on it has been moved to its own place in it: not
    /// until the clip is read, since the place is a share of its length.
    apart: bool,
    /// Whether it has come to its rest pose and the clip of it has been stopped: nothing plays.
    settled: bool,
}

#[cfg(test)]
impl Dressed {
    /// A piece of no kind, dressed.
    pub fn test() -> Self {
        Dressed {
            mesh: AssetId::default(),
            once: None,
            nth: None,
            apart: false,
            settled: false,
        }
    }
}

/// Where in its kind's standing clip the `nth` piece of a kind to stand starts, as a share of
/// the clip's length, from 0 up to 1 (#191): `nth` steps of the golden ratio round it. The
/// first starts where the clip does; any run of pieces is spread over the clip with no two of them
/// close (of the first five, none within a seventh of it of another; of as many as stand at
/// once, [`MOST_STANDING`], none within a fiftieth), and nothing is random, so a picture at a
/// frame stays the same on any machine. Whole-number arithmetic: the step is 2³² over the
/// golden ratio, and the top 24 bits of the product are the share, which an `f32` holds
/// exactly.
pub fn phase(nth: u32) -> f32 {
    const STEP: u32 = 0x9E37_79B9;
    (nth.wrapping_mul(STEP) >> 8) as f32 / (1u32 << 24) as f32
}

/// The kinds of piece with a skeleton, by their mesh.
#[derive(Resource, Default)]
pub struct Rigs {
    of: HashMap<AssetId<Mesh>, Rig>,
    /// Each rigged kind's parts after the first, to the kind's first: its pieces carry them as
    /// children (`board::Parts`), bound to the same skeleton.
    part_of: HashMap<AssetId<Mesh>, AssetId<Mesh>>,
}

/// A kind of piece with a skeleton: its skin, the matrices that bind its mesh to it, its clips
/// (each moment the look names, by the look's name, and the file's animation it plays), and the
/// graph made of them once it is.
struct Rig {
    skin: ModelSkin,
    inverse_bindposes: Handle<SkinnedMeshInverseBindposes>,
    clips: Vec<(String, Handle<AnimationClip>)>,
    graph: Option<RigGraph>,
    /// The look's clips it was registered with: a look giving the same model others (another
    /// game's) registers it again.
    names: BTreeMap<String, String>,
}

impl Rig {
    /// How long the clip of a moment is, in seconds: none for a moment the kind has no clip
    /// for, and none until the clip is read.
    fn length(&self, moment: &str, clips: &Assets<AnimationClip>) -> Option<f32> {
        let (_, clip) = self.clips.iter().find(|(m, _)| m == moment)?;
        clips.get(clip).map(AnimationClip::duration)
    }
}

impl Rigs {
    /// Registers a kind of piece drawn by `mesh` (its model's first part, `parts` the others)
    /// to be dressed with its model's skeleton and to play `clips`, the look's names of moments
    /// to the file's names of animations. Nothing for a model with no skin. **A model with a skin
    /// is registered even with no clips**, and stands at rest: Bevy draws a mesh with joints in
    /// its skinned pipeline, and one drawn without a skin fails the GPU's checks.
    ///
    /// **Its parts are taken again each time**, known or not: a mesh nobody holds any more is let go
    /// and is another asset when it is next loaded, and the first part may be held by something (a
    /// glow's or a line's copy is made from it) while another is not. So it was with a card's board
    /// taken down half drawn, as a table with the same pieces was opened: that part was no known
    /// kind's, was drawn bare, and the graphics card refused every frame from then on.
    pub fn register(
        &mut self,
        server: &AssetServer,
        model: &str,
        mesh: &Handle<Mesh>,
        parts: &[Handle<Mesh>],
        clips: &BTreeMap<String, String>,
    ) {
        if self.of.get(&mesh.id()).is_some_and(|r| r.names == *clips) {
            for part in parts {
                self.part_of.insert(part.id(), mesh.id());
            }
            return;
        }
        let Some(skin) = assets::model_skin(model) else {
            return;
        };
        let animations = assets::model_animations(model);
        let names = clips;
        let clips = names
            .iter()
            .filter_map(|(moment, clip)| {
                let index = animations.iter().position(|a| a == clip)?;
                let label = GltfAssetLabel::Animation(index).from_asset(assets::path(model));
                Some((moment.clone(), server.load(label)))
            })
            .collect();
        let inverse_bindposes =
            server.load(GltfAssetLabel::InverseBindMatrices(0).from_asset(assets::path(model)));
        self.of.insert(
            mesh.id(),
            Rig {
                skin,
                inverse_bindposes,
                clips,
                graph: None,
                names: names.clone(),
            },
        );
        for part in parts {
            self.part_of.insert(part.id(), mesh.id());
        }
    }

    /// Whether a mesh is a skinned kind's, its first or another part: drawn only with its skin.
    pub fn is_skinned(&self, mesh: AssetId<Mesh>) -> bool {
        self.of.contains_key(&mesh) || self.part_of.contains_key(&mesh)
    }

    /// The node of a rigged kind's graph that plays a moment, once its graph is made.
    #[cfg(test)]
    pub fn node(&self, mesh: AssetId<Mesh>, moment: &str) -> Option<AnimationNodeIndex> {
        self.of
            .get(&mesh)?
            .graph
            .as_ref()?
            .nodes
            .get(moment)
            .copied()
    }

    /// Whether a rigged kind has a clip for a moment.
    pub fn has_moment(&self, mesh: AssetId<Mesh>, moment: &str) -> bool {
        self.of
            .get(&mesh)
            .is_some_and(|rig| rig.clips.iter().any(|(m, _)| m == moment))
    }

    /// How long a rigged kind's clip for a moment is, in seconds, once it is read: none for a
    /// kind with no clip for it, or before.
    pub fn length(
        &self,
        mesh: AssetId<Mesh>,
        moment: &str,
        clips: &Assets<AnimationClip>,
    ) -> Option<f32> {
        self.of.get(&mesh)?.length(moment, clips)
    }
}

/// A rigged kind's graph: its clips, by the look's moment, and its rest pose.
struct RigGraph {
    handle: Handle<AnimationGraph>,
    nodes: HashMap<String, AnimationNodeIndex>,
    /// A clip of the client's own holding every joint where it rests (`rest_clip`): holding
    /// still is playing it, faded into as any other clip is.
    rest: AnimationNodeIndex,
}

/// Makes the graph of each kind newly registered: its clips and its rest pose.
fn make_graphs(
    mut rigs: ResMut<Rigs>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut clips: ResMut<Assets<AnimationClip>>,
) {
    if rigs.of.values().all(|r| r.graph.is_some()) {
        return;
    }
    for rig in rigs.of.values_mut().filter(|r| r.graph.is_none()) {
        let rest = clips.add(rest_clip(&rig.skin));
        let (graph, mut nodes) = AnimationGraph::from_clips(
            rig.clips
                .iter()
                .map(|(_, c)| c.clone())
                .chain(std::iter::once(rest)),
        );
        let rest = nodes.pop().expect("the rest pose's node");
        let by_moment = rig
            .clips
            .iter()
            .map(|(moment, _)| moment.clone())
            .zip(nodes)
            .collect();
        rig.graph = Some(RigGraph {
            handle: graphs.add(graph),
            nodes: by_moment,
            rest,
        });
    }
}

/// A clip holding every joint of a skeleton where it rests, a second long, to go round: what a
/// piece plays to hold still, so that it settles into its rest pose rather than snapping to it.
fn rest_clip(skin: &ModelSkin) -> AnimationClip {
    let mut clip = AnimationClip::default();
    for joint in &skin.joints {
        let target = joint_target(joint);
        let held = |v| AnimatableKeyframeCurve::new([(0.0, v), (1.0, v)]).expect("two keys");
        let rest = joint.rest;
        clip.add_curve_to_target(
            target,
            AnimatableCurve::new(
                animated_field!(Transform::translation),
                held(rest.translation),
            ),
        );
        clip.add_curve_to_target(
            target,
            AnimatableCurve::new(
                animated_field!(Transform::rotation),
                AnimatableKeyframeCurve::new([(0.0, rest.rotation), (1.0, rest.rotation)])
                    .expect("two keys"),
            ),
        );
        clip.add_curve_to_target(
            target,
            AnimatableCurve::new(animated_field!(Transform::scale), held(rest.scale)),
        );
    }
    clip
}

/// The entity names of a skeleton's top node: what the joints' paths start with, standing for
/// the piece itself.
fn joint_target(joint: &assets::Joint) -> AnimationTargetId {
    AnimationTargetId::from_names(
        joint
            .path
            .iter()
            .map(|n| Name::new(n.clone()))
            .collect::<Vec<_>>()
            .iter(),
    )
}

/// Dresses each entity newly drawing a rigged kind's mesh: its joints, its skin and its player.
#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    rigs: Res<Rigs>,
    pieces: Query<(Entity, &Mesh3d, Option<&Children>), (Added<Mesh3d>, Without<Dressed>)>,
    meshes: Query<&Mesh3d>,
) {
    for (piece, mesh, children) in &pieces {
        let Some(rig) = rigs.of.get(&mesh.id()) else {
            continue;
        };
        let Some(graph) = &rig.graph else {
            continue;
        };
        let skinned = skeleton(&mut commands, rig, piece, true);
        // Parts there already: bound to it too.
        for child in children.into_iter().flatten() {
            if meshes
                .get(*child)
                .is_ok_and(|m| rigs.part_of.get(&m.id()) == Some(&mesh.id()))
            {
                commands.entity(*child).insert(skinned.clone());
            }
        }
        commands.entity(piece).insert((
            skinned,
            AnimationPlayer::default(),
            AnimationTransitions::new(),
            AnimationGraphHandle(graph.handle.clone()),
            Dressed {
                mesh: mesh.id(),
                once: None,
                nth: None,
                apart: false,
                settled: false,
            },
        ));
    }
}

/// A skeleton of a rigged kind under `owner`, in its rest pose, as the skin of a mesh: its joints
/// aimed at by the file's animations, played by `owner`'s player if it is `animated`.
fn skeleton(commands: &mut Commands, rig: &Rig, owner: Entity, animated: bool) -> SkinnedMesh {
    let mut joints: Vec<Entity> = Vec::with_capacity(rig.skin.joints.len());
    for joint in &rig.skin.joints {
        let parent = joint.parent.map_or(owner, |p| joints[p]);
        let mut made = commands.spawn((
            Name::new(joint.name.clone()),
            joint.rest,
            Visibility::default(),
            ChildOf(parent),
        ));
        if animated {
            made.insert((joint_target(joint), AnimatedBy(owner)));
        }
        joints.push(made.id());
    }
    SkinnedMesh {
        inverse_bindposes: rig.inverse_bindposes.clone(),
        joints,
    }
}

/// Binds each rigged kind's part newly drawn to a skeleton: a part of a dressed piece
/// (`board::dress_parts`) to the piece's; **one drawn anywhere else** (a rehearsal's,
/// `warm.rs`, which lays a model's parts side by side; the showcase's passing piece) to one of
/// its own, at rest, so it is never drawn unskinned.
#[allow(clippy::type_complexity)]
fn dress_parts(
    mut commands: Commands,
    rigs: Res<Rigs>,
    parts: Query<
        (Entity, &Mesh3d, Option<&ChildOf>),
        (Added<Mesh3d>, Without<SkinnedMesh>, Without<Dressed>),
    >,
    pieces: Query<(&Dressed, &SkinnedMesh)>,
) {
    for (part, mesh, parent) in &parts {
        let Some(kind) = rigs.part_of.get(&mesh.id()) else {
            continue;
        };
        let on_piece = parent
            .and_then(|p| pieces.get(p.parent()).ok())
            .filter(|(dressed, _)| dressed.mesh == *kind);
        let skinned = match on_piece {
            Some((_, skinned)) => skinned.clone(),
            None => match rigs.of.get(kind) {
                Some(rig) => skeleton(&mut commands, rig, part, false),
                None => continue,
            },
        };
        commands.entity(part).insert(skinned);
    }
}

/// What a dressed piece should be doing now: a moment it was given, once; else the moment it
/// holds (`Holds`), looping; else its `stands` clip, looping, while it is told to stand; else
/// nothing, at its rest pose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doing {
    Once(String),
    Holding(String),
    Standing,
    Still,
}

/// Whether the rest pose is all that plays, whole: a frame has been drawn with every joint in it, since
/// what faded out is let go of only after that.
fn at_rest(player: &AnimationPlayer, rest: AnimationNodeIndex) -> bool {
    let mut playing = player.playing_animations();
    let alone = playing.next();
    playing.next().is_none() && alone.is_some_and(|(node, a)| *node == rest && a.weight() >= 1.0)
}

/// What a piece does next: a moment given starts at once, a moment playing goes on until it is
/// done, and then it goes round in the moment it holds, or stands or holds still as it is told.
/// A moment its kind has no clip for is none.
pub fn next(
    given: Option<&str>,
    playing_once: bool,
    holds: Option<&str>,
    stand: bool,
    has: impl Fn(&str) -> bool,
) -> Doing {
    match given {
        Some(moment) if has(moment) && moment != STANDS => Doing::Once(moment.to_string()),
        _ if playing_once => Doing::Once(String::new()),
        _ if holds.is_some_and(&has) => Doing::Holding(holds.unwrap_or_default().to_string()),
        _ if stand && has(STANDS) => Doing::Standing,
        _ => Doing::Still,
    }
}

/// Plays on each dressed piece what it should be doing (`next`), fading from what it was
/// doing over `FADE`. Holding still is playing the rest pose's clip. A piece that starts
/// standing is moved to its own place in the clip ([`phase`]: `stood` counts each kind's
/// pieces as they first stand), as soon as the clip is read.
#[allow(clippy::type_complexity)]
fn play(
    mut commands: Commands,
    rigs: Res<Rigs>,
    clips: Res<Assets<AnimationClip>>,
    mut stood: Local<HashMap<AssetId<Mesh>, u32>>,
    mut pieces: Query<(
        Entity,
        &mut Dressed,
        &mut AnimationPlayer,
        &mut AnimationTransitions,
        Option<&Stand>,
        Option<&Play>,
        Option<&Holds>,
        Option<&Ends>,
        Has<Final>,
    )>,
) {
    for (entity, mut dressed, mut player, mut transitions, stand, given, holds, ends, is_final) in
        &mut pieces
    {
        if ends.is_some() {
            commands.entity(entity).remove::<Ends>();
        }
        let Some(rig) = rigs.of.get(&dressed.mesh) else {
            continue;
        };
        let Some(graph) = &rig.graph else {
            continue;
        };
        if given.is_some() {
            commands.entity(entity).remove::<Play>();
        }
        // A clip that is done holds its last frame for as long as nothing is played over it.
        let once = dressed
            .once
            .filter(|node| is_final || player.animation(*node).is_some_and(|a| !a.is_finished()))
            .filter(|node| ends.is_none_or(|e| graph.nodes.get(&e.0) != Some(node)));
        let stand = stand.is_some_and(|s| s.0);
        // Into a clip, fading from whatever was playing; at once if nothing was.
        let main = transitions.get_main_animation();
        let doing = next(
            given.map(|p| p.0.as_str()),
            once.is_some(),
            holds.map(|h| h.0.as_str()),
            stand,
            |m| graph.nodes.contains_key(m),
        );
        // Out of its rest pose: that plays again, for the clip to fade in from.
        if dressed.settled && doing != Doing::Still {
            player.play(graph.rest).repeat();
            dressed.settled = false;
        }
        match doing {
            Doing::Once(moment) if !moment.is_empty() => {
                let node = graph.nodes[&moment];
                transitions.play(&mut player, node, FADE);
                dressed.once = Some(node);
            }
            Doing::Once(_) => {}
            Doing::Holding(moment) => {
                dressed.once = None;
                let node = graph.nodes[&moment];
                if main != Some(node) {
                    transitions.play(&mut player, node, FADE).repeat();
                }
            }
            Doing::Standing => {
                dressed.once = None;
                let node = graph.nodes[STANDS];
                if main != Some(node) {
                    transitions.play(&mut player, node, FADE).repeat();
                    dressed.apart = false;
                    if dressed.nth.is_none() {
                        // The next of its kind to stand.
                        let count = stood.entry(dressed.mesh).or_default();
                        dressed.nth = Some(*count);
                        *count = count.wrapping_add(1);
                    }
                }
                if !dressed.apart
                    && let Some(nth) = dressed.nth
                    && let Some(length) = rig.length(STANDS, &clips)
                    && let Some(standing) = player.animation_mut(node)
                {
                    standing.set_seek_time(phase(nth) * length);
                    dressed.apart = true;
                }
            }
            Doing::Still => {
                dressed.once = None;
                if main != Some(graph.rest) {
                    transitions.play(&mut player, graph.rest, FADE).repeat();
                } else if !dressed.settled && at_rest(&player, graph.rest) {
                    player.stop(graph.rest);
                    dressed.settled = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_given_plays_once_then_the_piece_stands_or_holds_still_as_told() {
        let all = |m: &str| [STANDS, ARRIVES, "devour"].contains(&m);
        assert_eq!(
            next(Some(ARRIVES), false, None, true, all),
            Doing::Once(ARRIVES.into())
        );
        assert_eq!(
            next(Some("devour"), true, None, false, all),
            Doing::Once("devour".into()),
            "a new moment over one playing"
        );
        assert_eq!(
            next(None, true, None, true, all),
            Doing::Once(String::new()),
            "goes on"
        );
        assert_eq!(next(None, false, None, true, all), Doing::Standing);
        assert_eq!(next(None, false, None, false, all), Doing::Still);
        // A moment its kind has no clip for is none; nor is standing one.
        assert_eq!(next(Some(MOVES), false, None, true, all), Doing::Standing);
        assert_eq!(next(Some(STANDS), false, None, false, all), Doing::Still);
        // A kind with no `stands` clip holds still between moments.
        let no_idle = |m: &str| m == ARRIVES;
        assert_eq!(next(None, false, None, true, no_idle), Doing::Still);
    }

    #[test]
    fn a_piece_holding_a_moment_goes_round_in_it_after_one_given_once_whatever_it_is_told() {
        let all = |m: &str| [STANDS, OFFERS, OFFERED].contains(&m);
        assert_eq!(
            next(Some(OFFERS), false, Some(OFFERED), true, all),
            Doing::Once(OFFERS.into()),
            "kneels first"
        );
        assert_eq!(
            next(None, true, Some(OFFERED), true, all),
            Doing::Once(String::new()),
            "and goes on kneeling"
        );
        for stand in [true, false] {
            assert_eq!(
                next(None, false, Some(OFFERED), stand, all),
                Doing::Holding(OFFERED.into()),
                "then holds, told to stand or not"
            );
        }
        // A kind with no clip for it stands as it would.
        let plain = |m: &str| m == STANDS;
        assert_eq!(
            next(None, false, Some(OFFERED), true, plain),
            Doing::Standing
        );
    }

    #[test]
    fn a_move_plays_moves_a_placement_arrives_and_an_action_plays_on_its_piece_or_its_seats() {
        let board = [
            OnBoard {
                cell: "ocean",
                kind: "cthulhu",
                color: "green",
                layer: 0,
            },
            OnBoard {
                cell: "ocean",
                kind: "cultist",
                color: "green",
                layer: 1,
            },
            OnBoard {
                cell: "arctic",
                kind: "cultist",
                color: "green",
                layer: 0,
            },
            OnBoard {
                cell: "arctic",
                kind: "cultist",
                color: "red",
                layer: 1,
            },
            OnBoard {
                cell: "europe",
                kind: "cthulhu",
                color: "red",
                layer: 0,
            },
            // A crowd: three alike, the last put there the last in the position's list.
            OnBoard {
                cell: "field",
                kind: "pawn",
                color: "red",
                layer: 2,
            },
            OnBoard {
                cell: "field",
                kind: "pawn",
                color: "red",
                layer: 0,
            },
            OnBoard {
                cell: "field",
                kind: "pawn",
                color: "red",
                layer: 1,
            },
        ];
        // Every kind has the client's own moments; Cthulhu has a `devour` as well.
        let has = |i: usize, m: &str| {
            OWN_MOMENTS.contains(&m) || (m == "devour" && board[i].kind == "cthulhu")
        };
        let played = |action: &str, piece: &str, color: &str, from: &str, to: &str| Played {
            action: action.into(),
            piece: piece.into(),
            color: color.into(),
            from: from.into(),
            to: to.into(),
            ..Default::default()
        };
        let m = |p: &Played| moments(p, &board, has);
        // A move: the piece where it went, of its kind and color.
        assert_eq!(
            m(&played("go", "cultist", "green", "ocean", "arctic")),
            [(2, MOVES.to_string())]
        );
        // A placement: it arrives.
        assert_eq!(
            m(&played("place", "cultist", "red", "", "arctic")),
            [(3, ARRIVES.to_string())]
        );
        // Of several alike where it went, only the one it put there: the last.
        assert_eq!(
            m(&played("place", "pawn", "red", "", "field")),
            [(5, ARRIVES.to_string())]
        );
        assert_eq!(
            m(&played("move", "pawn", "red", "arctic", "field")),
            [(5, MOVES.to_string())]
        );
        // An action a look names, on the piece it names...
        assert_eq!(
            m(&played("devour", "cthulhu", "green", "", "ocean")),
            [(0, "devour".to_string())]
        );
        // ...or, naming none, on each of the acting seat's pieces that has the clip.
        assert_eq!(
            m(&played("devour", "", "red", "", "")),
            [(4, "devour".to_string())]
        );
        // An action no piece has a clip for is a move as any other.
        assert_eq!(
            m(&played("summon", "cultist", "green", "", "ocean")),
            [(1, ARRIVES.to_string())]
        );
        // One of the client's own names is never an action's.
        let own = |i: usize, m: &str| m == ARRIVES && i == 0;
        assert_eq!(
            moments(&played(ARRIVES, "", "green", "", ""), &board, own),
            []
        );
        // Nothing said: nothing plays.
        assert_eq!(m(&Played::default()), []);
    }

    #[test]
    fn the_nearest_pieces_that_may_stand_do_and_none_while_still() {
        let mut pieces: Vec<Option<f32>> = (0..30).map(|i| Some(30.0 - i as f32)).collect();
        pieces[29] = None; // the nearest, but a ghost
        let stands = who_stands(&pieces, false);
        assert_eq!(stands.iter().filter(|s| **s).count(), MOST_STANDING);
        assert!(!stands[29]);
        assert!(stands[28] && stands[5], "the nearest who may");
        assert!(!stands[4] && !stands[0], "the farthest hold still");
        assert!(who_stands(&pieces, true).iter().all(|s| !s));
        assert_eq!(who_stands(&[Some(1.0), None], false), [true, false]);
    }

    /// A model with a skeleton whose look names no clips is still registered: drawn without its
    /// skin it would fail the GPU's checks.
    #[test]
    fn a_model_with_a_skin_is_registered_without_clips_and_a_plain_one_never() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<SkinnedMeshInverseBindposes>();
        let (a, b) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            (
                meshes.add(Mesh::from(Cuboid::default())),
                meshes.add(Mesh::from(Cuboid::default())),
            )
        };
        let server = app.world().resource::<AssetServer>().clone();
        let mut rigs = Rigs::default();
        rigs.register(&server, assets::RIGGED_PAWN, &a, &[], &BTreeMap::new());
        rigs.register(&server, "models/chess/pawn.glb", &b, &[], &BTreeMap::new());
        assert!(rigs.of.contains_key(&a.id()));
        assert!(!rigs.of.contains_key(&b.id()));
        assert!(!rigs.has_moment(a.id(), STANDS));
    }

    /// A model's part that was let go and loaded again is another asset, while its first is still
    /// the same: it is dressed as the one before it was, on a piece and by itself.
    #[test]
    fn a_part_loaded_again_is_still_its_kinds() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins(RigPlugin);
        let [first, before, again] = std::array::from_fn(|_| {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            meshes.add(Mesh::from(Cuboid::default()))
        });
        let clips = BTreeMap::from([(STANDS.to_string(), "idle".to_string())]);
        for part in [&before, &again] {
            app.world_mut()
                .resource_scope(|world, mut rigs: Mut<Rigs>| {
                    let server = world.resource::<AssetServer>();
                    let parts = std::slice::from_ref(part);
                    rigs.register(server, assets::RIGGED_PAWN, &first, parts, &clips);
                });
            app.update();
        }
        let world = app.world_mut();
        assert!(world.resource::<Rigs>().is_skinned(again.id()));
        let piece = world.spawn(Mesh3d(first)).id();
        let with_it = world.spawn((Mesh3d(again.clone()), ChildOf(piece))).id();
        let loose = world.spawn(Mesh3d(again.clone())).id();
        app.update();
        let later = (app.world_mut())
            .spawn((Mesh3d(again), ChildOf(piece)))
            .id();
        app.update();
        let joints = |e| app.world().get::<SkinnedMesh>(e).map(|s| s.joints.clone());
        assert!(joints(piece).is_some() && joints(loose).is_some());
        assert_eq!(joints(with_it), joints(piece));
        assert_eq!(joints(later), joints(piece));
    }

    #[test]
    fn a_pieces_clips_must_be_its_models_animations_on_a_skeleton_within_the_limits() {
        let clips = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(m, c)| (m.to_string(), c.to_string()))
                .collect()
        };
        let good = clips(&[(STANDS, "idle"), (ARRIVES, "arrive"), ("devour", "spin")]);
        assert!(clip_problems(assets::RIGGED_PAWN, &good, false).is_empty());
        assert!(clip_problems("models/chess/pawn.glb", &BTreeMap::new(), false).is_empty());
        let none = clip_problems(assets::RIGGED_PAWN, &clips(&[(MOVES, "walk")]), false);
        assert!(
            none.iter().any(|p| p.contains("no animation walk")),
            "{none:?}"
        );
        let plain = clip_problems("models/chess/pawn.glb", &good, false);
        assert!(plain.iter().any(|p| p.contains("no skeleton")), "{plain:?}");
        let die = clip_problems(assets::RIGGED_PAWN, &good, true);
        assert!(
            die.iter().any(|p| p.starts_with("clips and a die")),
            "{die:?}"
        );
        // A piece of two sides may have clips (#177).
        let sided = clips(&[(STANDS, "idle"), (TURNS, "turns")]);
        assert!(clip_problems(assets::RIGGED_DISC, &sided, false).is_empty());
    }

    /// The pawn dressed in a headless app: its joints under it in the file's order and rest
    /// pose, aimed at as the file's animations aim them, its skin, and its player.
    #[test]
    fn a_rigged_piece_is_dressed_with_its_skeleton_and_a_plain_one_is_not() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins(RigPlugin);
        let (rigged, plain, part) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            (
                meshes.add(Mesh::from(Cuboid::default())),
                meshes.add(Mesh::from(Cuboid::default())),
                meshes.add(Mesh::from(Cuboid::default())),
            )
        };
        let looks = [(STANDS, "idle"), (ARRIVES, "arrive")]
            .iter()
            .map(|(m, c)| (m.to_string(), c.to_string()))
            .collect();
        app.world_mut()
            .resource_scope(|world, mut rigs: Mut<Rigs>| {
                let server = world.resource::<AssetServer>();
                rigs.register(
                    server,
                    assets::RIGGED_PAWN,
                    &rigged,
                    std::slice::from_ref(&part),
                    &looks,
                );
            });
        app.update();
        let piece = app
            .world_mut()
            .spawn((Mesh3d(rigged.clone()), Stand(true)))
            .id();
        let bare = app.world_mut().spawn(Mesh3d(plain)).id();
        // A part on the piece, and one drawn loose (as a rehearsal lays parts side by side).
        let on_piece = app
            .world_mut()
            .spawn((Mesh3d(part.clone()), ChildOf(piece)))
            .id();
        let loose = app.world_mut().spawn(Mesh3d(part.clone())).id();
        app.update();
        let world = app.world();
        assert!(world.get::<Dressed>(bare).is_none());
        assert!(world.get::<SkinnedMesh>(bare).is_none());
        let skinned = world.get::<SkinnedMesh>(piece).expect("skinned");
        let names: Vec<String> = skinned
            .joints
            .iter()
            .map(|j| world.get::<Name>(*j).unwrap().to_string())
            .collect();
        assert_eq!(names, ["root", "body", "head"]);
        let skin = assets::model_skin(assets::RIGGED_PAWN).unwrap();
        for (entity, joint) in skinned.joints.iter().zip(&skin.joints) {
            assert_eq!(world.get::<Transform>(*entity), Some(&joint.rest));
            assert_eq!(
                world.get::<AnimationTargetId>(*entity),
                Some(&joint_target(joint))
            );
            assert_eq!(world.get::<AnimatedBy>(*entity).map(|a| a.0), Some(piece));
        }
        // In the file's hierarchy: the root under the piece, each other under its parent.
        assert_eq!(
            world.get::<ChildOf>(skinned.joints[0]).map(ChildOf::parent),
            Some(piece)
        );
        assert_eq!(
            world.get::<ChildOf>(skinned.joints[2]).map(ChildOf::parent),
            Some(skinned.joints[1])
        );
        assert!(world.get::<AnimationPlayer>(piece).is_some());
        // The part on the piece shares its skeleton; the loose one has one of its own, at rest
        // and played by nothing.
        assert_eq!(
            world.get::<SkinnedMesh>(on_piece).map(|s| &s.joints),
            Some(&skinned.joints)
        );
        let own = world
            .get::<SkinnedMesh>(loose)
            .expect("a loose part is skinned");
        assert_eq!(own.joints.len(), 3);
        assert_eq!(
            world.get::<ChildOf>(own.joints[0]).map(ChildOf::parent),
            Some(loose)
        );
        assert!(world.get::<AnimatedBy>(own.joints[0]).is_none());
        let rigs = world.resource::<Rigs>();
        assert!(rigs.has_moment(rigged.id(), ARRIVES));
        assert!(!rigs.has_moment(rigged.id(), MOVES));

        // What it plays goes through its transitions, each clip faded into from the last: it
        // stands, as told; given a moment, it plays it; a piece told to hold still plays its
        // rest pose.
        let graph = rigs.of[&rigged.id()].graph.as_ref().expect("its graph");
        let (stands, arrives, rest) = (graph.nodes[STANDS], graph.nodes[ARRIVES], graph.rest);
        let main = |app: &App, e: Entity| {
            app.world()
                .get::<AnimationTransitions>(e)
                .and_then(AnimationTransitions::get_main_animation)
        };
        assert_eq!(main(&app, piece), Some(stands));
        app.world_mut()
            .entity_mut(piece)
            .insert(Play(ARRIVES.into()));
        let still = app
            .world_mut()
            .spawn((Mesh3d(rigged.clone()), Stand(false)))
            .id();
        app.update();
        assert_eq!(main(&app, piece), Some(arrives));
        let player = app.world().get::<AnimationPlayer>(piece).expect("a player");
        assert!(
            player.is_playing_animation(stands),
            "standing fades out under the moment rather than stopping at once"
        );
        assert!(
            app.world().get::<Play>(piece).is_none(),
            "taken off as it starts"
        );
        assert_eq!(main(&app, still), Some(rest));
    }

    /// Where each piece of a kind starts in its standing clip: the first at the clip's start,
    /// each next one a step of the golden ratio further round, always short of its end, and no
    /// two of a run close to each other.
    #[test]
    fn pieces_of_a_kind_start_apart_round_the_clip() {
        assert_eq!(phase(0), 0.0);
        for (nth, share) in [(1, 0.618_034), (2, 0.236_068), (3, 0.854_102)] {
            assert!((phase(nth) - share).abs() < 1e-6, "{nth}: {}", phase(nth));
        }
        let apart = |a: f32, b: f32| ((a - b).abs()).min(1.0 - (a - b).abs());
        for (many, least) in [(5, 1.0 / 7.0), (MOST_STANDING as u32, 1.0 / 50.0)] {
            for a in 0..many {
                for b in 0..a {
                    let gap = apart(phase(a), phase(b));
                    assert!(gap > least, "{a} and {b} of {many}: {gap}");
                }
            }
        }
        // However many have been dressed: a share of the clip, short of the whole.
        for nth in [u32::MAX, u32::MAX / 2, 1 << 31, 0x9E37_79B9] {
            assert!((0.0..1.0).contains(&phase(nth)), "{nth}: {}", phase(nth));
        }
    }

    /// Pieces of one kind told to stand are each moved to their own place in the clip once it
    /// is read, and a piece comes back to its own after holding still; the first of a kind to
    /// stand, and so a piece of another kind, starts where the clip does.
    #[test]
    fn standing_pieces_of_a_kind_are_each_at_their_own_place_in_the_clip() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins(RigPlugin);
        let (kind, other) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            (
                meshes.add(Mesh::from(Cuboid::default())),
                meshes.add(Mesh::from(Cuboid::default())),
            )
        };
        let looks = [(STANDS.to_string(), "idle".to_string())].into();
        // The standing clip of each kind: a handle with nothing behind it yet, as a file's is
        // until it is read.
        let idle = app
            .world()
            .resource::<Assets<AnimationClip>>()
            .reserve_handle();
        app.world_mut()
            .resource_scope(|world, mut rigs: Mut<Rigs>| {
                let server = world.resource::<AssetServer>();
                for mesh in [&kind, &other] {
                    rigs.register(server, assets::RIGGED_PAWN, mesh, &[], &looks);
                    rigs.of.get_mut(&mesh.id()).expect("registered").clips =
                        vec![(STANDS.to_string(), idle.clone())];
                }
            });
        app.update();
        // One of the kind that never stands (a ghost, a part laid loose) comes first: it takes
        // no place in the count.
        let never = app.world_mut().spawn(Mesh3d(kind.clone())).id();
        let pieces: Vec<Entity> = (0..3)
            .map(|_| {
                app.world_mut()
                    .spawn((Mesh3d(kind.clone()), Stand(true)))
                    .id()
            })
            .collect();
        let alone = app.world_mut().spawn((Mesh3d(other), Stand(true))).id();
        app.update();
        let stands = app.world().resource::<Rigs>().of[&kind.id()]
            .graph
            .as_ref()
            .expect("its graph")
            .nodes[STANDS];
        let at = |app: &App, e: Entity| {
            app.world()
                .get::<AnimationPlayer>(e)
                .and_then(|p| p.animation(stands))
                .map(bevy::animation::ActiveAnimation::seek_time)
        };
        // Not read yet: each stands, at the start.
        for piece in &pieces {
            assert_eq!(at(&app, *piece), Some(0.0));
        }
        let mut clip = AnimationClip::default();
        clip.set_duration(4.0);
        app.world_mut()
            .resource_mut::<Assets<AnimationClip>>()
            .insert(idle.id(), clip)
            .expect("the clip is read");
        app.update();
        let places: Vec<f32> = pieces.iter().map(|p| at(&app, *p).unwrap()).collect();
        assert_eq!(places, [0.0, 4.0 * phase(1), 4.0 * phase(2)]);
        assert!((places[1] - 2.472).abs() < 1e-3 && (places[2] - 0.944).abs() < 1e-3);
        assert_eq!(at(&app, alone), Some(0.0), "the first of its own kind");
        assert_eq!(at(&app, never), None, "it holds still");
        // Moved once: where it has got to since is left alone.
        app.world_mut()
            .get_mut::<AnimationPlayer>(pieces[1])
            .unwrap()
            .animation_mut(stands)
            .unwrap()
            .set_seek_time(3.0);
        app.update();
        assert_eq!(at(&app, pieces[1]), Some(3.0));
        // Held still and told to stand again: back at its own place, not the clip's start.
        app.world_mut().entity_mut(pieces[1]).insert(Stand(false));
        app.update();
        app.world_mut().entity_mut(pieces[1]).insert(Stand(true));
        app.update();
        assert_eq!(at(&app, pieces[1]), Some(4.0 * phase(1)));
        // A piece that stands later is the next of its kind.
        let late = app
            .world_mut()
            .spawn((Mesh3d(kind.clone()), Stand(true)))
            .id();
        app.update();
        assert_eq!(at(&app, late), Some(4.0 * phase(3)));
    }

    /// A piece plays a moment once and stands again; one whose moment is its last (`Final`) stays
    /// at the end of it, for as long as it is there.
    #[test]
    fn a_piece_stays_as_its_final_moment_leaves_it() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins(RigPlugin)
            .add_systems(PostUpdate, bevy::animation::advance_animations)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(100),
            ));
        let kind = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(Cuboid::default()));
        let (idle, falls) = {
            let mut clips = app.world_mut().resource_mut::<Assets<AnimationClip>>();
            let mut lasting = |secs| {
                let mut clip = AnimationClip::default();
                clip.set_duration(secs);
                clips.add(clip)
            };
            (lasting(4.0), lasting(0.5))
        };
        let looks = [(STANDS, "idle"), (TAKEN, "arrive")]
            .iter()
            .map(|(m, c)| (m.to_string(), c.to_string()))
            .collect();
        app.world_mut()
            .resource_scope(|world, mut rigs: Mut<Rigs>| {
                let server = world.resource::<AssetServer>();
                rigs.register(server, assets::RIGGED_PAWN, &kind, &[], &looks);
                rigs.of.get_mut(&kind.id()).expect("registered").clips = vec![
                    (STANDS.to_string(), idle.clone()),
                    (TAKEN.to_string(), falls.clone()),
                ];
            });
        app.update();
        let [stays, gets_up] = [0; 2].map(|_| {
            app.world_mut()
                .spawn((Mesh3d(kind.clone()), Stand(true)))
                .id()
        });
        app.update();
        let nodes = app.world().resource::<Rigs>().of[&kind.id()]
            .graph
            .as_ref()
            .expect("its graph")
            .nodes
            .clone();
        let main = |app: &App, e: Entity| {
            app.world()
                .get::<AnimationTransitions>(e)
                .and_then(AnimationTransitions::get_main_animation)
        };
        app.world_mut()
            .entity_mut(stays)
            .insert((Play(TAKEN.into()), Final));
        app.world_mut()
            .entity_mut(gets_up)
            .insert(Play(TAKEN.into()));
        app.update();
        for piece in [stays, gets_up] {
            assert_eq!(main(&app, piece), Some(nodes[TAKEN]), "both fall");
        }
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(main(&app, gets_up), Some(nodes[STANDS]));
        assert_eq!(main(&app, stays), Some(nodes[TAKEN]));
        let player = app.world().get::<AnimationPlayer>(stays).expect("a player");
        let fall = player.animation(nodes[TAKEN]).expect("still held");
        assert!(fall.is_finished() && fall.seek_time() >= 0.5 && fall.weight() >= 1.0);
        // One ended before it is done leaves the piece standing; told to end another, it goes on.
        for (ended, does) in [(ARRIVES, TAKEN), (TAKEN, STANDS)] {
            app.world_mut()
                .entity_mut(gets_up)
                .insert(Play(TAKEN.into()));
            app.update();
            app.world_mut()
                .entity_mut(gets_up)
                .insert(Ends(ended.into()));
            app.update();
            assert_eq!(main(&app, gets_up), Some(nodes[does]));
            assert!(app.world().get::<Ends>(gets_up).is_none());
        }
    }

    /// A piece that has come to its rest pose has nothing played on it and no joint written, and is
    /// still where the pose has it; told to stand it fades out of the pose, as ever, and settles again.
    #[test]
    fn a_piece_at_rest_has_no_joint_written_and_fades_out_of_its_rest() {
        #[derive(Resource, Default)]
        struct Written(usize);
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            bevy::animation::AnimationPlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<SkinnedMeshInverseBindposes>()
        .add_plugins(RigPlugin)
        .init_resource::<Written>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(40),
        ))
        .add_systems(
            Last,
            |mut written: ResMut<Written>,
             joints: Query<(), (Changed<Transform>, With<AnimationTargetId>)>| {
                written.0 = joints.iter().count();
            },
        );
        let kind = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(Cuboid::default()));
        // Standing, its first joint is a metre above where it rests.
        let skin = assets::model_skin(assets::RIGGED_PAWN).expect("a skin");
        let rests = skin.joints[0].rest.translation;
        let idle = {
            let up = AnimatableKeyframeCurve::new([(0.0, rests + Vec3::Y), (4.0, rests + Vec3::Y)]);
            let mut clip = AnimationClip::default();
            clip.add_curve_to_target(
                joint_target(&skin.joints[0]),
                AnimatableCurve::new(
                    animated_field!(Transform::translation),
                    up.expect("two keys"),
                ),
            );
            app.world_mut()
                .resource_mut::<Assets<AnimationClip>>()
                .add(clip)
        };
        app.world_mut()
            .resource_scope(|world, mut rigs: Mut<Rigs>| {
                let server = world.resource::<AssetServer>();
                let looks = [(STANDS.to_string(), "idle".to_string())].into();
                rigs.register(server, assets::RIGGED_PAWN, &kind, &[], &looks);
                rigs.of.get_mut(&kind.id()).expect("registered").clips =
                    vec![(STANDS.to_string(), idle)];
            });
        app.update();
        let piece = app.world_mut().spawn((Mesh3d(kind), Stand(true))).id();
        let height = |app: &App| {
            let joint = app
                .world()
                .get::<SkinnedMesh>(piece)
                .expect("a skin")
                .joints[0];
            app.world().get::<Transform>(joint).unwrap().translation.y - rests.y
        };
        let after = |app: &mut App, stands: Option<bool>, frames: usize| {
            if let Some(stands) = stands {
                app.world_mut().entity_mut(piece).insert(Stand(stands));
            }
            for _ in 0..frames {
                app.update();
            }
        };
        after(&mut app, None, 10);
        assert!((height(&app) - 1.0).abs() < 1e-4, "it stands");
        assert!(app.world().resource::<Written>().0 > 0);
        for _ in 0..2 {
            after(&mut app, Some(false), 3);
            let fading = height(&app);
            assert!(fading > 0.05 && fading < 0.95, "on its way down: {fading}");
            after(&mut app, None, 10);
            assert!(height(&app).abs() < 1e-5, "at rest");
            assert_eq!(app.world().resource::<Written>().0, 0, "none written");
            after(&mut app, Some(true), 3);
            let fading = height(&app);
            assert!(fading > 0.05 && fading < 0.95, "on its way up: {fading}");
            after(&mut app, None, 10);
            assert!((height(&app) - 1.0).abs() < 1e-4, "it stands again");
        }
    }

    /// The rest pose's clip holds each joint of the skeleton where it rests, aimed at as the
    /// file's own clips aim it.
    #[test]
    fn the_rest_pose_is_a_clip_holding_every_joint_where_it_rests() {
        let skin = assets::model_skin(assets::RIGGED_PAWN).expect("a skin");
        let clip = rest_clip(&skin);
        assert_eq!(clip.duration(), 1.0);
        for joint in &skin.joints {
            let curves = clip
                .curves_for_target(joint_target(joint))
                .unwrap_or_else(|| panic!("{} is not held", joint.name));
            assert_eq!(curves.len(), 3, "its translation, rotation and scale");
        }
        assert_eq!(clip.curves().len(), skin.joints.len());
    }

    /// The skins drawn changed in a frame, as the renderer's extraction sees them.
    #[derive(Resource, Default)]
    struct SeenChanged(Vec<Entity>);

    fn see_changed(mut seen: ResMut<SeenChanged>, skins: Query<Entity, Changed<SkinnedMesh>>) {
        seen.0 = skins.iter().collect();
    }

    /// A skin whose binding matrices change (as Bevy says they do, many times over, while the
    /// models load) is marked changed in the same frame, so the mesh drawn with it is
    /// sent to the graphics card again with its joints' new place: Bevy moves the skin's joints
    /// then, but sends a mesh standing still only when its `SkinnedMesh` changes, and it was
    /// drawn with another skin's joints, long streaks across the table. Another model's skin
    /// is left alone.
    #[test]
    fn a_skin_whose_binding_matrices_change_is_sent_again_with_its_mesh() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins(RigPlugin)
            .init_resource::<SeenChanged>()
            .add_systems(Last, see_changed);
        let (binds, others) = {
            let mut all = app
                .world_mut()
                .resource_mut::<Assets<SkinnedMeshInverseBindposes>>();
            (
                all.add(SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY])),
                all.add(SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY])),
            )
        };
        let joint = app.world_mut().spawn(Transform::default()).id();
        let skin = |binds: &Handle<SkinnedMeshInverseBindposes>| SkinnedMesh {
            inverse_bindposes: binds.clone(),
            joints: vec![joint],
        };
        let piece = app.world_mut().spawn(skin(&binds)).id();
        // A line round it, sharing its skin, and a piece of another model.
        let shell = app.world_mut().spawn(skin(&binds)).id();
        let other = app.world_mut().spawn(skin(&others)).id();
        app.update();
        app.update();
        assert!(
            app.world().resource::<SeenChanged>().0.is_empty(),
            "nothing changes while nothing is loaded"
        );
        // The asset is replaced, as Bevy replaces it while the models load.
        if let Some(mut again) = app
            .world_mut()
            .resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
            .get_mut(&binds)
        {
            *again = SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY]);
        }
        app.update();
        let mut seen = app.world().resource::<SeenChanged>().0.clone();
        seen.sort();
        let mut both = vec![piece, shell];
        both.sort();
        assert_eq!(seen, both, "every skin bound by it, and no other");
        assert!(!seen.contains(&other));
        app.update();
        assert!(app.world().resource::<SeenChanged>().0.is_empty());
    }
}
