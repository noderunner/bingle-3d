//! The pictures on the games' cards in the main screen (the *New* gallery, and the larger one in a game's
//! setup): each game in play, drawn by this client with its own models and materials, as the table would show
//! it, **for a script and not for the player** (`--card-pictures DIR`, [`Making`]; `assets-src/card_pictures.py`
//! runs it). The main screen shows the files it makes (`browser::CardPictures`): drawn as the client ran, they
//! held up every first start, and more so the more looks there were (plan, decision 60).
//!
//! - **What is drawn**: a sample position the server sends, never one made up here (`sample`): a card game's
//!   `sample_view` laid out as its table lays it; a game that starts empty its `preview`; any other its `start`.
//!   A game with none of them has no picture, nor has one with no look.
//! - **How**: one game at a time. Its board (or its cards) is laid as the table lays it (`board::lay_picture`,
//!   `card_table::lay_picture`), on a render layer of its own with a sun of its own, under a camera from the
//!   player's side that frames it (`frame`) and draws into an image, with the effects a camera has by default.
//!   Once everything it draws has loaded and the renderer has no pipeline left to compile, a few frames more let
//!   the temporal effects settle; then the image is read back and written as a PNG, and the camera, the sun and
//!   the board go. No time goes by meanwhile, so what moves is as it is in every other drawing of the game.
//!   **Raise [`DRAWN`] when what draws a picture changes.**
//! - **Which**: every game of the server's with a look whose picture is not of that look any more, by the record
//!   in the folder (`picture_record.rs`). The run ends once all are written, and fails if one could not be drawn.
//!
//! And what the whole client needs of the renderer: whether it is still at work ([`Waiting`]), and how much of
//! what was read a frame hands to the graphics card while no game is open (`UPLOADS`). All of a large picture or
//! look in one frame holds up the next, and the pointer, which the client draws, with it.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::f32::consts::PI;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bevy::app::{HierarchyPropagatePlugin, Propagate};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::diagnostic::FrameCount;
use bevy::image::ImageFormat;
use bevy::light::EnvironmentMapLight;
use bevy::prelude::*;
use bevy::render::gpu_readback::{ReadbackComplete, ReadbackOnce};
use bevy::render::render_asset::{
    RenderAssetBytesPerFrame, RenderAssetBytesPerFrameLimiter, reset_render_asset_bytes_per_frame,
};
use bevy::render::render_resource::{
    Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages,
};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::tasks::IoTaskPool;

use crate::appearance::{Appearance, Appearances};
use crate::board::BoardWood;
use crate::camera::OrbitCamera;
use crate::downloads::cache::Cache;
use crate::environment::{Chosen, Environments};
use crate::front::OnlyForAGame;
use crate::net::api::{GameDef, GameInfo, GameState, Position};
use crate::net::session::Problem;
use crate::net::{Connection, Net, Request, ServerStatus, WatchStatus};
use crate::picture_record::{Record, digests};
use crate::stock::Stock;
use crate::table::Table;

/// How this program draws a game's picture. **Raise it** when what draws one changes: how a board, its pieces or
/// cards are laid, framed or lit (here, `board::lay_picture`, `card_table::lay_picture`, the shaders they use), or
/// what is read of a game's definition. Every picture is then to be made again, which a test says
/// (`picture_record.rs`).
pub const DRAWN: u32 = 1;

pub struct CardPicturesPlugin {
    /// A run a script limits (`--frames`).
    pub scripted: bool,
    /// The folder every game's picture is drawn into (`--card-pictures`), by a run that does only that.
    pub into: Option<PathBuf>,
}

impl Plugin for CardPicturesPlugin {
    fn build(&self, app: &mut App) {
        let waiting = Waiting::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(waiting.clone()).add_systems(
                Render,
                count_waiting
                    .in_set(RenderSystems::Cleanup)
                    .before(reset_render_asset_bytes_per_frame),
            );
        }
        // A run a script limits counts its frames, so nothing in it is put off to a later one.
        if !self.scripted {
            app.init_resource::<RenderAssetBytesPerFrame>()
                .add_systems(Startup, drop_kept_pictures)
                .add_systems(Update, pace_uploads);
        }
        app.insert_resource(waiting)
            .add_plugins(HierarchyPropagatePlugin::<RenderLayers>::new(PostUpdate));
        let Some(into) = &self.into else { return };
        app.insert_resource(Making::new(into.clone()))
            .insert_resource(OnlyForAGame)
            .init_resource::<crate::toon::Toons>()
            .init_resource::<crate::rig::Rigs>()
            .init_resource::<crate::outline::Outlines>()
            .add_systems(Startup, stop_the_clock)
            .add_systems(
                Update,
                (
                    queue_games.run_if(resource_changed::<ServerStatus>),
                    ask_next,
                    start_drawing,
                    finish_drawing,
                    end_making,
                )
                    .chain(),
            );
    }
}

