//! What a seat's card on the status board says (`card.rs` draws it): its first page, and the
//! pages a click on a part of it opens beside it, read from the game's book of reference
//! (`codex.rs`) and the position shown. Plain data, with no Bevy systems in it: the same book and
//! the same position always say the same, and the card is drawn again only when what it says
//! changes.
//!
//! **The book says what things are, the position how they stand now**: a piece's cost is the
//! position's where it lists the piece, else what its card prints; a book is open once the
//! position says the seat has it. Nothing here reads a key of any game's view by name: the book
//! names them all.
//!
//! Without a book (a game whose look names none, or one not read yet), the card says the seat's
//! details alone (Bingle's ADR 0172): its pieces and its rows, with nothing to open.

use std::collections::BTreeSet;

use bevy::prelude::Color;
use serde_json::Value;

use super::Plaque;
use crate::appearance::{Appearances, StatusLook};
use crate::codex::{self, Codex, Entry, Fact, Folio, Id, Is, Measure, Section, Show};
use crate::net::api::{Position, SeatDetail};
use crate::table::Table;

/// A page beside the card: what a click on a part of the card opens.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Place {
    /// An entry of the book.
    Entry(Id),
    /// A section the book sets apart, by its id.
    Section(String),
    /// Everything the rulebook settles about the faction, entry by entry.
    Rulings,
}

/// The picture beside a name.
#[derive(Debug, Clone, PartialEq)]
pub enum Picture {
    /// An emblem of the look's, drawn as it is.
    Emblem(String),
    /// A piece's portrait, square.
    Portrait(String),
}

impl Picture {
    pub fn file(&self) -> &str {
        match self {
            Picture::Emblem(file) | Picture::Portrait(file) => file,
        }
    }
}

/// A seat's card: its first page.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub seat: u32,
    pub color: String,
    pub paint: Color,
    pub title: String,
    /// Who sits there; none while it is open.
    pub player: Option<String>,
    pub yours: bool,
    /// A line about it.
    pub words: String,
    pub parts: Vec<Part>,
}

/// A part of the card under a title, with how many of it are done where that is known.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub title: String,
    pub tally: Option<(u32, u32)>,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Rules(Vec<Rule>),
    Pieces(Vec<Tile>),
    Books(Vec<Cover>),
    Tasks(Vec<Task>),
    Held(Vec<Held>),
    Links(Vec<Link>),
    Writs(Vec<Writ>),
}

impl Body {
    fn is_empty(&self) -> bool {
        match self {
            Body::Rules(all) => all.is_empty(),
            Body::Pieces(all) => all.is_empty(),
            Body::Books(all) => all.is_empty(),
            Body::Tasks(all) => all.is_empty(),
            Body::Held(all) => all.is_empty(),
            Body::Links(all) => all.is_empty(),
            Body::Writs(all) => all.is_empty(),
        }
    }
}

/// Words written on the card as they are, and the picture that follows them, if any.
#[derive(Debug, Clone, PartialEq)]
pub struct Writ {
    pub words: String,
    pub picture: Option<Picture>,
}

/// An ability in full: its name, when it can be used and what it does, and what the position
/// says of it now.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub to: Option<Place>,
    pub picture: Option<Picture>,
    pub name: String,
    pub timing: String,
    pub words: String,
    pub note: String,
}

/// A piece's tile: its portrait, what one costs and how strong it is, how many of it are on the
/// table, lost and left, and who holds some of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub to: Option<Place>,
    pub name: String,
    pub portrait: Option<String>,
    pub cost: Option<String>,
    pub strength: Option<String>,
    pub pips: Option<Pips>,
    pub captors: Vec<Captor>,
}

/// A seat that holds some of a piece of another's (`captives.rs`): its paint, its emblem where
/// the look has one for it, and how many it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Captor {
    pub paint: Color,
    pub emblem: Option<String>,
    pub count: u32,
}

/// How many of a piece are out of the pool, how many of them lost, and how many are left in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pips {
    pub out: u32,
    pub lost: u32,
    pub left: u32,
}

impl Pips {
    /// Those of a piece the position says this of, where the game's book says how to count them.
    pub fn of(book: &Codex, live: &Value) -> Option<Pips> {
        let stock = book.measure(Measure::Stock)?;
        let n = |key: &str| {
            live[key]
                .as_u64()
                .map(|n| n.min(u64::from(u32::MAX)) as u32)
        };
        let of = n(&stock.of)?;
        let left = n(&stock.key)?.min(of);
        let lost = book
            .facts
            .iter()
            .filter(|f| f.is == Measure::Lost)
            .filter_map(|f| n(&f.key))
            .fold(0, u32::saturating_add)
            .min(of - left);
        (of > 0).then_some(Pips {
            out: of - left - lost,
            lost,
            left,
        })
    }

    pub fn all(self) -> u32 {
        self.out + self.lost + self.left
    }
}

/// A book on the shelf: open once the seat has it. One the position says nothing of is open:
/// nothing keeps it shut.
#[derive(Debug, Clone, PartialEq)]
pub struct Cover {
    pub to: Option<Place>,
    pub name: String,
    pub picture: Option<Picture>,
    pub open: bool,
    /// What the position says of it now (used, for a while worth nothing).
    pub note: String,
}

/// A task and whether it is done, and the book that lies on it where one does.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub to: Option<Place>,
    pub name: String,
    pub words: String,
    pub done: Option<bool>,
    pub laid: Option<Laid>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    pub to: Option<Place>,
    pub name: String,
    pub picture: Option<Picture>,
}

/// Pieces of one kind and color the seat holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub to: Option<Place>,
    pub name: String,
    pub portrait: Option<String>,
    /// Whose they are: the paint, and the name.
    pub paint: Color,
    pub whose: String,
    pub count: u32,
    pub of: Option<u32>,
}

/// A way on to another page: its name, the same in short, what it is, how it stands and what is
/// said of it here.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub to: Place,
    pub name: String,
    pub brief: String,
    pub kind: String,
    pub picture: Option<Picture>,
    pub done: Option<bool>,
    pub note: String,
    /// For a piece the position counts, how many are out and left.
    pub pips: Option<Pips>,
}

/// A page beside the card.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub place: Place,
    pub name: String,
    pub kind: String,
    pub art: Art,
    /// For a piece the position counts, how many are out and left: under its portrait.
    pub pips: Option<Pips>,
    /// And who holds some of it: on its portrait.
    pub captors: Vec<Captor>,
    /// How it stands, in a word or two: "Earned" or "Not yet earned", and whether it is; or
    /// where it is ("Available", the places it stands), which is neither.
    pub state: Option<(String, Option<bool>)>,
    /// What the position says of it now.
    pub note: String,
    pub timing: String,
    pub cells: Vec<Cell>,
    pub blocks: Vec<Block>,
}

/// The large picture at the head of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum Art {
    None,
    Portrait(String),
    Cover(Option<Picture>, bool),
    Emblem(Picture),
    /// A picture of the look's across the page, as tall as it is.
    Wide(String),
}

/// A fact of a piece: its figure, what it is called and what it means; `printed` what its card
/// says where the position says another.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub is: Measure,
    pub label: String,
    pub figure: String,
    pub note: String,
    pub printed: Option<String>,
}

/// A part of a page, down its length.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// The rule as it is written, lettered on the look's page.
    Written(Vec<String>),
    /// Paragraphs of words.
    Words(Vec<String>),
    /// An ability or another rule by name, with what it lists.
    Ability {
        name: String,
        timing: String,
        words: String,
        lines: Vec<String>,
    },
    /// Words that explain a figure, after what it is of.
    Figure {
        of: String,
        words: String,
    },
    /// Lines of words under a title, numbered where they are steps.
    Lines {
        title: String,
        steps: bool,
        lines: Vec<String>,
    },
    Links {
        title: String,
        links: Vec<Link>,
    },
    /// Rulings under a bar that a click unfolds: `key` is what it is remembered by, and `to`
    /// the page they are of, where this is another.
    Fold {
        key: String,
        title: String,
        open: bool,
        rulings: Vec<Ruled>,
        to: Option<Link>,
    },
    /// Advice, each with its page of the rulebook where it has one.
    Tips(Vec<(String, Option<String>)>),
}

/// A ruling as it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Ruled {
    pub ask: String,
    pub say: String,
    /// The page of the rulebook, as the book cites it.
    pub page: Option<String>,
    /// How this game plays it, where that is worth saying.
    pub here: String,
}

/// What a card is read from.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub table: &'a Table,
    pub shown: &'a Position,
    pub book: Option<&'a Codex>,
    pub look: &'a StatusLook,
    pub appearances: &'a Appearances,
}

