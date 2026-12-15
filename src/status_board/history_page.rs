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

use std::collections::HashMap;

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LineBreak;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::Button;

use super::chat_page::{Seat, emblem, press};
use super::{
    INK, Making, OnBoard, PAGE_PAD, PLAIN_EDGE, PLAIN_PLAQUE, PageOf, QUIET, Tab, Tabs, tabs,
};
use crate::appearance::Face;
use crate::browser::{Action, colors};
use crate::chat::{self, cut};
use crate::fonts::UiFonts;
use crate::history::{HistoryAction, RowList, Steps};
use crate::moves::MoveRecord;
use crate::net::{LookBack, Net, WatchStatus};
use crate::panel_art::{BONE, GOLD, sliced};
use crate::table::Table;

/// A row at scale 1: how tall at least, and its emblem.
pub const ROW: f32 = 30.0;
pub const ROW_EMBLEM: f32 = 18.0;
/// The longest a row's words are, and a line of *Since your move*; the most moves told there:
/// each of the others' at a table of up to seven where each played once, which leaves the list
/// under it room for its rows at a window 720 pixels tall.
const ROW_LONGEST: usize = 160;
const SINCE_LONGEST: usize = 110;
pub(super) const SINCE_MOST: usize = 6;

pub(super) fn add_systems(app: &mut App) {
    app.add_systems(
        Update,
        (back_to_now, tell, draw_head, draw_steps, light_rows)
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
    };
    let head = HistoryHead {
        s,
        face: m.face(12.0),
        again: m.picture(&look.again),
        stop: m.picture(&look.stop),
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
pub(crate) fn row_words(m: &MoveRecord, told: &[&str]) -> String {
    if told.is_empty() {
        chat::clean(&m.words(), ROW_LONGEST)
    } else {
        cut(&told.join(" "), ROW_LONGEST)
    }
}

/// A move's row on the board: its number, its seat's emblem and what it did, on the look's
/// row (`row_chosen` while it is looked at); a click on it shows the position after it.
pub(crate) fn row(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    m: &MoveRecord,
    art: &RowArt,
    chosen: bool,
    words: &str,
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
        row.spawn((
            Text::new(words),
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
        ));
        if m.auto || m.auto_play {
            row.spawn((
                Text::new("auto"),
                f.regular(11.0 * s),
                TextColor(QUIET),
                Pickable::IGNORE,
            ));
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
    /// How many of those moves are left out, the earliest.
    pub skipped: usize,
}

fn draw_head(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    fonts: Res<UiFonts>,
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
    let mut node = commands.entity(spot);
    node.despawn_related::<Children>();
    node.with_children(|p| {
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
            for (seat, said) in &head.since {
                p.spawn(Node {
                    column_gap: px(6.0 * s),
                    align_items: AlignItems::Start,
                    ..default()
                })
                .with_children(|row| {
                    if let Some(seat) = art.seats.get(seat) {
                        emblem(row, seat, 14.0 * s, 1.0);
                    }
                    row.spawn((
                        Text::new(said.clone()),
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
                    ));
                });
            }
        }
    });
    *was = Some(head);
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
    let told: Vec<(u32, String)> = match (&table.moves, table.yours()) {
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
                        since_words(&table.state.state.ext, records, m.index),
                    )
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let skipped = told.len().saturating_sub(SINCE_MOST);
    Head {
        spot,
        again,
        since: told.into_iter().skip(skipped).collect(),
        skipped,
    }
}

/// What a move of *Since your move* says: what it did in the game's words, as the position's
/// log keeps them, else its notation, as its row would (`row_words`).
fn since_words(ext: &serde_json::Value, moves: &[MoveRecord], index: usize) -> String {
    let told = crate::moves::told_by(ext, moves, index);
    match moves.get(index) {
        Some(m) if told.is_empty() => chat::clean(&m.words(), SINCE_LONGEST),
        _ => cut(&told.join(" "), SINCE_LONGEST),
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
