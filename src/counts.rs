//! A number floating over something on the table that stands for several: the pieces of one
//! kind and one color standing at one position as one model (`crowd.rs`), which the board
//! marks `Counted`. This module draws the number and knows nothing of boards or games: a
//! small light plate with the figures on it in the client's own glyphs
//! (`coordinates::upright`), over the thing's top, turned to whoever looks at it and never
//! picked, so a click goes through it to what is behind.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::coordinates;
use crate::scene::Headset;
use crate::textures;

pub struct CountsPlugin;

impl Plugin for CountsPlugin {
    fn build(&self, app: &mut App) {
        // After everything that puts a piece somewhere this frame, so the number is over it.
        app.init_resource::<Numbers>().add_systems(
            PostUpdate,
            (show, follow)
                .chain()
                .before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

/// Something that stands for several: how many, where the number floats over its origin (in
/// metres, in its parent's space: over its top), and how large a figure's cell is, in metres
/// (its figures a little over half that high). One, or none, has no number.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Counted {
    pub count: u32,
    pub rise: f32,
    pub size: f32,
}

/// Its number is shown whatever it is, none and one too: a counter, where a model that stands
/// for several needs a number only when it does (`tallies.rs`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Always;

/// The number over something `Counted`: whose it is, and what it shows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub of: Entity,
    pub shows: u32,
}

/// The plate's half height, in a figure's cells: round the figures, with a rim of its own
/// round that (`RIM`, of the plate's half height).
pub const PLATE: f32 = 0.43;
pub(crate) const RIM: f32 = 0.86;
/// How far in front of its plate's rim the plate lies, and the figures in front of that, in
/// a figure's cells: drawn over one another in that order from wherever they are seen.
pub(crate) const LAYER: f32 = 0.02;
/// The plate's paint and its rim's. The figures are the atlas's own cut, as dark as it is.
pub(crate) const PAPER: Color = Color::srgb(0.93, 0.9, 0.82);
pub(crate) const EDGE: Color = Color::srgb(0.1, 0.09, 0.08);

/// What every number is drawn with, made when the first is wanted: the plate and the ink, and
/// the meshes made so far, a number's figures by the number and a plate by how many figures
/// it holds.
#[derive(Resource, Default)]
struct Numbers {
    made: Option<(
        Handle<StandardMaterial>,
        Handle<StandardMaterial>,
        Handle<StandardMaterial>,
    )>,
    figures: HashMap<u32, Handle<Mesh>>,
    plates: HashMap<usize, (Handle<Mesh>, Handle<Mesh>)>,
}

/// A plate for `figures` figures side by side: a round one for one, longer for more, upright
/// and facing +Z, `half` high either side of its middle (in a figure's cells).
pub fn plate(figures: usize, half: f32) -> Mesh {
    const STEPS: usize = 16;
    let reach = figures.saturating_sub(1) as f32 * coordinates::UPRIGHT_ADVANCE / 2.0;
    // Round its right end from the bottom to the top, then its left end back down.
    let end = |side: f32, from: f32| {
        (0..=STEPS).map(move |i| {
            let turn = from + std::f32::consts::PI * i as f32 / STEPS as f32;
            [side * reach + half * turn.cos(), half * turn.sin(), 0.0]
        })
    };
    let mut positions: Vec<[f32; 3]> = vec![[0.0, 0.0, 0.0]];
    positions.extend(end(1.0, -std::f32::consts::FRAC_PI_2));
    positions.extend(end(-1.0, std::f32::consts::FRAC_PI_2));
    let rim = positions.len() as u32 - 1;
    let indices: Vec<u32> = (0..rim)
        .flat_map(|i| [0, 1 + i, 1 + (i + 1) % rim])
        .collect();
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// A flat paint that is the same in any light, as a number must read anywhere on the table.
pub(crate) fn flat(paint: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: paint,
        unlit: true,
        ..default()
    }
}

/// Gives each thing that stands for several its number, and takes away the number of one
/// that is gone, stands for one, or stands for another count now.
fn show(
    mut commands: Commands,
    mut numbers: ResMut<Numbers>,
    counted: Query<(Entity, &Counted, Option<&ChildOf>, Has<Always>)>,
    shown: Query<(Entity, &Count)>,
    server: Res<AssetServer>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let mut has: HashMap<Entity, u32> = HashMap::new();
    for (entity, count) in &shown {
        let wanted = counted
            .get(count.of)
            .is_ok_and(|(_, c, _, always)| c.count == count.shows && (c.count > 1 || always));
        if wanted {
            has.insert(count.of, count.shows);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (entity, counted, parent, always) in &counted {
        if (counted.count < 2 && !always) || has.contains_key(&entity) {
            continue;
        }
        let Numbers {
            made,
            figures,
            plates,
        } = &mut *numbers;
        let (paper, edge, ink) = made
            .get_or_insert_with(|| {
                (
                    materials.add(flat(PAPER)),
                    materials.add(flat(EDGE)),
                    materials.add(StandardMaterial {
                        base_color_texture: Some(textures::load(
                            &server,
                            "textures/engraving/glyphs_albedo.png",
                        )),
                        alpha_mode: AlphaMode::Blend,
                        ..flat(Color::WHITE)
                    }),
                )
            })
            .clone();
        let text = counted.count.to_string();
        let figure = figures
            .entry(counted.count)
            .or_insert_with(|| meshes.add(coordinates::upright(&text)))
            .clone();
        let (inner, outer) = plates
            .entry(text.len())
            .or_insert_with(|| {
                (
                    meshes.add(plate(text.len(), PLATE * RIM)),
                    meshes.add(plate(text.len(), PLATE)),
                )
            })
            .clone();
        // Unseen until `follow` has put it over what it counts, this frame.
        let mut number = commands.spawn((
            Name::new(format!("Count of {}", counted.count)),
            Count {
                of: entity,
                shows: counted.count,
            },
            Transform::from_scale(Vec3::ZERO),
            Visibility::default(),
        ));
        if let Some(parent) = parent {
            number.insert(ChildOf(parent.parent()));
        }
        let number = number.id();
        for (name, mesh, material, layer) in [
            ("Count's rim", outer, edge, 0.0),
            ("Count's plate", inner, paper, 1.0),
            ("Count's figures", figure, ink, 2.0),
        ] {
            commands.spawn((
                Name::new(name),
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_translation(Vec3::Z * LAYER * layer),
                NotShadowCaster,
                NotShadowReceiver,
                Pickable::IGNORE,
                ChildOf(number),
            ));
        }
    }
}

/// A camera a number may be turned to: where it is, whether it draws, what it draws, and
/// whether it is a headset's eye.
pub(crate) type Viewer = (
    &'static GlobalTransform,
    &'static Camera,
    Option<&'static RenderLayers>,
    Has<Headset>,
);

/// Which way something drawn on `layers` is turned to be read: as the camera that draws it
/// is turned (a headset's eye before a flat camera), so it faces whoever looks, upright on
/// their screen. As it is, with no such camera.
pub(crate) fn turned_to<'a>(
    layers: &RenderLayers,
    viewers: impl IntoIterator<
        Item = (
            &'a GlobalTransform,
            &'a Camera,
            Option<&'a RenderLayers>,
            bool,
        ),
    >,
) -> Option<Quat> {
    let ours = RenderLayers::default();
    viewers
        .into_iter()
        .filter(|(_, camera, on, _)| camera.is_active && on.unwrap_or(&ours).intersects(layers))
        .max_by_key(|(.., headset)| *headset)
        .map(|(at, ..)| at.rotation())
}

/// Keeps each number over what it counts, wherever that is carried, and turned to whoever
/// looks at it.
fn follow(
    mut numbers: Query<(
        &Count,
        &mut Transform,
        Option<&ChildOf>,
        Option<&RenderLayers>,
    )>,
    counted: Query<(&Counted, &Transform), Without<Count>>,
    places: Query<&GlobalTransform>,
    viewers: Query<Viewer, With<Camera3d>>,
) {
    let ours = RenderLayers::default();
    for (count, mut transform, parent, layers) in &mut numbers {
        let Ok((counted, piece)) = counted.get(count.of) else {
            continue;
        };
        let turn = turned_to(layers.unwrap_or(&ours), viewers.iter()).unwrap_or(Quat::IDENTITY);
        // In its parent's space, as the thing it counts is.
        let frame = parent
            .and_then(|p| places.get(p.parent()).ok())
            .map_or(Quat::IDENTITY, |p| p.rotation());
        let wanted = Transform {
            translation: piece.translation + Vec3::Y * counted.rise,
            rotation: frame.inverse() * turn,
            scale: Vec3::splat(counted.size),
        };
        if *transform != wanted {
            *transform = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), CountsPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>();
        app
    }

    fn numbers(app: &mut App) -> Vec<(Entity, Count, Transform)> {
        let mut q = app.world_mut().query::<(Entity, &Count, &Transform)>();
        q.iter(app.world()).map(|(e, c, t)| (e, *c, *t)).collect()
    }

    fn counted(count: u32) -> Counted {
        Counted {
            count,
            rise: 0.03,
            size: 0.01,
        }
    }

    #[test]
    fn what_stands_for_several_has_its_number_over_it_and_what_stands_for_one_has_none() {
        let mut app = app();
        let root = app.world_mut().spawn(Transform::default()).id();
        let three = app
            .world_mut()
            .spawn((
                counted(3),
                Transform::from_xyz(0.1, 0.03, 0.2),
                ChildOf(root),
            ))
            .id();
        app.world_mut()
            .spawn((counted(1), Transform::default(), ChildOf(root)));
        app.update();
        let shown = numbers(&mut app);
        let [(number, count, at)] = shown[..] else {
            panic!("one number: {shown:?}");
        };
        assert_eq!(
            count,
            Count {
                of: three,
                shows: 3
            }
        );
        // Over it, as large as it says, beside it under the same root.
        assert!(at.translation.distance(Vec3::new(0.1, 0.06, 0.2)) < 1e-6);
        assert_eq!(at.scale, Vec3::splat(0.01));
        assert_eq!(app.world().get::<ChildOf>(number).unwrap().parent(), root);
        // A rim, a plate on it and the figures on that, none of them picked or shadowed.
        let mut parts = app
            .world_mut()
            .query::<(&ChildOf, &Transform, &Pickable, Has<NotShadowCaster>)>();
        let mut layers: Vec<f32> = parts
            .iter(app.world())
            .filter(|(of, ..)| of.parent() == number)
            .map(|(_, t, pickable, unshadowed)| {
                assert_eq!(*pickable, Pickable::IGNORE);
                assert!(unshadowed);
                t.translation.z
            })
            .collect();
        layers.sort_by(f32::total_cmp);
        assert_eq!(layers, [0.0, LAYER, 2.0 * LAYER]);

        // It follows what it counts, wherever that is carried.
        app.world_mut()
            .get_mut::<Transform>(three)
            .unwrap()
            .translation = Vec3::new(0.3, 0.05, 0.0);
        app.update();
        assert!(
            numbers(&mut app)[0]
                .2
                .translation
                .distance(Vec3::new(0.3, 0.08, 0.0))
                < 1e-6
        );

        // Another count is another number; one alone, or gone, has none.
        *app.world_mut().get_mut::<Counted>(three).unwrap() = counted(12);
        app.update();
        let shown = numbers(&mut app);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1.shows, 12);
        assert_ne!(shown[0].0, number);
        assert!(app.world().get_entity(number).is_err(), "the 3 is gone");
        *app.world_mut().get_mut::<Counted>(three).unwrap() = counted(1);
        app.update();
        assert!(numbers(&mut app).is_empty());
        *app.world_mut().get_mut::<Counted>(three).unwrap() = counted(2);
        app.update();
        assert_eq!(numbers(&mut app).len(), 1);
        app.world_mut().entity_mut(three).despawn();
        app.update();
        assert!(numbers(&mut app).is_empty());
    }

    #[test]
    fn a_counter_has_its_number_whatever_it_is() {
        let mut app = app();
        let root = app.world_mut().spawn(Transform::default()).id();
        let counter = app
            .world_mut()
            .spawn((counted(0), Always, Transform::default(), ChildOf(root)))
            .id();
        app.update();
        let shows =
            |app: &mut App| -> Vec<u32> { numbers(app).iter().map(|(_, c, _)| c.shows).collect() };
        assert_eq!(shows(&mut app), [0]);
        app.world_mut().get_mut::<Counted>(counter).unwrap().count = 1;
        app.update();
        app.update();
        assert_eq!(shows(&mut app), [1]);
        app.world_mut().get_mut::<Counted>(counter).unwrap().count = 12;
        app.update();
        app.update();
        assert_eq!(shows(&mut app), [12]);
    }

    #[test]
    fn a_number_is_turned_to_the_camera_that_draws_it() {
        let mut app = app();
        let turn = Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.9);
        let looking = Transform::from_xyz(0.3, 0.5, 0.4).with_rotation(turn);
        // The table's camera, one that draws something else, and one that is off.
        app.world_mut()
            .spawn((Camera3d::default(), GlobalTransform::from(looking)));
        app.world_mut().spawn((
            Camera3d::default(),
            GlobalTransform::from(Transform::from_rotation(Quat::from_rotation_y(2.0))),
            RenderLayers::layer(5),
        ));
        app.world_mut().spawn((
            Camera3d::default(),
            Camera {
                is_active: false,
                ..default()
            },
            GlobalTransform::from(Transform::from_rotation(Quat::from_rotation_y(1.0))),
        ));
        app.world_mut().spawn((counted(4), Transform::default()));
        app.update();
        let shown = numbers(&mut app);
        assert!(shown[0].2.rotation.angle_between(turn) < 1e-5);
        // Its face (+Z) is towards the camera, and its top is the camera's.
        let face = shown[0].2.rotation * Vec3::Z;
        assert!(face.dot(looking.rotation * Vec3::NEG_Z) < -0.999);

        // One drawn on another layer (a game's card picture) is turned to that layer's.
        let on_five = RenderLayers::layer(5);
        let (number, ..) = shown[0];
        app.world_mut().entity_mut(number).insert(on_five);
        app.update();
        assert!(
            numbers(&mut app)[0]
                .2
                .rotation
                .angle_between(Quat::from_rotation_y(2.0))
                < 1e-5
        );
    }

