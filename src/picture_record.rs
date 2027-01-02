//! What the pictures on the games' cards were drawn from, so that one which no longer shows its game is
//! found. The pictures are files made ahead of time (`assets-src/card_pictures.py`, which runs this client with
//! `--card-pictures`), and nothing about a PNG says whether the models in it are still the client's.
//!
//! - **The digest** of a game's look ([`digests`]) is of what of it a picture can show: its text but the parts
//!   that are never in one ([`UNSEEN`]), the bytes of every file those name, the files every picture is drawn with
//!   ([`SHARED`]), and how this client draws one (`card_pictures::DRAWN`).
//! - **The record** ([`Record`], `assets-src/card_pictures.json`) has each game's as its picture was made, or
//!   nothing for a game there was nothing to draw of: no server has it, or it sends no position.
//! - **A test** compares the two, and says to run the script. It cannot see a position the server changed.
//!
//! The private folder's looks are compared the same way, with the record [`RECORD_VAR`] names.

use std::collections::BTreeMap;

use crate::card_pictures::DRAWN;
use crate::downloads::cache::sha256;

/// Each game's digest as its picture was drawn, or none for one there was nothing to draw of.
pub type Record = BTreeMap<String, Option<String>>;

/// The parts of a look that are in no picture: what is heard, what is drawn beside the table or over it, and what
/// only happens while a game is played.
const UNSEEN: &[&str] = &[
    "format",
    "games",
    "sounds",
    "waiting",
    "dazed",
    "rite",
    "scourge",
    "aimed",
    "dealing",
    "wheels",
    "action_tray",
    "action_panel",
    "banner",
    "status",
    "battle",
    "panel",
    "play",
    "environment",
];

/// What any picture may be drawn with though no look names it: files, or folders of them.
const SHARED: &[&str] = &[
    "environment/room_",
    "environments/room.toml",
    "models/stone.glb",
    "textures/engraving/",
    "textures/wood/",
];
/// And what a table of cards is.
const CARDS: &[&str] = &["models/card.glb", "textures/cards/"];

/// The digest of the look of each game these files have one for (`appearance/…`, and all that those name).
pub fn digests<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> BTreeMap<String, String> {
    let files: BTreeMap<&str, &[u8]> = files.collect();
    let mut hashes = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (name, bytes) in &files {
        let Some(look) = (name.starts_with("appearance/"))
            .then(|| std::str::from_utf8(bytes).ok()?.parse::<toml::Table>().ok())
            .flatten()
        else {
            continue;
        };
        let games = look.get("games").and_then(|g| g.as_array()).cloned();
        let digest = digest(look, &files, &mut hashes);
        for game in games.into_iter().flatten() {
            if let Some(game) = game.as_str() {
                out.insert(game.to_string(), digest.clone());
            }
        }
    }
    out
}

fn digest<'a>(
    mut look: toml::Table,
    files: &BTreeMap<&'a str, &[u8]>,
    hashes: &mut BTreeMap<&'a str, String>,
) -> String {
    for part in UNSEEN {
        look.remove(*part);
    }
    if let Some(card) = look.get_mut("card").and_then(|c| c.as_table_mut()) {
        card.remove("pictures");
    }
    // What strikes an area as it burns away: a picture has it as it is once that is over.
    let board = look.get_mut("board").and_then(|b| b.as_table_mut());
    for pit in board.into_iter().flat_map(pits) {
        pit.remove("strike");
    }
    look.retain(|_, part| part.as_table().is_none_or(|t| !t.is_empty()));
    let mut named = Vec::new();
    let look = toml::Value::Table(look);
    texts(&look, &mut named);
    let cards = look.get("cards").is_some() || look.get("pieces").is_none();
    let shared = SHARED.iter().chain(CARDS.iter().filter(|_| cards));
    let shared = shared.flat_map(|start| files.keys().filter(move |f| f.starts_with(start)));
    let mut used: Vec<&str> = (named.iter().filter_map(|n| files.get_key_value(n.as_str())))
        .map(|(f, _)| *f)
        .chain(shared.copied())
        .collect();
    used.sort_unstable();
    used.dedup();
    let used: Vec<String> = (used.iter())
        .map(|f| {
            let hash = hashes.entry(f).or_insert_with(|| hash(files[f]));
            format!("{f} {hash}")
        })
        .collect();
    // As JSON, whose form no later version of a crate changes.
    let look = serde_json::to_string(&look).unwrap_or_default();
    sha256(format!("{DRAWN}\n{look}\n{}", used.join("\n")).as_bytes())
}

