//! The moves of the game being watched, in the column on the right (`side.rs`), and the steps
//! through them on the game's panel. A move chosen is shown as the position after it
//! (`net::past`), which says plainly that it is not the game now. For a game with a status
//! board, the list and the steps are the board's history tab instead
//! (`status_board::history_page`), and the panel and the steps here stay closed: the list is
//! the same, its rows drawn in the board's art.
//!
//! The list is the server's (`GET …/moves`), grown from the events (`Table::moves`): each entry
//! its number, its seat's dots and label, and the server's notation. Only some rows are drawn
//! ([`window`]), and an arriving move adds one. Under the list, what the move looked at did, in
//! the game's own words, where it narrates. **All of it is a server's words**: through
//! `chat::clean`, as plain text.

use std::ops::Range;

use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::LineBreak;
use bevy::ui_widgets::{Activate, Button, ScrollArea};

use crate::appearance::Appearances;
use crate::browser::{Action, Chosen, button, buttons, chip, colors, line, seat_dots};
use crate::chat::{self, Following, clean, keys_free};
use crate::escape_menu::EscapeMenu;
use crate::fonts::UiFonts;
use crate::moves::MoveRecord;
use crate::net::past::{LookBack, listed};
use crate::net::{AgainRun, Net, Paced, WatchStatus};
use crate::side::{self, OnFace, SideColumn};
use crate::status_board::history_page::{self, RowArt};
use crate::status_board::{Collapsed, OnBoard, on_board};
use crate::table::Table;
use crate::vr_panels::InHeadset;

/// Opens and closes the list.
const KEY: KeyCode = KeyCode::KeyH;

/// The rows drawn at most, and how many the window moves by.
const ROWS: usize = 200;
const BLOCK: usize = 100;

/// The longest notation or told line shown, in characters, and the most told lines.
const WORDS_MAX: usize = 200;
const TOLD_MAX: usize = 20;

pub struct HistoryPlugin {
    /// Open the list, at the position after this many moves, of the first game opened
    /// (`--at-ply`).
    pub at: Option<u64>,
}

impl Plugin for HistoryPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(AtStart(self.at))
            .init_resource::<Steps>()
            .init_resource::<Page>()
            .add_systems(Startup, spawn_panel)
            .add_observer(on_history_action)
            .add_systems(
                Update,
                (
                    (open_at_start, keys, tell_steps, show_panel),
                    draw_steps_there.run_if(resource_changed::<Steps>.or_eager(bare_steps)),
                    draw_rows.run_if(
                        resource_changed::<LookBack>
                            .or_eager(resource_changed::<WatchStatus>)
                            .or_eager(resource_changed::<Page>)
                            .or_eager(bare_list),
                    ),
                    show_row,
                )
                    .chain()
                    .after(crate::side::one_at_a_time),
            );
    }
}

#[derive(Resource)]
struct AtStart(Option<u64>);

/// The block of rows paged to; none at the latest.
#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct Page(pub(crate) Option<usize>);

/// The rows drawn of `len`, from the block paged to: the latest with none, which is every row of
/// a short list.
fn window(len: usize, page: Option<usize>) -> Range<usize> {
    let latest = (len / BLOCK).saturating_sub(1) * BLOCK;
    let first = page.map_or(latest, |block| (block * BLOCK).min(latest));
    first..(first + ROWS).min(len)
}

/// The block to page to so that row `row` is drawn; none where the latest draw it.
fn page_of(len: usize, row: usize) -> Option<usize> {
    (!window(len, None).contains(&row)).then_some(row / BLOCK)
}

/// What a button of the history does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryAction {
    Toggle,
    /// Show the position after this many moves.
    Look(u64),
    /// A step back or forward.
    Step(i64),
    /// The game as it stands.
    Now,
    /// Show this move alone again, as it was played.
    Replay(u64),
    /// The rows before or after those drawn.
    Page(i64),
}

/// What the game's panel says of the history, drawn again only when this changes.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Steps {
    /// There is a game whose moves can be looked at.
    shown: bool,
    open: bool,
    /// The move looked at, and the one to be, if its position is still being read.
    at: Option<u64>,
    target: Option<u64>,
    total: u64,
    problem: Option<String>,
    /// The status board shows them, in its history's tab: the game's panel does not.
    on_board: bool,
}

