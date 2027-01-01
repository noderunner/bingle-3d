//! The status board: the seats at the table and what each has, in a panel of its own, for a game
//! whose look has `[status]` (appearance format 46). It stands at the top of the column on the
//! right (`side.rs`), the chat and the moves its tabs (below), and the game's panel
//! on the left then leaves its seats' lines out (`shows`): it keeps what the turn asks, the
//! choices and the buttons. The board has none: a click on a plaque opens the seat's card beside
//! it (`card.rs`), and the pointer over a value says it on the card of words.
//!
//! **The server says what things are and the look how they look; the client decides how they
//! are laid out and how they move** (Bingle's ADR 0124). The view's counters by the ids the look
//! names (`[[status.values]]`: a figure, a slot for each up to its most, or a meter towards it),
//! numbers of its own maps in the heading (`globals`), under it things that seats hold, each
//! holder's emblem once for each (`holdings`), the round and the phase as `[banner]`
//! names them, the seat the view names first (`first`), and the pieces of a seat's detail as
//! their portraits, lit while some are out of it (`portraits`). Each picture of the look may be
//! left out, and something plain stands in its place: a dark card, a dot in the seat's paint, a
//! counter's label for its icon.
//!
//! **Life**: the plaque of the seat on impulse has a light running round its edge in the seat's
//! paint (`panel_art::RunningLight`, a `UiMaterial` of ours) and its medallion's glow breathes; a figure that
//! changes grows and flashes in the paint, and what it gained or lost rises beside it and fades,
//! within the figure's own line, never into the seat's name over it (`Watcher`, `pop`, `rise`,
//! `rise_span`); a meter slides to its new value (`slide`); the winner's plaque is
//! crowned with light. All from the position the table shows (`WatchStatus::shown`), so a bot's
//! move plays out on the board as the banners tell it, never ahead of them.
//!
//! **Its size follows the window's height** (`fit`): every size here is at a window 1080 pixels
//! tall, times a scale, and where the seats do not fit in the room the column leaves (`room`),
//! the board compacts itself, then grows smaller. The look's pictures
//! are made at twice their size here, so a picture cut in nine has its corners drawn at half
//! their pixels times the scale.
//!
//! **Its tabs** (format 48): a row of three under the heading, each a page of the board, one
//! shown at a time ([`Tab`], `tabs.rs`): the seats' plaques; the game's chat with the voice chat
//! at its head (`chat_page.rs`); and its history, the moves and the steps through them, with
//! *Show again* and what the others did since the player's move (`history_page.rs`). For a game
//! with a status board they are the chat's and the history's only place: their panels in the
//! column stay closed ([`OnBoard`]). The chosen tab is what `chat.rs` and `history.rs` say is
//! open (T and H open them, as their panels), so whatever opened a panel opens its tab. **The
//! board keeps its size whichever tab shows**: the page is as tall as the seats' plaques, and
//! never less than [`PAGE_LEAST`]; but the history's takes all the room the board has, down to
//! the foot of the column, so that as much of a game as fits is read at once ([`page_tall`]).
//!
//! In a headset the column, and the board in it, goes to the screen across the table with the
//! window's other roots (`vr_panels.rs`).
//!
//! [`sheet`], [`Watcher`], [`fit`], [`plaque_height`], [`page_height`], [`page_tall`], [`board_height`],
//! [`pop`], [`rise`], [`rise_span`] and [`slide`] have no Bevy systems in them.

use std::collections::{BTreeMap, HashMap};
use std::f32::consts::PI;
use std::time::Instant;

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_render::prelude::MaterialNode;
use bevy::ui_widgets::{Activate, Button, observe};
use bevy::window::PrimaryWindow;

use crate::appearance::{
    Appearance, Appearances, Face, MOST_SLOTS, Shows, StatusHolding, StatusLook,
};
use crate::browser::colors;
use crate::fonts::UiFonts;
use crate::game_panel::SeatCards;
use crate::net::WatchStatus;
use crate::net::api::{Position, SeatDetail};
use crate::panel_art::{
    self, BONE, Edge, GOLD, LightUniform, Raised, RunningLight, ease_out, made_light_color, sliced,
};
use crate::seating::Seating;
use crate::side::{OnFace, SideColumn};
use crate::table::{Said, Table};
use crate::words_card::{Say, Saying, Words};

pub(crate) mod card;
pub(crate) mod card_sheet;
pub(crate) mod chat_page;
pub(crate) mod collapse;
pub(crate) mod history_page;
mod tabs;
mod voice_options;

pub use collapse::Collapsed;
pub use tabs::{Tab, Tabs, Turner};

pub struct StatusBoardPlugin;

impl Plugin for StatusBoardPlugin {
    fn build(&self, app: &mut App) {
        panel_art::add_to(app);
        app.add_plugins(StatusBoardSystems);
    }
}

/// The systems alone, without the light's shader and its renderer: what a test with no window
/// adds.
pub struct StatusBoardSystems;

impl Plugin for StatusBoardSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Board>()
            .init_resource::<Watcher>()
            .init_resource::<Pictures>()
            .init_resource::<OnBoard>()
            .init_resource::<Tabs>()
            .init_resource::<Saying>()
            .init_resource::<OnFace>()
            .add_systems(Startup, spawn_board)
            .add_systems(Update, say_holdings.in_set(Say))
            .add_systems(
                Update,
                (
                    tabs::follow,
                    read,
                    build,
                    stretch,
                    update,
                    collapse::settle,
                    widen_column,
                    leave_room,
                    (
                        pop_figures,
                        rise_deltas,
                        slide_meters,
                        breathe,
                        light,
                        dim,
                        light_heading,
                    ),
                    tick_clocks,
                )
                    .chain()
                    .after(crate::side::one_at_a_time),
            )
            .add_systems(PostUpdate, stand_at_foot.after(bevy::ui::UiSystems::Layout));
        tabs::add_systems(app);
        card::add_systems(app);
        chat_page::add_systems(app);
        history_page::add_systems(app);
        collapse::add_systems(app);
    }
}

/// Whether the watched game's chat and history are the status board's tabs, rather than
/// panels of the column (`chat.rs`, `history.rs`): while a game whose look has a status board
/// is watched.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OnBoard(pub bool);

/// Whether the game's chat and history are on the status board, for a module that may run
/// without it (a test).
pub fn on_board(on: Option<&OnBoard>) -> bool {
    on.is_some_and(|o| o.0)
}

/// Whether the game's panel leaves its seats' lines out for this game: its look has a status
/// board, which shows them.
pub fn shows(appearances: &Appearances, game: &str) -> bool {
    appearances
        .for_game(game)
        .is_some_and(|look| look.status.is_some())
}

// ---------------------------------------------------------------------------------------------
// What the board shows: no Bevy systems.

/// What the board shows: its heading, and a plaque for each seat in the order of play from the one in front
/// (`Seating::in_turn`), which holds for the whole game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub heading: Heading,
    pub plaques: Vec<Plaque>,
}

/// The board's heading: the round and the phase as the look's `[banner]` names them, and the
/// numbers of the view's own maps the look names (`globals`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heading {
    pub round: Option<i64>,
    pub phase: Option<String>,
    pub globals: Vec<Global>,
    /// The section of the book a click on it opens, where the look names one.
    pub page: Option<String>,
    /// The line under it, where the look has one.
    pub line: Option<Line>,
    /// The track told on the same plate, under the round and the phase, where the look has one
    /// and the view has numbers for it.
    pub track: Option<TrackLine>,
    /// What seats hold of the kinds the look names, side by side under all of it.
    pub holdings: Vec<Holding>,
}

impl Heading {
    /// Whether it has anything to say.
    pub fn any(&self) -> bool {
        self.round.is_some()
            || self.phase.is_some()
            || !self.globals.is_empty()
            || self.line.is_some()
            || self.track.is_some()
            || !self.holdings.is_empty()
    }

    /// How tall it is at scale 1, with what is under it: none where it says nothing.
    pub fn height(&self) -> f32 {
        let line = if self.line.is_some() {
            STATUS_LINE + UNDER_LINE
        } else {
            0.0
        };
        let track = if self.track.is_some() {
            TRACK_LINE
        } else {
            0.0
        };
        let holdings = if self.holdings.is_empty() {
            0.0
        } else {
            STATUS_LINE + UNDER_LINE
        };
        if self.any() {
            HEADING + track + UNDER_HEADING + holdings + line
        } else {
            0.0
        }
    }

    /// The round and the phase in words, capitals as lettering is: "ROUND 3 · ACTION PHASE".
    pub fn title(&self) -> String {
        let round = self.round.map(|r| format!("Round {r}"));
        [round, self.phase.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
            .to_uppercase()
    }
}

/// The line under the heading (the look's `[status.line]`): at the left an entry of the book,
/// its picture and its words, at the right numbers of the view's with their icons; each half
/// opens a page of the book on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The id of the entry the left half opens, where the view names one.
    pub entry: Option<String>,
    pub name: String,
    pub picture: Option<String>,
    pub counts: Vec<Global>,
    /// The section set apart the right half opens.
    pub page: Option<String>,
}

/// The line that tells a track of the view's (the look's `[status.track]`): its numbers in a
/// row, and which of them the marker stands at.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackLine {
    pub label: Option<String>,
    pub icon: Option<String>,
    pub spaces: Vec<i64>,
    /// The place the marker stands at, from 0; as many as there are numbers is the one past them.
    pub at: Option<usize>,
    /// The picture of the place past the last number, where it is shown.
    pub end: Option<String>,
    pub lit: Color,
}

/// A kind of thing seats hold (the look's `[[status.holdings]]`): how many there are, and the seats that
/// hold some.
#[derive(Debug, Clone, PartialEq)]
pub struct Holding {
    pub label: String,
    pub icon: Option<String>,
    pub words: Option<String>,
    pub of: usize,
    /// Whoever holds most first, those that hold as many in the order of play.
    pub held: Vec<Held>,
}

/// A seat that holds some of a kind of thing, how it is called and drawn, and how many.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub seat: u32,
    pub label: String,
    pub paint: Color,
    pub emblem: Option<String>,
    pub many: usize,
}

impl Holding {
    /// What the look's kind of thing is in a position, held by the seats of `plaques`; none where the view
    /// has no such list.
    fn read(
        look: &StatusHolding,
        shown: &Position,
        plaques: &[Plaque],
        emblems: &BTreeMap<String, String>,
    ) -> Option<Self> {
        let these = |thing: &&serde_json::Value| {
            let is = |(key, value): (&String, &String)| thing[key.as_str()].as_str() == Some(value);
            look.only.iter().all(is)
        };
        let things: Vec<&serde_json::Value> = shown
            .view_at(&look.list)
            .as_array()?
            .iter()
            .filter(these)
            .collect();
        let many = |seat: u32| {
            let holds = |thing: &&&serde_json::Value| {
                let seats = thing[look.seats.as_str()].as_array();
                seats.is_some_and(|s| s.iter().any(|s| s.as_u64() == Some(seat.into())))
            };
            things.iter().filter(holds).count()
        };
        let mut held: Vec<Held> = plaques
            .iter()
            .map(|p| Held {
                seat: p.seat,
                label: p.label.clone(),
                paint: p.paint,
                emblem: emblems.get(&p.color).cloned(),
                many: many(p.seat),
            })
            .filter(|h| h.many > 0)
            .collect();
        held.sort_by_key(|h| std::cmp::Reverse(h.many));
        Some(Holding {
            label: look.label.clone(),
            icon: look.icon.clone(),
            words: look.words.clone(),
            of: things.len(),
            held,
        })
    }

    /// What it says on the card of words: who holds how many, and what for.
    fn said(&self) -> Words {
        let held: Vec<String> = self
            .held
            .iter()
            .map(|h| format!("{}: {} of {}.", h.label, h.many, self.of))
            .collect();
        let held = match held.is_empty() {
            true => format!("Nobody holds any of the {}.", self.of),
            false => held.join(" "),
        };
        Words {
            note: self.words.clone().unwrap_or_default(),
            ..Words::plain(self.label.clone(), held)
        }
    }
}

/// How a place of a track shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Passed,
    Here,
    Ahead,
}

impl TrackLine {
    /// How the place at `index` shows, against where the marker stands.
    pub fn step(&self, index: usize) -> Step {
        match self.at {
            Some(at) if index < at => Step::Passed,
            Some(at) if index == at => Step::Here,
            _ => Step::Ahead,
        }
    }
}

/// A number of one of the view's own maps in the heading, with the look's words and icon.
#[derive(Debug, Clone, PartialEq)]
pub struct Global {
    pub label: String,
    pub value: i64,
    pub icon: Option<String>,
}

/// What the board shows of one seat.
#[derive(Debug, Clone, PartialEq)]
pub struct Plaque {
    pub seat: u32,
    /// The color word its emblem is chosen by: the first it plays.
    pub color: String,
    /// Its paint (the first color's), which its plaque, its glow and its light are drawn in.
    pub paint: Color,
    pub label: String,
    /// Who sits there, person or bot; none while it is open.
    pub player: Option<String>,
    /// The seat this client plays (one of them, where it plays several).
    pub yours: bool,
    /// It has a card (`has_card`): a click on its plaque opens it.
    pub card: bool,
    /// The game waits for it.
    pub on_impulse: bool,
    pub won: bool,
    /// The view names it first (`[status] first`).
    pub first: bool,
    /// Its counters the look names, in the look's order, those the view gives it.
    pub values: Vec<Value>,
    /// Its pieces shown as portraits, in the view's order.
    pub portraits: Vec<Portrait>,
    /// What the view says of it that names another seat ("Target: ● South").
    pub details: Vec<Vec<Said>>,
    /// The game is timed: its clock shows.
    pub timed: bool,
}

impl Plaque {
    /// Its values in the line of figures beside its medallion.
    fn numbers(&self) -> impl Iterator<Item = &Value> {
        self.values.iter().filter(|v| v.shows == Shows::Number)
    }

    /// What each of them takes of the line: what it is spaced by.
    fn taken(&self) -> Vec<Taken> {
        self.numbers()
            .map(|v| Taken {
                digits: v.value.to_string().len(),
                label: v.icon.is_none().then(|| v.label.chars().count()),
            })
            .collect()
    }
}

/// What a counter shown as a figure takes of its line: the digits it has (a sign counted as one), and
/// the characters of its label where that stands for an icon the look does not name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taken {
    pub digits: usize,
    pub label: Option<usize>,
}

/// One of a seat's counters on its plaque, as the view counts it.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub counter: String,
    /// The view's label for it ("Score").
    pub label: String,
    pub value: i64,
    /// The most it may reach, where the view says.
    pub most: Option<u32>,
    /// What the view says of it (what it is made of), where it says.
    pub note: Option<String>,
    /// How it shows: the look's, where the view gives a most it can show it with; else its
    /// figure.
    pub shows: Shows,
    pub icon: Option<String>,
}

/// A piece of a seat shown as its portrait: lit while some of it are out of the detail it is
/// counted in (on the table), dim while all are in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Portrait {
    pub piece: String,
    /// The piece's label in the game's definition.
    pub label: String,
    pub picture: String,
    pub lit: bool,
    /// How many are in the detail, of how many, and the detail's label: what the card of words
    /// says.
    pub count: u32,
    pub of: Option<u32>,
    pub detail: String,
}

