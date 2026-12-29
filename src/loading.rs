//! What stands over the window while a game is opened, until everything it is shown with is there: a
//! picture, the game's name, a line that fills, and what is being done.
//!
//! A game is on its way ([`Way`]) until its table can be seen as it is to be:
//!
//! 1. **It is opened** by the server, and its look fetched, if the server offers one (`downloads.rs`).
//! 2. **What its look names is read** (`stock.rs`): models, textures, pictures, sounds. Then its table is
//!    laid, out of sight.
//! 3. **What it may show later is rehearsed** ([`Rehearse`]), once for each game in a run: whoever draws
//!    something that is first seen in the middle of a game (a scene a piece awakens in, a piece that is not
//!    on the board yet) lays one out here, marked [`Rehearsal`], so that its shaders are compiled now. Bevy
//!    compiles one the first time something is drawn with it, and draws nothing meanwhile (`warm.rs`). All
//!    that was laid out is taken away before the table is seen.
//!    So is everything else there is, though the camera does not look at it yet (`draw_all`).
//! 4. **The table is still**: nothing drawn is loading, no pipeline is waited for, and the frames have been
//!    quick for [`CALM`]. Then it is seen. If nothing has gone on for [`STUCK`], it is seen as it is.
//!
//! Whatever the game would say or ask waits until then (`moment.rs`), and so does the next move. A game
//! that could not be opened is not covered: the game's panel says why.
//!
//! **In a headset** the same decides when the player goes from the front room to the table
//! (`front_room.rs`), and nothing here is drawn.
//!
//! None of it where a run is to show the scene with no game in it (`front::FrontPlugin`).
//! `--loading-screen` keeps the screen up, for a picture of it. A run that a script limits counts no
//! frame of it (`run_limit.rs`): its picture is of the table.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipeline, PipelineCache, PipelineDescriptor};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::PrimaryWindow;

use crate::appearance::{Appearance, Appearances};
use crate::board::{BOARD_HEIGHT, BoardRoot};
use crate::browser::{self, Action, colors};
use crate::card_pictures::Waiting;
use crate::downloads::Downloads;
use crate::fonts::UiFonts;
use crate::map_zoom::Zooms;
use crate::net::{Connection, ServerStatus, WatchStatus};
use crate::stock::{Stock, Stocked, loads};
use crate::textures;

/// How long the table has been still before it is seen, in seconds. A frame longer than [`SLOW`] is one
/// something was still being made in.
const CALM: f32 = 0.4;
const SLOW: f32 = 0.12;
/// How long nothing has gone on, with the table laid, before it is seen all the same.
const STUCK: f32 = 12.0;
/// The longest a table that is laid is not seen, whatever goes on.
const MOST: f32 = 60.0;
/// For how many frames at the least what is rehearsed is drawn: its shaders are asked for in the first or
/// the second, and counted a frame later.
const REHEARSED: u32 = 5;
/// How long the picture takes to go, in seconds.
const FADE: f32 = 0.35;

/// How much of the line each part of the way fills: until the game is opened, until its look is fetched, if
/// it is, until what that names is read; and the rest until its table is still.
const OPENED: f32 = 0.04;
const FETCHED: f32 = 0.6;
const READ: f32 = 0.5;

/// The picture (`assets-src/blender/loading.py`), and its size in pixels.
const PICTURE: &str = "textures/loading/table_albedo.jpg";
const PICTURE_SIZE: Vec2 = Vec2::new(2560.0, 1440.0);

pub struct LoadingPlugin {
    /// Not for a run that shows the scene with no game in it.
    pub on: bool,
    /// For a run in a headset, whose front room it is that is seen meanwhile.
    pub headset: bool,
    /// Keeps the screen up, for a picture of it.
    pub stays: bool,
}

/// Where it is worked out whether the table is seen.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Decided;

/// Runs once, out of the player's sight, when the table of a game that has not been shown in this run is
/// laid: whoever draws something that is first seen in the middle of a game lays one out.
#[derive(ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rehearse;

/// The game a rehearsal is for, while one is on.
#[derive(Resource, Debug, Clone)]
struct Rehearsing(String);

/// Something laid out in a rehearsal, with all that is under it: gone before the table is seen. It is on no
/// position, and nothing of it goes on by itself.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Rehearsal;

/// Where a rehearsal is, for whoever lays something out in it.
#[derive(SystemParam)]
pub struct Stage<'w, 's> {
    rehearsing: Option<Res<'w, Rehearsing>>,
    appearances: Option<Res<'w, Appearances>>,
    boards: Query<'w, 's, (Entity, Option<&'static Zooms>), With<BoardRoot>>,
}

impl Stage<'_, '_> {
    pub fn game(&self) -> Option<&str> {
        Some(&self.rehearsing.as_ref()?.0)
    }

