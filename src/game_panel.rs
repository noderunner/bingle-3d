//! The panel beside the game being watched: what it is, who plays which seat, whose impulse it is
//! or how it ended, and the way back to the list. In a game this client plays, it also says what
//! the player may do on their impulse and holds the buttons for it: choices that are not a click
//! on the board (an action such as swapping sides), and playing the move shown or going back. It is
//! rebuilt whenever [`WatchStatus`] changes.
//!
//! **It stands aside while a game whose look has a status board is played** ([`stands_aside`],
//! [`Aside`]): the status board shows the seats and, on its tabs, the chat, the voice chat and
//! the moves; the action panel what the turn asks ([`turn_words`], on its plaque), every choice
//! the panel would offer as a button ([`offered`]), Back and *Try again*; the escape menu the
//! room and Resign. It shows while the game opens, with a problem, in the lobby and at the end.
//!
//! It also starts the watch that `--watch` or `--watch-bots` asked for, once the server is there.
//!
//! A seat whose view has details too large for a line (Bingle's ADR 0172: kinds `pieces` and
//! `rows`) has a card, opened under its line with a button, one seat's at a time: each kind of
//! piece as its picture (`PieceLook::picture`) or its color's dot and name, with how many, and
//! each row of words after its mark. It is the seat's card of the web page, drawn from what the
//! view says alone (a pool still to be placed, pieces taken, what has been earned).

use std::collections::HashMap;
use std::time::Instant;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, ScrollArea, observe};
use bevy::window::PrimaryWindow;

use crate::appearance::Appearances;
use crate::browser::{
    Action, button, buttons, colors, dotted_button, line, said, seat_dot, seat_dots,
};
use crate::chat::{self, ChatButton};
use crate::clock;
use crate::downloads::Downloads;
use crate::families::plain_name;
use crate::fonts::UiFonts;
use crate::history::{self, Steps};
use crate::lobby;
use crate::net::api::{
    DetailPieces, DetailRow, GameInfo, Gesture, LegalSelection, Position, SeatDetail,
};
use crate::net::{Connection, Net, Resign, ServerStatus, Target, WatchStatus, watch};
use crate::play::{Stage, Turn};
use crate::side::{self, OnFace};
use crate::status_board::FACE_FOOT;
use crate::table::{Said, Table};
use crate::voice_chat::{self, VoiceChat};

pub struct GamePanelPlugin {
    /// What to watch as soon as the server is connected.
    pub on_start: Option<Target>,
}

impl Plugin for GamePanelPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(WatchOnStart(self.on_start.clone()))
            .init_resource::<SeatCards>()
            .init_resource::<PiecePictures>()
            .init_resource::<Aside>()
            .init_resource::<PanelOnSlate>()
            .init_resource::<crate::action_panel::PanelAim>()
            .add_systems(Startup, spawn_panel)
            .add_systems(
                Update,
                (
                    watch_on_start.run_if(resource_changed::<ServerStatus>),
                    stand_aside,
                    rebuild.run_if(redraw),
                    tick_clocks,
                    color_toggles,
                    fit_panel,
                )
                    .chain(),
            );
    }
}

/// Whether the panel is drawn again: what it shows changed, or an icon of the action panel was
/// opened or closed, which changes what the player is asked (`opened_asks`: `Turn::prefer`,
/// which `WatchStatus` does not see change), or it stands aside or comes back.
fn redraw(
    (watching, voice, chat): (Res<WatchStatus>, Res<VoiceChat>, Res<ChatButton>),
    (steps, downloads, cards): (Res<Steps>, Res<Downloads>, Res<SeatCards>),
    (aim, aside, slate): (
        Res<crate::action_panel::PanelAim>,
        Res<Aside>,
        Res<PanelOnSlate>,
    ),
) -> bool {
    watching.is_changed()
        || voice.is_changed()
        || chat.is_changed()
        || steps.is_changed()
        || downloads.is_changed()
        || cards.is_changed()
        || aim.is_changed()
        || aside.is_changed()
        || slate.is_changed()
}

/// Whether the panel stands aside now: the game watched is played, and its look has a status
/// board ([`stands_aside`]). What else keeps out of its way reads it (`camera::Room`, a
/// headset's panel); the action panel takes over what it said of the turn.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Aside(pub bool);

/// Whether the panel is on the slate in a headset player's hand (`hand_slate.rs`): that of a game with no status
/// board, which has that there. It is written larger there, and the chat and the moves, while open, cover it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PanelOnSlate(pub bool);

/// Whether the game watched is being played, with no problem reaching it: not while it opens, in its lobby, nor
/// at its end, when the panel has the way on.
pub fn is_played(watching: &WatchStatus) -> bool {
    let table = watching.table.as_ref();
    table.is_some_and(|t| !t.test_room() && t.live().status == "active")
        && watching.problem.is_none()
}

/// Whether the panel stands aside while game `game` is played: its look has a status board,
/// which shows the seats, and on its tabs the chat, the voice chat and the moves.
pub fn aside_in_play(appearances: &Appearances, game: &str) -> bool {
    crate::status_board::shows(appearances, game)
}

/// Whether the panel stands aside for the watch as it is: a game whose look has a status board
/// ([`aside_in_play`]), opened, under way and not over (the game's own position, whatever is
/// shown of its past), with no problem to say. While it opens, in its lobby, at its end and
/// while the server cannot be reached, the panel shows: it has the words and the way back.
pub fn stands_aside(watching: &WatchStatus, appearances: &Appearances) -> bool {
    // A test room's panel stands where this one would, which `rebuild` leaves to it.
    is_played(watching)
        && (watching.table.as_ref()).is_some_and(|t| aside_in_play(appearances, &t.info.id))
}

fn stand_aside(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut aside: ResMut<Aside>,
) {
    let now = appearances
        .as_deref()
        .is_some_and(|a| stands_aside(&watching, a));
    aside.set_if_neq(Aside(now));
}

/// Whose card is open on the panel, and in which room: one seat's at a time, so that the panel
/// stays within the window, and none in a room opened since.
#[derive(Resource, Debug, Default)]
pub struct SeatCards {
    open: Option<(String, u32)>,
    /// Only a page of the book is shown, with no card beside it (the status board's line).
    alone: bool,
}

impl SeatCards {
    fn is_open(&self, room: &str, seat: u32) -> bool {
        self.open
            .as_ref()
            .is_some_and(|(r, s)| r == room && *s == seat)
    }

    /// The seat whose card is open in room `room`, if one is.
    pub(crate) fn open_in(&self, room: &str) -> Option<u32> {
        self.open
            .as_ref()
            .filter(|(r, _)| r == room)
            .map(|(_, s)| *s)
    }

    /// Whether a seat's card or a page of the book is open.
    pub(crate) fn any(&self) -> bool {
        self.open.is_some()
    }

    /// Closes whichever is open.
    pub(crate) fn close(&mut self) {
        self.open = None;
        self.alone = false;
    }

    /// Opens a seat's card, closing any other, or closes it if it is open. Where a page is
    /// shown alone, the card comes beside it.
    pub(crate) fn toggle(&mut self, room: &str, seat: u32) {
        self.open = if self.is_open(room, seat) && !self.alone {
            None
        } else {
            Some((room.to_string(), seat))
        };
        self.alone = false;
    }

    /// Shows a page of the book alone, read as seat `seat`'s (`card::read_alone`).
    pub(crate) fn open_alone(&mut self, room: &str, seat: u32) {
        self.open = Some((room.to_string(), seat));
        self.alone = true;
    }

    /// Only a page of the book is shown, with no card beside it.
    pub(crate) fn alone(&self) -> bool {
        self.open.is_some() && self.alone
    }
}

/// The pictures of the pieces on the seats' cards, by file, each loaded once: a panel built
/// again shows the same image, not one loaded anew.
#[derive(Resource, Debug, Default)]
struct PiecePictures(HashMap<String, Handle<Image>>);

/// The button that opens and closes a seat's card.
#[derive(Component, Debug, Clone, PartialEq)]
struct CardToggle {
    room: String,
    seat: u32,
}

fn toggle_card(activate: On<Activate>, toggles: Query<&CardToggle>, mut cards: ResMut<SeatCards>) {
    if let Ok(toggle) = toggles.get(activate.entity) {
        cards.toggle(&toggle.room, toggle.seat);
    }
}

type ToggleHoverChanged = (With<CardToggle>, Changed<Hovered>);

fn color_toggles(mut toggles: Query<(&Hovered, &mut BackgroundColor), ToggleHoverChanged>) {
    for (hovered, mut color) in &mut toggles {
        color.0 = if hovered.get() {
            colors::BUTTON_HOVER
        } else {
            colors::BUTTON
        };
    }
}

#[derive(Resource)]
pub struct WatchOnStart(Option<Target>);

impl WatchOnStart {
    /// Whether a game is still to be opened as the client starts.
    pub fn is_pending(&self) -> bool {
        self.0.is_some()
    }

    /// Opens nothing after all: a link whose server the player turned down.
    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// Opens this game once connected: a link handed over while the client runs.
    pub fn set(&mut self, target: Target) {
        self.0 = Some(target);
    }
}

/// A game waiting for the look the server offers: how far it has been fetched, and the way to
/// play on without it.
fn looking(p: &mut ChildSpawnerCommands, f: &UiFonts, (done, total): (u64, u64)) {
    p.spawn(line(
        f.semibold(16.0),
        colors::TEXT,
        "Fetching the game's look…",
    ));
    if total > 0 {
        let mb = |bytes: u64| bytes as f64 / 1e6;
        p.spawn(line(
            f.regular(13.0),
            colors::MUTED,
            &format!("{:.1} of {:.1} MB", mb(done), mb(total)),
        ));
    }
    p.spawn(buttons()).with_children(|row| {
        row.spawn(button(f, "Play without it", Action::SkipLook));
    });
}

/// A seat's time on the panel, counted down between the server's reports.
#[derive(Component)]
struct SeatTime(u32);

fn tick_clocks(
    watching: Res<WatchStatus>,
    mut times: Query<(&SeatTime, &mut Text, &mut TextColor)>,
) {
    let Some(table) = &watching.table else {
        return;
    };
    let now = Instant::now();
    for (seat, mut text, mut color) in &mut times {
        let Some(left) = table.time_left(seat.0, now) else {
            continue;
        };
        let words = clock::words(left);
        if text.0 != words {
            text.0 = words;
        }
        let low = if left < 10.0 {
            colors::WARN
        } else {
            colors::TEXT
        };
        if color.0 != low {
            color.0 = low;
        }
    }
}

/// The panel, which a headset hangs in the world (`vr_panels.rs`).
#[derive(Component)]
pub struct GamePanel;

/// How wide the panel is, and how far from the window's top left corner.
pub const WIDTH: f32 = 320.0;
pub const MARGIN: f32 = 16.0;

fn watch_on_start(
    mut pending: ResMut<WatchOnStart>,
    status: Res<ServerStatus>,
    net: Res<Net>,
    mut watching: ResMut<WatchStatus>,
) {
    if matches!(status.connection, Connection::Ready(_))
        && let Some(target) = pending.0.take()
    {
        watch(&net, &mut watching, target);
    }
}

fn spawn_panel(mut commands: Commands) {
    commands.spawn((
        GamePanel,
        ScrollArea,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(MARGIN),
            top: px(MARGIN),
            width: px(WIDTH),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(14)),
            row_gap: px(8),
            border_radius: BorderRadius::all(px(10)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(colors::PANEL),
    ));
}

