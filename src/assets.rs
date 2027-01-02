//! The files in `assets/` the scene is drawn with, compiled into the binary (plan, decision 1) and
//! loaded through Bevy's asset server as `embedded://<path>`. They are made by the asset pipeline
//! (`assets-src/README.md`); the fonts are compiled in by `fonts.rs`.
//!
//! Beside them, the private folder (plan, decision 2): the looks of games this repository may
//! not hold (Bingle's ADR 0127), read once at start-up and found by the same paths, so a private
//! game's appearance file, its models and its textures are used as ours are.
//!
//! And the files of the looks a server offers (`downloads.rs`), once fetched and checked: each
//! under `downloads/` by its hash, so that no game's file is ever found by another's path, and
//! the look that names it is renamed to match.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use bevy::app::{TaskPoolOptions, TaskPoolPlugin};
use bevy::asset::LoadContext;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::gltf::extensions::{
    ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers,
};
use bevy::gltf::{GltfLoaderSettings, gltf};
use bevy::prelude::*;

macro_rules! files {
    ($($path:literal),* $(,)?) => {
        /// Every file, by its path under `assets/`. A static, which the program has once: of a
        /// constant, each codegen unit that reads it would get all the files over again.
        pub static FILES: &[(&str, &[u8])] = &[
            $(($path, include_bytes!(concat!("../assets/", $path)))),*
        ];
    };
}

