//! A piece that another's power sent where it went has stars wheel round its head for a moment, in a ring
//! of light, so that it is seen who moved it. A game's view lists the pieces its last selection did that
//! to (`ext.view.dazed`, [`Sent`]), and its look says that they are shown so, in what paint and with what
//! sound (`[dazed]`, format 84). Nothing here names a game.
//!
//! The ring comes as the piece has landed (`travel.rs`), stays over it wherever it stands, and is gone
//! after [`LENGTH`], or as the piece leaves the board. It is made as the piece sets out, too small to see:
//! what is drawn for the first time is black for as long as the graphics driver takes to make ready for it. The next move waits for the first of it
//! ([`HOLDS`]). A player who has turned the pieces' motion off sees none of it.
//!
//! The stars are meshes, each on its way round and turning about itself; the ring of light, with the tail
//! each star draws after it and the sparks between them, is one flat sheet (`daze/whirl.wesl`). Nothing in
//! it flashes. [`sent`], [`Ring::at`] and [`star`] have no systems in them.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use crate::appearance::{Appearances, DazedLook};
use crate::board::PieceAt;
use crate::hand::Rest;
use crate::loading::{Rehearse, Stage, speck};
use crate::net::api::Position;
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::sea::{Shared, linear, smooth};
use crate::sounds::Own;
use crate::table::Tick;
use crate::travel::Traveller;
use crate::umbra::scene_material;

const WHIRL_SHADER: &str = "shaders/daze_whirl.wesl";

/// How long the ring takes to come, when it starts to go, and how long it is there; and how long the next
/// move waits for it.
const COMES: f32 = 0.30;
const GOES: f32 = 2.7;
pub const LENGTH: f32 = 3.2;
pub const HOLDS: f32 = 1.7;
/// How many stars there are, and how often they go round in a second.
pub const STARS: usize = 5;
const TURNS: f32 = 0.62;
/// The ring's paint, where the look gives none.
const BLUE: [f32; 3] = [0.30, 0.62, 1.0];

/// A piece the last selection sent where it is by another's power: its kind and color, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Sent {
    pub piece: String,
    pub color: String,
    pub at: String,
}

/// Those a position says were.
pub fn sent(position: &Position) -> Vec<Sent> {
    serde_json::from_value(position.ext["view"]["dazed"].clone()).unwrap_or_default()
}

/// How large and how strong the ring is at a moment, and how far round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub grown: f32,
    pub bright: f32,
    pub turned: f32,
    /// How it leans, as a plate spun on a table does.
    pub lean: Quat,
}

impl Ring {
    pub fn at(secs: f32) -> Ring {
        // A little too large as it comes, and drawn in as it goes.
        let comes = (secs / COMES).clamp(0.0, 1.0);
        let over = 1.0 + 0.28 * (comes * PI).sin() * (1.0 - comes);
        let goes = smooth(GOES, LENGTH, secs);
        let round = TAU * 0.42 * secs;
        Ring {
            grown: smooth(0.0, COMES, secs) * over * (1.0 - 0.55 * goes),
            bright: smooth(0.0, COMES, secs) * (1.0 - goes),
            turned: TAU * TURNS * secs,
            lean: Quat::from_euler(EulerRot::XZY, 0.20 * round.cos(), 0.20 * round.sin(), 0.0),
        }
    }

    /// Where one of the stars is on a ring 1 across from its middle, how it is turned and how large.
    pub fn star(&self, nth: usize, secs: f32) -> Transform {
        let own = nth as f32 / STARS as f32;
        let round = TAU * own - self.turned;
        let bob = 0.10 * (TAU * (1.3 * secs + own)).sin();
        Transform {
            translation: self.lean * Vec3::new(round.cos(), bob, round.sin()),
            rotation: Quat::from_rotation_y(-round + 5.0 * secs)
                * Quat::from_rotation_z(2.2 * secs + TAU * own),
            scale: Vec3::splat(
                0.40 * (0.88 + 0.12 * (TAU * (0.9 * secs + 0.37 * nth as f32)).sin()),
            ),
        }
    }
}

/// A star of five points, 1 from its middle to a point, thick in the middle and thin at its edge.
pub fn star() -> Mesh {
    let rim: Vec<Vec3> = (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 1.0 } else { 0.47 };
            let a = PI / 2.0 + TAU * i as f32 / 10.0;
            Vec3::new(r * a.cos(), r * a.sin(), 0.0)
        })
        .collect();
    let (mut at, mut up) = (Vec::new(), Vec::new());
    for side in [1.0f32, -1.0] {
        let top = Vec3::Z * 0.30 * side;
        for (i, a) in rim.iter().enumerate() {
            let b = rim[(i + 1) % rim.len()];
            let face = if side > 0.0 {
                [top, *a, b]
            } else {
                [top, b, *a]
            };
            let n = (face[1] - face[0]).cross(face[2] - face[0]).normalize();
            for p in face {
                at.push(p.to_array());
                up.push(n.to_array());
            }
        }
    }
    let indices = (0..at.len() as u32).collect();
    let uvs = vec![[0.0, 0.0]; at.len()];
    sheet(at, up, uvs, indices)
}