/// The panel scrolls rather than run past the window (a seat's card open, the server's long
/// words): it reaches down no further than a margin above the window's bottom. Hung in a
/// headset's world it is as tall as it is; on the slate in a hand it is as wide as that, and leaves
/// its foot free.
fn fit_panel(
    windows: Query<&Window, With<PrimaryWindow>>,
    (slate, face): (Res<PanelOnSlate>, Option<Res<OnFace>>),
    (chat, steps): (Res<ChatButton>, Res<Steps>),
    panel: Single<(&mut Node, &mut Visibility, Has<UiTargetCamera>), With<GamePanel>>,
) {
    let (mut node, mut seen, hung) = panel.into_inner();
    let face = face.and_then(|f| f.0).filter(|_| slate.0);
    let wanted = match (face, windows.single()) {
        (Some(face), _) => (px(0), px(face.x), px(face.y - FACE_FOOT)),
        (None, Ok(window)) if !hung => (px(MARGIN), px(WIDTH), px(tallest(window.height()))),
        _ if hung => (px(0), px(WIDTH), Val::Auto),
        _ => (px(MARGIN), px(WIDTH), Val::Auto),
    };
    if (node.left, node.width, node.max_height) != wanted {
        (node.left, node.width, node.max_height) = wanted;
        node.top = node.left;
    }
    // What covers it there would otherwise have it stand up through it.
    let covered = face.is_some() && (chat.covers() || steps.covers());
    seen.set_if_neq(if covered {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
}

/// How tall the panel may be in a window this high: from its margin at the top to a margin
/// above the bottom, and never so little that nothing shows.
pub(crate) fn tallest(window: f32) -> f32 {
    (window - 2.0 * MARGIN).max(120.0)
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn rebuild(
    mut commands: Commands,
    watching: Res<WatchStatus>,
    voice: Res<VoiceChat>,
    (chat, steps, aside): (Res<ChatButton>, Res<Steps>, Res<Aside>),
    (fonts, slate): (Res<UiFonts>, Res<PanelOnSlate>),
    appearances: Res<Appearances>,
    downloads: Res<Downloads>,
    (cards, mut pictures, server): (Res<SeatCards>, ResMut<PiecePictures>, Res<AssetServer>),
    panel: Single<(Entity, &mut Node), With<GamePanel>>,
) {
    let (panel, mut node) = panel.into_inner();
    // A test room has a panel of its own in this one's place (`test_room/panel.rs`).
    let test_room = watching.table.as_ref().is_some_and(Table::test_room);
    node.display = if watching.is_watching() && !aside.0 && !test_room {
        Display::Flex
    } else {
        Display::None
    };
    if aside.0 || test_room {
        // Nothing of it shows while the game is played: drawn again as it comes back.
        commands.entity(panel).despawn_related::<Children>();
        return;
    }
    let f = &side::written(&fonts, slate.0);
    commands
        .entity(panel)
        .despawn_related::<Children>()
        .with_children(|p| {
            match &watching.table {
                Some(table) => {
                    let mut picture = |file: &str| {
                        pictures
                            .0
                            .entry(file.to_string())
                            .or_insert_with(|| server.load(crate::assets::path(file)))
                            .clone()
                    };
                    let shown = watching.shown().unwrap_or(&table.state.state);
                    game(p, f, (table, shown), &appearances, &cards, &mut picture);
                    // A game the panel stands aside for, shown while it is played only for a
                    // problem: what the turn asks is on the action panel, the rest on the
                    // status board's tabs and in the escape menu. Its moves (*Show again*,
                    // *Since your move*) and its call are on the board's tabs however the
                    // panel shows (`status_board::OnBoard`, as the chat's and the history's
                    // buttons): in its lobby and at its end too.
                    let on_board = aside_in_play(&appearances, &table.info.id);
                    let played = on_board && table.live().status == "active";
                    if !played {
                        history::draw_steps(p, f, &steps);
                        if !on_board {
                            show_again(p, f, table);
                        }
                        score_sheet(p, f, table, &appearances);
                        if let Some(turn) = &watching.turn {
                            // On the slate, what is asked is said over it.
                            your_turn(p, f, (table, turn), &appearances, !slate.0);
                        }
                    }
                    waiting_for_players(p, f, table);
                    if !played && !on_board {
                        since_yours(p, f, table, &appearances);
                    }
                    lobby::draw(p, f, table, &appearances, watching.lobby_problem.as_ref());
                    if !played {
                        resigning(p, f, table, &watching.resign);
                        if !on_board {
                            voice_chat::draw(p, f, &voice, table);
                        }
                        chat::draw_button(p, f, &chat, slate.0);
                        history::draw_button(p, f, &steps, slate.0);
                    }
                }
                None if downloads.holds(watching.id()) => {
                    looking(p, f, downloads.waiting(watching.id()).unwrap_or_default());
                }
                None => {
                    let what = match &watching.target {
                        Some(Target::Bots { .. }) => "Starting a game between bots…",
                        Some(Target::AgainstBots { .. }) => "Starting a game against the bots…",
                        Some(Target::Host { .. } | Target::Start(_)) => "Starting a game…",
                        Some(Target::Join(_)) => "Joining the game…",
                        Some(Target::TestRoom(_)) => "Opening the test room…",
                        _ => "Opening the game…",
                    };
                    let color = if watching.problem.is_some() {
                        colors::MUTED
                    } else {
                        colors::TEXT
                    };
                    p.spawn(line(f.semibold(16.0), color, what));
                }
            }
            if let Some(problem) = &watching.problem {
                p.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
                if watching.retry_in.is_some() {
                    p.spawn(line(
                        f.regular(13.0),
                        colors::MUTED,
                        "Trying again shortly.",
                    ));
                }
            }
            p.spawn(buttons()).with_children(|row| {
                if let Some(table) = watching.table.as_ref().filter(|t| t.finished()) {
                    if table.against_bots() {
                        row.spawn(button(
                            f,
                            "Play again",
                            Action::PlayBots(table.info.id.clone()),
                        ));
                    } else if table.yours().is_some() {
                        row.spawn(button(f, "New game", Action::Host(table.info.id.clone())));
                    } else {
                        row.spawn(button(
                            f,
                            "Watch another",
                            Action::WatchBots(table.info.id.clone()),
                        ));
                    }
                }
                row.spawn(button(f, "Back to the games", Action::Back));
            });
        });
}

/// The control that shows what the others played since the player's last turn once more
/// (`net::again`), at a table where those are marked: a button, with its words, since this
/// client has no tooltips to carry an icon's meaning. While it runs it stops the run.
fn show_again(p: &mut ChildSpawnerCommands, f: &UiFonts, table: &Table) {
    let moves = table.since().list.len();
    if moves == 0 || table.again.as_ref().is_some_and(|a| a.look) {
        return;
    }
    let (label, said) = if table.again.is_some() {
        ("Stop", "Showing again…".to_string())
    } else {
        let s = if moves == 1 { "" } else { "s" };
        ("Show again", format!("{moves} move{s} since yours"))
    };
    p.spawn(Node {
        column_gap: px(8),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn(button(f, label, Action::ShowAgain));
        row.spawn(line(f.regular(13.0), colors::MUTED, &said));
    });
}

/// The most turns of the others' told under *Since your move*, the latest, and the longest
/// each is said in.
const SINCE_MOST: usize = 3;
const SINCE_LONGEST: usize = 110;

/// What the other seats did since the player's last move, in the game's own words, while it is
/// the player's turn (`moves::told_since`: a game that keeps an event log): each seat's turn on
/// a line with its dots, the latest few. The banners told it as it was played; this keeps it
/// for a player who looked away, or hurried the moves on: under what the turn asks, above the
/// panel's other buttons. The server's words, through `chat::cut`.
fn since_yours(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    table: &Table,
    appearances: &Appearances,
) {
    let Some(me) = table.yours().map(|s| s.seat).filter(|_| table.to_play()) else {
        return;
    };
    let told = crate::moves::told_since(&table.state.state.ext, me);
    if told.is_empty() {
        return;
    }
    let skipped = told.len().saturating_sub(SINCE_MOST);
    p.spawn(Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(3),
        ..default()
    })
    .with_children(|list| {
        let head = if skipped > 0 {
            format!("Since your move (the last {SINCE_MOST}):")
        } else {
            "Since your move:".to_string()
        };
        list.spawn(line(f.regular(13.0), colors::MUTED, &head));
        for (seat, lines) in &told[skipped..] {
            let paints = table
                .info
                .seats
                .iter()
                .find(|d| d.seat == *seat)
                .map(|d| appearances.seat_paints(&table.info.id, d))
                .unwrap_or_default();
            let said = crate::chat::cut(&lines.join(" "), SINCE_LONGEST);
            list.spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Start,
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        margin: UiRect::top(px(4)),
                        ..default()
                    },
                    children![seat_dots(paints, 8.0)],
                ));
                row.spawn(line(f.regular(13.0), colors::TEXT, &said));
            });
        }
    });
}

fn game(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    (table, shown): (&Table, &Position),
    appearances: &Appearances,
    cards: &SeatCards,
    picture: &mut dyn FnMut(&str) -> Handle<Image>,
) {
    p.spawn(line(
        f.semibold(20.0),
        colors::TEXT,
        plain_name(&table.info.name),
    ));
    let doing = if table.yours().is_some() {
        "playing"
    } else {
        "watching"
    };
    p.spawn(line(
        f.regular(13.0),
        colors::MUTED,
        &format!("Room {}  ·  {doing}", table.room_code),
    ));
    // A game whose look has a status board shows its seats there, and their cards beside it.
    let seats = if crate::status_board::shows(appearances, &table.info.id) {
        &[][..]
    } else {
        &table.info.seats[..]
    };
    for seat in seats {
        let to_move = !table.finished() && table.state.impulse_seat == Some(seat.seat);
        let won = table.state.winner_seat == Some(seat.seat);
        p.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn(seat_dots(
                appearances.seat_paints(&table.info.id, seat),
                14.0,
            ));
            let font = if to_move || won {
                f.semibold(14.0)
            } else {
                f.regular(14.0)
            };
            let time = table.time_left(seat.seat, Instant::now());
            let mut text = if table.is_open(seat.seat) {
                format!("{}  ·  open", seat.label)
            } else {
                format!("{}  —  {}", table.player(seat.seat), seat.label)
            };
            if table.yours().is_some_and(|s| s.seat == seat.seat) {
                text.push_str("  · you");
            }
            if won {
                text.push_str("  · won");
            }
            row.spawn(line(font, colors::TEXT, &text));
            if let Some(left) = time {
                row.spawn((
                    SeatTime(seat.seat),
                    line(f.semibold(14.0), colors::TEXT, &clock::words(left)),
                ));
            }
        });
        // What the look has the panel count for each seat, as the view counts it (after the
        // selections made towards the move being built, as the board shows them), and the
        // button that opens the seat's card, if it has one.
        let counted = counts(&table.info.id, shown, appearances, seat.seat);
        let card = card_details(table, seat.seat);
        let open = cards.is_open(&table.room_code, seat.seat);
        if !counted.is_empty() || !card.is_empty() {
            p.spawn(Node {
                margin: UiRect::left(px(22)),
                column_gap: px(8),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|row| {
                if !counted.is_empty() {
                    row.spawn((
                        line(f.regular(13.0), colors::MUTED, &counted),
                        Node {
                            flex_shrink: 1.0,
                            ..default()
                        },
                    ));
                }
                if !card.is_empty() {
                    row.spawn(card_toggle(f, &table.room_code, seat.seat, open));
                }
            });
        }
        // What the view says of the seat that is not a number, after its counters.
        let dots = |seat: u32| seat_paints(table, appearances, seat);
        for detail in details(table, seat.seat) {
            p.spawn((
                Node {
                    margin: UiRect::left(px(22)),
                    ..default()
                },
                children![said(f.regular(13.0), colors::MUTED, &detail, &dots, 10.0)],
            ));
        }
        // What the view says of the seat that takes more room than a line: its card.
        if open && !card.is_empty() {
            seat_card(p, f, table, appearances, &card, 22.0, picture);
        }
    }
    // What is left in the bag the pieces are drawn from, as the view counts it: a dot of each
    // kind's color and how many.
    let held = in_bag(table, appearances);
    if !held.is_empty() {
        p.spawn(Node {
            column_gap: px(10),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn(line(f.regular(13.0), colors::MUTED, "In the bag"));
            for (paint, count) in held {
                row.spawn(Node {
                    column_gap: px(4),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|kind| {
                    kind.spawn(seat_dots(vec![paint], 12.0));
                    kind.spawn(line(f.regular(13.0), colors::TEXT, &count.to_string()));
                });
            }
        });
    }
    let color = if table.finished() {
        colors::GOOD
    } else {
        colors::TEXT
    };
    let summary = match table.state.impulse_seat {
        Some(seat) if table.to_play() => vec![Said::Seat(seat), Said::words("Your move.")],
        _ => table.told(),
    };
    let dots = |seat: u32| seat_paints(table, appearances, seat);
    p.spawn(said(f.semibold(15.0), color, &summary, &dots, 12.0));
    // What the seat on impulse is asked, as the server words it, for everyone watching; the
    // player's own is the hint under their move (`your_turn`).
    if let Some(words) = asked(table) {
        p.spawn(line(f.regular(14.0), colors::TEXT, words));
    }
}