    /// The look of the game it is for.
    pub fn look(&self) -> Option<&Appearance> {
        self.appearances.as_ref()?.for_game(self.game()?)
    }

    /// The board's root, and the middle of what is played on, from it: none for a game with no board.
    pub fn board(&self) -> Option<(Entity, Vec3)> {
        let (root, map) = self.boards.iter().next()?;
        let middle = map.map_or(Vec3::Y * BOARD_HEIGHT, |m| {
            let at = m.map.center();
            Vec3::new(at.x, m.ground, at.y)
        });
        Some((root, middle))
    }
}

/// Runs the rehearsals of this game's look.
#[cfg(test)]
pub fn rehearse_for_test(app: &mut App, game: &str) {
    app.init_schedule(Rehearse);
    app.insert_resource(Rehearsing(game.into()));
    app.world_mut().run_schedule(Rehearse);
}

/// What small things are put under in a rehearsal: too small to be seen (`warm::SIZE`).
pub fn speck(commands: &mut Commands) -> Entity {
    commands
        .spawn((
            Name::new("Rehearsed"),
            Rehearsal,
            Transform::from_scale(Vec3::splat(crate::warm::SIZE)),
            Visibility::default(),
        ))
        .id()
}

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_schedule(Rehearse);
        if !self.on {
            return;
        }
        let told = Seen::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(told.clone())
                .add_systems(Render, tell_of_late_ones.in_set(RenderSystems::Cleanup));
        }
        app.insert_resource(Loading {
            stays: self.stays,
            whatever: self.headset,
            ..default()
        })
        .insert_resource(told)
        .add_systems(
            PreUpdate,
            (follow, keep, rehearse, draw_all)
                .chain()
                .in_set(Decided)
                .after(Stocked)
                .after(crate::front::Followed),
        );
        if !self.headset {
            app.add_systems(Startup, spawn_screen)
                .add_systems(Update, (show, fit, fill, say).chain());
        }
    }
}

/// How far a game is on its way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    /// None is open.
    None,
    /// It is being opened, or what it is drawn with is being read: how much of that is done, from 0 to 1.
    Coming(f32),
    /// Its table is laid: how much of it is still being made (things loading, pipelines).
    Laid { left: usize },
}

/// Whether the table is still out of sight.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Loading {
    /// A game is on its way, and its table is not to be seen yet.
    pub covers: bool,
    /// How much of the way is behind it, from 0 to 1. It never goes back.
    pub part: f32,
    /// The game whose table has been seen, for as long as it stays open.
    seen: Option<String>,
    /// How long the table has been still, and how long nothing has gone on, in seconds.
    still: f32,
    stuck: f32,
    /// How long the table has been laid, in seconds.
    laid: f32,
    /// How much was still being made at the last frame, and at the most.
    left: usize,
    most: usize,
    /// Kept up for a picture (`--loading-screen`).
    stays: bool,
    /// Once a table has been seen, whatever is opened after it is seen as it comes: in a headset, whose
    /// player is not taken away from the table.
    whatever: bool,
}

impl Loading {
    /// Whether the table of the game that is open has been seen.
    pub fn has_seen(&self) -> bool {
        self.seen.is_some()
    }

    /// It, with the table of this game in sight.
    #[cfg(test)]
    pub fn seen_for_test(game: &str) -> Loading {
        Loading {
            seen: Some(game.into()),
            ..default()
        }
    }

    /// After a frame of `secs`, with this game (none while it is not known which) so far on its way.
    fn after(&self, secs: f32, game: Option<&str>, way: Way) -> Loading {
        let fresh = Loading {
            stays: self.stays,
            whatever: self.whatever,
            ..default()
        };
        if way == Way::None {
            return fresh;
        }
        let known = |seen: &String| self.whatever || game.is_none_or(|g| g == seen);
        if self.seen.as_ref().is_some_and(known) {
            return self.clone();
        }
        // Another game than the one that was seen, or the first: from the start.
        let mut next = if self.seen.is_some() || !self.covers {
            fresh
        } else {
            self.clone()
        };
        next.covers = true;
        match way {
            Way::None => unreachable!("said above"),
            Way::Coming(part) => {
                next.part = next.part.max(part * READ);
                (next.still, next.stuck) = (0.0, 0.0);
            }
            Way::Laid { left } => {
                next.most = next.most.max(left);
                // Nothing is known to be left before what stands on the table has been asked for.
                let made = match next.most {
                    0 => 0.0,
                    most => 1.0 - left as f32 / most as f32,
                };
                next.part = next.part.max(READ + (1.0 - READ) * made);
                let goes_on = left != next.left;
                next.left = left;
                next.stuck = if goes_on { 0.0 } else { next.stuck + secs };
                next.laid += secs;
                let calm = left == 0 && secs <= SLOW;
                next.still = if calm { next.still + secs } else { 0.0 };
                let long = next.stuck >= STUCK || next.laid >= MOST;
                if !next.stays && (next.still >= CALM || long) {
                    next.covers = false;
                    next.part = 1.0;
                    next.seen = Some(game.unwrap_or_default().to_string());
                }
            }
        }
        next
    }
}