files![
    "appearance/amazons.toml",
    "appearance/blooms.toml",
    "appearance/bowling-solitaire.toml",
    "appearance/chess.toml",
    "appearance/chessmen.toml",
    "appearance/courtfall.toml",
    "appearance/draughts.toml",
    "appearance/fendo.toml",
    "appearance/final-harvest.toml",
    "appearance/fist.toml",
    "appearance/hex.toml",
    "appearance/othello.toml",
    "appearance/points.toml",
    "appearance/standard.toml",
    "appearance/stones.toml",
    "appearance/tak.toml",
    "appearance/tumbleweed.toml",
    "environment/garden_diffuse.ktx2",
    "environment/garden_specular.ktx2",
    "environment/room_diffuse.ktx2",
    "environment/room_specular.ktx2",
    "environment/sanctum_diffuse.ktx2",
    "environment/sanctum_specular.ktx2",
    "environments/garden.glb",
    "environments/garden.toml",
    "environments/room.toml",
    "environments/sanctum.glb",
    "environments/sanctum.toml",
    "models/bag.glb",
    "models/bowl.glb",
    "models/bowl_fences.glb",
    "models/bowl_stones.glb",
    "models/card.glb",
    "models/chess_clock.glb",
    "models/checkers/king.glb",
    "models/checkers/man.glb",
    "models/chess/bishop.glb",
    "models/chess/king.glb",
    "models/chess/knight.glb",
    "models/chess/pawn.glb",
    "models/chess/queen.glb",
    "models/chess/rook.glb",
    "models/die.glb",
    "models/die_blank.glb",
    "models/disc.glb",
    "models/disc_large.glb",
    "models/fence.glb",
    "models/grab_hand.glb",
    "models/move_tile.glb",
    "models/rigged_disc.glb",
    "models/rigged_pawn.glb",
    "models/ring.glb",
    "models/slab_button.glb",
    "models/slab_coin.glb",
    "models/slate_tablet.glb",
    "models/stone.glb",
    "models/tak/flat.glb",
    "models/tak/wall.glb",
    "models/tile_hex.glb",
    "models/wheel_button.glb",
    "pictures/cards/amazons-6.png",
    "pictures/cards/amazons.png",
    "pictures/cards/ataxx.png",
    "pictures/cards/blooms-10.png",
    "pictures/cards/blooms-4.png",
    "pictures/cards/blooms-6.png",
    "pictures/cards/blooms-8.png",
    "pictures/cards/blooms.png",
    "pictures/cards/bowling-solitaire.png",
    "pictures/cards/brandubh.png",
    "pictures/cards/breakthrough.png",
    "pictures/cards/chess-960.png",
    "pictures/cards/chess-alice.png",
    "pictures/cards/chess-harvest.png",
    "pictures/cards/chess.png",
    "pictures/cards/courtfall-1.0.0.png",
    "pictures/cards/draughts.png",
    "pictures/cards/fendo-11.png",
    "pictures/cards/fendo-9.png",
    "pictures/cards/fendo.png",
    "pictures/cards/fist.png",
    "pictures/cards/freecell.png",
    "pictures/cards/go-13x13.png",
    "pictures/cards/go-19x19.png",
    "pictures/cards/go-9x9.png",
    "pictures/cards/gomoku.png",
    "pictures/cards/grand-dice-chess.png",
    "pictures/cards/havannah-10.png",
    "pictures/cards/havannah-6.png",
    "pictures/cards/havannah-8.png",
    "pictures/cards/hex-11.png",
    "pictures/cards/hex-13.png",
    "pictures/cards/hex-15.png",
    "pictures/cards/hex-17.png",
    "pictures/cards/hex-19.png",
    "pictures/cards/hex-7.png",
    "pictures/cards/hex-9.png",
    "pictures/cards/meridians-5.png",
    "pictures/cards/meridians-7.png",
    "pictures/cards/meridians.png",
    "pictures/cards/mycelium-1.0.0.png",
    "pictures/cards/othello.png",
    "pictures/cards/pente.png",
    "pictures/cards/solitaire-draw-3.png",
    "pictures/cards/solitaire.png",
    "pictures/cards/spider-1.png",
    "pictures/cards/spider-2.png",
    "pictures/cards/spider.png",
    "pictures/cards/tak-3x3.png",
    "pictures/cards/tak-4x4.png",
    "pictures/cards/tak-5x5.png",
    "pictures/cards/tak-6x6.png",
    "pictures/cards/tak-7x7.png",
    "pictures/cards/tak-8x8.png",
    "pictures/cards/tumbleweed-11.png",
    "pictures/cards/tumbleweed-6.png",
    "pictures/cards/tumbleweed.png",
    "pictures/cards/yavalath.png",
    "sounds/ambience/garden.ogg",
    "sounds/ambience/sanctum.ogg",
    "sounds/cheer.ogg",
    "sounds/groan.ogg",
    "sounds/key.ogg",
    "sounds/music/sanctum.ogg",
    "sounds/rise.ogg",
    "sounds/roll.ogg",
    "sounds/taken.ogg",
    "sounds/thump.ogg",
    "sounds/tick.ogg",
    "sounds/tock.ogg",
    "textures/cards/back_albedo.jpg",
    "textures/cards/faces/clubs_10_albedo.png",
    "textures/cards/faces/clubs_11_albedo.png",
    "textures/cards/faces/clubs_12_albedo.png",
    "textures/cards/faces/clubs_13_albedo.png",
    "textures/cards/faces/clubs_1_albedo.png",
    "textures/cards/faces/clubs_2_albedo.png",
    "textures/cards/faces/clubs_3_albedo.png",
    "textures/cards/faces/clubs_4_albedo.png",
    "textures/cards/faces/clubs_5_albedo.png",
    "textures/cards/faces/clubs_6_albedo.png",
    "textures/cards/faces/clubs_7_albedo.png",
    "textures/cards/faces/clubs_8_albedo.png",
    "textures/cards/faces/clubs_9_albedo.png",
    "textures/cards/faces/clubs_a_albedo.png",
    "textures/cards/faces/clubs_j_albedo.png",
    "textures/cards/faces/clubs_k_albedo.png",
    "textures/cards/faces/clubs_q_albedo.png",
    "textures/cards/faces/diamonds_10_albedo.png",
    "textures/cards/faces/diamonds_11_albedo.png",
    "textures/cards/faces/diamonds_12_albedo.png",
    "textures/cards/faces/diamonds_13_albedo.png",
    "textures/cards/faces/diamonds_1_albedo.png",
    "textures/cards/faces/diamonds_2_albedo.png",
    "textures/cards/faces/diamonds_3_albedo.png",
    "textures/cards/faces/diamonds_4_albedo.png",
    "textures/cards/faces/diamonds_5_albedo.png",
    "textures/cards/faces/diamonds_6_albedo.png",
    "textures/cards/faces/diamonds_7_albedo.png",
    "textures/cards/faces/diamonds_8_albedo.png",
    "textures/cards/faces/diamonds_9_albedo.png",
    "textures/cards/faces/diamonds_a_albedo.png",
    "textures/cards/faces/diamonds_j_albedo.png",
    "textures/cards/faces/diamonds_k_albedo.png",
    "textures/cards/faces/diamonds_q_albedo.png",
    "textures/cards/faces/hearts_10_albedo.png",
    "textures/cards/faces/hearts_11_albedo.png",
    "textures/cards/faces/hearts_12_albedo.png",
    "textures/cards/faces/hearts_13_albedo.png",
    "textures/cards/faces/hearts_1_albedo.png",
    "textures/cards/faces/hearts_2_albedo.png",
    "textures/cards/faces/hearts_3_albedo.png",
    "textures/cards/faces/hearts_4_albedo.png",
    "textures/cards/faces/hearts_5_albedo.png",
    "textures/cards/faces/hearts_6_albedo.png",
    "textures/cards/faces/hearts_7_albedo.png",
    "textures/cards/faces/hearts_8_albedo.png",
    "textures/cards/faces/hearts_9_albedo.png",
    "textures/cards/faces/hearts_a_albedo.png",
    "textures/cards/faces/hearts_j_albedo.png",
    "textures/cards/faces/hearts_k_albedo.png",
    "textures/cards/faces/hearts_q_albedo.png",
    "textures/cards/faces/spades_10_albedo.png",
    "textures/cards/faces/spades_11_albedo.png",
    "textures/cards/faces/spades_12_albedo.png",
    "textures/cards/faces/spades_13_albedo.png",
    "textures/cards/faces/spades_1_albedo.png",
    "textures/cards/faces/spades_2_albedo.png",
    "textures/cards/faces/spades_3_albedo.png",
    "textures/cards/faces/spades_4_albedo.png",
    "textures/cards/faces/spades_5_albedo.png",
    "textures/cards/faces/spades_6_albedo.png",
    "textures/cards/faces/spades_7_albedo.png",
    "textures/cards/faces/spades_8_albedo.png",
    "textures/cards/faces/spades_9_albedo.png",
    "textures/cards/faces/spades_a_albedo.png",
    "textures/cards/faces/spades_j_albedo.png",
    "textures/cards/faces/spades_k_albedo.png",
    "textures/cards/faces/spades_q_albedo.png",
    "textures/engraving/glyphs_albedo.png",
    "textures/engraving/glyphs_normal.png",
    "textures/garden/bamboo_albedo.png",
    "textures/garden/bark_albedo.jpg",
    "textures/garden/bark_arm.jpg",
    "textures/garden/bark_normal.jpg",
    "textures/garden/cane_albedo.jpg",
    "textures/garden/fence_albedo.jpg",
    "textures/garden/fence_arm.jpg",
    "textures/garden/fence_normal.jpg",
    "textures/garden/gravel_albedo.jpg",
    "textures/garden/gravel_arm.jpg",
    "textures/garden/gravel_normal.jpg",
    "textures/garden/hinoki_albedo.jpg",
    "textures/garden/hinoki_arm.jpg",
    "textures/garden/hinoki_normal.jpg",
    "textures/garden/linen_albedo.jpg",
    "textures/garden/linen_arm.jpg",
    "textures/garden/linen_normal.jpg",
    "textures/garden/maple_albedo.png",
    "textures/garden/moss_albedo.jpg",
    "textures/garden/moss_arm.jpg",
    "textures/garden/moss_normal.jpg",
    "textures/garden/pine_albedo.png",
    "textures/garden/pond_reflection_albedo.png",
    "textures/garden/rock_albedo.jpg",
    "textures/garden/rock_arm.jpg",
    "textures/garden/rock_normal.jpg",
    "textures/garden/shrub_albedo.png",
    "textures/garden/stone_albedo.jpg",
    "textures/garden/stone_arm.jpg",
    "textures/garden/stone_normal.jpg",
    "textures/garden/tatami_albedo.jpg",
    "textures/garden/tatami_arm.jpg",
    "textures/garden/tatami_normal.jpg",
    "textures/garden/water_ripples.png",
    "textures/icons/collapse_albedo.png",
    "textures/icons/confirm_albedo.png",
    "textures/icons/follow_albedo.png",
    "textures/icons/layers_albedo.png",
    "textures/loading/table_albedo.jpg",
    "textures/pointer/pointer_albedo.png",
    "textures/sanctum/beam_albedo.png",
    "textures/sanctum/books_albedo.jpg",
    "textures/sanctum/carved_albedo.jpg",
    "textures/sanctum/carved_arm.jpg",
    "textures/sanctum/carved_normal.jpg",
    "textures/sanctum/cup_albedo.jpg",
    "textures/sanctum/cup_normal.jpg",
    "textures/sanctum/floor_albedo.jpg",
    "textures/sanctum/floor_arm.jpg",
    "textures/sanctum/floor_normal.jpg",
    "textures/sanctum/hide_albedo.jpg",
    "textures/sanctum/hide_arm.jpg",
    "textures/sanctum/hide_normal.jpg",
    "textures/sanctum/lattice_albedo.png",
    "textures/sanctum/leather_albedo.jpg",
    "textures/sanctum/leather_normal.jpg",
    "textures/sanctum/leaves_albedo.jpg",
    "textures/sanctum/mist_albedo.png",
    "textures/sanctum/script_albedo.jpg",
    "textures/sanctum/wall_albedo.jpg",
    "textures/sanctum/wall_arm.jpg",
    "textures/sanctum/wall_normal.jpg",
    "textures/stamp/square_albedo.png",
    "textures/stone/black_slate_albedo.jpg",
    "textures/stone/jasper_albedo.jpg",
    "textures/stone/lapis_albedo.jpg",
    "textures/stone/marble_black_albedo.jpg",
    "textures/stone/marble_white_albedo.jpg",
    "textures/stone/shell_albedo.jpg",
    "textures/stone/slate_albedo.jpg",
    "textures/stone/tiger_eye_albedo.jpg",
    "textures/wood/cherry_albedo.jpg",
    "textures/wood/cherry_arm.jpg",
    "textures/wood/cherry_normal.jpg",
    "textures/wood/felt_albedo.jpg",
    "textures/wood/felt_arm.jpg",
    "textures/wood/felt_normal.jpg",
    "textures/wood/maple_albedo.jpg",
    "textures/wood/maple_arm.jpg",
    "textures/wood/maple_normal.jpg",
    "textures/wood/teak_albedo.jpg",
    "textures/wood/teak_arm.jpg",
    "textures/wood/teak_normal.jpg",
    "textures/wood/walnut_albedo.jpg",
    "textures/wood/walnut_arm.jpg",
    "textures/wood/walnut_normal.jpg",
];

