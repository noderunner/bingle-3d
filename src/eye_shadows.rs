//! The sun's shadows drawn once for both eyes of a headset.
//!
//! Bevy fits a light's cascades to each camera and draws them again for each: every figure on the board
//! four times over for an eye, in a place whose sun has four cascades, and as many for the other eye six
//! centimetres beside it. Here a camera may read the shadows drawn for another (`ShadowsOf`): the cascades
//! of the two are fitted round what either sees (`shared`), so both ask the same maps, and only the first
//! draws them (`draw_once`).
//!
//! **That holds because every camera's cascades go into the same layers of one texture**, drawn just before
//! the camera's own picture: what the first eye had drawn is still there for the second, as long as no other
//! camera that sees the sun is drawn between them. Cameras are drawn by order and then by target, and the
//! eyes are two targets side by side.
//!
//! `shared` has no Bevy systems in it.

use bevy::camera::CameraUpdateSystems;
use bevy::light::cascade::Cascade;
use bevy::light::{CascadeShadowConfig, Cascades, SimulationLightSystems};
use bevy::pbr::{ViewLightEntities, prepare_lights};
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::view::ExtractedView;
use bevy::render::{Render, RenderApp, RenderSystems};

/// Of a camera: it reads the sun's shadows as drawn for this other one, the one drawn just before it.
#[derive(Component, ExtractComponent, Debug, Clone, Copy)]
#[extract_app(RenderApp)]
pub struct ShadowsOf(pub Entity);

pub struct EyeShadowsPlugin;

impl Plugin for EyeShadowsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<ShadowsOf>::default())
            .add_systems(
                PostUpdate,
                fit_to_both
                    .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                    .after(TransformSystems::Propagate)
                    .after(CameraUpdateSystems)
                    .before(SimulationLightSystems::UpdateLightFrusta),
            );
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(
                Render,
                draw_once
                    .after(prepare_lights)
                    .in_set(RenderSystems::CreateViews),
            );
        }
    }
}

/// How finely a map's side is measured, in metres: Bevy goes by whole ones, most of which a board does not
/// fill. A power of two, so that a texel's size is one as well and the shadows do not crawl as a head moves.
const STEP: f32 = 0.25;

/// The cascade round these corners of what is seen (in the world), of a light turned so: as Bevy's own
/// `calculate_cascade`, but for any number of corners. Its size goes by how far apart they are and not by
/// how they lie to the light, so it is the same whichever way the head is turned.
pub fn shared(corners: &[Vec3A], world_from_light: Quat, texels: f32) -> Cascade {
    let light_from_world = world_from_light.inverse();
    let (mut min, mut max) = (Vec3A::splat(f32::MAX), Vec3A::splat(f32::MIN));
    let mut widest = 0.0f32;
    for (i, corner) in corners.iter().enumerate() {
        let at = light_from_world * *corner;
        (min, max) = (min.min(at), max.max(at));
        for other in &corners[i + 1..] {
            widest = widest.max(corner.distance_squared(*other));
        }
    }
    let side = (widest.sqrt() / STEP).ceil().max(1.0) * STEP;
    let texel = side / texels;
    let middle = 0.5 * (min + max);
    let near = Vec3A::new(
        (middle.x / texel).floor() * texel,
        (middle.y / texel).floor() * texel,
        max.z,
    );
    let turned = Mat4::from_quat(world_from_light);
    let back = turned.transpose();
    let cascade_from_world =
        Mat4::from_cols(back.x_axis, back.y_axis, back.z_axis, (-near).extend(1.0));
    let world_from_cascade = Mat4::from_cols(
        turned.x_axis,
        turned.y_axis,
        turned.z_axis,
        turned * near.extend(1.0),
    );
    // Reversed depth, 1 at the plane nearest the light.
    let clip_from_cascade = Mat4::from_cols(
        Vec4::new(2.0 / side, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / side, 0.0, 0.0),
        Vec4::new(0.0, 0.0, (max.z - min.z).recip(), 0.0),
        Vec4::new(0.0, 0.0, 1.0, 1.0),
    );
    Cascade {
        world_from_cascade,
        clip_from_cascade,
        clip_from_world: clip_from_cascade * cascade_from_world,
        texel_size: texel,
    }
}

type Eye = (
    &'static Camera,
    &'static GlobalTransform,
    &'static Projection,
);

/// Fits each light's cascades round what both cameras see, and gives them to both.
fn fit_to_both(
    map: Res<bevy::light::DirectionalLightShadowMap>,
    readers: Query<(Entity, &ShadowsOf)>,
    cameras: Query<Eye>,
    mut lights: Query<(
        &GlobalTransform,
        &DirectionalLight,
        &CascadeShadowConfig,
        &mut Cascades,
    )>,
) {
    for (reader, of) in &readers {
        let Ok(eyes) = cameras.get_many([of.0, reader]) else {
            continue;
        };
        if !eyes.iter().all(|(camera, ..)| camera.is_active) {
            continue;
        }
        for (light, sun, config, mut cascades) in &mut lights {
            if !sun.shadow_maps_enabled {
                continue;
            }
            let nearest = (config.bounds.iter()).map(|b| b * (1.0 - config.overlap_proportion));
            let nearest = std::iter::once(config.minimum_distance).chain(nearest);
            let fitted: Vec<Cascade> = nearest
                .zip(&config.bounds)
                .map(|(near, far)| {
                    let corners: Vec<Vec3A> = (eyes.iter())
                        .flat_map(|(_, at, lens)| {
                            let seen = lens.get_frustum_corners(-near, -far);
                            seen.map(|c| at.affine().transform_point3a(c))
                        })
                        .collect();
                    shared(&corners, light.rotation(), map.size as f32)
                })
                .collect();
            cascades.cascades.insert(of.0, fitted.clone());
            cascades.cascades.insert(reader, fitted);
        }
    }
}

