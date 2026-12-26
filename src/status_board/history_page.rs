//! The status board's history page (format 48): the game's moves (`history.rs`'s list and its
//! steps, `net::past`'s looking back) drawn in the board's art.
//!
//! At its head, *Show again* with how many moves the others played since the player's
//! (`net::again`), and while it is the player's turn those very moves, each what it did in the
//! game's own words as the position's log keeps them (`moves::told_by`), else its notation: as
//! many as the head has room for (`SINCE_MOST`), the last of them where there are more, its
//! heading then saying how many of how many (`since_title`). Under it the moves, each a row
//! (`row`): its number, its seat's emblem, and what it did in the game's words where the
//! server tells them (`GET …/history`, read while the page shows: `LookBack::tell`), else its
//! notation; a click on one shows the position after it, and its row is the look's
//! `row_chosen` while it shows. At the foot, the steps: the start, a move back, a move on, and
//! the game now, with which move is shown. **Leaving the page goes back to the game now**:
//! nothing else on the board would say that an old position is shown.
//!
//! The head is a block of its own, framed, with the list under a heading of its own, so that what
//! is new to the player stands apart from the whole game. Words cut short have a button that shows
//! all of them where they stand, and folds them again ([`Unfolded`]); a row whose move put a piece
//! on the board in a scene of its own ([`replays`]) has one that plays it again
//! (`net::AgainRun::replay`).

use std::collections::{HashMap, HashSet};

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LineBreak;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button};

use super::chat_page::{Seat, emblem, press};
use super::{
    INK, Making, OnBoard, PAGE_PAD, PLAIN_EDGE, PLAIN_PLAQUE, PageOf, QUIET, Tab, Tabs, tabs,
};
use crate::appearance::{Appearance, Face};
use crate::banners::nouns;
use crate::browser::{Action, colors};
use crate::chat::{self, cut};
use crate::fonts::UiFonts;
use crate::history::{HistoryAction, RowList, Steps};
use crate::moves::MoveRecord;
use crate::net::{LookBack, Net, WatchStatus};
use crate::panel_art::{BONE, GOLD, Raised, sliced};
use crate::table::Table;

/// A row at scale 1: how tall at least, and its emblem.
pub const ROW: f32 = 30.0;
pub const ROW_EMBLEM: f32 = 18.0;
/// A row's own buttons.
pub const ROW_PRESS: f32 = 22.0;
/// The longest a row's words are, and a line of *Since your move*; the most moves told there:
/// each of the others' at a table of up to seven where each played once, which leaves the list
/// under it room for its rows at a window 720 pixels tall.
const ROW_LONGEST: usize = 160;
/// And of a row whose move opened a part of the game's log, what happened in it on lines of its own.
const PARTED_LONGEST: usize = 340;
const SINCE_LONGEST: usize = 110;
pub(super) const SINCE_MOST: usize = 6;

/// The words shown whole though they are longer than a line shows, of the game watched: whether
/// they are a line of *Since your move* (else a row's), and the number of the move.
#[derive(Resource, Debug, Default)]
pub(crate) struct Unfolded {
    watch: u64,
    moves: HashSet<(bool, u64)>,
}

impl Unfolded {
    pub fn has(&self, since: bool, ply: u64) -> bool {
        self.moves.contains(&(since, ply))
    }

    /// Shows them whole, or folds them again: whether they are whole now.
    fn turn(&mut self, key: (bool, u64)) -> bool {
        let whole = self.moves.insert(key);
        if !whole {
            self.moves.remove(&key);
        }
        whole
    }
}

/// Words as a row shows them, and all of them where they were cut short.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Words {
    pub short: String,
    pub whole: Option<String>,
}

impl Words {
    fn of(all: String, short: String) -> Words {
        Words {
            whole: (all.chars().count() > short.chars().count()).then_some(all),
            short,
        }
    }

    /// What is shown of them.
    fn shown(&self, unfolded: bool) -> &str {
        match &self.whole {
            Some(whole) if unfolded => whole,
            _ => &self.short,
        }
    }
}