/// The variable that names the private folder, when `--private-dir` does not.
pub const PRIVATE_DIR_VAR: &str = "BINGLE3D_PRIVATE_DIR";

/// The name of the private folder a build may carry beside the program, which is the private
/// folder when nothing else names one ([`private_beside`]).
pub const PRIVATE_BESIDE: &str = "private";

/// The private folder beside the program at `exe`, if there is one: where a build that carries
/// the private games' looks has them, so that the program finds them however it is started (by
/// itself, from a game's link, after an update), not only by a launcher that names them.
pub fn private_beside(exe: &std::path::Path) -> Option<PathBuf> {
    let dir = exe.parent()?.join(PRIVATE_BESIDE);
    dir.is_dir().then_some(dir)
}

/// The private folder's files, by their paths in it, once read (`use_private`).
static PRIVATE: OnceLock<Vec<(String, &'static [u8])>> = OnceLock::new();

/// Where the files of the looks a server offers are found: `downloads/<sha256>.<kind>`.
pub const DOWNLOADED: &str = "downloads/";

/// The files of looks a server offered, fetched in this run, by their names under `DOWNLOADED`.
static FETCHED: RwLock<BTreeMap<String, &'static [u8]>> = RwLock::new(BTreeMap::new());

/// Adds a file fetched from a server, under its name in `DOWNLOADED`, for the rest of the run,
/// and says whether it is new: a file of the same name (the same hash) is kept only once.
pub fn add_downloaded(name: &str, bytes: Vec<u8>) -> (&'static [u8], bool) {
    debug_assert!(name.starts_with(DOWNLOADED));
    let mut fetched = FETCHED.write().unwrap_or_else(|e| e.into_inner());
    if let Some(bytes) = fetched.get(name) {
        return (bytes, false);
    }
    // Kept for the rest of the run, as ours are, and lent to the asset server as ours are.
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    fetched.insert(name.to_string(), bytes);
    (bytes, true)
}

/// A file's bytes, wherever it is: ours, the private folder's, or fetched.
fn find(file: &str) -> Option<&'static [u8]> {
    if file.starts_with(DOWNLOADED) {
        let fetched = FETCHED.read().unwrap_or_else(|e| e.into_inner());
        return fetched.get(file).copied();
    }
    all().find(|(f, _)| *f == file).map(|(_, bytes)| bytes)
}