/// The render layer the pictures are drawn on, apart from the table.
const LAYER: usize = 6;
/// The picture's side, in pixels: twice the setup's picture, for a screen of twice the
/// density.
pub const PIXELS: u32 = 440;
/// The camera's angle of view, narrower than the table's, so a board is not seen bent; and
/// its angle above the table, the table camera's own.
const FOV: f32 = PI / 6.0;
const PITCH: f32 = 0.85;
/// What the picture leaves round what it frames, as a share of its half-width.
const MARGIN: f32 = 0.06;
/// Frames drawn after everything has loaded and compiled, for the temporal effects (TAA, the
/// shadows' filtering) to settle; and then until the same one is up of the offsets TAA gives its
/// frames in turn, so that two drawings of a game come out alike. And the most a picture waits for
/// everything before it is given up.
const SETTLE: u32 = 16;
const OFFSETS: u32 = 8;
const GIVE_UP: u32 = 900;
/// How many bytes of textures and meshes a frame hands to the graphics card while no game is
/// open, at most, but for the last of them, which is handed over whole: about one texture of
/// 2,048 pixels a side with its mipmaps.
const UPLOADS: usize = 16 << 20;
/// Where a picture is drawn from while nothing is drawn round it: the panel's blank.
const BACKGROUND: Color = Color::srgb(0.15, 0.16, 0.18);

/// Every game's picture being drawn into a folder.
#[derive(Resource)]
pub struct Making {
    into: PathBuf,
    /// The digest of each game's look, as it is now.
    now: BTreeMap<String, String>,
    record: Record,
    /// The games still to be drawn, once the server's list is read.
    queue: Option<VecDeque<String>>,
    /// The game whose definition the network thread has been asked for, and its answers.
    asked: Option<String>,
    answers: VecDeque<(String, Result<GameInfo, Problem>)>,
    /// The game whose picture is next, once the models of it are asked for (`Stock::read_for_picture`).
    reads_for: Option<String>,
    drawing: Option<Drawing>,
    /// The pictures on their way to their files, each with its game.
    writing: Vec<(String, Mutex<Written>)>,
    /// What went wrong, for which the run fails.
    failed: Vec<String>,
    /// What the pictures drawn so far were drawn with, kept until the run ends: a texture let go of is read
    /// again, and its mipmaps made again (`textures.rs`), for the next picture that has it.
    kept: HashSet<UntypedHandle>,
}

/// Whether a picture's file was written, once it was tried.
type Written = Receiver<Result<(), String>>;

/// The record's file in the folder.
const RECORD: &str = "card_pictures.json";

impl Making {
    /// Into this folder, which may have the record of the pictures there are: those it is right for are not
    /// drawn again.
    fn new(into: PathBuf) -> Self {
        let record = std::fs::read(into.join(RECORD)).ok();
        Making {
            now: digests(crate::assets::all()),
            record: (record.and_then(|r| serde_json::from_slice(&r).ok())).unwrap_or_default(),
            into,
            queue: None,
            asked: None,
            answers: VecDeque::new(),
            reads_for: None,
            drawing: None,
            writing: Vec::new(),
            failed: Vec::new(),
            kept: HashSet::new(),
        }
    }

    /// The network thread's answer for a game's definition.
    pub fn answered(&mut self, game: String, result: Result<GameInfo, Problem>) {
        if self.asked.as_deref() == Some(game.as_str()) {
            self.asked = None;
            self.answers.push_back((game, result));
        }
    }

    /// Whether every game of the server's has been drawn, or has nothing to draw.
    fn is_drawn(&self) -> bool {
        self.queue.as_ref().is_some_and(VecDeque::is_empty)
            && self.asked.is_none()
            && self.answers.is_empty()
            && self.drawing.is_none()
    }

    /// The games to draw: those with a look whose picture is not of that look; where there is a private folder,
    /// of its looks alone.
    fn wanted(&self, defs: &[GameDef], appearances: &Appearances) -> Vec<String> {
        let private = appearances.0.iter().any(|look| look.private);
        (defs.iter().map(|d| &d.id))
            .filter(|game| {
                let look = appearances.for_game(game);
                look.is_some_and(|look| look.private == private)
                    && self.now.contains_key(*game)
                    && (self.record.get(*game))
                        .is_none_or(|was| was.as_ref() != self.now.get(*game))
            })
            .cloned()
            .collect()
    }

    /// Writes a picture, once it is read back from the graphics card.
    fn write(&mut self, commands: &mut Commands, game: &str, image: &Handle<Image>) {
        let (send, receive) = channel();
        let file = self.into.join(format!("{game}.png"));
        read_back(commands, game, image, move |pixels| {
            let written = pixels
                .and_then(png)
                .and_then(|png| std::fs::write(&file, png).map_err(|e| e.to_string()));
            let _ = send.send(written);
        });
        self.writing.push((game.into(), Mutex::new(receive)));
    }