/// The paint of each color a seat of the table plays.
pub(crate) fn seat_paints(table: &Table, appearances: &Appearances, seat: u32) -> Vec<Color> {
    table
        .info
        .seats
        .iter()
        .find(|d| d.seat == seat)
        .map(|d| appearances.seat_paints(&table.info.id, d))
        .unwrap_or_default()
}

/// The paint of a choice that names a color some seat of the game plays (a stone of one of a
/// seat's colors), shown beside its name; none for any other choice.
pub(crate) fn choice_paint(
    table: &Table,
    appearances: &Appearances,
    choice: &Gesture,
) -> Option<Color> {
    if choice.kind != "piece" {
        return None;
    }
    let seat = table
        .info
        .seats
        .iter()
        .find(|d| d.played().any(|c| c == choice.value))?;
    Some(appearances.seat_paint(&table.info.id, &choice.value, seat.seat))
}

/// A seat's counters in the view of `position` that the look of game `game` has the panel show
/// (`[panel] counters`), each with the view's label, in the look's order: "Points 12  ·
/// Tricks 3". The position is the one the table shows (`WatchStatus::shown`): while a move is
/// built, the server's preview of it, so what its selections spend is counted as they are made.
fn counts(game: &str, position: &Position, appearances: &Appearances, seat: u32) -> String {
    let Some(look) = appearances.for_game(game) else {
        return String::new();
    };
    look.panel
        .counters
        .iter()
        .filter_map(|id| position.view_count(seat, id))
        .map(|(label, value)| format!("{label} {value}"))
        .collect::<Vec<_>>()
        .join("  ·  ")
}

/// Seat `seat`'s details in the view (Bingle's ADR 0172), each a line as it reads: a detail of
/// kind `seat` is its label, the named seat's dots and that seat's label ("Target: ● South").
/// A detail naming a seat the game does not have is left out, as is one of a kind not known.
fn details(table: &Table, seat: u32) -> Vec<Vec<Said>> {
    table
        .state
        .state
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

/// Seat `seat`'s details in the view that are its card: those of kinds `pieces` and `rows`, in
/// the view's order.
pub(crate) fn card_details(table: &Table, seat: u32) -> Vec<SeatDetail> {
    table
        .state
        .state
        .view_details(seat)
        .into_iter()
        .filter(|d| matches!(d, SeatDetail::Pieces { .. } | SeatDetail::Rows { .. }))
        .collect()
}

/// The button under a seat's line that opens its card, or closes it.
fn card_toggle(f: &UiFonts, room: &str, seat: u32, open: bool) -> impl Bundle {
    (
        Button,
        CardToggle {
            room: room.to_string(),
            seat,
        },
        Hovered::default(),
        Node {
            padding: UiRect::axes(px(8), px(3)),
            border_radius: BorderRadius::all(px(5)),
            flex_shrink: 0.0,
            margin: UiRect::left(Val::Auto),
            ..default()
        },
        BackgroundColor(colors::BUTTON),
        observe(toggle_card),
        children![(
            line(
                f.regular(12.0),
                colors::TEXT,
                if open { "Hide card" } else { "Show card" },
            ),
            Pickable::IGNORE,
        )],
    )
}

/// A seat's card: each of its details under its label, its pieces in a row that wraps, its
/// rows one under another; `indent` in from the left (under the seat's line, on the panel).
pub(crate) fn seat_card(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    table: &Table,
    appearances: &Appearances,
    details: &[SeatDetail],
    indent: f32,
    picture: &mut dyn FnMut(&str) -> Handle<Image>,
) {
    p.spawn((
        Node {
            margin: UiRect::left(px(indent)),
            padding: UiRect::axes(px(10), px(8)),
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(colors::CARD),
    ))
    .with_children(|card| {
        for (i, detail) in details.iter().enumerate() {
            let (label, top) = match detail {
                SeatDetail::Pieces { label, .. } | SeatDetail::Rows { label, .. } => {
                    (label, if i == 0 { 0.0 } else { 5.0 })
                }
                SeatDetail::Seat { .. } => continue,
            };
            card.spawn((
                line(f.semibold(12.0), colors::TEXT, label),
                Node {
                    margin: UiRect::top(px(top)),
                    ..default()
                },
            ));
            match detail {
                SeatDetail::Pieces { pieces, .. } => {
                    card.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        row_gap: px(4),
                        ..default()
                    })
                    .with_children(|row| {
                        for kind in pieces {
                            pieces_of_a_kind(row, f, table, appearances, kind, picture);
                        }
                    });
                }
                SeatDetail::Rows { rows, .. } => {
                    for row in rows {
                        card.spawn(row_line(f, row));
                    }
                }
                SeatDetail::Seat { .. } => {}
            }
        }
    });
}

/// How large a piece's picture is on a seat's card.
const PICTURE: f32 = 30.0;

