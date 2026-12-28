//! The room a headset's player is in while no game is open, and until the table of the one they open is
//! ready: a floor with a pool of light and a few rings on it, and a dark dome over it, in one mesh of flat
//! paint. It has no light, no shadow, no texture and no file, so it is there with the headset's first frame,
//! and the login screen and the main screen hang in it (`vr_panels.rs`).
//!
//! - **The place the table stands in is not built behind it** (`front.rs`) until a game is opened. Then it is
//!   built, and the table laid, where nobody sees them: the eyes see this room alone ([`LAYER`]), and a small
//!   camera that shows its picture to nobody (`Scout`) looks at the table as an eye would, so that everything
//!   is loaded and every pipeline made by the time the player gets there. The screen says that the table is
//!   being set meanwhile.
//! - **The table is seen once it is still** ([`FrontRoom::covers`]), which `loading.rs` decides as it does for
//!   the window: everything it is drawn with is read, what may be shown later has been rehearsed, and no
//!   pipeline is waited for. Whatever the game would say or ask waits until then (`moment.rs`), and no beam
//!   meets the table.
//! - **What is to be seen in both** (the panels, the hands and their beams) is on both layers:
//!   [`in_both`].
//!
//! Not for a headset's run that shows the scene with no game in it (`front::FrontPlugin`), where the eyes
//! see the table from the start.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{CameraProjection, ImageRenderTarget, RenderTarget, SubCameraView};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Vec3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::texture::ManualTextureViews;

use crate::browser::colors;
use crate::fonts::UiFonts;
use crate::loading::Loading;
use crate::net::WatchStatus;
use crate::scene::{Apart, Headset, unlight};
use crate::table_size::AtTheEdge;

/// The render layer of the room, which nothing of the table is on.
pub const LAYER: usize = 10;

/// How far off the room's walls are, in metres, and how far under the table's top its floor is: about where a
/// seated player's own is.
const WALLS: f32 = 9.0;
const FLOOR: f32 = -0.72;
/// Where the player sits in it (`vr.rs`).
const SEAT: Vec3 = Vec3::new(0.0, 0.45, 0.75);

/// What the eyes see where nothing is drawn.
const DARK: Color = Color::srgb(0.030, 0.038, 0.046);

pub struct FrontRoomPlugin;

impl Plugin for FrontRoomPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FrontRoom>()
            .add_systems(Startup, (build, spawn_words))
            .add_systems(
                PreUpdate,
                (follow, (dress_eyes, send_scout, show_words))
                    .chain()
                    .after(crate::loading::Decided),
            );
    }
}

/// What is in the front room and at the table too: the render layers of a panel or a hand.
pub fn in_both() -> RenderLayers {
    RenderLayers::from_layers(&[0, LAYER])
}

/// Whether the eyes see the front room, and not the table.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct FrontRoom {
    pub covers: bool,
}

impl Default for FrontRoom {
    fn default() -> Self {
        FrontRoom { covers: true }
    }
}

/// The eyes see it while no game is open, and until the table of the one that is can be seen (`loading.rs`).
fn follow(watch: Res<WatchStatus>, loading: Option<Res<Loading>>, mut room: ResMut<FrontRoom>) {
    let seen = loading.map_or(watch.table.is_some(), |l| l.has_seen());
    room.set_if_neq(FrontRoom {
        covers: !watch.is_watching() || !seen,
    });
}

/// What an eye was last given to see: the front room or the table, and the HUD, which is not of the room but
/// where it is being adjusted from the main screen.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Sees {
    room: bool,
    hud: bool,
}

/// A headset's eyes, and not the camera sent ahead.
type Eyes = (With<Headset>, Without<Scout>);