/// What is drawn on the table, by its mesh and its material.
type Drawn = (
    &'static Mesh3d,
    Option<&'static MeshMaterial3d<StandardMaterial>>,
);

/// What the table and the interface are drawn with, to ask of it whether it is here.
#[derive(SystemParam)]
struct Everything<'w, 's> {
    server: Option<Res<'w, AssetServer>>,
    materials: Option<Res<'w, Assets<StandardMaterial>>>,
    drawn: Query<'w, 's, Drawn>,
    pictures: Query<'w, 's, &'static ImageNode>,
    skies: Query<'w, 's, &'static EnvironmentMapLight, With<Camera3d>>,
}

impl Everything<'_, '_> {
    /// How many of them are still being read. This looks at everything there is.
    fn loading(&self) -> usize {
        let (Some(server), Some(materials)) = (&self.server, &self.materials) else {
            return 0;
        };
        let mut asked = HashSet::new();
        let mut count = 0;
        let mut ask = |id: bevy::asset::UntypedAssetId| {
            if asked.insert(id) && loads(server, id) {
                count += 1;
            }
        };
        for sky in &self.skies {
            ask(sky.diffuse_map.id().untyped());
            ask(sky.specular_map.id().untyped());
        }
        for (mesh, material) in &self.drawn {
            ask(mesh.id().untyped());
            let material = material.and_then(|m| materials.get(&m.0));
            for picture in material.into_iter().flat_map(pictures) {
                ask(picture.id().untyped());
            }
        }
        for node in &self.pictures {
            ask(node.image.id().untyped());
        }
        count
    }
}

/// Keeps the pictures a table is drawn with once it is seen, until another one is: a board's own wood is let
/// go of with the board, and would be read again for the next game on it. What a look names `stock.rs` keeps.
fn keep(loading: Res<Loading>, everything: Everything, mut kept: Local<Vec<Handle<Image>>>) {
    let Some(materials) = &everything.materials else {
        return;
    };
    if !loading.is_changed() || loading.covers || loading.seen.is_none() {
        return;
    }
    let mut asked = HashSet::new();
    *kept = (everything.drawn.iter())
        .filter_map(|(_, material)| materials.get(&material?.0))
        .flat_map(pictures)
        // One that was made here, and not read, is nobody else's to ask for again.
        .filter(|picture| picture.path().is_some() && asked.insert(picture.id()))
        .cloned()
        .collect();
}