/// How many bytes a file has, or none if the client does not have it.
pub fn size(file: &str) -> usize {
    find(file).map_or(0, <[u8]>::len)
}

/// The bytes of a file, wherever it is, for what is read as it is played (`music.rs`).
pub fn bytes(file: &str) -> Option<&'static [u8]> {
    find(file)
}

/// Files read from the private folder: each by its path in it, and its bytes.
pub type PrivateFiles = Vec<(String, Vec<u8>)>;

/// The private folder's files, by their paths in it (with `/` between the folders, as ours), and
/// what was wrong: a file in place of one of ours is left out, since a private look adds to the
/// client and never changes what every game draws; so is a hidden file and a text of notes (`.md`).
pub fn read_private(dir: &Path) -> Result<(PrivateFiles, Vec<String>), String> {
    fn walk(dir: &Path, root: &Path, out: &mut PrivateFiles, problems: &mut Vec<String>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => return problems.push(format!("{}: {e}", dir.display())),
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let name = relative.to_string_lossy().replace('\\', "/");
            let hidden = relative
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if hidden {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out, problems);
            } else if name.ends_with(".md") {
                continue;
            } else if FILES.iter().any(|(f, _)| *f == name) || name.starts_with(DOWNLOADED) {
                problems.push(format!(
                    "{name}: the client has its own, so this one is left out"
                ));
            } else {
                match std::fs::read(&path) {
                    Ok(bytes) => out.push((name, bytes)),
                    Err(e) => problems.push(format!("{name}: {e}")),
                }
            }
        }
    }
    if !dir.is_dir() {
        return Err(format!(
            "the private folder {} is not a folder",
            dir.display()
        ));
    }
    let (mut files, mut problems) = (Vec::new(), Vec::new());
    walk(dir, dir, &mut files, &mut problems);
    Ok((files, problems))
}

/// Takes the private folder's files for the rest of the run. Only the first call counts.
pub fn use_private(files: PrivateFiles) {
    // Kept for as long as the client runs, as ours are, so they are lent out as ours are.
    let files = files
        .into_iter()
        .map(|(f, bytes)| (f, &*Box::leak(bytes.into_boxed_slice())))
        .collect();
    let _ = PRIVATE.set(files);
}

/// Every file: ours, then the private folder's.
pub fn all() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    let private = PRIVATE.get().map(Vec::as_slice).unwrap_or_default();
    FILES
        .iter()
        .copied()
        .chain(private.iter().map(|(f, bytes)| (f.as_str(), *bytes)))
}

/// A digest of every file of the private folder, made the first time it is asked for: not on
/// the main thread.
pub fn private_digest() -> String {
    static DIGEST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIGEST
        .get_or_init(|| {
            let files = PRIVATE.get().map(Vec::as_slice).unwrap_or_default();
            digest(files.iter().map(|(f, bytes)| (f.as_str(), *bytes)))
        })
        .clone()
}

/// A digest of some files: their names and their bytes, in this order.
fn digest<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> String {
    use crate::downloads::cache::sha256;
    let each: Vec<String> = files
        .map(|(f, bytes)| format!("{f:?} {}", sha256(bytes)))
        .collect();
    sha256(each.join("\n").as_bytes())
}

/// Whether this file is the private folder's.
pub fn is_private(file: &str) -> bool {
    PRIVATE
        .get()
        .is_some_and(|files| files.iter().any(|(f, _)| f == file))
}

/// The path the asset server loads a file by.
pub fn path(file: &str) -> String {
    format!("embedded://{file}")
}

/// Whether the client has this file.
pub fn exists(file: &str) -> bool {
    find(file).is_some()
}

/// A file's contents as text, if it is one of ours and is UTF-8.
pub fn text(file: &str) -> Option<&'static str> {
    find(file).and_then(|bytes| std::str::from_utf8(bytes).ok())
}

/// The JSON part of one of our models: a binary glTF file is a 12-byte header, then chunks,
/// each its length, its kind and its bytes, the JSON first.
///
/// Each is read once and kept: every look that names a model asks after it several times as the
/// client starts, and a private folder may have dozens of looks of the same models, which took
/// half a minute.
fn model_json(file: &str) -> Option<Arc<serde_json::Value>> {
    /// By where the file's bytes lie, which are never let go: a file fetched anew is another.
    static READ: RwLock<BTreeMap<(usize, usize), Arc<serde_json::Value>>> =
        RwLock::new(BTreeMap::new());
    let bytes = find(file)?;
    let key = (bytes.as_ptr() as usize, bytes.len());
    let read = READ.read().ok().and_then(|read| read.get(&key).cloned());
    if read.is_some() {
        return read;
    }
    if bytes.get(..4)? != b"glTF" || bytes.get(16..20)? != b"JSON" {
        return None;
    }
    let length = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
    let doc: serde_json::Value = serde_json::from_slice(bytes.get(20..20 + length)?).ok()?;
    let doc = Arc::new(doc);
    if let Ok(mut read) = READ.write() {
        read.insert(key, doc.clone());
    }
    Some(doc)
}