    /// Takes what was written since, and says whether all of it is.
    fn all_written(&mut self) -> bool {
        let Making {
            writing,
            failed,
            record,
            now,
            ..
        } = self;
        writing.retain(|(game, receive)| {
            let receive = receive.lock().unwrap_or_else(|e| e.into_inner());
            match receive.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Ok(Ok(())) => {
                    record.insert(game.clone(), now.get(game).cloned());
                }
                Ok(Err(e)) => failed.push(format!("{game}: {e}")),
                Err(TryRecvError::Disconnected) => failed.push(format!("{game}: not read back")),
            }
            false
        });
        writing.is_empty()
    }
}

/// Has no time go by, so that what moves (water, clouds) is as it is in every other drawing of the same game.
fn stop_the_clock(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

/// Ends the run once every picture is in its file, and the record beside them.
fn end_making(mut making: ResMut<Making>, mut exit: MessageWriter<AppExit>) {
    if !making.all_written() || !making.is_drawn() {
        return;
    }
    let text = serde_json::to_string_pretty(&making.record).unwrap_or_default();
    if let Err(e) = std::fs::write(making.into.join(RECORD), text + "\n") {
        making.failed.push(format!("{RECORD}: {e}"));
    }
    for problem in &making.failed {
        error!("no picture of {problem}");
    }
    exit.write(if making.failed.is_empty() {
        AppExit::Success
    } else {
        AppExit::error()
    });
}

/// A picture being drawn: its game, what draws it, and how far it has got.
struct Drawing {
    game: String,
    root: Entity,
    camera: Entity,
    sun: Entity,
    image: Handle<Image>,
    frames: u32,
    settled: u32,
    began: Instant,
}

/// How many pipelines the renderer is still compiling, as its last frame left them, and one more
/// while it may have something left to hand to the graphics card (`UPLOADS`).
#[derive(Resource, Clone, Default)]
pub struct Waiting(Arc<AtomicUsize>);

impl Waiting {
    pub fn any(&self) -> bool {
        self.0.load(Ordering::Relaxed) > 0
    }

    pub fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, count: usize) {
        self.0.store(count, Ordering::Relaxed);
    }
}

fn count_waiting(
    cache: Res<PipelineCache>,
    uploads: Option<Res<RenderAssetBytesPerFrameLimiter>>,
    waiting: Res<Waiting>,
) {
    let put_off = uploads.is_some_and(|u| {
        u.max_bytes
            .is_some_and(|most| u.bytes_written.load(Ordering::Relaxed) >= most)
    });
    waiting.set(cache.waiting_pipelines().count() + usize::from(put_off));
}

/// Holds what a frame hands to the graphics card to `UPLOADS` while no game is open. One that is
/// opened has its loading screen, and everything at once.
fn pace_uploads(watch: Res<WatchStatus>, mut frame: ResMut<RenderAssetBytesPerFrame>) {
    let most = between_games(&watch).then_some(UPLOADS);
    if frame.max_bytes != most {
        frame.max_bytes = most;
    }
}

/// Deletes the pictures that versions before this one drew for themselves and kept.
fn drop_kept_pictures() {
    let old = Cache::default_dir().join("pictures");
    IoTaskPool::get()
        .spawn(async move { drop_kept(&old) })
        .detach();
}

/// Deletes the kept pictures in this folder, each named by a digest (or that and what ends in `.part`), and the
/// folder once nothing is left in it.
fn drop_kept(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let (digest, rest) = name.split_once('.').unwrap_or((&name, ".part"));
        let is_digest = digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit());
        if is_digest && rest.ends_with(".part") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(folder);
}

/// What a game's picture is drawn from: the position its table would show. A card game's
/// table (`card_table::on_table`) is its `sample_view`, as a view; a board, the sample in play
/// for a game that starts empty, or its start; none when the server sends nothing to draw.
pub fn sample(info: &GameInfo, look: Option<&Appearance>) -> Option<Position> {
    let start = info.start.clone().unwrap_or_default();
    if crate::card_table::on_table(info, look) {
        let view = info.sample_view.clone()?;
        return Some(Position {
            ext: serde_json::json!({ "view": view }),
            ..default()
        });
    }
    let cells = if info.preview.is_empty() {
        start.cells
    } else {
        info.preview.clone()
    };
    (!cells.is_empty()).then(|| Position {
        cells,
        reserves: start.reserves,
        ..default()
    })
}