/// The pictures a material is drawn with.
fn pictures(material: &StandardMaterial) -> impl Iterator<Item = &Handle<Image>> {
    [
        &material.base_color_texture,
        &material.normal_map_texture,
        &material.metallic_roughness_texture,
        &material.occlusion_texture,
        &material.emissive_texture,
        &material.depth_map,
    ]
    .into_iter()
    .flatten()
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn follow(
    time: Res<Time<Real>>,
    watch: Res<WatchStatus>,
    (downloads, stock): (Option<Res<Downloads>>, Option<Res<Stock>>),
    waiting: Option<Res<Waiting>>,
    rehearsing: Option<Res<Rehearsing>>,
    everything: Everything,
    told: Option<Res<Seen>>,
    (mut since, mut fetched_for): (Local<f32>, Local<Option<u64>>),
    mut loading: ResMut<Loading>,
) {
    let secs = time.delta_secs();
    let covered = loading.covers;
    let way = if !watch.is_watching() || watch.problem.is_some() && watch.table.is_none() {
        Way::None
    } else if watch.table.is_none() {
        let fetched = downloads
            .as_ref()
            .and_then(|d| d.waiting(watch.id()))
            .map(|(done, total)| done as f32 / total.max(1) as f32);
        let read = stock
            .as_ref()
            .filter(|s| s.holds(watch.id()).is_some())
            .map(|s| s.part());
        Way::Coming(match (fetched, read) {
            (Some(done), _) => {
                *fetched_for = Some(watch.id());
                OPENED + (FETCHED - OPENED) * done
            }
            (None, Some(done)) => {
                let was_fetched = *fetched_for == Some(watch.id());
                let from = if was_fetched { FETCHED } else { OPENED };
                from + (1.0 - from) * done
            }
            _ => OPENED * 0.5,
        })
    } else {
        let left = if covered || loading.seen.is_none() {
            waiting.map_or(0, |w| w.count())
                + everything.loading()
                + usize::from(rehearsing.is_some())
        } else {
            0
        };
        Way::Laid { left }
    };
    if covered {
        trace!("{way:?} after a frame of {:.0} ms", 1000.0 * secs);
    }
    let next = loading.after(secs, watch.game(), way);
    *since += secs;
    if covered && !next.covers && next.seen.is_some() {
        info!("the table is seen, {:.1} s after it was asked for", *since);
    }
    if !next.covers {
        *since = 0.0;
    }
    if let Some(told) = told {
        told.0.store(next.seen.is_some(), Ordering::Relaxed);
    }
    loading.set_if_neq(next);
}

/// Drawn behind the picture though the camera does not look at it.
#[derive(Component)]
struct Unculled;

/// Has all there is drawn while the table is out of sight, and not only what is before the camera: what comes
/// into view as that is turned has its shaders too then.
fn draw_all(
    mut commands: Commands,
    loading: Res<Loading>,
    watch: Res<WatchStatus>,
    others: Query<Entity, (With<Mesh3d>, Without<NoFrustumCulling>)>,
    ours: Query<Entity, With<Unculled>>,
) {
    if loading.covers && watch.table.is_some() {
        for entity in &others {
            let mut entity = commands.entity(entity);
            entity.try_insert((NoFrustumCulling, Unculled));
        }
    } else {
        for entity in &ours {
            let mut entity = commands.entity(entity);
            entity.try_remove::<(NoFrustumCulling, Unculled)>();
        }
    }
}

/// Has what this game may show later laid out once its table is, and takes it away again once all of it has
/// been drawn.
fn rehearse(world: &mut World, mut frames: Local<u32>, mut done: Local<HashSet<String>>) {
    let covers = world.resource::<Loading>().covers;
    *frames += 1;
    if world.contains_resource::<Rehearsing>() {
        let waits = world.get_resource::<Waiting>().is_some_and(|w| w.any());
        if !covers || *frames > REHEARSED && !waits {
            let mut laid = world.query_filtered::<Entity, With<Rehearsal>>();
            let laid: Vec<Entity> = laid.iter(world).collect();
            for one in laid {
                // One may have been under another.
                world.try_despawn(one).ok();
            }
            debug!(
                "what may be shown later was rehearsed in {} frames",
                *frames
            );
            world.remove_resource::<Rehearsing>();
        }
        return;
    }
    let table = world.resource::<WatchStatus>().table.as_ref();
    let Some(game) = table.map(|t| t.info.id.clone()) else {
        *frames = 0;
        return;
    };
    // The frame after the table was laid, so that what stands on it is there.
    if !covers || *frames < 2 || done.contains(&game) {
        return;
    }
    // Nor before the sky's light is here, which every pipeline is made again for.
    let mut skies = world.query_filtered::<&EnvironmentMapLight, With<Camera3d>>();
    let dark = world.get_resource::<AssetServer>().is_some_and(|server| {
        let mut maps = (skies.iter(world)).flat_map(|s| [&s.diffuse_map, &s.specular_map]);
        maps.any(|map| loads(server, map.id().untyped()))
    });
    if dark {
        return;
    }
    done.insert(game.clone());
    *frames = 0;
    world.insert_resource(Rehearsing(game));
    let began = std::time::Instant::now();
    world.run_schedule(Rehearse);
    debug!(
        "laid out what may be shown later in {:.0?}",
        began.elapsed()
    );
}

// --- What came too late ------------------------------------------------------------------------

/// Whether the table is seen, for the renderer to tell of what it compiles after that.
#[derive(Resource, Clone, Default)]
struct Seen(Arc<AtomicBool>);

/// Says which pipelines were first asked for with the table in sight (`RUST_LOG=bingle_3d::loading=debug`):
/// whatever is drawn with one of them was not there for a moment, so it belongs in the rehearsal.
fn tell_of_late_ones(cache: Res<PipelineCache>, seen: Res<Seen>, mut told: Local<usize>) {
    let late = seen.0.load(Ordering::Relaxed);
    let from = std::mem::replace(&mut *told, cache.pipelines().count());
    if late {
        for pipeline in cache.pipelines().skip(from) {
            debug!("compiled with the table in sight: {}", named(pipeline));
        }
    }
}

fn named(pipeline: &CachedPipeline) -> String {
    let path = |shader: &Handle<Shader>| shader.path().map_or("?".into(), |p| p.to_string());
    let (label, shader) = match &pipeline.descriptor {
        PipelineDescriptor::RenderPipelineDescriptor(d) => (
            d.label.clone(),
            path(d.fragment.as_ref().map_or(&d.vertex.shader, |f| &f.shader)),
        ),
        PipelineDescriptor::ComputePipelineDescriptor(d) => (d.label.clone(), path(&d.shader)),
        PipelineDescriptor::MeshPipelineDescriptor(d) => (d.label.clone(), "?".into()),
    };
    format!("{} ({shader})", label.unwrap_or_default())
}

// --- The screen --------------------------------------------------------------------------------

/// The whole of it, and how much of it is still seen as it goes, from 0 to 1.
#[derive(Component)]
struct Screen(f32);

#[derive(Component)]
struct Picture;

/// What goes at once when the table is seen: the words, the line, the buttons, and the dark under them.
#[derive(Component)]
struct Foot;

#[derive(Component)]
struct GameName;

#[derive(Component)]
struct Doing;

/// What fills the line.
#[derive(Component)]
struct Filled;

/// The button that plays on without a look that is being fetched.
#[derive(Component)]
struct WithoutIt;

/// How wide the line is, and how thick.
const LINE: f32 = 460.0;
const THICK: f32 = 6.0;
/// What is behind the picture, and in its place until it is read: as dark as its edges are.
const DARK: Color = Color::srgb(0.028, 0.022, 0.026);
/// The line's light, as the light in the picture.
const GOLD: Color = Color::srgb(1.0, 0.76, 0.36);

fn spawn_screen(mut commands: Commands, server: Res<AssetServer>, fonts: Res<UiFonts>) {
    let shadow = || TextShadow {
        offset: Vec2::splat(1.5),
        color: Color::srgba(0.0, 0.0, 0.0, 0.75),
    };
    let screen = commands
        .spawn((
            Name::new("Loading"),
            Screen(0.0),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(DARK),
            // Over all of a game's own panels, and under the dialogs and the escape menu.
            GlobalZIndex(45),
        ))
        .id();
    commands.spawn((
        Picture,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(textures::load(&server, PICTURE)),
        Pickable::IGNORE,
        ChildOf(screen),
    ));
    let foot = commands
        .spawn((
            Foot,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(0),
                width: percent(100),
                padding: UiRect::new(px(24), px(24), px(90), px(26)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(11),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                ColorStop::percent(Color::srgba(0.02, 0.014, 0.016, 0.0), 0.0),
                ColorStop::percent(Color::srgba(0.02, 0.014, 0.016, 0.72), 45.0),
                ColorStop::percent(Color::srgba(0.02, 0.014, 0.016, 0.92), 100.0),
            ])),
            Pickable::IGNORE,
            ChildOf(screen),
        ))
        .id();
    commands.spawn((
        GameName,
        Text::default(),
        fonts.semibold(30.0),
        TextColor(colors::TEXT),
        shadow(),
        Pickable::IGNORE,
        ChildOf(foot),
    ));
    commands.spawn((
        Node {
            width: px(LINE),
            max_width: percent(80),
            height: px(THICK),
            border_radius: BorderRadius::all(px(THICK / 2.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
        Pickable::IGNORE,
        ChildOf(foot),
        children![(
            Filled,
            Node {
                width: percent(0),
                height: percent(100),
                border_radius: BorderRadius::all(px(THICK / 2.0)),
                ..default()
            },
            BackgroundColor(GOLD),
            Pickable::IGNORE,
        )],
    ));
    commands.spawn((
        Doing,
        Text::default(),
        fonts.regular(15.0),
        TextColor(Color::srgb(0.80, 0.79, 0.76)),
        shadow(),
        Pickable::IGNORE,
        ChildOf(foot),
    ));
    commands.spawn((
        browser::buttons(),
        ChildOf(foot),
        Children::spawn((
            Spawn((
                WithoutIt,
                browser::button(&fonts, "Play without it", Action::SkipLook),
            )),
            Spawn(browser::button(&fonts, "Back to the games", Action::Back)),
        )),
    ));
}

/// Puts the screen up at once, and lets its picture fade once the table is seen. One that came down for the
/// main screen, or for what went wrong, goes at once.
fn show(
    time: Res<Time<Real>>,
    loading: Res<Loading>,
    mut commands: Commands,
    mut screens: Query<(Entity, &mut Screen, &mut Node, &mut BackgroundColor), Without<Foot>>,
    mut pictures: Query<&mut ImageNode, With<Picture>>,
    mut feet: Query<&mut Node, With<Foot>>,
) {
    for (entity, mut screen, mut node, mut behind) in &mut screens {
        let seen = if loading.covers {
            1.0
        } else if loading.seen.is_some() {
            (screen.0 - time.delta_secs().min(0.05) / FADE).max(0.0)
        } else {
            0.0
        };
        if screen.0 == seen {
            continue;
        }
        // While it covers the table no click goes through it; as it goes, every one does.
        commands.entity(entity).insert(if loading.covers {
            Pickable::default()
        } else {
            Pickable::IGNORE
        });
        screen.0 = seen;
        node.display = if seen > 0.0 {
            Display::Flex
        } else {
            Display::None
        };
        behind.0 = DARK.with_alpha(seen);
        for mut picture in &mut pictures {
            picture.color = Color::WHITE.with_alpha(seen);
        }
        for mut foot in &mut feet {
            foot.display = if loading.covers {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}

/// The part of a picture of this size that fills a window of that one: all of its width or all of its
/// height, about its middle.
fn part_shown(picture: Vec2, window: Vec2) -> Rect {
    let by = (window.x / picture.x).max(window.y / picture.y);
    Rect::from_center_size(picture / 2.0, window / by)
}

/// Whether or not it is seen just now, so that it is right from its first frame.
fn fit(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut pictures: Query<&mut ImageNode, With<Picture>>,
) {
    let Ok(window) = windows.single() else { return };
    if window.size().min_element() < 1.0 {
        return;
    }
    let rect = Some(part_shown(PICTURE_SIZE, window.size()));
    for mut picture in &mut pictures {
        if picture.rect != rect {
            picture.rect = rect;
        }
    }
}

/// Fills the line as far as the game has come, never at a jump.
fn fill(
    time: Res<Time<Real>>,
    loading: Res<Loading>,
    mut lines: Query<&mut Node, With<Filled>>,
    mut filled: Local<f32>,
) {
    if !loading.covers {
        *filled = 0.0;
        return;
    }
    let goes = 1.0 - (-time.delta_secs() * 9.0).exp();
    *filled += (loading.part - *filled) * goes;
    for mut line in &mut lines {
        line.width = percent(100.0 * filled.clamp(0.0, 1.0));
    }
}

/// Which game it is, and what is being done.
fn say(
    loading: Res<Loading>,
    watch: Res<WatchStatus>,
    server: Option<Res<ServerStatus>>,
    (downloads, stock): (Option<Res<Downloads>>, Option<Res<Stock>>),
    mut names: Query<&mut Text, (With<GameName>, Without<Doing>)>,
    mut doing: Query<&mut Text, (With<Doing>, Without<GameName>)>,
    mut without: Query<&mut Node, With<WithoutIt>>,
) {
    if !loading.covers {
        return;
    }
    let fetching = downloads.as_ref().and_then(|d| d.waiting(watch.id()));
    let held = downloads
        .as_ref()
        .and_then(|d| d.held(watch.id()))
        .or_else(|| stock.as_ref().and_then(|s| s.holds(watch.id())));
    let name = (watch.table.as_ref().map(|t| t.info.name.clone()))
        .or_else(|| held.map(|info| info.name.clone()))
        .or_else(|| {
            let Connection::Ready(all) = &server.as_ref()?.connection else {
                return None;
            };
            let id = watch.game()?;
            all.defs.iter().find(|d| d.id == id).map(|d| d.name.clone())
        })
        .unwrap_or_default();
    let what = if watch.table.is_some() {
        "Setting the table…".to_string()
    } else if let Some((done, total)) = fetching {
        let mb = |bytes: u64| bytes as f64 / 1e6;
        if total == 0 {
            "Fetching what it is drawn with…".to_string()
        } else {
            format!(
                "Fetching what it is drawn with… {:.0} of {:.0} MB",
                mb(done),
                mb(total)
            )
        }
    } else if held.is_some() {
        "Getting out the pieces…".to_string()
    } else {
        "Opening the game…".to_string()
    };
    for (texts, said) in [
        (names.iter_mut().next(), name),
        (doing.iter_mut().next(), what),
    ] {
        if let Some(mut text) = texts
            && text.0 != said
        {
            text.0 = said;
        }
    }
    let display = if fetching.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut without {
        if node.display != display {
            node.display = display;
        }
    }
}

/// Whether the table is not to be seen yet, or something of the screen still is: a condition of what waits.
pub fn stands(loading: Option<Res<Loading>>) -> bool {
    loading.is_some_and(|l| l.covers && !l.stays)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::tests::opened;
    use crate::net::{self, session::Problem};
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

    const FRAME: f32 = 0.016;

    fn after(loading: &Loading, frames: usize, game: &str, way: Way) -> Loading {
        (0..frames).fold(loading.clone(), |l, _| l.after(FRAME, Some(game), way))
    }

    fn seen(game: &str) -> Loading {
        let laid = after(&Loading::default(), 60, game, Way::Laid { left: 0 });
        assert!(!laid.covers && laid.has_seen());
        laid
    }

    #[test]
    fn it_stands_from_when_a_game_is_asked_for_until_its_table_is_still() {
        let start = Loading::default();
        assert!(!start.after(FRAME, None, Way::None).covers);
        let asked = start.after(FRAME, None, Way::Coming(0.0));
        assert!(asked.covers);
        let read = after(&asked, 500, "a", Way::Coming(1.0));
        assert!(read.covers, "however long it takes");
        assert_eq!(read.part, READ);
        let setting = after(&read, 10, "a", Way::Laid { left: 8 });
        assert!(setting.covers);
        let nearly = after(&setting, 10, "a", Way::Laid { left: 0 });
        assert!(nearly.covers, "still for a moment first");
        assert!(!after(&nearly, 30, "a", Way::Laid { left: 0 }).covers);
    }

    #[test]
    fn a_slow_frame_is_not_a_still_one() {
        let still = after(&Loading::default(), 20, "a", Way::Laid { left: 0 });
        let slow = still.after(SLOW + 0.1, Some("a"), Way::Laid { left: 0 });
        assert!(slow.covers);
        assert!(after(&slow, 10, "a", Way::Laid { left: 0 }).covers);
    }

    #[test]
    fn the_line_never_goes_back() {
        let ways = [
            Way::Coming(0.0),
            Way::Coming(0.7),
            Way::Coming(0.3),
            Way::Laid { left: 3 },
            Way::Laid { left: 40 },
            Way::Laid { left: 10 },
            Way::Laid { left: 20 },
            Way::Laid { left: 0 },
        ];
        let mut now = Loading::default();
        for way in ways {
            let next = now.after(FRAME, Some("a"), way);
            assert!(next.part >= now.part && next.part <= 1.0, "{way:?}");
            now = next;
        }
        // Nor is it full before anything is known of what is to be made.
        let laid = Loading::default().after(FRAME, Some("a"), Way::Laid { left: 0 });
        assert_eq!(laid.part, READ);
    }

    #[test]
    fn a_table_that_never_comes_to_rest_is_seen_as_it_is() {
        let long = (STUCK / FRAME) as usize;
        let stuck = after(&Loading::default(), long - 10, "a", Way::Laid { left: 2 });
        assert!(stuck.covers);
        assert!(!after(&stuck, 20, "a", Way::Laid { left: 2 }).covers);
        // Not while something goes on.
        let mut busy = Loading::default();
        for n in 0..2 * long {
            busy = busy.after(FRAME, Some("a"), Way::Laid { left: 1 + n % 2 });
        }
        assert!(busy.covers);
        // But not for ever.
        for n in 0..(MOST / FRAME) as usize {
            busy = busy.after(FRAME, Some("a"), Way::Laid { left: 1 + n % 2 });
        }
        assert!(!busy.covers);
    }

    #[test]
    fn a_game_once_seen_is_not_covered_again_until_another_is_opened() {
        let there = seen("a");
        assert!(!there.after(FRAME, Some("a"), Way::Laid { left: 5 }).covers);
        assert!(
            !there.after(FRAME, Some("a"), Way::Coming(0.0)).covers,
            "again in place"
        );
        let other = there.after(FRAME, Some("b"), Way::Coming(0.0));
        assert!(other.covers && other.part < 0.1, "from the start");
        let left = there.after(FRAME, None, Way::None);
        assert_eq!(left, Loading::default());
        assert!(left.after(FRAME, Some("a"), Way::Coming(0.0)).covers);
    }

    #[test]
    fn in_a_headset_the_player_is_not_taken_from_the_table() {
        let headset = Loading {
            whatever: true,
            ..default()
        };
        let there = after(&headset, 60, "a", Way::Laid { left: 0 });
        assert!(there.has_seen());
        assert!(!there.after(FRAME, Some("b"), Way::Coming(0.0)).covers);
        assert!(there.after(FRAME, None, Way::None).whatever);
    }

    #[test]
    fn it_stays_for_a_picture_of_it() {
        let stays = Loading {
            stays: true,
            ..default()
        };
        assert!(after(&stays, 5000, "a", Way::Laid { left: 0 }).covers);
    }

    #[test]
    fn the_picture_fills_a_window_of_any_shape() {
        for window in [
            (1280.0, 720.0),
            (1024.0, 768.0),
            (3440.0, 1440.0),
            (500.0, 900.0),
        ] {
            let window = Vec2::from(window);
            let part = part_shown(PICTURE_SIZE, window);
            let whole = Rect::from_corners(Vec2::ZERO, PICTURE_SIZE);
            let grown = whole.inflate(0.01);
            assert!(
                grown.contains(part.min) && grown.contains(part.max),
                "{window}"
            );
            assert_eq!(part.center(), whole.center());
            let (is, was) = (part.size().x / part.size().y, window.x / window.y);
            assert!((is - was).abs() < 1e-3, "not stretched: {is} {was}");
        }
        let file = crate::assets::bytes(PICTURE).unwrap();
        let picture = Image::from_buffer(
            file,
            ImageType::Extension("jpg"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            default(),
        );
        assert_eq!(picture.unwrap().size_f32(), PICTURE_SIZE);
    }

    const LOOK: &str = "format = 1\ngames = [\"made-up-1.0.0\"]\n";

    #[derive(Resource, Default)]
    struct Laid(usize);

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WatchStatus>()
            .init_resource::<Laid>()
            .insert_resource(Appearances(vec![Appearance::parse(LOOK).unwrap()]))
            .add_plugins(LoadingPlugin {
                on: true,
                headset: true,
                stays: false,
            })
            .add_systems(
                Rehearse,
                |mut commands: Commands, mut laid: ResMut<Laid>| {
                    laid.0 += 1;
                    let on = speck(&mut commands);
                    commands.spawn(ChildOf(on));
                },
            );
        app
    }

    fn open(app: &mut App) {
        let mut opened = opened();
        opened.info.id = "made-up-1.0.0".into();
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        watch.start_for_test();
        net::open_table(&mut watch, opened);
    }

    fn rehearsed(app: &mut App) -> usize {
        let mut all = app.world_mut().query_filtered::<(), With<Rehearsal>>();
        all.iter(app.world()).count()
    }

    #[test]
    fn what_may_come_is_rehearsed_out_of_sight_and_once() {
        let mut app = app();
        app.update();
        open(&mut app);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Laid>().0, 1);
        assert_eq!(rehearsed(&mut app), 1);
        // One that was never to be culled stays so.
        let world = app.world_mut();
        let plain = world.spawn(Mesh3d(default())).id();
        let own = world.spawn((Mesh3d(default()), NoFrustumCulling)).id();
        let drawn_always = |app: &App, one| app.world().get::<NoFrustumCulling>(one).is_some();
        app.update();
        assert!(drawn_always(&app, plain) && drawn_always(&app, own));
        assert!(app.world().resource::<Loading>().covers);
        for _ in 0..REHEARSED + 2 {
            app.update();
        }
        assert_eq!(rehearsed(&mut app), 0);
        assert!(
            app.world().resource::<Loading>().covers,
            "gone before it is seen"
        );
        *app.world_mut().resource_mut::<Loading>() = Loading::seen_for_test("made-up-1.0.0");
        app.update();
        app.update();
        assert!(!drawn_always(&app, plain) && drawn_always(&app, own));
        // The same game opened again has been rehearsed.
        app.world_mut().resource_mut::<WatchStatus>().target = None;
        app.world_mut().resource_mut::<WatchStatus>().table = None;
        app.update();
        open(&mut app);
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(app.world().resource::<Laid>().0, 1);
    }

    /// Waits until nothing but `picture` has hold of it. The task that reads a file has too, until it is
    /// done, and that may be long after it is asked for: every test's files are read on the same few threads.
    fn until_read(picture: &Handle<Image>) {
        let Handle::Strong(held) = picture else {
            panic!("{picture:?} is of no file");
        };
        for _ in 0..2000 {
            if Arc::strong_count(held) == 1 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("{picture:?} was never read");
    }

    #[test]
    fn a_boards_own_pictures_stay_for_the_next_game() {
        let mut app = app();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>();
        let here = |app: &App, file: &str| {
            let server = app.world().resource::<AssetServer>();
            server.get_handle::<Image>(file.to_string()).is_some()
        };
        let mut show = |file: &str| {
            let wood = app.world().resource::<AssetServer>().load(file.to_string());
            // From here on it is there only for as long as the client keeps it.
            until_read(&wood);
            let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            let wood = materials.add(StandardMaterial {
                base_color_texture: Some(wood),
                ..default()
            });
            open(&mut app);
            let board = (Mesh3d(default()), MeshMaterial3d(wood));
            let board = app.world_mut().spawn(board).id();
            *app.world_mut().resource_mut::<Loading>() = Loading::seen_for_test("made-up-1.0.0");
            app.update();
            // It is left, with all that stood on it.
            app.world_mut().despawn(board);
            app.world_mut().resource_mut::<WatchStatus>().target = None;
            app.world_mut().resource_mut::<WatchStatus>().table = None;
            for _ in 0..3 {
                app.update();
            }
            ["oak.png", "ash.png"].map(|file| here(&app, file))
        };
        assert_eq!(show("oak.png"), [true, false]);
        assert_eq!(show("ash.png"), [false, true]);
    }

    #[test]
    fn a_game_that_could_not_be_opened_is_not_covered() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        app.update();
        assert!(app.world().resource::<Loading>().covers);
        app.world_mut().resource_mut::<WatchStatus>().problem =
            Some(Problem::Unreachable("no".into()));
        app.update();
        assert!(!app.world().resource::<Loading>().covers);
    }
}