fn sheet(at: Vec<[f32; 3]>, up: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// What the ring's sheet is told.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Whirl {
    /// How far round it is (radians), the clock in seconds, how strong it is, and how many stars there are.
    pub now: Vec4,
    /// Its paint, linear.
    pub paint: Vec4,
}

scene_material!(
    /// The ring of light's.
    WhirlMaterial,
    whirl: Whirl,
    false,
    WHIRL_SHADER,
    6.0,
    None,
    false
);

/// How far out the ring's sheet goes, against how far out the stars are.
const SHEET: f32 = 1.5;

/// The ring over a piece: whose, where over the piece's foot its middle is and how far out the stars are
/// (metres), and how long it has been there: none while the piece is on its way.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Dazed {
    pub piece: Entity,
    pub over: Vec3,
    pub wide: f32,
    pub secs: Option<f32>,
}

#[derive(Component, Debug, Clone, Copy, PartialEq)]
enum Part {
    Star(usize),
    Whirl,
}

/// Pieces of the move shown last whose ring is still to come: which move that is (none yet of a game only
/// just opened), and which they are.
#[derive(Default)]
struct Waiting {
    of: Option<(String, Option<Tick>)>,
    left: Vec<Sent>,
}

/// Where the ring is over a piece standing there with a model so large (the top corner of its box, in the
/// piece's own metres), and how far out the stars are.
///
/// Round the top of the head, and wider than it: seen from above, as a table is, the near side of a ring
/// round a neck is down at the feet. A small piece's is large for it, so that it is seen from across the
/// table.
fn round_its_head(stands: &Transform, high: Vec3) -> (Vec3, f32) {
    let tall = high.y * stands.scale.y;
    let wide = (0.40 * tall).clamp(0.0095, 0.022);
    (Vec3::Y * 0.96 * tall, wide)
}

/// Makes a ring for each piece the move shown says was sent.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn come(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    graphics: Option<Res<crate::graphics::Graphics>>,
    pieces: Query<(
        Entity,
        &PieceAt,
        &Transform,
        Option<&Rest>,
        &SimplifiedMesh,
        &ChildOf,
    )>,
    rings: Query<&Dazed>,
    (mut meshes, mut plain, mut whirls): (
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        Option<ResMut<Assets<WhirlMaterial>>>,
    ),
    shared: Option<Res<Shared>>,
    mut waiting: Local<Waiting>,
) {
    let Some(table) = watch.table.as_ref() else {
        *waiting = Waiting::default();
        return;
    };
    let of = (table.room_code.clone(), table.tick());
    if waiting.of.as_ref() != Some(&of) {
        // Not of a move made before the game was opened, nor of an earlier position looked at.
        let opened = waiting.of.as_ref().is_none_or(|(room, _)| *room != of.0);
        waiting.of = Some(of);
        waiting.left = if opened || table.again.is_some() {
            Vec::new()
        } else {
            sent(&table.state.state)
        };
    }
    if waiting.left.is_empty() {
        return;
    }
    let look = appearances
        .as_ref()
        .and_then(|a| a.for_game(&table.info.id))
        .and_then(|l| l.dazed.as_ref())
        .filter(|_| !graphics.is_some_and(|g| g.still_pieces));
    let Some(look) = look else {
        waiting.left.clear();
        return;
    };
    let mut taken: Vec<Entity> = rings.iter().map(|r| r.piece).collect();
    let mut left = Vec::new();
    for one in waiting.left.drain(..) {
        // Of several alike, the one laid last: it came.
        let found = pieces
            .iter()
            .filter(|(entity, at, ..)| {
                at.cell == one.at
                    && at.piece.piece == one.piece
                    && at.piece.color == one.color
                    && !taken.contains(entity)
            })
            .max_by_key(|(_, at, ..)| at.layer);
        let Some((piece, _, at, rest, hit, parent)) = found else {
            left.push(one);
            continue;
        };
        let bounds = meshes.get(&hit.0).and_then(|m| {
            use bevy::camera::primitives::MeshAabb;
            m.get_aabb()
        });
        let Some(bounds) = bounds else {
            left.push(one);
            continue;
        };
        taken.push(piece);
        let stands = rest.map_or(*at, |r| r.0);
        let (over, wide) = round_its_head(&stands, bounds.max().into());
        let ring = commands
            .spawn((
                Name::new(format!("Stars round {}'s head", one.piece)),
                Dazed {
                    piece,
                    over,
                    wide,
                    secs: None,
                },
                Transform::from_translation(stands.translation + over).with_scale(Vec3::ZERO),
                Visibility::default(),
                crate::map_zoom::GoesWith(piece),
                ChildOf(parent.parent()),
            ))
            .id();
        let makers = (&mut *meshes, &mut *plain, whirls.as_deref_mut());
        lay_out(&mut commands, ring, look, makers, shared.as_deref());
    }
    waiting.left = left;
}