/// What a look says of areas that burn away, of each way its board may be laid.
fn pits(board: &mut toml::Table) -> Vec<&mut toml::Table> {
    fn of(board: &mut toml::Value) -> Option<&mut toml::Table> {
        board.get_mut("areas")?.get_mut("pit")?.as_table_mut()
    }
    let mut out = Vec::new();
    for (key, said) in board.iter_mut() {
        out.extend(match key.as_str() {
            "areas" => said.get_mut("pit").and_then(|p| p.as_table_mut()),
            "other" => of(said),
            _ => None,
        });
    }
    out
}

/// A file's hash, the same whichever way a checkout ends the lines of a text: Git on Windows gives them another end.
fn hash(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => sha256(text.replace("\r\n", "\n").as_bytes()),
        Err(_) => sha256(bytes),
    }
}

/// Every text in this value, among which are the files it names.
fn texts(value: &toml::Value, out: &mut Vec<String>) {
    match value {
        toml::Value::String(text) => out.push(text.clone()),
        toml::Value::Array(all) => all.iter().for_each(|v| texts(v, out)),
        toml::Value::Table(all) => all.iter().for_each(|(_, v)| texts(v, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
    use bevy::prelude::*;
    use bevy::render::render_resource::TextureFormat;

    use super::*;
    use crate::appearance::Appearances;
    use crate::assets;
    use crate::card_pictures::PIXELS;

    /// The record of the private folder's pictures.
    const RECORD_VAR: &str = "BINGLE3D_PICTURES_RECORD";

    /// What is wrong with the pictures of the games these looks are for: a game without one, and one whose look
    /// has changed since.
    fn stale(
        looks: &Appearances,
        now: &BTreeMap<String, String>,
        record: &Record,
        private: bool,
    ) -> Vec<String> {
        let games = (looks.0.iter().filter(|l| l.private == private)).flat_map(|l| &l.games);
        games
            .filter_map(|game| match record.get(game) {
                None => Some(format!("{game}: no picture was made")),
                Some(None) => None,
                Some(Some(_)) if looks.card_picture(game).is_none() => {
                    Some(format!("{game}: its look names no picture"))
                }
                Some(was) if was.as_ref() != now.get(game) => {
                    Some(format!("{game}: its look has changed since"))
                }
                Some(_) => None,
            })
            .collect()
    }

    fn read(path: &Path) -> Record {
        let text = std::fs::read_to_string(path);
        serde_json::from_str(&text.unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
    }

    const RUN: &str = "run assets-src/card_pictures.py (assets-src/README.md)";

    #[test]
    fn every_look_has_the_picture_of_each_of_its_games_as_it_is_drawn_now() {
        let record = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets-src/card_pictures.json");
        let now = digests(assets::FILES.iter().copied());
        let stale = stale(&Appearances::built_in(), &now, &read(&record), false);
        assert!(stale.is_empty(), "{RUN}:\n{}", stale.join("\n"));
    }

    /// They are of 256 colors, which Bevy is to read as it does any other picture, and as large as a card's.
    #[test]
    fn every_picture_is_read_and_as_large_as_it_is_drawn() {
        let files = (assets::FILES.iter()).filter(|(name, _)| name.starts_with("pictures/cards/"));
        let mut read = 0;
        for (name, bytes) in files {
            let image = Image::from_buffer(
                bytes,
                ImageType::Extension("png"),
                CompressedImageFormats::NONE,
                true,
                ImageSampler::Default,
                RenderAssetUsages::default(),
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(image.size(), UVec2::splat(PIXELS), "{name}");
            let format = image.texture_descriptor.format;
            assert_eq!(format, TextureFormat::Rgba8UnormSrgb, "{name}");
            // Where nothing stands is the backdrop, a dark grey, whichever game it is.
            let corner = &image.data.as_ref().unwrap()[..4];
            let dark = corner[..3].iter().all(|c| (20..80).contains(c));
            assert!(dark && corner[3] == 255, "{name}: {corner:?}");
            read += 1;
        }
        assert!(read > 0);
    }

    /// The private overlay's, when both variables name them.
    #[test]
    fn so_has_every_look_of_the_private_folder() {
        let named = |var: &str| std::env::var_os(var).filter(|dir| !dir.is_empty());
        let (Some(folder), Some(record)) = (named(assets::PRIVATE_DIR_VAR), named(RECORD_VAR))
        else {
            return;
        };
        let (files, problems) = assets::read_private(Path::new(&folder)).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        assets::use_private(files);
        let (looks, now) = (Appearances::all(), digests(assets::all()));
        let stale = stale(&looks, &now, &read(Path::new(&record)), true);
        assert!(stale.is_empty(), "{RUN}:\n{}", stale.join("\n"));
    }

    const LOOK: &str = "games = [\"g\", \"h\"]\n[pieces.a]\nmodel = \"models/a.glb\"\n";

    fn of(look: &str, model: &[u8]) -> String {
        let files = [
            ("appearance/g.toml", look.as_bytes()),
            ("models/a.glb", model),
            ("models/b.glb", b"nobody's".as_slice()),
        ];
        let digests = digests(files.into_iter());
        assert_eq!(digests["g"], digests["h"]);
        digests["g"].clone()
    }

    #[test]
    fn a_digest_changes_with_what_a_picture_shows() {
        let was = of(LOOK, b"a model");
        assert_ne!(of(LOOK, b"another model"), was);
        assert_ne!(of(&format!("{LOOK}size = 1.5\n"), b"a model"), was);
        let pieces = format!("{LOOK}[card]\nframe = \"pieces\"\n");
        assert_ne!(of(&pieces, b"a model"), was);
    }

    #[test]
    fn and_not_with_what_none_does() {
        let was = of(LOOK, b"a model");
        for more in [
            "# a comment\n",
            "[sounds]\nplace = \"sounds/a.ogg\"\n",
            "[card.pictures]\ng = \"pictures/cards/g.png\"\n",
            "[status]\nface = \"serif\"\n",
        ] {
            assert_eq!(of(&format!("{LOOK}{more}"), b"a model"), was, "{more}");
        }
        // Nor with what strikes an area before it burns away, which is over by then.
        for root in ["board", "board.other"] {
            let burnt = format!("{LOOK}[{root}.areas.pit]\nbadge = \"burnt\"\n");
            let struck =
                format!("{burnt}[{root}.areas.pit.strike.sounds]\nfalls = \"sounds/a.ogg\"\n");
            assert_ne!(of(&burnt, b"a model"), was);
            assert_eq!(of(&struck, b"a model"), of(&burnt, b"a model"), "{root}");
        }
        // The line ends Git gives a text on Windows: a look's, or a file's it names.
        assert_eq!(of(&LOOK.replace('\n', "\r\n"), b"a model"), was);
        assert_eq!(of(LOOK, b"a\r\ntext"), of(LOOK, b"a\ntext"));
        assert_ne!(of(LOOK, b"\xff\r\n"), of(LOOK, b"\xff\n"));
    }

    #[test]
    fn a_game_with_no_picture_or_an_old_one_is_told() {
        let look = |text: &str| crate::appearance::Appearance::parse(text).unwrap();
        let looks = Appearances(vec![look(
            "games = [\"new\", \"none\", \"bare\", \"old\", \"good\"]\n\
             [card.pictures]\nold = \"pictures/o.png\"\ngood = \"pictures/g.png\"",
        )]);
        let now = ["new", "none", "bare", "old", "good"].map(|g| (g.to_string(), "now".into()));
        let said = |s: &str| Some(s.to_string());
        let record = Record::from([
            ("none".into(), None),
            ("bare".into(), said("now")),
            ("old".into(), said("then")),
            ("good".into(), said("now")),
        ]);
        assert_eq!(
            stale(&looks, &BTreeMap::from(now), &record, false),
            [
                "new: no picture was made",
                "bare: its look names no picture",
                "old: its look has changed since"
            ]
        );
    }
}
