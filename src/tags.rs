//! A few figures floating before the foot of something that stands on the table: what a structure
//! is numbered, or the range of a die that means it (`4`, `1-2`), which the board marks `Tagged`
//! from the look (`BadgeLook::labels`). This module draws them and knows nothing of boards or
//! games: pale figures with a dark line round them, no plate, small enough that they are read by
//! going near; always between the thing's foot and whoever looks at it, turned to them, and never
//! picked, so a click goes through them to what is behind.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::coordinates::{self, DASH};
use crate::counts::{Viewer, flat, turned_to};
use crate::map_zoom::{GoesWith, MapDrawn};

pub struct TagsPlugin;

impl Plugin for TagsPlugin {
    fn build(&self, app: &mut App) {
        // After everything that puts a piece somewhere this frame.
        app.init_resource::<Drawn>().add_systems(
            PostUpdate,
            (show, follow)
                .chain()
                .before(MapDrawn)
                .before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

/// Something with figures before its foot: what they say, how far out from its middle and how
/// high over its origin their middle is (metres, in its parent's space), and how large a figure's
/// cell is (metres, a figure a little over half that high).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Tagged {
    pub says: String,
    pub out: f32,
    pub rise: f32,
    pub size: f32,
}

/// The figures before something `Tagged`: whose they are, and what they say.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub of: Entity,
    pub says: String,
}

/// The figures' paint and that of the line round them, and how wide the line is, in cells.
const PALE: Color = Color::srgb(1.0, 0.96, 0.86);
const DARK: Color = Color::srgb(0.03, 0.02, 0.03);
const LINE: f32 = 0.075;
/// How far in front of the line the figures lie, in cells.
const LAYER: f32 = 0.04;

/// Whether these can be written: a few figures and small letters, with dashes between.
pub fn sound(says: &str) -> bool {
    let known = |c: char| c == DASH || c.is_ascii_digit() || c.is_ascii_lowercase();
    (1..=6).contains(&says.len()) && says.chars().all(known)
}

/// What every tag is drawn with, made when the first is wanted, and the meshes made so far, by
/// what they say.
#[derive(Resource, Default)]
struct Drawn {
    made: Option<[Handle<StandardMaterial>; 4]>,
    meshes: HashMap<String, [Handle<Mesh>; 3]>,
}

/// The dashes of a line of figures, each a bar as thick as a figure's stroke, upright and facing
/// +Z, grown by `by` all round, in cells.
fn dashes(at: &[f32], by: f32) -> Mesh {
    let half = Vec2::new(coordinates::DASH_WIDE / 2.0, 0.028) + by;
    let corners = [(-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (1.0, 1.0)];
    let positions: Vec<[f32; 3]> = at
        .iter()
        .flat_map(|x| corners.map(|(a, b)| [x + a * half.x, b * half.y, 0.0]))
        .collect();
    let first = (0..at.len() as u32).map(|i| i * 4);
    let indices = first.flat_map(|i| [i, i + 1, i + 2, i, i + 2, i + 3]);
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_indices(Indices::U32(indices.collect()))
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

/// Gives each thing that is `Tagged` its figures, and takes away those of one that is gone or
/// says something else now.
fn show(
    mut commands: Commands,
    mut drawn: ResMut<Drawn>,
    tagged: Query<(Entity, &Tagged, Option<&ChildOf>)>,
    shown: Query<(Entity, &Tag)>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    images: Option<ResMut<Assets<Image>>>,
) {
    let mut has: Vec<Entity> = Vec::new();
    for (entity, tag) in &shown {
        if tagged.get(tag.of).is_ok_and(|(_, t, _)| t.says == tag.says) {
            has.push(tag.of);
        } else {
            commands.entity(entity).despawn();
        }
    }
    if tagged.iter().all(|(entity, ..)| has.contains(&entity)) {
        return;
    }
    let Some(mut images) = images else { return };
    let Drawn {
        made,
        meshes: known,
    } = &mut *drawn;
    let [line, bar_line, ink, bar] = made
        .get_or_insert_with(|| {
            let mut written = |by: f32, paint: Color| {
                let image = coordinates::cover_image(by).map(|image| images.add(image));
                materials.add(StandardMaterial {
                    base_color_texture: image,
                    alpha_mode: AlphaMode::Blend,
                    ..flat(paint)
                })
            };
            let (line, ink) = (written(LINE, DARK), written(0.0, PALE));
            // See-through as the figures are, so that all four are drawn in their order.
            let mut plain = |paint: Color| {
                materials.add(StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    ..flat(paint)
                })
            };
            [line, plain(DARK), ink, plain(PALE)]
        })
        .clone();
    for (entity, tagged, parent) in &tagged {
        if has.contains(&entity) {
            continue;
        }
        let [figures, bars, bar_lines] = known
            .entry(tagged.says.clone())
            .or_insert_with(|| {
                let (figures, at) = coordinates::range(&tagged.says);
                [
                    meshes.add(coordinates::set(&figures)),
                    meshes.add(dashes(&at, 0.0)),
                    meshes.add(dashes(&at, LINE)),
                ]
            })
            .clone();
        // Unseen until `follow` has put them where they go, this frame.
        let mut tag = commands.spawn((
            Name::new(format!("Tag {}", tagged.says)),
            Tag {
                of: entity,
                says: tagged.says.clone(),
            },
            GoesWith(entity),
            Transform::from_scale(Vec3::ZERO),
            Visibility::default(),
        ));
        if let Some(parent) = parent {
            tag.insert(ChildOf(parent.parent()));
        }
        let tag = tag.id();
        for (mesh, material, layer) in [
            (figures.clone(), line.clone(), 0.0),
            (bar_lines, bar_line.clone(), 0.0),
            (figures, ink.clone(), LAYER),
            (bars, bar.clone(), LAYER),
        ] {
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_translation(Vec3::Z * layer),
                NotShadowCaster,
                NotShadowReceiver,
                Pickable::IGNORE,
                ChildOf(tag),
            ));
        }
    }
}

