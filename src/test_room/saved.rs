//! The positions the player keeps, each a file of its own in the folder `positions` beside the
//! client's settings: what the server gave of it, whole, with its name and its game's. No Bevy in it.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chat::clean;
use crate::net::RoomStart;

/// The form of the files: one of another number is not read.
const FORMAT: u32 = 1;
/// No position is near this long.
const MOST_BYTES: u64 = 8 * 1024 * 1024;
/// The longest name shown, in characters.
const MOST_NAME: usize = 60;

/// A position kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub format: u32,
    pub name: String,
    /// The game it is of, with the setup in its id, and what that is called.
    pub game_def_id: String,
    #[serde(default)]
    pub game_name: String,
    /// The seat whose turn it is.
    pub seat: u32,
    /// As the server gave it: nothing here reads it.
    pub position: serde_json::Value,
}

impl Kept {
    pub fn new(name: &str, game: (&str, &str), seat: u32, position: serde_json::Value) -> Kept {
        Kept {
            format: FORMAT,
            name: clean(name.trim(), MOST_NAME),
            game_def_id: game.0.to_string(),
            game_name: game.1.to_string(),
            seat,
            position,
        }
    }

    /// What a test room opens with to show it.
    pub fn start(&self) -> RoomStart {
        RoomStart {
            game_def_id: self.game_def_id.clone(),
            options: None,
            position: Some(self.position.clone()),
            seat: Some(self.seat),
        }
    }
}

/// Where they are kept: none where the client keeps nothing.
pub fn folder() -> Option<PathBuf> {
    Some(crate::config::Store::default_dir()?.join("positions"))
}

/// Reads one, which may be somebody else's: what is shown of it is cleaned first.
pub fn read(path: &Path) -> io::Result<Kept> {
    let mut text = String::new();
    fs::File::open(path)?
        .take(MOST_BYTES)
        .read_to_string(&mut text)?;
    let mut kept: Kept = serde_json::from_str(&text)?;
    if kept.format != FORMAT {
        let why = format!("it is of format {}, not {FORMAT}", kept.format);
        return Err(io::Error::new(io::ErrorKind::InvalidData, why));
    }
    kept.name = clean(kept.name.trim(), MOST_NAME);
    kept.game_name = clean(kept.game_name.trim(), MOST_NAME);
    Ok(kept)
}

/// Every one in the folder, by game and by name. A file that is none is left out, and stays.
pub fn all(folder: &Path) -> Vec<(PathBuf, Kept)> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out: Vec<(PathBuf, Kept)> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| {
            let kept = read(&p).ok()?;
            Some((p, kept))
        })
        .collect();
    let by = |k: &Kept| (k.game_name.to_lowercase(), k.name.to_lowercase());
    out.sort_by(|(p, a), (q, b)| (by(a), p).cmp(&(by(b), q)));
    out
}

/// Keeps one, in place of the one of the same name of the same game, and says in which file.
pub fn save(folder: &Path, kept: &Kept) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let path = file_for(folder, kept);
    let text = serde_json::to_string(kept)?;
    // Written whole beside it first: one that is there already is not lost half way.
    let part = path.with_extension("part");
    fs::write(&part, text)?;
    fs::rename(&part, &path)?;
    Ok(path)
}

/// The file it goes in: a name any system takes, and no other position's.
fn file_for(folder: &Path, kept: &Kept) -> PathBuf {
    let mut slug: String = kept
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(60)
        .collect::<String>()
        .to_lowercase();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    (1..)
        .map(|n| {
            let nth = if n == 1 {
                String::new()
            } else {
                format!("-{n}")
            };
            // `position` first: some systems keep names such as `con` for themselves.
            let file = if slug.is_empty() {
                format!("position{nth}.json")
            } else {
                format!("position-{slug}{nth}.json")
            };
            folder.join(file)
        })
        .find(|path| {
            !path.exists()
                || read(path).is_ok_and(|there| {
                    there.name == kept.name && there.game_def_id == kept.game_def_id
                })
        })
        .expect("a file nothing is in")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bingle-3d-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn kept(name: &str, game: &str, n: u32) -> Kept {
        Kept::new(name, (game, "Mills"), 2, json!({ "n": n }))
    }

    #[test]
    fn a_position_is_kept_and_read_again() {
        let dir = dir("positions");
        assert!(all(&dir).is_empty(), "no folder yet");
        let first = kept(" The ford: held! ", "mills~big", 1);
        let path = save(&dir, &first).unwrap();
        assert_eq!(path.file_name().unwrap(), "position-the-ford-held.json");
        assert_eq!(read(&path).unwrap(), first);
        assert_eq!(first.start().seat, Some(2));

        // Kept again under its name, it is in the same file; another that would be is not.
        let again = kept("The ford: held!", "mills~big", 2);
        assert_eq!(save(&dir, &again).unwrap(), path);
        let other = save(&dir, &kept("The ford, held", "mills~big", 3)).unwrap();
        assert_ne!(other, path);
        let of_another = save(&dir, &kept("The ford: held!", "mills", 4)).unwrap();
        assert!(of_another != path && of_another != other);
        let unnamed = save(&dir, &kept("渡", "mills", 5)).unwrap();
        assert_eq!(unnamed.file_name().unwrap(), "position.json");

        // What is no position is left out, and left there.
        fs::write(dir.join("notes.json"), "{}").unwrap();
        fs::write(
            dir.join("later.json"),
            serde_json::to_string(&Kept {
                format: 9,
                ..again.clone()
            })
            .unwrap(),
        )
        .unwrap();
        let names: Vec<String> = all(&dir).into_iter().map(|(_, k)| k.name).collect();
        assert_eq!(names.len(), 4);
        assert!(dir.join("notes.json").exists());

        // Somebody else's, whose name is not one to show as it is.
        let long = format!("A\u{202e}\nford{}", "d".repeat(200));
        let theirs = Kept {
            name: long,
            ..again
        };
        let text = serde_json::to_string(&theirs).unwrap();
        fs::write(dir.join("theirs.json"), text).unwrap();
        let name = read(&dir.join("theirs.json")).unwrap().name;
        assert!(
            name.starts_with("Aford") && name.len() == MOST_NAME,
            "{name}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
