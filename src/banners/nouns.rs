//! What a line of the game's words names: the seats, the pieces and whose they are, the places,
//! and what the look has a picture for. A banner in a look's art writes each in bold, a seat and
//! what is a seat's in that seat's paint (`art.rs`).
//!
//! **No word of any game's is the client's own.** Every one is something the server or the look
//! already names: a seat's label, a kind of piece's label, a position's name, the entries of the
//! game's codex (`codex.rs`: a faction's pieces, its books and abilities, the kinds of piece), and
//! the words the look gives a picture (`BannerArt::marks`).
//!
//! **Whose a piece is.** One that a single seat's folio of the codex has is that seat's, wherever
//! a line names it. One that several have, or none, is whose the line says: the seat named after
//! it ("a stone of South's"), else the last one named before it ("South's stone", "takes a South
//! stone"), else the seat whose move the line tells of. It is a guess at a sentence, so it only
//! ever chooses a paint: the words are the game's, untouched.
//!
//! Nothing here has Bevy systems in it.

use crate::codex::{Codex, Is};
use crate::net::api::{GameInfo, Position};

/// The fewest letters a word has to be looked for: a position called `a1` or a piece called `X`
/// is no noun of a sentence.
const FEWEST: usize = 3;

/// What a word names.
#[derive(Debug, Clone, PartialEq)]
pub enum Names {
    /// A seat.
    Seat(u32),
    /// Something that is this seat's alone: a piece of its own, a book of its.
    Of(u32),
    /// Something that may be anybody's: whose, the line says.
    Shared,
    /// A place on the board.
    Place,
    /// Something the look has a picture for: the file.
    Marked(String),
}

/// How a run of a line's words is written.
#[derive(Debug, Clone, PartialEq)]
pub enum Tone {
    /// As the line is.
    Plain,
    /// In bold, in this seat's paint.
    Seat(u32),
    /// In bold: a place, or a piece that is nobody's the line says.
    Bold,
    /// In bold, after its picture, where this is the first of the line's to have it.
    Marked(Option<String>),
}

/// A run of a line's words, all written one way.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub words: String,
    pub tone: Tone,
}

/// Every noun of a table: the longest first, so that "Red Stone" is found before "Stone".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nouns(Vec<(String, Names)>);

