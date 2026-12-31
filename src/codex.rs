//! A game's codex: its book of reference, which a seat's card on the status board is drawn from
//! (`status_board/card.rs`). What each faction has, what each of its pieces, its books and its
//! tasks is and does, what the game's rulebook settles about it, and advice. The format is
//! docs/codex.md.
//!
//! **The book never changes while a game runs, so it is read once**, as the game opens, from the
//! file of the game's assets its look names (`[status.card] codex`:
//! `GET …/game-defs/{id}/assets/{path}`). What moves (which books are earned, what a piece costs
//! now) stays in the position, and the codex says where: a section of a folio names a list of the
//! seat's view, each item of it an object whose `id` is an entry of the codex, and a fact names a
//! key of such an item. So the client knows no game's words, and the rules stay the server's
//! (Bingle's ADR 0124).
//!
//! **It comes from a server, so it is read as anything from one is**: no more than
//! [`MOST_BYTES`], [`MOST_ENTRIES`] entries, no list longer than a page can show
//! ([`MOST_LISTED`]), every text cleaned of what no line of words holds and cut at
//! [`MOST_WORDS`] characters. A key it does not know is passed over, and a way of
//! showing a section it does not know leaves the section out, so that a book may say more than
//! this client reads; a book of another [`FORMAT`] is not read at all.
//!
//! Everything here but [`Library`] and the systems that keep it has no Bevy in it.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::appearance::Appearances;
use crate::net::api::Position;
use crate::net::session::Problem;
use crate::net::{Net, Request, ServerStatus, WatchStatus};

/// The version of the book's shape this client reads.
pub const FORMAT: u32 = 1;
/// The most bytes of a book.
pub const MOST_BYTES: u64 = 1 << 20;
/// The most entries, those of every folio together.
pub const MOST_ENTRIES: usize = 4000;
/// The most sections of a folio, and the most of anything else one page lists: an entry's
/// rulings, what all its links lead to, what the position lists in a section.
pub const MOST_SECTIONS: usize = 24;
pub const MOST_LISTED: usize = 200;
/// The longest text, in characters.
pub const MOST_WORDS: usize = 2000;

/// A game's book.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Codex {
    pub format: u32,
    /// The key of a seat in the view whose value names its folio (`ext.view.seats.<n>.<seat>`).
    pub seat: String,
    /// How a page of the rulebook is cited, `{page}` its number.
    pub page: String,
    /// The numbers a seat's view gives of a piece, and its lines of words.
    pub facts: Vec<Fact>,
    pub lists: Vec<Lines>,
    /// What a kind of entry is called over several.
    pub kinds: BTreeMap<String, String>,
    /// The entries every folio can read on to.
    pub entries: BTreeMap<String, Entry>,
    pub folios: BTreeMap<String, Folio>,
}

/// A number the view gives of a piece: the key it is under, what it is, the key of how many
/// there are in all, what it is called and what it means.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Fact {
    pub key: String,
    pub is: Measure,
    pub of: String,
    pub label: String,
    pub note: String,
}

/// What a fact measures: where a piece's tile shows it, and with which picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Measure {
    /// What one costs.
    Cost,
    /// How strong it is.
    Strength,
    /// How many are left to place, `of` how many.
    Stock,
    /// How many are out of the seat's hands: counted among those placed, marked apart.
    Lost,
    /// A count, shown while it is more than none.
    #[default]
    #[serde(other)]
    Count,
}

/// Lines of words the view gives of a piece, steps in order or not.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Lines {
    pub key: String,
    pub title: String,
    pub steps: bool,
}

/// One faction's part of the book: the sections of its first page, and the entries that are its
/// own.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Folio {
    pub title: String,
    pub words: String,
    pub sections: Vec<Section>,
    pub entries: BTreeMap<String, Entry>,
}

/// One part of a folio's first page, or a page of its own (`apart`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Section {
    pub id: String,
    pub title: String,
    pub words: String,
    pub show: Show,
    pub apart: bool,
    /// The list it shows: one of the seat's in the view (`view`), one of the view's own
    /// (`table`, a path: `a.b`), or a detail of the seat's (`detail`, by its id).
    pub view: String,
    pub table: String,
    pub detail: String,
    /// The key of what an item says besides: `note` where it says none.
    pub note: String,
    /// How many of what it lists a seat can have, where that is fewer than it lists.
    pub of: u32,
    /// What it shows where the position lists nothing.
    pub entries: Vec<String>,
}

