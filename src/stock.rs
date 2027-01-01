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
//! - **So are the models of the pictures on the games' cards** (`card_pictures.rs`), which lay a whole
//!   board each, one after another, many of them with the same look: they are kept until all the pictures
//!   are drawn, or a game is opened. And the few of the client's own that any game may have ([`OWN`]), for
//!   the whole run. What one of the three has here, another takes from it (`Stock::here`): a part that is
//!   still held is there for whoever asks, but the model it is of would be read again.
//! - **A picture is read as what draws it reads it** (`Appearance::textures`): Bevy keeps one of each
//!   path, as whoever asked for it first did.
//! - **What happens in the game while it is held** is read again once it is laid, as for one held for its
//!   look (`downloads.rs`).
//! - **It never waits for ever**: a file that cannot be read is done with, and after [`MOST`] the table is
//!   laid with what there is.

use std::collections::HashMap;

use bevy::animation::AnimationClip;
use bevy::asset::{LoadState, UntypedAssetId};
use bevy::audio::AudioSource;
use bevy::gltf::{Gltf, GltfAssetLabel};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;

use crate::appearance::{Appearance, Appearances};
use crate::net::api::{Event, GameInfo};
use crate::net::session::Opened;
use crate::net::{self, Net, Request, WatchStatus};
use crate::table::Step;
use crate::{assets, chess_clock, look, props, textures};

/// The longest a game is held for its files, in seconds.
const MOST: f32 = 60.0;

/// The client's own models that no look need name and any game may be drawn with: the generic stone, a
/// card, and the clock beside a board.
const OWN: [&str; 3] = [look::PIECE_MODEL, props::CARD, chess_clock::MODEL];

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
    missed: bool,
    /// How many selections had been played by the last event that said so while it waited. The table goes
    /// on from there: a count of its own would be of moves.
    counted: Option<u64>,
}

impl Held {
    pub fn new(watch: u64, opened: Box<Opened>) -> Held {
        Held {
            watch,
            opened,
            missed: false,
            counted: None,
        }
    }

    /// Takes an event that comes while there is no table to tell.
    pub fn missed(&mut self, event: &Event) {
        let count = match event {
            Event::Joined { move_seq } => Some(*move_seq),
            Event::Move { seq, .. } => Some(*seq),
            _ => None,
        };
        self.counted = self.counted.max(count);
        // The table says itself whether a count is news to it.
        self.missed |= !matches!(event, Event::Joined { .. });
    }

    /// Lays its table, if it is still the game watched.
    pub fn lay(self, net: &Net, watch: &mut WatchStatus) {
        if self.watch != watch.id() {
            return;
        }
        net::open_table(watch, *self.opened);
        let joined = self.counted.map(|move_seq| Event::Joined { move_seq });
        let step = watch.table.as_mut().zip(joined).map(|(t, e)| t.apply(&e));
        net::ask_reopened(net, watch);
        if self.missed || step == Some(Step::Reload) {
            net.send(Request::Reload { watch: self.watch });
        }
    }
}

/// What the game opened last is drawn with, and the game held while that is read; and the models of the
/// games' pictures, and the client's own.
#[derive(Resource, Debug, Default)]
pub struct Stock {
    /// The game whose files these are.
    of: Option<String>,
    game: Files,
    /// How many bytes were to be read, of those not here before.
    total: usize,
    held: Option<Held>,
    /// How long it has been held, in seconds.
    secs: f32,
    pictures: Files,
    own: Files,
}

/// Files that are here, and those being read.
#[derive(Debug, Default)]
struct Files {
    /// What is here, by its file.
    kept: HashMap<String, Vec<UntypedHandle>>,
    reading: Vec<Reading>,
}

/// A file being read: a model as a whole, for its parts.
#[derive(Debug)]
struct Reading {
    file: String,
    handle: UntypedHandle,
    bytes: usize,
}

impl Files {
    fn has(&self, file: &str) -> bool {
        self.kept.contains_key(file) || self.reading.iter().any(|r| r.file == file)
    }

    /// Asks for a file. One that is being read already, for whomever, is not read a second time: Bevy
    /// gives the same handle.
    fn ask(&mut self, server: &AssetServer, file: String, texture: bool) {
        if let Some(handle) = ask(server, &file, texture) {
            self.reading.push(Reading {
                handle,
                bytes: assets::size(&file).max(1),
                file,
            });
        }
    }

    /// Takes in what has been read since.
    fn take_in(&mut self, server: &AssetServer) {
        let (done, reading) = std::mem::take(&mut self.reading)
            .into_iter()
            .partition(|r: &Reading| !loads(server, r.handle.id()));
        self.reading = reading;
        for Reading { file, handle, .. } in done {
            // Of a model that could not be read there are no parts: each would be tried again.
            let is_model = handle.type_id() == std::any::TypeId::of::<Gltf>();
            let all = if is_model && server.is_loaded(handle.id()) {
                parts(server, &file)
            } else {
                vec![handle]
            };
            self.kept.insert(file, all);
        }
    }
}

