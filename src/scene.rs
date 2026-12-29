//! Where the table stands, built from the environment the player has chosen (`environment.rs`):
//! its sun, which casts the shadows, its sky's light and what is seen behind everything, its
//! mist, its model or its plain table top, and a cushion for each seat of the game. The board of
//! the game being watched stands on the table (`board.rs`), and knows none of this.
//!
//! The sky's light is two cubemaps Bevy's `EnvironmentMapLight` reads, made by the asset
//! pipeline: the soft light from every side, and what polished things reflect. Every 3D camera
//! gets it, and what makes a photograph of a table look like one:
//!
//! - ambient occlusion (SSAO), so a stone is grounded on the board and the cut lines are dark;
//! - temporal antialiasing (TAA), which keeps fine grain from shimmering and smooths the shadows'
//!   edges (the sun's are filtered over time); SSAO and TAA both need MSAA off;
//! - a little bloom on the brightest highlights, unless it is turned off (`BloomOn`);
//! - a shallow depth of field, focused where the orbit camera looks.
//!
//! Which of these there are, and the sun's shadows, are the player's to choose (`graphics.rs`):
//! `set_effects` puts them on a camera and takes them off, and `retune` does so again at once
//! when the choice changes. A headset's eyes are left as they are.
//!
//! A model is drawn node by node from its glTF file, which has no materials of its own: each
//! part's material is named for one in the environment's file. So a texture is loaded once
//! through `textures.rs`, which gives it mipmaps, and a look is changed by editing data.
//!
//! A place may have lamps beside its sun (`environment::Lamp`): a spot over the table that the
//! board lies in the pool of, flames round the room. They cast shadows as the sun does, when the
//! lamp asks for them and the player's *Graphics* has them, and a flame wavers (`flicker`),
//! with the glow of the materials its file names (`flames`). What lies apart from the table is
//! lit by the strongest light on it (`Environment::key_light`).
//!
//! One unit is one metre and the table top is at y = 0, so a board is the size of a real one.

use std::collections::{HashMap, HashSet};

use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::ecs::system::EntityCommands;
use bevy::gltf::{Gltf, GltfMaterial, GltfMesh, GltfNode};
use bevy::light::cluster::{ClusterConfig, ClusterFarZMode, ClusterZConfig};
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, ShadowFilteringMethod,
    Skybox,
};
use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel};
use bevy::post_process::bloom::{Bloom, BloomPrefilter};
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};

use crate::camera::{OrbitCamera, Reach};
use crate::clouds::Clouds;
use crate::environment::{
    self, BoardStand, Chosen, DrawnAt, Environment, Environments, Measure, NoTableYet, Own, Stand,
};
use crate::front::{changed_in_scene, scene_wanted};
use crate::graphics::{AmbientOcclusion, AntiAliasing, Graphics, HeadsetRun};
use crate::net::WatchStatus;
use crate::pond::{Pond, Reflection};
use crate::table_size::{Fitted, TableSize};
use crate::toon::Toons;
use crate::{assets, limbs, look, sitters, textures};

pub struct ScenePlugin;

/// How far from the eye the first of the slices of depth goes that Bevy sorts the lamps into, in metres.
/// **It has to be nearer than the farthest any lamp reaches**: the rest are cut between the two, and with
/// nothing between them there is a division by nothing, and no lamp lights anything. Bevy's own is 5 m,
/// farther than the lamps of a room drawn small round a table of many seats (`Stand::larger`) reach from
/// an eye close to the board, which was then black.
const FIRST_SLICE: f32 = 0.1;

/// How the lamps are sorted for a camera: as Bevy does, but for the first slice.
fn lamp_slices() -> ClusterConfig {
    ClusterConfig::FixedZ {
        total: 4096,
        z_slices: 24,
        z_config: ClusterZConfig {
            first_slice_depth: FIRST_SLICE,
            far_z_mode: ClusterFarZMode::MaxClusterableObjectRange,
        },
        dynamic_resizing: true,
    }
}

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        // Every camera, a headset's eyes too.
        app.register_required_components_with::<Camera3d, ClusterConfig>(lamp_slices);
        // The sky lights everything; there is no light from nowhere as well.
        app.insert_resource(GlobalAmbientLight {
            brightness: 0.0,
            ..default()
        })
        .init_resource::<Built>()
        .init_resource::<BoardStand>()
        .init_resource::<NoTableYet>()
        .init_resource::<BloomOn>()
        .init_resource::<Weather>()
        .init_resource::<Graphics>()
        .init_resource::<DirectionalLightShadowMap>()
        .init_resource::<Skies>()
        .init_resource::<TableSize>()
        .add_systems(
            Update,
            (
                keep_skies.run_if(changed_in_scene::<Environments>),
                build_environment.run_if(changed_in_scene::<Chosen>),
                light_cameras,
                (
                    retune,
                    tune_sun,
                    // A headset's eyes never bloom, whatever was chosen.
                    sync_bloom.run_if(not(resource_exists::<HeadsetRun>)),
                )
                    .run_if(changed_in_scene::<Graphics>),
                focus_on_orbit,
                spawn_model,
                furnish,
                move_out,
                hide_ground,
                clear_the_view,
                drift,
                flicker,
                // After whatever else sets a light, so a storm that passes leaves none of it.
                darken.run_if(changed_in_scene::<Weather>),
            )
                .chain()
                .after(Fitted)
                .run_if(scene_wanted),
        );
    }
}

/// The sky's light of every place the table may stand, loaded with the first scene and kept: a camera
/// moved to another place (the one a game's look suggests, as the game opens) has its light at
/// once. A pipeline is made for a view with the sky's light or without it, so a camera whose
/// new light is still loading has everything on the table made again without it, and drawn
/// black meanwhile (`warm.rs`), only to go back to those made before once it has loaded.
#[derive(Resource, Default)]
struct Skies(Vec<Handle<Image>>);

fn keep_skies(all: Res<Environments>, server: Res<AssetServer>, mut skies: ResMut<Skies>) {
    skies.0 = all
        .0
        .iter()
        .flat_map(|env| [&env.sky.diffuse, &env.sky.specular])
        .map(|file| server.load(assets::path(file)))
        .collect();
}

/// Whether the flat cameras bloom (not with `--no-bloom`). A headset's eyes never do; in a headset
/// run it is off for every camera, so the glow of what is lit (`highlight.rs`), which is tuned
/// for one or the other, is tuned for the eyes.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BloomOn(pub bool);

impl Default for BloomOn {
    fn default() -> Self {
        BloomOn(true)
    }
}

/// Makes the glow's tuning (`BloomOn`) follow the choice of whether the cameras bloom.
fn sync_bloom(graphics: Res<Graphics>, mut bloom_on: ResMut<BloomOn>) {
    bloom_on.set_if_neq(BloomOn(graphics.bloom));
}

/// Only what is brighter than white glows (a highlight on a stone), so nothing else is veiled.
fn bloom() -> Bloom {
    Bloom {
        intensity: 0.12,
        prefilter: BloomPrefilter {
            threshold: 1.2,
            threshold_softness: 0.3,
        },
        ..Bloom::OLD_SCHOOL
    }
}

/// A part of the environment built: gone when another is chosen.
#[derive(Component)]
struct Part;

/// What was put on the floor for the game on the table (`furnish`): a cushion, the pedestal, a
/// seat beside it.
#[derive(Component)]
struct Furnished;

/// A part of the model that is not drawn while the board stands on a pedestal: the table.
#[derive(Component)]
struct TableOnly;

/// A part of the model that is not drawn while a game's piece lies in the floor in its place, and one that is
/// drawn only then: the floor with room for it.
#[derive(Component)]
struct FloorOnly;

#[derive(Component)]
struct InlayOnly;

/// Where a thing of the room is as the room is made: it is drawn there, or so much nearer the
/// middle of the table's top and so much smaller where the board is drawn larger against the
/// room (`environment::Stand::room`).
#[derive(Component, Clone, Copy)]
struct InRoom(Transform);

/// One of the parts that are the place's own table (`environment::TableTop`): it is made wider for a board that
/// no longer fits on it (`table_size.rs`).
#[derive(Component)]
struct OfTable;

impl InRoom {
    /// Where it is in a room drawn so.
    fn at(&self, room: DrawnAt) -> Transform {
        Transform {
            translation: room.at(self.0.translation),
            scale: self.0.scale * room.by,
            ..self.0
        }
    }
}

/// What of a board on a pedestal a thing on the floor is: where it goes as the table is made larger.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Stood {
    Pedestal,
    Inlay,
    Seat(usize),
}

/// A seat beside the pedestal, not drawn while it hides the board (`clear_the_view`).
/// `taken` where a figure sits in it.
#[derive(Component)]
struct StoneSeat {
    taken: bool,
}

/// A lamp of the environment: its power, how much it wavers and in its own way (`seed`), and
/// whether it casts shadows when the player's *Graphics* has them.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct LampLight {
    /// Its power as it burns in the room at the size it is drawn, and as its file says, with how
    /// far it reaches and how large it is.
    pub lumens: f32,
    said: [f32; 3],
    color: Color,
    flicker: f32,
    seed: f32,
    shadows: bool,
    /// The pool of light on the table's top of a spot aimed at its middle: how high over that it hangs, and
    /// the angles its light begins to fade at and is gone at. A larger table lies in a wider one.
    pool: Option<[f32; 3]>,
}

#[cfg(test)]
impl LampLight {
    /// A lamp of this power, for a test.
    pub fn of(lumens: f32) -> LampLight {
        LampLight {
            lumens,
            said: [lumens, 0.0, 0.0],
            color: Color::WHITE,
            flicker: 0.0,
            seed: 0.0,
            shadows: false,
            pool: None,
        }
    }
}

/// The environment a camera has been given the light of, by id.
#[derive(Component)]
struct LitFor(String);

/// A part of a model: its mesh, its material, and whether it casts a shadow.
#[derive(Clone)]
struct Piece {
    /// Its material's name in the environment's file.
    name: String,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    shadow: bool,
}

/// What has been built of the environment chosen.
#[derive(Resource, Default)]
struct Built {
    id: String,
    /// The model's file, until its nodes have been drawn.
    loading: Option<Handle<Gltf>>,
    /// The cushion: the parts of the model's node that is one.
    cushion: Vec<Piece>,
    /// The pedestal and the seat beside it, of a place that has them (`environment::Pedestal`).
    pedestal: Vec<Piece>,
    seat: Vec<Piece>,
    /// What stands on the floor.
    laid: Option<Furniture>,
    /// How large the table was made as that was last put in its place, and how much wider.
    sized: (Measure, f32),
    /// The materials whose texture moves, and how far a second.
    drifting: Vec<(Handle<StandardMaterial>, Vec2)>,
    /// The materials whose glow wavers with the flames, and their glow when still.
    flames: Vec<(Handle<StandardMaterial>, LinearRgba)>,
    /// How much the lamps waver, on average: the flames' materials waver that much.
    flicker: f32,
}