impl Nouns {
    /// The nouns of a game at this position: its seats' labels, its pieces', its places' names,
    /// what its codex names and what its look has pictures for (a word, and its file).
    pub fn of<'a>(
        info: &GameInfo,
        position: &Position,
        codex: Option<&Codex>,
        marks: impl Iterator<Item = (&'a String, &'a String)>,
    ) -> Nouns {
        let mut found: Vec<(String, Names)> = Vec::new();
        // The first to name a word has it: a seat, then what is a seat's, then the rest.
        let mut add = |word: &str, names: Names| {
            let word = word.trim();
            if word.chars().count() >= FEWEST && !found.iter().any(|(w, _)| w == word) {
                found.push((word.to_string(), names));
            }
        };
        for seat in &info.seats {
            add(&seat.label, Names::Seat(seat.seat));
        }
        let folios: Vec<_> = codex
            .into_iter()
            .flat_map(|c| {
                info.seats
                    .iter()
                    .filter_map(|s| Some((s.seat, c.folio_of(position, s.seat)?.1)))
            })
            .collect();
        // A name several seats' folios have is nobody's own.
        let alone = |seat: u32, name: &str| {
            !folios
                .iter()
                .any(|(other, f)| *other != seat && f.entries.values().any(|e| e.name == name))
        };
        for (seat, folio) in &folios {
            for entry in folio.entries.values() {
                if matches!(entry.is, Is::Piece | Is::Book | Is::Ability) {
                    let own = alone(*seat, &entry.name);
                    add(
                        &entry.name,
                        if own { Names::Of(*seat) } else { Names::Shared },
                    );
                }
            }
        }
        for (word, file) in marks {
            add(word, Names::Marked(file.clone()));
        }
        for piece in &info.pieces {
            add(&piece.label, Names::Shared);
        }
        if let Some(codex) = codex {
            let common = codex.entries.values();
            for entry in common.chain(folios.iter().flat_map(|(_, f)| f.entries.values())) {
                if matches!(entry.is, Is::Piece | Is::Book) {
                    add(&entry.name, Names::Shared);
                }
                if entry.is == Is::Piece {
                    add(&entry.kind, Names::Shared);
                }
            }
        }
        for place in &info.board.positions {
            add(&place.name, Names::Place);
        }
        found.sort_by_key(|(word, _)| std::cmp::Reverse(word.len()));
        Nouns(found)
    }

    /// The noun `rest` begins with, and how many bytes of it that is: the word, in the plural or
    /// not, and the 's of whose it is.
    fn at(&self, rest: &str) -> Option<(&Names, usize)> {
        let ends = |s: &str| !s.chars().next().is_some_and(char::is_alphanumeric);
        self.0.iter().find_map(|(word, names)| {
            let after = rest.strip_prefix(word.as_str())?;
            let plural = ["", "s", "es"]
                .into_iter()
                .find(|p| after.strip_prefix(p).is_some_and(ends))?;
            let after = &after[plural.len()..];
            let whose = ["'s", "\u{2019}s"]
                .into_iter()
                .find(|p| after.strip_prefix(p).is_some_and(ends))
                .unwrap_or_default();
            Some((names, word.len() + plural.len() + whose.len()))
        })
    }

    /// A line in runs, each written one way; `by` is the seat whose move it tells of.
    pub fn runs(&self, line: &str, by: Option<u32>) -> Vec<Run> {
        let mut out: Vec<Run> = Vec::new();
        let mut plain = String::new();
        let mut owner = by;
        let mut pictured: Vec<&str> = Vec::new();
        let mut rest = line;
        let mut inside_word = false;
        while let Some(c) = rest.chars().next() {
            let found = if inside_word { None } else { self.at(rest) };
            let Some((names, len)) = found else {
                plain.push(c);
                inside_word = c.is_alphanumeric();
                rest = &rest[c.len_utf8()..];
                continue;
            };
            let (word, after) = rest.split_at(len);
            let tone = match names {
                Names::Seat(seat) => {
                    owner = Some(*seat);
                    Tone::Seat(*seat)
                }
                Names::Of(seat) => Tone::Seat(*seat),
                Names::Shared => self
                    .named_after(after)
                    .or(owner)
                    .map_or(Tone::Bold, Tone::Seat),
                Names::Place => Tone::Bold,
                Names::Marked(file) => {
                    let first = !pictured.contains(&file.as_str());
                    pictured.push(file);
                    Tone::Marked(first.then(|| file.clone()))
                }
            };
            if !plain.is_empty() {
                out.push(Run {
                    words: std::mem::take(&mut plain),
                    tone: Tone::Plain,
                });
            }
            out.push(Run {
                words: word.to_string(),
                tone,
            });
            // A noun ends where a word does.
            inside_word = false;
            rest = after;
        }
        if !plain.is_empty() {
            out.push(Run {
                words: plain,
                tone: Tone::Plain,
            });
        }
        out
    }

    /// The seat a piece just named is said to be of: "… of South".
    fn named_after(&self, after: &str) -> Option<u32> {
        match self.at(after.strip_prefix(" of ")?)? {
            (Names::Seat(seat), _) => Some(*seat),
            _ => None,
        }
    }
}

/// A piece of a line that is never broken: a word with whatever touches it, each part written its
/// own way, and the picture before it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Word {
    pub picture: Option<String>,
    pub parts: Vec<(String, Tone)>,
}