/// Where the camera stands to frame these points, from the player's side at the table
/// camera's angle: every one in the square picture, with a margin, and as near as that lets
/// it, what they cover in the middle.
pub fn frame(points: &[Vec3]) -> OrbitCamera {
    let mut orbit = OrbitCamera {
        focus: Vec3::ZERO,
        radius: 1.0,
        yaw: 0.0,
        pitch: PITCH,
    };
    if points.is_empty() {
        return orbit;
    }
    let (low, high) = points.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    orbit.focus = (low + high) / 2.0;
    let tan = (FOV / 2.0).tan();
    for _ in 0..4 {
        // The nearest it may come, by halves, from far enough for anything on a table.
        let (mut near, mut far) = (0.01_f32, 20.0_f32);
        for _ in 0..40 {
            let mid = (near + far) / 2.0;
            orbit.radius = mid;
            if reach(&orbit, points, tan) <= 1.0 - MARGIN {
                far = mid;
            } else {
                near = mid;
            }
        }
        orbit.radius = far;
        // Then what they cover moved to the middle: the focus slid across the picture.
        let (lo, hi) = bounds(&orbit, points, tan);
        let centre = (lo + hi) / 2.0;
        let view = orbit.transform();
        let shift = (view.right() * centre.x + view.up() * centre.y) * orbit.radius * tan;
        orbit.focus += shift;
    }
    orbit
}

/// Where the points fall in the picture, each from -1 to 1 across and up: the least and the
/// most of them.
fn bounds(orbit: &OrbitCamera, points: &[Vec3], tan: f32) -> (Vec2, Vec2) {
    let to_view = orbit.transform().to_matrix().inverse();
    points
        .iter()
        .map(|p| {
            let v = to_view.transform_point3(*p);
            let depth = (-v.z).max(1e-4);
            Vec2::new(v.x, v.y) / (depth * tan)
        })
        .fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
}

/// How far from the picture's middle the furthest point falls, 1 at its edge; more than any
/// picture for a point behind the camera.
fn reach(orbit: &OrbitCamera, points: &[Vec3], tan: f32) -> f32 {
    let to_view = orbit.transform().to_matrix().inverse();
    points
        .iter()
        .map(|p| {
            let v = to_view.transform_point3(*p);
            if -v.z < 1e-3 {
                return f32::MAX;
            }
            (Vec2::new(v.x, v.y) / (-v.z * tan)).abs().max_element()
        })
        .fold(0.0, f32::max)
}

/// A table for a picture: the game, its sample, and nobody at it.
fn table_of(info: GameInfo, position: Position) -> Table {
    Table {
        room_code: format!("picture of {}", info.id),
        game: crate::net::api::Game {
            game_def_id: info.id.clone(),
            status: "active".into(),
            ..default()
        },
        state: GameState {
            state: position,
            status: "active".into(),
            ..default()
        },
        info,
        last_move: None,
        played: None,
        move_told: Vec::new(),
        timing: None,
        running: None,
        timed_seq: 0,
        bots: Vec::new(),
        factions: Default::default(),
        seq: None,
        moves: None,
        moves_asked: false,
        again: None,
        staged: None,
        stage: 0,
    }
}

/// Whether no game is open, or being opened.
fn between_games(watch: &WatchStatus) -> bool {
    watch.target.is_none() && watch.table.is_none()
}

/// The games to draw, once the server's list is read.
fn queue_games(
    status: Res<ServerStatus>,
    appearances: Res<Appearances>,
    mut making: ResMut<Making>,
) {
    if let (Connection::Ready(snap), None) = (&status.connection, &making.queue) {
        making.queue = Some(making.wanted(&snap.defs, &appearances).into());
    }
}

/// Asks for the next game's definition while one is drawn, so it is here as that is done.
fn ask_next(net: Res<Net>, mut making: ResMut<Making>) {
    if making.asked.is_some() || !making.answers.is_empty() {
        return;
    }
    let Some(game) = making.queue.as_mut().and_then(VecDeque::pop_front) else {
        return;
    };
    net.send(Request::GameInfo {
        game_def_id: game.clone(),
    });
    making.asked = Some(game);
}

/// The resources a picture is laid with.
type Laying<'w> = (
    Res<'w, AssetServer>,
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<StandardMaterial>>,
    ResMut<'w, Assets<Image>>,
    ResMut<'w, crate::toon::Toons>,
    ResMut<'w, crate::rig::Rigs>,
    ResMut<'w, crate::outline::Outlines>,
    ResMut<'w, Stock>,
);

/// Whether the models of the next game's picture are here, which are asked for the first time. A board
/// asks for each part of each of its look's models by itself, and Bevy would read the file for every one.
fn models_are_here(
    making: &mut Making,
    appearances: &Appearances,
    server: &AssetServer,
    stock: &mut Stock,
) -> bool {
    let Some((game, Ok(info))) = making.answers.front() else {
        return true;
    };
    if making.reads_for.as_ref() != Some(game) {
        let look = appearances.for_game(&info.id);
        if sample(info, look).is_none() {
            return true;
        }
        stock.read_for_picture(look, server);
        making.reads_for = Some(game.clone());
    }
    stock.has_for_pictures(server)
}