impl Stock {
    /// Whether this game is to wait for its files: it has a look of its own, and they are not all here.
    pub fn wants(&self, info: &GameInfo, appearances: &Appearances) -> bool {
        appearances.for_game(&info.id).is_some()
            && (self.of.as_ref() != Some(&info.id) || !self.game.reading.is_empty())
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

    /// An event of the held game.
    pub fn missed(&mut self, watch: u64, event: &Event) {
        if let Some(held) = self.held.as_mut().filter(|h| h.watch == watch) {
            held.missed(event);
        }
    }

    /// How much of what was to be read is here, from 0 to 1.
    pub fn part(&self) -> f32 {
        let left: usize = self.game.reading.iter().map(|r| r.bytes).sum();
        if self.total == 0 {
            1.0
        } else {
            1.0 - left as f32 / self.total as f32
        }
    }

    /// What is here of a file, whichever it was read for.
    fn here(&self, file: &str) -> Option<Vec<UntypedHandle>> {
        [&self.own, &self.game, &self.pictures]
            .into_iter()
            .find_map(|files| files.kept.get(file).cloned())
    }

    /// Has the client's own models read, the first time; and whether they are here.
    pub fn has_own(&mut self, server: &AssetServer) -> bool {
        for file in OWN {
            if !self.own.has(file) {
                self.own.ask(server, file.to_string(), false);
            }
        }
        self.own.reading.is_empty()
    }

    /// Starts reading the models a game's picture is drawn with that are not here: those its look names.
    /// They are kept until [`Stock::pictures_are_drawn`], or a game is opened.
    pub fn read_for_picture(&mut self, look: Option<&Appearance>, server: &AssetServer) {
        let named = look.map(Appearance::files).unwrap_or_default();
        for file in named.into_iter().filter(|f| f.ends_with(".glb")) {
            if self.pictures.has(&file) {
                continue;
            }
            match self.here(&file) {
                Some(here) => _ = self.pictures.kept.insert(file, here),
                None => self.pictures.ask(server, file, false),
            }
        }
    }

    /// Whether all that was asked for the games' pictures is here.
    pub fn has_for_pictures(&mut self, server: &AssetServer) -> bool {
        self.has_own(server) && self.pictures.reading.is_empty()
    }

    /// Lets go of what the games' pictures were drawn with.
    pub fn pictures_are_drawn(&mut self) {
        self.pictures = Files::default();
    }

    /// Starts reading what this look names and is not here, and lets go of what another named, and of
    /// what the games' pictures are drawn with; its sounds only where any are `heard`.
    fn read(&mut self, game: &str, look: &Appearance, server: &AssetServer, heard: bool) {
        self.has_own(server);
        let textures = look.textures();
        let mut files = Files::default();
        for file in look.files() {
            if files.has(&file) {
                continue;
            }
            if let Some(here) = self.here(&file) {
                files.kept.insert(file, here);
            } else if heard || !file.ends_with(".ogg") {
                let texture = textures.contains(&file);
                files.ask(server, file, texture);
            }
        }
        self.of = Some(game.to_string());
        self.total = files.reading.iter().map(|r| r.bytes).sum();
        // Only now: what was being read for either goes on being read for this one.
        self.game = files;
        self.pictures_are_drawn();
    }

    /// Takes in what has been read since.
    fn take_in(&mut self, server: &AssetServer) {
        for files in [&mut self.own, &mut self.game, &mut self.pictures] {
            files.take_in(server);
        }
    }

    /// Whether anything is being read.
    fn reads(&self) -> bool {
        [&self.own, &self.game, &self.pictures]
            .into_iter()
            .any(|files| !files.reading.is_empty())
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
    if stock.held.is_none() && !stock.reads() {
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
    let mut left = stock.own.reading.iter().chain(&stock.game.reading);
    if !late && left.next().is_some() {
        return;
    }
    if late {
        for left in stock.own.reading.iter().chain(&stock.game.reading) {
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
        stock.game.kept.len(),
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
        let told = Event::Other("voice".into());
        let mut stock = app.world_mut().resource_mut::<Stock>();
        stock.missed(watch, &told);
        until_laid(&mut app);
        let stock = app.world().resource::<Stock>();
        assert_eq!(stock.part(), 1.0);
        assert!(stock.holds(watch).is_none() && stock.game.kept.len() == 2);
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
        assert_eq!(stock.game.kept.len(), 2, "what both name stays");
        let reading: Vec<&str> = stock.game.reading.iter().map(|r| r.file.as_str()).collect();
        assert_eq!(reading, ["textures/no-such-oak.png"]);
        assert!(stock.part() < 1.0);
    }

    /// An app that reads the client's own models, and counts how many times.
    fn reader() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<AnimationClip>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .init_asset::<AudioSource>()
            .init_asset::<bevy::world_serialization::WorldAsset>()
            .add_plugins(bevy::gltf::GltfPlugin::default())
            .add_plugins(assets::AssetsPlugin { private_dir: None });
        let (net, _) = Net::for_test();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<Appearances>()
            .add_plugins(StockPlugin);
        app.finish();
        app.cleanup();
        app
    }

    fn until(app: &mut App, what: &str, mut done: impl FnMut(&mut App) -> bool) {
        for _ in 0..2000 {
            app.update();
            if done(app) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never {what}");
    }

    fn times(app: &App, file: &str) -> usize {
        app.world().resource::<assets::ModelReads>().of(file)
    }

    /// Asks for a model as what lays a board does, a part at a time, and says whether all are here.
    fn lays(app: &App, file: &str) -> bool {
        let server = app.world().resource::<AssetServer>();
        let parts = parts(server, file);
        assert!(parts.len() > 1, "{file} has parts");
        parts.iter().all(|part| server.is_loaded(part.id()))
    }

    const PAWN: &str = assets::RIGGED_PAWN;
    const DISC: &str = assets::RIGGED_DISC;

    /// Why any of this is done. Once Bevy no longer does it, none of it is needed.
    #[test]
    fn a_model_asked_for_a_part_at_a_time_is_read_for_every_part() {
        let mut app = reader();
        let server = app.world().resource::<AssetServer>().clone();
        let parts = parts(&server, PAWN);
        // The first reading brings every part, and the others go on all the same.
        until(&mut app, "read once for every part", |app| {
            times(app, PAWN) >= parts.len()
        });
        assert_eq!(times(&app, PAWN), parts.len());
    }

    /// The pictures of three games with two looks, a game opened after them, and pictures again after that:
    /// each lets go of the parts it was laid with, and none has any model read a second time.
    #[test]
    fn a_model_is_read_once_for_all_the_pictures_and_the_game_opened_after_them() {
        let looks = [vec![PAWN], vec![PAWN, DISC]].map(|models| {
            let pieces: String = (models.iter().enumerate())
                .map(|(i, m)| format!("[pieces.p{i}]\nmodel = \"{m}\"\n"))
                .collect();
            let text = format!("format = 1\ngames = [\"made-up-1.0.0\"]\n{pieces}");
            (Appearance::parse(&text).unwrap(), models)
        });
        let mut app = reader();
        let server = app.world().resource::<AssetServer>().clone();
        let picture = |app: &mut App, (look, models): &(Appearance, Vec<&str>)| {
            let mut stock = app.world_mut().resource_mut::<Stock>();
            stock.read_for_picture(Some(look), &server);
            until(app, "here for a picture", |app| {
                let mut stock = app.world_mut().resource_mut::<Stock>();
                stock.has_for_pictures(&server)
            });
            for file in models.iter().chain(&[props::CARD, chess_clock::MODEL]) {
                assert!(lays(app, file), "{file}");
            }
            // The picture is taken down, and what nobody holds is let go.
            app.update();
            app.update();
        };
        for look in [&looks[0], &looks[1], &looks[0]] {
            picture(&mut app, look);
        }

        // A game is opened, which has them from the pictures.
        let mut stock = app.world_mut().resource_mut::<Stock>();
        stock.read("made-up-1.0.0", &looks[1].0, &server, true);
        assert!(stock.game.reading.is_empty() && stock.pictures.kept.is_empty());
        app.update();
        app.update();
        assert!(lays(&app, PAWN) && lays(&app, DISC));

        // Left again, the pictures that are left have them from the game; and once they are drawn, the
        // game's are still there.
        picture(&mut app, &looks[1]);
        app.world_mut().resource_mut::<Stock>().pictures_are_drawn();
        app.update();
        app.update();
        assert!(lays(&app, PAWN) && lays(&app, DISC));

        for file in OWN.into_iter().chain([PAWN, DISC]) {
            assert_eq!(times(&app, file), 1, "{file}");
        }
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
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Gltf>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut quiet = look("");
        quiet.pieces.clear();
        quiet.materials.clear();
        quiet.sounds.win = Some("sounds/no-such.ogg".into());
        assert_eq!(quiet.files(), ["sounds/no-such.ogg"]);
        let mut stock = Stock::default();
        stock.read("a", &quiet, &server, false);
        assert!(stock.game.reading.is_empty());
    }
}