/// Something a section lists: its entry, and what the position says of it, where it does.
struct Item<'a> {
    id: Id,
    entry: &'a Entry,
    live: Option<&'a Value>,
}

/// The key of what an item of a list says of where it is, in a few words.
const STATE: &str = "state";

/// The words of the client's own on the card.
pub const EARNED: &str = "Earned";
pub const NOT_EARNED: &str = "Not yet earned";
pub const DONE: &str = "Done";
pub const TO_DO: &str = "Still to do";
pub const RULINGS: &str = "Rulings & errata";
pub const ALL_RULINGS: &str = "All rulings & errata";

impl<'a> Reader<'a> {
    fn folio(&self, seat: u32) -> Option<(&'a str, &'a Folio)> {
        self.book?.folio_of(self.shown, seat)
    }

    /// The first color a seat plays, which its pieces' portraits are chosen by.
    fn color(&self, seat: u32) -> &'a str {
        self.table
            .info
            .seats
            .iter()
            .find(|d| d.seat == seat)
            .map_or("", |d| d.played().next().unwrap_or(&d.color))
    }

    fn seat_of_color(&self, color: &str) -> Option<&'a crate::net::api::SeatDef> {
        self.table
            .info
            .seats
            .iter()
            .find(|d| d.played().any(|c| c == color))
    }

    /// The seat at this table whose folio is `folio`: `seat`, whose card is open, if it is that
    /// seat's, else the first it is.
    fn seat_of_folio(&self, seat: u32, folio: &str) -> Option<u32> {
        std::iter::once(seat)
            .chain(self.table.info.seats.iter().map(|d| d.seat))
            .find(|s| self.folio(*s).is_some_and(|(key, _)| key == folio))
    }

    /// Whose an entry is read as: the seat of its folio where somebody plays it, else the seat
    /// whose card is open.
    fn whose(&self, seat: u32, id: &Id) -> u32 {
        id.folio
            .as_deref()
            .and_then(|f| self.seat_of_folio(seat, f))
            .unwrap_or(seat)
    }

    fn portrait(&self, seat: u32, id: &Id, entry: &Entry) -> Option<String> {
        if entry.piece.is_empty() {
            return None;
        }
        let color = self.color(self.whose(seat, id));
        self.appearances
            .piece_picture(&self.table.info.id, &entry.piece, color)
            .map(str::to_string)
    }

    /// The picture beside an entry's name: the look's own for it, else its portrait, else (for
    /// a book, whatever it bears on) that of the first piece it leads to, else the emblem of the
    /// seat whose folio it is in. A topic's own is a wide one, at the head of its page alone.
    fn picture(&self, seat: u32, id: &Id, entry: &Entry) -> Option<Picture> {
        if entry.is != Is::Topic
            && let Some(file) = self.look.card.picture(id.folio.as_deref(), &id.entry)
        {
            return Some(Picture::Emblem(file.clone()));
        }
        if let Some(file) = self.portrait(seat, id, entry) {
            return Some(Picture::Portrait(file));
        }
        if matches!(entry.is, Is::Book | Is::Ability)
            && let Some(book) = self.book
            && let Some(file) = entry
                .links
                .iter()
                .flat_map(|l| &l.entries)
                .filter_map(|to| book.entry(id.folio.as_deref().unwrap_or(""), to))
                .find_map(|(at, e)| self.portrait(seat, &at, e))
        {
            return Some(Picture::Portrait(file));
        }
        let color = self.color(self.whose(seat, id));
        self.look
            .emblems
            .get(color)
            .map(|file| Picture::Emblem(file.clone()))
    }

    // -----------------------------------------------------------------------------------------
    // The first page.

    /// The card of the seat whose plaque this is.
    pub fn card(&self, p: &Plaque) -> Card {
        let mut card = Card {
            seat: p.seat,
            color: p.color.clone(),
            paint: p.paint,
            title: p.label.clone(),
            player: p.player.clone(),
            yours: p.yours,
            words: String::new(),
            parts: Vec::new(),
        };
        let Some((key, folio)) = self.folio(p.seat) else {
            card.parts = self.details(p.seat);
            return card;
        };
        if !folio.title.is_empty() {
            card.title = folio.title.clone();
        }
        card.words = folio.words.clone();
        for part in folio
            .sections
            .iter()
            .filter(|s| !s.apart)
            .filter_map(|s| self.part(p.seat, key, s))
        {
            // Ways on that follow ways on are on one row with them.
            match (card.parts.last_mut().map(|p| &mut p.body), part.body) {
                (Some(Body::Links(had)), Body::Links(more)) => had.extend(more),
                (_, body) => card.parts.push(Part { body, ..part }),
            }
        }
        // The ways on to the pages set apart, and to every ruling, after the book's own.
        let mut on: Vec<Link> = folio
            .sections
            .iter()
            .filter(|s| s.apart && !self.items(p.seat, key, s).is_empty())
            .map(|s| Link {
                to: Place::Section(s.id.clone()),
                name: s.title.clone(),
                brief: s.title.clone(),
                kind: String::new(),
                picture: None,
                done: None,
                note: String::new(),
                pips: None,
            })
            .collect();
        let rulings: usize = self
            .rulings(p.seat, key, folio)
            .iter()
            .map(|(_, e)| e.rulings.len())
            .sum();
        if rulings > 0 {
            on.push(Link {
                to: Place::Rulings,
                name: ALL_RULINGS.into(),
                brief: ALL_RULINGS.into(),
                kind: String::new(),
                picture: None,
                done: None,
                note: rulings.to_string(),
                pips: None,
            });
        }
        if !on.is_empty() {
            match card.parts.last_mut().map(|p| &mut p.body) {
                Some(Body::Links(links)) => links.extend(on),
                _ => card.parts.push(Part {
                    title: String::new(),
                    tally: None,
                    body: Body::Links(on),
                }),
            }
        }
        card
    }

    /// Every entry the rulebook settles something about that bears on a seat: those its card
    /// lists, with whatever it has taken up and the map it stands on among them, then the rest
    /// of its folio's.
    fn rulings(&self, seat: u32, key: &str, folio: &Folio) -> Vec<(Id, &'a Entry)> {
        let Some(book) = self.book else {
            return Vec::new();
        };
        let listed = folio
            .sections
            .iter()
            .filter(|s| !s.apart)
            .flat_map(|s| self.items(seat, key, s))
            .map(|i| (i.id, i.entry));
        let mut out: Vec<(Id, &Entry)> = Vec::new();
        for (id, entry) in listed.chain(book.rulings(key)) {
            if !entry.rulings.is_empty() && !out.iter().any(|(had, _)| *had == id) {
                out.push((id, entry));
            }
        }
        out
    }

    /// What a section lists: the items the position gives, each with its entry (one the book
    /// does not know is left out), or the entries the section names where the position lists none.
    fn items(&self, seat: u32, folio: &str, section: &Section) -> Vec<Item<'a>> {
        let Some(book) = self.book else {
            return Vec::new();
        };
        let listed = if !section.view.is_empty() {
            self.shown.view_seat_items(seat, &section.view)
        } else if !section.table.is_empty() {
            self.shown.view_items(&section.table)
        } else {
            Vec::new()
        };
        let found: Vec<Item> = listed
            .into_iter()
            .filter_map(|(id, live)| {
                let (id, entry) = book.entry(folio, id)?;
                Some(Item {
                    id,
                    entry,
                    live: Some(live),
                })
            })
            .take(codex::MOST_LISTED)
            .collect();
        if !found.is_empty() {
            return found;
        }
        section
            .entries
            .iter()
            .filter_map(|id| book.entry(folio, id))
            .map(|(id, entry)| Item {
                id,
                entry,
                live: None,
            })
            .collect()
    }

    fn part(&self, seat: u32, folio: &str, section: &Section) -> Option<Part> {
        let items = || self.items(seat, folio, section).into_iter();
        let body = match section.show {
            Show::Rules => Body::Rules(items().map(|i| self.rule(seat, section, &i)).collect()),
            Show::Pieces => Body::Pieces(items().map(|i| self.tile(seat, &i)).collect()),
            Show::Books => Body::Books(items().map(|i| self.cover(seat, section, &i)).collect()),
            Show::Tasks => Body::Tasks(items().map(|i| self.task(seat, folio, &i)).collect()),
            Show::Held => Body::Held(self.held(seat, &section.detail)),
            Show::Links => Body::Links(items().map(|i| self.link(seat, section, &i)).collect()),
            Show::Words => Body::Writs(items().filter_map(|i| self.writ(&i)).collect()),
            Show::Unknown => return None,
        };
        if body.is_empty() {
            return None;
        }
        // How many are done, of how many there can be.
        let tally = |done: Vec<Option<bool>>| {
            let known: Vec<bool> = done.into_iter().flatten().collect();
            let all = match (known.len() as u32, section.of) {
                (known, 0) => known,
                (known, of) => known.min(of),
            };
            let had = known.iter().filter(|d| **d).count() as u32;
            (all > 0).then_some((had.min(all), all))
        };
        let tally = match &body {
            Body::Books(_) => tally(items().map(|i| done(i.live)).collect()),
            Body::Tasks(all) => tally(all.iter().map(|t| t.done).collect()),
            _ => None,
        };
        Some(Part {
            title: section.title.clone(),
            tally,
            body,
        })
    }

    fn rule(&self, seat: u32, section: &Section, i: &Item) -> Rule {
        Rule {
            to: Some(Place::Entry(i.id.clone())),
            picture: self.picture(seat, &i.id, i.entry),
            name: i.entry.name.clone(),
            timing: i.entry.timing.clone(),
            words: i.entry.words.first().cloned().unwrap_or_default(),
            note: said(i.live, section.note()),
        }
    }

    /// An entry's first paragraph, and the look's picture for it; none where it has no words.
    fn writ(&self, i: &Item) -> Option<Writ> {
        let words = i.entry.words.first().filter(|w| !w.is_empty())?.clone();
        let picture = self
            .look
            .card
            .picture(i.id.folio.as_deref(), &i.id.entry)
            .map(|file| Picture::Emblem(file.clone()));
        Some(Writ { words, picture })
    }

    fn tile(&self, seat: u32, i: &Item) -> Tile {
        let figure = |is: Measure| {
            let fact = self.book?.measure(is)?;
            fact_of(i.entry, i.live, fact).map(|(figure, _)| figure)
        };
        Tile {
            to: Some(Place::Entry(i.id.clone())),
            name: i.entry.name.clone(),
            portrait: self.portrait(seat, &i.id, i.entry),
            cost: figure(Measure::Cost),
            strength: figure(Measure::Strength),
            pips: self.pips(i.live),
            captors: self.captors(seat, &i.entry.piece),
        }
    }

    /// Who holds some of seat `seat`'s pieces of a kind, and how many each: in the seats' order,
    /// by the detail the look names (`[captives]`).
    fn captors(&self, seat: u32, piece: &str) -> Vec<Captor> {
        let info = &self.table.info;
        let look = self.appearances.for_game(&info.id);
        let Some(said) = look.and_then(|l| l.captives.as_ref()) else {
            return Vec::new();
        };
        let Some(own) = info.seats.iter().find(|s| s.seat == seat) else {
            return Vec::new();
        };
        let others = info.seats.iter().map(|s| s.seat).filter(|s| *s != seat);
        crate::captives::captors(said, self.shown, others, (piece, &own.color))
            .into_iter()
            .filter_map(|(by, count)| {
                let color = &info.seats.iter().find(|s| s.seat == by)?.color;
                Some(Captor {
                    paint: self.appearances.seat_paint(&info.id, color, by),
                    emblem: self.look.emblems.get(color).cloned(),
                    count,
                })
            })
            .collect()
    }

    /// A piece by its kind, as the card of the seat that plays `color` has it: what one costs and how strong it
    /// is now. For somewhere it is only looked at: it leads nowhere, and does not say how many there are.
    pub fn piece_tile(&self, piece: &str, color: &str) -> Option<Tile> {
        let seat = self.seat_of_color(color)?.seat;
        let (key, folio) = self.folio(seat)?;
        let sections = folio.sections.iter().filter(|s| s.show == Show::Pieces);
        let item = sections
            .flat_map(|s| self.items(seat, key, s))
            .find(|i| i.entry.piece == piece)?;
        Some(Tile {
            to: None,
            pips: None,
            captors: Vec::new(),
            ..self.tile(seat, &item)
        })
    }

    /// How many of a piece are out, lost and left, where the position counts them.
    fn pips(&self, live: Option<&Value>) -> Option<Pips> {
        Pips::of(self.book?, live?)
    }

    fn cover(&self, seat: u32, section: &Section, i: &Item) -> Cover {
        Cover {
            to: Some(Place::Entry(i.id.clone())),
            name: i.entry.name.clone(),
            picture: self.picture(seat, &i.id, i.entry),
            open: done(i.live).unwrap_or(true),
            note: said(i.live, section.note()),
        }
    }

    /// A task: to do until the position says it is done. One the position does not list is
    /// neither.
    fn task(&self, seat: u32, folio: &str, i: &Item) -> Task {
        Task {
            to: Some(Place::Entry(i.id.clone())),
            name: i.entry.name.clone(),
            words: i.entry.words.first().cloned().unwrap_or_default(),
            done: i.live.map(|l| done(Some(l)).unwrap_or(false)),
            laid: self.laid(seat, folio, i.live),
        }
    }

    /// The book that lies on a task, as the position says (`tablet`: its `id`, else its
    /// `title`).
    fn laid(&self, seat: u32, folio: &str, live: Option<&Value>) -> Option<Laid> {
        let tablet = &live?["tablet"];
        if let Some((id, entry)) = tablet["id"]
            .as_str()
            .and_then(|id| self.book?.entry(folio, id))
        {
            return Some(Laid {
                picture: self.picture(seat, &id, entry),
                name: entry.name.clone(),
                to: Some(Place::Entry(id)),
            });
        }
        let title = tablet["title"].as_str().filter(|t| !t.trim().is_empty())?;
        Some(Laid {
            to: None,
            name: crate::chat::cut(title, codex::MOST_WORDS),
            picture: None,
        })
    }

    /// The pieces of a detail of the seat's of kind `pieces`, those it has any of, and the page
    /// of each: in the folio of the seat whose color they are.
    fn held(&self, seat: u32, detail: &str) -> Vec<Held> {
        self.shown
            .view_detail_pieces(seat, detail)
            .into_iter()
            .filter(|kind| kind.count > 0)
            .take(codex::MOST_LISTED)
            .map(|kind| {
                let owner = self.seat_of_color(&kind.color);
                let at = owner.map_or(seat, |d| d.seat);
                let entry = self
                    .folio(at)
                    .and_then(|(folio, _)| self.book?.entry(folio, &kind.piece));
                Held {
                    to: entry.as_ref().map(|(id, _)| Place::Entry(id.clone())),
                    name: entry.map_or_else(|| self.piece(&kind.piece), |(_, e)| e.name.clone()),
                    portrait: self
                        .appearances
                        .piece_picture(&self.table.info.id, &kind.piece, &kind.color)
                        .map(str::to_string),
                    paint: self
                        .appearances
                        .seat_paint(&self.table.info.id, &kind.color, at),
                    whose: owner.map_or_else(|| kind.color.clone(), |d| d.label.clone()),
                    count: kind.count,
                    of: kind.of,
                }
            })
            .collect()
    }

    /// A piece's label in the game's definition.
    fn piece(&self, id: &str) -> String {
        self.table
            .info
            .pieces
            .iter()
            .find(|d| d.id == id)
            .map_or_else(|| id.to_string(), |d| d.label.clone())
    }

    fn link(&self, seat: u32, section: &Section, i: &Item) -> Link {
        Link {
            to: Place::Entry(i.id.clone()),
            name: i.entry.name.clone(),
            brief: i.entry.brief().to_string(),
            kind: i.entry.kind.clone(),
            picture: self.picture(seat, &i.id, i.entry),
            done: None,
            note: said(i.live, section.note()),
            pips: self.pips(i.live),
        }
    }

    /// The seat's details as the parts of a card with no book: its pieces with their counts, and
    /// its rows as tasks, marked where they are done or not.
    fn details(&self, seat: u32) -> Vec<Part> {
        self.shown
            .view_details(seat)
            .into_iter()
            .filter_map(|detail| match detail {
                SeatDetail::Pieces { label, pieces } => {
                    let held: Vec<Held> = pieces
                        .iter()
                        .map(|kind| {
                            let owner = self.seat_of_color(&kind.color);
                            Held {
                                to: None,
                                name: self.piece(&kind.piece),
                                portrait: self
                                    .appearances
                                    .piece_picture(&self.table.info.id, &kind.piece, &kind.color)
                                    .map(str::to_string),
                                paint: self.appearances.seat_paint(
                                    &self.table.info.id,
                                    &kind.color,
                                    owner.map_or(seat, |d| d.seat),
                                ),
                                whose: owner
                                    .map_or_else(|| kind.color.clone(), |d| d.label.clone()),
                                count: kind.count,
                                of: kind.of,
                            }
                        })
                        .collect();
                    (!held.is_empty()).then_some(Part {
                        title: label,
                        tally: None,
                        body: Body::Held(held),
                    })
                }
                SeatDetail::Rows { label, rows } => {
                    let known = rows.iter().filter(|r| r.done.is_some()).count() as u32;
                    let done = rows.iter().filter(|r| r.done == Some(true)).count() as u32;
                    (!rows.is_empty()).then_some(Part {
                        title: label,
                        tally: (known > 0).then_some((done, known)),
                        body: Body::Tasks(
                            rows.into_iter()
                                .map(|r| Task {
                                    to: None,
                                    name: r.text,
                                    words: r.note,
                                    done: r.done,
                                    laid: None,
                                })
                                .collect(),
                        ),
                    })
                }
                SeatDetail::Seat { .. } => None,
            })
            .collect()
    }

    // -----------------------------------------------------------------------------------------
    // The pages beside it.

    /// The page at `place` of the card of seat `seat`, with these rulings unfolded; none where
    /// the book has nothing there.
    pub fn page(&self, seat: u32, place: &Place, unfolded: &BTreeSet<String>) -> Option<Page> {
        let book = self.book?;
        let (key, folio) = self.folio(seat)?;
        match place {
            Place::Entry(id) => self.entry_page(seat, key, id, unfolded),
            Place::Section(id) => {
                let section = folio.sections.iter().find(|s| s.apart && s.id == *id)?;
                let links: Vec<Link> = self
                    .items(seat, key, section)
                    .iter()
                    .map(|i| self.link(seat, section, i))
                    .collect();
                let mut blocks = Vec::new();
                if !section.words.is_empty() {
                    blocks.push(Block::Words(vec![section.words.clone()]));
                }
                // What they are, each kind under a heading of its own, in the order they come.
                let mut kinds: Vec<String> = Vec::new();
                for link in &links {
                    if !kinds.contains(&link.kind) {
                        kinds.push(link.kind.clone());
                    }
                }
                for kind in kinds {
                    let of: Vec<Link> = links
                        .iter()
                        .filter(|l| l.kind == kind)
                        .cloned()
                        .map(|l| Link {
                            kind: String::new(),
                            ..l
                        })
                        .collect();
                    blocks.push(Block::Links {
                        title: book.kinds(&kind, of.len()),
                        links: of,
                    });
                }
                Some(Page {
                    place: place.clone(),
                    name: section.title.clone(),
                    kind: folio.title.clone(),
                    art: Art::None,
                    pips: None,
                    captors: Vec::new(),
                    state: None,
                    note: String::new(),
                    timing: String::new(),
                    cells: Vec::new(),
                    blocks,
                })
            }
            Place::Rulings => {
                let blocks: Vec<Block> = self
                    .rulings(seat, key, folio)
                    .into_iter()
                    .map(|(id, entry)| {
                        let fold = id.name();
                        Block::Fold {
                            open: unfolded.contains(&fold),
                            key: fold,
                            title: entry.name.clone(),
                            rulings: ruled(book, entry),
                            to: Some(Link {
                                name: entry.name.clone(),
                                brief: entry.brief().to_string(),
                                kind: entry.kind.clone(),
                                picture: self.picture(seat, &id, entry),
                                done: None,
                                note: String::new(),
                                pips: None,
                                to: Place::Entry(id),
                            }),
                        }
                    })
                    .collect();
                (!blocks.is_empty()).then(|| Page {
                    place: place.clone(),
                    name: ALL_RULINGS.into(),
                    kind: folio.title.clone(),
                    art: Art::None,
                    pips: None,
                    captors: Vec::new(),
                    state: None,
                    note: String::new(),
                    timing: String::new(),
                    cells: Vec::new(),
                    blocks,
                })
            }
        }
    }

    /// What the position says of an entry now: an item of a list its folio's sections name, of
    /// the seat that plays the folio (a common entry: of the seat whose card is open).
    fn live(&self, seat: u32, id: &Id) -> Option<(&'a Section, &'a Value)> {
        let book = self.book?;
        let whose = match &id.folio {
            Some(folio) => self.seat_of_folio(seat, folio)?,
            None => seat,
        };
        let (key, folio) = self.folio(whose)?;
        let of = |section: &&'a Section| {
            let listed = if !section.view.is_empty() {
                self.shown.view_seat_items(whose, &section.view)
            } else if !section.table.is_empty() {
                self.shown.view_items(&section.table)
            } else {
                Vec::new()
            };
            listed
                .into_iter()
                .find(|(item, _)| book.entry(key, item).is_some_and(|(at, _)| at == *id))
                .map(|(_, live)| (*section, live))
        };
        folio.sections.iter().find_map(|s| of(&s))
    }

    /// A piece's facts: what it costs and how strong it is always, the rest where the position
    /// says, a count only while it is more than none.
    fn cells(&self, entry: &Entry, live: Option<&Value>) -> Vec<Cell> {
        let Some(book) = self.book else {
            return Vec::new();
        };
        book.facts
            .iter()
            .filter_map(|fact| {
                let (mut figure, words) = fact_of(entry, live, fact)?;
                match fact.is {
                    Measure::Stock => {
                        let of = live?[&fact.of].as_u64()?;
                        figure = format!("{figure} of {of}");
                    }
                    Measure::Count | Measure::Lost if figure == "0" => return None,
                    _ => {}
                }
                let printed = entry
                    .printed
                    .get(&fact.key)
                    .filter(|p| live.is_some_and(|l| !l[&fact.key].is_null()) && **p != figure)
                    .filter(|_| words.is_none())
                    .cloned();
                Some(Cell {
                    is: fact.is,
                    label: fact.label.clone(),
                    figure,
                    note: fact.note.clone(),
                    printed,
                })
            })
            .collect()
    }

    fn entry_page(
        &self,
        seat: u32,
        folio: &str,
        id: &Id,
        unfolded: &BTreeSet<String>,
    ) -> Option<Page> {
        let book = self.book?;
        let entry = book.at(id)?;
        // Its links are its own folio's.
        let within = id.folio.as_deref().unwrap_or(folio);
        let found = self.live(seat, id);
        let live = found.map(|(_, live)| live);
        let picture = self.picture(seat, id, entry);
        let done = match entry.is {
            Is::Task => live.map(|l| done(Some(l)).unwrap_or(false)),
            _ => done(live),
        };
        let state = match (done, found) {
            (Some(d), _) => {
                let words = match (entry.is, d) {
                    (Is::Task, true) => DONE,
                    (Is::Task, false) => TO_DO,
                    (_, true) => EARNED,
                    (_, false) => NOT_EARNED,
                };
                Some((words.to_string(), Some(d)))
            }
            // Where it is, in the position's own words; else one on a page set apart is no
            // seat's, and stands as that page says.
            (None, Some((section, live))) => match said(Some(live), STATE) {
                words if !words.is_empty() => Some((words, None)),
                _ => section.apart.then(|| (section.title.clone(), None)),
            },
            _ => None,
        };
        let art = match entry.is {
            Is::Piece => self
                .portrait(seat, id, entry)
                .map_or(Art::None, Art::Portrait),
            Is::Book => Art::Cover(picture.clone(), done.unwrap_or(true)),
            Is::Ability | Is::Task => picture.clone().map_or(Art::None, Art::Emblem),
            Is::Topic => self
                .look
                .card
                .picture(id.folio.as_deref(), &id.entry)
                .map_or(Art::None, |file| Art::Wide(file.clone())),
        };

        // The position's lines, else those its card prints.
        let lists: Vec<Block> = book
            .lists
            .iter()
            .filter_map(|list| {
                let now = live.map_or_else(Vec::new, |l| counted(codex::lines(l, &list.key)));
                let lines = if now.is_empty() {
                    entry.lists.get(&list.key).cloned().unwrap_or_default()
                } else {
                    now
                };
                (!lines.is_empty()).then(|| Block::Lines {
                    title: list.title.clone(),
                    steps: list.steps,
                    lines,
                })
            })
            .collect();

        // How it stands now: first of all on a topic's page, after its abilities on any other's.
        let (mut blocks, lists) = match entry.is {
            Is::Topic => (lists, Vec::new()),
            _ => (Vec::new(), lists),
        };
        match entry.is {
            // The rule as its card has it, on the page; what is said of it after.
            Is::Book | Is::Ability | Is::Task => {
                let (written, more) = entry.words.split_at(entry.words.len().min(1));
                if !written.is_empty() {
                    blocks.push(Block::Written(written.to_vec()));
                }
                if !more.is_empty() {
                    blocks.push(Block::Words(more.to_vec()));
                }
            }
            Is::Piece | Is::Topic => {
                if !entry.words.is_empty() {
                    blocks.push(Block::Words(entry.words.clone()));
                }
            }
        }
        for fact in &book.facts {
            if let Some((_, Some(words))) = fact_of(entry, live, fact) {
                blocks.push(Block::Figure {
                    of: fact.label.clone(),
                    words: sentence(&words),
                });
            }
        }
        for rule in &entry.rules {
            blocks.push(Block::Ability {
                name: rule.name.clone(),
                timing: rule.timing.clone(),
                words: rule.words.clone(),
                lines: rule.lines.clone(),
            });
        }
        blocks.extend(lists);
        if let Some(laid) = self.laid(seat, within, live)
            && let Some(to) = laid.to
        {
            blocks.push(Block::Links {
                title: "What lies on it".into(),
                links: vec![Link {
                    to,
                    brief: laid.name.clone(),
                    name: laid.name,
                    kind: String::new(),
                    picture: laid.picture,
                    done: None,
                    note: String::new(),
                    pips: None,
                }],
            });
        }
        for links in &entry.links {
            let links = Block::Links {
                title: links.title.clone(),
                links: links
                    .entries
                    .iter()
                    .filter_map(|to| book.entry(within, to))
                    .map(|(to, e)| {
                        let live = self.live(seat, &to).map(|(_, live)| live);
                        Link {
                            name: e.name.clone(),
                            brief: e.brief().to_string(),
                            kind: if e.timing.is_empty() {
                                e.kind.clone()
                            } else {
                                e.timing.clone()
                            },
                            picture: self.picture(seat, &to, e),
                            done: match e.is {
                                Is::Book => self::done(live),
                                _ => None,
                            },
                            note: String::new(),
                            pips: self.pips(live),
                            to: Place::Entry(to),
                        }
                    })
                    .collect(),
            };
            if !matches!(&links, Block::Links { links, .. } if links.is_empty()) {
                blocks.push(links);
            }
        }
        if !entry.rulings.is_empty() {
            let fold = id.name();
            blocks.push(Block::Fold {
                open: unfolded.contains(&fold),
                key: fold,
                title: RULINGS.into(),
                rulings: ruled(book, entry),
                to: None,
            });
        }
        if !entry.tips.is_empty() {
            blocks.push(Block::Tips(
                entry
                    .tips
                    .iter()
                    .map(|t| (t.say.clone(), book.cite(t.page)))
                    .collect(),
            ));
        }
        Some(Page {
            place: Place::Entry(id.clone()),
            name: entry.name.clone(),
            kind: entry.kind.clone(),
            art,
            pips: self.pips(live),
            captors: match entry.is {
                Is::Piece => self.captors(self.whose(seat, id), &entry.piece),
                _ => Vec::new(),
            },
            state,
            note: found.map_or_else(String::new, |(section, live)| {
                said(Some(live), section.note())
            }),
            timing: entry.timing.clone(),
            cells: match entry.is {
                Is::Piece => self.cells(entry, live),
                _ => Vec::new(),
            },
            blocks,
        })
    }
}