/// How low and how high a model's first mesh reaches (y), in metres: where its foot is, to
/// stand it on something, and how much it raises what stands on it.
pub fn model_span(file: &str) -> Option<(f32, f32)> {
    let doc = model_json(file)?;
    let mut span: Option<(f32, f32)> = None;
    for part in doc["meshes"][0]["primitives"].as_array()? {
        // glTF gives every accessor of positions its least and greatest values.
        let positions = &doc["accessors"][part["attributes"]["POSITION"].as_u64()? as usize];
        let low = positions["min"][1].as_f64()? as f32;
        let high = positions["max"][1].as_f64()? as f32;
        span = Some(span.map_or((low, high), |(a, b)| (a.min(low), b.max(high))));
    }
    span
}

/// Whether every part of a model's first mesh has a second set of texture coordinates, which a
/// wood's relief is read from. A model that is not ours, or not found, has none.
pub fn model_has_second_uvs(file: &str) -> bool {
    let Some(doc) = model_json(file) else {
        return false;
    };
    doc["meshes"][0]["primitives"]
        .as_array()
        .is_some_and(|parts| parts.iter().all(|p| p["attributes"]["TEXCOORD_1"].is_u64()))
}

/// The least and greatest corners of a model's first mesh's box, in metres.
pub fn model_bounds(file: &str) -> Option<(Vec3, Vec3)> {
    mesh_bounds(file, 0)
}

/// The least and greatest corners of one of a model's meshes' box, by its place in the file, in
/// its node's own space.
pub fn mesh_bounds(file: &str, mesh: usize) -> Option<(Vec3, Vec3)> {
    let doc = model_json(file)?;
    let corner = |v: &serde_json::Value| -> Option<Vec3> {
        Some(Vec3::new(
            v[0].as_f64()? as f32,
            v[1].as_f64()? as f32,
            v[2].as_f64()? as f32,
        ))
    };
    let mut bounds: Option<(Vec3, Vec3)> = None;
    for part in doc["meshes"][mesh]["primitives"].as_array()? {
        let positions = &doc["accessors"][part["attributes"]["POSITION"].as_u64()? as usize];
        let (low, high) = (corner(&positions["min"])?, corner(&positions["max"])?);
        bounds = Some(bounds.map_or((low, high), |(a, b)| (a.min(low), b.max(high))));
    }
    bounds
}

/// The parts of a model's first mesh, in order, each by the name of its material: a card's
/// face, back and edge. A model with no materials has one part, with no name.
pub fn model_parts(file: &str) -> Vec<String> {
    mesh_parts(file, 0)
}

/// The part of a model's first mesh whose material has this name, or its first, as it is loaded.
pub fn load_part(server: &AssetServer, file: &str, name: &str) -> Handle<Mesh> {
    let primitive = model_parts(file).iter().position(|p| p == name);
    server.load(
        bevy::gltf::GltfAssetLabel::Primitive {
            mesh: 0,
            primitive: primitive.unwrap_or_default(),
        }
        .from_asset(path(file)),
    )
}

/// The parts of one of a model's meshes, by its place in the file, as `model_parts`.
pub fn mesh_parts(file: &str, mesh: usize) -> Vec<String> {
    let Some(doc) = model_json(file) else {
        return Vec::new();
    };
    let name = |part: &serde_json::Value| {
        part["material"]
            .as_u64()
            .and_then(|m| doc["materials"][m as usize]["name"].as_str())
            .unwrap_or_default()
            .to_string()
    };
    doc["meshes"][mesh]["primitives"]
        .as_array()
        .map(|parts| parts.iter().map(name).collect())
        .unwrap_or_default()
}

/// A node of a model of several (a chess clock's case and each hand): its name, the place of
/// its mesh in the file, and where it stands in the model.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelNode {
    pub name: String,
    pub mesh: usize,
    pub at: Transform,
}

/// A model's nodes that have a mesh, in the file's order. Each stands where the file puts it
/// (none of ours has a node inside another).
pub fn model_nodes(file: &str) -> Vec<ModelNode> {
    let Some(doc) = model_json(file) else {
        return Vec::new();
    };
    let Some(nodes) = doc["nodes"].as_array() else {
        return Vec::new();
    };
    nodes
        .iter()
        .filter_map(|node| {
            let mesh = node["mesh"].as_u64()? as usize;
            Some(ModelNode {
                name: node["name"].as_str().unwrap_or_default().to_string(),
                mesh,
                at: node_transform(node),
            })
        })
        .collect()
}

/// A triangle of a model, where it stands in it: its node's name, its material's, and its
/// corners.
#[cfg(test)]
pub type Face = (String, String, [Vec3; 3]);

