//! The games' pictures kept between starts (#198): what makes a kept picture right, its file, and
//! the folder they are in. `card_pictures.rs` draws the pictures, and shows the kept ones.
//!
//! - **The key** (`Facts::key`) is all a picture depends on that is known before its game's
//!   definition is asked for: the server, the game and its version, this program, the graphics
//!   card and its driver, the board's wood, the place, and the game's look with its files. It is
//!   the file's name, so a changed one is a miss, never a wrong picture.
//! - **The sample** the server sends is known only once the definition is asked for, so its digest
//!   is in the file (`sample_of`): the picture is shown at once, and drawn again when the
//!   definition that comes is another.
//! - **The file** is a header (what it is, the sample's digest, and a digest of the key, the sample
//!   and the picture) and a PNG. It is data, not trusted: one that is damaged, cut short, too large
//!   or not a picture of the right size is deleted, before anything is decoded.
//! - **The folder** is `<cache>/pictures`, each file written beside its place and moved there whole,
//!   with a cap: what was used longest ago goes first. Several clients may use it at once.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageFormat, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::card_pictures::PIXELS;
use crate::downloads::cache::{Cache, DIR_VAR, drop_oldest, read_at_most, sha256, touch};
use crate::downloads::check;
use crate::net::api::GameInfo;

/// How many bytes of pictures are kept: some four galleries.
pub const CAP: u64 = 64 << 20;
/// The most bytes a picture's file may have; one is about a quarter of this.
const LIMIT: u64 = 1 << 20;
/// What every file starts with. Another format says another number.
const MAGIC: &[u8] = b"bingle-3d picture 1\n";
/// A SHA-256 in hex, and the line's end.
const LINE: usize = 65;
/// How old a file still being written must be to be what a client that quit left behind.
const ABANDONED: Duration = Duration::from_secs(60 * 60);

/// What a picture depends on that is known before its game's definition is asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    /// The server, as its origin (`https://host:port`), and the game there.
    pub origin: String,
    pub game: String,
    pub version: String,
    /// This program (`build`).
    pub build: String,
    /// The graphics card, its driver and what is spoken to it: a picture drawn in software is
    /// not a card's.
    pub gpu: String,
    pub wood: &'static str,
    /// The environment it is lit as, and the game's look, as they were loaded. A look a server
    /// offered names its files by their hashes.
    pub environment: String,
    pub look: String,
    /// Whether the look is the private folder's, whose files it names by paths alone.
    pub private: bool,
}

impl Facts {
    /// The kept picture's name: a digest of everything here. `private` gives a digest of the
    /// private folder's files, and is asked only for a look of that folder.
    pub fn key(&self, private: impl FnOnce() -> String) -> String {
        let files = self.private.then(private);
        // As Rust writes it, every text is quoted, so no two sets of facts read the same.
        sha256(format!("{self:?} {files:?}").as_bytes())
    }
}

/// A digest of what the client reads of a game's definition, the sample included: never of the
/// server's answer, of which parts the client does not read change from one to the next.
pub fn sample_of(info: &GameInfo) -> String {
    sha256(format!("{info:?}").as_bytes())
}

/// This program, so that a build of other code has pictures of its own: its version, and its
/// file's length and time, since every build from source says the same version. None when the
/// file cannot be read. Asked as the program starts, before an update may replace it.
pub fn build() -> Option<String> {
    let file = fs::metadata(std::env::current_exe().ok()?).ok()?;
    let when = file
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?;
    Some(format!(
        "{} {} {}",
        crate::version::SHOWN,
        file.len(),
        when.as_nanos()
    ))
}

/// Whether `BINGLE3D_CACHE_DIR` names the cache's folder.
pub fn folder_named() -> bool {
    std::env::var_os(DIR_VAR).is_some_and(|v| !v.is_empty())
}

/// Where the pictures are kept.
#[derive(Debug, Clone)]
pub struct Folder {
    dir: PathBuf,
    cap: u64,
}

impl Folder {
    /// The client's: `pictures` in its cache folder. A run a script limits keeps none, unless
    /// `BINGLE3D_CACHE_DIR` names its folder: the player's pictures are not a script's to change.
    pub fn of_run(scripted: bool, named: bool) -> Option<Self> {
        (!scripted || named).then(|| Folder::new(Cache::default_dir().join("pictures"), CAP))
    }

    pub fn new(dir: PathBuf, cap: u64) -> Self {
        Folder { dir, cap }
    }