/// One kind of piece on a seat's card: its picture, or its color's dot and its name, and how
/// many ("4/6"), faint when there are none.
fn pieces_of_a_kind(
    row: &mut ChildSpawnerCommands,
    f: &UiFonts,
    table: &Table,
    appearances: &Appearances,
    kind: &DetailPieces,
    picture: &mut dyn FnMut(&str) -> Handle<Image>,
) {
    let game = &table.info.id;
    let none = kind.count == 0;
    let count = match kind.of {
        Some(of) => format!("{}/{of}", kind.count),
        None => kind.count.to_string(),
    };
    let shown = if none { colors::MUTED } else { colors::TEXT };
    let file = appearances.piece_picture(game, &kind.piece, &kind.color);
    let image = file.map(&mut *picture);
    row.spawn(Node {
        column_gap: px(4),
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|at| {
        match image {
            Some(image) => {
                at.spawn((
                    Node {
                        width: px(PICTURE),
                        height: px(PICTURE),
                        flex_shrink: 0.0,
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    ImageNode::new(image).with_color(Color::WHITE.with_alpha(if none {
                        0.35
                    } else {
                        1.0
                    })),
                ));
            }
            None => {
                let seat = table
                    .info
                    .seats
                    .iter()
                    .find(|d| d.played().any(|c| c == kind.color))
                    .map_or(0, |d| d.seat);
                at.spawn(seat_dot(
                    appearances.seat_paint(game, &kind.color, seat),
                    10.0,
                ));
                let name = table
                    .info
                    .pieces
                    .iter()
                    .find(|p| p.id == kind.piece)
                    .map_or(kind.piece.as_str(), |p| p.label.as_str());
                at.spawn(line(f.regular(12.0), colors::MUTED, name));
            }
        }
        at.spawn(line(f.regular(13.0), shown, &count));
    });
}

/// One row of words on a seat's card, after its mark if it has one: filled when done, an empty
/// box when not yet, and its words faint until it is done.
fn row_line(f: &UiFonts, row: &DetailRow) -> impl Bundle {
    let mark = row.done.map(|done| {
        let (fill, edge) = if done {
            (colors::GOOD, colors::GOOD)
        } else {
            (Color::NONE, colors::MUTED)
        };
        (
            Node {
                width: px(8),
                height: px(8),
                margin: UiRect::top(px(4)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(2)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(fill),
            BorderColor::all(edge),
        )
    });
    let shown = if row.done == Some(false) {
        colors::MUTED
    } else {
        colors::TEXT
    };
    (
        Node {
            column_gap: px(6),
            align_items: AlignItems::FlexStart,
            ..default()
        },
        Children::spawn((
            SpawnIter(mark.into_iter()),
            Spawn((
                line(f.regular(12.0), shown, &row.text),
                Node {
                    flex_shrink: 1.0,
                    ..default()
                },
            )),
        )),
    )
}

/// What the bag of a game whose look has one (`[bag]`) holds, as the view counts it
/// (`ext.view.supply`): each kind's paint and how many, in the view's order.
fn in_bag(table: &Table, appearances: &Appearances) -> Vec<(Color, u32)> {
    let game = &table.info.id;
    if appearances.for_game(game).is_none_or(|l| l.bag.is_none()) {
        return Vec::new();
    }
    table
        .state
        .state
        .view_supply()
        .into_iter()
        .map(|(color, count)| (appearances.seat_paint(game, color, 0), count))
        .collect()
}

/// One frame of a score sheet: its number, the marks of its balls, its total once scored, and
/// whether it is the one being played.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Frame {
    number: usize,
    marks: Vec<String>,
    total: Option<i64>,
    current: bool,
}

/// How many frames a score sheet has, the last with room for three marks.
const FRAMES: usize = 10;

/// The frames of the view's score sheet `sheet` (`frames`, each with its `marks` and its
/// `total` once scored, and the `frame` being played, from 1), all ten, those not yet played
/// blank.
fn frames(sheet: &serde_json::Value) -> Vec<Frame> {
    let played = sheet["frames"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let now = sheet["frame"].as_u64().unwrap_or(0) as usize;
    (0..FRAMES.max(played.len()))
        .map(|i| {
            let frame = played.get(i);
            Frame {
                number: i + 1,
                marks: frame
                    .and_then(|f| f["marks"].as_array())
                    .map(|m| {
                        m.iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default(),
                total: frame.and_then(|f| f["total"].as_i64()),
                current: i + 1 == now && i < played.len(),
            }
        })
        .collect()
}

/// The game's score sheet, when its look names one in the view (`[cards] sheet`): a box for
/// each frame, with its number, its marks and its total.
fn score_sheet(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    table: &Table,
    appearances: &Appearances,
) {
    let Some(name) = appearances
        .for_game(&table.info.id)
        .and_then(|l| l.cards.as_ref())
        .and_then(|c| c.sheet.as_deref())
    else {
        return;
    };
    let sheet = &table.state.state.ext["view"][name];
    if sheet.is_null() {
        return;
    }
    p.spawn(Node {
        column_gap: px(2),
        flex_wrap: FlexWrap::NoWrap,
        ..default()
    })
    .with_children(|row| {
        for frame in frames(sheet) {
            let edge = if frame.current {
                colors::FIELD_FOCUS
            } else {
                colors::BORDER
            };
            row.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    min_width: px(27),
                    padding: UiRect::axes(px(1), px(2)),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(colors::CARD),
                BorderColor::all(edge),
            ))
            .with_children(|cell| {
                cell.spawn(line(
                    f.regular(10.0),
                    colors::MUTED,
                    &frame.number.to_string(),
                ));
                cell.spawn(line(f.regular(12.0), colors::TEXT, &frame.marks.join(" ")));
                let total = frame.total.map(|t| t.to_string()).unwrap_or_default();
                cell.spawn(line(f.semibold(12.0), colors::TEXT, &total));
            });
        }
    });
    if let Some(total) = sheet["total"].as_i64() {
        p.spawn(line(
            f.semibold(14.0),
            colors::TEXT,
            &format!("Score: {total}"),
        ));
    }
}

/// What the server says the seat on impulse is asked, while the game waits on someone who is
/// not this client.
pub(crate) fn asked(table: &Table) -> Option<&str> {
    let waiting = !table.finished() && table.state.status == "active" && !table.to_play();
    waiting.then(|| table.state.state.impulse_words()).flatten()
}

/// While a game this client is in waits for players: how somebody else joins it.
fn waiting_for_players(p: &mut ChildSpawnerCommands, f: &UiFonts, table: &Table) {
    if table.state.status != "waiting" || table.yours().is_none() || !table.open_to_anybody() {
        return;
    }
    p.spawn(line(
        f.regular(14.0),
        colors::TEXT,
        &format!(
            "Somebody can join it with the room code {},",
            table.room_code
        ),
    ));
    if !table.game.invite_url.is_empty() {
        p.spawn(line(
            f.regular(13.0),
            colors::MUTED,
            &format!("or on the web at {}", table.game.invite_url),
        ));
    }
}

/// The button that gives up the game, and the question it asks first.
fn resigning(p: &mut ChildSpawnerCommands, f: &UiFonts, table: &Table, resign: &Resign) {
    if table.finished() || table.yours().is_none() || table.state.status != "active" {
        return;
    }
    if let Resign::Failed(problem) = resign {
        p.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
    }
    p.spawn(buttons()).with_children(|row| match resign {
        Resign::Confirming => {
            row.spawn(line(f.regular(14.0), colors::TEXT, "Give up the game?"));
            row.spawn(button(f, "Resign", Action::Resign));
            row.spawn(button(f, "Keep playing", Action::KeepPlaying));
        }
        Resign::Sent => {
            row.spawn(line(f.regular(14.0), colors::MUTED, "Resigning…"));
        }
        Resign::No | Resign::Failed(_) => {
            row.spawn(button(f, "Resign", Action::Resign));
        }
    });
}

/// What the card says of the player's turn: a problem with the move, and what they are asked
/// (`hint`), in the game's words where it has them. The action panel's plaque says the same
/// where the panel stands aside (`action_panel/plaque.rs`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TurnWords {
    pub problem: Option<String>,
    pub hint: String,
}

/// Whether the move of game `game` is sent by the action panel's *Submit*: its look has an
/// action panel, or the game's panel stands aside while it is played and the action panel
/// offers what it would have.
fn by_panel(appearances: &Appearances, game: &str) -> bool {
    crate::action_panel::has_panel(appearances, game) || aside_in_play(appearances, game)
}

/// What the player is told of their turn (`TurnWords`).
pub fn turn_words(table: &Table, turn: &Turn, appearances: &Appearances) -> TurnWords {
    let drawn = table.state.state.panel_actions();
    // After a selection, what the position it leaves asks next (a line to remove, once
    // the move that made it is chosen), as the server previews it.
    let said = match turn.preview() {
        Some(after) => after.impulse_words(),
        None if turn.made.is_empty() => table.state.state.impulse_words(),
        None => None,
    };
    // A game with an action panel sends the move by its *Submit* (`action_panel.rs`).
    let play = if by_panel(appearances, &table.info.id) {
        crate::action_panel::SUBMIT
    } else {
        "Play"
    };
    // Pieces glowing red on the board, a click on one of which chooses whose they are
    // (`picks.rs`). The seat's own glowing to be moved say nothing more than the game does.
    let picking = appearances
        .for_game(&table.info.id)
        .and_then(|l| l.action_panel.as_ref())
        .is_some_and(|look| {
            let mover = table.yours().map_or("", |s| s.color.as_str());
            crate::picks::picks(turn, look, mover)
                .iter()
                .any(|p| p.glow == crate::picks::Glow::Against)
        });
    let told = Told {
        named: move_words(&table.info, &table.state.state, &turn.made, &turn.submit),
        chosen: chosen_asks(&table.info, turn).map(String::from),
        opened: opened_asks(&table.info, turn).map(String::from),
        ends: appearances
            .for_game(&table.info.id)
            .and_then(|l| l.action_panel.as_ref()?.end.as_ref())
            .filter(|_| turn.may_end_turn() && !turn.may_submit())
            .map(|end| end.label.clone()),
    };
    // A piece given up is still the player's to change: what they were asked stays.
    let asked = turn.before_given().map(|before| {
        let position = before.preview().unwrap_or(&table.state.state);
        position.impulse_words().map(String::from)
    });
    let hint = if let Some(Some(asked)) = asked {
        asked
    } else if picking && turn.stage == Stage::Choosing {
        PICK_HINT.to_string()
    } else {
        hint(turn, said, &drawn, play, &told)
    };
    TurnWords {
        problem: turn.problem.as_ref().map(|p| p.message()),
        hint,
    }
}

/// The choices the card offers as buttons on the player's turn: those the turn offers but for
/// the one *Play* makes (`Turn::panel_choices`), less what the view draws on the table, what an
/// action panel offers (its actions, and its *Submit*) and what an action tray shows. Where the
/// card stands aside the action panel offers these too, each a tile of its own.
pub fn offered(table: &Table, turn: &Turn, appearances: &Appearances) -> Vec<Gesture> {
    let drawn = table.state.state.panel_actions();
    let (mut choices, _) = on_panel(turn.panel_choices(), &drawn);
    if by_panel(appearances, &table.info.id) {
        choices.retain(|c| c.kind != "action");
    }
    let tray = appearances
        .for_game(&table.info.id)
        .and_then(|l| l.action_tray.as_ref());
    choices.retain(|c| !crate::action_tray::shows(tray, c));
    choices
}

/// What a choice's button says: in the view's words where it has them (a team, by its members'
/// names), else its label (`choice_label`).
pub fn offered_label(table: &Table, choice: &Gesture) -> String {
    match table.state.state.choice_words(&choice.value) {
        Some(words) => words.to_string(),
        None => choice_label(&table.info, choice),
    }
}

/// What the player may do on their impulse, and what is asked of them where the panel `says` it.
fn your_turn(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    (table, turn): (&Table, &Turn),
    appearances: &Appearances,
    says: bool,
) {
    if says {
        let words = turn_words(table, turn, appearances);
        if let Some(problem) = &words.problem {
            p.spawn(line(f.regular(13.0), colors::WARN, problem));
        }
        if !words.hint.is_empty() {
            p.spawn(line(f.regular(14.0), colors::TEXT, &words.hint));
        }
    }
    let choices = offered(table, turn, appearances);
    let can_play = turn.can_play() && !by_panel(appearances, &table.info.id);
    let can_go_back = turn.can_go_back();
    if choices.is_empty() && !can_go_back && !can_play && turn.stage != Stage::Failed {
        return;
    }
    p.spawn(buttons()).with_children(|row| {
        for choice in choices {
            let label = offered_label(table, &choice);
            let action = Action::Choose(choice.clone());
            match choice_paint(table, appearances, &choice) {
                Some(paint) => row.spawn(dotted_button(f, &label, action, paint)),
                None => row.spawn(button(f, &label, action)),
            };
        }
        if can_play {
            row.spawn(button(f, "Play", Action::Submit));
        }
        if can_go_back {
            row.spawn(button(f, "Back", Action::Undo));
        }
        if turn.stage == Stage::Failed {
            row.spawn(button(f, "Try again", Action::AskAgain));
        }
    });
}

/// What the player is told while a click on a glowing piece chooses whose pieces the selection
/// is against (an enemy's Cultist captured).
pub(crate) const PICK_HINT: &str = "Click a piece glowing red.";

/// The choices the panel offers as buttons: those the view does not say are drawn on the table
/// (`drawn`, the start of their values: a patience's cards). And whether any are drawn there.
fn on_panel(choices: Vec<Gesture>, drawn: &[&str]) -> (Vec<Gesture>, bool) {
    let (on_table, buttons): (Vec<Gesture>, Vec<Gesture>) = choices
        .into_iter()
        .partition(|c| drawn.iter().any(|d| c.value.starts_with(d)));
    (buttons, !on_table.is_empty())
}

/// What the panel says of the move being built in the game's own words, beside what the server
/// asks of the position: the selections made (`move_words`), and what the action just chosen
/// asks next (`chosen_asks`), where the game says.
#[derive(Debug, Default)]
struct Told {
    /// The selections made, in words; their notation where this is empty.
    named: String,
    /// What the action just chosen asks next ("Choose an area to battle in.").
    chosen: Option<String>,
    /// What the actions opened on the action panel ask, before anything is clicked
    /// (`opened_asks`).
    opened: Option<String>,
    /// What the tile that ends the seat's turn is called, where nothing else sends the move
    /// (`Turn::may_end_turn`).
    ends: Option<String>,
}

/// The move made so far in the words of the game's definition and view, for the panel's
/// question before it is sent: each selection's (`selection_words`), joined as the notation
/// joins them. A choice that only ends a part of it (one of the look's `submit`: Done) is not
/// said among others.
fn move_words(
    info: &GameInfo,
    position: &Position,
    made: &[LegalSelection],
    submit: &[String],
) -> String {
    let ends = |s: &&LegalSelection| matches!(&s.gestures[..], [g] if submit.contains(&g.value));
    let all_end = made.iter().all(|s| ends(&s));
    made.iter()
        .filter(|s| all_end || !ends(s))
        .map(|s| selection_words(info, position, s))
        .collect::<Vec<_>>()
        .join("; ")
}

/// One selection in words: what it does, by its first choice of action that the definition (or
/// the view) labels, else by its action's label ("Call Imp", "Move"); then the piece it
/// moves or places where that label does not end with the piece's own last word; where it goes
/// from and to, by the positions' names; and its other choices by their labels ("Yellow Sign").
/// The rules' notation is never shown: an id the game gives no words is said as it is.
fn selection_words(info: &GameInfo, position: &Position, s: &LegalSelection) -> String {
    let labelled = |id: &str| {
        info.actions
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.label.as_str())
            .or_else(|| position.choice_words(id))
            .filter(|l| !l.trim().is_empty())
    };
    let mut choices = s
        .gestures
        .iter()
        .filter(|g| g.kind == "action")
        .filter_map(|g| labelled(&g.value))
        .peekable();
    let head = match choices.peek() {
        Some(_) => choices.next().map(String::from),
        None => labelled(&s.action).map(String::from),
    }
    .unwrap_or_else(|| capitalised(&s.action));
    let place = |id: &str| {
        info.board
            .positions
            .iter()
            .find(|p| p.id == id && !p.name.trim().is_empty())
            .map_or_else(|| id.to_string(), |p| p.name.clone())
    };
    let last_word = |w: &str| w.split_whitespace().last().map(str::to_lowercase);
    // An id the game names no piece by, that the head already says in words, is not said
    // again ("Second Wind", not "Second Wind: second-wind"): the head is those words, or those of
    // the choice of the action with that very id (`play-second-wind`).
    let chosen = format!("{}-{}", s.action, s.piece.as_deref().unwrap_or_default());
    let by_name = s.gestures.iter().any(|g| g.value == chosen) && labelled(&chosen).is_some();
    let said = |id: &str| by_name || capitalised(id).to_lowercase() == head.to_lowercase();
    let piece = s
        .piece
        .as_deref()
        .and_then(|id| match info.pieces.iter().find(|p| p.id == id) {
            Some(p) if !p.label.trim().is_empty() => Some(p.label.clone()),
            None if said(id) => None,
            _ => Some(id.to_string()),
        })
        .filter(|label| s.from.is_some() || last_word(label) != last_word(&head));
    let places = match (s.from.as_deref(), s.to.as_deref()) {
        (Some(from), Some(to)) if from != to => Some(format!("{} to {}", place(from), place(to))),
        (Some(at), _) | (None, Some(at)) => Some(place(at)),
        (None, None) => None,
    };
    let parts: Vec<String> = piece
        .into_iter()
        .chain(places)
        .chain(s.aim.as_deref().map(place))
        .chain(choices.map(String::from))
        .collect();
    if parts.is_empty() {
        head
    } else {
        format!("{head}: {}", parts.join(", "))
    }
}

/// An id as words: its first letter capital, its dashes spaces.
fn capitalised(id: &str) -> String {
    let words = id.replace(['-', '_'], " ");
    let mut c = words.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// What the actions the player has opened on the action panel (`Turn::prefer`) ask, while
/// nothing is chosen towards the selection: where every selection of theirs moves a piece from
/// where a click picks it, to move one; else the question the definition gives one of them
/// (`impulse`).
fn opened_asks<'a>(info: &'a GameInfo, turn: &Turn) -> Option<&'a str> {
    if turn.stage != Stage::Choosing || turn.prefer.is_empty() || !turn.untouched() {
        return None;
    }
    if turn.in_place {
        return Some(STAY_HINT);
    }
    let mut theirs = turn
        .options
        .iter()
        .filter(|o| turn.prefer.contains(&o.action))
        .peekable();
    theirs.peek()?;
    if theirs.all(|o| {
        o.from.is_some() && o.to.is_some() && o.gestures.first().is_some_and(Gesture::is_pos)
    }) {
        return Some(MOVE_HINT);
    }
    info.actions
        .iter()
        .filter(|a| turn.prefer.contains(&a.id))
        .map(|a| a.impulse.trim())
        .find(|w| !w.is_empty())
}

/// What the player is told where what they chose is done with a piece where it stands.
const STAY_HINT: &str = "Click one of the pieces that glow.";

/// What the player is told where a click picks up a piece to move.
pub(crate) const MOVE_HINT: &str = "Select a piece to move.";

/// What the player is told with a piece in hand that goes somewhere on the board.
pub(crate) const DESTINATION_HINT: &str = "Select destination.";

/// What the action the player has just chosen asks next, where the definition says (its
/// `impulse`): while the selection being made waits on more, the last gesture made towards it
/// being that action.
fn chosen_asks<'a>(info: &'a GameInfo, turn: &Turn) -> Option<&'a str> {
    if turn.stage != Stage::Choosing || turn.untouched() || turn.next_gestures().is_empty() {
        return None;
    }
    let last = turn.gestures.last().filter(|g| g.kind == "action")?;
    info.actions
        .iter()
        .find(|a| a.id == last.value)
        .map(|a| a.impulse.trim())
        .filter(|w| !w.is_empty())
}