/// What the board shows of the game at this table, from `shown` (the position the table shows:
/// `WatchStatus::shown`), as the game's look `look` (whose `status` it is) says.
pub fn sheet(
    table: &Table,
    shown: &Position,
    look: &Appearance,
    status: &StatusLook,
    appearances: &Appearances,
) -> Sheet {
    let view = &shown.ext["view"];
    let (round, phase) = match &look.banner {
        Some(banner) => {
            let value = match &view[banner.phase.as_str()] {
                serde_json::Value::String(s) => Some(s.trim().to_string()),
                serde_json::Value::Number(n) => Some(n.to_string()),
                _ => None,
            };
            let round = banner.round.as_deref().and_then(|key| view[key].as_i64());
            let phase = value.and_then(|v| banner.words(&v).map(str::to_string));
            (round, phase)
        }
        None => (None, None),
    };
    let globals = status
        .globals
        .iter()
        .filter_map(|g| {
            Some(Global {
                label: g.label.clone(),
                value: shown.view_number(&g.map, &g.key)?,
                icon: g.icon.clone(),
            })
        })
        .collect();
    let line = status.line.as_ref().map(|l| {
        let entry = shown.view_at(&l.entry).as_str().map(str::to_string);
        Line {
            name: crate::chat::cut(shown.view_at(&l.name).as_str().unwrap_or_default(), 40),
            picture: entry.as_ref().and_then(|e| l.pictures.get(e).cloned()),
            entry,
            counts: l
                .counts
                .iter()
                .map(|g| Global {
                    label: g.label.clone(),
                    value: shown.view_number(&g.map, &g.key).unwrap_or(0),
                    icon: g.icon.clone(),
                })
                .collect(),
            page: l.page.clone(),
        }
    });
    let track = status.track.as_ref().and_then(|t| {
        let map = &view[t.view.as_str()];
        let spaces: Vec<i64> = map[t.spaces.as_str()]
            .as_array()?
            .iter()
            .filter_map(serde_json::Value::as_i64)
            .take(MOST_STEPS)
            .collect();
        let [r, g, b] = t.lit;
        (!spaces.is_empty()).then(|| TrackLine {
            label: t.label.clone(),
            icon: t.icon.clone(),
            spaces,
            at: map[t.at.as_str()]
                .as_i64()
                .and_then(|n| usize::try_from(n).ok()),
            end: t.end.clone(),
            lit: Color::srgb(r, g, b),
        })
    });
    let game = &table.info.id;
    let finished = table.finished();
    let first = status
        .first
        .as_deref()
        .and_then(|key| first_seat(shown, key));
    let seating = Seating::of(table, Some(look));
    let plaques: Vec<Plaque> = seating
        .in_turn(&table.info.seats)
        .iter()
        .map(|def| {
            let seat = def.seat;
            let color = def.played().next().unwrap_or(&def.color).to_string();
            let values = status
                .values
                .iter()
                .filter_map(|v| {
                    let (label, value) = shown.view_count(seat, &v.counter)?;
                    let most = shown.view_counter_max(seat, &v.counter);
                    let shows = match (v.show, most) {
                        (Shows::Slots, Some(m)) if (1..=MOST_SLOTS).contains(&m) => Shows::Slots,
                        (Shows::Meter, Some(m)) if m >= 1 => Shows::Meter,
                        _ => Shows::Number,
                    };
                    Some(Value {
                        counter: v.counter.clone(),
                        label: label.to_string(),
                        value,
                        most,
                        note: shown
                            .view_counter_note(seat, &v.counter)
                            .map(str::to_string),
                        shows,
                        icon: v.icon.clone(),
                    })
                })
                .collect();
            let portraits = status
                .portraits
                .iter()
                .flat_map(|p| {
                    let label = shown
                        .view_detail_label(seat, &p.detail)
                        .unwrap_or(&p.detail)
                        .to_string();
                    shown
                        .view_detail_pieces(seat, &p.detail)
                        .into_iter()
                        .filter(|kind| p.pieces.contains(&kind.piece))
                        .filter_map(|kind| {
                            let picture =
                                appearances.piece_picture(game, &kind.piece, &kind.color)?;
                            Some(Portrait {
                                label: table
                                    .info
                                    .pieces
                                    .iter()
                                    .find(|d| d.id == kind.piece)
                                    .map_or_else(|| kind.piece.clone(), |d| d.label.clone()),
                                picture: picture.to_string(),
                                lit: kind.of.is_some_and(|of| kind.count < of),
                                count: kind.count,
                                of: kind.of,
                                detail: label.clone(),
                                piece: kind.piece,
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            Plaque {
                seat,
                paint: appearances.seat_paint(game, &color, seat),
                color,
                label: def.label.clone(),
                player: sitting(table, seat),
                yours: table.game.seats.iter().any(|s| s.seat == seat && s.yours),
                card: has_card(table, status, seat),
                on_impulse: !finished
                    && table.state.status == "active"
                    && table.state.impulse_seat == Some(seat),
                won: table.state.winner_seat == Some(seat),
                first: first == Some(seat),
                values,
                portraits,
                details: seat_details(table, shown, seat),
                timed: table.timed_game(),
            }
        })
        .collect();
    let holdings = status
        .holdings
        .iter()
        .filter_map(|h| Holding::read(h, shown, &plaques, &status.emblems))
        .collect();
    Sheet {
        heading: Heading {
            round,
            phase,
            globals,
            page: status.page.clone(),
            line,
            track,
            holdings,
        },
        plaques,
    }
}

/// Who sits at seat `seat`: a person's name, or a bot's (its label where the server named it
/// none); none while it is open. In a test room nobody does, nor could: no words.
pub fn sitting(table: &Table, seat: u32) -> Option<String> {
    if table.test_room() {
        return Some(String::new());
    }
    let at = table.game.seats.iter().find(|s| s.seat == seat)?;
    if !at.name.trim().is_empty() {
        return Some(at.name.clone());
    }
    if at.bot.is_empty() {
        return None;
    }
    Some(
        table
            .bots
            .iter()
            .find(|b| b.id == at.bot)
            .map_or_else(|| "Bot".to_string(), |b| b.label.clone()),
    )
}

/// The seat the view names under `key`: a seat's number, or a list of seats whose first it is.
pub fn first_seat(position: &Position, key: &str) -> Option<u32> {
    let value = &position.ext["view"][key];
    let first = match value.as_array() {
        Some(list) => list.first()?,
        None => value,
    };
    first.as_u64().and_then(|n| u32::try_from(n).ok())
}

/// Seat `seat`'s details in the view that name another seat, each a line as it reads, as the
/// game's panel says them.
fn seat_details(table: &Table, shown: &Position, seat: u32) -> Vec<Vec<Said>> {
    shown
        .view_details(seat)
        .into_iter()
        .filter_map(|detail| match detail {
            SeatDetail::Seat { label, seat } => {
                let named = table.info.seats.iter().find(|d| d.seat == seat)?;
                Some(vec![
                    Said::words(format!("{label}:")),
                    Said::Seat(seat),
                    Said::words(named.label.clone()),
                ])
            }
            SeatDetail::Pieces { .. } | SeatDetail::Rows { .. } => None,
        })
        .collect()
}

/// What changed of a seat's value between two looks at the board: a figure to pop, and what it
/// gained or lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub seat: u32,
    pub counter: String,
    pub from: i64,
    pub to: i64,
}

/// What the board last showed of each seat's values, to tell what changed from one look to the
/// next. A watch begun is taken as it is: only a change seen while the same game is watched
/// pops.
#[derive(Resource, Debug, Default)]
pub struct Watcher {
    watch: Option<u64>,
    values: HashMap<(u32, String), i64>,
}

impl Watcher {
    /// Looks at the board of watch `watch`, and says which of its values changed since the
    /// last look. A value new to a seat (a counter the view gives it from now on) does not pop.
    pub fn look(&mut self, watch: u64, sheet: &Sheet) -> Vec<Change> {
        let fresh = self.watch != Some(watch);
        self.watch = Some(watch);
        let now: HashMap<(u32, String), i64> = sheet
            .plaques
            .iter()
            .flat_map(|p| {
                p.values
                    .iter()
                    .map(|v| ((p.seat, v.counter.clone()), v.value))
            })
            .collect();
        let mut out = Vec::new();
        if !fresh {
            for plaque in &sheet.plaques {
                for value in &plaque.values {
                    let key = (plaque.seat, value.counter.clone());
                    if let Some(&from) = self.values.get(&key)
                        && from != value.value
                    {
                        out.push(Change {
                            seat: plaque.seat,
                            counter: value.counter.clone(),
                            from,
                            to: value.value,
                        });
                    }
                }
            }
        }
        self.values = now;
        out
    }

    /// Forgets what it saw: the next look is taken as it is.
    pub fn forget(&mut self) {
        self.watch = None;
        self.values.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// Sizes, at a window 1080 pixels tall: no Bevy systems.

/// How wide the board is: six figures have room in a line beside a medallion, one of them of two digits.
pub const WIDTH: f32 = 400.0;
/// How far in from the frame's edge everything lies.
pub const PAD: f32 = 18.0;
/// The heading's line, and the space under it (with the divider, where the look has one).
pub const HEADING: f32 = 34.0;
pub const UNDER_HEADING: f32 = 10.0;
/// The line under the heading, its icons and its type, and the room under it.
pub const STATUS_LINE: f32 = 30.0;
pub const UNDER_LINE: f32 = 6.0;
/// The line that tells a track: how much taller the heading is with it, the line of the round and
/// the phase over it, its icon and its type, and the most numbers it tells.
pub const TRACK_LINE: f32 = 24.0;
const TITLE_LINE: f32 = 24.0;
const TRACK_ICON: f32 = 22.0;
const TRACK_LABEL: f32 = 12.0;
const TRACK_TYPE: f32 = 14.0;
const TRACK_STEP: f32 = 21.0;
const MOST_STEPS: usize = 16;
const LINE_ICON: f32 = 22.0;
const LINE_TYPE: f32 = 14.0;
/// An emblem of whoever holds a thing, and how many of them it is before they are drawn smaller to fit.
const HELD: f32 = 20.0;
const HELD_FIT: usize = 4;
/// The space between two plaques.
pub const GAP: f32 = 6.0;
/// How far in from a plaque's edge its content lies, across, and between the medallion and
/// the lines beside it.
pub const PLAQUE_PAD_X: f32 = 12.0;
/// More at its right, where its figures and portraits end and its border is all there is.
pub const PLAQUE_PAD_RIGHT: f32 = 20.0;
pub const MEDALLION_GAP: f32 = 10.0;
/// The glow round the medallion, and the emblem in it, against the medallion.
pub const GLOW: f32 = 104.0 / 68.0;
pub const EMBLEM: f32 = 44.0 / 68.0;
/// A line of the view's words under a plaque's lines.
pub const DETAIL_LINE: f32 = 17.0;
/// How far in from a heading's plate's ends its words lie (status-art's plate keeps its gems
/// within the first 11 pixels).
pub const HEADING_IN: f32 = 26.0;
/// The crest over the frame's top edge: how tall, and how far it stands out above it.
pub const CREST: f32 = 36.0;
pub const CREST_OUT: f32 = 14.0;
/// How far down the crest its middle ornament is, against its height.
const CREST_MIDDLE: f32 = 0.47;

/// A plaque's lines at scale 1: how far in from its top and bottom they lie, the medallion
/// beside them, the label's, the player's, the figures' and the low line's of meters and
/// slots, and the space between two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lines {
    pub pad: f32,
    pub medallion: f32,
    pub label: f32,
    pub player: f32,
    pub figures: f32,
    pub low: f32,
    pub gap: f32,
}

/// A plaque's lines, and those of a compact one, which is smaller everywhere but its type.
pub const FULL: Lines = Lines {
    pad: 9.0,
    medallion: 68.0,
    label: 24.0,
    player: 20.0,
    figures: 28.0,
    low: 20.0,
    gap: 4.0,
};
pub const COMPACT: Lines = Lines {
    pad: 6.0,
    medallion: 56.0,
    label: 20.0,
    player: 15.0,
    figures: 24.0,
    low: 18.0,
    gap: 2.0,
};

impl Lines {
    pub fn of(compact: bool) -> Lines {
        if compact { COMPACT } else { FULL }
    }
}
/// Type sizes: the seat's label, the player's name, a figure, the heading, a meter's figure.
pub const LABEL_TYPE: f32 = 19.0;
pub const PLAYER_TYPE: f32 = 14.0;
pub const FIGURE_TYPE: f32 = 22.0;
pub const METER_TYPE: f32 = 17.0;
pub const HEADING_TYPE: f32 = 16.0;
pub const SMALL_TYPE: f32 = 13.0;
/// A slot, a portrait (and the ring round it), the first player's mark; an icon is as tall as
/// its line.
pub const SLOT: Vec2 = Vec2::new(12.0, 18.0);
pub const PORTRAIT: f32 = 26.0;
pub const RING: f32 = 30.0 / 26.0;
pub const FIRST: f32 = 26.0;
/// The interface's type's mean width, against its size: what a name is cut short by; and a
/// figure's in the board's face.
pub const MEAN_WIDTH: f32 = 0.5;
pub const FIGURE_WIDTH: f32 = 0.55;
/// Between a value's icon and its figure, and between two values, where they fit and least.
pub const ICON_GAP: f32 = 3.0;
pub const VALUES_GAP: f32 = 12.0;
pub const VALUES_GAP_LEAST: f32 = 6.0;
/// The heading's words: how wide its capitals and figures are against its type's size, its
/// spaces and points, and how far apart its letters are set; and a global's icon there.
pub const CAPITAL_WIDTH: f32 = 0.7;
pub const SPACE_WIDTH: f32 = 0.3;
pub const HEADING_SPACING: f32 = 0.8;
pub const HEADING_ICON: f32 = 24.0;
pub const HEADING_FIGURE: f32 = 18.0;
/// How high a meter's bar is, and how far in from its trough's edge the fill lies (where the
/// look's trough is a picture, its rim).
pub const BAR: f32 = 14.0;
pub const BAR_IN: f32 = 2.0;
pub const BAR_IN_PICTURE: f32 = 3.5;
/// How far the light round the plaque of the seat on impulse spills past its edge.
pub const LIGHT_OUT: f32 = 12.0;
/// The scale at a window 1080 pixels tall is 1; it follows the window's height between these.
pub const SMALLEST: f32 = 0.85;
pub const LARGEST: f32 = 1.5;
/// How small the board may grow where it does not fit even compact.
pub const TIGHTEST: f32 = 0.7;
/// Where the column it heads stands (`side.rs`): from the top, the bottom and the right.
pub const COLUMN_TOP: f32 = crate::side::TOP;
pub const COLUMN_BOTTOM: f32 = crate::side::BOTTOM;
pub const COLUMN_RIGHT: f32 = crate::side::RIGHT;
/// On a face of its own (`fit_face`): how far from its edges the board keeps at the least, and the foot
/// left under it, in the face's pixels.
pub const FACE_SIDE: f32 = 10.0;
pub const FACE_FOOT: f32 = 46.0;
/// The row of tabs under the heading: how tall, the room between two tabs, and under the row.
pub const TABS: f32 = 34.0;
pub const TAB_GAP: f32 = 4.0;
pub const UNDER_TABS: f32 = 6.0;
/// The page under the tabs is as tall as the seats' plaques, and never less than this: room to
/// chat on a board of two or three seats.
pub const PAGE_LEAST: f32 = 340.0;
/// How far in from the edges of the chat's page and the history's their contents lie.
pub const PAGE_PAD: f32 = 10.0;

/// What a plaque holds, for its height.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Rows {
    /// A line of figures beside the medallion.
    pub figures: bool,
    /// A line under the medallion of meters and slots.
    pub low: bool,
    /// Portraits at the end of the player's line.
    pub portraits: bool,
    /// Lines of the view's words that name another seat.
    pub details: usize,
}

impl Rows {
    pub fn of(plaque: &Plaque) -> Self {
        Rows {
            figures: plaque.values.iter().any(|v| v.shows == Shows::Number),
            low: plaque.values.iter().any(|v| v.shows != Shows::Number),
            portraits: !plaque.portraits.is_empty(),
            details: plaque.details.len(),
        }
    }
}

/// How tall a plaque is at scale 1, holding this: the medallion's height, or the lines beside
/// it (the label's, the player's, the figures') where they are taller, and the low line and
/// the details under it; compact, with the compact lines.
pub fn plaque_height(rows: Rows, compact: bool) -> f32 {
    let l = Lines::of(compact);
    let mut beside = l.label + l.gap + l.player;
    if rows.figures {
        beside += l.gap + l.figures;
    }
    let mut h = 2.0 * l.pad + beside.max(l.medallion);
    if rows.low {
        h += l.gap + l.low;
    }
    h + rows.details as f32 * (l.gap + DETAIL_LINE)
}

/// How tall the page under the tabs is at scale 1, whichever tab shows: the seats' plaques and
/// the room between them, and never less than [`PAGE_LEAST`].
pub fn page_height(rows: &[Rows], compact: bool) -> f32 {
    let plaques: f32 = rows.iter().map(|r| plaque_height(*r, compact)).sum();
    let gaps = GAP * rows.len().saturating_sub(1) as f32;
    (plaques + gaps).max(PAGE_LEAST)
}

/// How tall the page of the tab `chosen` is drawn, the pages being `tall`: the history's is taller by
/// what the board leaves of its room (`spare`).
pub fn page_tall(chosen: Tab, tall: f32, spare: f32) -> f32 {
    if chosen == Tab::History {
        tall + spare.max(0.0)
    } else {
        tall
    }
}

/// How tall the whole board is at scale 1: its heading `head` tall (`Heading::height`), its
/// tabs, its page and the frame round them.
pub fn board_height(rows: &[Rows], head: f32, compact: bool) -> f32 {
    2.0 * PAD + head + TABS + UNDER_TABS + page_height(rows, compact)
}

/// How the board is drawn in the room it has: its scale, and whether it is compact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub scale: f32,
    pub compact: bool,
}

impl Default for Fit {
    fn default() -> Self {
        Fit {
            scale: 1.0,
            compact: false,
        }
    }
}

/// The scale a window this tall has of its own: the board is drawn no larger.
fn window_scale(height: f32) -> f32 {
    (height / 1080.0).clamp(SMALLEST, LARGEST)
}

/// How the board fits a window `height` tall where it has `room` (the column's height, less
/// whatever is open under it), being `full` tall at scale 1 and `compact` tall compact: at the
/// window's own scale if it fits, compact if that fits, else compact and smaller, down to
/// `TIGHTEST`. Scales go in steps of a fortieth, so the board is not built again for every
/// pixel a window is dragged.
pub fn fit(height: f32, room: f32, full: f32, compact: f32) -> Fit {
    let step = |s: f32| (s * 40.0).floor() / 40.0;
    let scale = step(window_scale(height));
    if full * scale <= room {
        return Fit {
            scale,
            compact: false,
        };
    }
    let squeezed = if compact * scale <= room {
        scale
    } else {
        step(room / compact).clamp(TIGHTEST, scale)
    };
    Fit {
        scale: squeezed,
        compact: true,
    }
}

/// What stands over the board and under it on a face of its own, at scale 1: its crest and the quick row.
const ROUND_IT: f32 = CREST_OUT + crate::quick_row::TALL;

/// The room a face of its own has for the board, its crest and the quick row.
fn face_room(face: Vec2) -> f32 {
    face.y - FACE_FOOT - 2.0 * FACE_SIDE
}

/// How the board fits a face of its own, `face` of its pixels large (`side::OnFace`), over a foot of
/// `FACE_FOOT` for a few words: as large as it may be with the quick row under it, compact only where that
/// makes it much larger.
pub fn fit_face(face: Vec2, full: f32, compact: f32) -> Fit {
    let across = (face.x - 2.0 * FACE_SIDE) / WIDTH;
    let of = |tall: f32| {
        let scale = (face_room(face) / (tall + ROUND_IT)).min(across);
        ((scale * 40.0).floor() / 40.0).max(0.1)
    };
    let (full, compact) = (of(full), of(compact));
    if full >= compact * 0.85 {
        return Fit {
            scale: full,
            compact: false,
        };
    }
    Fit {
        scale: compact,
        compact: true,
    }
}

/// The room the board has in a window this tall: the column's height, less the quick row's under
/// it (`quick_row.rs`). Nothing opens under it: the chat and the moves are its tabs.
pub fn room(height: f32) -> f32 {
    let row = crate::quick_row::TALL * window_scale(height);
    (height - COLUMN_TOP - COLUMN_BOTTOM - row).max(0.0)
}

// ---------------------------------------------------------------------------------------------
// Motion: no Bevy systems.

/// How long a figure's pop lasts, and how much it grows at most.
pub const POP: f32 = 0.7;
pub const POP_GROW: f32 = 0.45;
/// How long what a figure gained or lost takes to rise and fade: within its own line, beside the
/// figure (`rise_span`), never into the seat's name over it.
pub const RISE: f32 = 1.2;
/// What a figure gained or lost is lettered at, and how far from the figure it stands; and where
/// a figure's glyphs begin in their line of type, against its size (a line is `LINE` of it,
/// Bevy's): `GLYPH_TOP` of it under the line's top (both faces' figures).
pub const DELTA_TYPE: f32 = SMALL_TYPE * 1.15;
pub const DELTA_GAP: f32 = 3.0;
const LINE: f32 = 1.2;
const GLYPH_TOP: f32 = 0.24;
/// How quickly a meter slides to its new value: the share of the way left it goes in a second,
/// as a rate.
pub const SLIDE_RATE: f32 = 5.0;
/// How long the glow of the seat on impulse takes to breathe once, in seconds.
pub const BREATH: f32 = 2.4;

/// A figure's pop `t` seconds after it changed: how large it is drawn (1 is its size) and how
/// much of the seat's paint is in its color (0 to 1); none once it is over. It grows quickly,
/// a little past its most, and settles back.
pub fn pop(t: f32) -> Option<(f32, f32)> {
    if !(0.0..POP).contains(&t) {
        return None;
    }
    let x = t / POP;
    let up = 0.22;
    let grown = if x < up {
        ease_out(x / up)
    } else {
        let back = (x - up) / (1.0 - up);
        // Back down with a small swing past its size.
        (1.0 - back) * (1.0 - back) * (1.0 + 0.6 * (back * PI).sin())
    };
    let flash = (1.0 - x).powf(0.8);
    Some((1.0 + POP_GROW * grown, flash))
}

/// What a figure gained or lost, `t` seconds after: how much of its way up it has risen (0 to 1:
/// `rise_span`) and how shown it is (0 to 1); none once it has faded.
pub fn rise(t: f32) -> Option<(f32, f32)> {
    if !(0.0..RISE).contains(&t) {
        return None;
    }
    let x = t / RISE;
    let shown = if x < 0.08 {
        x / 0.08
    } else if x < 0.55 {
        1.0
    } else {
        1.0 - (x - 0.55) / 0.45
    };
    Some((ease_out(x), shown.clamp(0.0, 1.0)))
}

/// Where what a figure gained or lost stands beside the figure, at its shoulder, in a line of
/// figures `row` tall (at scale 1): the top of its words' line, from where its top is level with
/// the figure's (`FIGURE_TYPE`, on its line's middle) to where it meets the line's top. It
/// rises a little and never leaves the line: the seat's name is over it, and beside the figure's
/// middle it would read as a sum with it.
pub fn rise_span(row: f32) -> (f32, f32) {
    let figure_top = ((row - LINE * FIGURE_TYPE) / 2.0 + GLYPH_TOP * FIGURE_TYPE).max(0.0);
    let to = -GLYPH_TOP * DELTA_TYPE;
    (figure_top + to, to)
}

/// A meter at `now` (its share full), `dt` seconds on towards `to`: most of the way quickly, the
/// rest slower, at it once it is within a thousandth.
pub fn slide(now: f32, to: f32, dt: f32) -> f32 {
    let next = to + (now - to) * (-SLIDE_RATE * dt.max(0.0)).exp();
    if (next - to).abs() < 0.001 { to } else { next }
}

/// How what a figure gained or lost reads: "+2", "−1".
pub fn delta_words(change: i64) -> String {
    if change >= 0 {
        format!("+{change}")
    } else {
        format!("\u{2212}{}", change.unsigned_abs())
    }
}

// ---------------------------------------------------------------------------------------------
// The light round a plaque.

/// The light's uniform round a seat's plaque, at a scale, running (`crown` false) or crowning,
/// this strong: once round in five seconds, its tails a fifth of the way round.
pub fn light_uniform(paint: Color, scale: f32, crown: bool, strength: f32) -> LightUniform {
    let edge = Edge {
        out: LIGHT_OUT * scale,
        radius: 10.0 * scale,
        line: 1.6 * scale,
        reach: 5.0 * scale,
        rounds: 0.2,
        tail: 0.2,
    };
    panel_art::light(paint, edge, crown, strength)
}

// ---------------------------------------------------------------------------------------------
// The board in the window.

/// What the board shows now, and what it was built for.
#[derive(Resource, Debug, Default)]
pub struct Board {
    /// The sheet, while a game whose look has a board is watched.
    sheet: Option<Sheet>,
    /// The look's, while it shows.
    look: Option<StatusLook>,
    /// The game's id and the watch's number.
    game: Option<(String, u64)>,
    /// How it fits the window.
    fit: Fit,
    /// How much taller it could be in the room it has.
    spare: f32,
    /// What it was last built for: it is built again when this changes.
    built: Option<Shape>,
    /// What changed since the last look, to pop.
    changes: Vec<Change>,
}

/// What a seat's plaque's nodes depend on: its seat, its color, its values (counter, how each
/// shows, its most), how its figures are spaced, its portraits' pieces and how many details it has.
type SeatShape = (
    u32,
    String,
    Vec<(String, Shows, Option<u32>)>,
    Spacing,
    Vec<String>,
    usize,
);

/// What the board's nodes depend on: anything else is changed in place.
#[derive(Debug, Clone, PartialEq)]
struct Shape {
    watch: u64,
    game: String,
    seats: Vec<SeatShape>,
    globals: Vec<String>,
    heading: bool,
    page: Option<String>,
    line: Option<Line>,
    track: Option<TrackLine>,
    holdings: Vec<Holding>,
    timed: bool,
    fit: (u32, bool),
    on_face: bool,
}

impl Board {
    /// The scale the board is drawn at, while it shows.
    pub fn scale(&self) -> Option<f32> {
        self.sheet.as_ref().map(|_| self.fit.scale)
    }
}

impl Shape {
    fn of(watch: u64, game: &str, sheet: &Sheet, fit: Fit, on_face: bool) -> Self {
        Shape {
            watch,
            game: game.to_string(),
            seats: sheet
                .plaques
                .iter()
                .map(|p| {
                    (
                        p.seat,
                        p.color.clone(),
                        p.values
                            .iter()
                            .map(|v| (v.counter.clone(), v.shows, v.most))
                            .collect(),
                        figures_spacing(&p.taken(), fit.compact),
                        p.portraits.iter().map(|p| p.piece.clone()).collect(),
                        p.details.len(),
                    )
                })
                .collect(),
            globals: sheet
                .heading
                .globals
                .iter()
                .map(|g| g.label.clone())
                .collect(),
            heading: sheet.heading.any(),
            page: sheet.heading.page.clone(),
            line: sheet.heading.line.clone(),
            track: sheet.heading.track.clone(),
            holdings: sheet.heading.holdings.clone(),
            timed: sheet.plaques.iter().any(|p| p.timed),
            fit: ((fit.scale * 1000.0).round() as u32, fit.compact),
            on_face,
        }
    }
}

/// The board's root: the first of the column's panels.
#[derive(Component)]
pub struct StatusBoard;

/// The pictures of the board, by file, each loaded once.
#[derive(Resource, Debug, Default)]
struct Pictures(HashMap<String, Handle<Image>>);

impl Pictures {
    /// The picture of file `file`; none to draw where nothing loads pictures (a test).
    fn get(&mut self, server: Option<&AssetServer>, file: &str) -> Handle<Image> {
        let Some(server) = server else {
            return Handle::default();
        };
        self.0
            .entry(file.to_string())
            .or_insert_with(|| server.load(crate::assets::path(file)))
            .clone()
    }
}

/// A seat's plaque: a click on it opens the seat's card.
#[derive(Component, Debug, Clone, Copy)]
struct PlaqueOf(u32);

/// A part of a plaque that is drawn in the seat's paint: its paint layer.
#[derive(Component)]
struct PaintLayer(u32);

/// The light over a seat's plaque.
#[derive(Component)]
struct LightOf(u32);

/// The glow behind a seat's medallion, and how shown it is now.
#[derive(Component)]
struct GlowOf(u32);

/// A seat's figure for one of its counters.
#[derive(Component, Debug, Clone, PartialEq)]
struct Figure {
    seat: u32,
    counter: String,
}

/// After a meter's figure, the most it may come to.
#[derive(Component, Debug, Clone, PartialEq)]
struct MostOf {
    seat: u32,
    counter: String,
}

/// One of a counter's slots, the `n`th.
#[derive(Component, Debug, Clone, PartialEq)]
struct Slot {
    seat: u32,
    counter: String,
    n: u32,
}

/// A counter's meter's fill, and how full it is drawn now (it slides to the value).
#[derive(Component, Debug, Clone, PartialEq)]
struct MeterFill {
    seat: u32,
    counter: String,
    now: f32,
}

/// A seat's portrait of a kind of piece.
#[derive(Component, Debug, Clone, PartialEq)]
struct PortraitOf {
    seat: u32,
    piece: String,
}

/// The heading's words, and a global's figure.
#[derive(Component)]
struct Title;

#[derive(Component)]
struct GlobalFigure(usize);

/// A seat's first player's mark, its player's line and its clock.
#[derive(Component)]
struct FirstMark(u32);

#[derive(Component)]
struct PlayerLine(u32);

#[derive(Component)]
struct Clock(u32);

/// A figure popping: since when, and the paint it flashes in.
#[derive(Component, Debug, Clone, Copy)]
struct Popping {
    t: f32,
    paint: Color,
    rest: Color,
}

/// What a figure gained or lost, rising beside it within its line: the top of its words' line
/// from `from` to `to` (`rise_span`, at scale 1).
#[derive(Component, Debug, Clone, Copy)]
struct Rising {
    t: f32,
    scale: f32,
    color: Color,
    from: f32,
    to: f32,
}

/// The color a figure rests in, and the board's other words.
/// The board's lettering: figures and labels in bone, the heading in tarnished gold, the
/// players' names quieter, each with a shadow of ink.
const FIGURE: Color = BONE;
const LABEL: Color = BONE;
const TITLE: Color = GOLD;
/// The heading under the pointer, where a click on it opens something.
const TITLE_LIT: Color = Color::srgb(1.0, 0.92, 0.70);
const PLAYER: Color = Color::srgb(0.698, 0.667, 0.596);
const QUIET: Color = Color::srgb(0.60, 0.58, 0.54);
const INK: Color = panel_art::INK;
/// A plain plaque's ground and edge, where the look has no picture.
const PLAIN_PLAQUE: Color = Color::srgba(0.10, 0.11, 0.13, 0.96);
const PLAIN_EDGE: Color = Color::srgba(1.0, 1.0, 1.0, 0.10);
/// How faint a portrait not in play is, and a medallion's glow while the seat waits.
const DIM: f32 = 0.32;
const GLOW_RESTING: f32 = 0.4;
/// How bright the plaques of the seats the game is not waiting for are, and their paint, while
/// it waits for another: a touch dimmer, so that one stands out.
const RESTING: f32 = 0.85;
const RESTING_PAINT: f32 = 0.7;

fn spawn_board(mut commands: Commands, column: Option<Single<Entity, With<SideColumn>>>) {
    let board = commands
        .spawn((
            Name::new("Status board"),
            StatusBoard,
            Raised::Sheet,
            Node {
                display: Display::None,
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                // Where the column is wider than it: a seat's card is laid beside it (`card.rs`).
                align_self: AlignSelf::FlexEnd,
                width: px(WIDTH),
                padding: UiRect::all(px(PAD)),
                ..default()
            },
        ))
        .id();
    if let Some(column) = column {
        commands.entity(*column).insert_children(0, &[board]);
    }
}

/// Reads what the board shows from the table, and how it fits the window.
#[allow(clippy::too_many_arguments)]
fn read(
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    (windows, face): (Query<&Window, With<PrimaryWindow>>, Res<OnFace>),
    mut board: ResMut<Board>,
    mut watcher: ResMut<Watcher>,
    mut on_board: ResMut<OnBoard>,
    mut last: Local<Option<(f32, OnFace)>>,
) {
    let height = windows.single().map_or(1080.0, |w| w.height());
    let window_changed = *last != Some((height, *face));
    *last = Some((height, *face));
    let looks_changed = appearances.as_ref().is_some_and(|a| a.is_changed());
    if !watch.is_changed() && !looks_changed && !window_changed {
        return;
    }
    let found = watch
        .table
        .as_ref()
        .zip(appearances.as_deref())
        .and_then(|(table, a)| {
            let look = a.for_game(&table.info.id)?;
            let status = look.status.as_ref()?;
            let shown = watch.shown()?;
            Some((
                table.info.id.clone(),
                status.clone(),
                sheet(table, shown, look, status, a),
            ))
        });
    on_board.set_if_neq(OnBoard(found.is_some()));
    let Some((game, look, sheet)) = found else {
        if board.sheet.is_some() {
            board.sheet = None;
            board.look = None;
            board.game = None;
        }
        watcher.forget();
        return;
    };
    let rows: Vec<Rows> = sheet.plaques.iter().map(Rows::of).collect();
    let head = sheet.heading.height();
    let (full, compact) = (
        board_height(&rows, head, false),
        board_height(&rows, head, true),
    );
    let fitted = match face.0 {
        Some(face) => fit_face(face, full, compact),
        None => fit(height, room(height), full, compact),
    };
    let tall = if fitted.compact { compact } else { full };
    let spare = match face.0 {
        Some(face) => face_room(face) - (tall + ROUND_IT) * fitted.scale,
        None => room(height) - tall * fitted.scale,
    };
    let changes = watcher.look(watch.id(), &sheet);
    board.changes.extend(changes);
    board.fit = fitted;
    board.spare = spare;
    board.look = Some(look);
    board.game = Some((game, watch.id()));
    board.sheet = Some(sheet);
}

/// Builds the board again when what its nodes depend on changed; shows it, or hides it.
#[allow(clippy::too_many_arguments)]
fn build(
    mut commands: Commands,
    mut board: ResMut<Board>,
    fonts: Option<Res<UiFonts>>,
    server: Option<Res<AssetServer>>,
    mut pictures: ResMut<Pictures>,
    mut lights: Option<ResMut<Assets<RunningLight>>>,
    root: Option<Single<(Entity, &mut Node), With<StatusBoard>>>,
    (tab, chat, on_face): (Res<Tabs>, Option<Res<crate::chat::GameChat>>, Res<OnFace>),
) {
    let chosen = tab.chosen;
    let writing = chat.as_deref().map_or("", |c| c.writing());
    if !board.is_changed() {
        return;
    }
    let Some(root) = root else {
        return;
    };
    let (root, mut node) = root.into_inner();
    let (Some(sheet), Some(look), Some((game, watch))) = (
        board.sheet.as_ref(),
        board.look.as_ref(),
        board.game.as_ref(),
    ) else {
        if node.display != Display::None {
            node.display = Display::None;
            commands.entity(root).despawn_related::<Children>();
        }
        board.bypass_change_detection().built = None;
        return;
    };
    let shape = Shape::of(*watch, game, sheet, board.fit, on_face.0.is_some());
    if board.built.as_ref() == Some(&shape) {
        return;
    }
    let Some(fonts) = fonts else {
        return;
    };
    let server = server.as_deref();
    let fit = board.fit;
    let s = fit.scale;
    node.display = Display::Flex;
    node.width = px(WIDTH * s);
    node.padding = UiRect::all(px(PAD * s));
    let mut picture = |file: &str| pictures.get(server, file);
    let frame = look.frame.as_deref().map(&mut picture);
    let mut root_cmd = commands.entity(root);
    root_cmd.despawn_related::<Children>();
    match frame {
        Some(image) => {
            root_cmd.insert((
                sliced(image, look.frame_cut, s, Color::WHITE),
                BackgroundColor(Color::NONE),
            ));
        }
        None => {
            root_cmd.insert(BackgroundColor(colors::PANEL));
            root_cmd.remove::<ImageNode>();
            node.border_radius = BorderRadius::all(px(12.0 * s));
        }
    }
    let face = |px: f32| match look.face {
        Face::Serif => fonts.serif(px * s),
        Face::Sans => fonts.semibold(px * s),
    };
    let sans = |px: f32| fonts.regular(px * s);
    let divider = look.divider.as_deref().map(&mut picture);
    let crest = look.crest.as_deref().map(&mut picture);
    let plate = look.heading.as_deref().map(&mut picture);
    // The heading's own, or as tall as a track under its words makes it.
    let tall = look
        .track
        .as_ref()
        .filter(|t| sheet.heading.track.is_some() && t.plate.is_some());
    let heading_plate = tall.map_or(&look.heading, |t| &t.plate);
    let heading_plate = heading_plate.as_deref().map(&mut picture);
    let plate_hover = tall.map_or(&look.heading_hover, |t| &t.plate_hover);
    let plate_hover = plate_hover.as_deref().map(&mut picture);
    let ring = look.portrait_ring.as_deref().map(&mut picture);
    let first_mark = look.first_mark.as_deref().map(&mut picture);
    let plaque = look.plaque.as_deref().map(&mut picture);
    let plaque_paint = look.plaque_paint.as_deref().map(&mut picture);
    let medallion = look.medallion.as_deref().map(&mut picture);
    let medallion_glow = look.medallion_glow.as_deref().map(&mut picture);
    let mut icons: HashMap<String, Handle<Image>> = HashMap::new();
    for file in
        look.values
            .iter()
            .flat_map(|v| [&v.icon, &v.slot, &v.slot_full, &v.meter, &v.meter_fill])
            .chain(look.globals.iter().map(|g| &g.icon))
            .chain(look.holdings.iter().map(|h| &h.icon))
            .chain(sheet.heading.track.iter().flat_map(|t| [&t.icon, &t.end]))
            .chain(
                sheet.heading.line.iter().flat_map(|l| {
                    std::iter::once(&l.picture).chain(l.counts.iter().map(|c| &c.icon))
                }),
            )
            .flatten()
            .chain(look.emblems.values())
            .chain(
                sheet
                    .plaques
                    .iter()
                    .flat_map(|p| p.portraits.iter().map(|q| &q.picture)),
            )
    {
        icons.insert(file.clone(), picture(file));
    }
    let icon = |file: &Option<String>| file.as_ref().and_then(|f| icons.get(f).cloned());
    let paints: HashMap<u32, Color> = sheet.plaques.iter().map(|p| (p.seat, p.paint)).collect();
    let dots = |seat: u32| paints.get(&seat).copied().into_iter().collect::<Vec<_>>();
    commands.entity(root).with_children(|b| {
        // The crest over the middle of the frame's top edge, under all else.
        if let Some(crest) = &crest {
            b.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px(-CREST_OUT * s),
                    height: px(CREST * s),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                // What moves in it while the server is waited for is over the heading.
                ZIndex(1),
                crate::crest_wait::Crest {
                    middle: CREST_MIDDLE * CREST * s,
                    scale: s,
                },
                Pickable::IGNORE,
                children![(
                    Node {
                        height: px(CREST * s),
                        ..default()
                    },
                    ImageNode::new(crest.clone()),
                    Pickable::IGNORE,
                )],
            ));
        }
        if sheet.heading.any() {
            let cut = |image| (image, look.heading_cut);
            let plate = plate.clone().map(cut);
            let heading_plate = heading_plate.clone().map(cut);
            heading(b, sheet, s, heading_plate, plate_hover, &face, &icon);
            b.spawn((
                Node {
                    width: percent(100),
                    height: px(UNDER_HEADING * s),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_shrink: 0.0,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|d| match &divider {
                Some(image) => {
                    d.spawn((
                        Node {
                            width: percent(100),
                            height: px(UNDER_HEADING * s),
                            ..default()
                        },
                        ImageNode::new(image.clone()).with_mode(NodeImageMode::Stretch),
                        Pickable::IGNORE,
                    ));
                }
                None => {
                    d.spawn((
                        Node {
                            width: percent(100),
                            height: px(1),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                        Pickable::IGNORE,
                    ));
                }
            });
            if !sheet.heading.holdings.is_empty() {
                holdings_line(b, &sheet.heading.holdings, s, &plate, &icon);
            }
            if let Some(line) = &sheet.heading.line {
                status_line(b, line, s, plate.clone(), &face, &icon);
            }
        }
        let mut making = Making {
            s,
            on_face: on_face.0.is_some(),
            fonts: &fonts,
            look,
            picture: &mut picture,
        };
        let seats = chat_page::seats(&mut making, sheet);
        tabs::row(b, &mut making, chosen, &seats);
        let rows: Vec<Rows> = sheet.plaques.iter().map(Rows::of).collect();
        let tall = page_height(&rows, fit.compact) * s;
        b.spawn((
            Pages { tall },
            Node {
                height: px(page_tall(chosen, tall, board.spare)),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                margin: UiRect::top(px(UNDER_TABS * s)),
                ..default()
            },
        ))
        .with_children(|pages| {
            pages
                .spawn((
                    PageOf(Tab::Seats),
                    Node {
                        display: tabs::display(chosen == Tab::Seats),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(GAP * s),
                        height: percent(100),
                        ..default()
                    },
                ))
                .with_children(|list| {
                    for p in &sheet.plaques {
                        let parts = PlaqueParts {
                            ring: ring.clone(),
                            plaque: plaque.clone(),
                            plaque_paint: plaque_paint.clone(),
                            medallion: medallion.clone(),
                            medallion_glow: medallion_glow.clone(),
                            first_mark: first_mark.clone(),
                            emblem: look
                                .emblems
                                .get(&p.color)
                                .and_then(|f| icons.get(f).cloned()),
                        };
                        let light = lights.as_mut().map(|l| {
                            l.add(RunningLight {
                                light: light_uniform(p.paint, s, false, 0.0),
                            })
                        });
                        let lettering = Lettering {
                            face: &face,
                            sans: &sans,
                            icon: &icon,
                            dots: &dots,
                        };
                        plaque_node(list, p, look, &parts, fit, light, &lettering);
                    }
                });
            chat_page::spawn(
                pages,
                &mut making,
                chosen == Tab::Chat,
                writing,
                seats.clone(),
            );
            history_page::spawn(pages, &mut making, chosen == Tab::History, seats);
        });
    });
    board.bypass_change_detection().built = Some(shape);
}

/// What the board's parts are made with as it is built: its scale, its lettering, its look,
/// and the look's pictures by file.
pub(crate) struct Making<'a> {
    pub s: f32,
    /// It is on a face of its own (`side::OnFace`): there is nothing beside it.
    pub on_face: bool,
    pub fonts: &'a UiFonts,
    pub look: &'a StatusLook,
    pub picture: &'a mut dyn FnMut(&str) -> Handle<Image>,
}

impl Making<'_> {
    /// The look's picture `file`, if it names one.
    pub fn picture(&mut self, file: &Option<String>) -> Option<Handle<Image>> {
        file.as_deref().map(&mut *self.picture)
    }

    /// The look's face at `px` pixels (at scale 1).
    pub fn face(&self, px: f32) -> TextFont {
        match self.look.face {
            Face::Serif => self.fonts.serif(px * self.s),
            Face::Sans => self.fonts.semibold(px * self.s),
        }
    }
}

/// The pages under the tabs, as tall as the seats' plaques (`tall`), but for the history's.
#[derive(Component)]
pub(crate) struct Pages {
    tall: f32,
}

/// Makes the pages as tall as the one chosen is to be ([`page_tall`]).
fn stretch(tabs: Res<Tabs>, board: Res<Board>, mut pages: Query<(&Pages, &mut Node)>) {
    for (pages, mut node) in &mut pages {
        let tall = px(page_tall(tabs.chosen, pages.tall, board.spare));
        if node.height != tall {
            node.height = tall;
        }
    }
}

/// A list of a page whose lines stand at its foot while they are fewer than it has room for,
/// the latest last (the chat's, the moves'); once they fill it, it scrolls as any list.
#[derive(Component)]
pub(crate) struct FromBottom;

/// Where a list's lines stand: at its foot while they fit, from its top once they do not, so
/// that every one may be scrolled to.
pub fn from_bottom(content: f32, room: f32) -> JustifyContent {
    if content > room + 0.5 {
        JustifyContent::FlexStart
    } else {
        JustifyContent::FlexEnd
    }
}

/// Stands each list's lines at its foot while they fit (`from_bottom`), once laid out: their
/// heights and the gaps between them against the list's own.
fn stand_at_foot(
    mut lists: Query<(&ComputedNode, &mut Node, Option<&Children>), With<FromBottom>>,
    lines: Query<&ComputedNode, Without<FromBottom>>,
) {
    for (computed, mut node, children) in &mut lists {
        let heights: Vec<f32> = children
            .into_iter()
            .flat_map(|c| c.iter())
            .filter_map(|c| lines.get(c).ok())
            .map(|c| c.size().y)
            .filter(|h| *h > 0.0)
            .collect();
        let gap = match node.row_gap {
            Val::Px(v) => v / computed.inverse_scale_factor().max(1e-6),
            _ => 0.0,
        };
        let content = heights.iter().sum::<f32>() + gap * heights.len().saturating_sub(1) as f32;
        let want = from_bottom(content, computed.size().y);
        if node.justify_content != want {
            node.justify_content = want;
        }
    }
}

/// A page of the board: the tab it is shown under.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageOf(pub Tab);

/// What a click on the heading, or on a half of the line under it, opens: an entry of the book,
/// or a section it sets apart.
#[derive(Component, Debug, Clone, PartialEq)]
enum Opens {
    Entry(String),
    Page(String),
}

/// The line under the heading: two halves side by side on the heading's plate, the left the
/// entry's picture and words, the right each number with its icon; a half with somewhere to go
/// is a button that opens it.
fn status_line(
    b: &mut ChildSpawnerCommands,
    line: &Line,
    s: f32,
    plate: Option<(Handle<Image>, [f32; 4])>,
    face: &dyn Fn(f32) -> TextFont,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
) {
    let shadow = TextShadow {
        offset: Vec2::splat(1.5 * s),
        color: INK,
    };
    let picture = |p: &mut ChildSpawnerCommands, file: &Option<String>| {
        if let Some(image) = icon(file) {
            p.spawn((
                Node {
                    width: px(LINE_ICON * s),
                    height: px(LINE_ICON * s),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(image),
                Pickable::IGNORE,
            ));
        }
    };
    let mut row = b.spawn((
        Node {
            height: px(STATUS_LINE * s),
            flex_shrink: 0.0,
            column_gap: px(8.0 * s),
            margin: UiRect::bottom(px(UNDER_LINE * s)),
            ..default()
        },
        Pickable::IGNORE,
    ));
    row.with_children(|row| {
        line_half(row, line.entry.clone().map(Opens::Entry), s, &plate).with_children(|h| {
            picture(h, &line.picture);
            h.spawn((
                Text::new(line.name.to_uppercase()),
                face(LINE_TYPE),
                TextColor(TITLE),
                TextLayout::no_wrap(),
                bevy::text::LetterSpacing::Px(HEADING_SPACING * s),
                shadow,
                Pickable::IGNORE,
            ));
        });
        line_half(row, line.page.clone().map(Opens::Page), s, &plate).with_children(|h| {
            for count in &line.counts {
                h.spawn((
                    Node {
                        column_gap: px(3.0 * s),
                        margin: UiRect::horizontal(px(3.0 * s)),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|c| {
                    picture(c, &count.icon);
                    c.spawn((
                        Text::new(count.value.to_string()),
                        face(LINE_TYPE + 2.0),
                        TextColor(FIGURE),
                        shadow,
                        Pickable::IGNORE,
                    ));
                });
            }
        });
    });
}

/// A kind of thing seats hold, as it is told under the heading, and one emblem after its icon.
#[derive(Component, Debug, Clone, PartialEq)]
struct HoldingShown(Holding);

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct HeldBy(u32);

/// What seats hold, under the heading: each kind on the heading's plate, side by side, its icon and after
/// it its holders' emblems, one for each held.
fn holdings_line(
    b: &mut ChildSpawnerCommands,
    holdings: &[Holding],
    s: f32,
    plate: &Option<(Handle<Image>, [f32; 4])>,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
) {
    let mut row = b.spawn((
        Node {
            height: px(STATUS_LINE * s),
            flex_shrink: 0.0,
            column_gap: px(8.0 * s),
            margin: UiRect::bottom(px(UNDER_LINE * s)),
            ..default()
        },
        Pickable::IGNORE,
    ));
    row.with_children(|row| {
        for holding in holdings {
            let many: usize = holding.held.iter().map(|h| h.many).sum();
            let size = HELD * (HELD_FIT as f32 / many.max(1) as f32).min(1.0);
            let square = |side: f32| Node {
                width: px(side * s),
                height: px(side * s),
                flex_shrink: 0.0,
                ..default()
            };
            let mut half = line_half(row, None, s, plate);
            half.insert((
                HoldingShown(holding.clone()),
                Hovered::default(),
                Pickable::default(),
            ));
            half.entry::<Node>().and_modify(move |mut node| {
                node.justify_content = JustifyContent::Start;
                node.column_gap = px(3.0 * s);
            });
            half.with_children(|half| {
                let mut first = half.spawn((square(LINE_ICON), Pickable::IGNORE));
                if let Some(image) = icon(&holding.icon) {
                    first.insert(ImageNode::new(image));
                }
                for (nth, held) in holding
                    .held
                    .iter()
                    .flat_map(|h| std::iter::repeat_n(h, h.many))
                    .enumerate()
                {
                    let mut node = square(size);
                    // The first of them clear of the icon.
                    node.margin.left = px(if nth == 0 { 4.0 * s } else { 0.0 });
                    let mut one = half.spawn((HeldBy(held.seat), Pickable::IGNORE));
                    match icon(&held.emblem) {
                        Some(image) => {
                            one.insert((node, ImageNode::new(image)));
                        }
                        // A dot in the seat's paint, where the look has no emblem for it.
                        None => {
                            node.border_radius = BorderRadius::MAX;
                            one.insert((node, BackgroundColor(held.paint)));
                        }
                    }
                }
            });
        }
    });
}

/// The pointer over what seats hold says who holds how many, and what for.
fn say_holdings(holdings: Query<(&HoldingShown, &Hovered)>, mut saying: ResMut<Saying>) {
    if let Some((shown, _)) = holdings.iter().find(|(_, over)| over.0) {
        saying.0 = Some(shown.0.said());
    }
}

/// The heading's second line, which tells a track: its icon and its words, then its numbers,
/// those the marker has passed dim and the one it stands at in a lit frame, and the picture for
/// the place past them.
fn track_line(
    b: &mut ChildSpawnerCommands,
    track: &TrackLine,
    s: f32,
    face: &dyn Fn(f32) -> TextFont,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
) {
    let shadow = TextShadow {
        offset: Vec2::splat(1.5 * s),
        color: INK,
    };
    b.spawn((
        TrackRow,
        Node {
            width: percent(100),
            height: px(TRACK_STEP * s),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: px(5.0 * s),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        let picture = |p: &mut ChildSpawnerCommands, file: &Option<String>, size: f32, a: f32| {
            if let Some(image) = icon(file) {
                p.spawn((
                    Node {
                        width: px(size * s),
                        height: px(size * s),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    ImageNode::new(image).with_color(Color::WHITE.with_alpha(a)),
                    Pickable::IGNORE,
                ));
            }
        };
        picture(row, &track.icon, TRACK_ICON, 1.0);
        if let Some(label) = &track.label {
            row.spawn((
                Text::new(label.to_uppercase()),
                face(TRACK_LABEL),
                TextColor(TITLE),
                TextLayout::no_wrap(),
                bevy::text::LetterSpacing::Px(HEADING_SPACING * s),
                shadow,
                Node {
                    flex_shrink: 0.0,
                    margin: UiRect::right(px(3.0 * s)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        }
        let steps = track.spaces.len() + usize::from(track.end.is_some());
        for index in 0..steps {
            let step = track.step(index);
            let mut place = row.spawn((
                TrackStep(step),
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    max_width: px((TRACK_STEP + 6.0) * s),
                    height: px(TRACK_STEP * s),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1.5 * s)),
                    border_radius: BorderRadius::all(px(5.0 * s)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            if step == Step::Here {
                place.insert((
                    BorderColor::all(track.lit),
                    BackgroundColor(track.lit.with_alpha(0.22)),
                    BoxShadow::new(track.lit.with_alpha(0.6), px(0), px(0), px(0), px(6.0 * s)),
                ));
            }
            place.with_children(|place| match track.spaces.get(index) {
                Some(number) => {
                    place.spawn((
                        Text::new(number.to_string()),
                        face(TRACK_TYPE),
                        TextColor(match step {
                            Step::Passed => FIGURE.with_alpha(0.3),
                            Step::Here => FIGURE,
                            Step::Ahead => FIGURE.with_alpha(0.75),
                        }),
                        TextLayout::no_wrap(),
                        shadow,
                        Pickable::IGNORE,
                    ));
                }
                None => {
                    let a = if step == Step::Here { 1.0 } else { 0.7 };
                    picture(place, &track.end, TRACK_STEP - 4.0, a);
                }
            });
        }
    });
}

/// The line that tells a track, and each of its places as it shows.
#[derive(Component)]
struct TrackRow;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct TrackStep(Step);

/// A half of the line under the heading, on the heading's plate: a button where it leads
/// somewhere.
fn line_half<'a>(
    row: &'a mut ChildSpawnerCommands,
    to: Option<Opens>,
    s: f32,
    plate: &Option<(Handle<Image>, [f32; 4])>,
) -> EntityCommands<'a> {
    let mut node = row.spawn(Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        column_gap: px(6.0 * s),
        // Clear of the plate's ends, as much of them as is drawn.
        padding: UiRect::horizontal(px(plate
            .as_ref()
            .map_or(10.0, |(_, cut)| (0.3 * cut[0]).max(10.0))
            * s)),
        overflow: Overflow::clip(),
        ..default()
    });
    match plate {
        Some((image, cut)) => {
            node.insert(sliced(image.clone(), *cut, s, Color::WHITE));
        }
        None => {
            node.insert(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06)));
        }
    }
    match to {
        Some(to) => {
            node.insert((to, Button, observe(open_page)));
        }
        None => {
            node.insert(Pickable::IGNORE);
        }
    }
    node
}

/// A click on the heading or on a half of the line under it: its page of the book, on its own
/// beside the board, read as the player's seat would (the first seat's, for a spectator). The same
/// click again puts it away.
fn open_page(
    activate: On<Activate>,
    opens: Query<&Opens>,
    (watch, board, library): (
        Res<WatchStatus>,
        Res<Board>,
        Option<Res<crate::codex::Library>>,
    ),
    mut cards: ResMut<SeatCards>,
    mut reading: ResMut<card::Reading>,
) {
    let (Ok(opens), Some(table), Some(sheet), Some(look), Some(shown)) = (
        opens.get(activate.entity),
        watch.table.as_ref(),
        board.sheet.as_ref(),
        board.look.as_ref(),
        watch.shown(),
    ) else {
        return;
    };
    let Some(seat) = sheet
        .plaques
        .iter()
        .find(|p| p.yours)
        .or(sheet.plaques.first())
        .map(|p| p.seat)
    else {
        return;
    };
    let Some(book) = look
        .card
        .codex
        .as_ref()
        .and_then(|file| library.as_ref()?.of(&table.info.id, file))
    else {
        return;
    };
    let page = match opens {
        Opens::Entry(id) | Opens::Page(id) => id,
    };
    if let Some(place) = card::place_named(book, shown, seat, page) {
        card::read_alone(&mut cards, &mut reading, &table.room_code, seat, place);
    }
}

/// The heading where a click opens a page of the book (`Opens`): its plate, and the same under
/// the pointer.
#[derive(Component, Debug, Clone)]
struct HeadingButton {
    plate: Option<Handle<Image>>,
    hover: Option<Handle<Image>>,
}

/// The heading as it stands: lit under the pointer where a click on it opens something, its
/// words with it.
#[allow(clippy::type_complexity)]
fn light_heading(
    mut headings: Query<
        (
            Entity,
            &HeadingButton,
            &Hovered,
            Option<&mut ImageNode>,
            &mut Outline,
        ),
        Changed<Hovered>,
    >,
    children: Query<&Children>,
    mut titles: Query<&mut TextColor, With<Title>>,
) {
    for (entity, heading, hovered, image, mut outline) in &mut headings {
        let lit = hovered.get();
        let picture = heading.hover.as_ref().filter(|_| lit);
        if let (Some(mut image), Some(plate)) = (image, picture.or(heading.plate.as_ref())) {
            image.image = plate.clone();
        }
        // With no picture of its own for that, a line of gold round it.
        outline.color = if lit && heading.hover.is_none() {
            GOLD
        } else {
            Color::NONE
        };
        for child in children.iter_descendants(entity) {
            if let Ok(mut color) = titles.get_mut(child) {
                color.0 = if lit { TITLE_LIT } else { TITLE };
            }
        }
    }
}

/// The board's heading: the round and the phase, and the look's globals at its right, the track
/// it tells under them, on the look's plate where it has one; a button where the look has a page
/// for it to open.
fn heading(
    b: &mut ChildSpawnerCommands,
    sheet: &Sheet,
    s: f32,
    plate: Option<(Handle<Image>, [f32; 4])>,
    hover: Option<Handle<Image>>,
    face: &dyn Fn(f32) -> TextFont,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
) {
    let inset = if plate.is_some() { HEADING_IN } else { 0.0 };
    let track = sheet.heading.track.as_ref();
    let (tall, line) = match track {
        Some(_) => (HEADING + TRACK_LINE, TITLE_LINE),
        None => (HEADING, HEADING),
    };
    let mut whole = b.spawn((
        Node {
            height: px(tall * s),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
        Raised::Plate,
    ));
    if let Some(page) = &sheet.heading.page {
        whole.insert((
            Opens::Page(page.clone()),
            HeadingButton {
                plate: plate.as_ref().map(|(image, _)| image.clone()),
                hover,
            },
            Button,
            Hovered::default(),
            Outline::new(px(1.5 * s), px(0), Color::NONE),
            observe(open_page),
        ));
    }
    if let Some((image, cut)) = plate {
        whole.insert(sliced(image, cut, s, Color::WHITE));
    }
    let size = heading_type(&sheet.heading.title(), sheet.heading.globals.len());
    let words = Node {
        height: px(line * s),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: px(8.0 * s),
        padding: UiRect::horizontal(px(inset * s)),
        ..default()
    };
    whole.with_children(|whole| {
        let mut row = whole.spawn((words, Pickable::IGNORE));
        row.with_children(|row| {
            row.spawn((
                Title,
                Text::new(sheet.heading.title()),
                face(size),
                TextColor(TITLE),
                TextLayout::no_wrap(),
                bevy::text::LetterSpacing::Px(HEADING_SPACING * s),
                TextShadow {
                    offset: Vec2::splat(1.5 * s),
                    color: INK,
                },
                Pickable::IGNORE,
            ));
            row.spawn(Node {
                column_gap: px(10.0 * s),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|globals| {
                for (i, g) in sheet.heading.globals.iter().enumerate() {
                    globals
                        .spawn((Node {
                            column_gap: px(4.0 * s),
                            align_items: AlignItems::Center,
                            ..default()
                        },))
                        .with_children(|spot| {
                            if let Some(image) = icon(&g.icon) {
                                spot.spawn((
                                    Node {
                                        width: px(HEADING_ICON * s),
                                        height: px(HEADING_ICON * s),
                                        ..default()
                                    },
                                    ImageNode::new(image),
                                    Pickable::IGNORE,
                                ));
                            }
                            spot.spawn((
                                GlobalFigure(i),
                                Text::new(g.value.to_string()),
                                face(HEADING_FIGURE),
                                TextColor(FIGURE),
                                TextShadow {
                                    offset: Vec2::splat(1.5 * s),
                                    color: INK,
                                },
                                Pickable::IGNORE,
                            ));
                        });
                }
            });
        });
        if let Some(track) = track {
            track_line(whole, track, s, face, icon);
        }
    });
}

/// The pictures a plaque is drawn with.
struct PlaqueParts {
    ring: Option<Handle<Image>>,
    plaque: Option<Handle<Image>>,
    plaque_paint: Option<Handle<Image>>,
    medallion: Option<Handle<Image>>,
    medallion_glow: Option<Handle<Image>>,
    first_mark: Option<Handle<Image>>,
    emblem: Option<Handle<Image>>,
}

/// What a plaque is lettered and pictured with: the look's face and the interface's, the
/// pictures by file, and the dots of the seats a detail names.
struct Lettering<'a> {
    face: &'a dyn Fn(f32) -> TextFont,
    sans: &'a dyn Fn(f32) -> TextFont,
    icon: &'a dyn Fn(&Option<String>) -> Option<Handle<Image>>,
    dots: &'a dyn Fn(u32) -> Vec<Color>,
}

/// A seat's plaque: its medallion, its label, its player and its figures beside it, its meters
/// and slots under it; the light round it and the first player's mark over it.
fn plaque_node(
    list: &mut ChildSpawnerCommands,
    p: &Plaque,
    look: &StatusLook,
    parts: &PlaqueParts,
    fit: Fit,
    light: Option<Handle<RunningLight>>,
    lettering: &Lettering,
) {
    let Lettering {
        face,
        sans,
        icon,
        dots,
    } = *lettering;
    let s = fit.scale;
    let l = Lines::of(fit.compact);
    let seat = p.seat;
    let shadow = TextShadow {
        offset: Vec2::splat(1.5 * s),
        color: INK,
    };
    let mut plaque = list.spawn((
        PlaqueOf(seat),
        Button,
        Hovered::default(),
        Node {
            flex_direction: FlexDirection::Column,
            padding: UiRect {
                left: px(PLAQUE_PAD_X * s),
                right: px(PLAQUE_PAD_RIGHT * s),
                top: px(l.pad * s),
                bottom: px(l.pad * s),
            },
            row_gap: px(l.gap * s),
            height: px(plaque_height(Rows::of(p), fit.compact) * s),
            flex_shrink: 0.0,
            ..default()
        },
        observe(open_card),
    ));
    match &parts.plaque {
        Some(image) => {
            plaque.insert(sliced(image.clone(), look.plaque_cut, s, Color::WHITE));
        }
        None => {
            plaque.insert((BackgroundColor(PLAIN_PLAQUE), BorderColor::all(PLAIN_EDGE)));
            plaque.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::all(px(8.0 * s));
            });
        }
    }
    plaque.with_children(|pl| {
        // The paint: the look's layer, or a band down the plaque's left edge.
        match (&parts.plaque_paint, &parts.plaque) {
            (Some(image), _) => {
                pl.spawn((
                    PaintLayer(seat),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(0),
                        top: px(0),
                        bottom: px(0),
                        ..default()
                    },
                    sliced(image.clone(), look.plaque_cut, s, p.paint),
                    Pickable::IGNORE,
                ));
            }
            (None, None) => {
                pl.spawn((
                    PaintLayer(seat),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(0),
                        bottom: px(0),
                        width: px(4.0 * s),
                        border_radius: BorderRadius::left(px(8.0 * s)),
                        ..default()
                    },
                    BackgroundColor(p.paint),
                    Pickable::IGNORE,
                ));
            }
            (None, Some(_)) => {}
        }
        // The light, over the plaque and under its words.
        if let Some(light) = light {
            pl.spawn((
                LightOf(seat),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(-LIGHT_OUT * s),
                    right: px(-LIGHT_OUT * s),
                    top: px(-LIGHT_OUT * s),
                    bottom: px(-LIGHT_OUT * s),
                    ..default()
                },
                MaterialNode(light),
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
        }
        pl.spawn(Node {
            column_gap: px(MEDALLION_GAP * s),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|top| {
            medallion_node(top, p, parts, l.medallion * s, s);
            top.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                min_width: px(0),
                row_gap: px(l.gap * s),
                ..default()
            })
            .with_children(|beside| {
                // The label, and the clock at the right.
                beside
                    .spawn(Node {
                        height: px(l.label * s),
                        align_items: AlignItems::Center,
                        column_gap: px(6.0 * s),
                        overflow: Overflow::clip(),
                        ..default()
                    })
                    .with_children(|line| {
                        line.spawn((
                            Text::new(p.label.to_uppercase()),
                            face(LABEL_TYPE),
                            TextColor(LABEL),
                            TextLayout::no_wrap(),
                            bevy::text::LetterSpacing::Px(0.6 * s),
                            shadow,
                            Pickable::IGNORE,
                        ));
                        if p.timed {
                            line.spawn((
                                Node {
                                    margin: UiRect::left(Val::Auto),
                                    ..default()
                                },
                                Clock(seat),
                                Text::new(""),
                                face(SMALL_TYPE + 2.0),
                                TextColor(FIGURE),
                                shadow,
                                Pickable::IGNORE,
                            ));
                        }
                    });
                // The player, and the portraits at the right.
                beside
                    .spawn(Node {
                        height: px(l.player * s),
                        align_items: AlignItems::Center,
                        column_gap: px(6.0 * s),
                        ..default()
                    })
                    .with_children(|line| {
                        player_words(line, p, fit, sans);
                        portraits(line, p, fit, icon, parts.ring.as_ref());
                    });
                if p.numbers().next().is_some() {
                    let spacing = figures_spacing(&p.taken(), fit.compact);
                    // Where they are close, what room their figures leave goes between them.
                    // Nothing clips the line: what a figure gained or lost rises beside it.
                    let spread = if spacing.gap < VALUES_GAP {
                        JustifyContent::SpaceBetween
                    } else {
                        JustifyContent::Start
                    };
                    beside
                        .spawn(Node {
                            height: px(l.figures * s),
                            align_items: AlignItems::Center,
                            justify_content: spread,
                            column_gap: px(spacing.gap * s),
                            ..default()
                        })
                        .with_children(|line| {
                            for v in p.numbers() {
                                number(line, seat, v, (s, spacing), (face, sans), icon, shadow);
                            }
                        });
                }
            });
        });
        // Meters and slots under the medallion, the length of the plaque.
        if p.values.iter().any(|v| v.shows != Shows::Number) {
            pl.spawn(Node {
                height: px(l.low * s),
                align_items: AlignItems::Center,
                column_gap: px(12.0 * s),
                ..default()
            })
            .with_children(|line| {
                for v in p.values.iter().filter(|v| v.shows == Shows::Meter) {
                    meter(line, p, v, look, (s, l.low), (face, sans), icon, shadow);
                }
                for v in p.values.iter().filter(|v| v.shows == Shows::Slots) {
                    slots(line, p, v, look, (s, l.low), sans, icon);
                }
            });
        }
        for detail in &p.details {
            pl.spawn((
                Node {
                    height: px(DETAIL_LINE * s),
                    ..default()
                },
                Pickable::IGNORE,
                children![crate::browser::said(
                    sans(SMALL_TYPE),
                    QUIET,
                    detail,
                    dots,
                    9.0 * s
                )],
            ));
        }
        // The first player's mark, pinned to the plaque's top right corner.
        if let Some(mark) = &parts.first_mark {
            pl.spawn((
                FirstMark(seat),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(-4.0 * s),
                    top: px(-6.0 * s),
                    width: px(FIRST * s),
                    height: px(FIRST * s),
                    ..default()
                },
                ImageNode::new(mark.clone()),
                Raised::Boss,
                if p.first {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                Pickable::IGNORE,
            ));
        }
    });
}

/// The player's name at a seat, "open" while nobody sits there.
fn player_words(
    line: &mut ChildSpawnerCommands,
    p: &Plaque,
    fit: Fit,
    sans: &dyn Fn(f32) -> TextFont,
) {
    let s = fit.scale;
    line.spawn((
        PlayerLine(p.seat),
        Text::new(player_shown(p, fit.compact)),
        sans(PLAYER_TYPE),
        TextColor(if p.player.is_some() { PLAYER } else { QUIET }),
        TextLayout::no_wrap(),
        TextShadow {
            offset: Vec2::splat(1.0 * s),
            color: INK,
        },
        Node {
            flex_shrink: 1.0,
            min_width: px(0),
            overflow: Overflow::clip(),
            ..default()
        },
        Pickable::IGNORE,
    ));
}

/// What a plaque says of its player: the name, cut short where it would run into the portraits
/// after it, or "open".
pub fn player_shown(p: &Plaque, compact: bool) -> String {
    let Some(name) = &p.player else {
        return "open".into();
    };
    let mut room = beside_room(compact);
    if !p.portraits.is_empty() {
        room -= p.portraits.len() as f32 * (portrait_size(compact) + 4.0) + 6.0;
    }
    shortened(name, room, PLAYER_TYPE)
}

/// How wide the lines beside a plaque's medallion are, at scale 1.
pub fn beside_room(compact: bool) -> f32 {
    WIDTH
        - 2.0 * PAD
        - PLAQUE_PAD_X
        - PLAQUE_PAD_RIGHT
        - Lines::of(compact).medallion
        - MEDALLION_GAP
}

/// How a line of figures is drawn to fit beside the medallion, at scale 1: how large each icon is,
/// how far it is from its figure and one value from the next, and the figures' type; and the label that
/// stands for an icon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub icon: f32,
    pub icon_gap: f32,
    pub gap: f32,
    pub figure: f32,
    pub label: LabelFit,
}

/// How a label in an icon's place is written: in how many characters at most, and its type, at scale 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelFit {
    pub chars: usize,
    pub size: f32,
}

/// One with room enough.
const LABEL_FULL: LabelFit = LabelFit {
    chars: 12,
    size: SMALL_TYPE,
};

/// How many of a label's characters are written where `chars` may be: one more than that is written
/// whole, as an ellipsis is as wide as what it would stand for.
fn label_kept(label: usize, chars: usize) -> usize {
    if label <= chars + 1 { label } else { chars }
}

/// How wide a label of so many characters is, in `chars` at most, against its type's size: a little over
/// its letters' mean width for the capital it begins with, and more for the ellipsis of one that is cut.
fn label_ems(label: usize, chars: usize) -> f32 {
    let kept = label_kept(label, chars);
    let more = if label > kept { 0.45 } else { 0.1 };
    kept as f32 * MEAN_WIDTH + more
}

/// The fewest characters a label is cut to.
const LABEL_LEAST: usize = 4;

/// How a line of figures is spaced, each taking so much: the icons as tall as the line and the values
/// well apart while they fit beside the medallion; closer, and then the icons smaller, down to seven
/// tenths of the line, where they would not; then the labels in icons' places cut shorter; and where
/// that is not enough, all of it smaller, the figures too, so that the line never runs out of its plaque.
pub fn figures_spacing(values: &[Taken], compact: bool) -> Spacing {
    let line = Lines::of(compact).figures;
    let room = beside_room(compact);
    let n = values.len() as f32;
    let gaps = (n - 1.0).max(0.0);
    let icons = values.iter().filter(|v| v.label.is_none()).count() as f32;
    let figures =
        values.iter().map(|v| v.digits).sum::<usize>() as f32 * FIGURE_TYPE * FIGURE_WIDTH;
    let labels = |chars: usize| {
        let ems = values
            .iter()
            .filter_map(|v| v.label)
            .map(|l| label_ems(l, chars));
        ems.sum::<f32>() * SMALL_TYPE
    };
    let wide = |icon: f32, gap: f32, chars: usize| {
        icons * icon + labels(chars) + n * ICON_GAP + figures + gaps * gap
    };
    let spacing = |icon: f32, gap: f32, chars: usize, by: f32| Spacing {
        icon: icon * by,
        icon_gap: ICON_GAP * by,
        gap: gap * by,
        figure: FIGURE_TYPE * by,
        label: LabelFit {
            chars,
            size: SMALL_TYPE * by,
        },
    };
    let full = LABEL_FULL.chars;
    if wide(line, VALUES_GAP, full) <= room {
        return spacing(line, VALUES_GAP, full, 1.0);
    }
    let (least, gap) = (0.7 * line, VALUES_GAP_LEAST);
    for chars in (LABEL_LEAST..=full).rev() {
        if wide(least, gap, chars) <= room {
            let icon = (room - wide(0.0, gap, chars)) / icons.max(1.0);
            return spacing(icon.min(line), gap, chars, 1.0);
        }
    }
    let by = room / wide(least, gap, LABEL_LEAST);
    spacing(least, gap, LABEL_LEAST, by)
}

/// How large the heading's words are at scale 1, followed by `globals` figures with their
/// icons: `HEADING_TYPE` while the line fits inside the plate (less `HEADING_IN` at each end),
/// smaller where it would not, down to three quarters of it.
pub fn heading_type(title: &str, globals: usize) -> f32 {
    let room = WIDTH - 2.0 * PAD - 2.0 * HEADING_IN;
    let figure = 2.0 * HEADING_FIGURE * FIGURE_WIDTH;
    let after = match globals {
        0 => 0.0,
        n => n as f32 * (HEADING_ICON + 4.0 + figure) + (n - 1) as f32 * 10.0 + 8.0,
    };
    let chars = title.chars().count() as f32;
    let ems: f32 = title
        .chars()
        .map(|c| {
            if c.is_whitespace() || c == '\u{b7}' {
                SPACE_WIDTH
            } else {
                CAPITAL_WIDTH
            }
        })
        .sum();
    let fits = (room - after - HEADING_SPACING * chars) / ems.max(1.0);
    fits.clamp(0.75 * HEADING_TYPE, HEADING_TYPE)
}

/// A name cut short with an ellipsis where it would run past `room` in type this large (both
/// at scale 1), going by the type's mean width; whole where it fits.
pub fn shortened(name: &str, room: f32, size: f32) -> String {
    cut(name, (room / (size * MEAN_WIDTH)).floor().max(2.0) as usize)
}

/// A name in so many characters at most, the last an ellipsis where it has more.
fn cut(name: &str, most: usize) -> String {
    if name.chars().count() <= most {
        return name.to_string();
    }
    let kept: String = name.chars().take(most - 1).collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// How large a portrait is: as large as it may be beside the player's name, a compact one less.
pub fn portrait_size(compact: bool) -> f32 {
    PORTRAIT.min(Lines::of(compact).player + 6.0)
}

/// A seat's medallion: the glow behind it in the seat's paint, the medallion, and its emblem.
fn medallion_node(
    top: &mut ChildSpawnerCommands,
    p: &Plaque,
    parts: &PlaqueParts,
    size: f32,
    s: f32,
) {
    let glow = size * GLOW;
    let off = (glow - size) / 2.0;
    top.spawn((
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        Raised::Boss,
        Pickable::IGNORE,
    ))
    .with_children(|m| {
        let glow_node = Node {
            position_type: PositionType::Absolute,
            left: px(-off),
            top: px(-off),
            width: px(glow),
            height: px(glow),
            ..default()
        };
        match &parts.medallion_glow {
            Some(image) => {
                m.spawn((
                    GlowOf(p.seat),
                    glow_node,
                    ImageNode::new(image.clone()).with_color(p.paint.with_alpha(GLOW_RESTING)),
                    Pickable::IGNORE,
                ));
            }
            None => {
                // A soft light of the client's own, a shadow in the paint.
                m.spawn((
                    GlowOf(p.seat),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        top: px(0),
                        width: px(size),
                        height: px(size),
                        border_radius: BorderRadius::all(px(size / 2.0)),
                        ..default()
                    },
                    BoxShadow::new(
                        p.paint.with_alpha(GLOW_RESTING),
                        px(0),
                        px(0),
                        px(2.0 * s),
                        px(14.0 * s),
                    ),
                    Pickable::IGNORE,
                ));
            }
        }
        let fill = Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: px(size),
            height: px(size),
            border_radius: BorderRadius::all(px(size / 2.0)),
            ..default()
        };
        match &parts.medallion {
            Some(image) => {
                m.spawn((fill, ImageNode::new(image.clone()), Pickable::IGNORE));
            }
            None => {
                m.spawn((
                    fill,
                    BackgroundColor(Color::srgb(0.06, 0.06, 0.07)),
                    BorderColor::all(p.paint),
                    Pickable::IGNORE,
                ))
                .entry::<Node>()
                .and_modify(move |mut n| n.border = UiRect::all(px(2.0 * s)));
            }
        }
        let emblem = size * EMBLEM;
        let at = (size - emblem) / 2.0;
        let place = Node {
            position_type: PositionType::Absolute,
            left: px(at),
            top: px(at),
            width: px(emblem),
            height: px(emblem),
            border_radius: BorderRadius::all(px(emblem / 2.0)),
            ..default()
        };
        match &parts.emblem {
            Some(image) => {
                m.spawn((place, ImageNode::new(image.clone()), Pickable::IGNORE));
            }
            None => {
                // The seat's dot, large.
                let dot = emblem * 0.55;
                let at = (size - dot) / 2.0;
                m.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(at),
                        top: px(at),
                        width: px(dot),
                        height: px(dot),
                        border_radius: BorderRadius::all(px(dot / 2.0)),
                        ..default()
                    },
                    BackgroundColor(p.paint),
                    Pickable::IGNORE,
                ));
            }
        }
    });
}