    /// The picture kept under this key, if it is whole and of the right size, and the digest of
    /// the sample it was drawn from. It counts as used now. One that is not is deleted.
    pub fn read(&self, key: &str) -> Option<(String, Image)> {
        let path = self.dir.join(key);
        // Only a file: a pipe of that name would be waited on for ever.
        if !fs::metadata(&path).ok()?.is_file() {
            return None;
        }
        let picture = match read_at_most(&path, LIMIT) {
            Ok(bytes) => unpack(key, &bytes),
            // Gone meanwhile: another client's cap.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => Err(e.to_string()),
        };
        match picture {
            Ok(picture) => {
                touch(&path);
                Some(picture)
            }
            Err(e) => {
                debug!("a kept picture is thrown away: {e}");
                let _ = fs::remove_file(&path);
                None
            }
        }
    }

    /// Keeps a picture (its pixels, as red, green, blue and alpha), whole or not at all, and drops
    /// what was used longest ago if there are now too many.
    pub fn write(&self, key: &str, sample: &str, pixels: Vec<u8>) -> Result<(), String> {
        let bytes = pack(key, sample, pixels)?;
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        static NTH: AtomicU64 = AtomicU64::new(0);
        // A name of its own: another client, or another server's game, may be writing too.
        let part = self.dir.join(format!(
            "{key}.{}-{}.part",
            std::process::id(),
            NTH.fetch_add(1, Ordering::Relaxed)
        ));
        let written = File::create(&part)
            .and_then(|mut f| f.write_all(&bytes))
            .and_then(|()| fs::rename(&part, self.dir.join(key)));
        if let Err(e) = written {
            let _ = fs::remove_file(&part);
            return Err(e.to_string());
        }
        self.trim();
        Ok(())
    }

    /// Drops what was used longest ago until what is kept is within the cap, and what a client
    /// that quit left half written.
    fn trim(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut kept = Vec::new();
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(when) = meta.modified() else { continue };
            if !meta.is_file() {
                continue;
            }
            if entry.path().extension().is_some_and(|e| e == "part") {
                if when.elapsed().is_ok_and(|age| age > ABANDONED) {
                    let _ = fs::remove_file(entry.path());
                }
            } else {
                kept.push((when, meta.len(), entry.path()));
            }
        }
        drop_oldest(kept, 0, self.cap);
    }

    #[cfg(test)]
    pub fn path(&self, key: &str) -> PathBuf {
        self.dir.join(key)
    }
}

/// A digest over all a file says, so that none of it is believed once any of it is changed, nor a
/// file under another's name.
fn seal(key: &str, sample: &str, png: &[u8]) -> String {
    sha256(&[key.as_bytes(), sample.as_bytes(), png].concat())
}

/// A picture's file.
fn pack(key: &str, sample: &str, pixels: Vec<u8>) -> Result<Vec<u8>, String> {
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
    let png = png.into_inner();
    let seal = seal(key, sample, &png);
    let out = [MAGIC, format!("{sample}\n{seal}\n").as_bytes(), &png].concat();
    if out.len() as u64 > LIMIT {
        return Err(format!("{} bytes", out.len()));
    }
    Ok(out)
}

/// What a picture's file holds: the sample's digest and the picture, checked before it is decoded.
fn unpack(key: &str, bytes: &[u8]) -> Result<(String, Image), String> {
    let header = MAGIC.len() + 2 * LINE;
    if bytes.len() < header || !bytes.starts_with(MAGIC) {
        return Err("not a kept picture".into());
    }
    let line = |n: usize| {
        let from = MAGIC.len() + n * LINE;
        std::str::from_utf8(&bytes[from..from + LINE - 1]).map_err(|_| "not a kept picture")
    };
    let (sample, sealed, png) = (line(0)?, line(1)?, &bytes[header..]);
    if seal(key, sample, png) != sealed {
        return Err("not what was written".into());
    }
    if check::png_size(png) != Some((PIXELS, PIXELS)) {
        return Err("not a picture of the right size".into());
    }
    let image = Image::from_buffer(
        png,
        ImageType::Format(ImageFormat::Png),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::RENDER_WORLD,
    )
    .map_err(|e| e.to_string())?;
    Ok((sample.to_string(), image))
}

