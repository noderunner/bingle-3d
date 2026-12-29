//! The sky behind everything, for a camera whose colors are toned as they are painted.
//!
//! Bevy draws a camera's `Skybox` in the light's own measure, and leaves it to the pass that tones the whole
//! picture afterwards to bring that into what a screen can show. A camera with no high dynamic range target has
//! no such pass: every material tones its own color, and a sky, which has none, is cut off at white. Such are a
//! headset's eyes, always, and the window with bloom turned off.
//!
//! So where a camera of that kind has a `Skybox`, one triangle is drawn over it that shows the same sky toned as
//! all else is (`backdrop/backdrop.wesl`). It follows the camera's own `Skybox`, whichever that is and however
//! bright a storm leaves it, and draws nothing for any other camera.

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::Hdr;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver, Skybox};
use bevy::mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/backdrop.wesl";

/// What the shader is told of a sky.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct Behind {
    turned: Mat4,
    bright: Vec4,
}

/// A sky, toned as it is painted.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, PartialEq)]
pub struct BackdropMaterial {
    #[uniform(0)]
    behind: Behind,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    sky: Handle<Image>,
}

impl BackdropMaterial {
    /// This camera's sky, if it has one.
    fn of(sky: &Skybox) -> Option<BackdropMaterial> {
        Some(BackdropMaterial {
            behind: Behind {
                turned: Mat4::from_quat(sky.rotation.inverse()),
                bright: Vec4::new(sky.brightness, 0.0, 0.0, 0.0),
            },
            sky: sky.image.clone()?,
        })
    }
}

impl Material for BackdropMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    /// Nothing shows through it: it is drawn among what is see-through because that comes after Bevy's own sky.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Before all else that is see-through.
    fn depth_bias(&self) -> f32 {
        -1.0e6
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let corners = layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?;
        descriptor.vertex.buffers = vec![corners];
        descriptor.primitive.cull_mode = None;
        if let Some(fragment) = &mut descriptor.fragment {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = None;
            }
        }
        Ok(())
    }
}

/// The triangle a sky is drawn on.
#[derive(Component)]
struct Backdrop;

/// Its corners, across the picture: it covers all of it, and more.
fn over_all() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0f32]],
    )
}

/// A camera with a sky that nothing tones afterwards.
type Untoned = (With<Camera3d>, Without<Hdr>);

/// Keeps the triangle as the sky of the cameras that need it is, and takes it away when none does. They are the
/// eyes of one headset or the one window, so there is one sky.
fn follow(
    mut commands: Commands,
    cameras: Query<&Skybox, Untoned>,
    drawn: Query<(Entity, &MeshMaterial3d<BackdropMaterial>), With<Backdrop>>,
    mut materials: ResMut<Assets<BackdropMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let sky = cameras.iter().find_map(BackdropMaterial::of);
    match (sky, drawn.iter().next()) {
        (Some(sky), Some((_, material))) => {
            if materials.get(&material.0) != Some(&sky)
                && let Some(mut old) = materials.get_mut(&material.0)
            {
                *old = sky;
            }
        }
        (Some(sky), None) => {
            commands.spawn((
                Name::new("backdrop"),
                Backdrop,
                Mesh3d(meshes.add(over_all())),
                MeshMaterial3d(materials.add(sky)),
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
                Pickable::IGNORE,
            ));
        }
        (None, Some((entity, _))) => commands.entity(entity).despawn(),
        (None, None) => {}
    }
}

pub struct BackdropPlugin;

impl Plugin for BackdropPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("backdrop/backdrop.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<BackdropMaterial>::default())
            .add_systems(PostUpdate, follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<BackdropMaterial>()
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .add_systems(PostUpdate, follow);
        app
    }

    fn sky(app: &mut App, brightness: f32) -> Skybox {
        let image = app.world_mut().resource_mut::<Assets<Image>>();
        Skybox {
            image: Some(image.into_inner().add(Image::default())),
            brightness,
            ..default()
        }
    }

    /// How bright each sky drawn is.
    fn drawn(app: &mut App) -> Vec<f32> {
        let mut all = app
            .world_mut()
            .query_filtered::<&MeshMaterial3d<BackdropMaterial>, With<Backdrop>>();
        let world = app.world();
        let materials = world.resource::<Assets<BackdropMaterial>>();
        all.iter(world)
            .map(|m| materials.get(&m.0).unwrap().behind.bright.x)
            .collect()
    }

    #[test]
    fn a_headsets_two_eyes_share_one_sky_that_follows_theirs() {
        let mut app = app();
        let sky = sky(&mut app, 6800.0);
        let eyes = [(); 2].map(|()| {
            app.world_mut()
                .spawn((Camera3d::default(), sky.clone()))
                .id()
        });
        app.update();
        app.update();
        assert_eq!(drawn(&mut app), [6800.0]);
        // A storm darkens it.
        for eye in eyes {
            app.world_mut().get_mut::<Skybox>(eye).unwrap().brightness = 900.0;
        }
        app.update();
        assert_eq!(drawn(&mut app), [900.0]);
        // Another place, with no sky.
        for eye in eyes {
            app.world_mut().entity_mut(eye).remove::<Skybox>();
        }
        app.update();
        assert!(drawn(&mut app).is_empty());
    }

    #[test]
    fn a_camera_toned_afterwards_has_its_sky_from_bevy_alone() {
        let mut app = app();
        let sky = sky(&mut app, 6800.0);
        let camera = app.world_mut().spawn((Camera3d::default(), Hdr, sky)).id();
        app.update();
        assert!(drawn(&mut app).is_empty());
        // Bloom is turned off, and then on again.
        app.world_mut().entity_mut(camera).remove::<Hdr>();
        app.update();
        assert_eq!(drawn(&mut app), [6800.0]);
        app.world_mut().entity_mut(camera).insert(Hdr);
        app.update();
        assert!(drawn(&mut app).is_empty());
    }
}