/// Puts the stars of a ring, and its light, under it.
fn lay_out(
    commands: &mut Commands,
    ring: Entity,
    look: &DazedLook,
    (meshes, plain, whirls): (
        &mut Assets<Mesh>,
        &mut Assets<StandardMaterial>,
        Option<&mut Assets<WhirlMaterial>>,
    ),
    shared: Option<&Shared>,
) {
    let paint = linear(look.paint.unwrap_or(BLUE));
    let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
    let shape = meshes.add(star());
    // Past white in its own paint, so that it blooms. It hides what is behind it, but is drawn with what
    // is seen through: what is solid is black for the first frames it is ever drawn in, where a piece
    // is there too soon for the driver to have made ready.
    let light = plain.add(StandardMaterial {
        base_color: LinearRgba::from_vec4((paint * 2.6 + Vec3::splat(0.55)).extend(1.0)).into(),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    for nth in 0..STARS {
        commands.spawn((
            Name::new("A star"),
            Part::Star(nth),
            Mesh3d(shape.clone()),
            MeshMaterial3d(light.clone()),
            Transform::default(),
            unseen.clone(),
            ChildOf(ring),
        ));
    }
    if let (Some(shared), Some(whirls)) = (shared, whirls) {
        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0f32, 1.0]];
        commands.spawn((
            Name::new("The ring of light"),
            Part::Whirl,
            Mesh3d(meshes.add(sheet(
                corners.map(|[x, z]| [x * SHEET, 0.0, z * SHEET]).into(),
                vec![[0.0, 1.0, 0.0]; 4],
                corners.map(|c| c.map(|v| v * SHEET)).into(),
                vec![0, 2, 1, 0, 3, 2],
            ))),
            MeshMaterial3d(whirls.add(WhirlMaterial {
                whirl: Whirl {
                    now: Vec4::new(0.0, 0.0, 0.0, STARS as f32),
                    paint: paint.extend(0.0),
                },
                noise: shared.noise.clone(),
            })),
            Transform::default(),
            unseen,
            ChildOf(ring),
        ));
    }
}

/// Lays one out behind the loading screen, for its shaders (`loading.rs`): over no piece.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn rehearse(
    mut commands: Commands,
    stage: Stage,
    (mut meshes, mut plain, mut whirls): (
        ResMut<Assets<Mesh>>,
        ResMut<Assets<StandardMaterial>>,
        Option<ResMut<Assets<WhirlMaterial>>>,
    ),
    shared: Option<Res<Shared>>,
) {
    if let Some(look) = stage.look().and_then(|l| l.dazed.as_ref()) {
        let ring = speck(&mut commands);
        let makers = (&mut *meshes, &mut *plain, whirls.as_deref_mut());
        lay_out(&mut commands, ring, look, makers, shared.as_deref());
    }
}

