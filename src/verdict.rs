//! Whether a die that was thrown did it: once the dice of a stage that says so (`stages.rs`,
//! `Stage::passes`) lie still, a mark of light springs up over them, a green tick or a red cross, a ring
//! of the same light runs out from under them over the board, and they glow in it. It stays until the
//! stage has been read, and is gone with the dice. A look may give each a sound (`[sounds] passes`,
//! `fails`, format 84). Nothing here names a game: what the die was for is what the view's log says, and
//! that is on the banner.
//!
//! It is there from when the dice are thrown, too small to see: what is drawn for the first time is black for
//! as long as the graphics driver takes to make ready for it.
//!
//! The mark is a mesh on the table and no picture on the window, so it is seen in a headset too; tick and
//! cross are told apart by their shape as by their paint. [`tick_`], [`cross`] and [`Sprung::at`] have no
//! systems in them.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::aura::Aura;
use crate::battle::Thrown;
use crate::counts::{Viewer, turned_to};
use crate::net::WatchStatus;
use crate::props;
use crate::sea::smooth;
use crate::sounds::Own;
use crate::stages::{self, Show};
use crate::table::Tick;

/// How much longer than dice are read a stage with such a mark is shown, in seconds.
pub const READ: f64 = 1.2;
/// How long the mark takes to spring up, and the ring to run out.
const SPRINGS: f32 = 0.34;
const RUNS: f32 = 0.9;
/// The light of each, past white in its own paint so that it blooms; and the line round it.
const DONE: Vec3 = Vec3::new(0.16, 2.1, 0.42);
const FAILED: Vec3 = Vec3::new(2.5, 0.16, 0.10);
const INK: Color = Color::srgb(0.02, 0.02, 0.03);

/// How wide a stroke of a mark is, and how far the line round it stands off, in marks.
const STROKE: f32 = 0.15;
const LINE: f32 = 0.075;

/// A mark over the dice of a stage: which, where its foot is (the middle of them, on the board), how wide
/// one is, and how long since they lay still: none while they fall.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    pub tick: Tick,
    pub passes: bool,
    foot: Vec3,
    side: f32,
    pub secs: Option<f32>,
}

#[derive(Component, Debug, Clone, PartialEq)]
enum Part {
    Mark,
    Ring(Handle<StandardMaterial>),
}

/// How large the mark is, how high over the dice and how far round (it comes up turning), and how large
/// the ring is and how much of its light is left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprung {
    pub size: f32,
    pub high: f32,
    pub turned: f32,
    pub ring: f32,
    pub light: f32,
}

impl Sprung {
    pub fn at(secs: f32) -> Sprung {
        let t = (secs / SPRINGS).clamp(0.0, 1.0);
        // Past where it is to be, and back.
        let over = 1.0 + 0.35 * (t * PI).sin() * (1.0 - 0.5 * t);
        let runs = (secs / RUNS).clamp(0.0, 1.0);
        Sprung {
            size: smooth(0.0, 0.8, t) * over,
            high: smooth(0.0, 1.0, t) + 0.05 * (TAU * 0.5 * (secs - SPRINGS).max(0.0)).sin(),
            turned: 0.5 * (1.0 - t).powi(2),
            ring: 1.0 - (1.0 - runs).powi(3),
            light: smooth(0.0, 0.12, runs) * (1.0 - smooth(0.35, 1.0, runs)),
        }
    }
}

type Stroke = [Vec2; 2];

/// A mark's strokes, within a square 1 across round its middle.
fn tick_() -> [Stroke; 2] {
    let foot = Vec2::new(-0.13, -0.33);
    [
        [Vec2::new(-0.42, -0.02), foot],
        [foot, Vec2::new(0.42, 0.36)],
    ]
}

fn cross() -> [Stroke; 2] {
    let r = 0.33;
    [
        [Vec2::new(-r, -r), Vec2::new(r, r)],
        [Vec2::new(-r, r), Vec2::new(r, -r)],
    ]
}

/// Strokes so wide each side of their line, round at their ends, facing +z.
fn strokes(all: &[Stroke], wide: f32) -> Mesh {
    let (mut at, mut indices) = (Vec::new(), Vec::new());
    for [a, b] in all {
        let along = (*b - *a).normalize_or(Vec2::X).to_angle();
        let first = at.len() as u32;
        // Round one end and round the other: one convex outline, fanned.
        let mut outline = Vec::new();
        for (end, from) in [(*b, along - PI / 2.0), (*a, along + PI / 2.0)] {
            for i in 0..=8 {
                outline.push(end + Vec2::from_angle(from + PI * i as f32 / 8.0) * wide);
            }
        }
        let many = outline.len() as u32;
        at.extend(outline.iter().map(|p| [p.x, p.y, 0.0]));
        indices.extend((1..many - 1).flat_map(|i| [first, first + i, first + i + 1]));
    }
    flat(at, [0.0, 0.0, 1.0], indices)
}