/// What a move's row shows beside its number and its seat.
pub(crate) struct RowShows {
    pub words: Words,
    pub unfolded: bool,
    /// It has a button that plays the move again.
    pub replays: bool,
}

/// The button of words cut short: which they are, the node they are in, and both ways of them.
#[derive(Component)]
struct Unfolds {
    key: (bool, u64),
    text: Entity,
    words: Words,
}

/// Shows the words whole where they stand, or folds them again.
fn unfold(
    activate: On<Activate>,
    buttons: Query<&Unfolds>,
    mut texts: Query<&mut Text>,
    unfolded: Option<ResMut<Unfolded>>,
) {
    let (Ok(button), Some(mut unfolded)) = (buttons.get(activate.entity), unfolded) else {
        return;
    };
    let whole = unfolded.turn(button.key);
    if let Ok(mut text) = texts.get_mut(button.text) {
        text.0 = button.words.shown(whole).to_string();
    }
}

/// Another game's words are none of this one's.
fn fold_all(watch: Res<WatchStatus>, mut unfolded: ResMut<Unfolded>) {
    if unfolded.watch != watch.id() {
        *unfolded = Unfolded {
            watch: watch.id(),
            ..default()
        };
    }
}

/// Whether the move `m` put a piece on the board in a scene of its own (a sea, a blizzard, the
/// ice, the dark, a mire, a masque, an abyss), as `look` says: by the action the piece rises by.
pub(crate) fn replays(m: &MoveRecord, look: Option<&Appearance>) -> bool {
    look.is_some_and(|look| {
        m.parts.iter().any(|p| {
            !p.to.is_empty()
                && look.pieces.get(&p.piece).is_some_and(|piece| {
                    piece.rises.contains(&p.action) && crate::sea::Element::of(piece).is_some()
                })
        })
    })
}

pub(super) fn add_systems(app: &mut App) {
    app.init_resource::<Unfolded>().add_systems(
        Update,
        (
            fold_all,
            back_to_now,
            tell,
            draw_head,
            draw_steps,
            light_rows,
        )
            .chain()
            .after(super::build)
            .after(crate::side::one_at_a_time),
    );
}

/// What the rows on the board are drawn with: the board's scale and lettering, the look's
/// pictures for a row and the row looked at, and each seat's paint and emblem.
#[derive(Component, Debug, Clone)]
pub(crate) struct RowArt {
    pub s: f32,
    pub face: Face,
    pub row: Option<Handle<Image>>,
    pub chosen: Option<Handle<Image>>,
    pub cut: [f32; 4],
    pub seats: HashMap<u32, Seat>,
    /// The buttons that play a move again, and show words whole.
    pub replay: Option<Handle<Image>>,
    pub whole: Option<Handle<Image>>,
}

/// A row of the board's list, as it was drawn last: looked at, under the pointer.
#[derive(Component, Debug)]
pub(crate) struct BoardRow {
    ply: u64,
    row: Option<Handle<Image>>,
    chosen: Option<Handle<Image>>,
    drawn: Option<(bool, bool)>,
}

/// Where the page's head is drawn (*Show again*, *Since your move*), and its steps.
#[derive(Component)]
pub(super) struct HistoryHead {
    s: f32,
    face: TextFont,
    again: Option<Handle<Image>>,
    stop: Option<Handle<Image>>,
    whole: Option<Handle<Image>>,
    /// The line between it and the list.
    divider: Option<Handle<Image>>,
    seats: HashMap<u32, Seat>,
}

#[derive(Component)]
pub(super) struct StepsSpot {
    s: f32,
    face: TextFont,
    pictures: [Option<Handle<Image>>; 4],
}