/// The camera that reads another's shadows draws none of its own: they are in the texture already. Its
/// maps are no views either, for what is to be drawn in a view is gathered whether or not a camera then
/// draws it. (`prepare_lights` makes them views again the next frame.)
fn draw_once(mut commands: Commands, mut views: Query<(&ShadowsOf, &mut ViewLightEntities)>) {
    for (_, mut lights) in &mut views {
        for map in lights.lights.drain(..) {
            commands.entity(map).remove::<ExtractedView>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::light::CascadeShadowConfigBuilder;
    use bevy::render::render_resource::TextureFormat;
    use bevy::render::view::RetainedViewEntity;

    /// Corners of what an eye at `x` sees between two distances, looking ahead.
    fn seen(x: f32, turn: f32, near: f32, far: f32) -> Vec<Vec3A> {
        let at = Transform::from_xyz(x, 0.45, 0.75).with_rotation(Quat::from_rotation_y(turn));
        let mut corners = vec![];
        for d in [near, far] {
            for (sx, sy) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let c = Vec3::new(sx * d * 1.3, sy * d * 1.2, -d);
                corners.push(Vec3A::from(at.transform_point(c)));
            }
        }
        corners
    }

    fn sun() -> Quat {
        Transform::from_xyz(-0.52, 0.84, -0.14)
            .looking_at(Vec3::ZERO, Vec3::Y)
            .rotation
    }

    #[test]
    fn a_shared_cascade_covers_what_both_eyes_see() {
        let corners = [seen(-0.03, 0.0, 0.05, 1.0), seen(0.03, 0.0, 0.05, 1.0)].concat();
        let cascade = shared(&corners, sun(), 2048.0);
        for corner in corners {
            let clip = cascade.clip_from_world.project_point3a(corner);
            assert!(clip.x.abs() <= 1.0 && clip.y.abs() <= 1.0, "{clip}");
            assert!((-1e-4..=1.0001).contains(&clip.z), "{clip}");
        }
    }

    #[test]
    fn its_texels_are_the_same_size_however_the_head_is_turned() {
        let size = |turn| {
            let corners = [seen(-0.03, turn, 0.05, 1.0), seen(0.03, turn, 0.05, 1.0)].concat();
            shared(&corners, sun(), 2048.0).texel_size
        };
        assert_eq!(size(0.0), size(0.7));
        assert_eq!(size(0.0), size(-2.1));
        assert_eq!((size(0.0) * 2048.0 / STEP).fract(), 0.0);
    }

    fn eye(x: f32) -> impl Bundle {
        let at = Transform::from_xyz(x, 0.45, 0.75);
        (
            Camera::default(),
            Projection::default(),
            at,
            GlobalTransform::from(at),
        )
    }

    #[test]
    fn both_eyes_ask_the_same_maps_and_another_camera_keeps_its_own() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 })
            .add_systems(Update, fit_to_both);
        let left = app.world_mut().spawn(eye(-0.03)).id();
        let right = app.world_mut().spawn((eye(0.03), ShadowsOf(left))).id();
        let window = app.world_mut().spawn(eye(0.0)).id();
        let mut kept = Cascades::default();
        for camera in [left, right, window] {
            kept.cascades.insert(camera, vec![Cascade::default()]);
        }
        let light = DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        };
        let config = CascadeShadowConfigBuilder {
            num_cascades: 3,
            maximum_distance: 14.0,
            first_cascade_far_bound: 1.0,
            ..default()
        };
        let sun = (app.world_mut())
            .spawn((
                light,
                config.build(),
                kept,
                GlobalTransform::from_rotation(sun()),
            ))
            .id();
        app.update();
        let cascades = &app.world().get::<Cascades>(sun).unwrap().cascades;
        let of = |camera| -> Vec<Mat4> {
            (cascades[&camera].iter())
                .map(|c| c.clip_from_world)
                .collect()
        };
        assert_eq!(of(left).len(), 3);
        assert_eq!(of(left), of(right));
        assert_eq!(of(window), [Mat4::default()], "left as it was");
    }

    #[test]
    fn only_the_first_eye_draws_them() {
        let mut world = World::new();
        let mut maps = || -> Vec<Entity> {
            let view = || ExtractedView {
                retained_view_entity: RetainedViewEntity::new(Entity::PLACEHOLDER.into(), None, 0),
                clip_from_view: Mat4::IDENTITY,
                world_from_view: GlobalTransform::IDENTITY,
                clip_from_world: None,
                target_format: TextureFormat::Depth32Float,
                viewport: UVec4::ZERO,
                color_grading: default(),
                invert_culling: false,
            };
            (0..4).map(|_| world.spawn(view()).id()).collect()
        };
        let (of_left, of_right) = (maps(), maps());
        let lights = |of: &[Entity]| ViewLightEntities { lights: of.into() };
        let left = world.spawn(lights(&of_left)).id();
        let right = world.spawn((lights(&of_right), ShadowsOf(left))).id();
        world.run_system_cached(draw_once).unwrap();
        let drawn = |e| world.get::<ViewLightEntities>(e).unwrap().lights.len();
        assert_eq!((drawn(left), drawn(right)), (4, 0));
        // Nor is anything gathered for the maps the second would have drawn.
        let views = |of: &[Entity]| {
            of.iter()
                .filter(|e| world.entity(**e).contains::<ExtractedView>())
                .count()
        };
        assert_eq!((views(&of_left), views(&of_right)), (4, 0));
    }
}