/// Gives the eyes the room or the table to see. In the room they have none of the light of the place, nor its
/// mist, nor a first pass for the depth: what little is there is drawn with one pipeline, the same all along.
fn dress_eyes(
    mut commands: Commands,
    (room, watch): (Res<FrontRoom>, Res<WatchStatus>),
    mut eyes: Query<(Entity, &mut Camera, Option<&Sees>), Eyes>,
) {
    let now = Sees {
        room: room.covers,
        hud: !room.covers || !watch.is_watching(),
    };
    for (eye, mut camera, sees) in &mut eyes {
        if sees == Some(&now) {
            continue;
        }
        let mut layers = RenderLayers::layer(if now.room { LAYER } else { 0 });
        if now.hud {
            layers = layers.with(crate::vr_hud::LAYER);
        }
        let mut eye = commands.entity(eye);
        eye.insert((now, layers));
        if now.room {
            eye.insert(Apart);
            unlight(&mut eye);
            camera.clear_color = ClearColorConfig::Custom(DARK);
        } else {
            eye.remove::<Apart>();
            camera.clear_color = ClearColorConfig::Default;
        }
    }
}

/// The camera that looks at a table being set, for its pipelines to be made: they are an eye's, since it is
/// lit as one (`scene.rs`) and its picture is of the same format.
#[derive(Component)]
struct Scout;

/// How large the scout's picture is, and how wide it looks.
const SCOUT_PIXELS: u32 = 96;
const SCOUT_SEES: f32 = 1.9;

/// A plain projection given as an eye's is, one of the headset's own: what a pipeline is made for says which of
/// the two it is, so with the plain one every pipeline of the table was made again as the eyes came to it, and
/// they saw nothing until then.
#[derive(Debug, Clone)]
struct AsAnEye(PerspectiveProjection);

impl CameraProjection for AsAnEye {
    fn get_clip_from_view(&self) -> Mat4 {
        self.0.get_clip_from_view()
    }

    fn get_clip_from_view_for_sub(&self, sub_view: &SubCameraView) -> Mat4 {
        self.0.get_clip_from_view_for_sub(sub_view)
    }

    fn update(&mut self, width: f32, height: f32) {
        self.0.update(width, height);
    }

    fn far(&self) -> f32 {
        self.0.far()
    }

    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        self.0.get_frustum_corners(z_near, z_far)
    }
}

fn send_scout(
    mut commands: Commands,
    room: Res<FrontRoom>,
    watch: Res<WatchStatus>,
    images: Option<ResMut<Assets<Image>>>,
    views: Option<Res<ManualTextureViews>>,
    eyes: Query<&RenderTarget, Eyes>,
    scouts: Query<Entity, With<Scout>>,
) {
    let wanted = room.covers && watch.is_watching();
    if wanted != scouts.is_empty() {
        return;
    }
    if !wanted {
        for scout in &scouts {
            commands.entity(scout).despawn();
        }
        return;
    }
    let Some(mut images) = images else {
        return;
    };
    let format = eyes
        .iter()
        .find_map(|target| match target {
            RenderTarget::TextureView(view) => {
                views.as_ref()?.get(view).map(|view| view.view_format)
            }
            _ => None,
        })
        .unwrap_or(TextureFormat::Rgba8UnormSrgb);
    let picture = Image::new_target_texture(SCOUT_PIXELS, SCOUT_PIXELS, format, None);
    commands.spawn((
        Name::new("Scout"),
        Scout,
        Headset,
        Camera3d::default(),
        Camera {
            // Before the eyes: the shadows the second reads of the first's are drawn last (`eye_shadows.rs`).
            order: -2,
            ..default()
        },
        RenderTarget::Image(ImageRenderTarget {
            handle: images.add(picture),
            scale_factor: 1.0,
        }),
        Projection::custom(AsAnEye(PerspectiveProjection {
            fov: SCOUT_SEES,
            near: 0.05,
            ..default()
        })),
        Transform::from_translation(SEAT).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Name::new("Front room"),
        // As the panels in it: as large to the player whatever the size of the table.
        AtTheEdge,
        RenderLayers::layer(LAYER),
        Mesh3d(meshes.add(room())),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            ..default()
        })),
        NoFrustumCulling,
        (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
        Transform::from_xyz(0.0, FLOOR, SEAT.z),
    ));
}

/// The rings on the floor: how far from the player each is, and how bright.
const RINGS: [(f32, f32); 3] = [(1.2, 1.0), (2.4, 0.55), (4.2, 0.3)];
/// Half a ring's width, and how far it is soft beyond that.
const RING: f32 = 0.006;
const SOFT: f32 = 0.018;