/// What the player is told of their move: before they have chosen anything towards a
/// selection, what the server says they are asked (`said`: for the first, the position's view;
/// for one after it, the preview's), if it says and the move may not be played as it is; after
/// that, or without it, how to go on from here, in the game's words where `told` has them.
/// `drawn` is what the view says is chosen on the table rather than on the panel; `play`, what
/// the button that sends the move is called.
fn hint(turn: &Turn, said: Option<&str>, drawn: &[&str], play: &str, told: &Told) -> String {
    let (buttons, on_table) = on_panel(turn.panel_choices(), drawn);
    let named = if told.named.is_empty() {
        turn.notation()
    } else {
        told.named.clone()
    };
    match turn.stage {
        Stage::Asking => String::new(),
        // Actions opened on the action panel, before anything is clicked.
        Stage::Choosing if told.opened.is_some() => told.opened.clone().unwrap_or_default(),
        Stage::Choosing if turn.untouched() && !turn.can_send() && said.is_some() => {
            said.unwrap_or_default().to_string()
        }
        // An action just chosen, in what it asks next.
        Stage::Choosing if told.chosen.is_some() => told.chosen.clone().unwrap_or_default(),
        // Something in hand, to be put where it goes on the table.
        Stage::Choosing if on_table && turn.can_go_back() => {
            "Click where it goes; a right-click puts it back.".into()
        }
        Stage::Choosing if on_table && buttons.is_empty() => "Click what to move.".into(),
        // The turn is the seat's to end, and may go on.
        Stage::Choosing if let Some(end) = &told.ends => {
            format!("Go on, or {end} (Enter).")
        }
        Stage::Choosing if turn.ending_choice().is_some() => {
            if turn.targets().is_empty() {
                format!("{play} (Enter) ends the move.")
            } else if turn.held_at().is_some() {
                format!("Select destination, or {play} (Enter) to end the move.")
            } else {
                format!("Click where to go on, or {play} (Enter) to end the move.")
            }
        }
        Stage::Choosing if turn.can_play() => {
            format!("{play} {named} as it is (Enter), or go on.")
        }
        // A piece in hand (a stack, or one taken from beside the board too), or pieces to pick
        // up: a click or a drag moves them (`drag.rs`). An action chosen that places no piece
        // (a battle, where) has nothing in hand: only a click on where.
        Stage::Choosing
            if turn.in_hand_at().is_some()
                || turn.in_hand().is_some()
                || turn.taken().is_some() =>
        {
            let places_nothing = turn.in_hand_at().is_none()
                && turn.taken().is_none()
                && turn.next_gestures().iter().all(|(o, _)| o.piece.is_none());
            if places_nothing {
                "Click where to play.".into()
            } else {
                DESTINATION_HINT.into()
            }
        }
        Stage::Choosing if turn.unclicked_from().is_some() || !turn.moves_only().is_empty() => {
            MOVE_HINT.into()
        }
        Stage::Choosing if !turn.targets().is_empty() => "Click where to play.".into(),
        Stage::Choosing if !buttons.is_empty() => "Choose below.".into(),
        Stage::Choosing => "There is nothing to play.".into(),
        // What Enter, a right-click and Backspace do is the key bindings' to say.
        Stage::Ready if let Some(end) = &told.ends => format!("{named}. {end}?"),
        Stage::Ready => format!("{play} {named}?"),
        Stage::Sending => format!("Playing {named}…"),
        Stage::Failed => "The server could not say what may be played.".into(),
    }
}