/// The rows of a picture read back from the graphics card, without what pads each to the length
/// the card copies by. None if they are not a picture of the right size.
pub fn rows(read: &[u8]) -> Option<Vec<u8>> {
    let (height, row) = (PIXELS as usize, PIXELS as usize * 4);
    let stride = read.len() / height;
    (stride >= row && stride * height == read.len()).then(|| {
        read.chunks_exact(stride)
            .flat_map(|r| &r[..row])
            .copied()
            .collect()
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::Path;

    use super::*;

    pub(crate) fn scratch(name: &str) -> Folder {
        let dir =
            std::env::temp_dir().join(format!("bingle-3d-pictures-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Folder::new(dir, CAP)
    }

    /// A picture's pixels, of one shade.
    pub(crate) fn pixels(shade: u8) -> Vec<u8> {
        [shade, 10, 20, 255].repeat((PIXELS * PIXELS) as usize)
    }

    fn facts() -> Facts {
        Facts {
            origin: "https://a:443".into(),
            game: "g".into(),
            version: "1.0.0".into(),
            build: "b".into(),
            gpu: "card".into(),
            wood: "teak",
            environment: "room".into(),
            look: "look".into(),
            private: false,
        }
    }

    fn key(n: u8) -> String {
        sha256(&[n])
    }

    fn files(folder: &Folder) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(&folder.dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    fn age(path: &Path, seconds: u64) {
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(seconds))
            .unwrap();
    }

    #[test]
    fn the_key_changes_with_everything_a_picture_depends_on() {
        let none = || unreachable!("no private look");
        let same = facts().key(none);
        assert_eq!(facts().key(none), same);
        let changes: [fn(&mut Facts); 8] = [
            |f| f.origin = "https://b:443".into(),
            |f| f.game = "h".into(),
            |f| f.version = "1.0.1".into(),
            |f| f.build = "c".into(),
            |f| f.gpu = "software".into(),
            |f| f.wood = "cherry",
            |f| f.environment = "garden".into(),
            |f| f.look = "other".into(),
        ];
        let mut keys = vec![same];
        for change in changes {
            let mut f = facts();
            change(&mut f);
            keys.push(f.key(none));
        }
        // A look of the private folder: its files too.
        let mut f = facts();
        f.private = true;
        keys.push(f.key(|| "files".into()));
        keys.push(f.key(|| "files changed".into()));
        let n = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), n, "each is a key of its own");
    }

    #[test]
    fn the_samples_digest_is_of_what_the_client_reads() {
        let info = |json: serde_json::Value| -> GameInfo { serde_json::from_value(json).unwrap() };
        let a = info(
            serde_json::json!({ "id": "x", "name": "X", "board": { "kind": "grid" },
            "start": { "cells": { "a1": [{ "piece": "p", "color": "c" }] } },
            "notation_help": ["Example of a legal first move: 'a'"] }),
        );
        let mut b = info(
            serde_json::json!({ "id": "x", "name": "X", "board": { "kind": "grid" },
            "start": { "cells": { "a1": [{ "piece": "p", "color": "c" }] } },
            "notation_help": ["Example of a legal first move: 'b'"] }),
        );
        assert_eq!(sample_of(&a), sample_of(&b), "a note is not drawn");
        b.sample_view = Some(serde_json::json!({ "table": [] }));
        assert_ne!(sample_of(&a), sample_of(&b));
        b.sample_view = None;
        b.start = None;
        assert_ne!(sample_of(&a), sample_of(&b));
    }

    #[test]
    fn a_picture_is_read_as_it_was_written() {
        let folder = scratch("round");
        assert!(folder.read(&key(1)).is_none());
        let mut drawn = pixels(7);
        drawn[0] = 200;
        folder.write(&key(1), &key(9), drawn.clone()).unwrap();
        let (sample, image) = folder.read(&key(1)).unwrap();
        assert_eq!(sample, key(9));
        assert_eq!(
            image.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb
        );
        assert_eq!(image.data, Some(drawn));
        assert_eq!(files(&folder), [key(1)], "nothing is left beside it");
        // Pixels that are no picture are not kept.
        assert!(folder.write(&key(2), &key(9), vec![0; 12]).is_err());
        assert_eq!(files(&folder), [key(1)]);
    }

    #[test]
    fn what_is_not_the_file_written_is_thrown_away() {
        let folder = scratch("damage");
        folder.write(&key(1), &key(9), pixels(1)).unwrap();
        let good = fs::read(folder.path(&key(1))).unwrap();
        let changed = |at: usize| {
            let mut bytes = good.clone();
            bytes[at] ^= 1;
            bytes
        };
        // A whole file, sealed, of something that is not a picture of the right size.
        let sealed = |png: &[u8]| {
            let head = format!("{}\n{}\n", key(9), seal(&key(1), &key(9), png));
            [MAGIC, head.as_bytes(), png].concat()
        };
        let small = {
            let mut png = good[MAGIC.len() + 2 * LINE..].to_vec();
            png[19] ^= 1; // the width
            png
        };
        let cut = &good[MAGIC.len() + 2 * LINE..][..500];
        let mut large = good.clone();
        large.resize(LIMIT as usize + 1, 0);
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", vec![]),
            ("another file", b"hello".to_vec()),
            ("another format", changed(MAGIC.len() - 2)),
            ("its sample changed", changed(MAGIC.len())),
            ("its seal changed", changed(MAGIC.len() + LINE)),
            ("not text", {
                let mut bytes = good.clone();
                bytes[MAGIC.len() + 3] = 0xff;
                bytes
            }),
            ("its picture changed", changed(good.len() - 40)),
            ("cut in its header", good[..MAGIC.len() + 10].to_vec()),
            (
                "cut after its header",
                good[..MAGIC.len() + 2 * LINE].to_vec(),
            ),
            ("cut short", good[..good.len() - 1].to_vec()),
            ("too large", large),
            ("another size", sealed(&small)),
            ("a picture that does not decode", sealed(cut)),
        ];
        for (what, bytes) in cases {
            fs::write(folder.path(&key(1)), bytes).unwrap();
            assert!(folder.read(&key(1)).is_none(), "{what}");
            assert!(!folder.path(&key(1)).exists(), "{what} is deleted");
        }
        // One kept under another key is not this key's.
        fs::write(folder.path(&key(2)), &good).unwrap();
        assert!(folder.read(&key(2)).is_none());
        // A folder of that name is left alone.
        fs::create_dir(folder.path(&key(3))).unwrap();
        assert!(folder.read(&key(3)).is_none());
        // And it is written again over what was there.
        fs::write(folder.path(&key(1)), b"hello").unwrap();
        folder.write(&key(1), &key(9), pixels(1)).unwrap();
        assert!(folder.read(&key(1)).is_some());
    }

    #[test]
    fn a_picture_that_cannot_be_written_leaves_nothing() {
        let folder = scratch("fails");
        fs::create_dir_all(folder.path(&key(1)).join("in the way")).unwrap();
        assert!(folder.write(&key(1), &key(9), pixels(1)).is_err());
        assert_eq!(files(&folder), [key(1)], "no part is left");
        // A file where the folder should be.
        let inside = Folder::new(folder.dir.join("file"), CAP);
        fs::write(&inside.dir, b"").unwrap();
        assert!(inside.write(&key(1), &key(9), pixels(1)).is_err());
        assert!(inside.read(&key(1)).is_none());
    }

    #[test]
    fn past_the_cap_what_was_used_longest_ago_goes() {
        let mut folder = scratch("cap");
        for (n, old) in [(1, 300), (2, 200), (3, 100)] {
            folder.write(&key(n), &key(9), pixels(1)).unwrap();
            age(&folder.path(&key(n)), old);
        }
        let one = fs::metadata(folder.path(&key(1))).unwrap().len();
        // Being shown is being used.
        assert!(folder.read(&key(1)).is_some());
        // Half written: one a client is at, and one it left long ago.
        let (at_work, left) = (folder.dir.join("a.part"), folder.dir.join("b.part"));
        fs::write(&at_work, b"x").unwrap();
        fs::write(&left, b"x").unwrap();
        age(&left, 2 * ABANDONED.as_secs());
        folder.cap = one * 3 + one / 2;
        folder.write(&key(4), &key(9), pixels(1)).unwrap();
        let mut want = vec![key(1), key(3), key(4), "a.part".into()];
        want.sort();
        assert_eq!(files(&folder), want);
    }

    #[test]
    fn two_clients_may_use_one_folder_at_once() {
        let folder = scratch("two");
        let clients: Vec<_> = (0..4)
            .map(|shade| {
                let folder = folder.clone();
                std::thread::spawn(move || {
                    for _ in 0..8 {
                        // One may find its file held by another for a moment (on Windows).
                        let _ = folder.write(&key(1), &key(9), pixels(shade));
                        if let Some((_, image)) = folder.read(&key(1)) {
                            let data = image.data.unwrap();
                            assert_eq!(data, pixels(data[0]), "whole, whoever wrote it");
                        }
                    }
                })
            })
            .collect();
        for client in clients {
            client.join().unwrap();
        }
        assert!(
            files(&folder).iter().all(|f| *f == key(1)),
            "no part is left"
        );
        folder.write(&key(1), &key(9), pixels(5)).unwrap();
        assert!(folder.read(&key(1)).is_some());
    }

    #[test]
    fn a_scripted_run_leaves_the_players_pictures_alone() {
        assert!(Folder::of_run(false, false).is_some());
        assert!(Folder::of_run(false, true).is_some());
        assert!(Folder::of_run(true, true).is_some(), "a folder of its own");
        assert!(Folder::of_run(true, false).is_none());
    }

    #[test]
    fn a_row_read_back_loses_its_padding() {
        let (row, stride) = (PIXELS as usize * 4, 1792);
        let mut read = vec![9; stride * PIXELS as usize];
        for r in read.chunks_exact_mut(stride) {
            r[row..].fill(0);
        }
        assert_eq!(rows(&read), Some(vec![9; row * PIXELS as usize]));
        assert_eq!(rows(&read[..100]), None);
        assert_eq!(rows(&read[1..]), None);
        assert_eq!(rows(&[]), None);
    }

    #[test]
    fn this_program_is_told_from_another_build() {
        let build = build().expect("the test's own file");
        assert!(build.starts_with(crate::version::SHOWN));
        assert!(build.len() > crate::version::SHOWN.len() + 4);
    }
}