/// A ring 1 from its middle to its brightest, lying on the board: its light, which is its vertices'
/// color, falls off to both sides.
fn ring() -> Mesh {
    const ROUND: u32 = 64;
    let across = [(0.70, 0.0), (0.94, 0.75), (1.0, 1.0), (1.05, 0.0)];
    let (mut at, mut lit, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..ROUND {
        let way = Vec2::from_angle(TAU * i as f32 / ROUND as f32);
        for (r, light) in across {
            at.push([way.x * r, 0.0, way.y * r]);
            lit.push([light, light, light, 1.0]);
        }
    }
    let rows = across.len() as u32;
    for i in 0..ROUND {
        let next = (i + 1) % ROUND;
        for k in 0..rows - 1 {
            let [a, b, c, d] = [
                i * rows + k,
                i * rows + k + 1,
                next * rows + k,
                next * rows + k + 1,
            ];
            indices.extend([a, c, b, b, c, d]);
        }
    }
    flat(at, [0.0, 1.0, 0.0], indices).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, lit)
}

fn flat(at: Vec<[f32; 3]>, up: [f32; 3], indices: Vec<u32>) -> Mesh {
    let many = at.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![up; many])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; many])
    .with_inserted_indices(Indices::U32(indices))
}

/// Puts the mark up once the dice of the stage shown lie still (it is made as they are thrown), and takes
/// one away that is of no stage on the table now.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn tell(
    mut commands: Commands,
    time: Res<Time>,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    show: Res<Show>,
    dice: Query<(Entity, &Thrown, &Transform, &ChildOf)>,
    mut marks: Query<(Entity, &mut Verdict, &mut Transform), Without<Thrown>>,
    (mut meshes, mut plain): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut sounds: MessageWriter<Own>,
) {
    let table = watch.table.as_ref();
    let now = table.and_then(|t| Some((t, t.tick()?, t.stage()?.passes?)));
    let mut up = None;
    for (entity, mark, at) in &mut marks {
        if now.is_some_and(|(_, tick, _)| tick == mark.tick) {
            up = Some((mark, at));
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some((table, tick, passes)) = now else {
        return;
    };
    let many = dice.iter().len();
    let Some((_, _, one, root)) = dice.iter().next() else {
        return;
    };
    let side = one.scale.x * props::DIE_SIDE;
    let middle = dice.iter().map(|(_, d, ..)| d.to).sum::<Vec3>() / many as f32;
    let foot = middle - Vec3::Y * side / 2.0;
    let light = if passes { DONE } else { FAILED };
    if let Some((mut mark, mut at)) = up {
        if mark.secs.is_some() || stages::falls(table, &show, time.elapsed_secs_f64()) {
            return;
        }
        (mark.secs, mark.foot, mark.side) = (Some(0.0), foot, side);
        at.translation = foot;
        for (die, ..) in &dice {
            commands.entity(die).insert(Aura {
                width: 0.10 * props::DIE_SIDE,
                color: light.extend(1.0),
                inlays: false,
            });
        }
        let look = appearances
            .as_ref()
            .and_then(|a| a.for_game(&table.info.id))
            .map(|l| &l.sounds);
        let sound = look.and_then(|s| if passes { &s.passes } else { &s.fails }.clone());
        if let Some(sound) = sound {
            sounds.write(Own(sound));
        }
        return;
    }
    let paint = |light: Vec3| LinearRgba::from_vec4(light.extend(1.0)).into();
    let mark = commands
        .spawn((
            Name::new(if passes { "It is done" } else { "It failed" }),
            Verdict {
                tick,
                passes,
                foot,
                side,
                secs: None,
            },
            Transform::from_translation(foot),
            Visibility::default(),
            ChildOf(root.parent()),
        ))
        .id();
    let shape = if passes { tick_() } else { cross() };
    let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
    let stands = commands
        .spawn((
            Part::Mark,
            Transform::from_scale(Vec3::ZERO),
            Visibility::default(),
            ChildOf(mark),
        ))
        .id();
    for (wide, paint, z) in [
        (STROKE + LINE, INK, -0.03),
        (STROKE, paint(light), 0.0),
        // Whiter down its middle, as what is lit from within is.
        (0.40 * STROKE, paint(light * 1.3 + Vec3::splat(0.7)), 0.02),
    ] {
        commands.spawn((
            Mesh3d(meshes.add(strokes(&shape, wide))),
            MeshMaterial3d(plain.add(StandardMaterial {
                base_color: paint,
                unlit: true,
                fog_enabled: false,
                ..default()
            })),
            Transform::from_xyz(0.0, 0.0, z),
            unseen.clone(),
            ChildOf(stands),
        ));
    }
    let runs = plain.add(StandardMaterial {
        base_color: Color::BLACK,
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Name::new("The ring that runs out from it"),
        Part::Ring(runs.clone()),
        Mesh3d(meshes.add(ring())),
        MeshMaterial3d(runs),
        Transform::from_scale(Vec3::ZERO),
        unseen,
        ChildOf(mark),
    ));
}

/// Where the middle of a mark is, in sides of a die from its foot: up from the dice as whoever looks sees
/// up (`turn` is the mark turned to them), so that it covers no die, and nearer to them, so that no piece
/// covers it.
fn clear_of(turn: Quat, high: f32) -> Vec3 {
    Vec3::Y * 0.5 + turn * Vec3::new(0.0, 1.95 * high, 1.6)
}

/// Goes on with each mark, turned to whoever looks.
fn spring(
    time: Res<Time>,
    mut marks: Query<(&mut Verdict, &Children, &ChildOf)>,
    mut parts: Query<(&Part, &mut Transform)>,
    places: Query<&GlobalTransform>,
    viewers: Query<Viewer, With<Camera3d>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    for (mut mark, children, root) in &mut marks {
        if let Some(secs) = &mut mark.secs {
            *secs += time.delta_secs();
        }
        let now = Sprung::at(mark.secs.unwrap_or_default());
        // Drawn, and seen by nobody.
        let least = 1e-3;
        let turn = turned_to(&RenderLayers::default(), viewers.iter()).unwrap_or_default();
        let frame = places
            .get(root.parent())
            .map_or(Quat::IDENTITY, |p| p.rotation())
            .inverse();
        for child in children.iter() {
            let Ok((part, mut at)) = parts.get_mut(child) else {
                continue;
            };
            match part {
                Part::Mark => {
                    *at = Transform {
                        translation: mark.side * clear_of(frame * turn, now.high),
                        rotation: frame * turn * Quat::from_rotation_z(now.turned),
                        scale: Vec3::splat(mark.side * 1.9 * now.size.max(least)),
                    };
                }
                Part::Ring(paint) => {
                    *at = Transform::from_xyz(0.0, 0.0006, 0.0)
                        .with_scale(Vec3::splat(mark.side * (0.7 + 2.9 * now.ring)));
                    if let Some(mut paint) = plain.get_mut(paint) {
                        let light = if mark.passes { DONE } else { FAILED };
                        paint.base_color =
                            LinearRgba::from_vec4((light * now.light).extend(1.0)).into();
                    }
                }
            }
        }
    }
}

pub struct VerdictPlugin;

impl Plugin for VerdictPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (tell, spring).chain().after(crate::battle::Followed),
        );
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    fn corners(mesh: &Mesh) -> Vec<Vec3> {
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        at.iter().map(|p| Vec3::from_array(*p)).collect()
    }

    #[test]
    fn a_mark_faces_whoever_it_is_turned_to_and_its_line_goes_round_it() {
        for shape in [tick_(), cross()] {
            let (inner, outer) = (strokes(&shape, STROKE), strokes(&shape, STROKE + LINE));
            let at = corners(&inner);
            let all: Vec<usize> = inner.indices().unwrap().iter().collect();
            for t in all.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| at[i]);
                assert!((b - a).cross(c - a).z >= 0.0);
            }
            let reach = |m: &Mesh| corners(m).iter().map(|p| p.length()).fold(0.0, f32::max);
            assert!((reach(&outer) - reach(&inner) - LINE).abs() < 1e-3);
            assert!(reach(&outer) < 0.8);
        }
        assert_ne!(tick_(), cross());
    }

    #[test]
    fn it_springs_up_and_stays_and_the_ring_runs_out_once() {
        let start = Sprung::at(0.0);
        assert_eq!((start.size, start.light, start.ring), (0.0, 0.0, 0.0));
        let up = Sprung::at(SPRINGS);
        assert!((up.size - 1.0).abs() < 1e-3 && up.turned == 0.0, "{up:?}");
        // It is clear of the dice from wherever it is seen: from above, from beside them, across them.
        for turn in [-PI / 2.0, -0.8, 0.0].map(Quat::from_rotation_x) {
            let at = turn.inverse() * (clear_of(turn, up.high) - Vec3::Y * 0.5);
            assert!(at.y - 0.5 * 1.9 * 0.7 > 0.87 && at.z > 0.87, "{at}");
        }
        let end = Sprung::at(2.5);
        assert_eq!((end.size, end.ring, end.light), (up.size, 1.0, 0.0));
        let lights: Vec<f32> = (0..100)
            .map(|i| Sprung::at(i as f32 * 0.01).light)
            .collect();
        let brightest = lights.iter().copied().fold(0.0, f32::max);
        let most = lights.iter().position(|l| *l == brightest).unwrap();
        assert!(
            brightest > 0.95 && lights[most..].windows(2).all(|w| w[1] <= w[0]),
            "one ring"
        );
        // Its light lies flat on the board, and faces up.
        let ring = ring();
        let at = corners(&ring);
        let all: Vec<usize> = ring.indices().unwrap().iter().collect();
        for t in all.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| at[i]);
            assert!((b - a).cross(c - a).y > 0.0);
        }
    }
}