/// A fact of an entry as a figure and the words that go with it (`codex::figure`): the
/// position's now, else its card's.
fn fact_of(entry: &Entry, live: Option<&Value>, fact: &Fact) -> Option<(String, Option<String>)> {
    let short = entry.short.get(&fact.key).map(String::as_str);
    live.and_then(|l| codex::figure(&l[&fact.key], short))
        .or_else(|| {
            let printed = entry.printed.get(&fact.key)?;
            codex::figure(&Value::String(printed.clone()), short)
        })
        .or_else(|| short.map(|s| (s.to_string(), None)))
}

/// Whether the position says an item is done.
fn done(live: Option<&Value>) -> Option<bool> {
    live?["done"].as_bool()
}

/// What an item of the position says under `key`.
fn said(live: Option<&Value>, key: &str) -> String {
    live.and_then(|l| l[key].as_str())
        .map(|s| crate::chat::cut(s, codex::MOST_WORDS))
        .unwrap_or_default()
}

/// Words that begin a sentence: the first letter a capital.
fn capital(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// Words as a sentence: a capital first, a full stop last where they end with nothing.
fn sentence(words: &str) -> String {
    let mut out = capital(words.trim_end());
    if out.ends_with(|c: char| c.is_alphanumeric() || c == ')') {
        out.push('.');
    }
    out
}

/// Lines as they are shown: each beginning with a capital, those that say the same said once,
/// and how many times: "In the hills ×3".
fn counted(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for line in lines {
        match out.iter_mut().find(|(l, _)| *l == line) {
            Some((_, n)) => *n += 1,
            None => out.push((line, 1)),
        }
    }
    out.into_iter()
        .map(|(line, n)| match n {
            1 => capital(&line),
            n => format!("{} ×{n}", capital(&line)),
        })
        .collect()
}

/// An entry's rulings as they are shown, each with its page.
fn ruled(book: &Codex, entry: &Entry) -> Vec<Ruled> {
    entry
        .rulings
        .iter()
        .map(|r| Ruled {
            ask: r.ask.clone(),
            say: r.say.clone(),
            page: book.cite(r.page),
            here: r.here.clone(),
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::appearance::Appearance;
    use crate::codex::tests::codex;
    use crate::net::api::GameInfo;
    use serde_json::json;

    /// The made-up game's look: portraits, emblems, and a picture for one of its books.
    const LOOK: &str = r#"
        games = ["g"]
        [seats.red]
        paint = [0.8, 0.1, 0.1]
        [pieces.boy]
        model = "models/chess/king.glb"
        picture = "boy.png"
        pictures = { blue = "boy-blue.png" }
        [pieces.knight]
        model = "models/chess/king.glb"
        picture = "knight.png"
        [captives]
        detail = "held"
        [status]
        emblems = { red = "red.png", blue = "blue.png" }
        [status.card]
        codex = "guide/book.json"
        [status.card.pictures]
        "red/flame" = "flame.png"
        ability = "ability.png"
        board = "board.png"
    "#;

    pub fn seats() -> serde_json::Value {
        json!({
            "1": {
                "house": "red",
                "gifts": [],
                "pieces": [
                    {"id": "page-boy", "cost": 1, "might": "0", "left": 2, "all": 6, "out": 3, "lost": 1,
                        "where": ["in the hills", "in the hills", "by the sea"]},
                    {"id": "knight", "cost": 2, "might": "4 \u{2014} one for each book", "left": 1, "all": 1, "out": 0,
                        "steps": ["Stand.", "Pay."]},
                    {"id": "a piece of tomorrow's"}
                ],
                "books": [
                    {"id": "embers", "done": true, "note": "used this round"},
                    {"id": "flame", "done": false}
                ],
                "tasks": [
                    {"id": "t-burn", "done": true, "tablet": {"id": "embers", "title": "Embers"}},
                    {"id": "t-wait"}
                ],
                "details": [
                    {"id": "held", "label": "Held", "kind": "pieces", "pieces": [
                        {"piece": "boy", "color": "blue", "count": 2},
                        {"piece": "knight", "color": "blue", "count": 0}
                    ]},
                    {"id": "deeds", "label": "Deeds", "kind": "rows", "rows": [
                        {"text": "Sang", "done": true, "note": "badly"}, {"text": "Danced", "done": false}, {"text": "Ate"}
                    ]}
                ]
            },
            "2": {"house": "blue"}
        })
    }

    /// The made-up game as it is watched, with its look and its book.
    pub struct Made {
        pub table: Table,
        pub appearances: Appearances,
        pub book: Codex,
    }

    impl Made {
        fn new(view: serde_json::Value) -> Self {
            let mut table = Table::new(crate::net::session::Opened {
                room_code: "ROOM".into(),
                info: GameInfo {
                    id: "g".into(),
                    seats: serde_json::from_value(json!([
                        {"seat": 1, "label": "North", "color": "red"},
                        {"seat": 2, "label": "South", "color": "blue"}
                    ]))
                    .unwrap(),
                    pieces: serde_json::from_value(json!([
                        {"type": "boy", "label": "Boy"}, {"type": "knight", "label": "Knight"}
                    ]))
                    .unwrap(),
                    ..GameInfo::default()
                },
                game: serde_json::from_str(
                    r#"{"room_code": "ROOM", "game_def_id": "g", "status": "active",
                        "seats": [{"seat": 1, "color": "red", "name": "Ann", "yours": true},
                                  {"seat": 2, "color": "blue", "name": "Bo"}]}"#,
                )
                .unwrap(),
                state: serde_json::from_str(
                    r#"{"state": {"cells": {}}, "status": "active", "move_seq": 4, "impulse_seat": 2}"#,
                )
                .unwrap(),
                bots: Vec::new(),
                factions: Default::default(),
            });
            table.state.state.ext = json!({ "view": view });
            Made {
                table,
                appearances: Appearances(vec![Appearance::parse(LOOK).unwrap()]),
                book: codex(),
            }
        }

        fn reader(&self, book: bool) -> Reader<'_> {
            Reader {
                table: &self.table,
                shown: &self.table.state.state,
                book: book.then_some(&self.book),
                look: self
                    .appearances
                    .for_game("g")
                    .unwrap()
                    .status
                    .as_ref()
                    .unwrap(),
                appearances: &self.appearances,
            }
        }

        fn plaque(&self, seat: u32) -> Plaque {
            let look = self.appearances.for_game("g").unwrap();
            crate::status_board::sheet(
                &self.table,
                &self.table.state.state,
                look,
                look.status.as_ref().unwrap(),
                &self.appearances,
            )
            .plaques
            .into_iter()
            .find(|p| p.seat == seat)
            .unwrap()
        }
    }

    pub fn made() -> Made {
        Made::new(json!({
            "seats": seats(),
            "board": [{"id": "board", "note": "Two squares flooded.", "where": ["b2", "a1"]}],
            "shop": {"wares": [{"id": "ink", "price": "2 coins"}, {"id": "servants"}, {"id": "chalk"}, {"id": "soap"}]}
        }))
    }

    fn entry(folio: Option<&str>, id: &str) -> Place {
        Place::Entry(Id {
            folio: folio.map(str::to_string),
            entry: id.into(),
        })
    }

    #[test]
    fn a_piece_says_who_holds_some_of_it_and_how_many() {
        let mut view = json!({ "seats": seats() });
        view["seats"]["2"]["details"] = json!([
            {"id": "held", "label": "Held", "kind": "pieces", "pieces": [
                {"piece": "boy", "color": "red", "count": 2},
                {"piece": "boy", "color": "blue", "count": 1}
            ]}
        ]);
        let made = Made::new(view);
        let reader = made.reader(true);
        let tile = reader.piece_tile("boy", "red").unwrap();
        assert!(tile.captors.is_empty(), "one only looked at does not say");
        let to = entry(None, "page-boy");
        let page = reader.page(1, &to, &Default::default()).unwrap();
        assert_eq!(page.captors.len(), 1);
        let by = &page.captors[0];
        assert_eq!((by.count, by.emblem.as_deref()), (2, Some("blue.png")));
        let to = entry(Some("red"), "knight");
        let knight = reader.page(1, &to, &Default::default()).unwrap();
        assert!(knight.captors.is_empty());
    }

    /// A piece shown elsewhere is what its seat's card shows of it, and leads nowhere.
    #[test]
    fn a_piece_is_told_of_elsewhere_as_on_its_seats_card() {
        let made = made();
        let boy = made.reader(true).piece_tile("boy", "red").unwrap();
        assert_eq!(
            (boy.name.as_str(), &boy.to, boy.pips),
            ("Page boy", &None, None)
        );
        assert_eq!(boy.portrait.as_deref(), Some("boy.png"));
        assert_eq!(
            (boy.cost.as_deref(), boy.strength.as_deref()),
            (Some("1"), Some("0"))
        );
        // As strong as it is now, not as its card prints it.
        let knight = made.reader(true).piece_tile("knight", "red").unwrap();
        assert_eq!(
            (knight.cost.as_deref(), knight.strength.as_deref()),
            (Some("2"), Some("4"))
        );
        // One its card does not list, a color nobody plays, and no book.
        assert_eq!(made.reader(true).piece_tile("boy", "blue"), None);
        assert_eq!(made.reader(true).piece_tile("boy", "green"), None);
        assert_eq!(made.reader(false).piece_tile("boy", "red"), None);
    }

    /// A section of words is written on the card: each entry's first paragraph, and the look's
    /// picture for it after it (none where the look gives none). The ways on to the pages set
    /// apart that follow it are set off by a rule with no title.
    #[test]
    fn words_are_written_on_the_card_and_what_follows_them_has_no_title() {
        let mut made = made();
        let red = made.book.folios.get_mut("red").unwrap();
        red.sections.push(codex::Section {
            id: "setup".into(),
            title: "Setup".into(),
            show: codex::Show::Words,
            entries: vec!["start".into(), "flame".into()],
            ..codex::Section::default()
        });
        let card = made.reader(true).card(&made.plaque(1));
        let titles: Vec<&str> = card.parts.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Ability", "Pieces", "Books", "Tasks", "Held", "More", "Setup", ""
            ]
        );
        let Body::Writs(writs) = &card.parts[6].body else {
            panic!("{:?}", card.parts[6].body);
        };
        assert_eq!(
            writs,
            &[
                Writ {
                    words: "With a match.".into(),
                    picture: None
                },
                Writ {
                    words: "Burns.".into(),
                    picture: Some(Picture::Emblem("flame.png".into()))
                },
            ]
        );
        let Body::Links(on) = &card.parts[7].body else {
            panic!("{:?}", card.parts[7].body);
        };
        assert_eq!(on.first().map(|l| l.name.as_str()), Some("For sale"));
    }

    /// The first page: each section the position or the book fills, in the book's order, with
    /// the position's figures; one shown a way the client does not know is left out, and the
    /// pages set apart and every ruling are led to at the end.
    #[test]
    fn the_first_page_says_what_the_seat_has_and_how_it_stands() {
        let made = made();
        let card = made.reader(true).card(&made.plaque(1));
        assert_eq!(
            (card.title.as_str(), card.words.as_str(), card.yours),
            ("House of Red", "It burns.", true)
        );
        assert_eq!(card.player.as_deref(), Some("Ann"));
        let titles: Vec<&str> = card.parts.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Ability", "Pieces", "Books", "Tasks", "Held", "More"]
        );
        // The position lists no abilities now: the book's own is shown.
        let Body::Rules(rules) = &card.parts[0].body else {
            panic!("rules");
        };
        assert_eq!(rules[0].name, "Kindle");
        assert_eq!(rules[0].timing, "Ongoing");
        assert_eq!(
            rules[0].picture,
            Some(Picture::Emblem("ability.png".into()))
        );

        let Body::Pieces(tiles) = &card.parts[1].body else {
            panic!("pieces");
        };
        assert_eq!(tiles.len(), 2, "one the book does not know is left out");
        let boy = &tiles[0];
        assert_eq!(boy.to, Some(entry(None, "page-boy")));
        assert_eq!(
            (
                boy.cost.as_deref(),
                boy.strength.as_deref(),
                boy.portrait.as_deref()
            ),
            (Some("1"), Some("0"), Some("boy.png"))
        );
        assert_eq!(
            boy.pips,
            Some(Pips {
                out: 3,
                lost: 1,
                left: 2
            })
        );
        assert_eq!(
            tiles[1].strength.as_deref(),
            Some("4"),
            "the number its words begin with"
        );
        assert!(boy.captors.is_empty(), "nobody holds one of its own");

        let books = &card.parts[2];
        assert_eq!(books.tally, Some((1, 2)));
        let Body::Books(covers) = &books.body else {
            panic!("books");
        };
        assert_eq!(
            (covers[0].open, covers[0].note.as_str()),
            (true, "used this round")
        );
        assert_eq!(
            covers[0].picture,
            Some(Picture::Portrait("knight.png".into())),
            "one with no picture has the portrait of the piece it bears on"
        );
        assert!(!covers[1].open);
        assert_eq!(
            covers[1].picture,
            Some(Picture::Emblem("flame.png".into())),
            "its own"
        );

        let tasks = &card.parts[3];
        assert_eq!(tasks.tally, Some((1, 2)));
        let Body::Tasks(all) = &tasks.body else {
            panic!("tasks");
        };
        assert_eq!(
            all[0].laid.as_ref().map(|l| (l.name.as_str(), &l.to)),
            Some(("Embers", &Some(entry(Some("red"), "embers"))))
        );
        assert_eq!(
            (all[1].done, &all[1].laid),
            (Some(false), &None),
            "one the position says nothing of is still to do"
        );

        let Body::Held(held) = &card.parts[4].body else {
            panic!("held");
        };
        assert_eq!(held.len(), 1, "none of a kind is not shown");
        assert_eq!(
            (
                held[0].name.as_str(),
                held[0].whose.as_str(),
                held[0].count,
                held[0].portrait.as_deref()
            ),
            ("Boy", "South", 2, Some("boy-blue.png")),
            "the other's, whose folio does not know it: by its label"
        );

        let Body::Links(links) = &card.parts[5].body else {
            panic!("links");
        };
        let on: Vec<(&str, &Place)> = links.iter().map(|l| (l.name.as_str(), &l.to)).collect();
        assert_eq!(
            on,
            [
                ("How it begins", &entry(Some("red"), "start")),
                ("The flooded board", &entry(None, "board")),
                ("For sale", &Place::Section("shop".into())),
                (ALL_RULINGS, &Place::Rulings),
            ],
            "ways on that follow ways on are one part, and what is apart is after them"
        );
        assert_eq!(
            (links[1].brief.as_str(), links[1].note.as_str()),
            ("The board", "Two squares flooded.")
        );
        assert_eq!(
            links[3].note, "4",
            "how many there are, the board's among them"
        );
    }

    /// A seat that took up a book beside its own has more to choose from, and can have no more
    /// than it could.
    #[test]
    fn a_count_is_of_how_many_can_be_had() {
        let mut view = seats();
        view["1"]["books"] = json!([
            {"id": "embers", "done": true}, {"id": "flame", "done": false}, {"id": "ink", "done": true}
        ]);
        let made = Made::new(json!({ "seats": view }));
        let card = made.reader(true).card(&made.plaque(1));
        let books = card.parts.iter().find(|p| p.title == "Books").unwrap();
        assert_eq!(books.tally, Some((2, 2)));
        let Body::Books(covers) = &books.body else {
            panic!("books");
        };
        assert_eq!(covers.len(), 3);
        // Nor does one that has more than it could count past them.
        let mut more = seats();
        more["1"]["books"] = json!([
            {"id": "embers", "done": true}, {"id": "flame", "done": true}, {"id": "ink", "done": true}
        ]);
        let made = Made::new(json!({ "seats": more }));
        let card = made.reader(true).card(&made.plaque(1));
        let books = card.parts.iter().find(|p| p.title == "Books").unwrap();
        assert_eq!(books.tally, Some((2, 2)));
        // One that can have more than there are has them all.
        let mut fewer = seats();
        fewer["1"]["books"] = json!([{"id": "embers", "done": false}]);
        let made = Made::new(json!({ "seats": fewer }));
        let card = made.reader(true).card(&made.plaque(1));
        let books = card.parts.iter().find(|p| p.title == "Books").unwrap();
        assert_eq!(books.tally, Some((0, 1)));
    }

    /// Two seats of one house: the card of each, and the pages beside it, say how that seat
    /// stands, not how the first of the two does.
    #[test]
    fn two_seats_of_one_folio_are_read_each_as_its_own() {
        let mut view = seats();
        view["2"] = json!({
            "house": "red",
            "pieces": [{"id": "knight", "cost": 5, "left": 0, "all": 1, "out": 1}],
            "books": [{"id": "embers", "done": false}]
        });
        let made = Made::new(json!({ "seats": view }));
        let reader = made.reader(true);
        for (seat, cost, earned) in [(1, "2", true), (2, "5", false)] {
            let of = |id: &str| {
                let at = entry(Some("red"), id);
                reader.page(seat, &at, &BTreeSet::new()).unwrap()
            };
            assert_eq!(of("knight").cells[0].figure, cost, "seat {seat}");
            assert_eq!(of("embers").state.map(|(_, had)| had), Some(Some(earned)));
        }
    }

    /// Where a piece is, in the position's own words, stands under its name, and is neither a good
    /// thing nor a bad one. What its card prints for a list stands in only where the position
    /// says nothing.
    #[test]
    fn a_piece_says_where_it_is_and_its_card_what_the_position_does_not() {
        let mut view = seats();
        view["1"]["pieces"][0]["state"] = "The Mill, The Ford".into();
        view["1"]["pieces"][0]["steps"] = json!([]);
        let mut made = Made::new(json!({ "seats": view }));
        let red = made.book.folios.get_mut("red").unwrap();
        let printed = [("steps".to_string(), vec!["As printed.".to_string()])];
        for id in ["knight", "page-boy"] {
            let entry = match red.entries.get_mut(id) {
                Some(entry) => entry,
                None => made.book.entries.get_mut(id).unwrap(),
            };
            entry.lists = printed.clone().into();
        }
        let steps = |id: &str| {
            let reader = made.reader(true);
            let (at, _) = made.book.entry("red", id).unwrap();
            let page = reader.page(1, &Place::Entry(at), &BTreeSet::new()).unwrap();
            let lines = page.blocks.iter().find_map(|b| match b {
                Block::Lines {
                    steps: true, lines, ..
                } => Some(lines.clone()),
                _ => None,
            });
            (page.state, lines.unwrap_or_default())
        };
        assert_eq!(
            steps("page-boy"),
            (
                Some(("The Mill, The Ford".into(), None)),
                vec!["As printed.".to_string()]
            )
        );
        assert_eq!(
            steps("knight"),
            (None, vec!["Stand.".to_string(), "Pay.".to_string()])
        );
    }

    /// A topic the look has a picture for shows it across its page, and only there: what leads
    /// to it has the seat's emblem, as one with no picture has.
    #[test]
    fn a_topics_own_picture_is_across_its_page() {
        let made = made();
        let reader = made.reader(true);
        let page = reader
            .page(1, &entry(None, "board"), &BTreeSet::new())
            .unwrap();
        assert_eq!(page.art, Art::Wide("board.png".into()));
        assert_eq!(page.note, "Two squares flooded.");
        assert_eq!(page.state, None, "nobody's to have");
        assert!(page.blocks.contains(&Block::Ability {
            name: "Who begins where".into(),
            timing: String::new(),
            words: String::new(),
            lines: vec!["Red: on the hill".into(), "Anybody else".into()]
        }));
        assert_eq!(
            page.blocks[0],
            Block::Lines {
                title: "Where they are".into(),
                steps: false,
                lines: vec!["B2".into(), "A1".into()]
            },
            "how it stands now comes first"
        );
        let start = reader
            .page(1, &entry(Some("red"), "start"), &BTreeSet::new())
            .unwrap();
        assert_eq!(start.art, Art::None);
        let card = reader.card(&made.plaque(1));
        let Some(Body::Links(links)) = card.parts.last().map(|p| &p.body) else {
            panic!("links");
        };
        assert_eq!(links[0].picture, links[1].picture);
        assert_ne!(links[1].picture, Some(Picture::Emblem("board.png".into())));
    }

    /// A game that has no book has its seat's details on the card, with nothing to open.
    #[test]
    fn without_a_book_the_card_says_the_seats_details() {
        let made = made();
        let card = made.reader(false).card(&made.plaque(1));
        assert_eq!((card.title.as_str(), card.words.as_str()), ("North", ""));
        let titles: Vec<&str> = card.parts.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Held", "Deeds"]);
        let Body::Held(held) = &card.parts[0].body else {
            panic!("pieces");
        };
        assert_eq!(held.len(), 2, "also those there are none of");
        assert!(held.iter().all(|h| h.to.is_none()));
        assert_eq!(card.parts[1].tally, Some((1, 2)));
        let Body::Tasks(rows) = &card.parts[1].body else {
            panic!("rows");
        };
        assert_eq!(
            (rows[0].name.as_str(), rows[0].words.as_str(), rows[0].done),
            ("Sang", "badly", Some(true))
        );
        assert_eq!(rows[2].done, None);
        assert!(
            made.reader(false)
                .page(1, &Place::Rulings, &BTreeSet::new())
                .is_none()
        );
        // A seat whose folio the book lacks is as one with no book.
        let mut view = seats();
        view["1"]["house"] = json!("green");
        let other = Made::new(json!({ "seats": view }));
        assert_eq!(other.reader(true).card(&other.plaque(1)).title, "North");
    }

    /// A piece's page: its facts as they stand, the words behind a figure, its abilities, what
    /// the position lists of it, and what bears on it.
    #[test]
    fn a_pieces_page_has_everything_about_it() {
        let made = made();
        let none = BTreeSet::new();
        let page = made
            .reader(true)
            .page(1, &entry(Some("red"), "knight"), &none)
            .unwrap();
        assert_eq!(
            (page.name.as_str(), page.kind.as_str()),
            ("Knight of Ash", "Knight")
        );
        assert_eq!(page.art, Art::Portrait("knight.png".into()));
        assert_eq!(page.state, None);
        let cells: Vec<(&str, &str, Option<&str>)> = page
            .cells
            .iter()
            .map(|c| (c.label.as_str(), c.figure.as_str(), c.printed.as_deref()))
            .collect();
        assert_eq!(
            cells,
            [
                ("Cost", "2", Some("3")),
                ("Might", "4", None),
                ("To place", "1 of 1", None)
            ],
            "what its card prints beside what it costs now; a count of none is not shown"
        );
        assert_eq!(
            page.blocks,
            [
                Block::Figure {
                    of: "Might".into(),
                    words: "One for each book.".into()
                },
                Block::Ability {
                    name: "Charge".into(),
                    timing: "Action: Cost 1".into(),
                    words: "Rides.".into(),
                    lines: Vec::new()
                },
                Block::Lines {
                    title: "Waking".into(),
                    steps: true,
                    lines: vec!["Stand.".into(), "Pay.".into()]
                },
                Block::Links {
                    title: "Books".into(),
                    links: vec![Link {
                        to: entry(Some("red"), "embers"),
                        name: "Embers".into(),
                        brief: "Embers".into(),
                        kind: "Ongoing (reaction)".into(),
                        picture: Some(Picture::Portrait("knight.png".into())),
                        done: Some(true),
                        note: String::new(),
                        pips: None,
                    }]
                },
            ]
        );
        // Lines that say the same are said once.
        let boy = made
            .reader(true)
            .page(1, &entry(None, "page-boy"), &none)
            .unwrap();
        assert!(boy.blocks.contains(&Block::Lines {
            title: "Where they are".into(),
            steps: false,
            lines: vec!["In the hills ×2".into(), "By the sea".into()]
        }));
        // One nobody plays is as its card prints it.
        let mut view = seats();
        view["1"]["house"] = json!("blue");
        view["1"]["pieces"] = json!(null);
        let other = Made::new(json!({ "seats": view }));
        let knight = other
            .reader(true)
            .page(1, &entry(Some("red"), "knight"), &none)
            .unwrap();
        let cells: Vec<(&str, &str)> = knight
            .cells
            .iter()
            .map(|c| (c.label.as_str(), c.figure.as_str()))
            .collect();
        assert_eq!(cells, [("Cost", "3"), ("Might", "n+1")]);
    }

    /// A book's page: the rule as it is written, when it may be used, the rulings folded until
    /// they are asked for, each with its page, and advice.
    #[test]
    fn a_books_page_has_its_rule_and_its_rulings() {
        let made = made();
        let at = entry(Some("red"), "embers");
        let shut = made.reader(true).page(1, &at, &BTreeSet::new()).unwrap();
        assert_eq!(shut.state, Some((EARNED.into(), Some(true))));
        assert_eq!(shut.note, "used this round");
        assert_eq!(
            shut.art,
            Art::Cover(Some(Picture::Portrait("knight.png".into())), true)
        );
        assert_eq!(shut.blocks[0], Block::Written(vec!["Glow on.".into()]));
        let fold = |page: &Page| {
            page.blocks
                .iter()
                .find_map(|b| match b {
                    Block::Fold {
                        key, open, rulings, ..
                    } => Some((key.clone(), *open, rulings.clone())),
                    _ => None,
                })
                .unwrap()
        };
        let (key, open, rulings) = fold(&shut);
        assert!(!open);
        assert_eq!(
            rulings[0],
            Ruled {
                ask: "In the rain?".into(),
                say: "No.".into(),
                page: Some("Book p. 12".into()),
                here: "It never rains here.".into()
            }
        );
        assert_eq!(rulings[1].page, None);
        let unfolded = made
            .reader(true)
            .page(1, &at, &BTreeSet::from([key]))
            .unwrap();
        assert!(fold(&unfolded).1);
        assert_eq!(
            unfolded.blocks.last(),
            Some(&Block::Tips(vec![(
                "Keep some dry.".into(),
                Some("Book p. 3".into())
            )]))
        );
        let flame = made
            .reader(true)
            .page(1, &entry(Some("red"), "flame"), &BTreeSet::new())
            .unwrap();
        assert_eq!(flame.state, Some((NOT_EARNED.into(), Some(false))));
    }

    /// A task's page has what lies on it; one whose words go on has the rest after the page.
    #[test]
    fn a_tasks_page_leads_to_the_book_that_lies_on_it() {
        let made = made();
        let none = BTreeSet::new();
        let done = made
            .reader(true)
            .page(1, &entry(Some("red"), "t-burn"), &none)
            .unwrap();
        assert_eq!(done.state, Some((DONE.into(), Some(true))));
        assert!(done.blocks.iter().any(|b| matches!(
            b,
            Block::Links { title, links } if title == "What lies on it" && links[0].name == "Embers"
        )));
        let waiting = made
            .reader(true)
            .page(1, &entry(Some("red"), "t-wait"), &none)
            .unwrap();
        assert_eq!(waiting.state, Some((TO_DO.into(), Some(false))));
    }

    /// A page set apart is told from a part of the card that has the same id.
    #[test]
    fn a_page_set_apart_is_the_one_its_button_names() {
        let mut made = made();
        let red = made.book.folios.get_mut("red").unwrap();
        let shop = red.sections.iter_mut().find(|s| s.apart).unwrap();
        shop.id = "more".into();
        let page = made
            .reader(true)
            .page(1, &Place::Section("more".into()), &BTreeSet::new())
            .unwrap();
        assert_eq!(page.name, "For sale");
    }

    /// What nobody has yet has its pips on its line of a page set apart, and under its portrait.
    #[test]
    fn a_piece_nobody_has_is_counted_too() {
        let mut made = made();
        made.table.state.state.ext["view"]["shop"]["wares"] =
            json!([{"id": "servants"}, {"id": "knight", "price": "5 coins", "left": 2, "all": 3}]);
        made.table.state.state.ext["view"]["seats"]["1"]["pieces"] = json!([]);
        let none = BTreeSet::new();
        let shop = made
            .reader(true)
            .page(1, &Place::Section("shop".into()), &none)
            .unwrap();
        let links = || {
            let blocks = shop.blocks.iter().filter_map(|b| match b {
                Block::Links { links, .. } => Some(links),
                _ => None,
            });
            blocks.flatten()
        };
        let of = |name: &str| links().find(|l| l.name == name).unwrap();
        let counted = Some(Pips {
            out: 1,
            lost: 0,
            left: 2,
        });
        assert_eq!(of("Knight of Ash").pips, counted);
        assert_eq!(of("Servants").pips, None);
        let to = &of("Knight of Ash").to;
        let knight = made.reader(true).page(1, to, &none).unwrap();
        assert_eq!(knight.pips, counted);
    }

    /// The pages set apart: what nobody has, by kind, with what is said of each; and every
    /// ruling, entry by entry, each folded on its own.
    #[test]
    fn the_pages_set_apart_gather_what_belongs_together() {
        let made = made();
        let none = BTreeSet::new();
        let shop = made
            .reader(true)
            .page(1, &Place::Section("shop".into()), &none)
            .unwrap();
        assert_eq!(shop.name, "For sale");
        let [
            Block::Words(words),
            Block::Links {
                title: books,
                links,
            },
            Block::Links { title: class, .. },
        ] = shop.blocks.as_slice()
        else {
            panic!("{:?}", shop.blocks);
        };
        assert_eq!(words, &["Nobody has these."]);
        assert_eq!(
            (books.as_str(), class.as_str()),
            ("Anybody's books", "Class"),
            "several of a kind are called what the book calls them"
        );
        assert_eq!(
            (links[0].name.as_str(), links[0].note.as_str()),
            ("Ink", "2 coins")
        );
        assert_eq!(links[0].pips, None, "nothing counts a book");
        // The page of one of them says that nobody has it, and for how much it can be had.
        let ink = made.reader(true).page(1, &links[0].to, &none).unwrap();
        assert_eq!(ink.state, Some(("For sale".into(), None)));
        assert_eq!(ink.note, "2 coins");
        let all = made
            .reader(true)
            .page(1, &Place::Rulings, &BTreeSet::from(["red/embers".into()]))
            .unwrap();
        let folds: Vec<(&str, bool, usize)> = all
            .blocks
            .iter()
            .map(|b| match b {
                Block::Fold {
                    title,
                    open,
                    rulings,
                    to: Some(_),
                    ..
                } => (title.as_str(), *open, rulings.len()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            folds,
            [
                ("Page boy", false, 1),
                ("Embers", true, 2),
                ("The flooded board", false, 1)
            ],
            "in the card's order, what only the position lists among them"
        );
        // A page that is not there is none.
        assert!(
            made.reader(true)
                .page(1, &Place::Section("attic".into()), &none)
                .is_none()
        );
        assert!(
            made.reader(true)
                .page(1, &entry(Some("red"), "nothing"), &none)
                .is_none()
        );
    }
}
