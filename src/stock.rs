//! What a game is drawn with, read before its table is laid.
//!
//! A game opened is held here while every file its look names is read: the models, with all their parts
//! and what they do, the textures, the pictures of the interface and the sounds. Then its table is laid,
//! and all of it is there at once; the loading screen (`loading.rs`) stands over the window meanwhile.
//! They are kept until a game with another look is opened, so what is first shown late in a game is
//! there too, and a game opened again has nothing to read.
//!
//! - **Each file is read once.** Bevy reads a whole model again for each part of it that is asked for
//!   before the first reading is done, and a figure has a dozen: its body, its other parts and each of its
//!   clips. So a model is read as a whole, and its parts are asked for once it is here. The model itself
//!   is let go then, for pictures inside it that nothing here is drawn with.
//! - **A picture is read as what draws it reads it** (`Appearance::textures`): Bevy keeps one of each
//!   path, as whoever asked for it first did.
//! - **What happens in the game while it is held** is read again once it is laid, as for one held for its
//!   look (`downloads.rs`).
//! - **It never waits for ever**: a file that cannot be read is done with, and after [`MOST`] the table is
//!   laid with what there is.

use std::collections::{HashMap, HashSet};

use bevy::animation::AnimationClip;
use bevy::asset::{LoadState, UntypedAssetId};
use bevy::audio::AudioSource;
use bevy::gltf::{Gltf, GltfAssetLabel};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;

use crate::appearance::{Appearance, Appearances};
use crate::net::api::GameInfo;
use crate::net::session::Opened;
use crate::net::{self, Net, Request, WatchStatus};
use crate::{assets, textures};

/// The longest a game is held for its files, in seconds.
const MOST: f32 = 60.0;

pub struct StockPlugin;

/// Where a game whose files are all read has its table laid.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stocked;

impl Plugin for StockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stock>().add_systems(
            PreUpdate,
            read_on
                .in_set(Stocked)
                .after(crate::downloads::Fetched)
                .after(net::poll_network),
        );
    }
}

/// A game opened that waits to be laid: for its look (`downloads.rs`), or for the files of it.
#[derive(Debug)]
pub struct Held {
    pub watch: u64,
    pub opened: Box<Opened>,
    /// Something happened in the game while it waited: it is read again once it is laid.
    pub missed: bool,
}

impl Held {
    pub fn new(watch: u64, opened: Box<Opened>) -> Held {
        Held {
            watch,
            opened,
            missed: false,
        }
    }

    /// Lays its table, if it is still the game watched.
    pub fn lay(self, net: &Net, watch: &mut WatchStatus) {
        if self.watch != watch.id() {
            return;
        }
        net::open_table(watch, *self.opened);
        net::ask_reopened(net, watch);
        if self.missed {
            net.send(Request::Reload { watch: self.watch });
        }
    }
}

/// What the game opened last is drawn with, and the game held while that is read.
#[derive(Resource, Debug, Default)]
pub struct Stock {
    /// The game whose files these are.
    of: Option<String>,
    /// What is here, by its file.
    kept: HashMap<String, Vec<UntypedHandle>>,
    reading: Vec<Reading>,
    /// How many bytes were to be read, of those not here before.
    total: usize,
    held: Option<Held>,
    /// How long it has been held, in seconds.
    secs: f32,
}

/// A file being read: a model as a whole, for its parts.
#[derive(Debug)]
struct Reading {
    file: String,
    handle: UntypedHandle,
    bytes: usize,
}

impl Stock {
    /// Whether this game is to wait for its files: it has a look of its own, and they are not all here.
    pub fn wants(&self, info: &GameInfo, appearances: &Appearances) -> bool {
        appearances.for_game(&info.id).is_some()
            && (self.of.as_ref() != Some(&info.id) || !self.reading.is_empty())
    }

    /// Holds a game until its files are here.
    pub fn hold(&mut self, held: Held) {
        self.secs = 0.0;
        self.held = Some(held);
    }

    /// The game held, if it is of this watch.
    pub fn holds(&self, watch: u64) -> Option<&GameInfo> {
        let held = self.held.as_ref().filter(|h| h.watch == watch)?;
        Some(&held.opened.info)
    }

    /// Something happened in the held game.
    pub fn missed(&mut self, watch: u64) {
        if let Some(held) = self.held.as_mut().filter(|h| h.watch == watch) {
            held.missed = true;
        }
    }

    /// How much of what was to be read is here, from 0 to 1.
    pub fn part(&self) -> f32 {
        let left: usize = self.reading.iter().map(|r| r.bytes).sum();
        if self.total == 0 {
            1.0
        } else {
            1.0 - left as f32 / self.total as f32
        }
    }