    #[test]
    fn a_headsets_eye_is_looked_at_before_a_flat_camera() {
        let at = |turn: f32| {
            GlobalTransform::from(Transform::from_rotation(Quat::from_rotation_y(turn)))
        };
        let (flat, eye) = (at(0.5), at(1.5));
        let camera = Camera::default();
        let ours = RenderLayers::default();
        let turn = turned_to(
            &ours,
            [(&flat, &camera, None, false), (&eye, &camera, None, true)],
        );
        assert!(turn.unwrap().angle_between(Quat::from_rotation_y(1.5)) < 1e-5);
        assert_eq!(turned_to(&ours, []), None);
    }

    #[test]
    fn a_plate_is_round_for_one_figure_and_longer_for_more() {
        let span = |mesh: &Mesh| {
            let Some(VertexAttributeValues::Float32x3(p)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("positions");
            };
            p.iter().fold((Vec3::ZERO, Vec3::ZERO), |(lo, hi), v| {
                (lo.min(Vec3::from_array(*v)), hi.max(Vec3::from_array(*v)))
            })
        };
        let (lo, hi) = span(&plate(1, 0.4));
        assert!(lo.distance(Vec3::new(-0.4, -0.4, 0.0)) < 1e-6);
        assert!(hi.distance(Vec3::new(0.4, 0.4, 0.0)) < 1e-6);
        // Two figures: as high, and an advance wider.
        let (lo, hi) = span(&plate(2, 0.4));
        assert!((hi.x - lo.x - 0.8 - coordinates::UPRIGHT_ADVANCE).abs() < 1e-6);
        assert!((hi.y - lo.y - 0.8).abs() < 1e-6);
        // Every face looks forwards.
        let mesh = plate(3, 0.4);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("indices");
        };
        for face in indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from_array(p[face[k] as usize]));
            assert!((b - a).cross(c - a).z >= 0.0);
        }
    }
}