impl Section {
    /// The key of what an item of its list says besides.
    pub fn note(&self) -> &str {
        if self.note.is_empty() {
            "note"
        } else {
            &self.note
        }
    }
}

/// How a section is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    /// The words of its entries, each on a plate.
    Rules,
    /// A tile for each piece.
    Pieces,
    /// A cover for each book, open once it is earned.
    Books,
    /// A line for each task, checked once it is done.
    Tasks,
    /// The pieces of a detail, whose they are beside them.
    Held,
    /// A way on to each entry.
    Links,
    /// The first paragraph of each entry written on the card itself, on the look's parchment,
    /// with the entry's picture after it where the look gives one: a faction's setup, ending
    /// "in the area with this glyph:" and the glyph.
    Words,
    /// A way this client does not know: the section is left out.
    #[default]
    #[serde(other)]
    Unknown,
}

/// One thing the book explains.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    /// The same in short, for a row of ways on: its name where it has none.
    pub brief: String,
    pub is: Is,
    /// The line under its name.
    pub kind: String,
    /// The piece whose portrait it has.
    pub piece: String,
    /// When it can be used.
    pub timing: String,
    /// Its rules, a paragraph each, and the abilities it has, by name.
    pub words: Vec<String>,
    pub rules: Vec<Rule>,
    /// The facts as its card prints them, and a few letters for one that is a rule and no
    /// number.
    pub printed: BTreeMap<String, String>,
    pub short: BTreeMap<String, String>,
    /// The lines its card prints for the book's lists, by their keys, shown while the position
    /// gives none.
    pub lists: BTreeMap<String, Vec<String>>,
    pub links: Vec<Links>,
    pub rulings: Vec<Ruling>,
    pub tips: Vec<Tip>,
}

/// What an entry is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Is {
    Piece,
    Book,
    Task,
    Ability,
    #[default]
    #[serde(other)]
    Topic,
}

/// An ability or another rule, by name: when it works, what it says, and what it lists, a line
/// each, whose words before its first ": " lead it ([`led`]).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub name: String,
    pub timing: String,
    pub words: String,
    pub lines: Vec<String>,
}

/// A line of a rule's: the words that lead it, up to its first colon, and the rest.
pub fn led(line: &str) -> (&str, &str) {
    line.split_once(": ").unwrap_or(("", line))
}

/// Other entries to go on to.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Links {
    pub title: String,
    pub entries: Vec<String>,
}

/// A question the rulebook settles, its answer and its page, or one it leaves open, its answer
/// and whose that is (`source`, in the book's own words); and how this game plays it where that
/// is worth saying.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ruling {
    pub ask: String,
    pub say: String,
    pub page: u32,
    pub source: String,
    pub here: String,
}

/// Advice, with its page where it is the rulebook's.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tip {
    pub say: String,
    pub page: u32,
}

/// An entry by the folio it stands in (none for a common one) and its id there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id {
    pub folio: Option<String>,
    pub entry: String,
}

impl Id {
    /// As a book writes it: `folio/entry`, or a common entry's id alone.
    pub fn name(&self) -> String {
        match &self.folio {
            Some(folio) => format!("{folio}/{}", self.entry),
            None => self.entry.clone(),
        }
    }
}

impl Codex {
    /// A book as a server sends it, or why it is not one this client reads.
    pub fn read(bytes: &[u8]) -> Result<Codex, String> {
        if bytes.len() as u64 > MOST_BYTES {
            return Err(format!("it is over {MOST_BYTES} bytes"));
        }
        let mut book: Codex = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if book.format != FORMAT {
            return Err(format!(
                "it is of format {}, and this client reads {FORMAT}",
                book.format
            ));
        }
        let entries =
            book.entries.len() + book.folios.values().map(|f| f.entries.len()).sum::<usize>();
        if entries > MOST_ENTRIES {
            return Err(format!("it has {entries} entries, over {MOST_ENTRIES}"));
        }
        book.shorten();
        book.clean();
        Ok(book)
    }

    /// Cuts every list it shows at the most a page shows of it.
    fn shorten(&mut self) {
        self.facts.truncate(MOST_LISTED);
        self.lists.truncate(MOST_LISTED);
        self.entries.values_mut().for_each(Entry::shorten);
        for folio in self.folios.values_mut() {
            folio.sections.truncate(MOST_SECTIONS);
            shorten(&mut folio.sections, |section| &mut section.entries);
            folio.entries.values_mut().for_each(Entry::shorten);
        }
    }