    /// Starts reading what this look names and is not here, and lets go of what another named; its sounds
    /// only where any are `heard`.
    fn read(&mut self, game: &str, look: &Appearance, server: &AssetServer, heard: bool) {
        let textures = look.textures();
        let mut asked = HashSet::new();
        let mut kept = HashMap::new();
        let mut reading: Vec<Reading> = Vec::new();
        for file in look.files() {
            if !asked.insert(file.clone()) {
                continue;
            }
            if let Some(here) = self.kept.remove(&file) {
                kept.insert(file, here);
                continue;
            }
            if let Some(at) = self.reading.iter().position(|r| r.file == file) {
                reading.push(self.reading.swap_remove(at));
                continue;
            }
            if !heard && file.ends_with(".ogg") {
                continue;
            }
            let Some(handle) = ask(server, &file, textures.contains(&file)) else {
                continue;
            };
            reading.push(Reading {
                handle,
                bytes: assets::size(&file).max(1),
                file,
            });
        }
        self.of = Some(game.to_string());
        self.kept = kept;
        self.total = reading.iter().map(|r| r.bytes).sum();
        self.reading = reading;
    }

    /// Takes in what has been read since.
    fn take_in(&mut self, server: &AssetServer) {
        let (done, reading) = std::mem::take(&mut self.reading)
            .into_iter()
            .partition(|r: &Reading| !loads(server, r.handle.id()));
        self.reading = reading;
        for Reading { file, handle, .. } in done {
            let all = if handle.type_id() == std::any::TypeId::of::<Gltf>() {
                parts(server, &file)
            } else {
                vec![handle]
            };
            self.kept.insert(file, all);
        }
    }
}

/// Whether this is still being read. What was made here rather than read is not, nor what could not be.
pub fn loads(server: &AssetServer, id: UntypedAssetId) -> bool {
    matches!(
        server.get_load_state(id),
        Some(LoadState::Loading | LoadState::NotLoaded)
    )
}

/// Asks for a file, by its kind; none for one that nothing is drawn or heard with.
fn ask(server: &AssetServer, file: &str, texture: bool) -> Option<UntypedHandle> {
    let (_, kind) = file.rsplit_once('.')?;
    Some(match kind {
        "glb" => server.load::<Gltf>(assets::path(file)).untyped(),
        "ogg" => server.load::<AudioSource>(assets::path(file)).untyped(),
        "png" | "jpg" | "jpeg" if texture => textures::load(server, file).untyped(),
        "png" | "jpg" | "jpeg" | "ktx2" => server.load::<Image>(assets::path(file)).untyped(),
        _ => return None,
    })
}

/// The parts of a model that is here which it may be drawn with: its meshes, what binds them to its
/// skeleton, and its clips.
fn parts(server: &AssetServer, file: &str) -> Vec<UntypedHandle> {
    let of = |label: GltfAssetLabel| label.from_asset(assets::path(file));
    let has = assets::model_has(file);
    let mut out = Vec::new();
    for (mesh, primitives) in has.primitives.iter().enumerate() {
        for primitive in 0..*primitives {
            let label = GltfAssetLabel::Primitive { mesh, primitive };
            out.push(server.load::<Mesh>(of(label)).untyped());
        }
    }
    for skin in 0..has.skins {
        let label = of(GltfAssetLabel::InverseBindMatrices(skin));
        out.push(server.load::<SkinnedMeshInverseBindposes>(label).untyped());
    }
    for clip in 0..has.animations {
        let label = of(GltfAssetLabel::Animation(clip));
        out.push(server.load::<AnimationClip>(label).untyped());
    }
    out
}

