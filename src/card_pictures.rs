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
//! - **Which first**: each family's member shown by default, then the others, so the
//!   gallery fills first; each member has its own, so the picture changes with the size chip.
//!   The pictures are of one server's games: another server's are drawn anew.

use std::collections::{HashSet, VecDeque};
use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use bevy::app::{HierarchyPropagatePlugin, Propagate};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::light::EnvironmentMapLight;
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, TextureFormat};
use bevy::render::{Render, RenderApp, RenderSystems};

use crate::appearance::{Appearance, Appearances};
use crate::board::BoardWood;
use crate::browser::CardPictures;
use crate::camera::OrbitCamera;
use crate::environment::{Chosen, Environments};
use crate::families::families;
use crate::net::api::{GameDef, GameInfo, GameState, Position};
use crate::net::session::Problem;
use crate::net::{Connection, Net, Request, ServerStatus, WatchStatus};
use crate::table::Table;

pub struct CardPicturesPlugin;

impl Plugin for CardPicturesPlugin {
    fn build(&self, app: &mut App) {
        let waiting = Waiting::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(waiting.clone())
                .add_systems(Render, count_waiting.in_set(RenderSystems::Cleanup));
        }
        app.init_resource::<crate::toon::Toons>()
            .init_resource::<crate::rig::Rigs>()
            .init_resource::<crate::outline::Outlines>();
        app.insert_resource(waiting)
            .init_resource::<Samples>()
            .add_plugins(HierarchyPropagatePlugin::<RenderLayers>::new(PostUpdate))
            .add_systems(
                Update,
                (
                    queue_games.run_if(
                        resource_changed::<ServerStatus>.or_eager(resource_changed::<Appearances>),
                    ),
                    ask_next,
                    start_drawing,
                    finish_drawing,
                )
                    .chain(),
            );
    }
}

/// The render layer the pictures are drawn on, apart from the table and the pointer's hand.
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
/// shadows' filtering) to settle; and the most a picture waits for everything before it is
/// taken as it is.
const SETTLE: u32 = 12;
const GIVE_UP: u32 = 900;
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
    /// When the first picture of this server's was asked for, to log how long they took.
    began: Option<Instant>,
    /// What the pictures drawn so far were drawn with, kept until every picture is: a texture
    /// let go of is read again, and its mipmaps made again (`textures.rs`), for the next
    /// picture that has it, which holds up a frame.
    kept: HashSet<UntypedHandle>,
}

impl Samples {
    /// The network thread's answer for a game's definition.
    pub fn answered(&mut self, game: String, result: Result<GameInfo, Problem>) {
        if self.asked.as_deref() == Some(game.as_str()) {
            self.asked = None;
            self.answers.push_back((game, result));
        }
    }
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

/// How many pipelines the renderer is still compiling, as its last frame left them.
#[derive(Resource, Clone, Default)]
struct Waiting(Arc<AtomicUsize>);

fn count_waiting(cache: Res<PipelineCache>, waiting: Res<Waiting>) {
    waiting
        .0
        .store(cache.waiting_pipelines().count(), Ordering::Relaxed);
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

/// The order the games are drawn in: each family's member shown by default first, then the
/// others; leaving out a game whose look the server offers and the client does not have yet,
/// which would be drawn in the standard look the table does not show it in.
pub fn order(defs: &[GameDef], appearances: &Appearances) -> Vec<String> {
    let waits = |d: &GameDef| d.offers_look() && appearances.for_game(&d.id).is_none();
    let all = families(defs);
    let first = all.iter().map(|f| f.member(None).def);
    let rest = all.iter().flat_map(|f| f.members.iter().map(|m| m.def));
    let mut seen = HashSet::new();
    first
        .chain(rest)
        .filter(|d| !waits(d))
        .filter(|d| seen.insert(d.id.clone()))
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
        timing: None,
        running: None,
        timed_seq: 0,
        bots: Vec::new(),
        seq: None,
        moves: None,
        moves_asked: false,
        again: None,
    }
}

/// Whether the games' pictures may be drawn now: not while a game is open, or being opened.
fn between_games(watch: &WatchStatus) -> bool {
    watch.target.is_none() && watch.table.is_none()
}

/// The games to draw, once the server's list is read: anew for another server, and those not
/// drawn yet for the same one (a look the server offered has come).
fn queue_games(
    mut commands: Commands,
    status: Res<ServerStatus>,
    appearances: Res<Appearances>,
    mut samples: ResMut<Samples>,
    mut pictures: ResMut<CardPictures>,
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
    let Samples {
        queue,
        tried,
        asked,
        drawing,
        ..
    } = &mut *samples;
    let busy: Vec<&str> = asked
        .iter()
        .map(String::as_str)
        .chain(drawing.iter().map(|d| d.game.as_str()))
        .collect();
    let wanted: Vec<String> = order(&snap.defs, &appearances)
        .into_iter()
        .filter(|id| !tried.contains(id) && !busy.contains(&id.as_str()))
        .collect();
    if *queue != wanted {
        *queue = wanted.into();
    }
}

/// Asks for the next game's definition, while nothing else is being drawn or asked for.
fn ask_next(net: Res<Net>, watch: Res<WatchStatus>, mut samples: ResMut<Samples>) {
    // The next game's definition is asked for while one is drawn, so it is here as that is
    // done.
    if !between_games(&watch) || samples.asked.is_some() || !samples.answers.is_empty() {
        return;
    }
    let Some(game) = samples.queue.pop_front() else {
        if samples.drawing.is_none()
            && let Some(began) = samples.began.take()
        {
            samples.kept.clear();
            info!(
                "the games' pictures are drawn: {} games in {:.1?}",
                samples.tried.len(),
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
);

/// Lays the game whose definition has come, with its camera and its sun.
#[allow(clippy::too_many_arguments)]
fn start_drawing(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut samples: ResMut<Samples>,
    appearances: Res<Appearances>,
    wood: Res<BoardWood>,
    (environments, chosen): (Res<Environments>, Res<Chosen>),
    (server, mut meshes, mut materials, mut images, mut toons, mut rigs, mut outlines): Laying,
) {
    if !between_games(&watch) || samples.drawing.is_some() {
        return;
    }
    let Some((game, result)) = samples.answers.pop_front() else {
        return;
    };
    let info = match result {
        Ok(info) => info,
        Err(problem) => {
            warn!("no picture of {game}: {}", problem.message());
            samples.tried.insert(game);
            return;
        }
    };
    let look = appearances.for_game(&info.id);
    let (Some(position), Some(env)) = (sample(&info, look), environments.chosen(&chosen)) else {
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
    let compiled = drawing.frames > 3 && waiting.0.load(Ordering::Relaxed) == 0;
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
    samples.tried.insert(drawing.game);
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
        }
    }

    #[test]
    fn each_familys_card_is_drawn_first_then_its_other_members() {
        let defs = [
            def("sq-7", Some("sq"), &[]),
            def("sq", Some("sq"), &[]),
            def("sq-9", Some("sq"), &[]),
            def("hx", None, &[]),
            // Its look comes from the server, and is not here yet.
            def("offered", None, &[crate::net::api::CLIENT]),
        ];
        let order = order(&defs, &Appearances::default());
        // The gallery's order (by title), then the others.
        assert_eq!(order, ["hx", "sq", "sq-7", "sq-9"]);
    }

    fn asking(server: &str, defs: Vec<GameDef>) -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<Samples>()
            .init_resource::<CardPictures>()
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
                api_version: "1.47.0".into(),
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