    /// Cleans every text it shows (`tidy`).
    fn clean(&mut self) {
        tidy(&mut self.page);
        for fact in &mut self.facts {
            tidy(&mut fact.label);
            tidy(&mut fact.note);
        }
        for list in &mut self.lists {
            tidy(&mut list.title);
        }
        self.kinds.values_mut().for_each(tidy);
        self.entries.values_mut().for_each(Entry::clean);
        for folio in self.folios.values_mut() {
            tidy(&mut folio.title);
            tidy(&mut folio.words);
            for section in &mut folio.sections {
                tidy(&mut section.title);
                tidy(&mut section.words);
            }
            folio.entries.values_mut().for_each(Entry::clean);
        }
    }

    /// The entry `id` as a page of folio `folio` names it: `other/id` an entry of another folio,
    /// else the folio's own, else a common one.
    pub fn entry(&self, folio: &str, id: &str) -> Option<(Id, &Entry)> {
        let own = |folio: &str, id: &str| {
            let (_, entry) = self.folios.get(folio)?.entries.get_key_value(id)?;
            let id = Id {
                folio: Some(folio.to_string()),
                entry: id.to_string(),
            };
            Some((id, entry))
        };
        if let Some((folio, id)) = id.split_once('/') {
            return own(folio, id);
        }
        own(folio, id).or_else(|| {
            let id = Id {
                folio: None,
                entry: id.to_string(),
            };
            Some((id.clone(), self.entries.get(&id.entry)?))
        })
    }

    /// The entry an [`Id`] names.
    pub fn at(&self, id: &Id) -> Option<&Entry> {
        match &id.folio {
            Some(folio) => self.folios.get(folio)?.entries.get(&id.entry),
            None => self.entries.get(&id.entry),
        }
    }

    /// What `count` entries of a kind are called over them.
    pub fn kinds(&self, kind: &str, count: usize) -> String {
        match self.kinds.get(kind) {
            Some(several) if count > 1 => several.clone(),
            _ => kind.to_string(),
        }
    }

    /// How page `page` of the rulebook is cited; nothing where a page is not known.
    pub fn cite(&self, page: u32) -> Option<String> {
        (page > 0 && !self.page.is_empty()).then(|| self.page.replace("{page}", &page.to_string()))
    }

    /// Where a ruling is from: its page of the rulebook, or who else made it; nothing where it
    /// does not say.
    pub fn source(&self, ruling: &Ruling) -> Option<String> {
        self.cite(ruling.page)
            .or_else(|| (!ruling.source.is_empty()).then(|| ruling.source.clone()))
    }

    /// The folio of seat `seat`, by what the position says it is.
    pub fn folio_of<'a>(&'a self, position: &Position, seat: u32) -> Option<(&'a str, &'a Folio)> {
        let key = position.view_seat_word(seat, &self.seat)?;
        self.folios.get_key_value(key).map(|(k, f)| (k.as_str(), f))
    }

    /// The fact of this measure, if the book has one.
    pub fn measure(&self, is: Measure) -> Option<&Fact> {
        self.facts.iter().find(|f| f.is == is)
    }

    /// Every entry of a folio with rulings, in the order its first page has them, the rest by
    /// name: what the rulebook settles about a faction, all together.
    pub fn rulings(&self, folio: &str) -> Vec<(Id, &Entry)> {
        let Some(f) = self.folios.get(folio) else {
            return Vec::new();
        };
        let mut out: Vec<(Id, &Entry)> = Vec::new();
        let mut add = |at: Option<(Id, &'_ Entry)>| {
            if let Some((id, _)) = at
                && !out.iter().any(|(had, _)| *had == id)
                && let Some(entry) = self.at(&id)
                && !entry.rulings.is_empty()
            {
                out.push((id, entry));
            }
        };
        for section in &f.sections {
            for id in &section.entries {
                add(self.entry(folio, id));
            }
        }
        let mut rest: Vec<(&String, &Entry)> = f.entries.iter().collect();
        rest.sort_by(|a, b| a.1.name.cmp(&b.1.name));
        for (id, _) in rest {
            add(self.entry(folio, id));
        }
        out
    }
}

impl Entry {
    /// Its name where there is little room.
    pub fn brief(&self) -> &str {
        if self.brief.is_empty() {
            &self.name
        } else {
            &self.brief
        }
    }