/// Which way out from a thing's foot its figures stand, for someone looking `turn`ed so: level,
/// towards them; none in particular for one looking straight down, whose own way up it is.
fn towards(turn: Quat) -> Vec3 {
    let level = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let back = level(turn * Vec3::Z);
    // From right overhead, below the thing as they see it.
    let under = level(turn * Vec3::NEG_Y);
    if back.length() > 0.2 { back } else { under }.normalize_or(Vec3::Z)
}

/// Keeps each tag before the foot of what it is of, on the side of whoever looks, turned to them.
pub(crate) fn follow(
    mut tags: Query<(
        &Tag,
        &mut Transform,
        Option<&ChildOf>,
        Option<&RenderLayers>,
    )>,
    tagged: Query<(&Tagged, &Transform), Without<Tag>>,
    places: Query<&GlobalTransform>,
    viewers: Query<Viewer, With<Camera3d>>,
) {
    let ours = RenderLayers::default();
    for (tag, mut transform, parent, layers) in &mut tags {
        let Ok((tagged, piece)) = tagged.get(tag.of) else {
            continue;
        };
        let turn = turned_to(layers.unwrap_or(&ours), viewers.iter()).unwrap_or(Quat::IDENTITY);
        // In its parent's space, as the thing it is of is.
        let frame = parent
            .and_then(|p| places.get(p.parent()).ok())
            .map_or(Quat::IDENTITY, |p| p.rotation())
            .inverse();
        let wanted = Transform {
            translation: piece.translation
                + frame * (towards(turn) * tagged.out)
                + Vec3::Y * tagged.rise,
            rotation: frame * turn,
            scale: Vec3::splat(tagged.size),
        };
        if *transform != wanted {
            *transform = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TagsPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>();
        app
    }

    fn tags(app: &mut App) -> Vec<(Entity, Tag, Transform)> {
        let mut q = app.world_mut().query::<(Entity, &Tag, &Transform)>();
        q.iter(app.world())
            .map(|(e, tag, t)| (e, tag.clone(), *t))
            .collect()
    }

    fn tagged(says: &str) -> Tagged {
        Tagged {
            says: says.into(),
            out: 0.02,
            rise: 0.004,
            size: 0.008,
        }
    }

    #[test]
    fn figures_stand_before_the_foot_of_what_they_are_of_on_the_side_of_whoever_looks() {
        let mut app = app();
        // Looking from the right of the table, and down on it.
        let turn = Quat::from_rotation_y(1.5) * Quat::from_rotation_x(-0.8);
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                GlobalTransform::from(Transform::from_rotation(turn)),
            ))
            .id();
        let root = app.world_mut().spawn(Transform::default()).id();
        let foot = Vec3::new(0.1, 0.03, 0.2);
        let tower = app
            .world_mut()
            .spawn((
                tagged("1-2"),
                Transform::from_translation(foot),
                ChildOf(root),
            ))
            .id();
        app.update();
        let shown = tags(&mut app);
        let [(tag, _, at)] = &shown[..] else {
            panic!("one tag: {shown:?}");
        };
        let out = Vec3::new(1.5f32.sin(), 0.0, 1.5f32.cos()) * 0.02;
        let there = foot + out + Vec3::Y * 0.004;
        assert!(at.translation.distance(there) < 1e-6, "{at:?}");
        assert!(at.rotation.abs_diff_eq(turn, 1e-6));
        assert_eq!(at.scale, Vec3::splat(0.008));
        // Its line behind its figures, none of it picked.
        let mut parts = app
            .world_mut()
            .query::<(&ChildOf, &Transform, &Pickable, Has<NotShadowCaster>)>();
        let mut layers: Vec<f32> = parts
            .iter(app.world())
            .filter(|(of, ..)| of.parent() == *tag)
            .map(|(_, t, pickable, unshadowed)| {
                assert_eq!(*pickable, Pickable::IGNORE);
                assert!(unshadowed);
                t.translation.z
            })
            .collect();
        layers.sort_by(f32::total_cmp);
        assert_eq!(layers, [0.0, 0.0, LAYER, LAYER]);
        // Whoever looks goes round, and it goes with them.
        app.world_mut()
            .entity_mut(camera)
            .insert(GlobalTransform::from(Transform::from_rotation(
                Quat::from_rotation_x(-0.8),
            )));
        app.update();
        let round = tags(&mut app)[0].2.translation;
        assert!(round.distance(foot + Vec3::new(0.0, 0.004, 0.02)) < 1e-6);
        // It says something else, and goes with what it is of.
        *app.world_mut().get_mut::<Tagged>(tower).unwrap() = tagged("4");
        app.update();
        let shown = tags(&mut app);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1.says, "4");
        app.world_mut().entity_mut(tower).despawn();
        app.update();
        assert!(tags(&mut app).is_empty());
    }

    #[test]
    fn from_right_overhead_they_are_under_it_as_it_is_seen() {
        let down = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        assert!(towards(down).distance(Vec3::Z) < 1e-5);
        let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * down;
        assert!(towards(turned).distance(Vec3::X) < 1e-5);
    }

    #[test]
    fn what_can_be_written_is_a_few_figures_letters_and_dashes() {
        for yes in ["4", "1-2", "12-16", "a"] {
            assert!(sound(yes), "{yes}");
        }
        for no in ["", "1 to 2", "1–2", "1234567", "A"] {
            assert!(!sound(no), "{no}");
        }
    }
}