impl Steps {
    /// Whether the list is there, over the game's panel where both are on one face.
    pub fn covers(&self) -> bool {
        self.shown && self.open && !self.on_board
    }

    /// The move shown.
    pub fn at(&self) -> Option<u64> {
        self.at
    }

    /// The move to be shown, or shown; none while the game is.
    pub fn target(&self) -> Option<u64> {
        self.target
    }

    /// How many moves have been played.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Why the last position could not be read.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

/// The line that says an old position is shown, and the steps.
pub fn draw_steps(p: &mut ChildSpawnerCommands, f: &UiFonts, steps: &Steps) {
    if steps.on_board {
        return;
    }
    if let Some(at) = steps.at {
        let which = match at {
            0 => "The start".to_string(),
            n => format!("Move {n} of {}", steps.total),
        };
        p.spawn(line(
            f.semibold(15.0),
            colors::WARN,
            &format!("{which}  ·  not the game now"),
        ));
    }
    if let Some(target) = steps.target.filter(|t| Some(*t) != steps.at) {
        p.spawn(line(
            f.regular(13.0),
            colors::MUTED,
            &format!("Reading move {target}…"),
        ));
    }
    if let Some(problem) = &steps.problem {
        p.spawn(line(f.regular(13.0), colors::WARN, problem));
    }
    if steps.shown && steps.total > 0 && (steps.open || steps.target.is_some()) {
        let at = steps.target.unwrap_or(steps.total);
        p.spawn(buttons()).with_children(|row| {
            if at > 0 {
                row.spawn(button(
                    f,
                    "Earlier",
                    Action::History(HistoryAction::Step(-1)),
                ));
            }
            if steps.target.is_some() {
                row.spawn(button(f, "Later", Action::History(HistoryAction::Step(1))));
                row.spawn(button(f, "Now", Action::History(HistoryAction::Now)));
            }
        });
    }
}

/// The history's button, on the game's panel, with its key but on a slate in the hand.
pub fn draw_button(p: &mut ChildSpawnerCommands, f: &UiFonts, steps: &Steps, on_slate: bool) {
    if steps.shown && !steps.on_board {
        p.spawn(buttons()).with_children(|row| {
            let toggle = Action::History(HistoryAction::Toggle);
            let name = if on_slate { "History" } else { "History (H)" };
            row.spawn(chip(f, name, toggle, steps.open));
        });
    }
}

fn tell_steps(
    watch: Res<WatchStatus>,
    back: Res<LookBack>,
    on: Option<Res<OnBoard>>,
    mut steps: ResMut<Steps>,
) {
    let table = watch.table.as_ref();
    steps.set_if_neq(Steps {
        shown: table.is_some_and(|t| t.live().status != "waiting"),
        open: back.open,
        at: table.and_then(Table::looked_at),
        target: back.target(),
        total: table.map_or(0, |t| t.live().move_seq),
        problem: back.problem.as_ref().map(|p| p.message()),
        on_board: on_board(on.as_deref()),
    });
}

/// What going through the history changes.
type Going<'w> = (
    Res<'w, Net>,
    ResMut<'w, WatchStatus>,
    ResMut<'w, LookBack>,
    Option<ResMut<'w, AgainRun>>,
    Option<ResMut<'w, Paced>>,
);

fn act(action: HistoryAction, going: &mut Going, page: &mut Page) {
    let (net, watch, back, run, paced) = going;
    let playing = |w: &WatchStatus| {
        w.table
            .as_ref()
            .is_some_and(|t| t.live().status != "waiting")
    };
    if !playing(watch) {
        return;
    }
    let with = (run.as_deref_mut(), paced.as_deref_mut());
    match action {
        HistoryAction::Toggle => {
            page.0 = None;
            let open = !back.open;
            back.show(net, watch, open);
            return;
        }
        HistoryAction::Page(by) => {
            let first = window(listed(watch).len(), page.0).start / BLOCK;
            let len = listed(watch).len();
            let to = first.saturating_add_signed(by as isize);
            page.0 = (window(len, Some(to)) != window(len, None)).then_some(to);
            return;
        }
        HistoryAction::Look(ply) => back.go(ply, net, watch, with),
        HistoryAction::Step(by) => back.step(by, net, watch, with),
        HistoryAction::Now => back.now(net, watch),
        HistoryAction::Replay(ply) => {
            // From the game as it stands, which is there again after it.
            if back.target().is_some() {
                back.now(net, watch);
            }
            let (Some(run), paced) = with else {
                return;
            };
            run.replay(ply, net, watch, paced);
            return;
        }
    }
    // The row of the move looked at is drawn.
    let len = listed(watch).len();
    let row = back.target().map_or(len, |t| t as usize).saturating_sub(1);
    if !window(len, page.0).contains(&row) {
        page.0 = page_of(len, row);
    }
}

