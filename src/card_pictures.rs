//! The pictures on the games' cards in the main screen (the *New* gallery, and the larger one
//! in a game's setup): each game in play, drawn by this client with its own models and
//! materials, as the table would show it.
//!
//! - **What is drawn**: a sample position the server sends, never one made up here
//!   (`sample`): a card game's `sample_view` laid out as its table lays it; a game that starts
//!   empty its `preview`; any other its `start`. A game with none of them, or whose look the
//!   server offers and has not given yet, is not drawn: its card shows its look's picture
//!   (`[card.pictures]`), or a blank square.
//! - **How**: one game at a time, while no game is open. Its board (or its cards) is laid as
//!   the table lays it (`board::lay_picture`, `card_table::lay_picture`), on a render layer of
//!   its own with a sun of its own, under a camera from the player's side that frames it
//!   (`frame`) and draws into an image, with the effects a camera has by default. Once
//!   everything it draws has loaded and the renderer has no pipeline left to compile, a few
//!   frames more let the temporal effects settle; then the camera, the sun and the board go,
//!   and the image is the card's (`CardPictures::drawn`). So the gallery costs nothing once
//!   its pictures are made.
//! - **Which**: of each family the member its card shows, the default one until the player
//!   chooses another; each member has its own picture, drawn when it is first chosen, and the
//!   family's stands in for it until then. A family can have fifty members with a large look
//!   each, which at the first start would be read and drawn for nobody to see.
//!   The pictures are of one server's games: another server's are drawn anew.
//! - **The window stays quick meanwhile**: a frame hands the graphics card only so much of what
//!   was read (`UPLOADS`) while no game is open. All of a large look in one frame holds up the
//!   next for a quarter of a second, and the pointer, which the client draws, with it.
//! - **Kept between starts** (`kept_pictures.rs`): a picture drawn is read back from the graphics
//!   card and kept on disk. At the next start, of this version or a later one, the kept ones are
//!   shown at once, off the main thread until they are here. One whose definition the server's
//!   list says is the one it was drawn from (`GameDef::digest`) is done with that; for another
//!   (or from an older server, which does not say) the definition is asked for, and only one
//!   drawn from another sample is drawn again. Those with none kept come first.
//! - **Drawn for the files** (`--card-pictures DIR`, [`Making`]): every game of the server's that has a look,
//!   not only the one of each family, each written to the folder as a PNG, and then the run ends. Nothing
//!   else is different, so the files look as the client draws them, but that no time goes by.
//!   `assets-src/card_pictures.py` runs it.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::f32::consts::PI;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bevy::app::{HierarchyPropagatePlugin, Propagate};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::ecs::system::SystemParam;
use bevy::light::EnvironmentMapLight;
use bevy::prelude::*;
use bevy::render::gpu_readback::{ReadbackComplete, ReadbackOnce};
use bevy::render::render_asset::{
    RenderAssetBytesPerFrame, RenderAssetBytesPerFrameLimiter, reset_render_asset_bytes_per_frame,
};
use bevy::render::render_resource::{PipelineCache, TextureFormat, TextureUsages};
use bevy::render::renderer::RenderAdapterInfo;
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::appearance::{Appearance, Appearances};
use crate::board::BoardWood;
use crate::browser::{CardPictures, ChosenMembers};
use crate::camera::OrbitCamera;
use crate::environment::{Chosen, Environments};
use crate::families::families;
use crate::kept_pictures::{self, Drawn as DrawnFrom, Facts, Folder};
use crate::net::api::{GameDef, GameInfo, GameState, Position};
use crate::net::server_url::ServerUrl;
use crate::net::session::Problem;
use crate::net::{Connection, Net, Request, ServerStatus, WatchStatus};
use crate::picture_record::{Record, digests};
use crate::stock::Stock;
use crate::table::Table;