    fn shorten(&mut self) {
        self.words.truncate(MOST_LISTED);
        self.rulings.truncate(MOST_LISTED);
        self.tips.truncate(MOST_LISTED);
        shorten(&mut self.rules, |rule| &mut rule.lines);
        shorten(&mut self.links, |links| &mut links.entries);
        for lines in self.lists.values_mut() {
            lines.truncate(MOST_LISTED);
        }
    }

    fn clean(&mut self) {
        for text in [
            &mut self.name,
            &mut self.brief,
            &mut self.kind,
            &mut self.timing,
        ] {
            tidy(text);
        }
        self.words.iter_mut().for_each(tidy);
        for rule in &mut self.rules {
            tidy(&mut rule.name);
            tidy(&mut rule.timing);
            tidy(&mut rule.words);
            rule.lines.iter_mut().for_each(tidy);
        }
        self.printed.values_mut().for_each(tidy);
        self.short.values_mut().for_each(tidy);
        self.lists.values_mut().flatten().for_each(tidy);
        for links in &mut self.links {
            tidy(&mut links.title);
        }
        for ruling in &mut self.rulings {
            tidy(&mut ruling.ask);
            tidy(&mut ruling.say);
            tidy(&mut ruling.source);
            tidy(&mut ruling.here);
        }
        for tip in &mut self.tips {
            tidy(&mut tip.say);
        }
    }
}

/// Cuts a list at [`MOST_LISTED`], and those of each thing in it at as many all together.
fn shorten<T>(all: &mut Vec<T>, list: impl Fn(&mut T) -> &mut Vec<String>) {
    all.truncate(MOST_LISTED);
    let mut left = MOST_LISTED;
    for each in all {
        let list = list(each);
        list.truncate(left);
        left -= list.len();
    }
}

/// A text as it may be shown: one paragraph, with no control characters and none that turn what
/// follows them round, [`MOST_WORDS`] characters at most.
fn tidy(text: &mut String) {
    *text = crate::chat::cut(text, MOST_WORDS);
}

// ---------------------------------------------------------------------------------------------
// What the position says of a thing of the book.

/// A number or a rule the position gives for a fact, as a figure to show large and the words
/// that go with it: "3 + your enemy's books" is `3+` and the whole of it, "7 — one for each"
/// is `7` and what follows, and a rule with no number in front is the book's few letters for it
/// (or a question mark) and the words.
pub fn figure(value: &Value, short: Option<&str>) -> Option<(String, Option<String>)> {
    let words = match value {
        Value::Number(n) => return Some((n.to_string(), None)),
        Value::String(s) => crate::chat::cut(s, MOST_WORDS),
        _ => return None,
    };
    let words = words.trim();
    if words.is_empty() {
        return None;
    }
    let signed = words
        .strip_prefix(['-', '\u{2212}'])
        .map_or((words, ""), |rest| (rest, "\u{2212}"));
    let digits = signed.0.len()
        - signed
            .0
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .len();
    if digits == 0 {
        let figure = short.filter(|s| !s.is_empty()).unwrap_or("?");
        return Some((figure.to_string(), Some(words.to_string())));
    }
    let (number, rest) = signed.0.split_at(digits);
    let number = format!("{}{number}", signed.1);
    let rest = rest.trim();
    if rest.is_empty() {
        return Some((number, None));
    }
    // "7 — one for each", "2 (one for each)": what follows explains the number.
    let explains = rest
        .strip_prefix(['\u{2014}', '\u{2013}', '-', ':'])
        .map(|r| r.trim().to_string())
        .or_else(|| {
            let inside = rest.strip_prefix('(')?.strip_suffix(')')?;
            (!inside.contains('(')).then(|| inside.trim().to_string())
        });
    match explains {
        Some(words) => Some((number, Some(sentence(&words)))),
        // "3 + the enemy's": a number and more.
        None if rest.starts_with('+') => Some((format!("{number}+"), Some(words.to_string()))),
        None => Some((number, Some(words.to_string()))),
    }
}

