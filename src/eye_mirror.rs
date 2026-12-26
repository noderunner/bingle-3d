//! The window shows what the player in a headset sees: for others in the room to watch the game by, and to
//! record it. It does unless `vr_mirror = false` in `config.toml` (`window_rests.rs` says what it shows then).
//!
//! Nothing is drawn again for it. The first eye's picture, once all that is drawn into it is done, is copied
//! to one of the client's own ([`copy`]), since what the headset's runtime lends may not be read, and that is
//! shown over the whole window by the camera that has the words there otherwise. That camera draws before the
//! eyes do, so the window is a frame behind them. An eye's picture is about as high as it is wide and more than
//! twice as large as a window: the shader (`eye_mirror/picture.wesl`) fills the window with it, cutting off what
//! is above and below, and takes the mean of what each pixel covers, so that edges do not shimmer in a
//! recording.

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::Core3d;
use bevy::core_pipeline::upscaling::upscaling;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::texture::{GpuImage, ManualTextureViews};
use bevy::render::view::ViewTarget;
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};

use crate::window_rests::WordsCamera;

/// Where the shader is loaded from: compiled in, as every file the client uses is.
const SHADER: &str = "shaders/eye_picture.wesl";

/// The eye whose picture the window shows: the first (`vr.rs`).
#[derive(Component)]
pub struct MirroredEye;

/// On that eye: what its picture is copied to, as each is drawn.
#[derive(Component, ExtractComponent, Debug, Clone, PartialEq)]
#[extract_app(RenderApp)]
struct CopiedTo(Handle<Image>);

/// What shows the copy in the window.
#[derive(Component)]
struct Mirror;

pub struct EyeMirrorPlugin;

impl Plugin for EyeMirrorPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("eye_mirror/picture.wesl").as_slice(),
            );
        app.add_plugins((
            UiMaterialPlugin::<EyePicture>::default(),
            ExtractComponentPlugin::<CopiedTo>::default(),
        ))
        .add_systems(Update, hang);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Core3d, copy.after(upscaling));
        }
    }
}

/// An eye's picture, over a whole node.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct EyePicture {
    #[texture(0)]
    #[sampler(1)]
    picture: Handle<Image>,
}

impl UiMaterial for EyePicture {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

/// How large the picture is that a camera draws for this target, and its format, once either is known.
fn picture_of(
    target: &RenderTarget,
    views: Option<&ManualTextureViews>,
    images: &Assets<Image>,
) -> Option<(UVec2, TextureFormat)> {
    match target {
        RenderTarget::TextureView(view) => {
            let view = views?.get(view)?;
            Some((view.size, view.view_format))
        }
        RenderTarget::Image(image) => {
            let image = images.get(&image.handle)?;
            Some((image.size(), image.texture_descriptor.format))
        }
        _ => None,
    }
}

/// Makes what the eye's picture is copied to, as large as that is, and shows it in the window over the words;
/// again if the headset has the eye draw another size, and not at all while there is no eye.
fn hang(
    mut commands: Commands,
    eyes: Query<(Entity, &RenderTarget, Option<&CopiedTo>), With<MirroredEye>>,
    views: Option<Res<ManualTextureViews>>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: ResMut<Assets<EyePicture>>,
    cameras: Query<Entity, With<WordsCamera>>,
    mirrors: Query<Entity, With<Mirror>>,
) {
    let Some((eye, target, copied)) = eyes.iter().next() else {
        for mirror in &mirrors {
            commands.entity(mirror).despawn();
        }
        return;
    };
    let (Some((size, format)), Ok(camera)) = (
        picture_of(target, views.as_deref(), &images),
        cameras.single(),
    ) else {
        return;
    };
    let fits = |made: &Image| made.size() == size && made.texture_descriptor.format == format;
    if (copied.and_then(|to| images.get(&to.0))).is_some_and(fits) && !mirrors.is_empty() {
        return;
    }
    for mirror in &mirrors {
        commands.entity(mirror).despawn();
    }
    let whole = Extent3d {
        width: size.x,
        height: size.y,
        ..default()
    };
    let picture = images.add(Image::new_uninit(
        whole,
        TextureDimension::D2,
        format,
        RenderAssetUsages::default(),
    ));
    commands.entity(eye).insert(CopiedTo(picture.clone()));
    commands.spawn((
        Name::new("What the player in the headset sees"),
        Mirror,
        MaterialNode(pictures.add(EyePicture { picture })),
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            ..default()
        },
        GlobalZIndex(1),
        UiTargetCamera(camera),
        Pickable::IGNORE,
    ));
}