/// A typeface at a size for scale 1.
type Typeface<'a> = &'a dyn Fn(f32) -> TextFont;

/// A counter shown as its icon (or its label) and its figure.
fn number(
    line: &mut ChildSpawnerCommands,
    seat: u32,
    v: &Value,
    (s, spacing): (f32, Spacing),
    (face, sans): (Typeface, Typeface),
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
    shadow: TextShadow,
) {
    line.spawn((Node {
        column_gap: px(spacing.icon_gap * s),
        align_items: AlignItems::Center,
        // As tall as its line, so that what the figure gained or lost rises within it.
        align_self: AlignSelf::Stretch,
        flex_shrink: 0.0,
        ..default()
    },))
        .with_children(|spot| {
            icon_or_label(spot, v, s, (spacing.icon, spacing.label), sans, icon);
            spot.spawn((
                Figure {
                    seat,
                    counter: v.counter.clone(),
                },
                Text::new(v.value.to_string()),
                face(spacing.figure),
                TextColor(FIGURE),
                shadow,
                UiTransform::IDENTITY,
                Pickable::IGNORE,
            ));
        });
}

/// A counter's icon, or where the look has none, its label, small.
fn icon_or_label(
    spot: &mut ChildSpawnerCommands,
    v: &Value,
    s: f32,
    (size, label): (f32, LabelFit),
    sans: Typeface,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
) {
    match icon(&v.icon) {
        Some(image) => {
            spot.spawn((
                Node {
                    width: px(size * s),
                    height: px(size * s),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(image),
                Pickable::IGNORE,
            ));
        }
        None => {
            let kept = label_kept(v.label.chars().count(), label.chars);
            spot.spawn((
                Text::new(cut(&v.label, kept)),
                sans(label.size),
                TextColor(QUIET),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
            ));
        }
    }
}

/// A counter shown as a meter towards its most: its icon, the bar, and its figure "12/30".
#[allow(clippy::too_many_arguments)]
fn meter(
    line: &mut ChildSpawnerCommands,
    p: &Plaque,
    v: &Value,
    look: &StatusLook,
    (s, size): (f32, f32),
    (face, sans): (Typeface, Typeface),
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
    shadow: TextShadow,
) {
    let most = v.most.unwrap_or(1).max(1);
    let share = (v.value as f32 / most as f32).clamp(0.0, 1.0);
    let own = look.value(&v.counter);
    let trough = own.and_then(|l| {
        let image = icon(&l.meter)?;
        Some((image, l.meter_cut))
    });
    let filling = own.and_then(|l| {
        let image = icon(&l.meter_fill)?;
        Some((image, l.meter_cut))
    });
    line.spawn((Node {
        flex_grow: 1.0,
        min_width: px(60.0 * s),
        column_gap: px(5.0 * s),
        align_items: AlignItems::Center,
        ..default()
    },))
        .with_children(|spot| {
            icon_or_label(spot, v, s, (size, LABEL_FULL), sans, icon);
            let inset = if trough.is_some() {
                BAR_IN_PICTURE
            } else {
                BAR_IN
            };
            let mut bar = spot.spawn((
                Node {
                    flex_grow: 1.0,
                    height: px(BAR * s),
                    padding: UiRect::all(px(inset * s)),
                    border_radius: BorderRadius::all(px(BAR * s / 2.0)),
                    ..default()
                },
                Pickable::IGNORE,
            ));
            match trough {
                Some((image, cut)) => {
                    bar.insert(sliced(image, cut, s, Color::WHITE));
                }
                None => {
                    bar.insert(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)));
                }
            }
            let light = made_light_color(p.paint);
            bar.with_children(|bar| {
                let fill = MeterFill {
                    seat: p.seat,
                    counter: v.counter.clone(),
                    now: share,
                };
                match filling {
                    // The look's fill, cut in nine and never narrower than its two ends: what is
                    // past the value is cut off.
                    Some((image, cut)) => {
                        bar.spawn((
                            fill,
                            Node {
                                width: percent(share * 100.0),
                                height: percent(100),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                            Pickable::IGNORE,
                            children![(
                                Node {
                                    width: percent(100),
                                    min_width: px((cut[0] + cut[2]) * 0.5 * s),
                                    height: percent(100),
                                    flex_shrink: 0.0,
                                    ..default()
                                },
                                sliced(image, cut, s, light),
                                Pickable::IGNORE,
                            )],
                        ));
                    }
                    None => {
                        bar.spawn((
                            fill,
                            Node {
                                width: percent(share * 100.0),
                                height: percent(100),
                                border_radius: BorderRadius::all(px(BAR * s / 2.0)),
                                ..default()
                            },
                            BackgroundGradient::from(LinearGradient::to_right(vec![
                                ColorStop::auto(p.paint),
                                ColorStop::auto(light),
                            ])),
                            BoxShadow::new(light.with_alpha(0.5), px(0), px(0), px(0), px(5.0 * s)),
                            Pickable::IGNORE,
                        ));
                    }
                }
            });
            // Its figure, and the most it may come to after it, smaller and quieter.
            spot.spawn((
                Figure {
                    seat: p.seat,
                    counter: v.counter.clone(),
                },
                Text::new(v.value.to_string()),
                face(METER_TYPE),
                TextColor(FIGURE),
                shadow,
                TextLayout::no_wrap(),
                UiTransform::IDENTITY,
                Pickable::IGNORE,
                children![(
                    MostOf {
                        seat: p.seat,
                        counter: v.counter.clone(),
                    },
                    TextSpan::new(most_words(v)),
                    face(METER_TYPE * 0.65),
                    TextColor(PLAYER),
                )],
            ));
        });
}