/// Has each ring come once its piece has landed, with its sound; goes on with it over the piece, has the
/// next move wait for the first of it, and takes it away once it is over, or its piece is gone.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn wheel(
    mut commands: Commands,
    time: Res<Time>,
    pace: Option<Res<MovePace>>,
    paced: Option<ResMut<Paced>>,
    (watch, appearances): (Res<WatchStatus>, Option<Res<Appearances>>),
    mut sounds: MessageWriter<Own>,
    carried: Query<(), With<Traveller>>,
    pieces: Query<
        (&Transform, Option<&Visibility>),
        (With<PieceAt>, Without<Dazed>, Without<Part>),
    >,
    mut rings: Query<(Entity, &mut Dazed, &mut Transform, &Children), Without<Part>>,
    mut parts: Query<
        (
            &Part,
            &mut Transform,
            Option<&MeshMaterial3d<WhirlMaterial>>,
        ),
        Without<Dazed>,
    >,
    mut whirls: Option<ResMut<Assets<WhirlMaterial>>>,
) {
    let mut left: f32 = 0.0;
    for (entity, mut ring, mut at, children) in &mut rings {
        let stands = pieces.get(ring.piece);
        let over = ring.secs.is_some_and(|secs| secs >= LENGTH);
        let (Ok((stands, seen)), false) = (stands, over) else {
            commands.entity(entity).despawn();
            continue;
        };
        match &mut ring.secs {
            Some(secs) => *secs += time.delta_secs(),
            None if carried.is_empty() && seen != Some(&Visibility::Hidden) => {
                ring.secs = Some(0.0);
                let look = appearances.as_ref().zip(watch.table.as_ref());
                let look = look.and_then(|(all, t)| all.for_game(&t.info.id)?.dazed.as_ref());
                if let Some(sound) = look.and_then(|l| l.sound.clone()) {
                    sounds.write(Own(sound));
                }
            }
            None => (),
        }
        let secs = ring.secs.unwrap_or_default();
        left = left.max(HOLDS - secs);
        let now = Ring::at(secs);
        *at = Transform::from_translation(stands.translation + ring.over)
            .with_scale(Vec3::splat(ring.wide * now.grown.max(1e-4)));
        for child in children.iter() {
            let Ok((part, mut t, whirl)) = parts.get_mut(child) else {
                continue;
            };
            match part {
                Part::Star(nth) => {
                    *t = now.star(*nth, secs);
                    t.scale *= now.bright.max(1e-3);
                }
                Part::Whirl => {
                    t.rotation = now.lean;
                    if let (Some(h), Some(all)) = (whirl, &mut whirls)
                        && let Some(mut m) = all.get_mut(&h.0)
                    {
                        m.whirl.now = Vec4::new(now.turned, secs, now.bright, STARS as f32);
                    }
                }
            }
        }
    }
    // Moves shown at once wait for nothing.
    if left > 0.0
        && pace.map_or(Pace::Normal, |p| p.0) != Pace::Off
        && let Some(mut paced) = paced
    {
        paced.hold(left);
    }
}

pub struct DazePlugin;

impl Plugin for DazePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(WHIRL_SHADER),
                include_bytes!("daze/whirl.wesl").as_slice(),
            );
        app.add_plugins((MaterialPlugin::<WhirlMaterial>::default(), DazeSystems));
    }
}

/// The ring's coming and going, without its light: what a test with no window adds.
pub struct DazeSystems;

impl Plugin for DazeSystems {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (come, wheel).chain().after(crate::hand::Hands))
            .add_systems(Rehearse, rehearse);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_position_says_which_pieces_were_sent() {
        let of = |view: serde_json::Value| {
            sent(&Position {
                ext: json!({ "view": view }),
                ..default()
            })
        };
        let rider = Sent {
            piece: "rider".into(),
            color: "red".into(),
            at: "ford".into(),
        };
        assert_eq!(
            of(json!({"dazed": [{"piece": "rider", "color": "red", "at": "ford"}]})),
            [rider]
        );
        assert!(of(json!({})).is_empty() && of(json!({"dazed": "none"})).is_empty());
    }

    #[test]
    fn the_ring_comes_turns_and_goes_and_nothing_in_it_flashes() {
        let moments = || (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0);
        let (first, last) = (Ring::at(0.0), Ring::at(LENGTH));
        assert_eq!((first.grown, first.bright, last.bright), (0.0, 0.0, 0.0));
        const { assert!(COMES < HOLDS && HOLDS < GOES && GOES < LENGTH) };
        for t in moments() {
            let (a, b) = (Ring::at(t), Ring::at(t + 0.01));
            assert!((a.bright - b.bright).abs() < 0.06, "{t}");
            assert!(b.turned > a.turned && a.grown < 1.3, "{t}");
            // The stars are on the ring, evenly round it.
            for nth in 0..STARS {
                let star = a.star(nth, t).translation;
                assert!((0.95..1.05).contains(&star.length()), "{star} at {t}");
                let next = a.star((nth + 1) % STARS, t).translation;
                assert!(star.distance(next) > 1.0, "{t}");
            }
        }
    }

    #[test]
    fn a_star_is_closed_and_faces_outward() {
        let mesh = star();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(at)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        assert_eq!(at.len(), 60);
        for t in at.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(Vec3::from_array);
            let n = (b - a).cross(c - a);
            assert!(n.dot(a + b + c) > 0.0, "{a} {b} {c}");
        }
    }

    #[test]
    fn it_wheels_round_the_head_whatever_the_piece_is_like() {
        let of = |tall: f32, scale: f32| {
            let stands = Transform::from_scale(Vec3::splat(scale));
            let (over, wide) = round_its_head(&stands, Vec3::new(0.01, tall, 0.01));
            assert!(over.x == 0.0 && over.z == 0.0);
            assert!((0.9..1.0).contains(&(over.y / (tall * scale))), "{over}");
            wide
        };
        assert!((of(0.08, 0.5) - 0.016).abs() < 1e-6);
        // A small one's is seen, and a giant's does not hide those beside it.
        assert!(of(0.01, 1.0) == 0.0095 && of(0.2, 1.0) == 0.022);
    }
}