pub struct CardPicturesPlugin {
    /// A run a script limits (`--frames`), which leaves the player's kept pictures alone.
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
                .add_systems(Update, pace_uploads);
        }
        app.init_resource::<crate::toon::Toons>()
            .init_resource::<crate::rig::Rigs>()
            .init_resource::<crate::outline::Outlines>();
        if let Some(into) = &self.into {
            app.insert_resource(Making::new(into.clone()))
                .add_systems(Startup, stop_the_clock)
                .add_systems(Update, end_making.after(finish_drawing));
        } else if let Some(folder) = Folder::of_run(self.scripted, kept_pictures::folder_named()) {
            app.insert_resource(Keeping {
                folder,
                drawn: kept_pictures::drawn(),
                gpu: None,
            })
            .add_systems(Startup, name_card);
        }
        app.insert_resource(waiting)
            .init_resource::<Samples>()
            .init_resource::<ChosenMembers>()
            .add_plugins(HierarchyPropagatePlugin::<RenderLayers>::new(PostUpdate))
            .add_systems(
                Update,
                (
                    queue_games.run_if(
                        resource_changed::<ServerStatus>
                            .or_eager(resource_changed::<Appearances>)
                            .or_eager(resource_changed::<ChosenMembers>),
                    ),
                    take_kept,
                    ask_next,
                    start_drawing,
                    finish_drawing,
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
/// shadows' filtering) to settle: few, since nothing in a picture moves and some were drawn
/// before (#202: 12 look the same, and take twice as long). And the most a picture waits for
/// everything before it is taken as it is.
const SETTLE: u32 = 4;
const GIVE_UP: u32 = 900;
/// How many bytes of textures and meshes a frame hands to the graphics card while no game is
/// open, at most, but for the last of them, which is handed over whole: about one texture of
/// 2,048 pixels a side with its mipmaps.
const UPLOADS: usize = 16 << 20;
/// Where a picture is drawn from while nothing is drawn round it: the panel's blank.
const BACKGROUND: Color = Color::srgb(0.15, 0.16, 0.18);

/// The games whose pictures are still to be drawn, for the server their ids are of, and the
/// one being drawn.
#[derive(Resource, Default)]
pub struct Samples {
    server: Option<String>,
    queue: VecDeque<String>,
    /// The game whose definition the network thread has been asked for, and its answers.
    asked: Option<String>,
    answers: VecDeque<(String, Result<GameInfo, Problem>)>,
    /// Drawn, or with nothing to draw.
    tried: HashSet<String>,
    drawing: Option<Drawing>,
    /// The games whose kept pictures were looked for, and the readings under way.
    looked_for: HashSet<String>,
    reading: Vec<Mutex<Receiver<Kept>>>,
    /// The digest of each game's definition, as the server's list has it (`GameDef::digest`).
    digests: HashMap<String, String>,
    /// The games whose cards show a kept picture, and the digest of the sample it was drawn from,
    /// until it is known whether the sample is still that.
    unchecked: HashMap<String, String>,
    /// How many pictures were drawn.
    drew: usize,
    /// When the first picture of this server's was asked for, to log how long they took.
    began: Option<Instant>,
    /// What the pictures drawn so far were drawn with, kept until every picture is: a texture
    /// let go of is read again, and its mipmaps made again (`textures.rs`), for the next
    /// picture that has it, which holds up a frame.
    kept: HashSet<UntypedHandle>,
    /// The game whose picture is next, once the models of it are asked for (`Stock::read_for_picture`).
    reads_for: Option<String>,
}

impl Samples {
    /// Whether every game of the server's list has its picture, or has none to have.
    pub fn is_done(&self) -> bool {
        !self.tried.is_empty()
            && self.queue.is_empty()
            && self.asked.is_none()
            && self.answers.is_empty()
            && self.drawing.is_none()
            && self.reading.is_empty()
    }

    /// As it is once all are.
    #[cfg(test)]
    pub fn done() -> Self {
        Samples {
            tried: HashSet::from(["x-1".to_string()]),
            ..Self::default()
        }
    }

    /// The games with no kept picture first, as they were otherwise.
    fn kept_last(&mut self) {
        let Samples {
            queue, unchecked, ..
        } = self;
        queue
            .make_contiguous()
            .sort_by_key(|game| unchecked.contains_key(game));
    }

    /// The network thread's answer for a game's definition.
    pub fn answered(&mut self, game: String, result: Result<GameInfo, Problem>) {
        if self.asked.as_deref() == Some(game.as_str()) {
            self.asked = None;
            self.answers.push_back((game, result));
        }
    }
}

/// Where this run keeps its pictures, and how it draws them.
#[derive(Resource)]
struct Keeping {
    folder: Folder,
    drawn: String,
    /// The graphics card pictures are drawn with; nothing is kept when it is not known.
    gpu: Option<String>,
}

/// Every game's picture being drawn into a folder.
#[derive(Resource)]
struct Making {
    into: PathBuf,
    /// The digest of each game's look, as it is now.
    now: BTreeMap<String, String>,
    record: Record,
    /// The pictures on their way to their files, each with its game.
    writing: Vec<(String, Mutex<Written>)>,
    /// What went wrong, for which the run fails.
    failed: Vec<String>,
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
            writing: Vec::new(),
            failed: Vec::new(),
        }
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
                .and_then(kept_pictures::png)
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
fn end_making(mut making: ResMut<Making>, samples: Res<Samples>, mut exit: MessageWriter<AppExit>) {
    let drawn = samples.server.is_some()
        && samples.queue.is_empty()
        && samples.asked.is_none()
        && samples.answers.is_empty()
        && samples.drawing.is_none();
    if !making.all_written() || !drawn {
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

fn name_card(mut keeping: ResMut<Keeping>, gpu: Option<Res<RenderAdapterInfo>>) {
    keeping.gpu = gpu.map(|gpu| format!("{:?}", **gpu));
}

/// A kept picture, read: its game, what it was drawn from, and the picture.
struct Kept {
    game: String,
    from: DrawnFrom,
    image: Image,
}

/// What a picture depends on but its game, where there is a folder to keep pictures in.
#[derive(SystemParam)]
struct Depends<'w> {
    keeping: Option<Res<'w, Keeping>>,
    wood: Option<Res<'w, BoardWood>>,
    environments: Option<Res<'w, Environments>>,
    chosen: Option<Res<'w, Chosen>>,
}

impl Depends<'_> {
    /// All of it for a game of this server's list, if pictures are kept.
    fn facts(
        &self,
        server: &str,
        game: &str,
        version: &str,
        look: Option<&Appearance>,
    ) -> Option<Facts> {
        let keeping = self.keeping.as_ref()?;
        let environments = self.environments.as_ref()?;
        Some(Facts {
            origin: ServerUrl::parse(server).ok()?.origin(),
            game: game.into(),
            version: version.into(),
            drawn: keeping.drawn.clone(),
            gpu: keeping.gpu.clone()?,
            wood: self.wood.as_ref()?.0,
            environment: crate::scene::picture_light(environments.chosen(self.chosen.as_ref()?)?),
            look: look.map_or_else(String::new, Appearance::digest),
            private: look.is_some_and(|l| l.private),
        })
    }
}

/// A picture being drawn: its game, what draws it, and how far it has got.
struct Drawing {
    game: String,
    root: Entity,
    camera: Entity,
    sun: Entity,
    image: Handle<Image>,
    /// What it depends on, and the digest of the sample it is drawn from.
    facts: Option<Facts>,
    sample: String,
    /// The server's own digest of the definition that is in.
    said: String,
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

/// The games to draw, in the gallery's order: the member of each family that its card shows,
/// leaving out a game whose look the server offers and the client does not have yet, which
/// would be drawn in the standard look the table does not show it in.
fn order(defs: &[GameDef], appearances: &Appearances, chosen: &ChosenMembers) -> Vec<String> {
    let waits = |d: &GameDef| d.offers_look() && appearances.for_game(&d.id).is_none();
    families(defs)
        .iter()
        .map(|f| f.member(chosen.of(&f.id)).def)
        .filter(|d| !waits(d))
        .map(|d| d.id.clone())
        .collect()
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

/// Whether the games' pictures may be drawn now: not while a game is open, or being opened.
fn between_games(watch: &WatchStatus) -> bool {
    watch.target.is_none() && watch.table.is_none()
}

/// The games to draw, once the server's list is read: anew for another server, and those not
/// drawn yet for the same one (a look the server offered has come, or the player chose another
/// member of a family).
fn queue_games(
    mut commands: Commands,
    status: Res<ServerStatus>,
    (appearances, chosen): (Res<Appearances>, Res<ChosenMembers>),
    depends: Depends,
    (mut samples, mut pictures): (ResMut<Samples>, ResMut<CardPictures>),
    making: Option<Res<Making>>,
) {
    let Connection::Ready(snap) = &status.connection else {
        return;
    };
    if samples.server.as_deref() != Some(snap.server.as_str()) {
        if let Some(d) = samples.drawing.take() {
            take_down(&mut commands, &d);
        }
        *samples = Samples {
            server: Some(snap.server.clone()),
            ..default()
        };
        pictures.forget_drawn();
    }
    samples.digests = snap
        .defs
        .iter()
        .map(|d| (d.id.clone(), d.digest.clone()))
        .collect();
    let Samples {
        queue,
        tried,
        asked,
        answers,
        drawing,
        ..
    } = &mut *samples;
    let busy: Vec<&str> = asked
        .iter()
        .map(String::as_str)
        .chain(answers.iter().map(|(game, _)| game.as_str()))
        .chain(drawing.iter().map(|d| d.game.as_str()))
        .collect();
    let all = match &making {
        Some(making) => making.wanted(&snap.defs, &appearances),
        None => order(&snap.defs, &appearances, &chosen),
    };
    let wanted: Vec<String> = all
        .into_iter()
        .filter(|id| !tried.contains(id) && !busy.contains(&id.as_str()))
        .collect();
    if *queue != wanted {
        *queue = wanted.into();
    }
    samples.kept_last();
    if let Some(keeping) = &depends.keeping {
        let facts = look_for(
            &mut samples,
            &snap.server,
            &snap.defs,
            &appearances,
            &depends,
        );
        if !facts.is_empty() {
            samples
                .reading
                .push(read_kept(keeping.folder.clone(), facts));
        }
    }
}

/// What the pictures of the games waiting to be drawn depend on, of those not looked for yet.
fn look_for(
    samples: &mut Samples,
    server: &str,
    defs: &[GameDef],
    appearances: &Appearances,
    depends: &Depends,
) -> Vec<Facts> {
    let Samples {
        queue, looked_for, ..
    } = samples;
    let versions: HashMap<&str, &str> = defs
        .iter()
        .map(|d| (d.id.as_str(), d.version.as_str()))
        .collect();
    queue
        .iter()
        .filter_map(|game| {
            let version = versions.get(game.as_str())?;
            let facts = depends.facts(server, game, version, appearances.for_game(game))?;
            looked_for.insert(game.clone()).then_some(facts)
        })
        .collect()
}

/// Reads the kept pictures of these, off the main thread.
fn read_kept(folder: Folder, facts: Vec<Facts>) -> Mutex<Receiver<Kept>> {
    let (send, receive) = channel();
    let read = move || {
        for facts in facts {
            let Some((from, image)) = folder.read(&facts.key(crate::assets::private_digest)) else {
                continue;
            };
            let game = facts.game;
            let kept = Kept { game, from, image };
            // Nobody takes them any more: another server's are shown.
            if send.send(kept).is_err() {
                return;
            }
        }
    };
    let started = std::thread::Builder::new()
        .name("kept pictures".into())
        .spawn(read);
    if let Err(e) = started {
        warn!("the games' kept pictures are not read: {e}");
    }
    Mutex::new(receive)
}

/// Gives the cards the kept pictures read since the last frame, all at once, since the list is
/// made again for them.
fn take_kept(
    mut samples: ResMut<Samples>,
    mut pictures: ResMut<CardPictures>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    if samples.reading.is_empty() {
        return;
    }
    let mut came = Vec::new();
    samples.reading.retain(|receive| {
        let receive = receive.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match receive.try_recv() {
                Ok(kept) => came.push(kept),
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    });
    let Some(images) = images.as_mut().filter(|_| !came.is_empty()) else {
        return;
    };
    debug!("{} kept pictures are here", came.len());
    for kept in came {
        pictures.drawn(kept.game.clone(), images.add(kept.image));
        let said = samples.digests.get(&kept.game);
        if said.is_some_and(|said| kept.from.is_of(said)) {
            samples.tried.insert(kept.game);
        } else {
            samples.unchecked.insert(kept.game, kept.from.sample);
        }
    }
    let Samples { queue, tried, .. } = &mut *samples;
    queue.retain(|game| !tried.contains(game));
    samples.kept_last();
}

/// Asks for the next game's definition, while nothing else is being drawn or asked for.
fn ask_next(
    net: Res<Net>,
    watch: Res<WatchStatus>,
    mut samples: ResMut<Samples>,
    stock: Option<ResMut<Stock>>,
) {
    // The next game's definition is asked for while one is drawn, so it is here as that is
    // done.
    // Nor before the kept pictures are read, which need not be drawn.
    if !between_games(&watch)
        || samples.asked.is_some()
        || !samples.answers.is_empty()
        || !samples.reading.is_empty()
    {
        return;
    }
    let Some(game) = samples.queue.pop_front() else {
        if samples.drawing.is_none()
            && let Some(began) = samples.began.take()
        {
            samples.kept.clear();
            if let Some(mut stock) = stock {
                stock.pictures_are_drawn();
            }
            info!(
                "the games' pictures are drawn: {} games ({} drawn now) in {:.1?}",
                samples.tried.len(),
                samples.drew,
                began.elapsed()
            );
        }
        return;
    };
    samples.began.get_or_insert_with(Instant::now);
    net.send(Request::GameInfo {
        game_def_id: game.clone(),
    });
    samples.asked = Some(game);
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
    Option<ResMut<'w, Stock>>,
);

/// Whether the models of the next game's picture are here, which are asked for the first time. A board
/// asks for each part of each of its look's models by itself, and Bevy would read the file for every one.
fn models_are_here(
    samples: &mut Samples,
    appearances: &Appearances,
    server: &AssetServer,
    stock: Option<&mut Stock>,
) -> bool {
    let (Some((game, Ok(info))), Some(stock)) = (samples.answers.front(), stock) else {
        return true;
    };
    if samples.reads_for.as_ref() != Some(game) {
        // Its kept picture is still what it would be drawn as, or there is nothing to draw.
        let shown = samples.unchecked.get(game);
        let look = appearances.for_game(&info.id);
        if shown.is_some_and(|shown| *shown == kept_pictures::sample_of(info))
            || sample(info, look).is_none()
        {
            return true;
        }
        stock.read_for_picture(look, server);
        samples.reads_for = Some(game.clone());
    }
    stock.has_for_pictures(server)
}

/// Lays the game whose definition has come, with its camera and its sun.
#[allow(clippy::too_many_arguments)]
fn start_drawing(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut samples: ResMut<Samples>,
    appearances: Res<Appearances>,
    wood: Res<BoardWood>,
    (environments, chosen): (Res<Environments>, Res<Chosen>),
    (status, depends, mut pictures): (Res<ServerStatus>, Depends, ResMut<CardPictures>),
    mut making: Option<ResMut<Making>>,
    (server, mut meshes, mut materials, mut images, mut toons, mut rigs, mut outlines, mut stock): Laying,
) {
    if !between_games(&watch) {
        // What was read for it is let go of as a game is opened.
        samples.reads_for = None;
        return;
    }
    if samples.drawing.is_some()
        || !models_are_here(&mut samples, &appearances, &server, stock.as_deref_mut())
    {
        return;
    }
    let Some((game, result)) = samples.answers.pop_front() else {
        return;
    };
    samples.reads_for = None;
    let info = match result {
        Ok(info) => info,
        Err(problem) => {
            warn!("no picture of {game}: {}", problem.message());
            if let Some(making) = &mut making {
                making.failed.push(format!("{game}: {}", problem.message()));
            }
            samples.tried.insert(game);
            return;
        }
    };
    let digest = kept_pictures::sample_of(&info);
    let said = samples.digests.get(&game).cloned().unwrap_or_default();
    let look = appearances.for_game(&info.id);
    let facts = match &status.connection {
        Connection::Ready(snap) => snap
            .defs
            .iter()
            .find(|d| d.id == game)
            .and_then(|d| depends.facts(&snap.server, &game, &d.version, look)),
        _ => None,
    };
    let shown = samples.unchecked.remove(&game);
    if shown.as_deref() == Some(digest.as_str()) {
        samples.tried.insert(game);
        if let (Some(keeping), Some(facts)) = (&depends.keeping, facts)
            && !said.is_empty()
        {
            note(keeping.folder.clone(), facts, said);
        }
        return;
    }
    let (Some(position), Some(env)) = (sample(&info, look), environments.chosen(&chosen)) else {
        if shown.is_some() {
            pictures.forget(&game);
        }
        if let Some(making) = &mut making {
            making.record.insert(game.clone(), None);
        }
        samples.tried.insert(game);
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
    // To be read back, to be kept.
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
    samples.drawing = Some(Drawing {
        game,
        root,
        camera,
        sun,
        image,
        facts,
        sample: digest,
        said,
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

/// Counts the frames of the picture being drawn, and once it has settled, gives it to its card
/// and takes down what drew it; or takes it down unfinished when a game is opened, to be drawn
/// again afterwards.
#[allow(clippy::too_many_arguments)]
fn finish_drawing(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut samples: ResMut<Samples>,
    mut pictures: ResMut<CardPictures>,
    waiting: Res<Waiting>,
    assets: Loaded,
    (keeping, mut making): (Option<Res<Keeping>>, Option<ResMut<Making>>),
    (children, parts, skies): Drawn,
) {
    let Some(drawing) = samples.drawing.as_mut() else {
        return;
    };
    if !between_games(&watch) {
        let drawing = samples.drawing.take().expect("one is drawn");
        take_down(&mut commands, &drawing);
        samples.queue.push_front(drawing.game);
        return;
    }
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
    if drawing.settled < SETTLE && drawing.frames < GIVE_UP {
        return;
    }
    let drawing = samples.drawing.take().expect("one is drawn");
    if drawing.frames >= GIVE_UP {
        warn!("the picture of {} is taken unfinished", drawing.game);
        if let Some(making) = &mut making {
            making.failed.push(format!("{}: unfinished", drawing.game));
        }
    } else if let Some(making) = &mut making {
        making.write(&mut commands, &drawing.game, &drawing.image);
    } else if let (Some(keeping), Some(facts)) = (keeping, drawing.facts.clone()) {
        keep(&mut commands, &keeping.folder, facts, &drawing);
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
    samples.kept.extend(made_with);
    take_down(&mut commands, &drawing);
    pictures.drawn(drawing.game.clone(), drawing.image.clone());
    samples.drew += 1;
    samples.tried.insert(drawing.game);
}

/// Notes, off the main thread, that a kept picture's sample is still in the definition the server
/// has now (`Folder::still_of`).
fn note(folder: Folder, facts: Facts, said: String) {
    bevy::tasks::IoTaskPool::get()
        .spawn(async move {
            let key = facts.key(crate::assets::private_digest);
            if let Err(e) = folder.still_of(&key, &said) {
                debug!("a kept picture is not noted as the definition's: {e}");
            }
        })
        .detach();
}

/// Keeps a picture drawn.
fn keep(commands: &mut Commands, folder: &Folder, facts: Facts, drawing: &Drawing) {
    let (folder, sample, said) = (folder.clone(), drawing.sample.clone(), drawing.said.clone());
    read_back(commands, &drawing.game, &drawing.image, move |pixels| {
        let kept = pixels.and_then(|pixels| {
            let key = facts.key(crate::assets::private_digest);
            folder.write(&key, (&sample, &said), pixels)
        });
        if let Err(e) = kept {
            warn_once!("a game's picture is not kept: {e}");
        }
    });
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
            let work =
                async move { then(kept_pictures::rows(&data).ok_or("its size is another".into())) };
            bevy::tasks::IoTaskPool::get().spawn(work).detach();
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

    /// A picture is not laid before its look's models are here; one that is kept already, and would be drawn
    /// the same, has nothing read for it, nor has a game with nothing to draw.
    #[test]
    fn a_picture_waits_for_its_models_unless_the_kept_one_is_still_right() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<bevy::gltf::Gltf>();
        let server = app.world().resource::<AssetServer>().clone();
        let look = "format = 1\ngames = [\"x-1\"]\n[pieces.man]\nmodel = \"models/no-such.glb\"\n";
        let looks = Appearances(vec![Appearance::parse(look).unwrap()]);
        app.init_resource::<Stock>();
        let game = info(serde_json::json!({
            "start": { "cells": { "a1": [{ "piece": "man", "color": "white" }] } }
        }));
        let mut samples = Samples {
            answers: VecDeque::from([("x-1".to_string(), Ok(game.clone()))]),
            unchecked: HashMap::from([("x-1".into(), kept_pictures::sample_of(&game))]),
            ..default()
        };
        let mut here = |samples: &mut Samples| {
            let mut stock = app.world_mut().resource_mut::<Stock>();
            models_are_here(samples, &looks, &server, Some(&mut *stock))
        };
        assert!(here(&mut samples));
        assert_eq!(samples.reads_for, None);

        samples.unchecked.clear();
        assert!(!here(&mut samples), "they are asked for");
        assert_eq!(samples.reads_for.as_deref(), Some("x-1"));
        assert_eq!(samples.answers.len(), 1, "it is still to be drawn");

        // With no definition there is nothing to wait for, nor with no position.
        samples.answers = VecDeque::from([("x-2".to_string(), Err(Problem::NeedsAccount))]);
        assert!(here(&mut samples));
        samples.reads_for = None;
        let empty = info(serde_json::json!({}));
        samples.answers = VecDeque::from([("x-1".to_string(), Ok(empty))]);
        assert!(here(&mut samples));
        assert_eq!(samples.reads_for, None, "nothing is read for it");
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
            digest: String::new(),
            arranges: false,
        }
    }

    #[test]
    fn of_a_family_only_the_member_its_card_shows_is_drawn() {
        let defs = [
            def("sq-7", Some("sq"), &[]),
            def("sq", Some("sq"), &[]),
            def("sq-9", Some("sq"), &[]),
            def("hx", None, &[]),
            // Its look comes from the server, and is not here yet.
            def("offered", None, &[crate::net::api::CLIENT]),
        ];
        let mut chosen = ChosenMembers::default();
        let looks = Appearances::default();
        // The gallery's order (by title).
        assert_eq!(order(&defs, &looks, &chosen), ["hx", "sq"]);
        chosen.choose("sq", "sq-9");
        assert_eq!(order(&defs, &looks, &chosen), ["hx", "sq-9"]);
    }

    fn asking(server: &str, defs: Vec<GameDef>) -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<Samples>()
            .init_resource::<CardPictures>()
            .init_resource::<ChosenMembers>()
            .init_resource::<Appearances>()
            .insert_resource(ready(server, defs))
            .add_systems(Update, (queue_games, ask_next).chain());
        (app, requests)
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
    fn one_game_is_asked_for_at_a_time_between_games_and_anew_for_another_server() {
        let defs = vec![def("a", None, &[]), def("b", None, &[])];
        let (mut app, requests) = asking("http://127.0.0.1:1", defs.clone());
        app.update();
        app.update();
        assert_eq!(asked(&requests), ["a"], "the next waits for the answer");
        app.world_mut()
            .resource_mut::<Samples>()
            .answered("a".into(), Err(Problem::NeedsAccount));
        // A game opened: nothing more is asked for until it is left.
        app.world_mut().resource_mut::<WatchStatus>().target =
            Some(crate::net::Target::Room("ABC".into()));
        {
            // As `start_drawing` takes an answer with nothing to draw.
            let mut samples = app.world_mut().resource_mut::<Samples>();
            samples.answers.clear();
            samples.tried.insert("a".into());
        }
        app.update();
        assert!(asked(&requests).is_empty());
        app.world_mut().resource_mut::<WatchStatus>().target = None;
        app.update();
        assert_eq!(asked(&requests), ["b"]);

        // Another server's games are other games, though their ids are the same.
        app.insert_resource(ready("http://127.0.0.1:2", defs));
        app.update();
        assert_eq!(asked(&requests), ["a"]);
    }

    #[test]
    fn another_member_is_asked_for_once_the_player_chooses_it() {
        let defs = vec![def("sq", Some("sq"), &[]), def("sq-9", Some("sq"), &[])];
        let (mut app, requests) = asking("http://127.0.0.1:1", defs);
        app.update();
        assert_eq!(asked(&requests), ["sq"]);
        {
            // As `start_drawing` takes an answer with nothing to draw.
            let mut samples = app.world_mut().resource_mut::<Samples>();
            samples.asked = None;
            samples.tried.insert("sq".into());
        }
        app.update();
        assert!(asked(&requests).is_empty());
        assert!(app.world().resource::<Samples>().is_done());
        let mut chosen = app.world_mut().resource_mut::<ChosenMembers>();
        chosen.choose("sq", "sq-9");
        app.update();
        assert_eq!(asked(&requests), ["sq-9"]);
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

    /// An app that keeps pictures in this folder and shows a server's games: nothing is rendered,
    /// so a picture begun is never done.
    fn keeping(
        folder: &Folder,
        server: &str,
        defs: Vec<GameDef>,
    ) -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<Samples>()
            .init_resource::<CardPictures>()
            .init_resource::<ChosenMembers>()
            .init_resource::<Appearances>()
            .init_resource::<BoardWood>()
            .init_resource::<Environments>()
            .init_resource::<Chosen>()
            .init_resource::<crate::toon::Toons>()
            .init_resource::<crate::rig::Rigs>()
            .init_resource::<crate::outline::Outlines>()
            .insert_resource(Keeping {
                folder: folder.clone(),
                drawn: "this way".into(),
                gpu: Some("this card".into()),
            })
            .insert_resource(ready(server, defs))
            .add_systems(
                Update,
                (queue_games, take_kept, ask_next, start_drawing).chain(),
            );
        (app, requests)
    }

    /// Runs the app until the kept pictures are read and a game is asked for, and says which.
    fn first_asked(app: &mut App, requests: &std::sync::mpsc::Receiver<Request>) -> Vec<String> {
        for _ in 0..500 {
            app.update();
            let asked = asked(requests);
            if !asked.is_empty() {
                return asked;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("nothing was asked for");
    }

    /// A game's definition with one piece on its board.
    fn game(id: &str, at: &str) -> GameInfo {
        info(serde_json::json!({ "id": id,
            "start": { "cells": { at: [{ "piece": "stone", "color": "white" }] } } }))
    }

    fn answer(app: &mut App, info: GameInfo) {
        let mut samples = app.world_mut().resource_mut::<Samples>();
        samples.answered(info.id.clone(), Ok(info));
        app.update();
    }

    /// Keeps a picture of the game as this app would one it drew.
    fn keep_one(app: &mut App, folder: &Folder, server: &str, info: &GameInfo) {
        let world = app.world_mut();
        let mut state = bevy::ecs::system::SystemState::<Depends>::new(world);
        let facts = state
            .get(world)
            .unwrap()
            .facts(server, &info.id, "1.0.0", None)
            .unwrap();
        let key = facts.key(String::new);
        folder
            .write(
                &key,
                (&kept_pictures::sample_of(info), "a digest"),
                kept_pictures::tests::pixels(3),
            )
            .unwrap();
    }

    const SERVER: &str = "http://127.0.0.1:1";

    #[test]
    fn a_kept_picture_of_the_definition_the_list_names_is_not_asked_about() {
        let folder = kept_pictures::tests::scratch("digest");
        let named = |id: &str, digest: &str| GameDef {
            digest: digest.into(),
            ..def(id, None, &[])
        };
        // `keep_one` keeps a picture of the definition whose digest is "a digest".
        let defs = vec![
            named("a", "a digest"),
            named("b", "another"),
            named("c", ""),
        ];
        let (mut app, requests) = keeping(&folder, SERVER, defs.clone());
        for id in ["a", "b", "c"] {
            keep_one(&mut app, &folder, SERVER, &game(id, "a1"));
        }
        // Which of the two is first is as their files are read.
        let mut both = Vec::new();
        for _ in 0..2 {
            let asked = first_asked(&mut app, &requests);
            answer(&mut app, game(&asked[0], "a1"));
            both.extend(asked);
        }
        both.sort();
        assert_eq!(
            both,
            ["b", "c"],
            "another definition, and an older server's"
        );
        assert!(app.world().resource::<CardPictures>().has("a"));
        assert!(app.world().resource::<Samples>().is_done());
        // Their samples are the same after all. That is noted of `b`, off the main thread, so a
        // later start asks nothing of it; of `c` nothing can be.
        for _ in 0..500 {
            let (mut app, requests) = keeping(&folder, SERVER, defs.clone());
            if first_asked(&mut app, &requests) == ["c"] {
                answer(&mut app, game("c", "a1"));
                if app.world().resource::<Samples>().is_done() {
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("b is asked about at every start");
    }

    #[test]
    fn a_kept_picture_is_shown_before_anything_is_asked_for_and_stays_while_its_sample_does() {
        let folder = kept_pictures::tests::scratch("shown");
        let defs = vec![
            def("a", None, &[]),
            def("b", None, &[]),
            def("c", None, &[]),
        ];
        let (mut app, requests) = keeping(&folder, SERVER, defs);
        for id in ["a", "c", "not-listed"] {
            keep_one(&mut app, &folder, SERVER, &game(id, "a1"));
        }
        let asked_first = first_asked(&mut app, &requests);
        let pictures = app.world().resource::<CardPictures>();
        let shown = pictures.drawn_of("a").expect("shown from disk");
        assert!(pictures.has("c"));
        assert!(!pictures.has("not-listed"), "only a game of the list's");
        assert_eq!(asked_first, ["b"], "one with none kept comes first");
        answer(&mut app, info(serde_json::json!({ "id": "b" })));
        // Then each kept one is checked: the same sample, and nothing is drawn.
        assert_eq!(first_asked(&mut app, &requests), ["a"]);
        answer(&mut app, game("a", "a1"));
        let samples = app.world().resource::<Samples>();
        assert!(samples.drawing.is_none() && samples.tried.contains("a"));
        let pictures = app.world().resource::<CardPictures>();
        assert_eq!(pictures.drawn_of("a"), Some(shown), "the same image");
        // Another sample: it is drawn again, what was kept shown until it is done.
        assert_eq!(first_asked(&mut app, &requests), ["c"]);
        answer(&mut app, game("c", "b2"));
        let samples = app.world().resource::<Samples>();
        assert_eq!(samples.drawing.as_ref().unwrap().game, "c");
        assert!(samples.drawing.as_ref().unwrap().facts.is_some());
        assert!(app.world().resource::<CardPictures>().has("c"));
    }

    #[test]
    fn a_kept_picture_of_a_game_with_nothing_to_draw_now_is_taken_away() {
        let folder = kept_pictures::tests::scratch("nothing");
        let (mut app, requests) = keeping(&folder, SERVER, vec![def("a", None, &[])]);
        keep_one(&mut app, &folder, SERVER, &game("a", "a1"));
        assert_eq!(first_asked(&mut app, &requests), ["a"]);
        assert!(app.world().resource::<CardPictures>().has("a"));
        answer(&mut app, info(serde_json::json!({ "id": "a" })));
        assert!(!app.world().resource::<CardPictures>().has("a"));
    }

    #[test]
    fn another_servers_picture_is_never_shown_nor_one_of_another_wood() {
        let folder = kept_pictures::tests::scratch("server");
        let (mut app, requests) = keeping(&folder, "http://127.0.0.1:2", vec![def("a", None, &[])]);
        keep_one(&mut app, &folder, SERVER, &game("a", "a1"));
        first_asked(&mut app, &requests);
        assert!(!app.world().resource::<CardPictures>().has("a"));
        // Back on its own server it is, until the wood is another.
        app.insert_resource(ready(SERVER, vec![def("a", None, &[])]));
        first_asked(&mut app, &requests);
        assert!(app.world().resource::<CardPictures>().has("a"));
        app.insert_resource(BoardWood(crate::look::BOARD_WOODS[1]))
            .insert_resource(Samples::default())
            .insert_resource(CardPictures::default())
            .insert_resource(ready(SERVER, vec![def("a", None, &[])]));
        first_asked(&mut app, &requests);
        assert!(!app.world().resource::<CardPictures>().has("a"));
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