/// After a meter's figure, the most it may come to: "/30".
fn most_words(v: &Value) -> String {
    v.most.map(|m| format!("/{m}")).unwrap_or_default()
}

/// A counter shown as a slot for each up to its most, the first so many full.
fn slots(
    line: &mut ChildSpawnerCommands,
    p: &Plaque,
    v: &Value,
    look: &StatusLook,
    (s, size): (f32, f32),
    sans: Typeface,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
) {
    let most = v.most.unwrap_or(0).min(MOST_SLOTS);
    let own = look.value(&v.counter);
    let empty = own.and_then(|l| icon(&l.slot));
    let full = own.and_then(|l| icon(&l.slot_full));
    line.spawn((Node {
        column_gap: px(2.0 * s),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    },))
        .with_children(|spot| {
            icon_or_label(spot, v, s, (size, LABEL_FULL), sans, icon);
            spot.spawn(Node {
                width: px(2.0 * s),
                ..default()
            });
            for n in 0..most {
                let filled = i64::from(n) < v.value;
                let node = Node {
                    width: px(SLOT.x * s),
                    height: px(SLOT.y * s),
                    flex_shrink: 0.0,
                    border_radius: if empty.is_none() {
                        BorderRadius::all(px(2.0 * s))
                    } else {
                        BorderRadius::ZERO
                    },
                    border: if empty.is_none() {
                        UiRect::all(px(1))
                    } else {
                        UiRect::ZERO
                    },
                    ..default()
                };
                let slot = Slot {
                    seat: p.seat,
                    counter: v.counter.clone(),
                    n,
                };
                match (&empty, &full) {
                    (Some(e), Some(f)) => {
                        let image = if filled { f.clone() } else { e.clone() };
                        spot.spawn((
                            slot,
                            node,
                            ImageNode::new(image).with_color(slot_tint(filled, p.paint)),
                            UiTransform::IDENTITY,
                            Pickable::IGNORE,
                        ));
                    }
                    _ => {
                        spot.spawn((
                            slot,
                            node,
                            BackgroundColor(if filled {
                                p.paint
                            } else {
                                Color::srgba(0.0, 0.0, 0.0, 0.4)
                            }),
                            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.3)),
                            UiTransform::IDENTITY,
                            Pickable::IGNORE,
                        ));
                    }
                }
            }
        });
}