fn on_history_action(
    activate: On<Activate>,
    actions: Query<&Action>,
    mut going: Going,
    mut page: ResMut<Page>,
) {
    if let Ok(Action::History(action)) = actions.get(activate.entity) {
        act(*action, &mut going, &mut page);
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    menu: Option<Res<EscapeMenu>>,
    headset: Option<Res<InHeadset>>,
    collapsed: Option<ResMut<Collapsed>>,
    mut going: Going,
    mut page: ResMut<Page>,
) {
    let action = if keys.just_pressed(KEY) {
        if headset.is_some_and(|h| h.0) {
            return;
        }
        // Open on a panel put away, they come back with it.
        if let Some(mut collapsed) = collapsed.filter(|c| c.away() && going.2.open) {
            if keys_free(&keys, &focus, menu.as_deref()) {
                collapsed.bring_back();
            }
            return;
        }
        HistoryAction::Toggle
    } else if !going.2.open && going.2.target().is_none() {
        return;
    } else if keys.just_pressed(KeyCode::PageUp) {
        HistoryAction::Step(-1)
    } else if keys.just_pressed(KeyCode::PageDown) {
        HistoryAction::Step(1)
    } else if keys.just_pressed(KeyCode::End) {
        HistoryAction::Now
    } else {
        return;
    };
    if keys_free(&keys, &focus, menu.as_deref()) {
        act(action, &mut going, &mut page);
    }
}

fn open_at_start(mut at: ResMut<AtStart>, mut going: Going, mut page: ResMut<Page>) {
    let Some(ply) = at.0 else {
        return;
    };
    let read = going.1.table.as_ref().map(|t| t.moves.is_some());
    match read {
        Some(false) if !going.2.open => act(HistoryAction::Toggle, &mut going, &mut page),
        Some(true) => {
            at.0 = None;
            if !going.2.open {
                act(HistoryAction::Toggle, &mut going, &mut page);
            }
            act(HistoryAction::Look(ply), &mut going, &mut page);
        }
        _ => {}
    }
}

#[derive(Component)]
struct HistoryPanel;

/// Where the rows are: the panel's list, or the status board's.
#[derive(Component)]
pub(crate) struct RowList;

/// A list with no rows drawn yet: the board's, built again.
fn bare_list(lists: Query<Option<&Children>, With<RowList>>) -> bool {
    lists.iter().any(|c| c.is_none_or(|c| c.is_empty()))
}

/// What the move looked at did.
#[derive(Component)]
struct Told;

/// A row of the list: the number of its move.
#[derive(Component)]
pub(crate) struct Row(pub(crate) u64);

/// Where the steps are on the panel itself, on a face where it covers the game's panel, which has them otherwise.
#[derive(Component)]
struct StepsThere;

fn bare_steps(added: Query<(), Added<StepsThere>>) -> bool {
    !added.is_empty()
}

fn draw_steps_there(
    mut commands: Commands,
    steps: Res<Steps>,
    fonts: Res<UiFonts>,
    there: Query<Entity, With<StepsThere>>,
) {
    for there in &there {
        let f = &side::written(&fonts, true);
        commands
            .entity(there)
            .despawn_related::<Children>()
            .with_children(|p| draw_steps(p, f, &steps));
    }
}

/// How tall the panel is in the window, where there is room.
const TALL: f32 = 480.0;

fn spawn_panel(mut commands: Commands, column: Single<Entity, With<SideColumn>>) {
    commands.entity(*column).with_child((
        HistoryPanel,
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            height: px(TALL),
            // The room the panel above leaves it.
            min_height: px(0),
            flex_shrink: 1.0,
            padding: UiRect::all(px(12)),
            row_gap: px(6),
            border_radius: BorderRadius::all(px(10)),
            ..default()
        },
        BackgroundColor(colors::PANEL),
    ));
}