/// What a button for a choice says: an action, or a kind of piece, by the label the rules give
/// it, anything else by its value.
pub fn choice_label(info: &GameInfo, choice: &Gesture) -> String {
    let named = match choice.kind.as_str() {
        "action" => info
            .actions
            .iter()
            .find(|a| a.id == choice.value)
            .map(|a| a.label.as_str()),
        "piece" => info
            .pieces
            .iter()
            .find(|p| p.id == choice.value)
            .map(|p| p.label.as_str()),
        _ => None,
    }
    .filter(|l| !l.trim().is_empty());
    match named {
        Some(label) => label.to_string(),
        None => {
            let mut c = choice.value.chars();
            match c.next() {
                Some(first) => first.to_uppercase().chain(c).collect(),
                None => choice.kind.clone(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Request;
    use crate::net::api::{ActionDef, Board, LegalSelection, Selections};
    use crate::net::session::Snapshot;

    #[test]
    fn a_choice_is_labelled_by_its_action_or_its_value() {
        let info = GameInfo {
            id: "g".into(),
            name: "A game".into(),
            seats: vec![],
            board: Board {
                kind: "hex".into(),
                positions: vec![],
                boards: vec![],
                regions: Default::default(),
            },
            actions: vec![ActionDef {
                id: "swap".into(),
                label: "Swap sides".into(),
                kind: "swap".into(),
                hint: String::new(),
                impulse: String::new(),
            }],
            goals: vec![],
            pieces: vec![],
            counters: vec![],
            opening: None,
            reserves: Default::default(),
            cards: None,
            engine: String::new(),
            clients: Vec::new(),
            endings: Default::default(),
            start: None,
            preview: Default::default(),
            sample_view: None,
            display: None,
        };
        let g = |kind: &str, value: &str| Gesture {
            kind: kind.into(),
            value: value.into(),
        };
        assert_eq!(choice_label(&info, &g("action", "swap")), "Swap sides");
        assert_eq!(choice_label(&info, &g("action", "pass")), "Pass");
        assert_eq!(choice_label(&info, &g("piece", "stone")), "Stone");
        // A kind of piece the definition labels, by its label.
        let info = GameInfo {
            pieces: vec![
                serde_json::from_value(
                    serde_json::json!({"type": "dark-tree", "label": "Dark Tree"}),
                )
                .unwrap(),
            ],
            ..info
        };
        assert_eq!(choice_label(&info, &g("piece", "dark-tree")), "Dark Tree");
        assert_eq!(choice_label(&info, &g("count", "3")), "3");
    }

    /// A made-up game with named positions, labelled actions and pieces, for words.
    fn worded() -> GameInfo {
        let json = serde_json::json!({
            "id": "made-up", "name": "A made-up game", "seats": [],
            "board": {"kind": "explicit", "positions": [
                {"id": "north-vale", "x": 0, "y": 0, "name": "North Vale"},
                {"id": "south-vale", "x": 1, "y": 0, "name": "South Vale"},
                {"id": "c3", "x": 2, "y": 0}
            ]},
            "actions": [
                {"id": "march", "type": "ruleset", "label": "Move"},
                {"id": "call", "type": "ruleset", "label": "Call Monster"},
                {"id": "call-imp", "type": "ruleset", "label": "Call Imp"},
                {"id": "raise", "type": "ruleset", "label": "Raise Soldier"},
                {"id": "raid", "type": "ruleset", "label": "Raid",
                 "impulse": "Choose a vale to raid."},
                {"id": "vs-red", "type": "ruleset", "label": "The Red"},
                {"id": "learn-second-wind", "type": "ruleset", "label": "Second Wind"},
                {"id": "learn-wind-2", "type": "ruleset", "label": "The Later Wind"}
            ],
            "pieces": [
                {"type": "soldier", "label": "Foot Soldier"},
                {"type": "imp", "label": "Imp"}
            ]
        });
        serde_json::from_value(json).expect("a game's definition")
    }

    #[test]
    fn a_move_is_said_in_the_games_words_not_its_notation() {
        let info = worded();
        let g = |kind: &str, value: &str| Gesture {
            kind: kind.into(),
            value: value.into(),
        };
        let sel = |action: &str,
                   piece: Option<&str>,
                   from: Option<&str>,
                   to: Option<&str>,
                   gestures: Vec<Gesture>| LegalSelection {
            notation: "never shown".into(),
            action: action.into(),
            piece: piece.map(Into::into),
            from: from.map(Into::into),
            to: to.map(Into::into),
            gestures,
            ..Default::default()
        };
        let position = Position::default();
        let said = |s: &LegalSelection| selection_words(&info, &position, s);
        // A piece moved: the action's label, the piece, from and to by their names.
        let moved = sel(
            "march",
            Some("soldier"),
            Some("north-vale"),
            Some("south-vale"),
            vec![
                g("pos", "north-vale"),
                g("piece", "soldier"),
                g("pos", "south-vale"),
            ],
        );
        assert_eq!(said(&moved), "Move: Foot Soldier, North Vale to South Vale");
        // Placed by an action whose label names it already: the choice's label, not the action's.
        let called = sel(
            "call",
            Some("imp"),
            None,
            Some("south-vale"),
            vec![g("action", "call-imp"), g("pos", "south-vale")],
        );
        assert_eq!(said(&called), "Call Imp: South Vale");
        let raised = sel(
            "raise",
            Some("soldier"),
            None,
            Some("c3"),
            vec![g("action", "raise"), g("pos", "c3")],
        );
        assert_eq!(
            said(&raised),
            "Raise Soldier: c3",
            "a position with no name by its id"
        );
        // Another choice by its label, after where.
        let raid = sel(
            "raid",
            None,
            None,
            Some("north-vale"),
            vec![
                g("action", "raid"),
                g("pos", "north-vale"),
                g("action", "vs-red"),
            ],
        );
        assert_eq!(said(&raid), "Raid: North Vale, The Red");
        // An action the definition does not label, by its id; a piece that stays where it is.
        let stays = sel(
            "step-off",
            Some("soldier"),
            Some("north-vale"),
            Some("north-vale"),
            vec![g("pos", "north-vale")],
        );
        assert_eq!(said(&stays), "Step off: Foot Soldier, North Vale");
        let done = sel("done", None, None, None, vec![g("action", "done")]);
        assert_eq!(said(&done), "Done");
        // A "piece" that is no piece of the game, and that the choice's label says already.
        let learned = sel(
            "learn",
            Some("second-wind"),
            None,
            None,
            vec![g("action", "learn-second-wind")],
        );
        assert_eq!(said(&learned), "Second Wind");
        // Nor where the label says it in words of its own.
        let raided = sel(
            "learn",
            Some("wind-2"),
            None,
            Some("north-vale"),
            vec![g("action", "learn-wind-2"), g("pos", "north-vale")],
        );
        assert_eq!(said(&raided), "The Later Wind: North Vale");
        // A choice the view labels.
        let viewed = Position {
            ext: serde_json::json!({"view": {"labels": {"team-2": "Ann and Bo"}}}),
            ..Position::default()
        };
        let team = sel("team", None, None, None, vec![g("action", "team-2")]);
        assert_eq!(selection_words(&info, &viewed, &team), "Ann and Bo");
        assert_eq!(
            move_words(&info, &position, &[moved.clone(), done.clone()], &[]),
            "Move: Foot Soldier, North Vale to South Vale; Done"
        );
        // A choice that only ends a part of the move is not said among the rest of it.
        let ends = [done.gestures[0].value.clone()];
        assert_eq!(
            move_words(&info, &position, &[moved, done.clone()], &ends),
            "Move: Foot Soldier, North Vale to South Vale"
        );
        assert_eq!(move_words(&info, &position, &[done], &ends), "Done");
    }

    #[test]
    fn the_move_before_it_is_sent_and_an_action_chosen_are_said_in_words() {
        let info = worded();
        let raid = |at: &str| LegalSelection {
            notation: format!("raid@{at}"),
            action: "raid".into(),
            to: Some(at.into()),
            gestures: vec![
                Gesture {
                    kind: "action".into(),
                    value: "raid".into(),
                },
                Gesture::pos(at),
            ],
            ..Default::default()
        };
        let pass = LegalSelection {
            notation: "pass".into(),
            action: "pass".into(),
            gestures: vec![Gesture {
                kind: "action".into(),
                value: "pass".into(),
            }],
            ..Default::default()
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![raid("north-vale"), raid("south-vale"), pass],
            complete: false,
            may_end: false,
            state: None,
        });
        assert_eq!(chosen_asks(&info, &turn), None, "nothing chosen yet");
        turn.gesture(&Gesture {
            kind: "action".into(),
            value: "raid".into(),
        });
        // The action's own question once it is chosen, not a word of anything in hand.
        let told = Told {
            named: String::new(),
            chosen: chosen_asks(&info, &turn).map(String::from),
            opened: None,
            ends: None,
        };
        assert_eq!(told.chosen.as_deref(), Some("Choose a vale to raid."));
        assert_eq!(
            hint(&turn, Some("Choose an action."), &[], "Submit", &told),
            "Choose a vale to raid."
        );
        // Without its words, where to click: nothing is in hand.
        assert_eq!(
            hint(&turn, None, &[], "Submit", &Told::default()),
            "Click where to play."
        );
        // The move whole: asked about in words.
        turn.gesture(&Gesture::pos("south-vale"));
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec!["raid@south-vale".into()],
            options: vec![],
            complete: true,
            may_end: false,
            state: None,
        });
        assert_eq!(turn.stage, Stage::Ready);
        let told = Told {
            named: move_words(&info, &Position::default(), &turn.made, &[]),
            chosen: chosen_asks(&info, &turn).map(String::from),
            opened: None,
            ends: None,
        };
        assert_eq!(
            hint(&turn, None, &[], "Submit", &told),
            "Submit Raid: South Vale?"
        );
        assert_eq!(
            hint(&turn, None, &[], "Submit", &Told::default()),
            "Submit raid@south-vale?",
            "the notation where there are no words"
        );
        // Sent by the tile that ends the turn, where it is that one's to send.
        let told = Told {
            ends: Some("End Turn".into()),
            ..told
        };
        assert_eq!(
            hint(&turn, None, &[], "Submit", &told),
            "Raid: South Vale. End Turn?"
        );
    }

    #[test]
    fn actions_opened_on_the_action_panel_are_said_before_anything_is_clicked() {
        let info = worded();
        let march = |from: &str, to: &str| LegalSelection {
            notation: format!("march:{from}>{to}"),
            action: "march".into(),
            from: Some(from.into()),
            to: Some(to.into()),
            piece: Some("soldier".into()),
            gestures: vec![
                Gesture::pos(from),
                Gesture::piece("soldier"),
                Gesture::pos(to),
            ],
            ..Default::default()
        };
        let raid = LegalSelection {
            notation: "raid@north-vale".into(),
            action: "raid".into(),
            to: Some("north-vale".into()),
            gestures: vec![Gesture::pos("north-vale")],
            ..Default::default()
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![march("north-vale", "south-vale"), raid],
            complete: false,
            may_end: false,
            state: None,
        });
        assert_eq!(opened_asks(&info, &turn), None, "nothing opened");
        // Moves opened: a click picks a piece up.
        turn.prefer = vec!["march".into()];
        assert_eq!(opened_asks(&info, &turn), Some(MOVE_HINT));
        let told = Told {
            opened: opened_asks(&info, &turn).map(String::from),
            ..Told::default()
        };
        assert_eq!(
            hint(&turn, Some("Choose an action."), &[], "Submit", &told),
            MOVE_HINT
        );
        // An action the definition asks a question for: its question.
        turn.prefer = vec!["raid".into()];
        assert_eq!(opened_asks(&info, &turn), Some("Choose a vale to raid."));
        // Once something is clicked, not any more.
        turn.gesture(&Gesture::pos("north-vale"));
        assert_eq!(opened_asks(&info, &turn), None);
    }

    #[test]
    fn the_player_is_told_what_the_server_asks_until_they_choose_something() {
        let option = |hex: &str, tile: &str| LegalSelection {
            notation: format!("tile:{tile}@{hex}"),
            action: "tile".into(),
            to: Some(hex.into()),
            from: None,
            piece: Some(tile.into()),
            aim: None,
            gestures: vec![
                Gesture::pos(hex),
                Gesture {
                    kind: "action".into(),
                    value: format!("tile-{tile}"),
                },
            ],
            captures: Vec::new(),
            converts_to: Default::default(),
            puts: None,
            path: Vec::new(),
        };
        let mut turn = Turn::new(1);
        let asking = hint(
            &turn,
            Some("Choose a Court."),
            &[],
            "Play",
            &Told::default(),
        );
        assert_eq!(
            asking, "",
            "nothing while the server is asked what may be played"
        );
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![
                option("b3", "green"),
                option("b3", "red"),
                option("c3", "green"),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        let said = Some("Choose where to lay a tile.");
        assert_eq!(
            hint(&turn, said, &[], "Play", &Told::default()),
            "Choose where to lay a tile."
        );
        // A game that says nothing gets the generic words.
        assert_eq!(
            hint(&turn, None, &[], "Play", &Told::default()),
            "Click where to play."
        );
        // Once the player has chosen something, how to go on from there: the server's words were
        // for the position, not for the half-made move.
        turn.gesture(&Gesture::pos("b3"));
        assert_eq!(
            hint(&turn, said, &[], "Play", &Told::default()),
            "Choose below."
        );
    }

    #[test]
    fn the_player_is_told_a_piece_may_be_clicked_or_dragged() {
        let step = |from: &str, to: &str| LegalSelection {
            notation: format!("{from}-{to}"),
            action: "step".into(),
            from: Some(from.into()),
            to: Some(to.into()),
            gestures: vec![Gesture::pos(from), Gesture::pos(to)],
            ..Default::default()
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![step("a1", "a2"), step("a1", "a3")],
            complete: false,
            may_end: false,
            state: None,
        });
        assert_eq!(
            hint(&turn, None, &[], "Play", &Told::default()),
            "Select a piece to move."
        );
        turn.gesture(&Gesture::pos("a1"));
        assert_eq!(
            hint(&turn, None, &[], "Play", &Told::default()),
            "Select destination."
        );
    }

    #[test]
    fn a_score_sheet_has_ten_frames_with_the_marks_and_totals_the_view_gives() {
        let sheet = serde_json::json!({
            "frame": 2, "ball": 1, "total": 9,
            "frames": [{"marks": ["7", "2"], "total": 9}, {"marks": []}]
        });
        let all = frames(&sheet);
        assert_eq!(all.len(), 10);
        assert_eq!(all[0].marks, ["7", "2"]);
        assert_eq!(all[0].total, Some(9));
        assert!(!all[0].current && all[1].current, "the frame being played");
        assert_eq!((all[1].total, all[9].number), (None, 10));
        assert!(all[2..].iter().all(|f| f.marks.is_empty() && !f.current));
        assert_eq!(frames(&serde_json::Value::Null).len(), 10, "nothing played");
    }

    #[test]
    fn what_the_view_draws_on_the_table_is_no_button_and_the_hint_says_where_to_click() {
        let act = |v: &str| Gesture {
            kind: "action".into(),
            value: v.into(),
        };
        let option = |gestures: &[&str]| LegalSelection {
            notation: gestures.join(" "),
            action: "patience".into(),
            gestures: gestures.iter().map(|g| act(g)).collect(),
            ..LegalSelection::default()
        };
        let drawn = ["from-", "to-", "draw", "recycle", "deal"];
        let (buttons, on_table) =
            on_panel(vec![act("from-t1-1"), act("draw"), act("finish")], &drawn);
        assert_eq!(buttons, [act("finish")], "only what is not drawn");
        assert!(on_table);
        assert_eq!(on_panel(vec![act("swap")], &[]), (vec![act("swap")], false));

        let mut turn = Turn::new(1);
        turn.clicks_only = true;
        turn.answered(Selections {
            seat: 1,
            ply: 0,
            made: vec![],
            options: vec![option(&["from-t1-1", "to-t2"]), option(&["draw"])],
            complete: false,
            may_end: false,
            state: None,
        });
        assert_eq!(
            hint(&turn, None, &drawn, "Play", &Told::default()),
            "Click what to move."
        );
        assert_eq!(
            hint(
                &turn,
                Some("Click a card."),
                &drawn,
                "Play",
                &Told::default()
            ),
            "Click a card."
        );
        turn.gesture(&act("from-t1-1"));
        assert_eq!(
            hint(
                &turn,
                Some("Click a card."),
                &drawn,
                "Play",
                &Told::default()
            ),
            "Click where it goes; a right-click puts it back."
        );
    }

    #[test]
    fn the_watch_asked_for_starts_once_the_server_is_there() {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .init_resource::<WatchStatus>()
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(WatchOnStart(Some(Target::Room("AB12CD".into()))))
            .add_systems(
                Update,
                watch_on_start.run_if(resource_changed::<ServerStatus>),
            );
        app.update();
        assert!(requests.try_recv().is_err(), "not before it is connected");

        app.world_mut().resource_mut::<ServerStatus>().connection = Connection::Ready(Snapshot {
            server: "http://127.0.0.1:8080".into(),
            version: "x".into(),
            api_version: "1.8.0".into(),
            defs: vec![],
            games: vec![],
            own: vec![],
            account: None,
            session_ended: false,
        });
        app.update();
        match requests.try_recv() {
            Ok(Request::Watch { target, .. }) => assert_eq!(target, Target::Room("AB12CD".into())),
            other => panic!("{other:?}"),
        }
        // A reconnection later does not start it again.
        app.world_mut().resource_mut::<ServerStatus>().set_changed();
        app.update();
        assert!(requests.try_recv().is_err());
        assert!(app.world().resource::<WatchStatus>().is_watching());
    }

    #[test]
    fn the_panel_counts_for_each_seat_what_the_games_look_names_in_the_looks_order() {
        let appearances = Appearances(vec![
            crate::appearance::Appearance::parse(
                "games = [\"g\"]\n[panel]\ncounters = [\"tricks\", \"score\", \"none\"]",
            )
            .unwrap(),
        ]);
        let mut table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                ..GameInfo::default()
            },
            game: serde_json::from_str(r#"{"game_def_id":"g","status":"active","seats":[]}"#)
                .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{},"ext":{"view":{"seats":{"2":{"counters":[
                    {"id":"score","label":"Points","value":-6},
                    {"id":"tricks","label":"Tricks","value":2}]}}}}},
                    "status":"active","move_seq":4}"#,
            )
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        let shown = |table: &crate::table::Table, seat: u32| {
            counts(&table.info.id, &table.state.state, &appearances, seat)
        };
        assert_eq!(shown(&table, 2), "Tricks 2  ·  Points -6");
        assert_eq!(shown(&table, 1), "", "a seat the view counts nothing for");
        // While a move is built, what its selections so far leave, as the server previews it.
        let mut watch = WatchStatus::default();
        watch.table = Some(table.clone());
        let spend = LegalSelection {
            notation: "spend".into(),
            action: "spend".into(),
            gestures: vec![Gesture {
                kind: "action".into(),
                value: "spend".into(),
            }],
            ..Default::default()
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 2,
            ply: 0,
            made: vec![],
            options: vec![spend.clone()],
            complete: false,
            may_end: false,
            state: None,
        });
        turn.gesture(&spend.gestures[0]);
        turn.answered(Selections {
            seat: 2,
            ply: 0,
            made: vec!["spend".into()],
            options: vec![spend],
            complete: false,
            may_end: false,
            state: serde_json::from_str(
                r#"{"cells":{},"ext":{"view":{"seats":{"2":{"counters":[
                    {"id":"score","label":"Points","value":-9},
                    {"id":"tricks","label":"Tricks","value":2}]}}}}}"#,
            )
            .unwrap(),
        });
        watch.turn = Some(turn);
        let previewed = watch.shown().expect("a table");
        assert_eq!(
            counts("g", previewed, &appearances, 2),
            "Tricks 2  ·  Points -9"
        );
        table.info.id = "other".into();
        assert_eq!(shown(&table, 2), "", "a game with no look");
    }

    /// A detail of kind `seat` reads as its label, the seat's dots and the seat's label; one of a
    /// kind this client does not know, or naming a seat the game lacks, is left out whole.
    #[test]
    fn the_panel_says_a_seats_details_of_the_kinds_it_knows() {
        let seats: Vec<crate::net::api::SeatDef> = serde_json::from_str(
            r#"[{"seat":1,"color":"n","label":"North"},{"seat":2,"color":"e","label":"East"},
                {"seat":3,"color":"s","label":"South"}]"#,
        )
        .unwrap();
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                seats,
                ..GameInfo::default()
            },
            game: serde_json::from_str(r#"{"game_def_id":"g","status":"active","seats":[]}"#)
                .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{},"ext":{"view":{"seats":{"1":{
                    "counters":[{"id":"score","label":"Points","value":3}],
                    "details":[
                        {"id":"smell","label":"Smell","kind":"smell","smell":"roses"},
                        {"id":"across","label":"Across","kind":"seat","seat":3},
                        {"id":"ghost","label":"Ghost","kind":"seat","seat":9},
                        {"id":"blank","label":" ","kind":"seat","seat":2},
                        {"id":"partner","label":"Partner","kind":"seat"}]}}}}},
                    "status":"active","move_seq":4}"#,
            )
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        let lines = details(&table, 1);
        assert_eq!(
            lines,
            [vec![
                Said::words("Across:"),
                Said::Seat(3),
                Said::words("South")
            ]]
        );
        assert_eq!(crate::table::words(&lines[0]), "Across:South");
        assert!(details(&table, 2).is_empty(), "a seat with no details");
    }

    /// A seat's pieces and rows are its card, in the view's order, and no line of the panel's.
    #[test]
    fn a_seats_pieces_and_rows_are_its_card_and_not_its_lines() {
        let seats: Vec<crate::net::api::SeatDef> = serde_json::from_str(
            r#"[{"seat":1,"color":"n","label":"North"},{"seat":2,"color":"s","label":"South"}]"#,
        )
        .unwrap();
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                seats,
                ..GameInfo::default()
            },
            game: serde_json::from_str(r#"{"game_def_id":"g","status":"active","seats":[]}"#)
                .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{},"ext":{"view":{"seats":{"1":{
                    "details":[
                        {"id":"books","label":"Books","kind":"rows","rows":[
                            {"text":"Read","done":true},{"text":"Unread","done":false},
                            {"text":"Plain"}]},
                        {"id":"across","label":"Across","kind":"seat","seat":2},
                        {"id":"pool","label":"Pool","kind":"pieces","pieces":[
                            {"piece":"pawn","color":"n","count":0,"of":4},
                            {"piece":"pawn","color":"s","count":1}]}]}}}}},
                    "status":"active","move_seq":4}"#,
            )
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        assert_eq!(details(&table, 1).len(), 1, "only the seat is a line");
        let card = card_details(&table, 1);
        let [
            SeatDetail::Rows { label: books, rows },
            SeatDetail::Pieces {
                label: pool,
                pieces,
            },
        ] = card.as_slice()
        else {
            panic!("the card is the rows, then the pieces: {card:?}");
        };
        assert_eq!((books.as_str(), pool.as_str()), ("Books", "Pool"));
        let marks: Vec<Option<bool>> = rows.iter().map(|r| r.done).collect();
        assert_eq!(marks, [Some(true), Some(false), None]);
        let counts: Vec<(&str, u32, Option<u32>)> = pieces
            .iter()
            .map(|p| (p.color.as_str(), p.count, p.of))
            .collect();
        assert_eq!(counts, [("n", 0, Some(4)), ("s", 1, None)]);
        assert!(card_details(&table, 2).is_empty(), "a seat with no card");
    }

    /// The panel is drawn again when an icon of the action panel is opened, which changes what
    /// the player is asked without changing the game watched.
    #[test]
    fn the_panel_is_drawn_again_when_an_icon_is_opened() {
        #[derive(Resource, Default)]
        struct Drawn(u32);
        let mut app = App::new();
        app.init_resource::<WatchStatus>()
            .init_resource::<VoiceChat>()
            .init_resource::<ChatButton>()
            .init_resource::<Steps>()
            .init_resource::<Downloads>()
            .init_resource::<SeatCards>()
            .init_resource::<crate::action_panel::PanelAim>()
            .init_resource::<Aside>()
            .init_resource::<PanelOnSlate>()
            .init_resource::<Drawn>()
            .add_systems(Update, (|mut d: ResMut<Drawn>| d.0 += 1).run_if(redraw));
        app.update();
        app.update();
        assert_eq!(
            app.world().resource::<Drawn>().0,
            1,
            "once, then only on a change"
        );
        app.world_mut()
            .resource_mut::<crate::action_panel::PanelAim>()
            .set_changed();
        app.update();
        assert_eq!(app.world().resource::<Drawn>().0, 2);
    }

    /// One seat's card is open at a time: opening another closes it, its button again closes
    /// it, and none is open in a room opened since.
    #[test]
    fn one_seats_card_is_open_at_a_time() {
        let mut app = App::new();
        app.init_resource::<SeatCards>();
        let toggle = |app: &mut App, room: &str, seat: u32| {
            let button = app
                .world_mut()
                .spawn((
                    CardToggle {
                        room: room.into(),
                        seat,
                    },
                    observe(toggle_card),
                ))
                .id();
            app.world_mut().trigger(Activate { entity: button });
        };
        let open = |app: &App, room: &str, seat: u32| {
            app.world().resource::<SeatCards>().is_open(room, seat)
        };
        toggle(&mut app, "AB12CD", 2);
        assert!(open(&app, "AB12CD", 2));
        toggle(&mut app, "AB12CD", 3);
        assert!(open(&app, "AB12CD", 3) && !open(&app, "AB12CD", 2));
        assert!(!open(&app, "ZZ99ZZ", 3), "another room's seat 3");
        toggle(&mut app, "AB12CD", 3);
        assert!(!open(&app, "AB12CD", 3));
    }

    /// The panel reaches a margin above the window's bottom, and shows something in a window
    /// too low for that.
    #[test]
    fn the_panel_ends_a_margin_above_the_bottom() {
        assert_eq!(tallest(720.0), 720.0 - 16.0 - 16.0);
        assert_eq!(tallest(100.0), 120.0);
    }

    #[test]
    fn the_panel_counts_what_is_left_in_a_games_bag_as_the_view_does() {
        let appearances = Appearances(vec![
            crate::appearance::Appearance::parse(
                "games = [\"g\"]\n[bag]\nmaterial = \"m\"\ncord = \"m\"\n\
                 [seats.red]\npaint = [0.8, 0.2, 0.1]\n[materials.m]\ntint = [0.5, 0.5, 0.5]",
            )
            .unwrap(),
            crate::appearance::Appearance::parse("games = [\"plain\"]").unwrap(),
        ]);
        let mut table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                ..GameInfo::default()
            },
            game: serde_json::from_str(r#"{"game_def_id":"g","status":"active","seats":[]}"#)
                .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{},"ext":{"view":{"supply":[
                    {"piece":"ember","color":"red","count":28},
                    {"piece":"drop","color":"blue","count":0},
                    {"piece":"odd","color":"grey"}]}}},
                    "status":"active","move_seq":4}"#,
            )
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        // Each kind the view counts, in its order, in its color's paint: the look's, or the
        // standard one. A row with no count is left out.
        let held = in_bag(&table, &appearances);
        assert_eq!(held.len(), 2);
        assert_eq!(held[0], (Color::srgb(0.8, 0.2, 0.1), 28));
        assert_eq!(held[1].1, 0);
        // A game whose look has no bag counts none, whatever its view says.
        table.info.id = "plain".into();
        assert!(in_bag(&table, &appearances).is_empty());
        table.info.id = "other".into();
        assert!(in_bag(&table, &appearances).is_empty());
    }

    #[test]
    fn a_seat_of_two_colors_has_two_dots_and_a_choice_of_one_has_its_dot() {
        let appearances = Appearances(vec![
            crate::appearance::Appearance::parse(
                "games = [\"g\"]\n[seats.red]\npaint = [0.6, 0.2, 0.1]\n\
                 [seats.yellow]\npaint = [0.7, 0.5, 0.2]",
            )
            .unwrap(),
        ]);
        let seat = |seat: u32, color: &str, colors: &[&str]| crate::net::api::SeatDef {
            seat,
            color: color.into(),
            label: format!("Seat {seat}"),
            colors: colors.iter().map(|c| c.to_string()).collect(),
        };
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                seats: vec![seat(1, "red", &["red", "yellow"]), seat(2, "blue", &[])],
                ..GameInfo::default()
            },
            game: serde_json::from_str(r#"{"game_def_id":"g","status":"active","seats":[]}"#)
                .unwrap(),
            state: serde_json::from_str(r#"{"state":{"cells":{}},"status":"active","move_seq":0}"#)
                .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        let red = Color::srgb(0.6, 0.2, 0.1);
        let yellow = Color::srgb(0.7, 0.5, 0.2);
        assert_eq!(seat_paints(&table, &appearances, 1), [red, yellow]);
        assert_eq!(
            seat_paints(&table, &appearances, 2),
            [crate::look::seat_paint("blue", 2)],
            "a color the look does not paint: the standard look's"
        );
        assert!(seat_paints(&table, &appearances, 3).is_empty());
        let g = |kind: &str, value: &str| Gesture {
            kind: kind.into(),
            value: value.into(),
        };
        assert_eq!(
            choice_paint(&table, &appearances, &g("piece", "yellow")),
            Some(yellow)
        );
        assert_eq!(
            choice_paint(&table, &appearances, &g("piece", "queen")),
            None
        );
        assert_eq!(
            choice_paint(&table, &appearances, &g("action", "red")),
            None
        );
    }

    /// A made-up game of two seats, the first this client's, whose position's status is
    /// `status` (`waiting`, `active` or `finished`).
    fn table_at(status: &str) -> Table {
        table_of(status, 2)
    }

    /// A table of `seats` seats (two or three) in status `status`, this client the first.
    fn table_of(status: &str, seats: usize) -> Table {
        let defs = [
            r#"{"seat":1,"color":"n","label":"North"}"#,
            r#"{"seat":2,"color":"s","label":"South"}"#,
            r#"{"seat":3,"color":"e","label":"East"}"#,
        ];
        let sitting = [
            r#"{"seat":1,"color":"n","name":"Ann","yours":true}"#,
            r#"{"seat":2,"color":"s","bot":"b1"}"#,
            r#"{"seat":3,"color":"e","bot":"b1"}"#,
        ];
        let defs: Vec<crate::net::api::SeatDef> =
            serde_json::from_str(&format!("[{}]", defs[..seats].join(","))).unwrap();
        let sitting = sitting[..seats].join(",");
        let game = if status == "finished" {
            "active"
        } else {
            status
        };
        Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: defs,
                ..GameInfo::default()
            },
            game: serde_json::from_str(&format!(
                r#"{{"game_def_id":"g","status":"{game}","seats":[{sitting}]}}"#
            ))
            .unwrap(),
            state: serde_json::from_str(&format!(
                r#"{{"state":{{"cells":{{}}}},"status":"{status}","move_seq":4,"impulse_seat":2}}"#
            ))
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        })
    }

    /// The game's panel for a watch of a game with look `look`, as `watch` makes it: whether it
    /// shows, whether it stands aside, and its words.
    fn card(look: &str, watch: impl FnOnce(&mut WatchStatus)) -> (bool, bool, Vec<String>) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .insert_resource(UiFonts::for_test())
            .insert_resource(Appearances(vec![
                crate::appearance::Appearance::parse(look).unwrap(),
            ]))
            .init_resource::<WatchStatus>()
            .init_resource::<VoiceChat>()
            .init_resource::<ChatButton>()
            .init_resource::<Steps>()
            .init_resource::<Downloads>()
            .init_resource::<SeatCards>()
            .init_resource::<PiecePictures>()
            .init_resource::<Aside>()
            .init_resource::<PanelOnSlate>()
            .init_resource::<crate::action_panel::PanelAim>()
            .add_systems(Startup, spawn_panel)
            .add_systems(Update, (stand_aside, rebuild.run_if(redraw)).chain());
        {
            let mut watching = app.world_mut().resource_mut::<WatchStatus>();
            watching.target = Some(Target::Room("AB12CD".into()));
            watch(&mut watching);
        }
        app.update();
        let mut panel = app.world_mut().query_filtered::<&Node, With<GamePanel>>();
        let shown = panel.single(app.world()).unwrap().display != Display::None;
        let aside = app.world().resource::<Aside>().0;
        let mut texts = app.world_mut().query::<&Text>();
        let words = texts.iter(app.world()).map(|t| t.0.clone()).collect();
        (shown, aside, words)
    }

    const BOARDED: &str = "games = [\"g\"]\n[status]\n";
    const UNBOARDED: &str = "games = [\"g\"]\n";

    /// A game whose look has a status board has no card on the left while it is played: the
    /// status board, its tabs, the action panel and the escape menu say and do what it did. Any
    /// other game keeps its card.
    #[test]
    fn the_card_stands_aside_while_a_game_with_a_status_board_is_played() {
        let (shown, aside, words) = card(BOARDED, |w| w.table = Some(table_at("active")));
        assert!(!shown && aside, "{words:?}");
        assert!(words.is_empty(), "nothing drawn: {words:?}");
        let (shown, aside, words) = card(UNBOARDED, |w| w.table = Some(table_at("active")));
        assert!(shown && !aside);
        assert!(words.iter().any(|w| w == "A game"), "{words:?}");
        assert!(words.iter().any(|w| w == "Back to the games"), "{words:?}");
    }

    /// Outside play, the card shows for a game with a status board too, with what only it says:
    /// the game opening, the lobby before the start, a problem with the watch, and the end.
    #[test]
    fn outside_play_the_card_has_its_words_and_the_way_back() {
        let has = |words: &[String], wanted: &str| words.iter().any(|w| w.contains(wanted));
        // Opening: what it waits for.
        let (shown, _, words) = card(BOARDED, |_| {});
        assert!(shown && has(&words, "Opening the game"), "{words:?}");
        // The lobby: its seats and its buttons.
        let (shown, aside, words) = card(BOARDED, |w| w.table = Some(table_at("waiting")));
        assert!(shown && !aside);
        assert!(has(&words, "Before the game starts"), "{words:?}");
        assert!(has(&words, "Back to the games"));
        // A problem with the watch while it is played: said, with the way back, and nothing of
        // the turn, the chat or the moves, which have their own homes.
        let (shown, aside, words) = card(BOARDED, |w| {
            w.table = Some(table_at("active"));
            w.problem = Some(crate::net::session::Problem::Unreachable("gone".into()));
        });
        assert!(shown && !aside, "{words:?}");
        assert!(has(&words, "Back to the games"), "{words:?}");
        assert!(!has(&words, "Chat") && !has(&words, "Resign"), "{words:?}");
        // The end: the result, and what to do next.
        let (shown, aside, words) = card(BOARDED, |w| w.table = Some(table_at("finished")));
        assert!(shown && !aside);
        assert!(has(&words, "Play again"), "{words:?}");
        assert!(has(&words, "Back to the games"), "{words:?}");
    }

    /// The moves (*Show again*) and the call of a game whose look has a status board are on the
    /// board's tabs, so its card has none of them at the end or in the lobby; any other game's
    /// card keeps them.
    #[test]
    fn the_card_leaves_the_moves_and_the_call_to_the_boards_tabs() {
        let has = |words: &[String], wanted: &str| words.iter().any(|w| w.contains(wanted));
        // Three seats, the others' moves since the player's: something to show again.
        let ended = || {
            let mut table = table_of("finished", 3);
            table.set_moves(crate::moves::MoveRecord::list(&serde_json::json!([
                {"seq": 1, "ply": 1, "seat": 1, "to": "a1", "notation": "a1"},
                {"seq": 2, "ply": 2, "seat": 2, "to": "a2", "notation": "a2"},
                {"seq": 3, "ply": 3, "seat": 3, "to": "a3", "notation": "a3"},
                {"seq": 4, "ply": 4, "seat": 2, "to": "a4", "notation": "a4"}
            ])));
            assert_eq!(table.since().list.len(), 3);
            table
        };
        let (shown, _, words) = card(UNBOARDED, |w| w.table = Some(ended()));
        assert!(shown && has(&words, "Show again"), "{words:?}");
        assert!(has(&words, "Voice chat"), "{words:?}");
        let (shown, _, words) = card(BOARDED, |w| w.table = Some(ended()));
        assert!(shown && has(&words, "Play again"), "{words:?}");
        assert!(!has(&words, "Show again"), "{words:?}");
        assert!(!has(&words, "Voice chat"), "{words:?}");
        let (shown, _, words) = card(BOARDED, |w| w.table = Some(table_of("waiting", 3)));
        assert!(shown && has(&words, "Before the game starts"), "{words:?}");
        assert!(!has(&words, "Voice chat"), "{words:?}");
    }

    /// On the slate in a hand the panel is as wide as that, over its foot, and the chat covers it.
    #[test]
    fn the_panel_fills_the_slate_and_the_window_has_it_as_it_was() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<PanelOnSlate>()
            .init_resource::<OnFace>()
            .init_resource::<ChatButton>()
            .init_resource::<Steps>()
            .add_systems(Startup, spawn_panel)
            .add_systems(Update, fit_panel);
        let is = |app: &mut App| {
            app.update();
            let mut panel = app.world_mut().query_filtered::<&Node, With<GamePanel>>();
            let node = panel.single(app.world()).unwrap();
            (node.left, node.top, node.width, node.max_height)
        };
        let window = (px(MARGIN), px(MARGIN), px(WIDTH), Val::Auto);
        assert_eq!(is(&mut app), window);
        app.insert_resource(PanelOnSlate(true))
            .insert_resource(OnFace(Some(Vec2::new(640.0, 960.0))));
        let tall = px(960.0 - FACE_FOOT);
        assert_eq!(is(&mut app), (px(0), px(0), px(640), tall));
        app.insert_resource(PanelOnSlate(false));
        assert_eq!(is(&mut app), window);
    }

    /// The words the card says of the player's turn are what the action panel's plaque says
    /// where the card stands aside: one reading of them.
    #[test]
    fn the_cards_turn_words_are_the_plaques() {
        let table = table_at("active");
        let appearances = Appearances(vec![crate::appearance::Appearance::parse(BOARDED).unwrap()]);
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![LegalSelection {
                notation: "a".into(),
                action: "place".into(),
                gestures: vec![Gesture::pos("a")],
                ..Default::default()
            }],
            complete: false,
            may_end: false,
            state: None,
        });
        let words = turn_words(&table, &turn, &appearances);
        assert_eq!(words.hint, "Click where to play.");
        let mut world = World::new();
        world.commands().spawn(Node::default()).with_children(|p| {
            your_turn(p, &UiFonts::for_test(), (&table, &turn), &appearances, true);
        });
        world.flush();
        let mut texts = world.query::<&Text>();
        let said: Vec<String> = texts.iter(&world).map(|t| t.0.clone()).collect();
        assert!(said.contains(&words.hint), "{said:?}");
    }

    /// A game whose look has a status board leaves its seats' lines (and their counters) to it,
    /// keeping its name and what the turn asks; any other game has them on the panel.
    #[test]
    fn the_panel_leaves_the_seats_to_a_status_board() {
        let seats: Vec<crate::net::api::SeatDef> = serde_json::from_str(
            r#"[{"seat":1,"color":"n","label":"North"},{"seat":2,"color":"s","label":"South"}]"#,
        )
        .unwrap();
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats,
                ..GameInfo::default()
            },
            game: serde_json::from_str(
                r#"{"game_def_id":"g","status":"active",
                    "seats":[{"seat":1,"color":"n","name":"Ann","yours":true}]}"#,
            )
            .unwrap(),
            state: serde_json::from_str(
                r#"{"state":{"cells":{},"ext":{"view":{"seats":{"1":{
                    "counters":[{"id":"score","label":"Points","value":3}]}}}}},
                    "status":"active","move_seq":4,"impulse_seat":2}"#,
            )
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        });
        let words = |look: &str| -> Vec<String> {
            let appearances =
                Appearances(vec![crate::appearance::Appearance::parse(look).unwrap()]);
            let mut world = World::new();
            let fonts = UiFonts::for_test();
            let cards = SeatCards::default();
            world.commands().spawn(Node::default()).with_children(|p| {
                let shown = &table.state.state;
                let mut picture = |_: &str| Handle::default();
                game(
                    p,
                    &fonts,
                    (&table, shown),
                    &appearances,
                    &cards,
                    &mut picture,
                );
            });
            world.flush();
            let mut texts = world.query::<&Text>();
            texts.iter(&world).map(|t| t.0.clone()).collect()
        };
        let counted = "games = [\"g\"]\n[panel]\ncounters = [\"score\"]";
        let plain = words(counted);
        assert!(plain.iter().any(|w| w.contains("North")), "{plain:?}");
        assert!(plain.iter().any(|w| w == "Points 3"), "{plain:?}");
        let boarded = words(&format!(
            "{counted}\n[status]\n[[status.values]]\ncounter = \"score\""
        ));
        assert!(
            !boarded
                .iter()
                .any(|w| w.contains("North") || w.contains("Points")),
            "{boarded:?}"
        );
        assert!(
            boarded.iter().any(|w| w == "A game"),
            "its name stays: {boarded:?}"
        );
    }
}