/// A seat's portraits, side by side at the right of the player's line, each in the look's ring
/// where it has one.
fn portraits(
    line: &mut ChildSpawnerCommands,
    p: &Plaque,
    fit: Fit,
    icon: &dyn Fn(&Option<String>) -> Option<Handle<Image>>,
    ring: Option<&Handle<Image>>,
) {
    if p.portraits.is_empty() {
        return;
    }
    let s = fit.scale;
    let size = portrait_size(fit.compact) * s;
    line.spawn(Node {
        margin: UiRect::left(Val::Auto),
        column_gap: px(4.0 * s),
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        for portrait in &p.portraits {
            let Some(image) = icon(&Some(portrait.picture.clone())) else {
                continue;
            };
            let mut node = row.spawn((
                PortraitOf {
                    seat: p.seat,
                    piece: portrait.piece.clone(),
                },
                Node {
                    width: px(size),
                    height: px(size),
                    border_radius: BorderRadius::all(px(size / 2.0)),
                    ..default()
                },
                portrait_look(ImageNode::new(image), portrait.lit),
            ));
            match ring {
                Some(ring) => {
                    let out = size * (RING - 1.0) / 2.0;
                    node.with_child((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(-out),
                            top: px(-out),
                            width: px(size * RING),
                            height: px(size * RING),
                            ..default()
                        },
                        ImageNode::new(ring.clone()),
                        Raised::Boss,
                        Pickable::IGNORE,
                    ));
                }
                None => {
                    node.insert(BorderColor::all(portrait_edge(p, portrait.lit)));
                    node.entry::<Node>().and_modify(move |mut n| {
                        n.border = UiRect::all(px(1.5 * s));
                    });
                }
            }
        }
    });
}

/// The edge round a portrait with no ring: the seat's paint while its piece is in play.
fn portrait_edge(p: &Plaque, lit: bool) -> Color {
    if lit {
        made_light_color(p.paint)
    } else {
        Color::srgba(1.0, 1.0, 1.0, 0.15)
    }
}

/// A portrait's picture, full while its piece is in play, faint while it is not.
fn portrait_look(image: ImageNode, lit: bool) -> ImageNode {
    image.with_color(portrait_tint(lit))
}

fn portrait_tint(lit: bool) -> Color {
    if lit {
        Color::WHITE
    } else {
        Color::srgba(0.55, 0.55, 0.6, DIM)
    }
}

/// Brings what the board shows up to date in place: figures, slots, meters' targets, portraits,
/// the first player's mark, the heading, and starts the pops of what changed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    mut commands: Commands,
    mut board: ResMut<Board>,
    fonts: Option<Res<UiFonts>>,
    mut figures: Query<(Entity, &Figure, &mut Text, &ChildOf), Without<Title>>,
    mut slots: Query<(
        Entity,
        &Slot,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
    )>,
    mut portraits: Query<(&PortraitOf, &mut ImageNode, Option<&mut BorderColor>), Without<Slot>>,
    mut mosts: Query<(&MostOf, &mut TextSpan)>,
    mut marks: Query<(&FirstMark, &mut Visibility)>,
    mut title: Query<&mut Text, (With<Title>, Without<Figure>)>,
    mut globals: Query<(&GlobalFigure, &mut Text), (Without<Title>, Without<Figure>)>,
    mut players: Query<
        (&PlayerLine, &mut Text),
        (Without<Title>, Without<Figure>, Without<GlobalFigure>),
    >,
    pictures: Res<Pictures>,
    mut plaques: Query<(Entity, &PlaqueOf, Has<InteractionDisabled>)>,
) {
    if !board.is_changed() {
        return;
    }
    let Some(sheet) = board.sheet.clone() else {
        board.bypass_change_detection().changes.clear();
        return;
    };
    let Some(look) = board.look.clone() else {
        return;
    };
    let plaque = |seat: u32| sheet.plaques.iter().find(|p| p.seat == seat);
    let value = |seat: u32, counter: &str| {
        plaque(seat).and_then(|p| p.values.iter().find(|v| v.counter == counter))
    };
    for (_, figure, mut text, _) in &mut figures {
        if let Some(v) = value(figure.seat, &figure.counter) {
            let words = v.value.to_string();
            if text.0 != words {
                text.0 = words;
            }
        }
    }
    for (most, mut span) in &mut mosts {
        if let Some(v) = value(most.seat, &most.counter) {
            let words = most_words(v);
            if span.0 != words {
                span.0 = words;
            }
        }
    }
    for (_, slot, image, background) in &mut slots {
        let (Some(p), Some(v)) = (plaque(slot.seat), value(slot.seat, &slot.counter)) else {
            continue;
        };
        let filled = i64::from(slot.n) < v.value;
        if let Some(mut image) = image {
            let own = look.value(&slot.counter);
            let file = own.and_then(|l| if filled { &l.slot_full } else { &l.slot }.as_ref());
            if let Some(handle) = file.and_then(|f| pictures.0.get(f))
                && image.image != *handle
            {
                image.image = handle.clone();
            }
            let tint = slot_tint(filled, p.paint);
            if image.color != tint {
                image.color = tint;
            }
        } else if let Some(mut background) = background {
            let want = if filled {
                p.paint
            } else {
                Color::srgba(0.0, 0.0, 0.0, 0.4)
            };
            if background.0 != want {
                background.0 = want;
            }
        }
    }
    for (of, mut image, border) in &mut portraits {
        let Some(p) = plaque(of.seat) else { continue };
        let Some(portrait) = p.portraits.iter().find(|q| q.piece == of.piece) else {
            continue;
        };
        let want = portrait_tint(portrait.lit);
        if image.color != want {
            image.color = want;
        }
        let edge = BorderColor::all(portrait_edge(p, portrait.lit));
        if let Some(mut border) = border
            && *border != edge
        {
            *border = edge;
        }
    }
    for (mark, mut visibility) in &mut marks {
        let want = if plaque(mark.0).is_some_and(|p| p.first) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(want);
    }
    for mut text in &mut title {
        let words = sheet.heading.title();
        if text.0 != words {
            text.0 = words;
        }
    }
    for (global, mut text) in &mut globals {
        if let Some(g) = sheet.heading.globals.get(global.0) {
            let words = g.value.to_string();
            if text.0 != words {
                text.0 = words;
            }
        }
    }
    for (line, mut text) in &mut players {
        if let Some(p) = plaque(line.0) {
            let words = player_shown(p, board.fit.compact);
            if text.0 != words {
                text.0 = words;
            }
        }
    }
    // A plaque is a button only while its seat has a card to open.
    for (entity, of, disabled) in &mut plaques {
        let card = plaque(of.0).is_some_and(|p| p.card);
        if card && disabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else if !card && !disabled {
            commands.entity(entity).insert(InteractionDisabled);
        }
    }
    // What changed pops, at the figure it changed, and what it gained rises beside it.
    let changes = std::mem::take(&mut board.bypass_change_detection().changes);
    let s = board.fit.scale;
    let Some(fonts) = fonts else {
        return;
    };
    for change in changes {
        let Some(p) = plaque(change.seat) else {
            continue;
        };
        let rest = FIGURE;
        for (entity, figure, _, parent) in &figures {
            if figure.seat != change.seat || figure.counter != change.counter {
                continue;
            }
            commands.entity(entity).insert(Popping {
                t: 0.0,
                paint: made_light_color(p.paint),
                rest,
            });
            let up = change.to > change.from;
            let color = if up {
                made_light_color(p.paint)
            } else {
                Color::srgb(0.95, 0.55, 0.5)
            };
            let font = match look.face {
                Face::Serif => fonts.serif(DELTA_TYPE * s),
                Face::Sans => fonts.semibold(DELTA_TYPE * s),
            };
            // Beside the figure, in the value's node, which is as tall as its line.
            let (from, to) = rise_span(Lines::of(board.fit.compact).figures);
            commands.entity(parent.parent()).with_child((
                Rising {
                    t: 0.0,
                    scale: s,
                    color,
                    from,
                    to,
                },
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(100),
                    margin: UiRect::left(px(DELTA_GAP * s)),
                    top: px(from * s),
                    ..default()
                },
                Text::new(delta_words(change.to - change.from)),
                font,
                TextColor(color.with_alpha(0.0)),
                TextShadow {
                    offset: Vec2::splat(1.5 * s),
                    color: Color::srgba(0.0, 0.0, 0.0, 0.0),
                },
                TextLayout::no_wrap(),
                GlobalZIndex(32),
                Pickable::IGNORE,
            ));
        }
        // A slot that filled or emptied pops too.
        let (lo, hi) = (change.from.min(change.to), change.from.max(change.to));
        for (entity, slot, _, _) in &slots {
            if slot.seat == change.seat
                && slot.counter == change.counter
                && (lo..hi).contains(&i64::from(slot.n))
            {
                let filled = i64::from(slot.n) < change.to;
                commands.entity(entity).insert(Popping {
                    t: 0.0,
                    paint: Color::WHITE,
                    rest: slot_tint(filled, p.paint),
                });
            }
        }
    }
}

/// A slot's picture: a full one lit in the seat's paint, an empty one as it is.
fn slot_tint(filled: bool, paint: Color) -> Color {
    if filled {
        made_light_color(paint)
    } else {
        Color::WHITE
    }
}

/// A figure or a slot popping: its size, and its text's or picture's paint.
type PoppingParts<'w> = (
    Entity,
    &'w mut Popping,
    &'w mut UiTransform,
    Option<&'w mut TextColor>,
    Option<&'w mut ImageNode>,
);

/// Pops a figure (or a slot) that changed: it grows and flashes in the paint, and settles.
fn pop_figures(mut commands: Commands, time: Res<Time>, mut popping: Query<PoppingParts>) {
    let dt = time.delta_secs();
    for (entity, mut pop_state, mut transform, text, image) in &mut popping {
        pop_state.t += dt;
        match pop(pop_state.t) {
            Some((grown, flash)) => {
                transform.scale = Vec2::splat(grown);
                let mixed = pop_state.rest.mix(&pop_state.paint, flash);
                if let Some(mut text) = text {
                    text.0 = mixed;
                }
                if let Some(mut image) = image {
                    image.color = pop_state.rest.mix(&pop_state.paint, flash * 0.6);
                }
            }
            None => {
                transform.scale = Vec2::ONE;
                if let Some(mut text) = text {
                    text.0 = pop_state.rest;
                }
                if let Some(mut image) = image {
                    image.color = pop_state.rest;
                }
                commands.entity(entity).remove::<Popping>();
            }
        }
    }
}

/// What a figure gained or lost rises beside it, within its line, and fades.
fn rise_deltas(
    mut commands: Commands,
    time: Res<Time>,
    mut rising: Query<(
        Entity,
        &mut Rising,
        &mut Node,
        &mut TextColor,
        &mut TextShadow,
    )>,
) {
    let dt = time.delta_secs();
    for (entity, mut r, mut node, mut color, mut shadow) in &mut rising {
        r.t += dt;
        match rise(r.t) {
            Some((risen, shown)) => {
                node.top = px((r.from + (r.to - r.from) * risen) * r.scale);
                color.0 = r.color.with_alpha(shown);
                shadow.color = Color::srgba(0.0, 0.0, 0.0, 0.85 * shown);
            }
            None => commands.entity(entity).despawn(),
        }
    }
}

/// Slides each meter to its value.
fn slide_meters(time: Res<Time>, board: Res<Board>, mut fills: Query<(&mut MeterFill, &mut Node)>) {
    let Some(sheet) = &board.sheet else {
        return;
    };
    let dt = time.delta_secs();
    for (mut fill, mut node) in &mut fills {
        let Some(v) = sheet
            .plaques
            .iter()
            .find(|p| p.seat == fill.seat)
            .and_then(|p| p.values.iter().find(|v| v.counter == fill.counter))
        else {
            continue;
        };
        let to = (v.value as f32 / v.most.unwrap_or(1).max(1) as f32).clamp(0.0, 1.0);
        if fill.now == to {
            continue;
        }
        fill.now = slide(fill.now, to, dt);
        node.width = percent(fill.now * 100.0);
    }
}

/// The glow behind a medallion: breathing in the seat's paint while it is on impulse (or full
/// while it has won), faint otherwise.
fn breathe(
    time: Res<Time>,
    board: Res<Board>,
    mut glows: Query<(
        &GlowOf,
        Option<&mut ImageNode>,
        Option<&mut BoxShadow>,
        &mut UiTransform,
    )>,
) {
    let Some(sheet) = &board.sheet else {
        return;
    };
    let t = time.elapsed_secs();
    for (glow, image, shadow, mut transform) in &mut glows {
        let Some(p) = sheet.plaques.iter().find(|p| p.seat == glow.0) else {
            continue;
        };
        let (alpha, grown) = if p.won {
            (1.0, 1.06)
        } else if p.on_impulse {
            let b = 0.5 + 0.5 * (t * std::f32::consts::TAU / BREATH).sin();
            (0.55 + 0.45 * b, 1.0 + 0.07 * b)
        } else {
            (GLOW_RESTING, 1.0)
        };
        let color = p.paint.with_alpha(alpha);
        if let Some(mut image) = image
            && image.color != color
        {
            image.color = color;
        }
        if let Some(mut shadow) = shadow
            && let Some(first) = shadow.0.first_mut()
            && first.color != color
        {
            first.color = color;
        }
        let scale = Vec2::splat(grown);
        if transform.scale != scale {
            transform.scale = scale;
        }
    }
}