/// Lays the game whose definition has come, with its camera and its sun.
#[allow(clippy::too_many_arguments)]
fn start_drawing(
    mut commands: Commands,
    mut making: ResMut<Making>,
    appearances: Res<Appearances>,
    wood: Res<BoardWood>,
    (environments, chosen): (Res<Environments>, Res<Chosen>),
    (server, mut meshes, mut materials, mut images, mut toons, mut rigs, mut outlines, mut stock): Laying,
) {
    if making.drawing.is_some() || !models_are_here(&mut making, &appearances, &server, &mut stock)
    {
        return;
    }
    let Some((game, result)) = making.answers.pop_front() else {
        return;
    };
    making.reads_for = None;
    let info = match result {
        Ok(info) => info,
        Err(problem) => {
            making.failed.push(format!("{game}: {}", problem.message()));
            return;
        }
    };
    let look = appearances.for_game(&info.id);
    let (Some(position), Some(env)) = (sample(&info, look), environments.chosen(&chosen)) else {
        making.record.insert(game, None);
        return;
    };
    let cards = crate::card_table::on_table(&info, look);
    let table = table_of(info, position);
    let tools = (&*server, &mut *meshes, &mut *materials);
    let (root, points) = if cards {
        crate::card_table::lay_picture(&mut commands, tools, look, &table)
    } else {
        let (server, meshes, materials) = tools;
        let tools = (
            server,
            meshes,
            materials,
            &mut *toons,
            &mut *rigs,
            &mut *outlines,
        );
        crate::board::lay_picture(&mut commands, tools, look, wood.0, &table)
    };
    let layer = RenderLayers::layer(LAYER);
    commands.entity(root).insert(Propagate(layer.clone()));

    let mut image = Image::new_target_texture(PIXELS, PIXELS, TextureFormat::Rgba8UnormSrgb, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    // To be read back, for its file.
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = images.add(image);
    let orbit = frame(&points);
    let camera = commands
        .spawn((
            Name::new(format!("Camera of the picture of {game}")),
            Camera3d::default(),
            Camera {
                // Drawn before the window's cameras, whose interface may show it.
                order: -3,
                clear_color: ClearColorConfig::Custom(BACKGROUND),
                ..default()
            },
            RenderTarget::Image(ImageRenderTarget {
                handle: image.clone(),
                scale_factor: 1.0,
            }),
            Projection::from(PerspectiveProjection {
                fov: FOV,
                near: 0.01,
                ..default()
            }),
            orbit.transform(),
            crate::scene::Apart,
            layer.clone(),
        ))
        .id();
    let sun = crate::scene::light_picture(&mut commands, camera, env, &server, orbit.radius, layer);
    making.drawing = Some(Drawing {
        game,
        root,
        camera,
        sun,
        image,
        frames: 0,
        settled: 0,
        began: Instant::now(),
    });
}

/// What has loaded.
type Loaded<'w> = (
    Res<'w, Assets<Mesh>>,
    Res<'w, Assets<StandardMaterial>>,
    Res<'w, Assets<Image>>,
);

/// What a picture is drawn with.
type Drawn<'w, 's> = (
    Query<'w, 's, &'static Children>,
    Query<
        'w,
        's,
        (
            Option<&'static Mesh3d>,
            Option<&'static MeshMaterial3d<StandardMaterial>>,
        ),
    >,
    Query<'w, 's, &'static EnvironmentMapLight>,
);

/// Counts the frames of the picture being drawn, and once it has settled, has it written and takes down what
/// drew it.
fn finish_drawing(
    mut commands: Commands,
    mut making: ResMut<Making>,
    waiting: Res<Waiting>,
    assets: Loaded,
    (children, parts, skies): Drawn,
    frame: Res<FrameCount>,
) {
    let Some(drawing) = making.drawing.as_mut() else {
        return;
    };
    let (meshes, materials, images) = assets;
    drawing.frames += 1;
    let image_here = |h: &Option<Handle<Image>>| h.as_ref().is_none_or(|h| images.contains(h));
    let loaded = std::iter::once(drawing.root)
        .chain(children.iter_descendants(drawing.root))
        .filter_map(|e| parts.get(e).ok())
        .all(|(mesh, material)| {
            mesh.is_none_or(|m| meshes.contains(&m.0))
                && material.is_none_or(|m| {
                    materials.get(&m.0).is_some_and(|m| {
                        [
                            &m.base_color_texture,
                            &m.normal_map_texture,
                            &m.metallic_roughness_texture,
                            &m.occlusion_texture,
                            &m.emissive_texture,
                        ]
                        .into_iter()
                        .all(image_here)
                    })
                })
        })
        && skies.get(drawing.camera).is_ok_and(|sky| {
            images.contains(&sky.diffuse_map) && images.contains(&sky.specular_map)
        });
    // A few frames first: what is new is only queued for compiling once it is drawn.
    let compiled = drawing.frames > 3 && !waiting.any();
    if loaded && compiled {
        drawing.settled += 1;
    } else {
        drawing.settled = 0;
    }
    let is_settled = drawing.settled >= SETTLE && frame.0.is_multiple_of(OFFSETS);
    if !is_settled && drawing.frames < GIVE_UP {
        return;
    }
    let drawing = making.drawing.take().expect("one is drawn");
    if drawing.frames >= GIVE_UP {
        making.failed.push(format!("{}: unfinished", drawing.game));
    } else {
        making.write(&mut commands, &drawing.game, &drawing.image);
    }
    debug!(
        "drew the picture of {} in {} frames, {:.0?}",
        drawing.game,
        drawing.frames,
        drawing.began.elapsed()
    );
    let made_with = std::iter::once(drawing.root)
        .chain(children.iter_descendants(drawing.root))
        .filter_map(|e| parts.get(e).ok())
        .flat_map(|(mesh, material)| {
            let mesh = mesh.map(|m| m.0.clone().untyped());
            mesh.into_iter()
                .chain(material.map(|m| m.0.clone().untyped()))
        });
    making.kept.extend(made_with);
    take_down(&mut commands, &drawing);
}