/// What a place with no model has the board lie on.
#[derive(Component)]
struct Ground;

/// Hides the plain table while the game being opened may have the board stand somewhere else.
fn hide_ground(
    chosen: Res<Chosen>,
    own: Option<Res<Own>>,
    yet: Res<NoTableYet>,
    mut grounds: Query<&mut Visibility, With<Ground>>,
) {
    let may_go = chosen.0 == environment::DEFAULT && own.is_none_or(|o| o.0.is_none());
    for mut shown in &mut grounds {
        shown.set_if_neq(if yet.0 && may_go {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// What the board and its players have in a place: its table with so many cushions round it, or
/// a pedestal as large as the board with a seat at each player's side. Neither while it is not
/// known which (`environment::NoTableYet`).
#[derive(Debug, Clone, PartialEq)]
enum Furniture {
    Nothing,
    Table(usize),
    Pedestal(Box<Stand>),
}

/// The exposure a room is seen at: Bevy's own.
const ROOM_EXPOSURE: f32 = 9.7;
/// The lens's aperture where an environment does not say: the far side of the board is
/// softened, not blurred.
const F_STOPS: f32 = 8.0;

fn srgb([r, g, b]: [f32; 3]) -> Color {
    Color::srgb(r, g, b)
}

#[expect(
    clippy::too_many_arguments,
    reason = "a system takes each resource it changes as a parameter"
)]
fn build_environment(
    mut commands: Commands,
    chosen: Res<Chosen>,
    graphics: Res<Graphics>,
    all: Res<Environments>,
    server: Res<AssetServer>,
    mut built: ResMut<Built>,
    mut reach: ResMut<Reach>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    old: Query<Entity, With<Part>>,
) {
    let Some(env) = all.chosen(&chosen) else {
        return;
    };
    for entity in &old {
        commands.entity(entity).despawn();
    }
    *built = Built {
        id: env.id.clone(),
        loading: env
            .model
            .as_ref()
            .map(|file| server.load(assets::path(file))),
        ..default()
    };
    reach.0 = env.camera.max_radius;
    commands.insert_resource(ClearColor(srgb(env.background)));

    // Bevy's default cascades are spread over a scene a hundred metres deep. The first of ours
    // is the table, a metre or two from the camera, so the shadow map's texels are there, where
    // a stone's shadow is a few millimetres wide; a place's others reach its trees.
    let far = env.sun.shadows_to;
    commands.spawn((
        Name::new("Sun"),
        Part,
        DirectionalLight {
            illuminance: env.sun.illuminance,
            color: env.sun.color.map_or(Color::WHITE, srgb),
            shadow_maps_enabled: graphics.shadows.map_size().is_some(),
            // The shadows the shadow map is too coarse for: under a stone, in a cut line.
            contact_shadows_enabled: graphics.contact_shadows,
            // Bevy's default bias (2 cm) is larger than our pieces: at table scale it hides
            // every shadow they would cast.
            shadow_depth_bias: 0.002,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: if far > 8.0 { 4 } else { 2 },
            minimum_distance: 0.05,
            first_cascade_far_bound: 1.0,
            maximum_distance: far,
            ..default()
        }
        .build(),
        Transform::from_translation(env.sun_from()).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let shadows = graphics.shadows.map_size().is_some();
    for (i, lamp) in env.lamps.iter().enumerate() {
        spawn_lamp(&mut commands, i, lamp, shadows, graphics.contact_shadows);
    }
    let wavering: Vec<f32> = env.lamps.iter().map(|l| l.flicker).collect();
    built.flicker = wavering.iter().sum::<f32>() / wavering.len().max(1) as f32;

    if let Some(ground) = &env.ground
        && let Some(spec) = env.materials.get(&ground.material)
    {
        // Wide enough that its far edge is lost in the mist from any angle the camera takes.
        let mesh = look::world_uvs(
            Plane3d::default()
                .mesh()
                .size(ground.size, ground.size)
                .build(),
            Vec3::ZERO,
        );
        commands.spawn((
            Name::new("Table"),
            Part,
            Ground,
            InRoom(Transform::IDENTITY),
            Visibility::default(),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(spec.build(&server))),
        ));
    }
}

/// A lamp of the environment, where it stands: a point of light, or a spot aimed.
fn spawn_lamp(
    commands: &mut Commands,
    i: usize,
    lamp: &environment::Lamp,
    shadows: bool,
    contact_shadows: bool,
) {
    let at = Vec3::from_array(lamp.at);
    let color = lamp.color.map_or(Color::WHITE, srgb);
    let casts = lamp.shadows && shadows;
    let mut entity = commands.spawn((
        Name::new(format!("Lamp {}", i + 1)),
        Part,
        LampLight {
            lumens: lamp.lumens,
            said: [lamp.lumens, lamp.range, lamp.radius],
            color,
            flicker: lamp.flicker,
            seed: i as f32 * 1.618,
            shadows: lamp.shadows,
            pool: lamp.pool(),
        },
    ));
    match (lamp.aim, lamp.cone) {
        (Some(aim), Some([inner, outer])) => {
            let stands = Transform::from_translation(at).looking_at(Vec3::from_array(aim), Vec3::Z);
            entity.insert((
                InRoom(stands),
                SpotLight {
                    color,
                    intensity: lamp.lumens,
                    range: lamp.range,
                    radius: lamp.radius,
                    shadow_maps_enabled: casts,
                    contact_shadows_enabled: casts && contact_shadows,
                    // At table scale, as the sun's: a piece's shadow is a few millimetres.
                    shadow_depth_bias: 0.004,
                    inner_angle: inner.to_radians(),
                    outer_angle: outer.to_radians(),
                    ..default()
                },
                stands,
            ));
        }
        _ => {
            entity.insert((
                InRoom(Transform::from_translation(at)),
                PointLight {
                    color,
                    intensity: lamp.lumens,
                    range: lamp.range,
                    radius: lamp.radius,
                    shadow_maps_enabled: casts,
                    contact_shadows_enabled: casts && contact_shadows,
                    ..default()
                },
                Transform::from_translation(at),
            ));
        }
    }
}

/// Takes from a camera what the environment gave it, so that it is given all of it again once it is lit.
pub fn unlight(camera: &mut EntityCommands) {
    camera.remove::<(
        LitFor,
        EnvironmentMapLight,
        DistanceFog,
        Skybox,
        DepthPrepass,
    )>();
}

/// A camera, the environment it is lit for, and where it orbits.
type CameraToLight = (
    Entity,
    Option<&'static LitFor>,
    Option<&'static OrbitCamera>,
    Has<Headset>,
);

/// A camera that is an eye of a headset (`vr.rs`). It gets the environment's light, but none
/// of what works on the picture afterwards: temporal anti-aliasing and ambient occlusion
/// swim when each eye has its own, and the eye focuses for itself.
#[derive(Component)]
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
pub struct Headset;

/// A 3D camera that draws something of its own apart from the table (what is spread over the
/// window, `spread.rs`; a card's picture, `card_pictures.rs`; a headset's eye in the front room, `front_room.rs`):
/// it gets none of the environment's light, nor its effects.
#[derive(Component)]
pub struct Apart;

/// Gives every 3D camera the light of the environment chosen: a new camera, and every camera
/// when another is chosen.
fn light_cameras(
    mut commands: Commands,
    chosen: Res<Chosen>,
    all: Res<Environments>,
    server: Res<AssetServer>,
    graphics: Res<Graphics>,
    (mut images, mut clouds): (ResMut<Assets<Image>>, Option<ResMut<Clouds>>),
    cameras: Query<CameraToLight, (With<Camera3d>, Without<Apart>)>,
) {
    let Some(env) = all.chosen(&chosen) else {
        return;
    };
    for (camera, lit, orbit, headset) in &cameras {
        if lit.is_some_and(|l| l.0 == env.id) {
            continue;
        }
        let rotation = env.sky_rotation();
        commands.entity(camera).insert((
            LitFor(env.id.clone()),
            EnvironmentMapLight {
                diffuse_map: server.load(assets::path(&env.sky.diffuse)),
                specular_map: server.load(assets::path(&env.sky.specular)),
                intensity: env.sky.intensity,
                rotation,
                ..default()
            },
            Exposure {
                ev100: env.exposure.unwrap_or(ROOM_EXPOSURE),
            },
            // The table fades into the room past arm's length, rather than ending; a garden
            // into its mist.
            DistanceFog {
                color: srgb(env.fog.color),
                falloff: FogFalloff::Linear {
                    start: env.fog.start,
                    end: env.fog.end,
                },
                ..default()
            },
        ));
        if headset {
            // The depth of everything first, so what is hidden is not painted: it is the painting
            // that a headset's millions of pixels cost.
            commands
                .entity(camera)
                .insert((Msaa::Sample4, DepthPrepass));
        } else {
            let focal = orbit.map_or(0.75, |o| o.radius);
            set_effects(&mut commands, camera, &graphics, focal, f_stops(env));
        }
        // A sky made as it is seen has its sun where the environment's is already.
        let (image, rotation) = match (&env.sky.clouds, &env.sky.backdrop) {
            (Some(_), _) => {
                let map = clouds.as_mut().map(|c| c.map(&mut images));
                (map, Quat::IDENTITY)
            }
            (None, Some(file)) => (Some(server.load(assets::path(file))), rotation),
            (None, None) => {
                commands.entity(camera).remove::<Skybox>();
                continue;
            }
        };
        commands.entity(camera).insert(Skybox {
            image,
            brightness: env.sky.backdrop_brightness,
            rotation,
        });
    }
}

/// Lights a camera that draws the picture on a game's card (`card_pictures.rs`, marked
/// `Apart`) as the table is lit in this environment: its sky's light and exposure, and the
/// effects a camera has by default, whatever the *Graphics* page has chosen; no mist and no
/// backdrop, which a picture of a board at arm's length would not show. And the sun for it, on
/// its own `layer`, with shadows.
pub(crate) fn light_picture(
    commands: &mut Commands,
    camera: Entity,
    env: &environment::Environment,
    server: &AssetServer,
    focal_distance: f32,
    layer: RenderLayers,
) -> Entity {
    sky_light(commands, camera, env, server);
    set_effects(
        commands,
        camera,
        &Graphics::default(),
        focal_distance,
        f_stops(env),
    );
    layer_sun(commands, "Sun of a card's picture", env, layer)
}

/// Everything of an environment that `light_picture` reads, for the key of a kept picture: the
/// rest of a place may change without its pictures being drawn again.
pub fn picture_light(env: &environment::Environment) -> String {
    let files = [&env.sky.diffuse, &env.sky.specular].map(|f| {
        let bytes = assets::FILES.iter().find(|(name, _)| name == f);
        (f, bytes.map(|(_, b)| b.len()))
    });
    format!(
        "{files:?} {} {:?} {:?} {:?} {:?} {:?} {}",
        env.sky.intensity,
        env.sky_rotation(),
        env.sun,
        env.sun_from(),
        env.key_light(),
        env.exposure,
        f_stops(env)
    )
}

/// Lights a camera that draws pieces of the table over the interface (`wheels.rs`, marked
/// `Apart`) as the table is lit in this environment: its sky's light and exposure, and
/// nothing else of a flat camera's but MSAA, since its picture is see-through round what it
/// draws. And the sun for it, on its own `layer`, with shadows.
pub(crate) fn light_overlay(
    commands: &mut Commands,
    camera: Entity,
    env: &environment::Environment,
    server: &AssetServer,
    layer: RenderLayers,
) -> Entity {
    sky_light(commands, camera, env, server);
    commands.entity(camera).insert(Msaa::Sample4);
    layer_sun(commands, "Sun of what lies over the interface", env, layer)
}

/// The sky's light and the exposure of this environment, on a camera apart from the table's.
fn sky_light(
    commands: &mut Commands,
    camera: Entity,
    env: &environment::Environment,
    server: &AssetServer,
) {
    commands.entity(camera).insert((
        EnvironmentMapLight {
            diffuse_map: server.load(assets::path(&env.sky.diffuse)),
            specular_map: server.load(assets::path(&env.sky.specular)),
            intensity: env.sky.intensity,
            rotation: env.sky_rotation(),
            ..default()
        },
        Exposure {
            ev100: env.exposure.unwrap_or(ROOM_EXPOSURE),
        },
    ));
}

/// This environment's light on the table (`Environment::key_light`) for what is on `layer`
/// alone, as a sun, with shadows.
fn layer_sun(
    commands: &mut Commands,
    name: &'static str,
    env: &environment::Environment,
    layer: RenderLayers,
) -> Entity {
    let key = env.key_light();
    let from = Vec3::from_array(key.from).normalize_or(Vec3::Y);
    commands
        .spawn((
            Name::new(name),
            DirectionalLight {
                illuminance: key.illuminance,
                color: key.color.map_or(Color::WHITE, srgb),
                shadow_maps_enabled: true,
                shadow_depth_bias: 0.002,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 1,
                minimum_distance: 0.05,
                maximum_distance: 4.0,
                ..default()
            }
            .build(),
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
            layer,
        ))
        .id()
}

/// The lens's aperture for this environment.
fn f_stops(env: &environment::Environment) -> f32 {
    env.camera.f_stops.unwrap_or(F_STOPS)
}

/// Puts on a flat camera the effects chosen, and takes off the others, with what each needs
/// (a prepass) or leaves behind (a jitter): each is added or removed whole, so a camera with
/// the defaults has what it has always had. MSAA is on only as the anti-aliasing, and the
/// shadows are filtered over time only with TAA.
fn set_effects(
    commands: &mut Commands,
    camera: Entity,
    graphics: &Graphics,
    focal_distance: f32,
    aperture_f_stops: f32,
) {
    let mut camera = commands.entity(camera);
    let aa = graphics.anti_aliasing;
    camera.insert((
        if aa == AntiAliasing::Msaa {
            Msaa::Sample4
        } else {
            Msaa::Off
        },
        if graphics.temporal() {
            ShadowFilteringMethod::Temporal
        } else {
            ShadowFilteringMethod::Gaussian
        },
    ));
    // Without bloom the camera has no high dynamic range target either, as `--no-bloom` has
    // always drawn it.
    if graphics.bloom {
        camera.insert(bloom());
    } else {
        camera.remove::<(Bloom, Hdr)>();
    }
    match graphics.ambient_occlusion {
        AmbientOcclusion::Off => {
            camera.remove::<(ScreenSpaceAmbientOcclusion, NormalPrepass)>();
        }
        level => {
            camera.insert(ScreenSpaceAmbientOcclusion {
                quality_level: match level {
                    AmbientOcclusion::Low => ScreenSpaceAmbientOcclusionQualityLevel::Low,
                    _ => ScreenSpaceAmbientOcclusionQualityLevel::High,
                },
                // At table scale: a stone, a cut line, the board's edge.
                radius: 0.02,
                constant_object_thickness: 0.004,
            });
        }
    }
    if graphics.temporal() {
        camera.insert(TemporalAntiAliasing::default());
    } else {
        camera.remove::<(
            TemporalAntiAliasing,
            TemporalJitter,
            MipBias,
            MotionVectorPrepass,
        )>();
    }
    if !graphics.wants_depth() {
        camera.remove::<DepthPrepass>();
    }
    if aa == AntiAliasing::Fxaa {
        camera.insert(Fxaa::default());
    } else {
        camera.remove::<Fxaa>();
    }
    if aa == AntiAliasing::Smaa {
        camera.insert(Smaa::default());
    } else {
        camera.remove::<Smaa>();
    }
    if graphics.depth_of_field {
        camera.insert(DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance,
            aperture_f_stops,
            ..default()
        });
    } else {
        camera.remove::<DepthOfField>();
    }
}

/// A camera that has the effects chosen: lit, and neither a headset's eye nor the pointer's.
type FlatCamera = (
    With<Camera3d>,
    With<LitFor>,
    Without<Apart>,
    Without<Headset>,
);

/// Gives the cameras already lit the effects as they are chosen now.
fn retune(
    mut commands: Commands,
    graphics: Res<Graphics>,
    chosen: Res<Chosen>,
    all: Res<Environments>,
    cameras: Query<(Entity, Option<&OrbitCamera>), FlatCamera>,
) {
    let Some(env) = all.chosen(&chosen) else {
        return;
    };
    for (camera, orbit) in &cameras {
        let focal = orbit.map_or(0.75, |o| o.radius);
        set_effects(&mut commands, camera, &graphics, focal, f_stops(env));
    }
}

/// Gives the sun the shadows chosen: none, or a shadow map of a size, and contact shadows; and
/// the lamps that cast shadows the same.
fn tune_sun(
    graphics: Res<Graphics>,
    mut map: ResMut<DirectionalLightShadowMap>,
    mut suns: Query<&mut DirectionalLight, With<Part>>,
    mut lamps: Query<(&LampLight, Option<&mut PointLight>, Option<&mut SpotLight>)>,
) {
    let shadows = graphics.shadows.map_size().is_some();
    for (lamp, point, spot) in &mut lamps {
        let casts = lamp.shadows && shadows;
        let contact = casts && graphics.contact_shadows;
        if let Some(mut point) = point {
            point.shadow_maps_enabled = casts;
            point.contact_shadows_enabled = contact;
        }
        if let Some(mut spot) = spot {
            spot.shadow_maps_enabled = casts;
            spot.contact_shadows_enabled = contact;
        }
    }
    if let Some(size) = graphics.shadows.map_size()
        && map.size != size
    {
        map.size = size;
    }
    for mut sun in &mut suns {
        let shadows = graphics.shadows.map_size().is_some();
        if sun.shadow_maps_enabled != shadows {
            sun.shadow_maps_enabled = shadows;
        }
        if sun.contact_shadows_enabled != graphics.contact_shadows {
            sun.contact_shadows_enabled = graphics.contact_shadows;
        }
    }
}

/// Keeps the depth of field focused on what the orbit camera looks at.
fn focus_on_orbit(mut cameras: Query<(&OrbitCamera, &mut DepthOfField), Changed<OrbitCamera>>) {
    for (orbit, mut dof) in &mut cameras {
        dof.focal_distance = orbit.radius;
    }
}

/// The assets a model is drawn from, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Models<'w> {
    files: Res<'w, Assets<Gltf>>,
    nodes: Res<'w, Assets<GltfNode>>,
    meshes: Res<'w, Assets<GltfMesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    /// The materials a shader of ours draws: a fire's (`flame.rs`).
    toons: ResMut<'w, Toons>,
    server: Res<'w, AssetServer>,
    images: ResMut<'w, Assets<Image>>,
    clouds: Option<ResMut<'w, Clouds>>,
}

/// The pictures a place's pools are drawn from: their ripples, what stands round them, and the sky over them,
/// with its clouds where it has any.
fn pictures_of_water(
    env: &Environment,
    given: &Reflection,
    server: &AssetServer,
    images: &mut Assets<Image>,
    clouds: Option<&mut Clouds>,
) -> [Handle<Image>; 3] {
    let sky = match (&env.sky.clouds, clouds) {
        (Some(_), Some(clouds)) => clouds.map(images),
        _ => {
            let file = env.sky.backdrop.as_ref().unwrap_or(&env.sky.specular);
            server.load(assets::path(file))
        }
    };
    let [ripples, picture] =
        [&given.ripples, &given.picture].map(|file| textures::load(server, file));
    [ripples, picture, sky]
}

/// Draws the model once its file has loaded: every node where it stands, but the cushion, the
/// pedestal and the seat beside it, which are kept as patterns for `furnish`.
fn spawn_model(
    mut commands: Commands,
    all: Res<Environments>,
    mut built: ResMut<Built>,
    mut models: Models,
) {
    let Some(handle) = built.loading.clone() else {
        return;
    };
    let (Some(file), Some(env)) = (models.files.get(&handle), all.get(&built.id)) else {
        return;
    };
    built.loading = None;

    // Each of the file's materials is only a name here: the environment says what it is.
    let names: HashMap<AssetId<GltfMaterial>, &str> = file
        .named_materials
        .iter()
        .map(|(name, handle)| (handle.id(), &**name))
        .collect();
    let mut made: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
    let mut unknown: HashSet<String> = HashSet::new();
    // Which materials are parts of a pool, and of which.
    let given = env.reflection.as_ref();
    let mut pools: HashMap<&str, Pond> = HashMap::new();
    if let Some(given) = given.filter(|_| !env.waters.is_empty()) {
        let clouds = models.clouds.as_deref_mut();
        let pictures = pictures_of_water(env, given, &models.server, &mut models.images, clouds);
        for water in &env.waters {
            for (name, part) in water.parts() {
                pools.insert(name, Pond::new(water, given, part, pictures.clone()));
            }
        }
    }
    let mut pieces_of = |node: &GltfNode, materials: &mut Assets<StandardMaterial>| -> Vec<Piece> {
        let Some(mesh) = node.mesh.as_ref().and_then(|m| models.meshes.get(m)) else {
            return Vec::new();
        };
        mesh.primitives
            .iter()
            .map(|primitive| {
                let name = primitive
                    .material
                    .as_ref()
                    .and_then(|m| names.get(&m.id()).copied())
                    .unwrap_or("");
                let material = made
                    .entry(name.to_string())
                    .or_insert_with(|| match env.materials.get(name) {
                        Some(spec) => {
                            let handle = models.toons.add_to_place(materials, &models.server, spec);
                            if let Some(flutters) = env.sway.get(name) {
                                models.toons.sway(&handle, *flutters);
                            }
                            if let Some(pond) = pools.get(name) {
                                models.toons.pool(&handle, pond.clone());
                            }
                            handle
                        }
                        None => {
                            unknown.insert(name.to_string());
                            materials.add(StandardMaterial::default())
                        }
                    })
                    .clone();
                Piece {
                    name: name.to_string(),
                    mesh: primitive.mesh.clone(),
                    material,
                    shadow: !env.shadows.none.iter().any(|n| n == name),
                }
            })
            .collect()
    };

    // The nodes no other node holds stand in the world; the rest hang from them.
    let children: HashSet<AssetId<GltfNode>> = file
        .nodes
        .iter()
        .filter_map(|n| models.nodes.get(n))
        .flat_map(|n| n.children.iter().map(Handle::id))
        .collect();
    let seat = env.seating.as_ref().map(|s| s.node.as_str());
    let stone = env.pedestal.as_ref();
    let mut cushion = Vec::new();
    let (mut pedestal, mut beside) = (Vec::new(), Vec::new());
    let mut todo: Vec<(Handle<GltfNode>, Option<Entity>)> = file
        .nodes
        .iter()
        .filter(|n| !children.contains(&n.id()))
        .map(|n| (n.clone(), None))
        .collect();
    while let Some((handle, parent)) = todo.pop() {
        let Some(node) = models.nodes.get(&handle) else {
            continue;
        };
        let pieces = pieces_of(node, &mut models.materials);
        if seat == Some(node.name.as_str()) {
            cushion = pieces;
            continue;
        }
        if let Some(stone) = stone {
            if stone.node == node.name {
                pedestal = pieces;
                continue;
            }
            if stone.seat == node.name {
                beside = pieces;
                continue;
            }
        }
        let mut entity = commands.spawn((
            Name::new(node.name.clone()),
            node.transform,
            Visibility::default(),
        ));
        match parent {
            Some(parent) => entity.insert(ChildOf(parent)),
            None => entity.insert((Part, InRoom(node.transform))),
        };
        if stone.is_some_and(|s| s.replaces.contains(&node.name)) {
            entity.insert(TableOnly);
        }
        let own = env.seating.as_ref().map(|s| &s.table);
        if own.is_some_and(|t| t.nodes.contains(&node.name)) {
            entity.insert(OfTable);
        }
        let floor = stone.and_then(|s| s.inlay.as_ref());
        if floor.is_some_and(|f| f.replaces.contains(&node.name)) {
            entity.insert(FloorOnly);
        }
        if floor.is_some_and(|f| f.brings.contains(&node.name)) {
            entity.insert((InlayOnly, Visibility::Hidden));
        }
        let entity = entity.id();
        spawn_pieces(&mut commands, entity, &pieces);
        todo.extend(node.children.iter().map(|c| (c.clone(), Some(entity))));
    }
    for name in unknown {
        warn!("{}: no material {name:?} for its model", env.id);
    }
    built.drifting = env
        .drift
        .iter()
        .filter_map(|(name, by)| Some((made.get(name)?.clone(), Vec2::from_array(*by))))
        .collect();
    built.flames = env
        .flames
        .iter()
        .filter_map(|name| {
            let handle = made.get(name)?;
            let still = models.materials.get(handle)?.emissive;
            Some((handle.clone(), still))
        })
        .collect();
    built.cushion = cushion;
    (built.pedestal, built.seat) = (pedestal, beside);
    built.laid = None;
}

fn spawn_pieces(commands: &mut Commands, parent: Entity, pieces: &[Piece]) {
    for piece in pieces {
        let mut part = commands.spawn((
            Mesh3d(piece.mesh.clone()),
            MeshMaterial3d(piece.material.clone()),
            ChildOf(parent),
        ));
        if !piece.shadow {
            part.insert(NotShadowCaster);
        }
    }
}

/// A part of the model something may take the place of: whether that is the table's, or the
/// floor's.
type Replaced = (
    &'static mut Visibility,
    Has<TableOnly>,
    Has<FloorOnly>,
    Has<InlayOnly>,
);

type MayBeReplaced = Or<(With<TableOnly>, With<FloorOnly>, With<InlayOnly>)>;

/// How many cushions there are when no game is on the table: two, facing each other.
const SEATS_WAITING: usize = 2;

/// Furnishes the place for the game on the table: a cushion for each of its seats, where the
/// place has cushions; or, for a board that stands on a pedestal in a place that has one, that
/// and a seat at each player's side of it, in place of the table and the cushions, with whatever
/// the game's look puts in the room (`sitters.rs`).
#[expect(
    clippy::too_many_arguments,
    reason = "a system takes each resource it changes as a parameter"
)]
fn furnish(
    mut commands: Commands,
    all: Res<Environments>,
    watch: Option<Res<WatchStatus>>,
    (stand, yet): (Res<BoardStand>, Res<NoTableYet>),
    mut built: ResMut<Built>,
    laid: Query<Entity, With<Furnished>>,
    mut parts: Query<Replaced, MayBeReplaced>,
    (mut room, size): (RoomParts, Res<TableSize>),
    mut figures: sitters::Figures,
    mut growing: limbs::Growing,
) {
    let Some(env) = all.get(&built.id) else {
        return;
    };
    let stone = env.pedestal.as_ref().filter(|_| !built.pedestal.is_empty());
    let seats = watch
        .as_deref()
        .and_then(|w| w.table.as_ref())
        .map_or(SEATS_WAITING, |t| t.info.seats.len().max(1));
    let wanted = match (&stand.0, stone) {
        (Some(stand), Some(_)) => Furniture::Pedestal(Box::new(stand.clone())),
        (None, Some(_)) if yet.0 => Furniture::Nothing,
        _ if built.cushion.is_empty() => return,
        _ => Furniture::Table(seats),
    };
    if built.laid.as_ref() == Some(&wanted) {
        return;
    }
    for entity in &laid {
        commands.entity(entity).despawn();
    }
    let floor = match (&wanted, stone) {
        (Furniture::Pedestal(stand), Some(said)) => {
            stand.inlay.as_ref().and_then(|(piece, seats)| {
                Some((piece, seats, stand.inlay(said, piece, size.measure())?))
            })
        }
        _ => None,
    };
    for (mut part, table, dais, brought) in &mut parts {
        let gone = (table && !matches!(wanted, Furniture::Table(_)))
            || (dais && floor.is_some())
            || (brought && floor.is_none());
        *part = if gone {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let (table, wide) = (size.measure(), size.wide);
    let size = table.size;
    let drawn = match (&wanted, stone) {
        (Furniture::Pedestal(stand), Some(said)) => stand.room(said, table),
        _ => DrawnAt::about(size),
    };
    room.draw_at(drawn, size, wide);
    let put = |commands: &mut Commands, name: String, at: Transform, pieces: &[Piece]| {
        let entity = commands
            .spawn((Name::new(name), Furnished, Part, at, Visibility::default()))
            .id();
        spawn_pieces(commands, entity, pieces);
        entity
    };
    match (&wanted, stone, &env.seating) {
        (Furniture::Pedestal(stand), Some(said), _) => {
            let at = stand.pedestal(said, table);
            let stone = put(&mut commands, "Pedestal".into(), at, &built.pedestal);
            commands.entity(stone).insert(Stood::Pedestal);
            if let Some((piece, seats, at)) = floor {
                let laid = put(&mut commands, "Inlay".into(), at, &[]);
                commands.entity(laid).insert(Stood::Inlay);
                sitters::lay(&mut commands, &mut figures, laid, piece, seats);
            }
            let places = stand.seats(said, table).into_iter().zip(&stand.sides);
            for (i, (at, side)) in places.enumerate() {
                // In its player's paint, what of it takes any.
                let pieces: Vec<Piece> = built
                    .seat
                    .iter()
                    .map(|piece| Piece {
                        material: said
                            .paint
                            .get(&piece.name)
                            .and_then(|share| figures.painted(&piece.material, side.paint, *share))
                            .unwrap_or_else(|| piece.material.clone()),
                        ..piece.clone()
                    })
                    .collect();
                // What of it is alive is not the stone's to draw.
                let part = |piece: &Piece| said.alive.as_ref()?.part(&piece.name);
                let (living, stone): (Vec<Piece>, Vec<Piece>) =
                    pieces.into_iter().partition(|p| part(p).is_some());
                let seat = put(&mut commands, format!("Seat {}", i + 1), at, &stone);
                if let Some(alive) = &said.alive {
                    let parts = living
                        .iter()
                        .filter_map(|p| Some((part(p)?, p.mesh.clone(), figures.of(&p.material)?)))
                        .collect();
                    limbs::grow(&mut commands, &mut growing, seat, side.seat, alive, parts);
                }
                let taken = side.sitter.is_some();
                commands
                    .entity(seat)
                    .insert((StoneSeat { taken }, Stood::Seat(i)));
                if let Some(sitter) = &side.sitter {
                    let on = Vec3::from_array(said.sits);
                    sitters::sit(&mut commands, &mut figures, seat, side.seat, sitter, on);
                }
            }
        }
        (Furniture::Table(seats), _, Some(seating)) => {
            for (i, at) in seating.cushions(*seats, size, wide).into_iter().enumerate() {
                let name = format!("Cushion of seat {}", i + 1);
                let cushion = put(&mut commands, name, at, &built.cushion);
                commands.entity(cushion).insert(Stood::Seat(i));
            }
        }
        _ => {}
    }
    built.laid = Some(wanted);
    built.sized = (table, wide);
}

/// Moves what stands round a board, on a pedestal or on the place's own table, and draws the room, as the table
/// is made larger or smaller (`table_size.rs`): nothing is made again, so it may change every frame.
fn move_out(
    all: Res<Environments>,
    size: Res<TableSize>,
    mut built: ResMut<Built>,
    mut stood: Query<(&Stood, &mut Transform), Without<InRoom>>,
    mut room: RoomParts,
) {
    let now = (size.measure(), size.wide);
    if built.sized == now {
        return;
    }
    let Some(env) = all.get(&built.id) else {
        return;
    };
    let (table, wide) = now;
    let size = table.size;
    // The seats, what is under the board, what is in the floor, and how the room is drawn.
    let (seats, under, laid, drawn) = match (&built.laid, &env.pedestal, &env.seating) {
        (Some(Furniture::Pedestal(stand)), Some(said), _) => (
            stand.seats(said, table),
            Some(stand.pedestal(said, table)),
            (stand.inlay.as_ref()).and_then(|(piece, _)| stand.inlay(said, piece, table)),
            stand.room(said, table),
        ),
        (Some(Furniture::Table(seats)), _, Some(seating)) => (
            seating.cushions(*seats, size, wide),
            None,
            None,
            DrawnAt::about(size),
        ),
        // A place with nothing but what the board lies on.
        (None, None, None) => (Vec::new(), None, None, DrawnAt::about(size)),
        _ => return,
    };
    for (what, mut at) in &mut stood {
        let to = match what {
            Stood::Pedestal => under,
            Stood::Inlay => laid,
            Stood::Seat(i) => seats.get(*i).copied(),
        };
        if let Some(to) = to {
            *at = to;
        }
    }
    room.draw_at(drawn, size, wide);
    built.sized = now;
}

/// A thing of the room, and its light, if it is a lamp.
type RoomPart = (
    &'static InRoom,
    &'static mut Transform,
    Has<OfTable>,
    Option<&'static mut LampLight>,
    Option<&'static mut PointLight>,
    Option<&'static mut SpotLight>,
);

/// Everything of the room that is drawn smaller with it.
#[derive(bevy::ecs::system::SystemParam)]
struct RoomParts<'w, 's> {
    parts: Query<'w, 's, RoomPart>,
}

impl RoomParts<'_, '_> {
    /// Draws the room so, about a table `size` times as large as it is made, its own table `wide` times wider
    /// than it is made, and as high. A lamp so much nearer has so much less power, that it lights what it did as
    /// brightly.
    fn draw_at(&mut self, room: DrawnAt, size: f32, wide: f32) {
        for (made, mut at, of_table, lamp, point, spot) in &mut self.parts {
            let mut drawn = made.at(room);
            if of_table {
                let by = Vec3::new(wide, 1.0, wide);
                drawn.translation *= by;
                drawn.scale *= by;
            }
            at.set_if_neq(drawn);
            let Some(mut lamp) = lamp else {
                continue;
            };
            let by = room.by;
            let [lumens, range, radius] = lamp.said;
            let higher = lamp.pool.map_or(1.0, |[high, ..]| 1.0 + room.raised / high);
            let lumens = lumens * by * by * higher * higher;
            let (range, radius) = (range * by, radius * by);
            lamp.lumens = lumens;
            if let Some(mut point) = point {
                (point.intensity, point.range, point.radius) = (lumens, range, radius);
            }
            if let Some(mut spot) = spot {
                (spot.intensity, spot.range, spot.radius) = (lumens, range, radius);
                if let Some([_, inner, outer]) = lamp.pool {
                    let wide = |angle: f32| (angle.tan() * size / higher).atan();
                    (spot.inner_angle, spot.outer_angle) = (wide(inner), wide(outer));
                }
            }
        }
    }
}

/// Leaves out a seat that stands between a camera and the board: a player who looks across it
/// from low down sees the board, and not the back of their own seat.
fn clear_the_view(
    all: Res<Environments>,
    built: Res<Built>,
    cameras: Query<&GlobalTransform, (With<Camera3d>, With<LitFor>)>,
    mut seats: Query<(&Transform, &StoneSeat, &mut Visibility)>,
) {
    let Some(Furniture::Pedestal(stand)) = &built.laid else {
        return;
    };
    let Some(said) = all.get(&built.id).and_then(|e| e.pedestal.as_ref()) else {
        return;
    };
    for (at, seat, mut shown) in &mut seats {
        let hides =
            |eye: &GlobalTransform| stand.in_the_way(said, at, seat.taken, eye.translation());
        let wanted = if cameras.iter().any(hides) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        shown.set_if_neq(wanted);
    }
}

/// Moves the textures that move: water's ripples.
fn drift(time: Res<Time>, built: Res<Built>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (handle, by) in &built.drifting {
        if let Some(mut material) = materials.get_mut(handle) {
            let moved = material.uv_transform.translation + *by * time.delta_secs();
            // Kept small: a texture repeats, and a large number loses the fraction.
            material.uv_transform.translation = moved.fract_gl();
        }
    }
}

/// Makes the lamps that are flames waver, and the glow of the materials that are theirs.
fn flicker(
    time: Res<Time>,
    built: Res<Built>,
    weather: Res<Weather>,
    mut lamps: Query<(&LampLight, Option<&mut PointLight>, Option<&mut SpotLight>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = time.elapsed_secs();
    let lit = weather.lit(LAMPS_LEFT);
    for (lamp, point, spot) in &mut lamps {
        if lamp.flicker <= 0.0 {
            continue;
        }
        let lumens = lamp.lumens * lit * (1.0 + lamp.flicker * environment::flicker(t, lamp.seed));
        if let Some(mut point) = point {
            point.intensity = lumens;
        }
        if let Some(mut spot) = spot {
            spot.intensity = lumens;
        }
    }
    if built.flicker > 0.0 {
        let by = 1.0 + built.flicker * environment::flicker(t, 0.5);
        for (handle, still) in &built.flames {
            if let Some(mut material) = materials.get_mut(handle) {
                material.emissive = *still * by;
            }
        }
    }
}

/// A storm over the table (`sea.rs`), as the room's light is told of it: how dark it makes the
/// room (0 not at all, 1 as dark as a storm does, more where the light itself is drawn out of
/// it), and its lightning, how bright (0 to 1) and where it comes from; and how far the lights
/// are down for what awakens (`awakening.rs`; 0 to 1), and the paint they take then, linear. None
/// of it, the room is as its environment says.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    pub dark: f32,
    pub flash: f32,
    pub from: Vec3,
    pub dimmed: f32,
    pub paint: Vec3,
}

/// How much is left in the darkest of a storm of the sun, of the lamps, of the sky's light on
/// the table and of the sky and the mist behind it.
const SUN_LEFT: f32 = 0.18;
const LAMPS_LEFT: f32 = 0.34;
const SKY_LEFT: f32 = 0.30;
const BEHIND_LEFT: f32 = 0.22;
/// How bright lightning is on the table at its brightest, against the environment's own light.
const FLASH: f32 = 2.6;
/// How dark the lights that are down for what awakens have the room, against a storm; how far they
/// take its paint; and how bright the light of that is that comes from everywhere, against what the
/// environment's own light is on the table.
const DOWN: f32 = 0.88;
const PAINTED: f32 = 0.60;
const FILLS: f32 = 0.024;

impl Weather {
    /// How much is left of a light of which `left` is in the darkest of a storm.
    fn lit(&self, left: f32) -> f32 {
        (1.0 - self.dark.max(self.dimmed * DOWN) * (1.0 - left)).max(0.0)
    }

    /// The paint as a light has it: as bright as any, however dark the paint is.
    fn glow(&self) -> Vec3 {
        self.paint / self.paint.max_element().max(1e-3)
    }

    /// The color of one of the room's lights now, as bright as its own is.
    fn tinted(&self, own: Color) -> Color {
        if self.dimmed <= 0.0 {
            return own;
        }
        let luma = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let own = own.to_linear().to_vec3();
        let glow = self.glow();
        // A deep blue as bright as a white would be far beyond what a lamp gives.
        let glow = glow * (luma(own) / luma(glow).max(1e-3)).min(2.0);
        let [red, green, blue] = own.lerp(glow, self.dimmed * PAINTED).to_array();
        Color::linear_rgb(red, green, blue)
    }
}

/// The light of the lightning, there while a storm is.
#[derive(Component)]
struct Lightning;

/// What of a camera a storm darkens.
type Darkened = (
    &'static mut EnvironmentMapLight,
    Option<&'static mut Skybox>,
    Option<&'static mut DistanceFog>,
);

/// Darkens the room for a storm or for what awakens, and lights it with the lightning and with the
/// paint of that: every light of the environment is what the environment says it is, less what is
/// taken of it, so nothing is left of a storm that has passed.
#[allow(clippy::too_many_arguments)]
fn darken(
    mut commands: Commands,
    weather: Res<Weather>,
    chosen: Res<Chosen>,
    all: Res<Environments>,
    graphics: Res<Graphics>,
    mut suns: Query<&mut DirectionalLight, (With<Part>, Without<Lightning>)>,
    mut lamps: Query<(&LampLight, Option<&mut PointLight>, Option<&mut SpotLight>)>,
    mut cameras: Query<Darkened, (With<Camera3d>, Without<Apart>)>,
    mut lightning: Query<(Entity, &mut DirectionalLight, &mut Transform), With<Lightning>>,
    mut everywhere: ResMut<GlobalAmbientLight>,
) {
    let Some(env) = all.chosen(&chosen) else {
        return;
    };
    for mut sun in &mut suns {
        sun.illuminance = env.sun.illuminance * weather.lit(SUN_LEFT);
        sun.color = weather.tinted(env.sun.color.map_or(Color::WHITE, srgb));
    }
    for (lamp, point, spot) in &mut lamps {
        // How bright a lamp is that wavers, `flicker` says.
        let lumens = (lamp.flicker <= 0.0).then(|| lamp.lumens * weather.lit(LAMPS_LEFT));
        let color = weather.tinted(lamp.color);
        if let Some(mut point) = point {
            point.intensity = lumens.unwrap_or(point.intensity);
            point.color = color;
        }
        if let Some(mut spot) = spot {
            spot.intensity = lumens.unwrap_or(spot.intensity);
            spot.color = color;
        }
    }
    let [red, green, blue] = weather.glow().to_array();
    *everywhere = GlobalAmbientLight {
        color: Color::linear_rgb(red, green, blue),
        brightness: env.key_light().illuminance * FILLS * weather.dimmed,
        ..default()
    };
    let behind = weather.lit(BEHIND_LEFT);
    for (mut sky, backdrop, fog) in &mut cameras {
        sky.intensity = env.sky.intensity * weather.lit(SKY_LEFT);
        if let Some(mut backdrop) = backdrop {
            backdrop.brightness = env.sky.backdrop_brightness * behind;
        }
        if let Some(mut fog) = fog {
            let mist = weather.tinted(srgb(env.fog.color)).to_linear();
            fog.color =
                Color::linear_rgb(mist.red * behind, mist.green * behind, mist.blue * behind);
        }
    }
    if *weather == Weather::default() {
        for (light, ..) in &lightning {
            commands.entity(light).despawn();
        }
        return;
    }
    let bright = env.key_light().illuminance * FLASH * weather.flash;
    let aim = Transform::from_translation(weather.from.normalize_or(Vec3::Y))
        .looking_at(Vec3::ZERO, Vec3::X);
    if let Some((_, mut light, mut at)) = lightning.iter_mut().next() {
        light.illuminance = bright;
        *at = aim;
        return;
    }
    commands.spawn((
        Name::new("Lightning's light"),
        Lightning,
        DirectionalLight {
            illuminance: bright,
            color: Color::srgb(0.78, 0.87, 1.0),
            shadow_maps_enabled: graphics.shadows.map_size().is_some(),
            shadow_depth_bias: 0.002,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.05,
            maximum_distance: 3.0,
            ..default()
        }
        .build(),
        aim,
    ));
}

/// The environment a camera is lit for, for tests elsewhere.
#[cfg(test)]
pub fn lit_for(world: &World, camera: Entity) -> Option<String> {
    world.get::<LitFor>(camera).map(|l| l.0.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Side;
    use crate::graphics::Shadows;
    use crate::net::api::{Board, Game, GameInfo, GameState, SeatDef};
    use crate::net::session::Opened;
    use crate::rig::Rigs;
    use crate::table::Table;

    fn app(chosen: &str) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_asset::<Gltf>()
            .init_asset::<GltfNode>()
            .init_asset::<GltfMesh>()
            .init_resource::<Environments>()
            .init_resource::<Reach>()
            .init_resource::<WatchStatus>()
            .init_resource::<Toons>()
            .init_resource::<Rigs>()
            .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
            .init_asset::<limbs::WetMaterial>()
            .init_resource::<limbs::Bound>()
            .insert_resource(Chosen(chosen.into()));
        app
    }

    /// A game with this many seats on the table.
    fn table_of(seats: u32) -> Table {
        Table::new(Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: (1..=seats)
                    .map(|seat| SeatDef {
                        seat,
                        color: format!("c{seat}"),
                        label: String::new(),
                        colors: vec![],
                    })
                    .collect(),
                board: Board {
                    kind: "grid".into(),
                    positions: vec![],
                    boards: vec![],
                    regions: Default::default(),
                },
                actions: vec![],
                goals: vec![],
                pieces: vec![],
                counters: vec![],
                opening: None,
                reserves: Default::default(),
                cards: None,
                engine: String::new(),
                clients: Vec::new(),
                endings: Default::default(),
                start: None,
                preview: Default::default(),
                sample_view: None,
                display: None,
            },
            game: Game {
                game_def_id: "g".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: None,
                reservations: vec![],
                seats: vec![],
            },
            state: GameState::default(),
            bots: vec![],
            factions: Default::default(),
        })
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    /// How bright each of the room's lights is, by its entity: the sun and the lamps.
    fn lights(app: &mut App) -> Vec<(Entity, f32)> {
        let mut suns = app
            .world_mut()
            .query_filtered::<(Entity, &DirectionalLight), Without<Lightning>>();
        let mut all: Vec<_> = suns
            .iter(app.world())
            .map(|(e, l)| (e, l.illuminance))
            .collect();
        let mut lamps = app.world_mut().query::<(Entity, &PointLight)>();
        all.extend(lamps.iter(app.world()).map(|(e, l)| (e, l.intensity)));
        let mut lamps = app.world_mut().query::<(Entity, &SpotLight)>();
        all.extend(lamps.iter(app.world()).map(|(e, l)| (e, l.intensity)));
        let mut skies = app.world_mut().query::<(Entity, &EnvironmentMapLight)>();
        all.extend(skies.iter(app.world()).map(|(e, l)| (e, l.intensity)));
        all.sort_by_key(|(e, _)| *e);
        all
    }

    /// However small the room is drawn round its table, a camera over the board, near or far, has slices
    /// of depth to sort the lamps into.
    #[test]
    fn a_camera_close_to_the_board_of_the_smallest_room_is_lit_by_its_lamps() {
        use bevy::light::cluster::assign::calculate_cluster_factors;
        let mut bevys_own_fails = false;
        for env in Environments::built_in().0 {
            if env.lamps.is_empty() {
                continue;
            }
            let mut app = app(&env.id);
            let camera = app.world_mut().spawn(Camera3d::default()).id();
            app.update();
            let slices = |config: &ClusterConfig| match config {
                ClusterConfig::FixedZ {
                    z_slices, z_config, ..
                } => (z_config.first_slice_depth, *z_slices as f32),
                other => panic!("{other:?}"),
            };
            let (first, count) = slices(app.world().get(camera).unwrap());
            let size = 1.0 / environment::MOST_LARGER;
            for (away, pitch) in [(0.1, 80.0), (0.3, 20.0), (0.85, 48.0), (3.0, 30.0)] {
                let pitch = f32::to_radians(pitch);
                let eye = Vec3::new(0.0, pitch.sin(), pitch.cos()) * away;
                let ahead = -eye.normalize();
                let farthest = (env.lamps.iter())
                    .map(|l| (Vec3::from_array(l.at) * size - eye).dot(ahead) + l.range * size)
                    .fold(f32::MIN, f32::max);
                let far = farthest.max(first);
                assert!(
                    calculate_cluster_factors(first, far, count, false).is_finite(),
                    "{}: from {away} m the lamps reach {farthest} m",
                    env.id
                );
                bevys_own_fails |= farthest < slices(&ClusterConfig::default()).0;
            }
        }
        assert!(bevys_own_fails, "Bevy's own would do: `lamp_slices` can go");
    }

    #[test]
    fn a_storm_darkens_every_place_lights_it_with_lightning_and_leaves_nothing_behind() {
        for env in Environments::built_in().0 {
            // A light that wavers is never the same twice.
            if env.lamps.iter().any(|l| l.flicker > 0.0) {
                continue;
            }
            let id = env.id.clone();
            let mut app = app(&id);
            app.world_mut().spawn(Camera3d::default());
            app.update();
            app.update();
            let before = lights(&mut app);
            assert!(before.iter().any(|(_, l)| *l > 0.0), "{id}");

            *app.world_mut().resource_mut::<Weather>() = Weather {
                dark: 1.0,
                flash: 0.5,
                from: Vec3::new(0.1, 0.3, -0.1),
                ..default()
            };
            app.update();
            for ((_, was), (_, is)) in before.iter().zip(lights(&mut app)) {
                assert!(is < *was || *was == 0.0, "{id}: {is} against {was}");
            }
            let mut q = app
                .world_mut()
                .query_filtered::<&DirectionalLight, With<Lightning>>();
            assert!(q.single(app.world()).unwrap().illuminance > 0.0, "{id}");

            *app.world_mut().resource_mut::<Weather>() = Weather::default();
            app.update();
            assert_eq!(lights(&mut app), before, "{id}: as it was");
            assert_eq!(count::<Lightning>(&mut app), 0, "{id}");
        }
    }

    #[test]
    fn the_lights_go_down_for_what_awakens_take_its_paint_and_come_back() {
        for env in Environments::built_in().0 {
            if env.lamps.iter().any(|l| l.flicker > 0.0) {
                continue;
            }
            let id = env.id.clone();
            let mut app = app(&id);
            app.world_mut().spawn(Camera3d::default());
            app.update();
            app.update();
            let before = lights(&mut app);
            let colors = |app: &mut App| -> Vec<Vec3> {
                let world = app.world_mut();
                let mut suns = world.query_filtered::<&DirectionalLight, Without<Lightning>>();
                let mut out: Vec<Color> = suns.iter(world).map(|s| s.color).collect();
                let mut spots = world.query::<&SpotLight>();
                out.extend(spots.iter(world).map(|s| s.color));
                out.iter().map(|c| c.to_linear().to_vec3()).collect()
            };
            let own = colors(&mut app);
            let green = |c: &Vec3| c.y / c.element_sum();

            app.insert_resource(Weather {
                dimmed: 1.0,
                paint: Vec3::new(0.0, 0.2, 0.05),
                ..default()
            });
            app.update();
            for ((_, was), (_, is)) in before.iter().zip(lights(&mut app)) {
                assert!(is < *was || *was == 0.0, "{id}: {is} against {was}");
            }
            for (was, is) in own.iter().zip(colors(&mut app)) {
                assert!(green(&is) > green(was) + 0.1, "{id}: {is} from {was}");
            }
            let everywhere = app.world().resource::<GlobalAmbientLight>();
            assert!(everywhere.brightness > 0.0, "{id}");
            assert!(green(&everywhere.color.to_linear().to_vec3()) > 0.7);

            app.insert_resource(Weather::default());
            app.update();
            assert_eq!(lights(&mut app), before, "{id}: as it was");
            assert_eq!(colors(&mut app), own, "{id}");
            let everywhere = app.world().resource::<GlobalAmbientLight>();
            assert_eq!(everywhere.brightness, 0.0, "{id}: no light from nowhere");
        }
    }

    #[test]
    fn the_plain_table_is_a_sun_and_a_top_and_another_place_replaces_them() {
        let mut app = app(environment::DEFAULT);
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        app.update();
        app.update();
        assert_eq!(count::<DirectionalLight>(&mut app), 1);
        assert_eq!(count::<Part>(&mut app), 2, "the sun and the table top");
        assert_eq!(lit_for(app.world(), camera).as_deref(), Some("room"));
        assert!(app.world().get::<Skybox>(camera).is_none());
        assert_eq!(app.world().resource::<Reach>().0, OrbitCamera::MAX_RADIUS);

        app.world_mut().resource_mut::<Chosen>().0 = "garden".into();
        app.update();
        app.update();
        assert_eq!(count::<DirectionalLight>(&mut app), 1, "one sun at a time");
        assert_eq!(lit_for(app.world(), camera).as_deref(), Some("garden"));
        assert!(app.world().get::<Skybox>(camera).is_some(), "a sky to see");
        let garden = Environments::built_in().get("garden").unwrap().clone();
        assert_eq!(app.world().resource::<Reach>().0, garden.camera.max_radius);
        let sun = app
            .world_mut()
            .query::<&DirectionalLight>()
            .single(app.world())
            .unwrap();
        assert_eq!(sun.illuminance, garden.sun.illuminance);
    }

    #[test]
    fn every_places_sky_is_loaded_before_the_table_stands_there() {
        let mut app = app(environment::DEFAULT);
        app.update();
        let kept = &app.world().resource::<Skies>().0;
        let server = app.world().resource::<AssetServer>();
        for env in Environments::built_in().0 {
            for file in [&env.sky.diffuse, &env.sky.specular] {
                let id = server
                    .get_handle::<Image>(assets::path(file))
                    .map(|h| h.id());
                assert!(
                    id.is_some_and(|id| kept.iter().any(|k| k.id() == id)),
                    "{} of {} is kept",
                    file,
                    env.id
                );
            }
        }
    }

    #[test]
    fn a_camera_made_later_is_lit_too() {
        let mut app = app(environment::DEFAULT);
        app.update();
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        app.update();
        app.update();
        assert!(app.world().get::<EnvironmentMapLight>(camera).is_some());
        assert!(app.world().get::<DistanceFog>(camera).is_some());
    }

    #[test]
    fn an_eye_of_a_headset_is_lit_but_nothing_works_on_its_picture() {
        let mut app = app("garden");
        let flat = app.world_mut().spawn(Camera3d::default()).id();
        let eye = app.world_mut().spawn((Camera3d::default(), Headset)).id();
        app.update();
        app.update();
        let world = app.world();
        for camera in [flat, eye] {
            assert!(world.get::<EnvironmentMapLight>(camera).is_some());
            assert!(world.get::<DistanceFog>(camera).is_some());
            assert!(world.get::<Skybox>(camera).is_some());
        }
        assert!(world.get::<TemporalAntiAliasing>(flat).is_some());
        assert!(world.get::<DepthOfField>(flat).is_some());
        assert!(world.get::<TemporalAntiAliasing>(eye).is_none());
        assert!(world.get::<ScreenSpaceAmbientOcclusion>(eye).is_none());
        assert!(world.get::<DepthOfField>(eye).is_none());
        assert_eq!(world.get::<Msaa>(eye), Some(&Msaa::Sample4));
        assert!(world.get::<DepthPrepass>(eye).is_some());
    }

    /// The effects a flat camera has, as names, for comparing.
    fn effects_of(app: &App, camera: Entity) -> Vec<&'static str> {
        let w = app.world();
        let mut has = Vec::new();
        let mut note = |name, yes: bool| {
            if yes {
                has.push(name)
            }
        };
        note("taa", w.get::<TemporalAntiAliasing>(camera).is_some());
        note("jitter", w.get::<TemporalJitter>(camera).is_some());
        note("mip", w.get::<MipBias>(camera).is_some());
        note("motion", w.get::<MotionVectorPrepass>(camera).is_some());
        note("depth", w.get::<DepthPrepass>(camera).is_some());
        note("normals", w.get::<NormalPrepass>(camera).is_some());
        note(
            "ssao",
            w.get::<ScreenSpaceAmbientOcclusion>(camera).is_some(),
        );
        note("dof", w.get::<DepthOfField>(camera).is_some());
        note("bloom", w.get::<Bloom>(camera).is_some());
        note("hdr", w.get::<Hdr>(camera).is_some());
        note("fxaa", w.get::<Fxaa>(camera).is_some());
        note("smaa", w.get::<Smaa>(camera).is_some());
        has
    }

    fn settle(app: &mut App) {
        app.update();
        app.update();
    }

    #[test]
    fn by_default_a_camera_has_what_it_has_always_had() {
        let mut app = app(environment::DEFAULT);
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        settle(&mut app);
        assert_eq!(
            effects_of(&app, camera),
            [
                "taa", "jitter", "mip", "motion", "depth", "normals", "ssao", "dof", "bloom", "hdr"
            ]
        );
        let world = app.world();
        assert_eq!(world.get::<Msaa>(camera), Some(&Msaa::Off));
        assert_eq!(
            world.get::<ShadowFilteringMethod>(camera),
            Some(&ShadowFilteringMethod::Temporal)
        );
        let ssao = world.get::<ScreenSpaceAmbientOcclusion>(camera).unwrap();
        assert_eq!(
            ssao.quality_level,
            ScreenSpaceAmbientOcclusionQualityLevel::High
        );
        assert!(world.resource::<BloomOn>().0);
        let sun = app
            .world_mut()
            .query::<&DirectionalLight>()
            .single(app.world())
            .unwrap();
        assert!(sun.shadow_maps_enabled && sun.contact_shadows_enabled);
        assert_eq!(
            app.world().resource::<DirectionalLightShadowMap>().size,
            2048
        );
    }

    #[test]
    fn a_change_of_graphics_is_made_to_the_camera_at_once() {
        let mut app = app(environment::DEFAULT);
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        settle(&mut app);

        // FXAA with no ambient occlusion, depth of field or bloom: nothing of the rest is left
        // behind, not the jitter, the prepasses nor the high dynamic range target.
        *app.world_mut().resource_mut::<Graphics>() = Graphics {
            ambient_occlusion: AmbientOcclusion::Off,
            anti_aliasing: AntiAliasing::Fxaa,
            depth_of_field: false,
            bloom: false,
            ..Graphics::default()
        };
        settle(&mut app);
        assert_eq!(effects_of(&app, camera), ["fxaa"]);
        let world = app.world();
        assert_eq!(world.get::<Msaa>(camera), Some(&Msaa::Off));
        assert_eq!(
            world.get::<ShadowFilteringMethod>(camera),
            Some(&ShadowFilteringMethod::Gaussian),
            "filtered over time only with TAA"
        );
        assert!(!world.resource::<BloomOn>().0, "the glow is tuned for none");

        // SMAA, and low ambient occlusion, which brings its prepasses.
        *app.world_mut().resource_mut::<Graphics>() = Graphics {
            ambient_occlusion: AmbientOcclusion::Low,
            anti_aliasing: AntiAliasing::Smaa,
            ..Graphics::default()
        };
        settle(&mut app);
        assert_eq!(
            effects_of(&app, camera),
            ["depth", "normals", "ssao", "dof", "bloom", "hdr", "smaa"]
        );
        assert_eq!(
            app.world()
                .get::<ScreenSpaceAmbientOcclusion>(camera)
                .unwrap()
                .quality_level,
            ScreenSpaceAmbientOcclusionQualityLevel::Low
        );
        assert!(app.world().resource::<BloomOn>().0);

        // MSAA: four samples, and none of what needs it off.
        *app.world_mut().resource_mut::<Graphics>() = Graphics {
            anti_aliasing: AntiAliasing::Msaa,
            ..Graphics::default()
        }
        .sanitized();
        settle(&mut app);
        assert_eq!(effects_of(&app, camera), ["dof", "bloom", "hdr"]);
        assert_eq!(app.world().get::<Msaa>(camera), Some(&Msaa::Sample4));

        // And back to the defaults: as at the start.
        *app.world_mut().resource_mut::<Graphics>() = Graphics::default();
        settle(&mut app);
        assert_eq!(
            effects_of(&app, camera),
            [
                "taa", "jitter", "mip", "motion", "depth", "normals", "ssao", "dof", "bloom", "hdr"
            ]
        );
        assert_eq!(app.world().get::<Msaa>(camera), Some(&Msaa::Off));
    }

    #[test]
    fn depth_of_field_is_focused_where_the_camera_looks_when_it_comes_back() {
        let mut app = app(environment::DEFAULT);
        let orbit = OrbitCamera {
            radius: 1.3,
            ..default()
        };
        let camera = app.world_mut().spawn((Camera3d::default(), orbit)).id();
        settle(&mut app);
        app.world_mut().resource_mut::<Graphics>().depth_of_field = false;
        settle(&mut app);
        assert!(app.world().get::<DepthOfField>(camera).is_none());
        app.world_mut().resource_mut::<Graphics>().depth_of_field = true;
        settle(&mut app);
        let dof = app.world().get::<DepthOfField>(camera).unwrap();
        assert_eq!(dof.focal_distance, 1.3);
    }

    #[test]
    fn a_camera_made_after_a_change_has_the_effects_chosen() {
        let mut app = app(environment::DEFAULT);
        settle(&mut app);
        app.world_mut().resource_mut::<Graphics>().anti_aliasing = AntiAliasing::Fxaa;
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        settle(&mut app);
        assert!(effects_of(&app, camera).contains(&"fxaa"));
        assert!(!effects_of(&app, camera).contains(&"taa"));
    }

    #[test]
    fn a_headset_s_eyes_and_the_pointer_s_camera_are_left_as_they_are() {
        let mut app = app(environment::DEFAULT);
        let eye = app.world_mut().spawn((Camera3d::default(), Headset)).id();
        let hand = app.world_mut().spawn((Camera3d::default(), Apart)).id();
        settle(&mut app);
        *app.world_mut().resource_mut::<Graphics>() = Graphics {
            ambient_occlusion: AmbientOcclusion::Off,
            anti_aliasing: AntiAliasing::Fxaa,
            ..Graphics::default()
        };
        settle(&mut app);
        // Its own, whatever is chosen: the depth it finds before it paints.
        assert_eq!(effects_of(&app, eye), ["depth"]);
        assert_eq!(app.world().get::<Msaa>(eye), Some(&Msaa::Sample4));
        assert_eq!(effects_of(&app, hand), Vec::<&str>::new());
    }

    #[test]
    fn a_headset_run_keeps_the_glow_tuned_for_none() {
        let mut app = app(environment::DEFAULT);
        app.insert_resource(HeadsetRun)
            .insert_resource(BloomOn(false));
        settle(&mut app);
        assert!(!app.world().resource::<BloomOn>().0);
        app.world_mut().resource_mut::<Graphics>().depth_of_field = false;
        settle(&mut app);
        assert!(
            !app.world().resource::<BloomOn>().0,
            "not turned on by a change"
        );
    }

    #[test]
    fn the_sun_s_shadows_follow_the_choice() {
        let mut app = app(environment::DEFAULT);
        settle(&mut app);
        let sun = |app: &mut App| {
            let light = app
                .world_mut()
                .query::<&DirectionalLight>()
                .single(app.world())
                .unwrap();
            (light.shadow_maps_enabled, light.contact_shadows_enabled)
        };
        let size = |app: &App| app.world().resource::<DirectionalLightShadowMap>().size;
        assert_eq!(sun(&mut app), (true, true));

        *app.world_mut().resource_mut::<Graphics>() = Graphics {
            shadows: Shadows::High,
            contact_shadows: false,
            ..Graphics::default()
        };
        settle(&mut app);
        assert_eq!((sun(&mut app), size(&app)), ((true, false), 4096));

        app.world_mut().resource_mut::<Graphics>().shadows = Shadows::Low;
        settle(&mut app);
        assert_eq!(size(&app), 1024);

        app.world_mut().resource_mut::<Graphics>().shadows = Shadows::Off;
        settle(&mut app);
        assert_eq!(sun(&mut app), (false, false));

        // A place chosen later is built as the shadows are chosen.
        app.world_mut().resource_mut::<Chosen>().0 = "garden".into();
        settle(&mut app);
        assert_eq!(sun(&mut app), (false, false));
    }

    #[test]
    fn a_place_s_lamps_are_lit_and_cast_shadows_as_chosen_and_go_with_it() {
        let mut app = app("sanctum");
        settle(&mut app);
        let sanctum = Environments::built_in().get("sanctum").unwrap().clone();
        let spots = sanctum.lamps.iter().filter(|l| l.aim.is_some()).count();
        assert_eq!(count::<SpotLight>(&mut app), spots);
        assert_eq!(count::<PointLight>(&mut app), sanctum.lamps.len() - spots);
        let casting = |app: &mut App| {
            app.world_mut()
                .query::<&SpotLight>()
                .iter(app.world())
                .filter(|s| s.shadow_maps_enabled)
                .count()
        };
        assert_eq!(casting(&mut app), 1, "the spot over the table");
        app.world_mut().resource_mut::<Graphics>().shadows = Shadows::Off;
        settle(&mut app);
        assert_eq!(casting(&mut app), 0, "no shadows chosen, none cast");
        app.world_mut().resource_mut::<Graphics>().shadows = Shadows::High;
        settle(&mut app);
        assert_eq!(casting(&mut app), 1);

        app.world_mut().resource_mut::<Chosen>().0 = environment::DEFAULT.into();
        settle(&mut app);
        assert_eq!(count::<SpotLight>(&mut app), 0);
        assert_eq!(count::<PointLight>(&mut app), 0, "the plain table has none");
    }

    #[test]
    fn a_flame_wavers_and_the_spot_over_the_table_hardly_does() {
        let mut app = app("sanctum");
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(37),
        ));
        settle(&mut app);
        let lamps = Environments::built_in()
            .get("sanctum")
            .unwrap()
            .lamps
            .clone();
        let mut seen: Vec<(f32, f32)> = Vec::new();
        for _ in 0..30 {
            app.update();
            let mut lights = app
                .world_mut()
                .query::<(&LampLight, Option<&PointLight>, Option<&SpotLight>)>();
            for (lamp, point, spot) in lights.iter(app.world()) {
                let now = point
                    .map(|p| p.intensity)
                    .or(spot.map(|s| s.intensity))
                    .unwrap();
                let wavers = (now / lamp.lumens - 1.0).abs();
                assert!(wavers <= lamp.flicker + 1e-4, "{now} of {}", lamp.lumens);
                seen.push((lamp.flicker, wavers));
            }
        }
        let most = seen
            .iter()
            .filter(|(f, _)| *f >= 0.1)
            .map(|(_, w)| *w)
            .fold(0.0, f32::max);
        assert!(most > 0.02, "a flame wavers: {most}");
        assert!(
            lamps.iter().any(|l| l.flicker > 0.0 && l.flicker < 0.05),
            "the spot, barely"
        );
    }

    #[test]
    fn a_cushion_is_laid_for_each_seat_of_the_game() {
        let mut app = app("garden");
        app.update();
        // As if the model had loaded: its cushion is known.
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(Cuboid::default()));
        {
            let mut built = app.world_mut().resource_mut::<Built>();
            built.loading = None;
            built.cushion = vec![Piece {
                name: String::new(),
                mesh,
                material: Handle::default(),
                shadow: true,
            }];
        }
        app.update();
        assert_eq!(count::<Furnished>(&mut app), SEATS_WAITING);

        app.world_mut().resource_mut::<WatchStatus>().table = Some(table_of(4));
        app.update();
        app.update();
        assert_eq!(count::<Furnished>(&mut app), 4);
        let floor = Environments::built_in()
            .get("garden")
            .unwrap()
            .seating
            .clone()
            .unwrap()
            .floor;
        let mut cushions = app
            .world_mut()
            .query_filtered::<&Transform, With<Furnished>>();
        assert!(cushions.iter(app.world()).all(|t| t.translation.y == floor));

        // The plain table has none.
        app.world_mut().resource_mut::<Chosen>().0 = environment::DEFAULT.into();
        app.update();
        app.update();
        assert_eq!(count::<Furnished>(&mut app), 0);
    }

    #[test]
    fn the_plain_table_waits_until_it_is_known_that_the_board_lies_on_it() {
        let mut app = app(environment::DEFAULT);
        let shown = |app: &mut App| {
            app.update();
            app.update();
            let mut grounds = app
                .world_mut()
                .query_filtered::<&Visibility, With<Ground>>();
            *grounds.single(app.world()).unwrap()
        };
        assert_eq!(shown(&mut app), Visibility::Inherited);
        app.insert_resource(NoTableYet(true));
        assert_eq!(shown(&mut app), Visibility::Hidden);
        // Where the player will have it whatever the game says, it stays.
        app.insert_resource(Own(Some(environment::DEFAULT.into())));
        assert_eq!(shown(&mut app), Visibility::Inherited);
    }

    #[test]
    fn a_board_on_a_pedestal_has_it_and_its_seats_in_place_of_the_table() {
        let mut app = app("sanctum");
        app.update();
        // As if the model had loaded.
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(Cuboid::default()));
        let parts = || {
            vec![Piece {
                name: "stone".into(),
                mesh: mesh.clone(),
                material: Handle::default(),
                shadow: true,
            }]
        };
        {
            let mut built = app.world_mut().resource_mut::<Built>();
            built.loading = None;
            (built.cushion, built.pedestal, built.seat) = (parts(), parts(), parts());
        }
        let table = app
            .world_mut()
            .spawn((TableOnly, Visibility::default()))
            .id();
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                GlobalTransform::from_xyz(0.0, 1.4, 1.0),
            ))
            .id();
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table_of(3));
        app.update();
        app.update();
        assert_eq!(count::<Furnished>(&mut app), 3, "cushions");
        assert_eq!(count::<StoneSeat>(&mut app), 0);
        let shown = |app: &App, e: Entity| *app.world().get::<Visibility>(e).unwrap();
        assert_eq!(shown(&app, table), Visibility::Inherited);

        let stand = Stand {
            slab: Rect::from_center_size(Vec2::ZERO, Vec2::new(1.0, 0.6)),
            sides: vec![
                Side {
                    at: Vec2::new(0.0, 0.3),
                    ..default()
                },
                Side {
                    at: Vec2::new(0.5, 0.0),
                    turn: std::f32::consts::FRAC_PI_2,
                    ..default()
                },
            ],
            ..default()
        };
        app.insert_resource(BoardStand(Some(stand)));
        app.update();
        app.update();
        assert_eq!(count::<Furnished>(&mut app), 3, "a pedestal and two seats");
        assert_eq!(count::<StoneSeat>(&mut app), 2);
        assert_eq!(shown(&app, table), Visibility::Hidden);
        let hidden = |app: &mut App, eye: Vec3| {
            app.world_mut()
                .entity_mut(camera)
                .insert(GlobalTransform::from_translation(eye));
            app.update();
            let mut seats = app
                .world_mut()
                .query_filtered::<&Visibility, With<StoneSeat>>();
            let hidden = |v: &&Visibility| **v == Visibility::Hidden;
            seats.iter(app.world()).filter(hidden).count()
        };
        assert_eq!(hidden(&mut app, Vec3::new(0.0, 1.4, 1.0)), 0);
        assert_eq!(hidden(&mut app, Vec3::new(0.0, 0.4, 2.2)), 1, "the front's");
        assert_eq!(hidden(&mut app, Vec3::new(0.0, 1.4, 1.0)), 0, "back again");

        // The table made larger: nothing is laid again, the seats stand further out against the size they
        // are drawn, and the room is drawn as much smaller.
        let placed = |app: &mut App| {
            let mut seats =
                (app.world_mut()).query_filtered::<(Entity, &Transform), With<StoneSeat>>();
            let mut all: Vec<_> = seats.iter(app.world()).map(|(e, at)| (e, *at)).collect();
            all.sort_by_key(|(e, _)| *e);
            all
        };
        let lamp = |app: &mut App| {
            let mut lamps = app
                .world_mut()
                .query::<(&LampLight, &Transform, &SpotLight)>();
            let (_, at, light) = lamps
                .iter(app.world())
                .find(|(lamp, ..)| lamp.pool.is_some())
                .unwrap();
            (at.translation.y, light.outer_angle.tan() * at.translation.y)
        };
        let (before, over) = (placed(&mut app), lamp(&mut app));
        app.insert_resource(TableSize::for_test(1.6));
        app.update();
        let after = placed(&mut app);
        for ((was, a), (is, b)) in before.iter().zip(&after) {
            assert_eq!(was, is, "the same seat");
            assert!(
                (b.scale.x * 1.6 - a.scale.x).abs() < 1e-5,
                "as large to the player"
            );
            let edge = |at: &Transform| at.translation.xz().length() / at.scale.x;
            assert!(edge(b) > edge(a) + 0.15, "{b:?} against {a:?}");
        }
        let nearer = lamp(&mut app);
        assert!(
            (nearer.0 * 1.6 - over.0).abs() < 1e-4,
            "the room is smaller"
        );
        assert!(
            (nearer.1 - over.1).abs() < 1e-3,
            "and the pool of light is the table's"
        );

        // While another is opened that may have one too, there is neither.
        app.insert_resource(BoardStand(None));
        app.insert_resource(NoTableYet(true));
        app.update();
        app.update();
        assert_eq!(count::<Furnished>(&mut app), 0);
        assert_eq!(shown(&app, table), Visibility::Hidden);

        // The board gone, the table is back.
        app.insert_resource(NoTableYet(false));
        app.update();
        app.update();
        assert_eq!(count::<StoneSeat>(&mut app), 0);
        assert_eq!(shown(&app, table), Visibility::Inherited);
    }
}