/// The light round the plaque of the seat on impulse, and the crown round the winner's.
fn light(
    board: Res<Board>,
    mut lights: Option<ResMut<Assets<RunningLight>>>,
    mut nodes: Query<(&LightOf, &MaterialNode<RunningLight>, &mut Visibility)>,
    mut plaques: Query<(&PlaqueOf, &mut ZIndex)>,
    mut was: Local<HashMap<u32, (bool, bool)>>,
) {
    let Some(sheet) = &board.sheet else {
        was.clear();
        return;
    };
    // A lit plaque is drawn over the others, so its light spills over them.
    for (of, mut z) in &mut plaques {
        let lit = sheet
            .plaques
            .iter()
            .any(|p| p.seat == of.0 && (p.on_impulse || p.won));
        let want = ZIndex(i32::from(lit));
        if *z != want {
            *z = want;
        }
    }
    let s = board.fit.scale;
    for (of, node, mut visibility) in &mut nodes {
        let Some(p) = sheet.plaques.iter().find(|p| p.seat == of.0) else {
            continue;
        };
        let lit = p.on_impulse || p.won;
        visibility.set_if_neq(if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let state = (p.on_impulse, p.won);
        if was.get(&of.0) == Some(&state) && !board.is_changed() {
            continue;
        }
        was.insert(of.0, state);
        if let Some(lights) = lights.as_mut()
            && let Some(mut material) = lights.get_mut(&node.0)
        {
            material.light = light_uniform(p.paint, s, p.won, if lit { 1.0 } else { 0.0 });
        }
    }
}

/// The plaques of the seats the game is not waiting for a touch dimmer than the one it is, and
/// their paint fainter; all alike when it waits for none.
#[allow(clippy::type_complexity)]
fn dim(
    board: Res<Board>,
    mut plaques: Query<(&PlaqueOf, &mut ImageNode), Without<PaintLayer>>,
    mut paints: Query<
        (&PaintLayer, Option<&mut ImageNode>, &mut BackgroundColor),
        Without<PlaqueOf>,
    >,
) {
    if !board.is_changed() {
        return;
    }
    let Some(sheet) = &board.sheet else {
        return;
    };
    let waiting = sheet.plaques.iter().any(|p| p.on_impulse);
    let resting = |seat: u32| {
        waiting
            && sheet
                .plaques
                .iter()
                .any(|p| p.seat == seat && !p.on_impulse && !p.won)
    };
    for (of, mut image) in &mut plaques {
        let want = if resting(of.0) {
            Color::srgb(RESTING, RESTING, RESTING)
        } else {
            Color::WHITE
        };
        if image.color != want {
            image.color = want;
        }
    }
    for (layer, image, mut background) in &mut paints {
        let Some(p) = sheet.plaques.iter().find(|p| p.seat == layer.0) else {
            continue;
        };
        let want = if resting(layer.0) {
            p.paint.with_alpha(RESTING_PAINT)
        } else {
            p.paint
        };
        match image {
            Some(mut image) if image.color != want => image.color = want,
            Some(_) => {}
            None if background.0 != want => background.0 = want,
            None => {}
        }
    }
}

/// How wide the column is in the window: as the board that heads it, while one shows.
fn column_width(board: &Board) -> f32 {
    board.scale().map_or(crate::side::WIDTH, |scale| {
        (WIDTH * scale).max(crate::side::WIDTH)
    })
}

/// Keeps the column the board heads as wide as the board, while it shows, and slides it to the
/// window's edge and back (`collapse.rs`).
fn widen_column(
    (board, face, collapsed): (Res<Board>, Res<OnFace>, Res<Collapsed>),
    mut column: Query<&mut Node, (With<SideColumn>, Without<StatusBoard>)>,
) {
    if !board.is_changed() && !face.is_changed() && !collapsed.is_changed() {
        return;
    }
    let width = column_width(&board);
    // In the middle of a face of its own, under the crest; or all of that, over its foot, for the panels of a
    // game that has no board.
    let (width, right, top, bottom) = match face.0 {
        Some(face) if board.sheet.is_none() => (face.x, 0.0, 0.0, FACE_FOOT),
        Some(face) => (
            width,
            (face.x - width) / 2.0,
            CREST_OUT * board.fit.scale + FACE_SIDE,
            0.0,
        ),
        None => (
            width,
            collapse::from_right(width, board.fit.scale, collapsed.slid()),
            COLUMN_TOP,
            COLUMN_BOTTOM,
        ),
    };
    let wanted = (px(width), px(right), px(top), px(bottom));
    for mut node in &mut column {
        if (node.width, node.right, node.top, node.bottom) != wanted {
            (node.width, node.right, node.top, node.bottom) = wanted;
        }
    }
}

/// The room the camera frames the board in (`camera::Room`): while the status board shows,
/// between the game's panel at the left (from the window's left edge while it stands aside:
/// `game_panel::Aside`) and the column the board heads at the right, so no part of the game's
/// board lies under either, and as far as the button at the window's right edge while the column
/// is put away (`collapse.rs`), growing and shrinking as that slides; the whole window otherwise,
/// with every panel hidden (`--no-panels`), and in a headset, whose panels hang in the world.
fn leave_room(
    (board, face, collapsed): (Res<Board>, Res<OnFace>, Res<Collapsed>),
    no_panels: Option<Res<crate::aim::NoPanels>>,
    headset: Option<Res<crate::graphics::HeadsetRun>>,
    aside: Option<Res<crate::game_panel::Aside>>,
    room: Option<ResMut<crate::camera::Room>>,
) {
    let Some(mut room) = room else {
        return;
    };
    let hidden = no_panels.is_some_and(|n| n.0) || headset.is_some();
    let card = if aside.is_some_and(|a| a.0) {
        0.0
    } else {
        crate::game_panel::MARGIN + crate::game_panel::WIDTH
    };
    let wanted = match &board.sheet {
        Some(_) if !hidden => crate::camera::Room {
            left: card,
            right: match face.0 {
                Some(_) => 0.0,
                None => {
                    let column = COLUMN_RIGHT + column_width(&board);
                    column.lerp(collapse::BUTTON.x * board.fit.scale, collapsed.slid())
                }
            },
        },
        _ => crate::camera::Room::default(),
    };
    if *room != wanted {
        *room = wanted;
    }
}

/// Whether a seat has a card to open (`card.rs`): the look names the game's book of reference,
/// or the view has details of the seat.
fn has_card(table: &Table, look: &StatusLook, seat: u32) -> bool {
    look.card.codex.is_some() || !crate::game_panel::card_details(table, seat).is_empty()
}

/// A click on a plaque opens its seat's card, or closes it.
fn open_card(
    activate: On<Activate>,
    plaques: Query<&PlaqueOf>,
    (watch, board): (Res<WatchStatus>, Res<Board>),
    mut cards: ResMut<SeatCards>,
) {
    let (Ok(of), Some(table)) = (plaques.get(activate.entity), watch.table.as_ref()) else {
        return;
    };
    let plaque = board.sheet.as_ref();
    if plaque.is_some_and(|s| s.plaques.iter().any(|p| p.seat == of.0 && p.card)) {
        cards.toggle(&table.room_code, of.0);
    }
}

/// Each seat's clock, counted down between the server's reports.
fn tick_clocks(watch: Res<WatchStatus>, mut clocks: Query<(&Clock, &mut Text, &mut TextColor)>) {
    let Some(table) = &watch.table else {
        return;
    };
    let now = Instant::now();
    for (clock, mut text, mut color) in &mut clocks {
        let Some(left) = table.time_left(clock.0, now) else {
            continue;
        };
        let words = crate::clock::words(left);
        if text.0 != words {
            text.0 = words;
        }
        let want = if left < 10.0 { colors::WARN } else { FIGURE };
        if color.0 != want {
            color.0 = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;
    use crate::net::api::{BotInfo, GameInfo, SeatDef};
    use crate::panel_art::made_light;

    /// A made-up game of three seats with a status board: the first this client's, a bot at
    /// the second, whose impulse it is and who is first, the third open.
    const LOOK: &str = r#"
        games = ["g"]
        [banner]
        phase = "step"
        round = "turn"
        [banner.phases]
        sow = "Sowing"
        [pieces.king]
        model = "m.glb"
        picture = "k.png"
        [status]
        first = "lead"
        first_mark = "f.png"
        [[status.globals]]
        map = "market"
        key = "price"
        label = "Price"
        [[status.globals]]
        map = "market"
        key = "gone"
        label = "Gone"
        [[status.values]]
        counter = "score"
        [[status.values]]
        counter = "wounds"
        show = "meter"
        [[status.values]]
        counter = "tomes"
        show = "slots"
        [[status.values]]
        counter = "coins"
        show = "slots"
        [[status.values]]
        counter = "ghost"
        [status.portraits]
        detail = "pool"
        pieces = ["king"]
    "#;

    fn view(score: i64) -> serde_json::Value {
        serde_json::json!({
            "step": "sow",
            "turn": 3,
            "lead": 2,
            "market": {"price": 7},
            "seats": {
                "1": {
                    "counters": [
                        {"id": "score", "label": "Score", "value": score},
                        {"id": "wounds", "label": "Wounds", "value": 3, "max": 10,
                         "note": " from fights "},
                        {"id": "tomes", "label": "Tomes", "value": 2, "max": 4},
                        {"id": "coins", "label": "Coins", "value": 5, "max": 20}
                    ],
                    "details": [
                        {"id": "pool", "label": "Pool", "kind": "pieces", "pieces": [
                            {"piece": "king", "color": "n", "count": 0, "of": 1},
                            {"piece": "pawn", "color": "n", "count": 4, "of": 4}
                        ]},
                        {"id": "across", "label": "Across", "kind": "seat", "seat": 3}
                    ]
                },
                "2": {
                    "counters": [{"id": "score", "label": "Score", "value": 1}],
                    "details": [
                        {"id": "pool", "label": "Pool", "kind": "pieces", "pieces": [
                            {"piece": "king", "color": "e", "count": 1, "of": 1}
                        ]}
                    ]
                }
            }
        })
    }

    fn table(score: i64) -> Table {
        let seat = |seat: u32, color: &str, label: &str| SeatDef {
            seat,
            color: color.into(),
            label: label.into(),
            colors: vec![],
        };
        let mut table = Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                seats: vec![
                    seat(1, "n", "North"),
                    seat(2, "e", "East"),
                    seat(3, "s", "South"),
                ],
                pieces: serde_json::from_str(r#"[{"type":"king","label":"King"}]"#).unwrap(),
                ..GameInfo::default()
            },
            game: serde_json::from_str(
                r#"{"game_def_id":"g","status":"active","seats":[
                    {"seat":1,"color":"n","name":"Ann","yours":true},
                    {"seat":2,"color":"e","bot":"b1"}]}"#,
            )
            .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{}},"status":"active","move_seq":4,"impulse_seat":2}"#,
            )
            .unwrap(),
            bots: vec![BotInfo {
                id: "b1".into(),
                label: "Robot".into(),
            }],
            factions: Default::default(),
        });
        table.state.state.ext = serde_json::json!({ "view": view(score) });
        table
    }

    fn looks(text: &str) -> Appearances {
        Appearances(vec![Appearance::parse(text).unwrap()])
    }

    fn sheet_of(table: &Table, appearances: &Appearances) -> Sheet {
        let look = appearances.for_game("g").unwrap();
        sheet(
            table,
            &table.state.state,
            look,
            look.status.as_ref().unwrap(),
            appearances,
        )
    }

    /// Where the column is wider than the board (it is never narrower than `side::WIDTH`, and a
    /// board in a low window is drawn small), the board is at its right edge: a seat's card is
    /// laid beside the board by that (`card::stands`), and would cover its plaques otherwise.
    #[test]
    fn a_small_board_keeps_to_its_columns_right_edge() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.world_mut().spawn((SideColumn, Node::default()));
        app.add_systems(Startup, spawn_board);
        app.update();
        let mut boards = app.world_mut().query_filtered::<&Node, With<StatusBoard>>();
        let node = boards.single(app.world()).unwrap();
        assert_eq!(node.align_self, AlignSelf::FlexEnd);
    }

    /// Each seat in the order they sit, who sits there, whose impulse it is and who is first,
    /// and the values the look names in its order, each as the view gives it.
    #[test]
    fn the_board_shows_each_seat_and_the_values_the_look_names() {
        let appearances = looks(LOOK);
        let table = table(12);
        let sheet = sheet_of(&table, &appearances);
        assert_eq!(sheet.heading.round, Some(3));
        assert_eq!(sheet.heading.phase.as_deref(), Some("Sowing"));
        assert_eq!(
            sheet.heading.globals,
            [Global {
                label: "Price".into(),
                value: 7,
                icon: None,
            }],
            "a global the view lacks is left out"
        );
        assert_eq!(sheet.heading.title(), "ROUND 3 · SOWING");
        let seats: Vec<u32> = sheet.plaques.iter().map(|p| p.seat).collect();
        assert_eq!(seats, [1, 2, 3]);
        let [north, east, south] = sheet.plaques.as_slice() else {
            panic!("three plaques");
        };
        assert_eq!(
            (
                north.player.as_deref(),
                north.yours,
                north.on_impulse,
                north.first
            ),
            (Some("Ann"), true, false, false)
        );
        assert_eq!(
            (
                east.player.as_deref(),
                east.yours,
                east.on_impulse,
                east.first
            ),
            (Some("Robot"), false, true, true),
            "a bot the server named none is called by its label"
        );
        assert_eq!(south.player, None, "an open seat");
        assert_eq!(south.label, "South");
        let shown: Vec<(&str, i64, Option<u32>, Shows)> = north
            .values
            .iter()
            .map(|v| (v.counter.as_str(), v.value, v.most, v.shows))
            .collect();
        assert_eq!(
            shown,
            [
                ("score", 12, None, Shows::Number),
                ("wounds", 3, Some(10), Shows::Meter),
                ("tomes", 2, Some(4), Shows::Slots),
                ("coins", 5, Some(20), Shows::Number),
            ],
            "in the look's order; too many slots shows the figure; a counter the view lacks is not there"
        );
        assert_eq!(north.values[1].note.as_deref(), Some("from fights"));
        assert_eq!(east.values.len(), 1);
        assert!(south.values.is_empty() && south.portraits.is_empty());
        // The portraits of the kinds the look names, lit while one is out of the pool.
        assert_eq!(north.portraits.len(), 1, "only the kinds the look names");
        let king = &north.portraits[0];
        assert_eq!(
            (king.label.as_str(), king.picture.as_str(), king.lit),
            ("King", "k.png", true)
        );
        assert_eq!(
            (king.count, king.of, king.detail.as_str()),
            (0, Some(1), "Pool")
        );
        assert!(!east.portraits[0].lit, "all of it still in the pool");
        assert_eq!(north.details.len(), 1, "the detail that names a seat");
    }

    /// Where the look puts the seat this client plays in front, the board starts from it, in
    /// the order of play.
    #[test]
    fn the_board_starts_from_the_seat_in_front() {
        let appearances = looks(&format!("{LOOK}\n[board]\nfront = \"viewer\""));
        let mut table = table(12);
        for s in &mut table.game.seats {
            s.yours = s.seat == 2;
        }
        let seats: Vec<u32> = sheet_of(&table, &appearances)
            .plaques
            .iter()
            .map(|p| p.seat)
            .collect();
        assert_eq!(seats, [2, 3, 1]);
    }

    /// Only a change seen while the same game is watched pops; a value new to a seat does not.
    #[test]
    fn a_value_pops_only_when_it_changes_while_the_game_is_watched() {
        let appearances = looks(LOOK);
        let mut watcher = Watcher::default();
        let mut table = table(12);
        assert!(
            watcher.look(1, &sheet_of(&table, &appearances)).is_empty(),
            "opened"
        );
        assert!(
            watcher.look(1, &sheet_of(&table, &appearances)).is_empty(),
            "no change"
        );
        table.state.state.ext = serde_json::json!({ "view": view(14) });
        assert_eq!(
            watcher.look(1, &sheet_of(&table, &appearances)),
            [Change {
                seat: 1,
                counter: "score".into(),
                from: 12,
                to: 14,
            }]
        );
        assert!(
            watcher.look(1, &sheet_of(&table, &appearances)).is_empty(),
            "once"
        );
        table.state.state.ext["view"]["seats"]["3"] =
            serde_json::json!({"counters": [{"id": "score", "label": "Score", "value": 9}]});
        assert!(
            watcher.look(1, &sheet_of(&table, &appearances)).is_empty(),
            "a value the seat had none of"
        );
        table.state.state.ext = serde_json::json!({ "view": view(20) });
        assert!(
            watcher.look(2, &sheet_of(&table, &appearances)).is_empty(),
            "another watch is taken as it is"
        );
        watcher.forget();
        table.state.state.ext = serde_json::json!({ "view": view(21) });
        assert!(
            watcher.look(2, &sheet_of(&table, &appearances)).is_empty(),
            "forgotten"
        );
    }

    /// A plaque's height from what it holds, and the board's from its plaques; compact, every
    /// line is shorter, the player's still a line of its own.
    #[test]
    fn a_plaque_is_as_tall_as_what_it_holds() {
        let plain = Rows::default();
        assert_eq!(
            plaque_height(plain, false),
            2.0 * FULL.pad + FULL.medallion,
            "the medallion is taller than two lines"
        );
        let full = Rows {
            figures: true,
            low: true,
            portraits: true,
            details: 1,
        };
        let beside = FULL.label + FULL.gap + FULL.player + FULL.gap + FULL.figures;
        assert_eq!(
            plaque_height(full, false),
            2.0 * FULL.pad
                + beside.max(FULL.medallion)
                + FULL.gap
                + FULL.low
                + FULL.gap
                + DETAIL_LINE
        );
        assert!(plaque_height(full, true) < plaque_height(full, false));
        let only_portraits = Rows {
            portraits: true,
            ..Rows::default()
        };
        assert_eq!(
            plaque_height(only_portraits, true),
            plaque_height(plain, true),
            "the portraits are on the player's line"
        );
        let rows = [full, plain];
        // The page under the tabs is as tall as the plaques, and never less than room to chat.
        let plaques = plaque_height(full, false) + GAP + plaque_height(plain, false);
        assert_eq!(page_height(&rows, false), plaques.max(PAGE_LEAST));
        let five = [full; 5];
        let tall = 5.0 * plaque_height(full, false) + 4.0 * GAP;
        assert!(tall > PAGE_LEAST);
        assert!((page_height(&five, false) - tall).abs() < 1e-3);
        assert_eq!(
            board_height(&rows, HEADING + UNDER_HEADING, false),
            2.0 * PAD + HEADING + UNDER_HEADING + TABS + UNDER_TABS + page_height(&rows, false)
        );
        assert_eq!(
            board_height(&rows, 0.0, false),
            board_height(&rows, HEADING + UNDER_HEADING, false) - HEADING - UNDER_HEADING
        );
        // The history's page alone takes what room is left, and never less than the others.
        assert_eq!(page_tall(Tab::History, 340.0, 250.0), 590.0);
        assert_eq!(page_tall(Tab::History, 340.0, -20.0), 340.0);
        assert_eq!(page_tall(Tab::Chat, 340.0, 250.0), 340.0);
        assert_eq!(page_tall(Tab::Seats, 340.0, 250.0), 340.0);
    }

    /// The board follows the window's height, compacts where it does not fit, then grows
    /// smaller, never below the tightest; five seats fit a window 720 pixels tall.
    #[test]
    fn the_board_fits_the_window_it_is_in() {
        assert_eq!(
            fit(1080.0, 910.0, 700.0, 600.0),
            Fit {
                scale: 1.0,
                compact: false
            }
        );
        assert_eq!(
            fit(1440.0, 1270.0, 700.0, 600.0).scale,
            1.325,
            "in fortieths"
        );
        assert_eq!(fit(4000.0, 4000.0, 700.0, 600.0).scale, LARGEST);
        assert_eq!(fit(500.0, 2000.0, 700.0, 600.0).scale, SMALLEST);
        let squeezed = fit(1080.0, 650.0, 700.0, 600.0);
        assert_eq!((squeezed.scale, squeezed.compact), (1.0, true));
        let smaller = fit(1080.0, 450.0, 700.0, 600.0);
        assert!(smaller.compact && smaller.scale <= 0.75 && smaller.scale >= TIGHTEST);
        assert!(600.0 * smaller.scale <= 450.0);
        assert_eq!(fit(1080.0, 10.0, 700.0, 600.0).scale, TIGHTEST);
        // Five seats with everything at a window 720 pixels tall.
        let five = [Rows {
            figures: true,
            low: true,
            portraits: true,
            details: 0,
        }; 5];
        let height = 720.0;
        let at = fit(
            height,
            room(height),
            board_height(&five, HEADING + UNDER_HEADING, false),
            board_height(&five, HEADING + UNDER_HEADING, true),
        );
        assert!(
            board_height(&five, HEADING + UNDER_HEADING, at.compact) * at.scale <= room(height),
            "{at:?}"
        );
        assert!(at.scale >= 0.8, "and not smaller than it need be: {at:?}");
        let row = crate::quick_row::TALL * SMALLEST;
        assert_eq!(room(height), height - COLUMN_TOP - COLUMN_BOTTOM - row);
        assert_eq!(room(100.0), 0.0);
    }

    /// What a figure gained or lost rises beside it within its own line, full or compact: from
    /// the figure's shoulder, its glyphs never over the line's top (the seat's name is over it)
    /// nor under its foot (the serif's figures' baseline, the lower), and it still rises.
    #[test]
    fn what_a_figure_gained_rises_within_its_line() {
        const GLYPH_FOOT: f32 = 0.99;
        for l in [FULL, COMPACT] {
            let (from, to) = rise_span(l.figures);
            let top = |line: f32| line + GLYPH_TOP * DELTA_TYPE;
            let foot = |line: f32| line + GLYPH_FOOT * DELTA_TYPE;
            let figure_top = (l.figures - LINE * FIGURE_TYPE) / 2.0 + GLYPH_TOP * FIGURE_TYPE;
            assert!(
                (top(from) - figure_top).abs() < 1e-4,
                "level with the figure's top"
            );
            for (risen, _) in (0..=12).filter_map(|i| rise(RISE * i as f32 / 12.0)) {
                let line = from + (to - from) * risen;
                assert!(top(line) >= -1e-4, "within the line's top: {}", top(line));
                assert!(
                    foot(line) <= l.figures + 1e-4,
                    "within its foot: {}",
                    foot(line)
                );
            }
            assert!((top(to)).abs() < 1e-4, "its top reaches the line's top");
            assert!(from - to >= 4.0, "a rise to be seen: {}", from - to);
        }
    }

    /// A pop grows quickly and settles; what was gained rises and fades; a meter slides to its
    /// value and stays there.
    #[test]
    fn what_changed_pops_rises_and_slides() {
        assert_eq!(pop(0.0), Some((1.0, 1.0)));
        let most = (0..70)
            .filter_map(|i| pop(i as f32 / 100.0))
            .map(|(s, _)| s)
            .fold(0.0, f32::max);
        assert!(most > 1.3 && most <= 1.0 + POP_GROW * 1.1, "{most}");
        let (end, flash) = pop(POP - 0.001).unwrap();
        assert!((end - 1.0).abs() < 0.02 && flash < 0.02);
        assert_eq!(pop(POP), None);
        assert_eq!(pop(-0.1), None);
        assert_eq!(rise(0.0), Some((0.0, 0.0)));
        let (up, shown) = rise(RISE * 0.4).unwrap();
        assert!(up > 0.0 && shown == 1.0);
        assert!(rise(RISE * 0.99).unwrap().1 < 0.05);
        assert_eq!(rise(RISE), None);
        let mut at = 0.0;
        for _ in 0..200 {
            let next = slide(at, 0.5, 1.0 / 60.0);
            assert!(next >= at && next <= 0.5, "no further than its value");
            at = next;
        }
        assert_eq!(at, 0.5);
        assert_eq!(slide(0.9, 0.2, 10.0), 0.2);
        assert_eq!(delta_words(2), "+2");
        assert_eq!(delta_words(-1), "\u{2212}1");
    }

    /// The light is the seat's paint as bright as it goes at its hue; the crown's is warmer.
    #[test]
    fn the_light_is_the_seats_paint_made_light() {
        let light = made_light(Color::srgb(0.2, 0.4, 0.1));
        assert!(light.green > light.red && light.red > light.blue);
        assert!((light.green - 1.0).abs() < 1e-5);
        let running = light_uniform(Color::srgb(0.2, 0.4, 0.1), 1.0, false, 1.0);
        let crown = light_uniform(Color::srgb(0.2, 0.4, 0.1), 1.0, true, 1.0);
        assert_eq!((running.motion.z, crown.motion.z), (0.0, 1.0));
        assert!(crown.color.x > running.color.x, "warmer");
        assert_eq!(
            light_uniform(Color::WHITE, 2.0, false, 0.5).edge.x,
            2.0 * LIGHT_OUT
        );
    }

    fn board_app(text: &str) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(UiFonts::for_test())
            .insert_resource(looks(text))
            .init_resource::<WatchStatus>()
            .init_resource::<SeatCards>()
            .init_resource::<crate::words_card::Saying>()
            .add_plugins(StatusBoardSystems);
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table(12));
        app
    }

    fn figure(app: &mut App, seat: u32, counter: &str) -> (Entity, String) {
        let mut figures = app.world_mut().query::<(Entity, &Figure, &Text)>();
        figures
            .iter(app.world())
            .find(|(_, f, _)| f.seat == seat && f.counter == counter)
            .map(|(e, _, t)| (e, t.0.clone()))
            .expect("the figure")
    }

    /// Every word on the board is in one of the interface's own faces, a label in an icon's place too:
    /// Bevy's own is wider than a line is measured for, and has no ellipsis.
    #[test]
    fn no_word_on_the_board_is_in_bevys_own_face() {
        let mut app = board_app(LOOK);
        app.update();
        let bevys = TextFont::default().font;
        let mut words = app.world_mut().query::<(&Text, &TextFont)>();
        let all: Vec<_> = words.iter(app.world()).collect();
        assert!(all.iter().any(|(t, _)| t.0 == "Score"), "a label is drawn");
        for (text, font) in all {
            assert!(font.font != bevys, "{:?}", text.0);
        }
    }

    /// The board shows for a game whose look has one, and a change of a value is drawn where
    /// it is, popping, with what it gained rising off it; without one nothing shows.
    #[test]
    fn the_board_draws_the_watched_game_and_pops_a_change() {
        let mut app = board_app(LOOK);
        app.update();
        let shows = |app: &mut App| {
            let mut root = app.world_mut().query_filtered::<&Node, With<StatusBoard>>();
            root.single(app.world()).unwrap().display != Display::None
        };
        assert!(shows(&mut app));
        let mut plaques = app.world_mut().query::<&PlaqueOf>();
        assert_eq!(plaques.iter(app.world()).count(), 3);
        let (score, words) = figure(&mut app, 1, "score");
        assert_eq!(words, "12");
        // A meter's figure is its value, the most it may come to after it, smaller.
        let (wounds, words) = figure(&mut app, 1, "wounds");
        assert_eq!(words, "3");
        let mut mosts = app.world_mut().query::<(&MostOf, &TextSpan, &ChildOf)>();
        let most: Vec<_> = mosts
            .iter(app.world())
            .filter(|(m, _, _)| m.seat == 1 && m.counter == "wounds")
            .map(|(_, span, of)| (span.0.clone(), of.parent()))
            .collect();
        assert_eq!(most, [("/10".to_string(), wounds)]);
        let mut slots = app.world_mut().query::<&Slot>();
        assert_eq!(
            slots.iter(app.world()).count(),
            4,
            "one for each tome to have"
        );
        assert!(
            app.world().get::<Popping>(score).is_none(),
            "nothing pops at the opening"
        );

        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.state.ext = serde_json::json!({ "view": view(14) });
        app.update();
        let (same, words) = figure(&mut app, 1, "score");
        assert_eq!((same, words.as_str()), (score, "14"), "changed in place");
        assert!(app.world().get::<Popping>(score).is_some());
        let mut rising = app.world_mut().query_filtered::<&Text, With<Rising>>();
        let risen: Vec<String> = rising.iter(app.world()).map(|t| t.0.clone()).collect();
        assert_eq!(risen, ["+2"]);

        // A game whose look has no board shows none.
        let mut app = board_app("games = [\"g\"]");
        app.update();
        assert!(!shows(&mut app));
    }

    /// The heading of a look with a page for it is a button that opens it, lit with its words
    /// under the pointer; of another it is none.
    #[test]
    fn a_heading_with_a_page_is_a_button_lit_under_the_pointer() {
        let title = |app: &mut App| {
            let mut titles = app.world_mut().query_filtered::<&TextColor, With<Title>>();
            titles.single(app.world()).unwrap().0
        };
        let look = LOOK.replacen("[status]", "[status]\npage = \"extras\"", 1);
        assert_ne!(look, LOOK);
        let mut app = board_app(&look);
        app.update();
        let mut headings = app
            .world_mut()
            .query_filtered::<(Entity, &Opens), (With<HeadingButton>, With<Button>)>();
        let (heading, opens) = headings.single(app.world()).unwrap();
        assert_eq!(*opens, Opens::Page("extras".into()));
        assert_eq!(title(&mut app), TITLE);
        let outline = |app: &App| app.world().get::<Outline>(heading).unwrap().color;
        assert_eq!(outline(&app), Color::NONE);

        app.world_mut().entity_mut(heading).insert(Hovered(true));
        app.update();
        assert_eq!(title(&mut app), TITLE_LIT);
        assert_eq!(outline(&app), GOLD, "with no picture of its own for it");
        app.world_mut().entity_mut(heading).insert(Hovered(false));
        app.update();
        assert_eq!((title(&mut app), outline(&app)), (TITLE, Color::NONE));

        let mut app = board_app(LOOK);
        app.update();
        let mut headings = app.world_mut().query::<&HeadingButton>();
        assert_eq!(headings.iter(app.world()).count(), 0);
    }

    /// The line under the heading: the entry the view names, its name and its picture at the
    /// left, the numbers at the right; each half opens a page, and the board is as much taller.
    #[test]
    fn the_line_under_the_heading_says_what_the_game_is_played_on_and_with() {
        let look = format!(
            "{LOOK}{}",
            r#"
        [status.line]
        entry = "ground.0.id"
        name = "ground.0.name"
        page = "extras"
        pictures = { meadow = "meadow.png" }
        [[status.line.counts]]
        map = "extra"
        key = "beasts"
        label = "Beasts"
        icon = "beast.png"
        [[status.line.counts]]
        map = "extra"
        key = "books"
        label = "Books"
        "#
        );
        let appearances = looks(&look);
        let mut table = table(12);
        let view = &mut table.state.state.ext["view"];
        view["ground"] = serde_json::json!([{"id": "meadow", "name": "The Meadow"}]);
        view["extra"] = serde_json::json!({"beasts": 2});
        let sheet = sheet_of(&table, &appearances);
        let line = sheet.heading.line.clone().expect("a line");
        assert_eq!(
            line,
            Line {
                entry: Some("meadow".into()),
                name: "The Meadow".into(),
                picture: Some("meadow.png".into()),
                counts: vec![
                    Global {
                        label: "Beasts".into(),
                        value: 2,
                        icon: Some("beast.png".into()),
                    },
                    Global {
                        label: "Books".into(),
                        value: 0,
                        icon: None,
                    },
                ],
                page: Some("extras".into()),
            },
            "a number the view lacks is none"
        );
        let plain = sheet_of(&table, &looks(LOOK));
        assert_eq!(
            sheet.heading.height() - plain.heading.height(),
            STATUS_LINE + UNDER_LINE
        );

        let mut app = board_app(&look);
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let view = &mut watch.table.as_mut().unwrap().state.state.ext["view"];
            view["ground"] = serde_json::json!([{"id": "meadow", "name": "The Meadow"}]);
        }
        app.update();
        let mut halves = app.world_mut().query::<&Opens>();
        let mut halves: Vec<Opens> = halves.iter(app.world()).cloned().collect();
        halves.sort_by_key(|h| format!("{h:?}"));
        assert_eq!(
            halves,
            [Opens::Entry("meadow".into()), Opens::Page("extras".into())]
        );
    }

    /// A track of the view's is told under the heading: its numbers, those the marker has
    /// passed, the one it stands at, and the place past the last where the look has a picture
    /// for it. A view with no numbers for it has no such line. It is on the heading's own plate.
    #[test]
    fn a_track_is_told_under_the_heading_with_the_marker_where_it_stands() {
        let look = format!(
            "{LOOK}\n[status.track]\nview = \"market\"\nspaces = \"steps\"\nat = \"now\"\n\
             icon = \"m.png\"\nend = \"end.png\"\nlit = [1.0, 0.7, 0.3]\n"
        );
        let table = table(12);
        assert_eq!(sheet_of(&table, &looks(&look)).heading.track, None);
        let plain = sheet_of(&table, &looks(&look)).heading.height();

        let steps = |app: &mut App, now: i64| -> Vec<Step> {
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                let view = &mut watch.table.as_mut().unwrap().state.state.ext["view"];
                view["market"] = serde_json::json!({"price": 7, "steps": [5, 6, 8], "now": now});
            }
            app.update();
            let mut rows = app
                .world_mut()
                .query_filtered::<&Children, With<TrackRow>>();
            let row: Vec<Entity> = rows.single(app.world()).unwrap().iter().collect();
            let mut words = app.world_mut().query_filtered::<&ChildOf, With<Title>>();
            let words = words.single(app.world()).unwrap().parent();
            let mut tracks = app.world_mut().query_filtered::<&ChildOf, With<TrackRow>>();
            let plate = tracks.single(app.world()).unwrap().parent();
            assert_eq!(app.world().get::<ChildOf>(words).unwrap().parent(), plate);
            row.into_iter()
                .filter_map(|e| app.world().get::<TrackStep>(e).map(|s| s.0))
                .collect()
        };
        let mut app = board_app(&look);
        use Step::{Ahead, Here, Passed};
        assert_eq!(steps(&mut app, 0), [Here, Ahead, Ahead, Ahead]);
        assert_eq!(steps(&mut app, 2), [Passed, Passed, Here, Ahead]);
        assert_eq!(steps(&mut app, 3), [Passed, Passed, Passed, Here]);
        let watch = app.world().resource::<WatchStatus>();
        let told = sheet_of(watch.table.as_ref().unwrap(), &looks(&look)).heading;
        assert_eq!(told.height() - plain, TRACK_LINE);
        let track = told.track.unwrap();
        assert_eq!((track.spaces, track.at), (vec![5, 6, 8], Some(3)));
    }

    /// What seats hold of a kind of thing the view lists is told under the heading: an emblem for each
    /// held, whoever holds most first, and none for what nobody holds. A view with no such list has no
    /// such line.
    #[test]
    fn what_seats_hold_is_told_under_the_heading_an_emblem_for_each() {
        let look = format!(
            "{LOOK}\n[status.emblems]\nn = \"n.png\"\n\
             [[status.holdings]]\nlabel = \"High Towers\"\nicon = \"high.png\"\nlist = \"land.towers\"\n\
             only = {{ on = \"hill\" }}\nseats = \"by\"\nwords = \"All three win.\"\n\
             [[status.holdings]]\nlabel = \"Low Towers\"\nlist = \"land.towers\"\n\
             only = {{ on = \"shore\" }}\nseats = \"by\"\n"
        );
        let land = serde_json::json!({"towers": [
            {"at": "a", "on": "hill", "by": [2]},
            {"at": "b", "on": "hill", "by": [1, 3]},
            {"at": "c", "on": "hill", "by": [3]},
            {"at": "d", "on": "shore"},
        ]});
        let mut table = table(12);
        let plain = sheet_of(&table, &looks(&look)).heading;
        assert!(plain.holdings.is_empty(), "the view has no such list");
        table.state.state.ext["view"]["land"] = land.clone();
        let heading = sheet_of(&table, &looks(&look)).heading;
        assert_eq!(
            heading.height() - plain.height(),
            STATUS_LINE + UNDER_LINE,
            "as much taller"
        );
        let [high, low] = heading.holdings.as_slice() else {
            panic!("{:?}", heading.holdings);
        };
        let held: Vec<(u32, usize)> = high.held.iter().map(|h| (h.seat, h.many)).collect();
        assert_eq!((high.of, held), (3, vec![(3, 2), (1, 1), (2, 1)]));
        assert_eq!(high.held[1].emblem.as_deref(), Some("n.png"));
        assert_eq!(
            high.said().meaning,
            "South: 2 of 3. North: 1 of 3. East: 1 of 3."
        );
        assert_eq!(high.said().note, "All three win.");
        assert_eq!((low.of, low.held.len()), (1, 0));
        assert_eq!(low.said().meaning, "Nobody holds any of the 1.");

        let mut app = board_app(&look);
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.state.ext["view"]["land"] = land;
        }
        app.update();
        let mut kinds = app.world_mut().query::<(&HoldingShown, &Children)>();
        let mut drawn: Vec<(String, Vec<u32>)> = Vec::new();
        for (kind, of) in kinds.iter(app.world()) {
            let by = of.iter().filter_map(|e| app.world().get::<HeldBy>(e));
            drawn.push((kind.0.label.clone(), by.map(|b| b.0).collect()));
        }
        drawn.sort();
        assert_eq!(
            drawn,
            [
                ("High Towers".into(), vec![3, 3, 1, 2]),
                ("Low Towers".into(), vec![])
            ]
        );
        // Under the pointer its words are said.
        let mut kinds = app
            .world_mut()
            .query_filtered::<Entity, With<HoldingShown>>();
        let first = kinds.iter(app.world()).next().unwrap();
        app.world_mut().entity_mut(first).insert(Hovered(true));
        app.update();
        assert!(app.world().resource::<Saying>().0.is_some());
    }

    /// Words longer than a line of the history shows have a button that shows all of them where
    /// they stand, and one that folds them again; a move that calls a piece up in a scene of its
    /// own has one that plays it again.
    #[test]
    fn a_long_line_unfolds_and_a_scene_may_be_played_again() {
        use crate::status_board::history_page::{replays, row_words};
        let long = "A word and another. ".repeat(20);
        let m = |action: &str, piece: &str| {
            crate::moves::MoveRecord::from_entry(&serde_json::json!({
                "ply": 4, "seat": 1, "to": "b2", "action": action, "piece": piece, "notation": "x"
            }))
        };
        let words = row_words(&m("call", "king"), &[&long]);
        assert!(words.short.ends_with('\u{2026}'), "{}", words.short);
        assert_eq!(words.whole.as_deref(), Some(long.trim()));
        assert_eq!(row_words(&m("call", "king"), &["Short."]).whole, None);
        // What happened under a heading of the log is told line by line, and more of it.
        let told = [
            "Red ends the day.",
            "All rest.",
            "— Dusk —",
            "Red rolls 3: the bridge falls.",
            "Blue rolls 5: nothing.",
        ];
        let words = row_words(&m("call", "king"), &told);
        assert_eq!(
            words.short,
            "Red ends the day. All rest.\n— Dusk —\nRed rolls 3: the bridge falls.\nBlue rolls 5: nothing."
        );
        assert_eq!(words.whole, None);
        let mut many = told.to_vec();
        many.extend(["Green rolls 1: the mill in the wood burns down."; 8]);
        let words = row_words(&m("call", "king"), &many);
        assert!(words.short.ends_with('\u{2026}') && words.short.lines().count() > 7);
        assert_eq!(words.whole.unwrap().lines().count(), 12);
        let look = |awakens: &str| {
            looks(&format!(
                "games = [\"g\"]\n[pieces.king]\nmodel = \"m.glb\"\nrises = [\"call\"]\n{awakens}"
            ))
        };
        let sea = look("[pieces.king.sea]\n");
        assert!(replays(&m("call", "king"), sea.for_game("g")));
        assert!(!replays(&m("walk", "king"), sea.for_game("g")));
        assert!(!replays(&m("call", "pawn"), sea.for_game("g")));
        assert!(!replays(&m("call", "king"), look("").for_game("g")));
    }

    /// A player's name is cut short where it would run into the portraits, and an open seat
    /// says so. The viewer's own has nothing beside it (no "YOU"), so it is as long.
    #[test]
    fn a_long_name_is_cut_short_before_what_follows_it() {
        assert_eq!(shortened("Ann", 100.0, 14.0), "Ann");
        assert_eq!(
            shortened("Abcdefghijklmnopqrstuvwxyz", 70.0, 14.0),
            "Abcdefghi\u{2026}"
        );
        assert_eq!(
            shortened("Abcd efgh", 42.0, 14.0),
            "Abcd\u{2026}",
            "no space before it"
        );
        let mut p = Plaque {
            seat: 1,
            color: "red".into(),
            paint: Color::WHITE,
            label: "North".into(),
            player: Some("A rather long name for a player (Tactical)".into()),
            yours: false,
            card: false,
            on_impulse: false,
            won: false,
            first: false,
            values: Vec::new(),
            portraits: Vec::new(),
            details: Vec::new(),
            timed: false,
        };
        let alone = player_shown(&p, false);
        assert!(
            alone.ends_with('\u{2026}') && alone.chars().count() > 20,
            "{alone}"
        );
        p.yours = true;
        assert_eq!(
            player_shown(&p, false),
            alone,
            "nothing marks the viewer's own"
        );
        p.portraits = vec![
            Portrait {
                piece: "king".into(),
                label: "King".into(),
                picture: "k.png".into(),
                lit: true,
                count: 1,
                of: Some(1),
                detail: "pool".into(),
            };
            2
        ];
        let crowded = player_shown(&p, false);
        assert!(crowded.chars().count() < alone.chars().count(), "{crowded}");
        p.player = Some("Ann".into());
        assert_eq!(player_shown(&p, true), "Ann");
        p.player = None;
        assert_eq!(player_shown(&p, false), "open");
    }

    /// Values beside the medallion are spaced to fit it: as large as the line while they fit,
    /// closer and then smaller where they would not, by the digits they have; the figures keep
    /// their size for six with one digit each but one, and are smaller only past that.
    #[test]
    fn values_close_up_to_fit_beside_the_medallion() {
        let icons = |digits: &[usize]| -> Vec<Taken> {
            let of = |&digits| Taken {
                digits,
                label: None,
            };
            digits.iter().map(of).collect()
        };
        for compact in [false, true] {
            let line = Lines::of(compact).figures;
            let as_large = Spacing {
                icon: line,
                icon_gap: ICON_GAP,
                gap: VALUES_GAP,
                figure: FIGURE_TYPE,
                label: LABEL_FULL,
            };
            for few in [&[][..], &[2], &[2, 2, 2], &[1, 1, 1, 1]] {
                assert_eq!(figures_spacing(&icons(few), compact), as_large, "{few:?}");
            }
            for many in [
                &[2, 2, 2, 2][..],
                &[2, 2, 1, 1, 1],
                &[2, 1, 1, 1, 1, 1],
                &[2, 2, 2, 2, 2, 2],
                &[3, 2, 2, 2, 2, 2, 2, 2, 2],
            ] {
                let s = figures_spacing(&icons(many), compact);
                assert!(s.icon <= line && s.figure <= FIGURE_TYPE, "{many:?}: {s:?}");
                assert!(
                    line_width(&icons(many), s) <= beside_room(compact) + 0.01,
                    "{many:?}: {s:?}"
                );
            }
            let six = figures_spacing(&icons(&[2, 1, 1, 1, 1, 1]), compact);
            assert_eq!((six.figure, six.gap), (FIGURE_TYPE, VALUES_GAP_LEAST));
            assert!(six.icon >= 0.7 * line, "{six:?}");
            let more = figures_spacing(&icons(&[2; 6]), compact);
            assert!(more.figure >= 0.8 * FIGURE_TYPE, "{more:?}");
        }
    }

    /// How wide a line of figures comes to, at scale 1, going by its type's mean widths.
    fn line_width(values: &[Taken], s: Spacing) -> f32 {
        let marks: f32 = values
            .iter()
            .map(|v| match v.label {
                Some(l) => label_ems(l, s.label.chars) * s.label.size,
                None => s.icon,
            })
            .sum();
        let digits: usize = values.iter().map(|v| v.digits).sum();
        let gaps = values.len().saturating_sub(1) as f32 * s.gap;
        marks + values.len() as f32 * s.icon_gap + digits as f32 * s.figure * FIGURE_WIDTH + gaps
    }

    /// A label in an icon's place takes its own width of the line: whole while there is room, then cut
    /// shorter, and smaller with all the rest only where the shortest do not fit either.
    #[test]
    fn labels_in_the_place_of_icons_fit_beside_the_medallion_too() {
        let of = |label: Option<usize>| Taken { digits: 2, label };
        for compact in [false, true] {
            let fits = |values: &[Taken]| {
                let s = figures_spacing(values, compact);
                let wide = line_width(values, s);
                assert!(wide <= beside_room(compact) + 0.01, "{values:?}: {s:?}");
                s
            };
            assert_eq!(fits(&[of(Some(5)); 2]).label, LABEL_FULL);
            let three = fits(&[of(Some(10)); 3]);
            assert!(three.label.chars < 10, "cut: {three:?}");
            assert!(three.label.chars >= LABEL_LEAST);
            assert_eq!((three.figure, three.label.size), (FIGURE_TYPE, SMALL_TYPE));
            // Beside an icon, which gives way first.
            let mixed = fits(&[of(None), of(Some(10)), of(Some(10)), of(None)]);
            assert!(mixed.icon < Lines::of(compact).figures, "{mixed:?}");
            let crowd = fits(&[of(Some(12)); 7]);
            assert_eq!(crowd.label.chars, LABEL_LEAST);
            assert!(crowd.label.size < SMALL_TYPE && crowd.figure < FIGURE_TYPE);
        }
        // What is written is what was measured, whole where a cut would save nothing.
        assert_eq!((label_kept(5, 4), label_kept(6, 4)), (5, 4));
        assert!(label_ems(6, 4) < label_ems(6, 6));
        assert_eq!(cut("Provisions", 7), "Provis\u{2026}");
        assert_eq!(cut("Provisions", 10), "Provisions");
    }

    /// A line of many figures is spaced again as one of them has a digit more, and that one still
    /// pops; a board whose lines have room is not built again for it.
    #[test]
    fn a_crowded_line_is_spaced_again_as_its_digits_change() {
        let more: Vec<String> = (1..6).map(|n| format!("more{n}")).collect();
        let named: String = more
            .iter()
            .map(|id| format!("[[status.values]]\ncounter = \"{id}\"\n"))
            .collect();
        let look = LOOK.replace("[status.portraits]", &format!("{named}[status.portraits]"));
        for crowded in [false, true] {
            let at = |score: i64| {
                let mut table = table(score);
                let counters = &mut table.state.state.ext["view"]["seats"]["1"]["counters"];
                for id in more.iter().filter(|_| crowded) {
                    let counter = serde_json::json!({"id": id, "label": id, "value": 1});
                    counters.as_array_mut().unwrap().push(counter);
                }
                table
            };
            let mut app = board_app(&look);
            app.world_mut().resource_mut::<WatchStatus>().table = Some(at(9));
            app.update();
            let (before, _) = figure(&mut app, 1, "score");
            app.world_mut().resource_mut::<WatchStatus>().table = Some(at(10));
            app.update();
            let (after, words) = figure(&mut app, 1, "score");
            assert_eq!(words, "10");
            assert!(app.world().get::<Popping>(after).is_some(), "{crowded}");
            assert_eq!(before != after, crowded);
        }
    }

    /// The heading's words keep inside its plate: full size while they fit with the globals
    /// after them, smaller where they would not, never below three quarters.
    #[test]
    fn the_headings_words_keep_clear_of_its_plates_ends() {
        assert_eq!(heading_type("ROUND 2", 1), HEADING_TYPE);
        let long = heading_type("ROUND 14 \u{b7} GATHERING OF CROPS", 1);
        assert!(
            (0.75 * HEADING_TYPE..HEADING_TYPE).contains(&long),
            "{long}"
        );
        assert!(
            heading_type("ROUND 14 \u{b7} GATHERING OF CROPS", 0) > long,
            "more room alone"
        );
        assert_eq!(
            heading_type(&"W".repeat(80), 2),
            0.75 * HEADING_TYPE,
            "no smaller"
        );
    }

    #[test]
    fn a_pages_lines_stand_at_its_foot_until_they_fill_it() {
        assert_eq!(from_bottom(0.0, 300.0), JustifyContent::FlexEnd);
        assert_eq!(from_bottom(120.0, 300.0), JustifyContent::FlexEnd);
        assert_eq!(from_bottom(300.4, 300.0), JustifyContent::FlexEnd);
        assert_eq!(from_bottom(301.0, 300.0), JustifyContent::FlexStart);
    }

    /// A board with tabs: the game open, with the chat, the history and the column they are
    /// panels of for a game without a board.
    fn tabs_app(text: &str) -> (App, std::sync::mpsc::Receiver<crate::net::Request>) {
        use crate::net::{Connection, Net, ServerStatus};
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        let mut watch = WatchStatus::default();
        watch.start_for_test();
        watch.table = Some(table(12));
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .insert_resource(watch)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(UiFonts::for_test())
            .insert_resource(looks(text))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<bevy::input_focus::InputFocus>()
            .init_resource::<crate::friends::Friends>()
            .init_resource::<crate::net::LookBack>()
            .init_resource::<SeatCards>()
            .init_resource::<crate::words_card::Saying>()
            .add_plugins((
                crate::side::SidePlugin,
                crate::chat::ChatPlugin { open: false },
                crate::history::HistoryPlugin { at: None },
                StatusBoardSystems,
            ));
        crate::escape_menu::take_escape_first(&mut app);
        app.update();
        app.update();
        (app, requests)
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    fn chosen(app: &App) -> Tab {
        app.world().resource::<Tabs>().chosen
    }

    /// The tab whose page shows.
    fn page_shown(app: &mut App) -> Vec<Tab> {
        let mut pages = app.world_mut().query::<(&PageOf, &Node)>();
        pages
            .iter(app.world())
            .filter(|(_, n)| n.display != Display::None)
            .map(|(p, _)| p.0)
            .collect()
    }

    fn badge(app: &mut App) -> Option<String> {
        let mut badges = app
            .world_mut()
            .query_filtered::<(&Node, &Children), With<tabs::Badge>>();
        let (node, children) = badges.single(app.world()).unwrap();
        let shown = node.display != Display::None;
        let text = app.world().get::<Text>(children[0]).unwrap().0.clone();
        shown.then_some(text)
    }

    fn said(id: u64, seat: u32, name: &str) -> crate::net::api::ChatLine {
        crate::net::api::ChatLine {
            id,
            seat,
            name: name.into(),
            text: "hello".into(),
            ..Default::default()
        }
    }

    /// The seats' tab is chosen at the start; T opens the chat's with the keyboard in its field
    /// and H the history's, each in place of the other, the board keeping its place; the chat
    /// and the history have no panels of their own meanwhile.
    #[test]
    fn t_and_h_open_the_boards_chat_and_history() {
        let (mut app, _requests) = tabs_app(LOOK);
        // Bevy starts with the keyboard on the window: the keys work all the same.
        let window = app.world_mut().spawn(Window::default()).id();
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(window, bevy::input_focus::FocusCause::Navigated);
        assert!(app.world().resource::<OnBoard>().0);
        assert_eq!(chosen(&app), Tab::Seats);
        assert_eq!(page_shown(&mut app), vec![Tab::Seats]);
        let mut buttons = app.world_mut().query::<&tabs::TabButton>();
        let tabs: Vec<Tab> = buttons.iter(app.world()).map(|b| b.tab).collect();
        assert_eq!(tabs.len(), 3);
        let board_node = |app: &mut App| {
            let mut pages = app.world_mut().query_filtered::<&Node, With<Pages>>();
            pages.single(app.world()).unwrap().height
        };
        let tall = board_node(&mut app);

        press(&mut app, KeyCode::KeyT);
        assert_eq!(chosen(&app), Tab::Chat);
        assert_eq!(page_shown(&mut app), vec![Tab::Chat]);
        let mut fields = app
            .world_mut()
            .query_filtered::<Entity, With<chat_page::BoardField>>();
        let field = fields.single(app.world()).unwrap();
        let focus = app.world().resource::<bevy::input_focus::InputFocus>();
        assert_eq!(focus.get(), Some(field), "the keyboard is in the field");
        // No panel in the column: the board is the chat's place.
        let mut panels = app.world_mut().query_filtered::<Entity, (
            With<crate::chat::WriteField>,
            Without<chat_page::BoardField>,
        )>();
        assert_eq!(panels.iter(app.world()).count(), 0);
        assert!(!app.world().resource::<crate::chat::ChatButton>().shown());
        assert_eq!(board_node(&mut app), tall, "the board keeps its size");

        // H types in the field; Esc gives the field up, and is taken (no menu opens on it);
        // then H opens the history.
        press(&mut app, KeyCode::KeyH);
        assert_eq!(chosen(&app), Tab::Chat);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(
            !app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::Escape),
            "the field took the Esc"
        );
        assert_eq!(
            app.world()
                .resource::<bevy::input_focus::InputFocus>()
                .get(),
            None
        );
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::Escape);
        keys.clear();
        assert_eq!(chosen(&app), Tab::Chat);
        press(&mut app, KeyCode::KeyH);
        assert_eq!(chosen(&app), Tab::History);
        assert_eq!(page_shown(&mut app), vec![Tab::History]);
        assert!(!app.world().resource::<crate::chat::GameChat>().open);
        let spare = app.world().resource::<Board>().spare;
        assert!(spare > 0.0, "the window has room for more");
        let Val::Px(seats) = tall else {
            panic!("{tall:?}");
        };
        assert_eq!(
            board_node(&mut app),
            px(seats + spare),
            "all the room there is"
        );
        // H again: the seats.
        press(&mut app, KeyCode::KeyH);
        assert_eq!(chosen(&app), Tab::Seats);
        assert_eq!(page_shown(&mut app), vec![Tab::Seats]);
        assert_eq!(board_node(&mut app), tall);
    }

    /// The history's tab draws a row of the board's for each move, the one looked at lit, and
    /// the chat's tab the lines said, in the board's own lists.
    #[test]
    fn the_boards_pages_draw_the_moves_and_the_lines() {
        let (mut app, _requests) = tabs_app(LOOK);
        let moves = crate::moves::MoveRecord::list(&serde_json::json!([
            {"seq": 1, "ply": 1, "seat": 1, "notation": "a"},
            {"seq": 2, "ply": 2, "seat": 2, "notation": "b"},
            {"seq": 3, "ply": 3, "seat": 1, "notation": "c"},
            {"seq": 4, "ply": 4, "seat": 2, "notation": "d"}
        ]));
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .set_moves(moves);
        press(&mut app, KeyCode::KeyH);
        assert_eq!(chosen(&app), Tab::History);
        app.update();
        let mut rows = app
            .world_mut()
            .query_filtered::<&crate::history::Row, With<history_page::BoardRow>>();
        let plies: Vec<u64> = rows.iter(app.world()).map(|r| r.0).collect();
        assert_eq!(
            plies,
            vec![1, 2, 3, 4],
            "a row of the board's for each move"
        );

        press(&mut app, KeyCode::KeyH);
        app.world_mut()
            .resource_mut::<crate::chat::GameChat>()
            .read(Ok(vec![said(1, 2, "Bo"), said(2, 1, "Ann")]));
        press(&mut app, KeyCode::KeyT);
        app.update();
        let mut lines = app.world_mut().query::<&crate::chat::SaidLine>();
        assert_eq!(lines.iter(app.world()).count(), 2, "the board's lines");
    }

    /// At a table of three, the history's head offers *Show again* with how many moves the
    /// others played since the player's, and on the player's turn says what they did, in the
    /// game's words, as the game's panel does.
    #[test]
    fn the_historys_head_says_what_the_others_did_since_yours() {
        let mut table = table(12);
        table.state.impulse_seat = Some(1);
        table.state.move_seq = 3;
        table.state.state.ext = serde_json::json!({ "view": view(12), "log": [
            {"ply": 1, "seat": 1, "lines": ["North moves."]},
            {"ply": 2, "seat": 2, "lines": ["East gathers."]},
            {"ply": 3, "seat": 3, "lines": ["South fights."]},
        ]});
        table.set_moves(crate::moves::MoveRecord::list(&serde_json::json!([
            {"seq": 1, "ply": 1, "seat": 1, "notation": "a"},
            {"seq": 2, "ply": 2, "seat": 2, "notation": "b"},
            {"seq": 3, "ply": 3, "seat": 3, "notation": "c"}
        ])));
        let head = history_page::head_of(Entity::PLACEHOLDER, &table);
        assert_eq!(head.again, Some((2, false)), "two moves since yours");
        assert_eq!(
            head.since,
            vec![
                (2, "East gathers.".to_string()),
                (3, "South fights.".to_string())
            ]
        );
        assert_eq!(head.skipped, 0);

        // Another seat's turn: the moves may still be shown again, and nothing is told.
        table.state.impulse_seat = Some(2);
        let head = history_page::head_of(Entity::PLACEHOLDER, &table);
        assert_eq!(head.again, Some((2, false)));
        assert!(head.since.is_empty());
    }

    /// The head tells the very moves it counts: each of the others' since the player's last
    /// full turn (their own answer to a reaction since is none), what it did in the game's
    /// words where the log keeps them, else its notation; where there are more than it has room
    /// for, the last of them, and its heading says how many of how many.
    #[test]
    fn the_historys_head_tells_the_moves_it_counts() {
        let head_after = |extra: u32| {
            let mut table = table(12);
            table.state.impulse_seat = Some(1);
            // North's turn; East's of two selections; South's, which says nothing; North's
            // answer to a reaction; then East and South in turn, `extra` more moves.
            let mut moves = vec![
                serde_json::json!({"ply": 1, "seat": 1, "notation": "a"}),
                serde_json::json!({"ply": 2, "seat": 2, "selections": [
                    {"notation": "b1"}, {"notation": "b2"}]}),
                serde_json::json!({"ply": 3, "seat": 3, "notation": "c"}),
                serde_json::json!({"ply": 4, "seat": 1, "notation": "r", "reaction": true}),
            ];
            let mut log = vec![
                serde_json::json!({"ply": 1, "seat": 1, "lines": ["North moves."]}),
                serde_json::json!({"ply": 2, "seat": 2, "lines": ["East gathers."]}),
                serde_json::json!({"ply": 3, "seat": 2, "lines": ["East moves on."]}),
                serde_json::json!({"ply": 4, "seat": 3, "lines": null}),
                serde_json::json!({"ply": 5, "seat": 1, "lines": ["North gives a stone up."]}),
            ];
            for n in 5..5 + extra {
                let seat = 2 + n % 2;
                moves.push(serde_json::json!({"ply": n, "seat": seat, "notation": "m"}));
                log.push(serde_json::json!({"ply": n + 1, "seat": seat, "lines": [format!("Move {n}.")]}));
            }
            table.state.move_seq = moves.len() as u64;
            table.state.state.ext = serde_json::json!({ "view": view(12), "log": log });
            table.set_moves(crate::moves::MoveRecord::list(&serde_json::Value::Array(
                moves,
            )));
            history_page::head_of(Entity::PLACEHOLDER, &table)
        };

        let head = head_after(0);
        assert_eq!(head.again, Some((2, false)), "two moves since North's turn");
        assert_eq!(
            head.since,
            vec![
                (2, "East gathers. East moves on.".to_string()),
                (3, "c".to_string())
            ],
            "the same two, though North has answered a reaction since"
        );
        assert_eq!(head.skipped, 0);
        assert_eq!(history_page::since_title(2, 0), "SINCE YOUR MOVE");

        let head = head_after(7);
        assert_eq!(head.again, Some((9, false)));
        let most = history_page::SINCE_MOST;
        assert_eq!(head.since.len(), most, "as many as fit");
        assert_eq!(head.skipped, 9 - most, "and how many are left out");
        assert_eq!(
            head.since.last(),
            Some(&(3, "Move 11.".to_string())),
            "the last of them"
        );
        assert_eq!(
            history_page::since_title(head.since.len(), head.skipped),
            format!("SINCE YOUR MOVE (THE LAST {most} OF 9)")
        );

        // At a table of two, *Show again* counts none, and the other's moves since the
        // player's turn are told all the same.
        let mut table = table(12);
        table.info.seats.truncate(2);
        table.state.impulse_seat = Some(1);
        table.state.move_seq = 2;
        table.state.state.ext = serde_json::json!({ "view": view(12), "log": [
            {"ply": 1, "seat": 1, "lines": ["North moves."]},
            {"ply": 2, "seat": 2, "lines": ["East gathers."]},
        ]});
        table.set_moves(crate::moves::MoveRecord::list(&serde_json::json!([
            {"ply": 1, "seat": 1, "notation": "a"},
            {"ply": 2, "seat": 2, "notation": "b"}
        ])));
        let head = history_page::head_of(Entity::PLACEHOLDER, &table);
        assert_eq!(head.again, None, "nothing to show again at a table of two");
        assert_eq!(head.since, vec![(2, "East gathers.".to_string())]);
        assert_eq!(head.skipped, 0);
    }

    /// The chat's tab counts the lines not read on its badge; a line that arrives while another
    /// tab shows changes no tab, and the chat's tab, chosen, reads them.
    #[test]
    fn a_line_that_arrives_is_counted_and_changes_no_tab() {
        let (mut app, _requests) = tabs_app(LOOK);
        app.world_mut()
            .resource_mut::<crate::chat::GameChat>()
            .read(Ok(vec![said(1, 2, "Bo")]));
        app.update();
        assert_eq!(
            badge(&mut app),
            None,
            "what was there when it was read is read"
        );
        app.world_mut()
            .resource_mut::<crate::chat::GameChat>()
            .arrived(said(2, 2, "Bo"));
        app.update();
        app.update();
        assert_eq!(chosen(&app), Tab::Seats, "no tab changes");
        assert_eq!(app.world().resource::<Tabs>().unread, 1);
        assert_eq!(badge(&mut app).as_deref(), Some("1"));
        // The history's tab shows; more arrive; the count goes on.
        press(&mut app, KeyCode::KeyH);
        for id in 3..14 {
            app.world_mut()
                .resource_mut::<crate::chat::GameChat>()
                .arrived(said(id, 2, "Bo"));
        }
        app.update();
        app.update();
        assert_eq!(chosen(&app), Tab::History);
        assert_eq!(badge(&mut app).as_deref(), Some("9+"));
        // This client's own lines are never new.
        app.world_mut()
            .resource_mut::<crate::chat::GameChat>()
            .arrived(said(20, 1, "Ann"));
        app.update();
        assert_eq!(app.world().resource::<Tabs>().unread, 12);
        // The chat's tab chosen: all read, and the lines drawn on its page.
        press(&mut app, KeyCode::KeyT);
        assert_eq!(chosen(&app), Tab::Chat);
        app.update();
        assert_eq!(badge(&mut app), None);
        let mut lines = app.world_mut().query::<&crate::chat::SaidLine>();
        assert_eq!(lines.iter(app.world()).count(), 14);
        // One that arrives while it shows is read at once.
        app.world_mut()
            .resource_mut::<crate::chat::GameChat>()
            .arrived(said(21, 2, "Bo"));
        app.update();
        app.update();
        assert_eq!(badge(&mut app), None);
        assert_eq!(lines.iter(app.world()).count(), 15);
    }

    /// A look with a status board but none of the tabs' pictures draws them plainly; a game
    /// with no status board keeps the chat and the history as panels of the column.
    #[test]
    fn plain_tabs_stand_in_and_a_game_without_a_board_keeps_its_panels() {
        let (mut app, _requests) = tabs_app(LOOK);
        let mut tabs = app.world_mut().query::<(
            &tabs::TabButton,
            Option<&ImageNode>,
            Option<&BackgroundColor>,
        )>();
        let drawn: Vec<(bool, bool)> = tabs
            .iter(app.world())
            .map(|(_, image, paint)| (image.is_some(), paint.is_some()))
            .collect();
        assert_eq!(drawn, vec![(false, true); 3], "plain plates");

        let plain = r#"
            games = ["g"]
            [pieces.king]
            model = "m.glb"
        "#;
        let (mut app, _requests) = tabs_app(plain);
        assert!(!app.world().resource::<OnBoard>().0);
        let mut buttons = app.world_mut().query::<&tabs::TabButton>();
        assert_eq!(buttons.iter(app.world()).count(), 0);
        assert!(app.world().resource::<crate::chat::ChatButton>().shown());
        press(&mut app, KeyCode::KeyT);
        assert_eq!(chosen(&app), Tab::Seats, "no board, no tab");
        let mut panels = app.world_mut().query_filtered::<Entity, (
            With<crate::chat::WriteField>,
            Without<chat_page::BoardField>,
        )>();
        assert_eq!(panels.iter(app.world()).count(), 1, "the chat's own panel");
    }

    /// A look's tabs are drawn in its pictures, and only the icons it has.
    #[test]
    fn the_tabs_are_drawn_in_the_looks_pictures() {
        let look = LOOK.replace(
            "[status.portraits]",
            "[status.tabs]\nplate = \"p.png\"\nplate_chosen = \"c.png\"\nchat = \"i.png\"\n\
             [status.history]\nrow = \"r.png\"\n[status.portraits]",
        );
        let (mut app, _requests) = tabs_app(&look);
        let mut tabs = app.world_mut().query::<(
            &tabs::TabButton,
            Option<&ImageNode>,
            Option<&BackgroundColor>,
        )>();
        let drawn: Vec<(bool, bool)> = tabs
            .iter(app.world())
            .map(|(_, image, paint)| (image.is_some(), paint.is_some_and(|p| p.0 != Color::NONE)))
            .collect();
        assert_eq!(
            drawn,
            vec![(true, false); 3],
            "the look's plates, and no paint of ours"
        );
        let mut icons = app.world_mut().query::<&tabs::TabIcon>();
        assert_eq!(icons.iter(app.world()).count(), 1, "the chat's icon alone");
    }

    /// The column put away or not, and where its right side is from the window's.
    fn away(app: &mut App) -> (bool, f32) {
        let mut columns = app
            .world_mut()
            .query_filtered::<&Node, With<crate::side::SideColumn>>();
        let Val::Px(right) = columns.single(app.world()).unwrap().right else {
            panic!("the column stands in pixels");
        };
        (app.world().resource::<Collapsed>().away(), right)
    }

    /// Time enough for the column to come where it goes.
    fn settle(app: &mut App) {
        for _ in 0..12 {
            app.update();
        }
    }

    /// `tabs_app`, with the camera's room, and a tenth of a second a frame.
    fn sliding_app(text: &str) -> (App, std::sync::mpsc::Receiver<crate::net::Request>) {
        let (mut app, requests) = tabs_app(text);
        app.init_resource::<crate::camera::Room>().insert_resource(
            bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)),
        );
        app.update();
        requests.try_iter().for_each(drop);
        (app, requests)
    }

    /// M slides the column out of the window and back, and the table has its room meanwhile. A
    /// seat's card closes with it, the key does nothing while something is typed, and what the
    /// player chose is kept.
    #[test]
    fn m_puts_the_column_away_and_brings_it_back() {
        let (mut app, requests) = sliding_app(LOOK);
        let room = |app: &App| app.world().resource::<crate::camera::Room>().right;
        let wide = column_width(app.world().resource::<Board>());
        assert_eq!(away(&mut app), (false, COLUMN_RIGHT));
        assert_eq!(room(&app), COLUMN_RIGHT + wide);
        app.world_mut()
            .resource_mut::<SeatCards>()
            .toggle("ROOM", 1);
        app.update();

        press(&mut app, KeyCode::KeyM);
        let (gone, right) = away(&mut app);
        assert!(gone);
        assert!(right < COLUMN_RIGHT && right > -wide, "on its way: {right}");
        assert!(!app.world().resource::<SeatCards>().any());
        settle(&mut app);
        assert!(away(&mut app).1 < -wide, "out of the window");
        let button = room(&app);
        assert!(
            button > 0.0 && button < 30.0,
            "all but the button's: {button}"
        );
        let kept: Vec<_> = requests.try_iter().collect();
        assert_eq!(kept, [crate::net::Request::RememberPanelCollapsed(true)]);

        // A field has the keyboard: what is typed is not the key.
        let field = app.world_mut().spawn_empty().id();
        let focus = |app: &mut App, on: Option<Entity>| {
            let mut focus = app
                .world_mut()
                .resource_mut::<bevy::input_focus::InputFocus>();
            match on {
                Some(field) => focus.set(field, bevy::input_focus::FocusCause::Navigated),
                None => focus.clear(),
            }
        };
        focus(&mut app, Some(field));
        press(&mut app, KeyCode::KeyM);
        assert!(away(&mut app).0);
        focus(&mut app, None);

        press(&mut app, KeyCode::KeyM);
        settle(&mut app);
        assert_eq!(away(&mut app), (false, COLUMN_RIGHT));
        assert_eq!(room(&app), COLUMN_RIGHT + wide);
        let kept: Vec<_> = requests.try_iter().collect();
        assert_eq!(kept, [crate::net::Request::RememberPanelCollapsed(false)]);

        // And a seat's card opened while it is away (a controller's button) brings it back.
        press(&mut app, KeyCode::KeyM);
        settle(&mut app);
        app.world_mut()
            .resource_mut::<SeatCards>()
            .toggle("ROOM", 1);
        app.update();
        assert!(!away(&mut app).0);
        assert!(app.world().resource::<SeatCards>().any());
    }

    /// T and H bring the column back on their tab, open before or not; what was said while it
    /// was away is unread until then.
    #[test]
    fn t_and_h_bring_the_column_back_on_their_tab() {
        let (mut app, _requests) = sliding_app(LOOK);
        for (key, tab) in [(KeyCode::KeyH, Tab::History), (KeyCode::KeyT, Tab::Chat)] {
            press(&mut app, KeyCode::KeyM);
            settle(&mut app);
            assert!(away(&mut app).0);
            press(&mut app, key);
            assert!(!away(&mut app).0, "{tab:?}");
            assert_eq!(chosen(&app), tab);
        }
        // The chat is open, and the keyboard in its field, until the column goes.
        let focus = |app: &App| {
            app.world()
                .resource::<bevy::input_focus::InputFocus>()
                .get()
        };
        let field = focus(&app);
        assert!(field.is_some());
        let mut buttons = app
            .world_mut()
            .query_filtered::<Entity, With<collapse::CollapseButton>>();
        let button = buttons.single(app.world()).unwrap();
        app.world_mut()
            .trigger(bevy::ui_widgets::Activate { entity: button });
        settle(&mut app);
        assert!(away(&mut app).0, "a click puts it away as the key does");
        assert_eq!(focus(&app), None);
        assert_eq!(chosen(&app), Tab::Chat);
        let mut chat = app.world_mut().resource_mut::<crate::chat::GameChat>();
        chat.read(Ok(vec![said(1, 2, "Bo")]));
        chat.arrived(said(2, 2, "Bo"));
        app.update();
        assert_eq!(app.world().resource::<Tabs>().unread, 1);

        press(&mut app, KeyCode::KeyT);
        assert!(!away(&mut app).0);
        assert_eq!(chosen(&app), Tab::Chat, "it stays open");
        assert_eq!(focus(&app), field);
        assert_eq!(app.world().resource::<Tabs>().unread, 0);
    }

    /// The button is on the middle of the board's left frame, and at the window's edge, as high,
    /// while the column is away. A game with no status board has none, and keeps its column.
    #[test]
    fn the_button_stays_at_the_edge_while_the_column_is_away() {
        let (mut app, _requests) = sliding_app(LOOK);
        let scale = app.world().resource::<Board>().scale().unwrap();
        // No layout here: the board stands 40 from the top, 600 tall, on a screen of scale 2.
        let mut boards = app
            .world_mut()
            .query_filtered::<(&mut ComputedNode, &mut bevy::ui::UiGlobalTransform), With<StatusBoard>>();
        let (mut laid, mut at) = boards.single_mut(app.world_mut()).unwrap();
        laid.size = Vec2::new(800.0, 1200.0);
        laid.inverse_scale_factor = 0.5;
        *at = bevy::math::Affine2::from_translation(Vec2::new(1000.0, 680.0)).into();
        app.update();
        let button = |app: &mut App| {
            let mut buttons = app
                .world_mut()
                .query_filtered::<&Node, With<collapse::CollapseButton>>();
            let node = buttons.single(app.world()).unwrap();
            let (Val::Px(right), Val::Px(top), Val::Px(wide), Val::Px(tall)) =
                (node.right, node.top, node.width, node.height)
            else {
                return (node.display, 0.0, 0.0);
            };
            (node.display, right + wide / 2.0, top + tall / 2.0)
        };
        let frame = COLUMN_RIGHT + WIDTH * scale;
        assert_eq!(button(&mut app), (Display::Flex, frame, 340.0));
        press(&mut app, KeyCode::KeyM);
        settle(&mut app);
        let (display, middle, height) = button(&mut app);
        assert_eq!((display, height), (Display::Flex, 340.0));
        assert!(middle > 0.0 && middle < 20.0, "at the edge: {middle}");

        *app.world_mut().resource_mut::<Appearances>() = looks("games = [\"g\"]");
        settle(&mut app);
        assert_eq!(button(&mut app).0, Display::None);
        assert_eq!(away(&mut app), (false, COLUMN_RIGHT));
        press(&mut app, KeyCode::KeyM);
        *app.world_mut().resource_mut::<Appearances>() = looks(LOOK);
        app.update();
        let wide = column_width(app.world().resource::<Board>());
        let (gone, right) = away(&mut app);
        assert!(gone && right < -wide, "as the player left it, at once");
    }

    /// What the player chose at another start stands from the first, but not over a chat asked
    /// for (`--chat`).
    #[test]
    fn a_column_put_away_at_another_start_is_away_at_this() {
        let started = |chat: bool| {
            let mut app = App::new();
            app.insert_resource(collapse::Kept(Some(true)))
                .insert_resource(Board {
                    sheet: Some(Sheet::default()),
                    ..default()
                })
                .init_resource::<crate::chat::GameChat>()
                .init_resource::<Time>()
                .init_resource::<OnFace>()
                .init_resource::<Saying>();
            app.world_mut().resource_mut::<crate::chat::GameChat>().open = chat;
            collapse::add_systems(&mut app);
            app.add_systems(Update, collapse::settle);
            app.update();
            let collapsed = app.world().resource::<Collapsed>();
            (collapsed.away(), collapsed.slid())
        };
        assert_eq!(started(false), (true, 1.0));
        assert_eq!(started(true), (false, 0.0));
    }

    #[test]
    fn on_a_face_of_its_own_the_board_is_as_large_as_it_may_be() {
        let face = Vec2::new(640.0, 960.0);
        let tall = |f: Fit, full: f32, compact: f32| {
            let board = if f.compact { compact } else { full };
            (board + CREST_OUT + crate::quick_row::TALL) * f.scale
        };
        for (full, compact) in [(500.0, 420.0), (700.0, 560.0), (1300.0, 900.0)] {
            let f = fit_face(face, full, compact);
            assert!(WIDTH * f.scale <= face.x - 2.0 * FACE_SIDE);
            assert!(tall(f, full, compact) <= face.y - FACE_FOOT);
            assert!(f.scale >= 0.9, "{f:?}");
        }
        // As wide as the face where it is low, and compact only where that is worth it.
        let low = WIDTH * (fit_face(face, 500.0, 420.0).scale + 1.0 / 40.0);
        assert!(low > face.x - 2.0 * FACE_SIDE, "{low}");
        assert!(!fit_face(face, 500.0, 420.0).compact);
        assert!(fit_face(face, 1300.0, 900.0).compact);
    }
}