/// Every triangle of a model, for tests of how it is made: read from the file's own numbers.
#[cfg(test)]
pub fn model_faces(file: &str) -> Vec<Face> {
    let (doc, bytes) = (model_json(file).unwrap(), find(file).unwrap());
    // The numbers are the second chunk, after the header, the JSON and a header of its own.
    let json = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let numbers = &bytes[20 + json + 8..];
    let at = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
    // An accessor's bytes, and how many there are to each number of it.
    let read = |accessor: usize| {
        let accessor = &doc["accessors"][accessor];
        let view = &doc["bufferViews"][at(&accessor["bufferView"])];
        let start = at(&view["byteOffset"]) + at(&accessor["byteOffset"]);
        let size = match at(&accessor["componentType"]) {
            5121 => 1,
            5123 => 2,
            _ => 4,
        };
        (&numbers[start..], size, at(&accessor["count"]))
    };
    let mut out = Vec::new();
    for node in model_nodes(file) {
        for part in doc["meshes"][node.mesh]["primitives"].as_array().unwrap() {
            let (places, _, count) = read(at(&part["attributes"]["POSITION"]));
            let corners: Vec<Vec3> = places[..count * 12]
                .as_chunks::<12>()
                .0
                .iter()
                .map(|c| {
                    let n = |i: usize| f32::from_le_bytes(c[i..i + 4].try_into().unwrap());
                    node.at.transform_point(Vec3::new(n(0), n(4), n(8)))
                })
                .collect();
            let (order, size, count) = read(at(&part["indices"]));
            let order: Vec<usize> = order[..count * size]
                .chunks_exact(size)
                .map(|c| c.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
                .collect();
            let material = doc["materials"][at(&part["material"])]["name"]
                .as_str()
                .unwrap_or_default();
            out.extend(order.as_chunks::<3>().0.iter().map(|t| {
                (
                    node.name.clone(),
                    material.to_string(),
                    [corners[t[0]], corners[t[1]], corners[t[2]]],
                )
            }));
        }
    }
    out
}

/// The rigged pawn the asset pipeline makes (`rigged.py`): the showcase's, and the tests'.
pub const RIGGED_PAWN: &str = "models/rigged_pawn.glb";
/// A piece of two sides with a skeleton (`rigged`, #177): the disc, `idle` and `turns`.
pub const RIGGED_DISC: &str = "models/rigged_disc.glb";

/// A model's skeleton (`rig.rs`), as its file has it: the skin of the node that draws its first
/// mesh, its joints in the skin's order.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelSkin {
    pub joints: Vec<Joint>,
    /// Joints a vertex of the first mesh is weighted to at the most (4 for each set of
    /// `JOINTS_n`).
    pub per_vertex: usize,
    /// Whether the node of the mesh and every node above it stand where the model's origin is,
    /// unturned and at its size: the skeleton is then in the piece's own space.
    pub at_origin: bool,
}

/// A joint of a skeleton: its name, the names from the model's top node down to it (what an
/// animation in the file is aimed at it by: Bevy's `AnimationTargetId::from_names`), the joint
/// it hangs from (by its place in `ModelSkin::joints`), and where it stands under that.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    pub name: String,
    pub path: Vec<String>,
    pub parent: Option<usize>,
    pub rest: Transform,
}

/// The transform a node of a model's file says it has (none: where its parent is).
fn node_transform(node: &serde_json::Value) -> Transform {
    let numbers = |v: &serde_json::Value| -> Option<Vec<f32>> {
        v.as_array()?
            .iter()
            .map(|n| n.as_f64().map(|n| n as f32))
            .collect()
    };
    let mut at = Transform::default();
    if let Some([x, y, z]) = numbers(&node["translation"]).as_deref() {
        at.translation = Vec3::new(*x, *y, *z);
    }
    if let Some([x, y, z, w]) = numbers(&node["rotation"]).as_deref() {
        at.rotation = Quat::from_xyzw(*x, *y, *z, *w);
    }
    if let Some([x, y, z]) = numbers(&node["scale"]).as_deref() {
        at.scale = Vec3::new(*x, *y, *z);
    }
    at
}

/// A model's skeleton, if the node that draws its first mesh has a skin.
pub fn model_skin(file: &str) -> Option<ModelSkin> {
    let doc = model_json(file)?;
    let nodes = doc["nodes"].as_array()?;
    let parent_of = |index: usize| {
        nodes.iter().position(|n| {
            n["children"]
                .as_array()
                .is_some_and(|c| c.iter().any(|c| c.as_u64() == Some(index as u64)))
        })
    };
    let name_of = |index: usize| {
        nodes[index]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    let path_to = |index: usize| {
        let mut path = vec![name_of(index)];
        let mut at = index;
        while let Some(up) = parent_of(at) {
            path.push(name_of(up));
            at = up;
        }
        path.reverse();
        path
    };
    let holder = nodes
        .iter()
        .position(|n| n["mesh"].as_u64() == Some(0) && n["skin"].is_u64())?;
    let skin = &doc["skins"][nodes[holder]["skin"].as_u64()? as usize];
    let order: Vec<usize> = skin["joints"]
        .as_array()?
        .iter()
        .map(|j| j.as_u64().map(|j| j as usize))
        .collect::<Option<_>>()?;
    let joints = order
        .iter()
        .map(|&index| Joint {
            name: name_of(index),
            path: path_to(index),
            parent: parent_of(index).and_then(|up| order.iter().position(|&j| j == up)),
            rest: node_transform(&nodes[index]),
        })
        .collect();
    let mut at_origin = true;
    let mut at = Some(holder);
    while let Some(index) = at {
        at_origin &= node_transform(&nodes[index]) == Transform::IDENTITY;
        at = parent_of(index);
    }
    let sets = doc["meshes"][0]["primitives"]
        .as_array()?
        .iter()
        .map(|p| {
            (0..)
                .take_while(|n| p["attributes"][format!("JOINTS_{n}")].is_u64())
                .count()
        })
        .max()
        .unwrap_or(0);
    Some(ModelSkin {
        joints,
        per_vertex: 4 * sets,
        at_origin,
    })
}

/// What of a model there is to be drawn with: how many parts each of its meshes has, in the file's
/// order, how many skeletons it is bound to, and how many clips it has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelHas {
    pub primitives: Vec<usize>,
    pub skins: usize,
    pub animations: usize,
}

pub fn model_has(file: &str) -> ModelHas {
    let Some(doc) = model_json(file) else {
        return ModelHas::default();
    };
    let list = |key: &str| doc[key].as_array().map(Vec::as_slice).unwrap_or_default();
    ModelHas {
        primitives: list("meshes")
            .iter()
            .map(|m| m["primitives"].as_array().map_or(0, Vec::len))
            .collect(),
        skins: list("skins").len(),
        animations: list("animations").len(),
    }
}