/// Goes on with reading, and lays the table of the game held once all of it is here. A game no longer
/// watched is let go of; what was being read for it is read on, for the player who comes back to it.
fn read_on(
    mut stock: ResMut<Stock>,
    (server, net): (Res<AssetServer>, Res<Net>),
    appearances: Res<Appearances>,
    time: Res<Time<Real>>,
    // None in a run that makes no sound.
    sounds: Option<Res<Assets<AudioSource>>>,
    mut watch: ResMut<WatchStatus>,
) {
    if stock.held.is_none() && stock.reading.is_empty() {
        return;
    }
    let stock = stock.bypass_change_detection();
    if stock.held.as_ref().is_some_and(|h| h.watch != watch.id()) {
        stock.held = None;
    }
    if let Some(held) = &stock.held {
        let game = held.opened.info.id.clone();
        if stock.of.as_ref() != Some(&game)
            && let Some(look) = appearances.for_game(&game)
        {
            stock.read(&game, look, &server, sounds.is_some());
        }
    }
    stock.take_in(&server);
    if stock.held.is_none() {
        return;
    }
    stock.secs += time.delta_secs();
    let late = stock.secs > MOST;
    if !stock.reading.is_empty() && !late {
        return;
    }
    if late {
        for left in &stock.reading {
            warn!(
                "{} is still not read: the table is laid without it",
                left.file
            );
        }
    }
    let held = stock.held.take().expect("one is held");
    info!(
        "read what {} is drawn with: {} files, {:.1} MB, in {:.1} s",
        held.opened.info.id,
        stock.kept.len(),
        stock.total as f32 / 1e6,
        stock.secs
    );
    held.lay(&net, &mut watch);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::tests::opened;
    use bevy::asset::io::embedded::EmbeddedAssetRegistry;

    const LOOK: &str = r#"
format = 1
games = ["made-up-1.0.0"]

[pieces.man]
model = "models/no-such-man.glb"
material = "jade"

[materials.jade]
albedo = "textures/no-such-jade.png"
"#;

    fn look(more: &str) -> Appearance {
        Appearance::parse(&format!("{LOOK}{more}")).unwrap()
    }

    fn app() -> (App, std::sync::mpsc::Receiver<Request>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Gltf>()
            .init_asset::<AudioSource>()
            .init_resource::<EmbeddedAssetRegistry>();
        let (net, inbox) = Net::for_test();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .insert_resource(Appearances(vec![look("")]))
            .add_plugins(StockPlugin);
        (app, inbox)
    }

    /// Opens a game of the made-up look, held for its files.
    fn hold(app: &mut App) -> u64 {
        let mut opened = opened();
        opened.info.id = "made-up-1.0.0".into();
        let world = app.world_mut();
        let watch = world.resource_mut::<WatchStatus>().start_for_test();
        let looks = world.resource::<Appearances>();
        assert!(world.resource::<Stock>().wants(&opened.info, looks));
        let mut stock = world.resource_mut::<Stock>();
        stock.hold(Held::new(watch, Box::new(opened)));
        assert!(stock.holds(watch).is_some() && stock.holds(watch + 1).is_none());
        watch
    }

    fn laid(app: &App) -> bool {
        app.world().resource::<WatchStatus>().table.is_some()
    }

    /// Lets the files be read, which takes a moment on other threads.
    fn until_laid(app: &mut App) {
        for _ in 0..500 {
            app.update();
            if laid(app) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never laid");
    }

    #[test]
    fn a_table_is_laid_once_its_files_are_done_with_even_those_that_are_not_there() {
        let (mut app, inbox) = app();
        let watch = hold(&mut app);
        assert!(!laid(&app));
        app.world_mut().resource_mut::<Stock>().missed(watch);
        until_laid(&mut app);
        let stock = app.world().resource::<Stock>();
        assert_eq!(stock.part(), 1.0);
        assert!(stock.holds(watch).is_none() && stock.kept.len() == 2);
        assert!(
            inbox
                .try_iter()
                .any(|r| matches!(r, Request::Reload { watch: w } if w == watch)),
            "what happened meanwhile is read again"
        );
        // Opened again, it has nothing to wait for; nor has one with no look of its own.
        let looks = app.world().resource::<Appearances>();
        let mut info = opened().info;
        info.id = "made-up-1.0.0".into();
        assert!(!stock.wants(&info, looks));
        info.id = "plain".into();
        assert!(!stock.wants(&info, looks));
    }

    #[test]
    fn a_game_left_while_it_is_held_is_not_laid() {
        let (mut app, _inbox) = app();
        let watch = hold(&mut app);
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        for _ in 0..5 {
            app.update();
        }
        assert!(!laid(&app));
        assert!(app.world().resource::<Stock>().holds(watch).is_none());
    }

    #[test]
    fn another_look_reads_only_what_is_not_here() {
        let (mut app, _inbox) = app();
        hold(&mut app);
        until_laid(&mut app);
        let server = app.world().resource::<AssetServer>().clone();
        let mut stock = app.world_mut().resource_mut::<Stock>();
        let more = "\n[materials.oak]\nalbedo = \"textures/no-such-oak.png\"\n";
        stock.read("another", &look(more), &server, true);
        assert_eq!(stock.kept.len(), 2, "what both name stays");
        let reading: Vec<&str> = stock.reading.iter().map(|r| r.file.as_str()).collect();
        assert_eq!(reading, ["textures/no-such-oak.png"]);
        assert!(stock.part() < 1.0);
    }

    #[test]
    fn a_model_is_read_with_all_its_parts() {
        let has = assets::model_has(crate::props::DIE_BLANK);
        assert!(!has.primitives.is_empty() && has.primitives.iter().all(|n| *n > 0));
        assert_eq!(assets::model_has("models/no-such.glb"), default());
    }

    #[test]
    fn a_run_that_makes_no_sound_reads_none() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        let server = app.world().resource::<AssetServer>().clone();
        let mut quiet = look("");
        quiet.pieces.clear();
        quiet.materials.clear();
        quiet.sounds.win = Some("sounds/no-such.ogg".into());
        assert_eq!(quiet.files(), ["sounds/no-such.ogg"]);
        let mut stock = Stock::default();
        stock.read("a", &quiet, &server, false);
        assert!(stock.reading.is_empty());
    }
}