/// A picture as a PNG, of its pixels (red, green, blue and alpha, of which the last is left out).
fn png(pixels: Vec<u8>) -> Result<Vec<u8>, String> {
    if pixels.len() != (PIXELS * PIXELS * 4) as usize {
        return Err(format!("{} bytes of pixels", pixels.len()));
    }
    let image = Image::new(
        Extent3d {
            width: PIXELS,
            height: PIXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    );
    let rgb = image
        .try_into_dynamic()
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let format = ImageFormat::Png
        .as_image_crate_format()
        .ok_or("no PNG in this build")?;
    let mut png = io::Cursor::new(Vec::new());
    rgb.write_to(&mut png, format).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

/// The rows of a picture read back from the graphics card, without what pads each to the length
/// the card copies by. None if they are not a picture of the right size.
fn rows(read: &[u8]) -> Option<Vec<u8>> {
    let (height, row) = (PIXELS as usize, PIXELS as usize * 4);
    let stride = read.len() / height;
    (stride >= row && stride * height == read.len()).then(|| {
        read.chunks_exact(stride)
            .flat_map(|r| &r[..row])
            .copied()
            .collect()
    })
}

/// Reads a picture back from the graphics card, which takes a few frames and holds up none, and gives its
/// pixels to `then`, off the main thread.
fn read_back(
    commands: &mut Commands,
    game: &str,
    image: &Handle<Image>,
    then: impl FnOnce(Result<Vec<u8>, String>) + Send + Sync + 'static,
) {
    let mut then = Some(then);
    commands
        .spawn((
            Name::new(format!("The picture of {game} read back")),
            ReadbackOnce::texture(image.clone()),
        ))
        .observe(move |read: On<ReadbackComplete>, mut commands: Commands| {
            commands.entity(read.entity).try_despawn();
            let Some(then) = then.take() else {
                return;
            };
            let data = read.data.clone();
            let work = async move { then(rows(&data).ok_or("its size is another".into())) };
            IoTaskPool::get().spawn(work).detach();
        });
}

/// Takes away what draws a picture; the image stays, for the card that shows it.
fn take_down(commands: &mut Commands, drawing: &Drawing) {
    for entity in [drawing.root, drawing.camera, drawing.sun] {
        commands.entity(entity).try_despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::PieceOnBoard;

    fn piece(color: &str) -> Vec<PieceOnBoard> {
        vec![PieceOnBoard {
            piece: "stone".into(),
            color: color.into(),
        }]
    }

    fn info(json: serde_json::Value) -> GameInfo {
        let mut all = serde_json::json!({ "id": "x-1", "name": "X", "board": { "kind": "grid" } });
        all.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        serde_json::from_value(all).unwrap()
    }

    fn making(looks: &[&str]) -> (Making, Appearances) {
        let mut making = Making::new(PathBuf::from("no such folder"));
        making.now = looks
            .iter()
            .map(|g| (g.to_string(), "now".into()))
            .collect();
        let look = |game: &&str| {
            let text = format!(
                "format = 1\ngames = [\"{game}\"]\n[pieces.man]\nmodel = \"models/no-such.glb\"\n"
            );
            Appearance::parse(&text).unwrap()
        };
        (making, Appearances(looks.iter().map(look).collect()))
    }

    /// A picture is not laid before its look's models are here; a game with nothing to draw has none read.
    #[test]
    fn a_picture_waits_for_its_models() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<bevy::gltf::Gltf>()
            .init_resource::<Stock>();
        let server = app.world().resource::<AssetServer>().clone();
        let (mut making, looks) = making(&["x-1"]);
        let mut here = |making: &mut Making| {
            let mut stock = app.world_mut().resource_mut::<Stock>();
            models_are_here(making, &looks, &server, &mut stock)
        };
        let game = info(serde_json::json!({
            "start": { "cells": { "a1": [{ "piece": "man", "color": "white" }] } }
        }));
        making.answers = VecDeque::from([("x-1".to_string(), Ok(game))]);
        assert!(!here(&mut making), "they are asked for");
        assert_eq!(making.reads_for.as_deref(), Some("x-1"));
        assert_eq!(making.answers.len(), 1, "it is still to be drawn");

        // With no definition there is nothing to wait for, nor with no position.
        making.answers = VecDeque::from([("x-2".to_string(), Err(Problem::NeedsAccount))]);
        assert!(here(&mut making));
        making.reads_for = None;
        let empty = info(serde_json::json!({}));
        making.answers = VecDeque::from([("x-1".to_string(), Ok(empty))]);
        assert!(here(&mut making));
        assert_eq!(making.reads_for, None, "nothing is read for it");
    }

    #[test]
    fn a_board_is_drawn_from_its_sample_in_play_else_from_its_start() {
        let empty = info(serde_json::json!({
            "start": { "cells": {}, "reserves": { "white": { "stone": 3 } } },
            "preview": { "a1": [{ "piece": "stone", "color": "white" }] },
        }));
        let drawn = sample(&empty, None).unwrap();
        assert_eq!(drawn.cells["a1"], piece("white"));
        assert_eq!(
            drawn.reserves["white"]["stone"], 3,
            "its reserves are the start's"
        );

        let full = info(serde_json::json!({
            "start": { "cells": { "b2": [{ "piece": "stone", "color": "black" }] } },
        }));
        assert_eq!(sample(&full, None).unwrap().cells["b2"], piece("black"));
    }

    #[test]
    fn a_game_with_nothing_to_draw_is_not_drawn() {
        assert_eq!(sample(&info(serde_json::json!({})), None), None);
        let empty = info(serde_json::json!({ "start": { "cells": {} } }));
        assert_eq!(sample(&empty, None), None, "no position is made up");
        // A view sent for a table that is not drawn as one says nothing of a board.
        let view = info(serde_json::json!({ "sample_view": { "table": [] } }));
        assert_eq!(sample(&view, None), None);
    }

    #[test]
    fn a_card_game_is_drawn_from_its_sample_view_laid_as_its_table() {
        let patience = info(serde_json::json!({
            "actions": [{ "id": "move", "label": "Move", "type": "patience" }],
            "cards": { "types": [{ "id": "hearts-1", "label": "A" }] },
            "sample_view": { "table": [
                { "id": "t1", "count": 2, "cards": [{}, { "id": "hearts-1", "up": true }] },
                { "id": "stock", "count": 3 },
            ] },
        }));
        let drawn = sample(&patience, None).unwrap();
        let zones = drawn.card_zones();
        assert_eq!(zones["t1"].len(), 2);
        assert_eq!(zones["t1"][1].id, "hearts-1");
        assert_eq!(zones["stock"].len(), 3);
        assert!(drawn.cells.is_empty());
    }

    fn def(id: &str, family: Option<&str>, clients: &[&str]) -> GameDef {
        GameDef {
            id: id.into(),
            name: id.into(),
            seats_required: 2,
            family: family.map(Into::into),
            description: String::new(),
            prototype: false,
            version: "1.0.0".into(),
            tutorials: 0,
            private: false,
            clients: clients.iter().map(|c| c.to_string()).collect(),
            withdrawn: false,
            arranges: false,
        }
    }

    fn ready(server: &str, defs: Vec<GameDef>) -> ServerStatus {
        ServerStatus {
            server: server.into(),
            connection: Connection::Ready(crate::net::session::Snapshot {
                server: server.into(),
                version: "1".into(),
                api_version: "1.49.0".into(),
                defs,
                games: vec![],
                own: vec![],
                account: None,
                session_ended: false,
            }),
            notices: vec![],
            retry_in: None,
        }
    }

    fn asked(requests: &std::sync::mpsc::Receiver<Request>) -> Vec<String> {
        requests
            .try_iter()
            .filter_map(|r| match r {
                Request::GameInfo { game_def_id } => Some(game_def_id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn each_game_whose_picture_is_not_of_its_look_is_asked_for_one_at_a_time() {
        let (mut making, looks) = making(&["new", "old", "good", "empty"]);
        let said = |s: &str| Some(s.to_string());
        making.record = Record::from([
            ("old".into(), said("then")),
            ("good".into(), said("now")),
            ("empty".into(), None),
        ]);
        let defs = ["bare", "good", "new", "old", "empty"].map(|id| def(id, None, &[]));
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.insert_resource(net)
            .insert_resource(making)
            .insert_resource(looks)
            .insert_resource(ready("http://127.0.0.1:1", defs.to_vec()))
            .add_systems(Update, (queue_games, ask_next).chain());
        for game in ["new", "old", "empty"] {
            app.update();
            app.update();
            assert_eq!(asked(&requests), [game], "the next waits for the answer");
            let mut making = app.world_mut().resource_mut::<Making>();
            assert!(!making.is_drawn());
            making.answered(game.into(), Err(Problem::NeedsAccount));
            making.answers.clear();
        }
        app.update();
        assert!(asked(&requests).is_empty());
        assert!(app.world().resource::<Making>().is_drawn());
    }

    #[test]
    fn the_pictures_kept_before_are_deleted_and_nothing_else() {
        let folder = std::env::temp_dir().join(format!("bingle-3d-kept-{}", std::process::id()));
        let kept = "0a".repeat(32);
        let write = |name: &str| {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(name), b"x").unwrap();
        };
        for name in [kept.clone(), format!("{kept}.12-0.part")] {
            write(&name);
        }
        drop_kept(&folder);
        assert!(!folder.exists());
        for name in [kept.as_str(), "mine.png", &format!("{kept}.png")] {
            write(name);
        }
        drop_kept(&folder);
        assert!(!folder.join(&kept).exists());
        assert!(folder.join("mine.png").exists() && folder.join(format!("{kept}.png")).exists());
        std::fs::remove_dir_all(&folder).unwrap();
        drop_kept(&folder);
    }

    #[test]
    fn what_is_read_back_is_written_as_a_picture_without_what_pads_its_rows() {
        let row = PIXELS as usize * 4;
        let mut read = Vec::new();
        for _ in 0..PIXELS {
            read.extend(std::iter::repeat_n(9, row));
            read.extend([0; 32]);
        }
        let pixels = rows(&read).unwrap();
        assert_eq!(pixels, vec![9; row * PIXELS as usize]);
        assert!(png(pixels).unwrap().starts_with(b"\x89PNG"));
        assert_eq!(rows(&read[..100]), None);
        assert_eq!(rows(&read[1..]), None);
        assert_eq!(rows(&[]), None);
        assert!(png(vec![0; 12]).is_err());
    }

    #[test]
    fn what_a_frame_uploads_is_held_down_only_while_no_game_is_open() {
        let mut app = App::new();
        app.init_resource::<WatchStatus>()
            .init_resource::<RenderAssetBytesPerFrame>()
            .add_systems(Update, pace_uploads);
        let mut most = |game: Option<crate::net::Target>| {
            app.world_mut().resource_mut::<WatchStatus>().target = game;
            app.update();
            app.world().resource::<RenderAssetBytesPerFrame>().max_bytes
        };
        assert_eq!(most(None), Some(UPLOADS));
        let room = crate::net::Target::Room("ABC".into());
        assert_eq!(most(Some(room)), None);
        assert_eq!(most(None), Some(UPLOADS));
    }

    /// Where a point falls in the picture of a camera.
    fn seen(orbit: &OrbitCamera, p: Vec3) -> Vec2 {
        let v = orbit.transform().to_matrix().inverse().transform_point3(p);
        Vec2::new(v.x, v.y) / (-v.z * (FOV / 2.0).tan())
    }

    #[test]
    fn a_board_fills_its_picture_from_the_players_side_and_is_in_the_middle() {
        let half = 0.2;
        let corners: Vec<Vec3> = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)]
            .iter()
            .map(|(x, z)| Vec3::new(x * half + 0.1, 0.03, z * half))
            .collect();
        let orbit = frame(&corners);
        assert_eq!(orbit.yaw, 0.0, "from the player's side");
        let at: Vec<Vec2> = corners.iter().map(|c| seen(&orbit, *c)).collect();
        let (lo, hi) = at.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        // Every corner in the picture; the widest way filled to its margin.
        assert!(
            lo.min_element() >= -1.0 && hi.max_element() <= 1.0,
            "{lo} {hi}"
        );
        let widest = (hi - lo).max_element() / 2.0;
        assert!((widest - (1.0 - MARGIN)).abs() < 0.01, "{widest}");
        // In the middle both ways.
        assert!(((lo + hi) / 2.0).length() < 0.01, "{lo} {hi}");
        // The near edge, nearer the camera, is the wider.
        let near = (at[1].x - at[2].x).abs();
        let far = (at[0].x - at[3].x).abs();
        assert!(near > far);
    }

    #[test]
    fn a_bigger_board_is_seen_from_further_back() {
        let square = |half: f32| -> Vec<Vec3> {
            [(-1.0, -1.0), (1.0, 1.0)]
                .iter()
                .map(|(x, z)| Vec3::new(x * half, 0.0, z * half))
                .collect()
        };
        assert!(frame(&square(0.4)).radius > frame(&square(0.2)).radius);
    }
}