/// The names of a model's animations, in the file's order (Bevy's `GltfAssetLabel::Animation`
/// is the place in it).
pub fn model_animations(file: &str) -> Vec<String> {
    let Some(doc) = model_json(file) else {
        return Vec::new();
    };
    doc["animations"]
        .as_array()
        .map(|all| {
            all.iter()
                .map(|a| a["name"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The most threads that run the systems, where Bevy would have one for every core left over. As it works
/// out where everything stands (`propagate_parent_transforms`), each of them asks for more work over and
/// over without resting. On a processor of 8 fast cores and 16 slow ones, 16 of them filled all the fast
/// ones, and whoever they waited for was left in the queue behind them: 35 ms and more in which nothing
/// else ran there either, once a second or oftener.
const MOST_WORKERS: usize = 6;

/// Bevy's threads, with more of them for reading files than the four at most it has: half the
/// cores, up to eight. A game's pictures and models are many, and each is unpacked, and a
/// picture's mipmaps made (`textures.rs`), on the thread that reads it. As many compile shaders, for the
/// loading screen has a hundred to wait for (`loading.rs`); they rest while there are none. The threads
/// that run the systems are no more than `MOST_WORKERS`.
pub fn threads() -> TaskPoolPlugin {
    let mut options = TaskPoolOptions::default();
    let cores = bevy::tasks::available_parallelism();
    let usual = (cores / 4).clamp(1, options.io.max_threads);
    let reading = (cores / 2).clamp(2, 8).max(usual);
    let compiling = reading;
    options.min_total_threads = cores + (reading - usual) + (compiling - usual);
    options.io.min_threads = reading;
    options.io.max_threads = reading;
    options.async_compute.min_threads = compiling;
    options.async_compute.max_threads = compiling;
    options.compute.max_threads = MOST_WORKERS;
    TaskPoolPlugin {
        task_pool_options: options,
    }
}

/// How many times each model was read, by its path. Bevy reads a whole file again for a part of it that
/// is not here, and says nothing of it: `RUST_LOG=bingle_3d::assets=debug` names each reading.
#[derive(Resource, Debug, Clone, Default)]
pub struct ModelReads(Arc<Mutex<BTreeMap<String, usize>>>);

impl ModelReads {
    /// Has every model Bevy reads from now on counted. After its glTF plugin.
    fn count(&self, app: &mut App) {
        if let Some(handlers) = app.world().get_resource::<GltfExtensionHandlers>() {
            handlers.0.write_blocking().push(Box::new(self.clone()));
        }
    }

    /// How many times a model was read.
    #[cfg(test)]
    pub fn of(&self, file: &str) -> usize {
        let reads = self.0.lock().expect("no reader of it panics");
        reads.get(file).copied().unwrap_or_default()
    }
}

impl GltfExtensionHandler for ModelReads {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(self.clone())
    }

    fn on_root(&mut self, load: &mut LoadContext<'_>, _: &gltf::Gltf, _: &GltfLoaderSettings) {
        let file = load.path().path().to_string_lossy().replace('\\', "/");
        let mut reads = self.0.lock().expect("no reader of it panics");
        let times = reads.entry(file.clone()).or_default();
        *times += 1;
        debug!("read {file}, time {times}");
    }
}

pub struct AssetsPlugin {
    /// The private folder, if this run has one: its files are added to ours.
    pub private_dir: Option<PathBuf>,
}

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        if let Some(dir) = &self.private_dir {
            match read_private(dir) {
                Ok((files, problems)) => {
                    for problem in problems {
                        warn!("private folder: {problem}");
                    }
                    info!("private folder: {} files", files.len());
                    use_private(files);
                }
                Err(e) => error!("{e}"),
            }
        }
        let registry = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (file, bytes) in all() {
            registry.insert_asset(PathBuf::new(), Path::new(file), bytes);
        }
        let reads = ModelReads::default();
        reads.count(app);
        app.insert_resource(reads);
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_rigged_models_skeleton_and_animations_are_read_from_its_file() {
        let skin = model_skin(RIGGED_PAWN).expect("a skin");
        let names: Vec<&str> = skin.joints.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, ["root", "body", "head"]);
        assert_eq!(skin.joints[2].path, ["Rig", "root", "body", "head"]);
        let parents: Vec<Option<usize>> = skin.joints.iter().map(|j| j.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1)]);
        // The root at the pawn's foot, the others above it.
        assert_eq!(
            Some(skin.joints[0].rest.translation.y),
            model_span(RIGGED_PAWN).map(|(low, _)| low)
        );
        assert!(skin.joints[1..].iter().all(|j| j.rest.translation.y > 0.0));
        assert_eq!(skin.per_vertex, 4);
        assert!(skin.at_origin);
        assert_eq!(model_animations(RIGGED_PAWN), ["idle", "arrive", "spin"]);
        // Its rest pose is the plain pawn's shape.
        assert_eq!(
            model_bounds(RIGGED_PAWN),
            model_bounds("models/chess/pawn.glb")
        );
        // A model with none.
        assert_eq!(model_skin("models/chess/pawn.glb"), None);
        assert!(model_animations("models/chess/pawn.glb").is_empty());
    }

    use super::*;

    #[test]
    fn the_systems_never_have_a_thread_for_every_core() {
        let options = threads().task_pool_options;
        assert_eq!(options.compute.max_threads, MOST_WORKERS);
        assert!(options.compute.min_threads <= MOST_WORKERS);
        // Those that read files are as many as they were.
        assert!((2..=8).contains(&options.io.max_threads));
        assert_eq!(options.io.min_threads, options.io.max_threads);
        // And those that compile shaders.
        assert_eq!(options.async_compute.max_threads, options.io.max_threads);
    }

    #[test]
    fn a_model_is_known_by_whether_it_has_a_second_set_of_coordinates() {
        assert!(!model_has_second_uvs("models/stone.glb"));
        assert!(model_has_second_uvs("models/chess/pawn.glb"));
        assert!(!model_has_second_uvs("models/not-there.glb"));
    }

    /// Every file under `assets/`, but the fonts (compiled in by `fonts.rs`) and the credits.
    fn on_disk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                if name != "fonts" {
                    on_disk(&path, root, out);
                }
            } else if name != "CREDITS.md" {
                out.push(name);
            }
        }
    }

    #[test]
    fn every_file_in_assets_is_compiled_in_and_no_other() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut found = Vec::new();
        on_disk(&root, &root, &mut found);
        found.sort();
        let mut listed: Vec<String> = FILES.iter().map(|(f, _)| f.to_string()).collect();
        listed.sort();
        assert_eq!(found, listed, "list each file of assets/ in FILES");
    }

    /// They are all kept in one folder by their names: of two called alike, one place would be drawn by the
    /// other's.
    #[test]
    fn no_two_shaders_are_called_alike() {
        fn read(dir: &Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    read(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    found.extend(text.lines().filter_map(|line| {
                        let (_, name) = line.split_once("SHADER: &str = \"shaders/")?;
                        Some(name.split('"').next()?.to_string())
                    }));
                }
            }
        }
        let mut found = Vec::new();
        read(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.len() > 50, "{found:?}");
        found.sort();
        let all = found.len();
        found.dedup();
        assert_eq!(found.len(), all, "two shaders of one name");
    }

    #[test]
    fn a_model_says_how_tall_it_is_and_what_its_parts_are() {
        // The stone is centred on its middle, 8.8 mm thick.
        let (low, high) = model_span("models/stone.glb").unwrap();
        assert!((low + 0.0044).abs() < 1e-5 && (high - 0.0044).abs() < 1e-5);
        assert_eq!(model_parts("models/stone.glb"), [""]);
        assert_eq!(model_parts("models/card.glb"), ["face", "back", "edge"]);
        assert_eq!(model_span("appearance/hex.toml"), None, "not a model");
        assert_eq!(model_span("models/nothing.glb"), None);
        assert!(model_parts("models/nothing.glb").is_empty());
        // A Tak flat stone: a square block, 18.6 mm across and 6.6 mm thick.
        let (low, high) = model_bounds("models/tak/flat.glb").unwrap();
        let size = high - low;
        assert!(
            (size.x - 0.0186).abs() < 2e-4 && (size.z - size.x).abs() < 1e-5,
            "{size}"
        );
        assert!((size.y - 0.0066).abs() < 2e-4, "{size}");
        assert_eq!(model_bounds("models/nothing.glb"), None);
        // Every model can be stood on the table.
        for (file, _) in FILES.iter().filter(|(f, _)| f.starts_with("models/")) {
            let (low, high) = model_span(file).unwrap_or_else(|| panic!("{file}"));
            assert!(high > low, "{file}");
        }
    }

    #[test]
    fn a_private_folder_beside_the_program_is_found() {
        let dir = std::env::temp_dir().join(format!("bingle-3d-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("bingle-3d");
        assert_eq!(private_beside(&exe), None, "no folder");
        std::fs::write(dir.join(PRIVATE_BESIDE), b"x").unwrap();
        assert_eq!(
            private_beside(&exe),
            None,
            "a file of that name is no folder"
        );
        std::fs::remove_file(dir.join(PRIVATE_BESIDE)).unwrap();
        std::fs::create_dir(dir.join(PRIVATE_BESIDE)).unwrap();
        assert_eq!(private_beside(&exe), Some(dir.join(PRIVATE_BESIDE)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_private_folder_adds_to_ours_and_never_replaces_them() {
        let dir = std::env::temp_dir().join(format!("bingle-3d-private-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["appearance", "models", ".git"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let write = |file: &str| std::fs::write(dir.join(file), b"x").unwrap();
        write("appearance/made-up.toml");
        write("models/made-up.glb");
        write("models/ring.glb"); // one of ours
        std::fs::create_dir_all(dir.join("downloads")).unwrap();
        write("downloads/x.glb"); // where fetched files are
        write(".git/config");
        write("README.md");
        let (files, problems) = read_private(&dir).unwrap();
        let names: Vec<&str> = files.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(names, ["appearance/made-up.toml", "models/made-up.glb"]);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("downloads/x.glb"));
        assert!(problems[1].starts_with("models/ring.glb"));
        assert!(read_private(&dir.join("not-there")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_fetched_is_found_by_its_name_and_kept_once() {
        let name = "downloads/test-once.toml";
        assert!(!exists(name));
        let (first, new) = add_downloaded(name, b"format = 1".to_vec());
        assert!(new);
        let (again, new) = add_downloaded(name, b"format = 1".to_vec());
        assert!(!new && std::ptr::eq(first, again));
        assert_eq!(text(name), Some("format = 1"));
        assert!(!all().any(|(f, _)| f == name), "not listed with ours");
    }

    #[test]
    fn a_digest_of_files_changes_with_a_name_a_byte_and_a_file_more() {
        let of = |files: &[(&str, &[u8])]| digest(files.iter().copied());
        let one = of(&[("a", b"1")]);
        assert_eq!(one, of(&[("a", b"1")]));
        for other in [
            of(&[]),
            of(&[("b", b"1")]),
            of(&[("a", b"2")]),
            of(&[("a", b"1"), ("b", b"")]),
        ] {
            assert_ne!(one, other);
        }
    }

    #[test]
    fn a_file_is_found_by_its_path() {
        assert!(exists("models/stone.glb"));
        assert!(!exists("models/nothing.glb"));
        assert!(text("appearance/hex.toml").unwrap().contains("games"));
        assert_eq!(path("models/stone.glb"), "embedded://models/stone.glb");
    }
}