/// The history's page: its head, the moves, and the steps.
pub(super) fn spawn(
    pages: &mut ChildSpawnerCommands,
    m: &mut Making,
    shown: bool,
    seats: HashMap<u32, Seat>,
) {
    let s = m.s;
    let look = m.look.history.clone();
    let art = RowArt {
        s,
        face: m.look.face,
        row: m.picture(&look.row),
        chosen: m.picture(&look.row_chosen),
        cut: look.row_cut,
        seats: seats.clone(),
        replay: m.picture(&look.replay),
        whole: m.picture(&look.whole),
    };
    let divider = m.look.divider.clone();
    let head = HistoryHead {
        s,
        face: m.face(12.0),
        again: m.picture(&look.again),
        stop: m.picture(&look.stop),
        whole: m.picture(&look.whole),
        divider: m.picture(&divider),
        seats,
    };
    let steps = StepsSpot {
        s,
        face: m.face(12.0),
        pictures: [
            m.picture(&look.first),
            m.picture(&look.back),
            m.picture(&look.next),
            m.picture(&look.live),
        ],
    };
    let mut page = pages.spawn((
        PageOf(Tab::History),
        Node {
            display: tabs::display(shown),
            flex_direction: FlexDirection::Column,
            height: percent(100),
            padding: UiRect::all(px(PAGE_PAD * s)),
            row_gap: px(6.0 * s),
            ..default()
        },
    ));
    super::chat_page::backdrop(&mut page, m);
    page.with_children(|page| {
        page.spawn((
            head,
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                row_gap: px(4.0 * s),
                ..default()
            },
        ));
        page.spawn((RowList, chat::list(), art, super::FromBottom))
            .insert(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                min_height: px(0),
                overflow: Overflow::scroll_y(),
                row_gap: px(3.0 * s),
                ..default()
            });
        page.spawn((
            steps,
            Node {
                height: px(super::chat_page::PRESS * s),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                column_gap: px(4.0 * s),
                ..default()
            },
        ));
    });
}

/// What a row says: what its move did in the game's words, where the server told them, else
/// its notation.
pub(crate) fn row_words(m: &MoveRecord, told: &[&str]) -> Words {
    if told.is_empty() {
        told_words(&[&m.words()], ROW_LONGEST)
    } else {
        told_words(told, ROW_LONGEST)
    }
}

/// What a move did, in the lines the game told it in, whole and no longer than `longest`. The
/// lines run on after one another; but where a part of the log was opened in them (a heading,
/// `nouns::is_heading`), as the dice each player rolls at a round's end are, it and what happened
/// under it have lines of their own, and there is room for more of them.
fn told_words(told: &[&str], longest: usize) -> Words {
    let opens = told.iter().position(|l| nouns::is_heading(l));
    let (first, parts) = told.split_at(opens.unwrap_or(told.len()));
    let first = first.join(" ");
    let whole: Vec<String> = std::iter::once(first.as_str())
        .chain(parts.iter().copied())
        .map(|l| cut(l, usize::MAX))
        .filter(|l| !l.is_empty())
        .collect();
    let mut room = if parts.is_empty() {
        longest
    } else {
        PARTED_LONGEST
    };
    let mut short = Vec::new();
    for line in &whole {
        let long = line.chars().count();
        if long > room {
            // Too little of a line to say anything is not begun.
            if room > 24 || short.is_empty() {
                short.push(cut(line, room));
            } else {
                short.push("\u{2026}".into());
            }
            break;
        }
        room -= long;
        short.push(line.clone());
    }
    Words::of(whole.join("\n"), short.join("\n"))
}

/// A small button at the end of a row, or of a line of the head.
fn small<'a>(
    p: &'a mut ChildSpawnerCommands,
    s: f32,
    picture: &Option<Handle<Image>>,
    words: &str,
    f: &UiFonts,
    action: Option<Action>,
) -> EntityCommands<'a> {
    let mut node = press(p, s, picture.clone(), words, f, action);
    let pictured = picture.is_some();
    node.entry::<Node>().and_modify(move |mut n| {
        n.height = px(ROW_PRESS * s);
        n.min_width = px(ROW_PRESS * s);
        if pictured {
            n.width = px(ROW_PRESS * s);
        }
    });
    node
}