/// Words as a sentence begins.
fn sentence(words: &str) -> String {
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The lines of words an item of the view has under `key`: a list's, or a word's alone.
pub fn lines(item: &Value, key: &str) -> Vec<String> {
    match &item[key] {
        Value::String(s) if !s.trim().is_empty() => vec![crate::chat::cut(s, MOST_WORDS)],
        Value::Array(all) => all
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(|s| crate::chat::cut(s, MOST_WORDS))
            .collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// The book of the game being watched.

/// The book of the game being watched: read as the game opens, if its look names one.
#[derive(Resource, Debug, Default)]
pub struct Library {
    /// What was asked for last: each watch asks once, so a server that has a newer book shows
    /// it the next time the game is opened.
    asked: Option<Asked>,
    /// The last book read, and the game and file it is: of the server asked last.
    read: Option<(String, String, Arc<Codex>)>,
}

/// The book asked for: in which watch, of which server, and the game and file it is.
#[derive(Debug, PartialEq, Eq)]
struct Asked {
    watch: u64,
    server: String,
    game: String,
    file: String,
}

impl Library {
    /// The book of game `game`, in its file `file`, if it has been read.
    pub fn of(&self, game: &str, file: &str) -> Option<&Arc<Codex>> {
        self.read
            .as_ref()
            .filter(|(g, f, _)| g == game && f == file)
            .map(|(_, _, book)| book)
    }

    /// The answer to what was asked. A book that could not be read leaves the one there was:
    /// the card shows what the position says alone, as with a game that has none.
    pub fn arrived(&mut self, game: String, file: String, result: Result<Box<Codex>, Problem>) {
        match result {
            Ok(book) => self.read = Some((game, file, Arc::from(book))),
            Err(problem) => warn!("could not read the game's codex: {}", problem.message()),
        }
    }

    /// Puts a book on the shelf with no server, for a test.
    #[cfg(test)]
    pub fn shelve(&mut self, game: &str, file: &str, book: Codex) {
        self.read = Some((game.into(), file.into(), Arc::new(book)));
    }
}

pub struct CodexPlugin;

impl Plugin for CodexPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Library>().add_systems(Update, ask);
    }
}

/// Asks for the book of the game watched, once a watch, where its look names one.
fn ask(
    net: Option<Res<Net>>,
    status: Option<Res<ServerStatus>>,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut library: ResMut<Library>,
) {
    let (Some(net), Some(appearances)) = (net, appearances) else {
        return;
    };
    if !watch.is_changed() && !appearances.is_changed() {
        return;
    }
    let Some(table) = &watch.table else {
        return;
    };
    let game = &table.info.id;
    let Some(file) = appearances
        .for_game(game)
        .and_then(|look| look.status.as_ref())
        .and_then(|status| status.card.codex.as_ref())
    else {
        return;
    };
    let asked = Asked {
        watch: watch.id(),
        server: status.map(|s| s.server.clone()).unwrap_or_default(),
        game: game.clone(),
        file: file.clone(),
    };
    if library.asked.as_ref() == Some(&asked) {
        return;
    }
    // Another server's game of the same id is another game.
    if library
        .asked
        .as_ref()
        .is_some_and(|a| a.server != asked.server)
    {
        library.read = None;
    }
    net.send(Request::Codex {
        game_def_id: game.clone(),
        file: file.clone(),
    });
    library.bypass_change_detection().asked = Some(asked);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// A made-up game's book: two folios, what both have, and a task, a book and a piece of the
    /// first's own.
    pub(crate) fn book() -> serde_json::Value {
        json!({
            "format": 1,
            "seat": "house",
            "page": "Book p. {page}",
            "facts": [
                {"key": "cost", "is": "cost", "label": "Cost", "note": "What one costs."},
                {"key": "might", "is": "strength", "label": "Might", "note": "Its dice."},
                {"key": "left", "is": "stock", "of": "all", "label": "To place", "note": "Not yet placed."},
                {"key": "out", "label": "Out", "note": "On the board."},
                {"key": "lost", "is": "lost", "label": "Lost", "note": "Gone for good."}
            ],
            "lists": [
                {"key": "steps", "title": "Waking", "steps": true},
                {"key": "where", "title": "Where they are"}
            ],
            // An older server says what timings mean: nothing shows it, and it is read past.
            "timings": {"Ongoing": "Always.", "Ongoing (reaction)": "When asked.", "Action": "Once a turn."},
            "kinds": {"Anybody's book": "Anybody's books"},
            "entries": {
                "page-boy": {"name": "Page boy", "is": "piece", "kind": "Servant", "piece": "boy",
                    "words": ["Runs."], "printed": {"cost": "1", "might": "0"},
                    "links": [{"title": "What it is", "entries": ["servants"]}],
                    "rulings": [{"ask": "May he sit?", "say": "No.", "page": 7}]},
                "servants": {"name": "Servants", "is": "topic", "kind": "Class", "words": ["They serve."]},
                "ink": {"name": "Ink", "is": "book", "kind": "Anybody's book", "timing": "Action", "words": ["Blots."]},
                "chalk": {"name": "Chalk", "is": "book", "kind": "Anybody's book", "timing": "Action", "words": ["Writes."]},
                "board": {"name": "The flooded board", "brief": "The board", "is": "topic", "kind": "For two",
                    "words": ["It is wet."], "rulings": [{"ask": "Is it flat?", "say": "Yes."}],
                    "rules": [{"name": "Who begins where", "lines": ["Red: on the hill", "Anybody else"]}]}
            },
            "folios": {
                "red": {
                    "title": "House of Red",
                    "words": "It burns.",
                    "sections": [
                        {"id": "ability", "title": "Ability", "show": "rules", "view": "gifts", "entries": ["ability"]},
                        {"id": "pieces", "title": "Pieces", "show": "pieces", "view": "pieces", "entries": ["page-boy", "knight"]},
                        {"id": "books", "title": "Books", "show": "books", "view": "books", "of": 2, "entries": ["embers", "flame"]},
                        {"id": "tasks", "title": "Tasks", "show": "tasks", "view": "tasks", "entries": ["t-burn", "t-wait"]},
                        {"id": "held", "title": "Held", "show": "held", "detail": "held"},
                        {"id": "more", "title": "More", "show": "links", "entries": ["start"]},
                        {"id": "board", "title": "The board", "show": "links", "table": "board"},
                        {"id": "shop", "title": "For sale", "words": "Nobody has these.", "show": "links", "apart": true, "table": "shop.wares", "note": "price"},
                        {"id": "odd", "title": "Odd", "show": "hologram", "entries": ["start"]}
                    ],
                    "entries": {
                        "ability": {"name": "Kindle", "is": "ability", "kind": "House ability", "timing": "Ongoing", "words": ["Lights a fire."]},
                        "knight": {"name": "Knight of Ash", "is": "piece", "kind": "Knight", "piece": "knight",
                            "rules": [{"name": "Charge", "timing": "Action: Cost 1", "words": "Rides."}],
                            "printed": {"cost": "3"}, "short": {"might": "n+1"},
                            "links": [{"title": "Books", "entries": ["embers"]}]},
                        "embers": {"name": "Embers", "is": "book", "kind": "House book", "timing": "Ongoing (reaction)",
                            "words": ["Glow on."], "links": [{"title": "Pieces", "entries": ["knight"]}],
                            "rulings": [
                                {"ask": "In the rain?", "say": "No.", "page": 12, "here": "It never rains here."},
                                {"ask": "At night?", "say": "Yes."},
                                {"ask": "Under water?", "say": "Until it is wet.", "source": "House rule"}
                            ],
                            "tips": [{"say": "Keep some dry.", "page": 3}]},
                        "flame": {"name": "Flame", "is": "book", "kind": "House book", "timing": "Action", "words": ["Burns."]},
                        "t-burn": {"name": "Burn one", "is": "task", "kind": "Task", "words": ["Burn a house."]},
                        "t-wait": {"name": "Wait", "is": "task", "kind": "Task", "words": ["Do nothing for a year."],
                            "links": [{"title": "See also", "entries": ["start"]}]},
                        "start": {"name": "How it begins", "is": "topic", "kind": "Setup", "words": ["With a match."]}
                    }
                },
                "blue": {
                    "title": "House of Blue",
                    "sections": [],
                    "entries": {
                        "ability": {"name": "Flood", "is": "ability", "kind": "House ability", "timing": "Action", "words": ["Water."]},
                        "page-boy": {"name": "Page boy", "is": "piece", "kind": "Servant", "piece": "boy", "words": ["Swims."]}
                    }
                }
            },
            "a key of tomorrow's": [1, 2, 3]
        })
    }

    pub(crate) fn codex() -> Codex {
        Codex::read(book().to_string().as_bytes()).expect("the test's book reads")
    }

    #[test]
    fn a_book_is_read_with_what_it_does_not_know_passed_over() {
        let c = codex();
        assert_eq!(c.folios.len(), 2);
        let red = &c.folios["red"];
        assert_eq!(red.title, "House of Red");
        let shows: Vec<Show> = red.sections.iter().map(|s| s.show).collect();
        assert_eq!(
            shows,
            [
                Show::Rules,
                Show::Pieces,
                Show::Books,
                Show::Tasks,
                Show::Held,
                Show::Links,
                Show::Links,
                Show::Links,
                Show::Unknown
            ]
        );
        assert!(red.sections[7].apart);
        assert_eq!(red.sections[7].note(), "price");
        assert_eq!(red.sections[0].note(), "note");
        assert_eq!((red.sections[2].of, red.sections[3].of), (2, 0));
        assert_eq!(c.facts[1].is, Measure::Strength);
        assert_eq!(c.facts[3].is, Measure::Count, "one that says nothing");
        assert_eq!(c.measure(Measure::Stock).unwrap().of, "all");
        assert_eq!(red.entries["t-burn"].is, Is::Task);
        // What an entry is, unknown, is a topic: its words are shown.
        let odd = Codex::read(
            br#"{"format": 1, "entries": {"a": {"name": "A", "is": "dance"}}, "facts": [{"is": "smell"}]}"#,
        )
        .unwrap();
        assert_eq!(odd.entries["a"].is, Is::Topic);
        assert_eq!(odd.facts[0].is, Measure::Count);
    }

    #[test]
    fn what_is_no_book_is_not_read() {
        for (bytes, why) in [
            (&b"not json"[..], "expected"),
            (br#"{"format": 2}"#, "format 2"),
            (br#"{}"#, "format 0"),
            (br#"{"format": 1, "entries": 7}"#, "invalid type"),
        ] {
            let e = Codex::read(bytes).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        let long = vec![b' '; MOST_BYTES as usize + 1];
        assert!(Codex::read(&long).unwrap_err().contains("bytes"));
        let many: BTreeMap<String, serde_json::Value> = (0..=MOST_ENTRIES)
            .map(|i| (i.to_string(), json!({})))
            .collect();
        let many = json!({"format": 1, "entries": many}).to_string();
        assert!(
            Codex::read(many.as_bytes())
                .unwrap_err()
                .contains("entries")
        );
    }

    /// However much a book lists, what any one page shows of it has an end.
    #[test]
    fn a_list_is_cut_at_the_most_one_may_hold() {
        let many = |of: serde_json::Value| vec![of; MOST_LISTED + 20];
        let a = json!({
            "words": many(json!("w")),
            "rules": many(json!({"name": "r", "lines": many(json!("l"))})),
            "links": many(json!({"title": "t", "entries": ["a", "a", "a"]})),
            "rulings": many(json!({"ask": "q", "say": "a"})),
            "tips": many(json!({"say": "t"}))
        });
        let sections = many(json!({"id": "s", "entries": ["a", "a", "a"]}));
        let book = json!({
            "format": 1,
            "facts": many(json!({"key": "f"})),
            "lists": many(json!({"key": "l"})),
            "folios": {"f": {"sections": sections, "entries": {"a": a}}}
        });
        let c = Codex::read(book.to_string().as_bytes()).unwrap();
        assert!(c.facts.len() <= MOST_LISTED && c.lists.len() <= MOST_LISTED);
        let f = &c.folios["f"];
        let a = &f.entries["a"];
        for (what, n) in [
            ("sections", f.sections.len()),
            (
                "what they list",
                f.sections.iter().map(|s| s.entries.len()).sum(),
            ),
            ("words", a.words.len()),
            ("rules", a.rules.len()),
            ("their lines", a.rules.iter().map(|r| r.lines.len()).sum()),
            ("links", a.links.len()),
            (
                "what they lead to",
                a.links.iter().map(|l| l.entries.len()).sum(),
            ),
            ("rulings", a.rulings.len()),
            ("tips", a.tips.len()),
        ] {
            assert!((1..=MOST_LISTED).contains(&n), "{what}: {n}");
        }
        assert!(f.sections.len() <= MOST_SECTIONS);
    }

    #[test]
    fn a_text_is_cleaned_before_it_is_shown() {
        let c = Codex::read(
            json!({"format": 1, "entries": {"a": {
                "name": "A\u{202e}\u{0007}b\nc",
                "words": ["x".repeat(MOST_WORDS + 50)],
                "rulings": [{"ask": " \u{0000}Why? ", "say": "Because.", "source": "Us\n\u{202e}"}]
            }}})
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        let a = &c.entries["a"];
        assert_eq!(a.name, "Abc");
        assert_eq!(a.rulings[0].ask, "Why?");
        assert_eq!(a.rulings[0].source, "Us");
        assert!(a.words[0].chars().count() <= MOST_WORDS);
    }

    #[test]
    fn an_entry_is_the_folios_own_first_then_a_common_one() {
        let c = codex();
        let (id, e) = c.entry("red", "page-boy").unwrap();
        assert_eq!(
            (id.name().as_str(), e.words[0].as_str()),
            ("page-boy", "Runs.")
        );
        let (id, e) = c.entry("blue", "page-boy").unwrap();
        assert_eq!(
            (id.name().as_str(), e.words[0].as_str()),
            ("blue/page-boy", "Swims.")
        );
        let (id, e) = c.entry("red", "blue/ability").unwrap();
        assert_eq!(
            (id.folio.as_deref(), e.name.as_str()),
            (Some("blue"), "Flood")
        );
        assert_eq!(c.at(&id).map(|e| e.name.as_str()), Some("Flood"));
        assert!(
            c.entry("red", "blue/servants").is_none(),
            "only the folio's own"
        );
        assert!(c.entry("red", "nothing").is_none());
        assert!(c.entry("nobody", "servants").is_some());
    }

    #[test]
    fn a_page_is_cited_as_the_book_says() {
        let c = codex();
        assert_eq!(c.cite(12).as_deref(), Some("Book p. 12"));
        assert_eq!(c.cite(0), None);
    }

    /// A ruling says where it is from in the one place: its page, else whose it is.
    #[test]
    fn a_ruling_says_its_page_or_whose_it_is() {
        let c = codex();
        let of = |page, source: &str| {
            c.source(&Ruling {
                page,
                source: source.into(),
                ..Default::default()
            })
        };
        assert_eq!(of(12, "").as_deref(), Some("Book p. 12"));
        assert_eq!(of(0, "House rule").as_deref(), Some("House rule"));
        assert_eq!(of(12, "House rule").as_deref(), Some("Book p. 12"));
        assert_eq!(of(0, ""), None);
    }

    #[test]
    fn a_name_is_short_and_a_kind_is_several_where_the_book_says_how() {
        let c = codex();
        assert_eq!(c.entries["ink"].brief(), "Ink");
        assert_eq!(c.entries["board"].brief(), "The board");
        assert_eq!(c.kinds("Anybody's book", 2), "Anybody's books");
        assert_eq!(c.kinds("Anybody's book", 1), "Anybody's book");
        assert_eq!(c.kinds("Servant", 2), "Servant", "one it does not say");
        let lines = &c.entries["board"].rules[0].lines;
        assert_eq!(led(&lines[0]), ("Red", "on the hill"));
        assert_eq!(led(&lines[1]), ("", "Anybody else"));
    }

    #[test]
    fn every_ruling_of_a_folio_is_gathered_in_the_order_of_its_page() {
        let c = codex();
        let all: Vec<(String, usize)> = c
            .rulings("red")
            .into_iter()
            .map(|(id, e)| (id.name(), e.rulings.len()))
            .collect();
        assert_eq!(all, [("page-boy".into(), 1), ("red/embers".into(), 3)]);
        assert!(c.rulings("nobody").is_empty());
    }

    #[test]
    fn a_fact_shows_its_figure_and_says_the_rest() {
        let of = |v: serde_json::Value, short: Option<&str>| figure(&v, short);
        assert_eq!(of(json!(4), None), Some(("4".into(), None)));
        assert_eq!(of(json!("6"), None), Some(("6".into(), None)));
        assert_eq!(of(json!("-1"), None), Some(("\u{2212}1".into(), None)));
        assert_eq!(
            of(json!("7 \u{2014} one for each candle"), None),
            Some(("7".into(), Some("One for each candle".into())))
        );
        assert_eq!(
            of(json!("2 (its growth)"), None),
            Some(("2".into(), Some("Its growth".into())))
        );
        assert_eq!(
            of(json!("3 + the enemy's books"), None),
            Some(("3+".into(), Some("3 + the enemy's books".into())))
        );
        assert_eq!(
            of(json!("6 minus the count"), None),
            Some(("6".into(), Some("6 minus the count".into())))
        );
        assert_eq!(
            of(json!("as many as there are"), Some("n+1")),
            Some(("n+1".into(), Some("as many as there are".into())))
        );
        assert_eq!(
            of(json!("as many as there are"), None),
            Some(("?".into(), Some("as many as there are".into())))
        );
        assert_eq!(of(json!(""), Some("n")), None);
        assert_eq!(of(json!(null), None), None);
    }

    #[test]
    fn lines_are_a_lists_or_a_word_alone() {
        let item = json!({"steps": ["One.", " ", "Two."], "enter": "At a gate.", "n": 3});
        assert_eq!(lines(&item, "steps"), ["One.", "Two."]);
        assert_eq!(lines(&item, "enter"), ["At a gate."]);
        assert!(lines(&item, "n").is_empty());
        assert!(lines(&item, "none").is_empty());
    }
}