/// Shows the panel, with an empty list, or takes it down. A game with a status board has none:
/// its moves are the board's.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show_panel(
    mut commands: Commands,
    back: Res<LookBack>,
    watch: Res<WatchStatus>,
    (headset, face): (Option<Res<InHeadset>>, Option<Res<OnFace>>),
    on: Option<Res<OnBoard>>,
    fonts: Res<UiFonts>,
    panel: Single<(Entity, &mut Node, Option<&Children>), With<HistoryPanel>>,
    mut page: ResMut<Page>,
    mut was_on_face: Local<bool>,
) {
    let (panel, mut node, children) = panel.into_inner();
    let shown = back.open
        && watch.table.is_some()
        && side::is_seen(headset.as_deref(), face.as_deref())
        && !on_board(on.as_deref());
    let on_face = face.is_some_and(|f| f.0.is_some());
    let moved = std::mem::replace(&mut *was_on_face, on_face) != on_face;
    let standing = children.is_some_and(|c| !c.is_empty());
    if shown == standing && !(moved && standing) {
        return;
    }
    node.display = if shown { Display::Flex } else { Display::None };
    side::fill_face(&mut node, on_face, TALL);
    let mut panel = commands.entity(panel);
    panel.despawn_related::<Children>();
    if !shown {
        return;
    }
    // The list is drawn anew.
    page.set_changed();
    let f = &side::written(&fonts, on_face);
    panel.with_children(|p| {
        p.spawn(line(f.semibold(15.0), colors::TEXT, "Moves"));
        p.spawn((RowList, chat::list()));
        p.spawn((
            Told,
            ScrollArea,
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                max_height: px(140),
                overflow: Overflow::scroll_y(),
                row_gap: px(2),
                ..default()
            },
        ));
        if on_face {
            p.spawn((
                StepsThere,
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            p.spawn(buttons()).with_children(|row| {
                let toggle = Action::History(HistoryAction::Toggle);
                row.spawn(button(f, side::BACK_TO_GAME, toggle));
            });
        }
    });
}

/// A row: the move's number, its seat's dots and label, and what it was.
fn draw_row(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    table: &Table,
    m: &MoveRecord,
    appearances: &Appearances,
    chosen: bool,
) {
    let wrapped = TextLayout {
        linebreak: LineBreak::WordOrCharacter,
        ..default()
    };
    p.spawn((
        Row(m.ply),
        Button,
        Action::History(HistoryAction::Look(m.ply)),
        Chosen(chosen),
        Hovered::default(),
        Node {
            flex_shrink: 0.0,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(6),
            padding: UiRect::axes(px(8), px(3)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(row_paint(chosen)),
    ))
    .with_children(|row| {
        row.spawn(line(f.regular(12.0), colors::MUTED, &format!("{}.", m.ply)));
        if let Some(seat) = m.seat {
            let dots = table
                .info
                .seats
                .iter()
                .find(|s| s.seat == seat)
                .map(|s| appearances.seat_paints(&table.info.id, s))
                .unwrap_or_default();
            if !dots.is_empty() {
                row.spawn(seat_dots(dots, 10.0));
            }
            row.spawn(line(
                f.regular(12.0),
                colors::MUTED,
                &table.seat_label(seat),
            ));
        }
        let words = clean(&m.words(), WORDS_MAX);
        row.spawn((line(f.regular(14.0), colors::TEXT, &words), wrapped));
        if m.auto || m.auto_play {
            row.spawn(line(f.regular(12.0), colors::MUTED, "auto"));
        }
    });
}

fn row_paint(chosen: bool) -> Color {
    if chosen {
        colors::CHOSEN
    } else {
        colors::BUTTON
    }
}

/// How far to scroll, scrolled to `at`, for a row that runs from `top` to `bottom` in a list
/// `height` high to be seen whole.
fn scrolled_to(at: f32, (top, bottom): (f32, f32), height: f32) -> f32 {
    if top < at {
        top
    } else if bottom > at + height {
        bottom - height
    } else {
        at
    }
}

type ScrolledList = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static mut ScrollPosition,
    &'static mut Following,
);

/// Scrolls the list to the move looked at, once, when that changes and its row is laid out.
fn show_row(
    back: Res<LookBack>,
    rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>,
    list: Single<ScrolledList, With<RowList>>,
    mut shown: Local<Option<u64>>,
) {
    let target = back.target();
    if *shown == target {
        return;
    }
    let (node, place, mut scroll, mut following) = list.into_inner();
    let Some(ply) = target else {
        *shown = None;
        following.take_up();
        return;
    };
    // The start has no row of its own.
    let Some((_, row, at)) = rows.iter().find(|(r, ..)| r.0 == ply.max(1)) else {
        return;
    };
    if row.size().y <= 0.0 || node.size().y <= 0.0 {
        return;
    }
    *shown = target;
    let middle = at.translation.y - place.translation.y + node.size().y / 2.0;
    let scale = node.inverse_scale_factor;
    let half = row.size().y / 2.0;
    let edges = (
        (middle - half) * scale + scroll.y,
        (middle + half) * scale + scroll.y,
    );
    let to = scrolled_to(scroll.y, edges, node.size().y * scale);
    // Also where it is seen already: a list still growing would go to its end.
    following.let_go();
    if to != scroll.y {
        scroll.y = to;
    }
}

/// What the list was last drawn as, so that an arriving move only adds a row.
#[derive(Debug, Default, PartialEq)]
struct Drawn {
    list: Option<Entity>,
    rows: Range<usize>,
    /// The list held moves, and the last row as it read: more of its move may arrive.
    last: Option<MoveRecord>,
    told: Option<(u64, usize)>,
    /// How far what the moves did was read, which the board's rows say.
    told_to: Option<u64>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn draw_rows(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    back: Res<LookBack>,
    page: Res<Page>,
    appearances: Res<Appearances>,
    (fonts, face): (Res<UiFonts>, Option<Res<OnFace>>),
    list: Query<(Entity, Option<&RowArt>), With<RowList>>,
    told: Query<Entity, With<Told>>,
    unfolded: Option<Res<history_page::Unfolded>>,
    mut rows: Query<(&Row, &mut Chosen, &mut BackgroundColor)>,
    mut drawn: Local<Drawn>,
) {
    let (Ok((list, art)), Some(table)) = (list.single(), &watch.table) else {
        return;
    };
    let on_face = art.is_none() && face.is_some_and(|f| f.0.is_some());
    let f = &side::written(&fonts, on_face);
    let moves = listed(&watch);
    let shown = window(moves.len(), page.0);
    let target = back.target();
    for (row, mut chosen, mut paint) in &mut rows {
        let now = target == Some(row.0);
        if chosen.0 != now {
            chosen.0 = now;
            paint.0 = row_paint(now);
        }
    }
    // It goes on from what was drawn: the rows drawn are still of the moves they were (and on
    // the board, say what they did as far as it was read).
    let told_to = art.and(back.told_to());
    let goes_on = drawn.list == Some(list)
        && !drawn.rows.is_empty()
        && drawn.rows.start == shown.start
        && drawn.rows.end <= shown.end
        && shown.end == moves.len()
        && drawn.last.as_ref() == moves.get(drawn.rows.end - 1)
        && drawn.told_to == told_to;
    if !(goes_on && drawn.rows.end == shown.end) {
        let mut list_of = commands.entity(list);
        let new = if goes_on {
            &moves[drawn.rows.end..shown.end]
        } else {
            list_of.despawn_related::<Children>();
            &moves[shown.clone()]
        };
        list_of.with_children(|p| {
            if !goes_on && shown.start > 0 {
                let earlier = Action::History(HistoryAction::Page(-1));
                p.spawn(button(f, "Earlier moves", earlier));
            }
            for m in new {
                let chosen = target == Some(m.ply);
                match art {
                    Some(art) => {
                        let told: Vec<&str> = back.told(m.ply).collect();
                        let shows = history_page::RowShows {
                            words: history_page::row_words(m, &told),
                            unfolded: unfolded.as_ref().is_some_and(|u| u.has(false, m.ply)),
                            replays: history_page::replays(m, appearances.for_game(&table.info.id)),
                        };
                        history_page::row(p, f, m, art, chosen, &shows);
                    }
                    None => draw_row(p, f, table, m, &appearances, chosen),
                }
            }
            if shown.end < moves.len() {
                let later = Action::History(HistoryAction::Page(1));
                p.spawn(button(f, "Later moves", later));
            }
            if moves.is_empty() {
                let words = match (&back.list_problem, &table.moves) {
                    (Some(problem), _) => problem.message(),
                    (None, None) if table.test_room() => "No game is being played here.".into(),
                    (None, None) => "Reading the moves…".into(),
                    (None, Some(_)) => "No moves yet.".into(),
                };
                // On the board, as large as what else is on it.
                let size = 13.0 * art.map_or(1.0, |a| a.s);
                p.spawn(line(f.regular(size), colors::MUTED, &words));
            }
        });
        drawn.list = Some(list);
        drawn.rows = shown.clone();
        drawn.last = shown.clone().last().and_then(|i| moves.get(i)).cloned();
        drawn.told = drawn.told.filter(|_| goes_on);
        drawn.told_to = told_to;
    }
    // The board's rows say what their moves did: it has no list of it under them.
    let Ok(told) = told.single() else {
        return;
    };
    let words: Vec<String> = target
        .iter()
        .flat_map(|ply| back.told(*ply))
        .map(|l| clean(l, WORDS_MAX))
        .take(TOLD_MAX)
        .collect();
    let telling = target.map(|ply| (ply, words.len()));
    if drawn.told != telling {
        drawn.told = telling;
        let mut told = commands.entity(told);
        told.despawn_related::<Children>();
        told.with_children(|p| {
            for l in &words {
                p.spawn((
                    line(f.regular(13.0), colors::TEXT, l),
                    TextLayout {
                        linebreak: LineBreak::WordOrCharacter,
                        ..default()
                    },
                    Node {
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Request;
    use crate::net::session::Opened;
    use serde_json::json;
    use std::sync::mpsc::Receiver;

    #[test]
    fn the_latest_rows_are_drawn_or_those_paged_to() {
        assert_eq!(window(0, None), 0..0);
        assert_eq!(window(150, None), 0..150);
        assert_eq!(window(199, None), 0..199);
        assert_eq!(window(200, None), 100..200);
        assert_eq!(window(555, None), 400..555);
        assert_eq!(window(555, Some(1)), 100..300);
        assert_eq!(window(555, Some(9)), 400..555);
        assert!((0..2000).all(|n| window(n, None).len() <= ROWS));
        assert_eq!(page_of(555, 250), Some(2));
        assert_eq!(page_of(555, 450), None);
    }

    #[test]
    fn the_list_scrolls_no_further_than_to_the_row() {
        assert_eq!(scrolled_to(100.0, (120.0, 140.0), 50.0), 100.0);
        assert_eq!(scrolled_to(100.0, (40.0, 60.0), 50.0), 40.0);
        assert_eq!(scrolled_to(100.0, (200.0, 220.0), 50.0), 170.0);
    }

    fn listed() -> Vec<MoveRecord> {
        MoveRecord::list(&json!([
            {"seq": 1, "ply": 1, "seat": 1, "from": "a1", "to": "a2", "notation": "a1-a2"},
            {"seq": 2, "ply": 2, "seat": 2, "to": "c\u{202e}3", "notation": "x@c\u{202e}3; y@d4",
             "auto": true, "selections": [
                {"seq": 2, "to": "c3", "notation": "x@c\u{202e}3"},
                {"seq": 3, "to": "d4", "notation": "y@d4"}]},
            {"seq": 3, "ply": 3, "seat": 1, "from": "a2", "to": "a3"}
        ]))
    }

    fn app() -> (App, Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut watch = WatchStatus::default();
        watch.start_for_test();
        let mut table = Table::new(Opened {
            room_code: "AB12CD".into(),
            info: serde_json::from_value(json!({
                "id": "pebbles", "name": "Pebbles",
                "seats": [{"seat": 1, "color": "white", "label": "White"},
                          {"seat": 2, "color": "black", "label": "Black"}],
                "board": {"kind": "square", "width": 3, "height": 3}
            }))
            .unwrap(),
            game: serde_json::from_value(json!({
                "room_code": "AB12CD", "game_def_id": "pebbles", "status": "active",
                "seats": [{"seat": 1, "color": "white", "name": "Ana", "yours": true},
                          {"seat": 2, "color": "black", "name": "Bo"}]
            }))
            .unwrap(),
            state: serde_json::from_value(json!({
                "status": "active", "impulse_seat": 2, "move_seq": 3, "state": {"cells": {}}
            }))
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        table.set_moves(listed());
        watch.table = Some(table);
        let mut app = App::new();
        app.insert_resource(net)
            .insert_resource(watch)
            .insert_resource(UiFonts::for_test())
            .init_resource::<LookBack>()
            .init_resource::<Appearances>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InputFocus>()
            .init_resource::<EscapeMenu>()
            .init_resource::<crate::friends::Friends>()
            .init_resource::<chat::GameChat>()
            .add_plugins(MinimalPlugins)
            .add_plugins((crate::side::SidePlugin, HistoryPlugin { at: None }));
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

    /// The rows, in order: each one's entity and its words.
    fn rows(app: &mut App) -> Vec<(Entity, Vec<String>)> {
        let world = app.world_mut();
        let Ok(list) = world
            .query_filtered::<&Children, With<RowList>>()
            .single(world)
        else {
            return Vec::new();
        };
        let list: Vec<Entity> = list.to_vec();
        list.into_iter()
            .filter(|e| world.get::<Row>(*e).is_some())
            .map(|e| {
                let parts = world.get::<Children>(e).unwrap().to_vec();
                let words = parts
                    .into_iter()
                    .filter_map(|p| world.get::<Text>(p).map(|t| t.0.clone()))
                    .collect();
                (e, words)
            })
            .collect()
    }

    #[test]
    fn the_list_says_each_move_in_the_servers_notation_and_an_event_adds_a_row() {
        let (mut app, _requests) = app();
        assert!(rows(&mut app).is_empty(), "closed at first");
        press(&mut app, KeyCode::KeyH);
        let before = rows(&mut app);
        let words: Vec<&[String]> = before.iter().map(|(_, w)| &w[..]).collect();
        assert_eq!(words[0], ["1.", "White", "a1-a2"]);
        assert_eq!(words[1], ["2.", "Black", "x@c3; y@d4", "auto"]);
        assert_eq!(words[2], ["3.", "White", "a2-a3"]);
        let event = crate::net::api::Event::parse(
            r#"{"type":"move","data":{"seq":4,"status":"active","ply":4,"move_seq":4,"seat":2,
                "to":"b2","notation":"z@b2","impulse_seat":1,"state":{"cells":{}}}}"#,
        )
        .unwrap();
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .apply(&event);
        app.update();
        let after = rows(&mut app);
        assert_eq!(after[3].1, ["4.", "Black", "z@b2"]);
        assert!(
            before.iter().zip(&after).all(|(a, b)| a.0 == b.0),
            "the rows there stay"
        );
        press(&mut app, KeyCode::KeyH);
        assert!(rows(&mut app).is_empty());
    }

    #[test]
    fn the_keys_step_only_with_the_history_open_and_nothing_typed_into() {
        let (mut app, requests) = app();
        let target = |app: &App| app.world().resource::<LookBack>().target();
        press(&mut app, KeyCode::PageUp);
        assert_eq!(target(&app), None, "closed");
        let field = app.world_mut().spawn_empty().id();
        app.insert_resource(InputFocus::from_entity(field));
        press(&mut app, KeyCode::KeyH);
        assert!(!app.world().resource::<LookBack>().open, "typed");
        app.insert_resource(InputFocus::default());
        press(&mut app, KeyCode::KeyH);
        press(&mut app, KeyCode::PageUp);
        assert_eq!(target(&app), Some(2));
        let sent: Vec<Request> = requests.try_iter().collect();
        assert!(
            sent.iter()
                .any(|r| matches!(r, Request::Past { ply: 2, .. }))
        );
        press(&mut app, KeyCode::PageUp);
        assert_eq!(target(&app), Some(1));
        press(&mut app, KeyCode::PageDown);
        assert_eq!(target(&app), Some(2));
        press(&mut app, KeyCode::End);
        assert_eq!(target(&app), None);
    }
}