/// The floor's paint so far from the player, linear: a pool of light about them that goes out into the dark of
/// the walls, with the rings on it.
fn floor_at(r: f32) -> Vec3 {
    let wall = dome_at(0.0);
    let pool = (-(r / 2.6).powi(2)).exp();
    let lit = Vec3::new(0.030, 0.046, 0.054) * pool;
    let ring: f32 = RINGS
        .iter()
        .map(|(at, bright)| {
            let off = ((r - at).abs() - RING).max(0.0) / SOFT;
            bright * (1.0 - off).max(0.0)
        })
        .sum();
    wall + lit + Vec3::new(0.050, 0.120, 0.125) * ring
}

/// The dome's paint so high up it (0 at the floor, 1 overhead), linear.
fn dome_at(up: f32) -> Vec3 {
    let low = Vec3::new(0.0100, 0.0160, 0.0190);
    let high = Vec3::new(0.0016, 0.0022, 0.0030);
    low.lerp(high, 1.0 - (1.0 - up).powi(2))
}

/// The room about its middle, the floor at y = 0, seen from within: its floor in rings of corners, and on from
/// the last the dome.
fn room() -> Mesh {
    const ROUND: u32 = 72;
    let mut radii: Vec<f32> = (0..=30)
        .map(|i| WALLS * (i as f32 / 30.0).powi(2))
        .collect();
    radii[0] = 0.01;
    for (at, _) in RINGS {
        let edge = RING + SOFT;
        radii.extend([at - edge, at - RING, at + RING, at + edge]);
    }
    radii.sort_by(f32::total_cmp);
    let floor = radii.iter().map(|r| (*r, 0.0, floor_at(*r)));
    let dome = (1..=16).map(|i| {
        let up = i as f32 / 16.0;
        let (high, out) = (up * FRAC_PI_2 * 0.999).sin_cos();
        (WALLS * out, WALLS * high, dome_at(up))
    });
    let (mut places, mut paints, mut turns) = (vec![], vec![], vec![]);
    for (n, (r, y, paint)) in floor.chain(dome).enumerate() {
        for i in 0..ROUND {
            let (s, c) = (TAU * i as f32 / ROUND as f32).sin_cos();
            places.push([r * c, y, r * s]);
            paints.push(paint.extend(1.0).to_array());
        }
        if n > 0 {
            let (inner, outer) = ((n as u32 - 1) * ROUND, n as u32 * ROUND);
            for i in 0..ROUND {
                let j = (i + 1) % ROUND;
                turns.extend([inner + i, inner + j, outer + i]);
                turns.extend([inner + j, outer + j, outer + i]);
            }
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; places.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, paints)
    .with_inserted_indices(Indices::U32(turns))
}

/// What the screen says while the table is being set, and what goes to and fro under it.
#[derive(Component)]
struct Words;

#[derive(Component)]
struct Shuttle;

/// How wide the line under the words is, and what goes along it; and how long that takes to go there and back.
const LINE: f32 = 420.0;
const SHUTTLE: f32 = 110.0;
const THERE_AND_BACK: f32 = 2.4;

fn spawn_words(mut commands: Commands, fonts: Res<UiFonts>) {
    commands.spawn((
        Name::new("The table is being set"),
        Words,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(26),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                Text::new("Setting the table…"),
                fonts.semibold(44.0),
                TextColor(colors::TEXT),
                Pickable::IGNORE,
            ),
            (
                Node {
                    width: px(LINE),
                    height: px(8),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(colors::BLANK),
                Pickable::IGNORE,
                children![(
                    Shuttle,
                    Node {
                        width: px(SHUTTLE),
                        height: px(8),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(colors::CHOSEN_HOVER),
                    Pickable::IGNORE,
                )],
            ),
        ],
    ));
}

/// The words are there while a game is on its way; not where it could not be opened, which the game's panel
/// says.
fn show_words(
    time: Res<Time<Real>>,
    room: Res<FrontRoom>,
    watch: Res<WatchStatus>,
    mut words: Query<&mut Node, (With<Words>, Without<Shuttle>)>,
    mut shuttles: Query<&mut Node, With<Shuttle>>,
) {
    let shown = room.covers && watch.is_watching() && watch.problem.is_none();
    let display = if shown { Display::Flex } else { Display::None };
    for mut node in &mut words {
        if node.display != display {
            node.display = display;
        }
    }
    if shown {
        let there = 0.5 - 0.5 * (time.elapsed_secs() * TAU / THERE_AND_BACK).cos();
        for mut node in &mut shuttles {
            node.left = px((LINE - SHUTTLE) * there);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Target;
    use std::time::Duration;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(UiFonts::for_test())
            .init_resource::<Time<Real>>()
            .init_resource::<WatchStatus>()
            .add_plugins(FrontRoomPlugin);
        app
    }

    fn after(app: &mut App, secs: f32) {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs_f32(secs));
        app.update();
    }

    #[test]
    fn an_eye_sees_the_room_and_then_the_table_and_a_scout_goes_ahead() {
        let mut app = app();
        let eye = app.world_mut().spawn((Camera3d::default(), Headset)).id();
        after(&mut app, 0.01);
        let layers = |app: &App| app.world().get::<RenderLayers>(eye).unwrap().clone();
        let scouts = |app: &mut App| {
            let mut scouts = app.world_mut().query_filtered::<(), With<Scout>>();
            scouts.iter(app.world()).count()
        };
        assert!(!layers(&app).intersects(&RenderLayers::layer(0)));
        assert!(layers(&app).intersects(&in_both()));
        assert!(app.world().get::<Apart>(eye).is_some());
        assert_eq!(scouts(&mut app), 0, "nothing is set while no game is open");

        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("ABC123".into()));
        after(&mut app, 0.01);
        assert_eq!(scouts(&mut app), 1);
        assert!(app.world().resource::<FrontRoom>().covers);

        app.insert_resource(Loading::seen_for_test("a"));
        after(&mut app, 0.01);
        assert_eq!(scouts(&mut app), 0);
        assert!(layers(&app).intersects(&RenderLayers::layer(0)));
        assert!(!layers(&app).intersects(&RenderLayers::layer(LAYER)));
        assert!(app.world().get::<Apart>(eye).is_none());

        app.world_mut().resource_mut::<WatchStatus>().target = None;
        after(&mut app, 0.01);
        assert!(app.world().get::<Apart>(eye).is_some());
    }

    #[test]
    fn the_room_is_closed_all_round_and_seen_from_within() {
        let mesh = room();
        let Some(Indices::U32(turns)) = mesh.indices() else {
            panic!("no triangles");
        };
        let places = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .unwrap();
        let seat = Vec3::new(0.0, 1.0, 0.0);
        for t in turns.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(places[i as usize]));
            let front = (b - a).cross(c - a);
            assert!(front.dot(seat - a) > 0.0, "{a} {b} {c}");
        }
    }

    #[test]
    fn the_floor_goes_over_into_the_wall() {
        let gap = (floor_at(WALLS) - dome_at(0.0)).abs().max_element();
        assert!(gap < 1e-5, "{gap}");
    }

    #[test]
    fn a_table_being_set_is_looked_at_as_an_eye_looks_and_no_longer_than_that() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<WatchStatus>()
            .init_resource::<FrontRoom>()
            .add_systems(Update, send_scout);
        let scouts = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let mut scouts = world.query_filtered::<&Projection, (With<Scout>, With<Headset>)>();
            let custom = |p: &Projection| matches!(p, Projection::Custom(_));
            scouts.iter(world).map(custom).collect::<Vec<_>>()
        };
        app.world_mut().resource_mut::<FrontRoom>().covers = true;
        assert!(scouts(&mut app).is_empty(), "no table to look at");
        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("ABC123".into()));
        // A pipeline made for a projection of Bevy's own is not an eye's.
        assert_eq!(scouts(&mut app), [true]);
        assert_eq!(scouts(&mut app), [true], "one of them");
        app.world_mut().resource_mut::<FrontRoom>().covers = false;
        assert!(scouts(&mut app).is_empty());
    }
}