/// A line's runs as words, to be laid one after another and wrapped between any two.
pub fn words(runs: &[Run]) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    // Whether the next letters go on from the last word's.
    let mut joined = false;
    for run in runs {
        let mut picture = match &run.tone {
            Tone::Marked(file) => file.clone(),
            _ => None,
        };
        let tone = match &run.tone {
            Tone::Marked(_) => Tone::Marked(None),
            other => other.clone(),
        };
        for (n, piece) in run.words.split(char::is_whitespace).enumerate() {
            if n > 0 {
                joined = false;
            }
            if piece.is_empty() {
                continue;
            }
            if !joined || out.is_empty() {
                out.push(Word::default());
            }
            let word = out.last_mut().expect("one was just put there");
            word.parts.push((piece.to_string(), tone.clone()));
            if let Some(file) = picture.take() {
                word.picture.get_or_insert(file);
            }
            joined = true;
        }
    }
    out
}

/// Whether a line of the game's is a heading, set off by dashes ("— Second half —").
pub fn is_heading(line: &str) -> bool {
    let line = line.trim();
    let dash = |c: char| c == '\u{2014}' || c == '\u{2013}';
    line.chars().count() > 2 && line.starts_with(dash) && line.ends_with(dash)
}

/// What a heading says within its dashes, where a line is one.
pub fn heading(line: &str) -> Option<&str> {
    let dash = |c: char| c == '\u{2014}' || c == '\u{2013}' || c.is_whitespace();
    is_heading(line).then(|| line.trim_matches(dash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::SeatDef;
    use std::collections::BTreeMap;

    /// A made-up game of two houses, a codex with a folio for each, and a word with a picture.
    fn nouns() -> Nouns {
        let mut info = crate::net::tests::opened().info;
        info.seats = [(1, "red", "House Red"), (2, "blue", "Blue")]
            .map(|(seat, color, label)| SeatDef {
                seat,
                color: color.into(),
                label: label.into(),
                colors: vec![],
            })
            .to_vec();
        info.pieces = serde_json::from_value(serde_json::json!([
            {"type": "knight", "label": "Knight"},
            {"type": "squire", "label": "Young Squire"},
            {"type": "ox", "label": "Ox"},
        ]))
        .unwrap();
        info.board.positions = serde_json::from_value(serde_json::json!([
            {"id": "north-sea", "x": 0, "y": 0, "name": "North Sea"},
            {"id": "a1", "x": 1, "y": 0},
        ]))
        .unwrap();
        let codex = Codex::read(
            serde_json::json!({
                "format": 1, "seat": "house",
                "entries": {"giant": {"name": "Giant", "is": "piece", "kind": "Hireling"}},
                "folios": {
                    "red": {"entries": {
                        "knight": {"name": "Knight", "is": "piece", "kind": "Rider"},
                        "squire": {"name": "Young Squire", "is": "piece", "kind": "Squire"},
                        "embers": {"name": "Embers", "is": "book"},
                        "setup": {"name": "Setup", "is": "topic"},
                    }},
                    "blue": {"entries": {
                        "wyrm": {"name": "Sea Wyrm", "is": "piece", "kind": "Beast"},
                        "squire": {"name": "Young Squire", "is": "piece", "kind": "Squire"},
                    }},
                }
            })
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        let position = Position {
            ext: serde_json::json!({"view": {"seats": {
                "1": {"house": "red"}, "2": {"house": "blue"}
            }}}),
            ..Default::default()
        };
        let marks = BTreeMap::from([("Gold".to_string(), "gold.png".to_string())]);
        Nouns::of(&info, &position, Some(&codex), marks.iter())
    }

    /// The nouns of a line, each with how it is written.
    fn found(line: &str, by: Option<u32>) -> Vec<(String, Tone)> {
        let runs = nouns().runs(line, by);
        let whole: String = runs.iter().map(|r| r.words.as_str()).collect();
        assert_eq!(whole, line, "the game's words, untouched");
        runs.into_iter()
            .filter(|r| r.tone != Tone::Plain)
            .map(|r| (r.words, r.tone))
            .collect()
    }

    fn seat(words: &str, seat: u32) -> (String, Tone) {
        (words.to_string(), Tone::Seat(seat))
    }

    fn bold(words: &str) -> (String, Tone) {
        (words.to_string(), Tone::Bold)
    }

    #[test]
    fn a_seat_and_its_own_pieces_are_in_its_paint_and_a_place_is_bold() {
        assert_eq!(
            found("Blue moves a Sea Wyrm to North Sea.", Some(2)),
            vec![seat("Blue", 2), seat("Sea Wyrm", 2), bold("North Sea")]
        );
        // A piece one seat alone has is that seat's, whoever is named before it.
        assert_eq!(
            found("Blue drives off the Knights with Embers.", Some(2)),
            vec![seat("Blue", 2), seat("Knights", 1), seat("Embers", 1)]
        );
    }

    #[test]
    fn a_piece_anybody_may_have_is_whose_the_line_says() {
        // The seat named before it, its 's kept with its name.
        assert_eq!(
            found("Blue takes House Red's Young Squire.", Some(2)),
            vec![
                seat("Blue", 2),
                seat("House Red's", 1),
                seat("Young Squire", 1)
            ]
        );
        assert_eq!(
            found("Blue takes a House Red Squire.", Some(2)),
            vec![seat("Blue", 2), seat("House Red", 1), seat("Squire", 1)]
        );
        // The one named after it.
        assert_eq!(
            found("Hidden: a Young Squire of House Red stands aside.", Some(2)),
            vec![seat("Young Squire", 1), seat("House Red", 1)]
        );
        // Nobody named: the seat whose move it is, and nobody's with none.
        assert_eq!(found("Two Giants fall.", Some(2)), vec![seat("Giants", 2)]);
        assert_eq!(found("Two Giants fall.", None), vec![bold("Giants")]);
    }

    #[test]
    fn a_noun_is_a_whole_word_and_the_longest_there_is() {
        // Neither inside another word, nor in small letters, nor a topic of the codex, nor a
        // name too short to be one.
        assert_eq!(found("Bluer knights Knightly Setup a1 Ox.", None), vec![]);
        assert_eq!(
            found("Young Squires", Some(1)),
            vec![seat("Young Squires", 1)]
        );
        assert_eq!(found("(Blue)", None), vec![seat("Blue", 2)]);
        assert_eq!(found("", None), vec![]);
    }

    #[test]
    fn a_word_the_look_has_a_picture_for_shows_it_once_a_line() {
        assert_eq!(
            found("Blue gains 2 Gold: 3 Gold now.", Some(2)),
            vec![
                seat("Blue", 2),
                ("Gold".into(), Tone::Marked(Some("gold.png".into()))),
                ("Gold".into(), Tone::Marked(None)),
            ]
        );
    }

    #[test]
    fn a_line_is_laid_in_words_that_keep_what_touches_them() {
        let runs = nouns().runs("Blue (2 Gold) to  North Sea.", None);
        let laid = words(&runs);
        let text: Vec<String> = laid
            .iter()
            .map(|w| w.parts.iter().map(|(t, _)| t.as_str()).collect())
            .collect();
        assert_eq!(text, ["Blue", "(2", "Gold)", "to", "North", "Sea."]);
        let pictures: Vec<_> = laid.iter().map(|w| w.picture.as_deref()).collect();
        assert_eq!(pictures, [None, None, Some("gold.png"), None, None, None]);
        assert_eq!(
            laid[2].parts,
            vec![
                ("Gold".to_string(), Tone::Marked(None)),
                (")".to_string(), Tone::Plain)
            ]
        );
        assert_eq!(laid[5].parts[0], ("Sea".to_string(), Tone::Bold));
        assert_eq!(words(&[]), vec![]);
    }

    #[test]
    fn a_line_between_dashes_is_a_heading() {
        assert!(is_heading("— Second half —"));
        assert!(!is_heading("Blue rolls 2 dice — 1 hit."));
        assert!(!is_heading("—"));
    }
}