/// Copies the eye's picture, once it is as the headset is given it.
fn copy(
    eye: ViewQuery<(&ViewTarget, &CopiedTo)>,
    images: Res<RenderAssets<GpuImage>>,
    mut context: RenderContext,
) {
    let (drawn, to) = eye.into_inner();
    let Some(to) = images.get(&to.0) else {
        return;
    };
    let from = drawn.main_texture();
    // As the size changes, there is a frame of the old one.
    if from.size() != to.texture.size() {
        return;
    }
    if from.format() != to.texture.format() {
        warn_once!(
            "the window cannot show what the headset does: {:?} is drawn, not {:?}",
            from.format(),
            to.texture.format()
        );
        return;
    }
    context.command_encoder().copy_texture_to_texture(
        from.as_image_copy(),
        to.texture.as_image_copy(),
        from.size(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_rests::{Kept, Shows, WindowRestsPlugin};

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<EyePicture>>()
            .insert_resource(Kept::default())
            .add_plugins(WindowRestsPlugin {
                asked: Some(Shows::Words),
            })
            .add_systems(Update, hang);
        app.update();
        app
    }

    /// An eye that draws a picture of this size, as a headset's would.
    fn eye(app: &mut App, size: u32) -> RenderTarget {
        let format = TextureFormat::Rgba8UnormSrgb;
        let picture = Image::new_target_texture(size, size, format, None);
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        RenderTarget::Image(images.add(picture).into())
    }

    /// The size of the copy the window shows, if it shows one, which is the one the eye's is copied to.
    fn shown(app: &mut App) -> Option<UVec2> {
        let world = app.world_mut();
        let mut mirrors = world.query::<(&MaterialNode<EyePicture>, &UiTargetCamera)>();
        let all: Vec<_> = (mirrors.iter(world))
            .map(|(node, camera)| (node.0.clone(), camera.0))
            .collect();
        assert!(all.len() < 2);
        let (material, camera) = all.first()?;
        assert!(world.get::<WordsCamera>(*camera).is_some());
        let picture = (world.resource::<Assets<EyePicture>>())
            .get(material)?
            .picture
            .clone();
        let mut eyes = world.query::<&CopiedTo>();
        assert_eq!(eyes.single(world).unwrap().0, picture);
        Some(world.resource::<Assets<Image>>().get(&picture)?.size())
    }

    #[test]
    fn the_first_eye_s_picture_is_shown_as_large_as_it_is_drawn() {
        let mut app = app();
        app.update();
        assert_eq!(shown(&mut app), None, "the words are all there is so far");
        let (first, second) = (eye(&mut app, 64), eye(&mut app, 32));
        let first = app.world_mut().spawn((MirroredEye, first)).id();
        app.world_mut().spawn(second);
        app.update();
        app.update();
        assert_eq!(shown(&mut app), Some(UVec2::splat(64)));
        // The same one from then on, until the eye draws another size.
        let was = app.world().get::<CopiedTo>(first).unwrap().clone();
        app.update();
        assert_eq!(app.world().get::<CopiedTo>(first), Some(&was));
        let larger = eye(&mut app, 96);
        app.world_mut().entity_mut(first).insert(larger);
        app.update();
        app.update();
        assert_eq!(shown(&mut app), Some(UVec2::splat(96)));
        // The session is over: the last picture does not stay.
        app.world_mut().entity_mut(first).despawn();
        app.update();
        app.update();
        assert_eq!(shown(&mut app), None);
    }
}