/// A move's row on the board: its number, its seat's emblem and what it did, on the look's
/// row (`row_chosen` while it is looked at); a click on it shows the position after it.
pub(crate) fn row(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    m: &MoveRecord,
    art: &RowArt,
    chosen: bool,
    shows: &RowShows,
) {
    let s = art.s;
    let face = match art.face {
        Face::Serif => f.serif(13.0 * s),
        Face::Sans => f.semibold(13.0 * s),
    };
    let shadow = TextShadow {
        offset: Vec2::splat(1.0 * s),
        color: INK,
    };
    let mut node = p.spawn((
        crate::history::Row(m.ply),
        BoardRow {
            ply: m.ply,
            row: art.row.clone(),
            chosen: art.chosen.clone(),
            drawn: None,
        },
        Button,
        Hovered::default(),
        Action::History(HistoryAction::Look(m.ply)),
        Raised::Slip,
        Node {
            flex_shrink: 0.0,
            min_height: px(ROW * s),
            align_items: AlignItems::Center,
            column_gap: px(6.0 * s),
            padding: UiRect::axes(px(10.0 * s), px(5.0 * s)),
            // What its words measure while they are laid out adds nothing to the list's length:
            // else the list scrolls on past its last row.
            overflow: Overflow::clip(),
            ..default()
        },
    ));
    match &art.row {
        Some(image) => {
            node.insert(sliced(image.clone(), art.cut, s, Color::WHITE));
        }
        None => {
            node.insert((
                BackgroundColor(row_paint(chosen, false)),
                BorderColor::all(PLAIN_EDGE),
            ));
            node.entry::<Node>().and_modify(move |mut n| {
                n.border = UiRect::all(px(1));
                n.border_radius = BorderRadius::all(px(6.0 * s));
            });
        }
    }
    node.with_children(|row| {
        row.spawn((
            Text::new(m.ply.to_string()),
            face,
            TextColor(GOLD),
            TextLayout::no_wrap().with_justify(Justify::Right),
            shadow,
            Node {
                min_width: px(24.0 * s),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
        if let Some(seat) = m.seat.and_then(|seat| art.seats.get(&seat)) {
            emblem(row, seat, ROW_EMBLEM * s, 1.0);
        }
        let text = row
            .spawn((
                Text::new(shows.words.shown(shows.unfolded)),
                f.regular(13.0 * s),
                TextColor(BONE),
                TextLayout {
                    linebreak: LineBreak::WordOrCharacter,
                    ..default()
                },
                shadow,
                Node {
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    min_width: px(0),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .id();
        if m.auto || m.auto_play {
            row.spawn((
                Text::new("auto"),
                f.regular(11.0 * s),
                TextColor(QUIET),
                Pickable::IGNORE,
            ));
        }
        if shows.replays {
            let again = Action::History(HistoryAction::Replay(m.ply));
            small(row, s, &art.replay, "Play", f, Some(again));
        }
        if shows.words.whole.is_some() {
            small(row, s, &art.whole, "…", f, None)
                .insert(Unfolds {
                    key: (false, m.ply),
                    text,
                    words: shows.words.clone(),
                })
                .observe(unfold);
        }
    });
}

/// A plain row's paint: lighter looked at, and under the pointer.
fn row_paint(chosen: bool, hovered: bool) -> Color {
    match (chosen, hovered) {
        (true, _) => Color::srgba(0.24, 0.20, 0.12, 0.96),
        (false, true) => Color::srgba(0.15, 0.15, 0.17, 0.96),
        (false, false) => PLAIN_PLAQUE,
    }
}

/// Each row as it stands: the one looked at is the look's `row_chosen`, one under the pointer
/// lit a little.
#[allow(clippy::type_complexity)]
fn light_rows(
    back: Option<Res<LookBack>>,
    mut rows: Query<(
        &mut BoardRow,
        &Hovered,
        Option<&mut ImageNode>,
        Option<&mut BackgroundColor>,
    )>,
) {
    let target = back.and_then(|b| b.target());
    for (mut row, hovered, image, background) in &mut rows {
        let state = (target == Some(row.ply), hovered.get());
        if row.drawn == Some(state) {
            continue;
        }
        row.drawn = Some(state);
        if let Some(mut image) = image {
            let picture = match (state.0, &row.chosen) {
                (true, Some(chosen)) => Some(chosen.clone()),
                _ => row.row.clone(),
            };
            if let Some(picture) = picture
                && image.image != picture
            {
                image.image = picture;
            }
            image.color = match state {
                (true, _) if row.chosen.is_none() => Color::srgb(1.0, 0.86, 0.6),
                (false, true) => Color::srgb(1.0, 0.97, 0.9),
                (false, false) => Color::srgb(0.9, 0.9, 0.9),
                _ => Color::WHITE,
            };
        } else if let Some(mut background) = background {
            background.0 = row_paint(state.0, state.1);
        }
    }
}

/// Leaving the history's page while an old position shows goes back to the game now.
fn back_to_now(
    on: Res<OnBoard>,
    net: Option<Res<Net>>,
    mut watch: ResMut<WatchStatus>,
    back: Option<ResMut<LookBack>>,
) {
    let (Some(net), Some(mut back)) = (net, back) else {
        return;
    };
    if on.0 && !back.open && back.target().is_some() {
        back.now(&net, &mut watch);
    }
}

/// While the page shows, what the moves did is read, and again for a move since.
fn tell(
    tabs: Res<Tabs>,
    net: Option<Res<Net>>,
    watch: Res<WatchStatus>,
    back: Option<ResMut<LookBack>>,
) {
    let (Some(net), Some(mut back)) = (net, back) else {
        return;
    };
    if tabs.chosen == Tab::History && back.would_tell(&watch) {
        back.tell(&net, &watch);
    }
}

/// What the head shows, to draw it again only when that changes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Head {
    pub spot: Entity,
    /// How many moves since the player's, and whether they are being shown again.
    pub again: Option<(usize, bool)>,
    /// The moves since the player's that *Show again* shows, each its seat and what it did in
    /// the game's words (the last of them, as many as fit).
    pub since: Vec<(u32, String)>,
    /// Of each of those, the number of its move, and all it did where that was cut short.
    pub whole: Vec<(u64, Option<String>)>,
    /// How many of those moves are left out, the earliest.
    pub skipped: usize,
}

fn draw_head(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    fonts: Res<UiFonts>,
    unfolded: Res<Unfolded>,
    spot: Query<(Entity, &HistoryHead)>,
    mut was: Local<Option<Head>>,
) {
    let (Ok((spot, art)), Some(table)) = (spot.single(), &watch.table) else {
        *was = None;
        return;
    };
    if !watch.is_changed() && was.as_ref().is_some_and(|w| w.spot == spot) {
        return;
    }
    let head = head_of(spot, table);
    if was.as_ref() == Some(&head) {
        return;
    }
    let s = art.s;
    let f = &*fonts;
    let any = head.again.is_some() || !head.since.is_empty();
    let mut node = commands.entity(spot);
    node.despawn_related::<Children>();
    if !any {
        *was = Some(head);
        return;
    }
    node.with_children(|p| {
        // What is new to the player in a frame of its own, lit a little.
        p.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(4.0 * s),
                padding: UiRect::axes(px(8.0 * s), px(7.0 * s)),
                border: UiRect::all(px(1.5 * s)),
                border_radius: BorderRadius::all(px(7.0 * s)),
                ..default()
            },
            BackgroundColor(GOLD.with_alpha(0.09)),
            BorderColor::all(GOLD.with_alpha(0.55)),
        ))
        .with_children(|p| new_to_player(p, &head, art, f, &unfolded));
        // Then the line between it and the whole game, and what that is.
        p.spawn(Node {
            height: px(super::UNDER_HEADING * s),
            margin: UiRect::top(px(3.0 * s)),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|d| match &art.divider {
            Some(image) => {
                d.spawn((
                    Node {
                        width: percent(100),
                        height: percent(100),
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
                    BackgroundColor(GOLD.with_alpha(0.4)),
                    Pickable::IGNORE,
                ));
            }
        });
        p.spawn((
            Text::new("ALL THE MOVES"),
            art.face.clone(),
            TextColor(QUIET),
            bevy::text::LetterSpacing::Px(0.6 * s),
            Pickable::IGNORE,
        ));
    });
    *was = Some(head);
}

/// What the head's frame says: *Show again*, and the moves since the player's.
fn new_to_player(
    p: &mut ChildSpawnerCommands,
    head: &Head,
    art: &HistoryHead,
    f: &UiFonts,
    unfolded: &Unfolded,
) {
    let s = art.s;
    if let Some((moves, on)) = head.again {
        p.spawn(Node {
            column_gap: px(8.0 * s),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            let (picture, words, said) = if on {
                (&art.stop, "Stop", "Showing again…".to_string())
            } else {
                let s = if moves == 1 { "" } else { "s" };
                (
                    &art.again,
                    "Show again",
                    format!("{moves} move{s} since yours"),
                )
            };
            press(row, s, picture.clone(), words, f, Some(Action::ShowAgain));
            row.spawn((
                Text::new(said),
                f.regular(13.0 * s),
                TextColor(BONE),
                TextShadow {
                    offset: Vec2::splat(1.0 * s),
                    color: INK,
                },
                Pickable::IGNORE,
            ));
        });
    }
    if !head.since.is_empty() {
        let title = since_title(head.since.len(), head.skipped);
        p.spawn((
            Text::new(title),
            art.face.clone(),
            TextColor(GOLD),
            bevy::text::LetterSpacing::Px(0.6 * s),
            TextShadow {
                offset: Vec2::splat(1.2 * s),
                color: INK,
            },
            Pickable::IGNORE,
        ));
        for ((seat, said), (ply, whole)) in head.since.iter().zip(&head.whole) {
            let words = Words {
                short: said.clone(),
                whole: whole.clone(),
            };
            p.spawn(Node {
                column_gap: px(6.0 * s),
                align_items: AlignItems::Start,
                ..default()
            })
            .with_children(|row| {
                if let Some(seat) = art.seats.get(seat) {
                    emblem(row, seat, 14.0 * s, 1.0);
                }
                let text = row
                    .spawn((
                        Text::new(words.shown(unfolded.has(true, *ply))),
                        f.regular(12.0 * s),
                        TextColor(BONE),
                        TextLayout {
                            linebreak: LineBreak::WordOrCharacter,
                            ..default()
                        },
                        // The rest of the line, whatever the words measure: else they may be
                        // laid out a letter wide.
                        Node {
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            flex_basis: px(0),
                            min_width: px(0),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .id();
                if words.whole.is_some() {
                    small(row, s, &art.whole, "…", f, None)
                        .insert(Unfolds {
                            key: (true, *ply),
                            text,
                            words,
                        })
                        .observe(unfold);
                }
            });
        }
    }
}

/// What the head of the page shows of `table`: the moves the others played since the player's
/// turn (`Table::since`), counted for *Show again* and, on the player's turn, told: the same
/// moves, so the two never disagree. At a table where *Show again* counts none (of two seats, or
/// of several of this client's), the other seats' moves since this one's turn are told all the
/// same (`moves::since`), with no count to disagree with.
pub(super) fn head_of(spot: Entity, table: &Table) -> Head {
    let since = table.since();
    let moves = since.list.len();
    let looking = table.again.as_ref().is_some_and(|a| a.look);
    let again = (moves > 0 && !looking).then(|| (moves, table.again.is_some()));
    let told: Vec<(u32, u64, Words)> = match (&table.moves, table.yours()) {
        (Some(records), Some(me)) if table.to_play() => {
            let list = if moves > 0 {
                since.list
            } else {
                crate::moves::since(records, &[me.seat]).list
            };
            list.iter()
                .map(|m| {
                    (
                        m.seat,
                        records.get(m.index).map_or(0, |r| r.ply),
                        since_words(&table.state.state.ext, records, m.index),
                    )
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let skipped = told.len().saturating_sub(SINCE_MOST);
    let (since, whole) = told
        .into_iter()
        .skip(skipped)
        .map(|(seat, ply, words)| ((seat, words.short), (ply, words.whole)))
        .unzip();
    Head {
        spot,
        again,
        since,
        whole,
        skipped,
    }
}

/// What a move of *Since your move* says: what it did in the game's words, as the position's
/// log keeps them, else its notation, as its row would (`row_words`).
fn since_words(ext: &serde_json::Value, moves: &[MoveRecord], index: usize) -> Words {
    let told = crate::moves::told_by(ext, moves, index);
    match moves.get(index) {
        Some(m) if told.is_empty() => told_words(&[&m.words()], SINCE_LONGEST),
        _ => {
            let told: Vec<&str> = told.iter().map(String::as_str).collect();
            told_words(&told, SINCE_LONGEST)
        }
    }
}

/// The heading of *Since your move*: how many of the moves since the player's it tells, of how
/// many, where it leaves some out.
pub(super) fn since_title(told: usize, skipped: usize) -> String {
    if skipped == 0 {
        "SINCE YOUR MOVE".to_string()
    } else {
        format!("SINCE YOUR MOVE (THE LAST {told} OF {})", told + skipped)
    }
}

/// The steps at the foot: the start, a move back, which move shows, a move on, the game now.
fn draw_steps(
    mut commands: Commands,
    steps: Option<Res<Steps>>,
    fonts: Res<UiFonts>,
    spot: Query<(Entity, &StepsSpot)>,
    mut was: Local<Option<(Entity, Steps)>>,
) {
    let (Ok((spot, art)), Some(steps)) = (spot.single(), steps) else {
        *was = None;
        return;
    };
    if was
        .as_ref()
        .is_some_and(|(e, w)| *e == spot && *w == *steps)
    {
        return;
    }
    *was = Some((spot, steps.clone()));
    let s = art.s;
    let f = &*fonts;
    let at = steps.target().unwrap_or(steps.total());
    let looking = steps.target().is_some();
    let words = steps_words(&steps);
    let mut node = commands.entity(spot);
    node.despawn_related::<Children>();
    node.with_children(|row| {
        let step = |row: &mut ChildSpawnerCommands,
                    i: usize,
                    words: &str,
                    action: HistoryAction,
                    may: bool| {
            let mut button = press(
                row,
                s,
                art.pictures[i].clone(),
                words,
                f,
                Some(Action::History(action)),
            );
            if !may {
                button.insert(InteractionDisabled);
            }
        };
        let any = steps.total() > 0;
        step(row, 0, "|<", HistoryAction::Look(0), any && at > 0);
        step(row, 1, "<", HistoryAction::Step(-1), any && at > 0);
        row.spawn((
            Text::new(words),
            art.face.clone(),
            TextColor(if steps.problem().is_some() {
                colors::WARN
            } else {
                GOLD
            }),
            TextLayout::no_wrap().with_justify(Justify::Center),
            bevy::text::LetterSpacing::Px(0.6 * s),
            TextShadow {
                offset: Vec2::splat(1.2 * s),
                color: INK,
            },
            Node {
                flex_grow: 1.0,
                min_width: px(0),
                ..default()
            },
            Pickable::IGNORE,
        ));
        step(row, 2, ">", HistoryAction::Step(1), looking);
        step(row, 3, ">|", HistoryAction::Now, looking);
    });
}

/// What the steps say: which move shows, or how many there are.
pub fn steps_words(steps: &Steps) -> String {
    if let Some(problem) = steps.problem() {
        return problem.to_string();
    }
    match (steps.target(), steps.at()) {
        (Some(target), at) if Some(target) != at => format!("READING MOVE {target}…"),
        (Some(0), _) => "THE START".to_string(),
        (Some(n), _) => format!("MOVE {n} OF {}", steps.total()),
        (None, _) => match steps.total() {
            0 => "NO MOVES YET".to_string(),
            1 => "1 MOVE".to_string(),
            n => format!("{n} MOVES"),
        },
    }
}
