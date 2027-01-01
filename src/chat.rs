//! The chat of the game being watched: what was said before it was opened and as it goes on, and
//! a line to write in. The server keeps a game's latest lines, and sends each new one on the
//! game's socket (Bingle's ADR 0027).
//!
//! [`Log`] holds a chat's lines in order, each once, however they came (read, or pushed), and
//! which of them are read; no Bevy in it. The panel (in the column on the right, `side.rs`) draws
//! its list and its field apart, so a line that arrives neither moves the caret nor touches what
//! is being typed. The list follows the latest line unless it is scrolled up ([`Following`]).
//!
//! For a game with a status board, the chat is the board's chat tab instead
//! (`status_board::chat_page`), and the panel here stays closed: the log, the list and the
//! field are the same, the lines drawn in the board's art.
//!
//! **Names and messages are other people's words**: they are cut and cleaned as they arrive
//! ([`clean`]), drawn as plain text, a name and a message as a `Text` each so that neither
//! reorders the other, and never logged.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AutoFocus, FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, LineBreak};
use bevy::ui_widgets::{Activate, ScrollArea};

use crate::appearance::Appearances;
use crate::browser::{Action, button, buttons, chip, colors, line, seat_dots};
use crate::escape_menu::{self, EscapeMenu};
use crate::fonts::UiFonts;
use crate::friends::MESSAGE_MAX;
use crate::net::api::ChatLine;
use crate::net::session::Problem;
use crate::net::{Connection, Net, Request, ServerStatus, WatchStatus};
use crate::side::{self, OnFace, SideColumn};
use crate::sign_in::text_field;
use crate::status_board::chat_page::{self, BoardField, LineArt};
use crate::status_board::{Collapsed, OnBoard, on_board};
use crate::table::Table;
use crate::vr_panels::InHeadset;

/// The most lines held, as on Bingle's page.
const HELD: usize = 300;

/// The longest name shown, in characters (the server takes no longer one).
const NAME_MAX: usize = 64;

/// Opens and closes the chat.
const KEY: KeyCode = KeyCode::KeyT;

pub struct ChatPlugin {
    /// Open the chat of the first game opened (`--chat`).
    pub open: bool,
}

impl Plugin for ChatPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GameChat {
            open_at_start: self.open,
            ..default()
        })
        .init_resource::<ChatButton>()
        .add_systems(Startup, spawn_panel)
        .add_observer(on_chat_action)
        .add_systems(
            Update,
            (
                follow_game,
                toggle_on_key,
                show_panel,
                (
                    draw_list.run_if(resource_changed::<GameChat>.or_eager(bare_list)),
                    draw_foot.run_if(resource_changed::<GameChat>.or_eager(new_notice)),
                    empty_field.run_if(resource_changed::<GameChat>),
                ),
                follow_latest,
                tell_button,
            )
                .chain()
                .after(crate::side::one_at_a_time),
        )
        .add_systems(Last, keep_typed)
        .add_systems(
            PreUpdate,
            let_window_focus_go
                .after(bevy::input::InputSystems)
                .before(bevy::input_focus::InputFocusSystems::Dispatch),
        );
    }
}

/// The keyboard on the window itself is on nothing: Bevy puts it there at the start, until the
/// first click, and the keys of the panels (`keys_free`) would wait for that click.
fn let_window_focus_go(focus: Option<ResMut<InputFocus>>, windows: Query<(), With<Window>>) {
    if let Some(mut focus) = focus
        && focus.get().is_some_and(|e| windows.contains(e))
    {
        focus.clear();
    }
}

/// Another person's words as they may be shown: one line, with no control characters and none
/// that change the direction of what follows them, `most` characters at most.
pub fn clean(text: &str, most: usize) -> String {
    text.chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(most)
        .collect()
}

/// Words that are not the player's, cleaned (`clean`) and, where longer than `most` characters,
/// cut at a word's end before it with an ellipsis after: a line of a game's narration.
pub fn cut(text: &str, most: usize) -> String {
    let all = clean(text.trim(), usize::MAX);
    if all.chars().count() <= most {
        return all;
    }
    let kept: String = all.chars().take(most.saturating_sub(1)).collect();
    let kept = match kept.rfind(char::is_whitespace) {
        Some(end) if end > 0 => &kept[..end],
        _ => kept.as_str(),
    };
    format!(
        "{}…",
        kept.trim_end_matches(|c: char| c.is_whitespace() || ",;:.".contains(c))
    )
}

/// A chat's lines, oldest first, and how far they have been read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Log {
    lines: Vec<ChatLine>,
    /// The latest line read; `None` until the server has been asked once. What it knew then
    /// counts as read.
    read_to: Option<u64>,
}

impl Log {
    pub fn lines(&self) -> &[ChatLine] {
        &self.lines
    }

    /// Whether the server's record has been read.
    pub fn is_read(&self) -> bool {
        self.read_to.is_some()
    }

    /// The server's latest lines, oldest first. Older ones held stay when they run on into
    /// these, and go when some between may be missing; newer ones (pushed since) stay.
    pub fn read(&mut self, lines: Vec<ChatLine>) {
        let first = lines.iter().map(|l| l.id).min();
        let newest = lines.iter().map(|l| l.id).max();
        if let Some(first) = first
            && !self.lines.iter().any(|l| l.id == first)
        {
            self.lines.retain(|l| l.id > first);
        }
        for line in lines {
            self.push(line);
        }
        self.read_to.get_or_insert(newest.unwrap_or(0));
    }

    /// A line that arrived, kept in order unless it is there already.
    pub fn push(&mut self, line: ChatLine) {
        let Err(at) = self.lines.binary_search_by_key(&line.id, |l| l.id) else {
            return;
        };
        let line = ChatLine {
            name: clean(&line.name, NAME_MAX),
            text: clean(&line.text, MESSAGE_MAX),
            handle: clean(&line.handle, NAME_MAX),
            ..line
        };
        self.lines.insert(at, line);
        let over = self.lines.len().saturating_sub(HELD);
        self.lines.drain(..over);
    }

    /// The latest line read.
    pub fn read_to(&self) -> Option<u64> {
        self.read_to
    }

    /// Where a chat read before this one had got to, told before the first reading: what is
    /// newer than that counts as unread, and the rest as read.
    pub fn start_after(&mut self, id: u64) {
        self.read_to.get_or_insert(id);
    }

    /// Everything held has been seen.
    pub fn seen(&mut self) {
        if let Some(read_to) = &mut self.read_to {
            *read_to = self.lines.last().map_or(0, |l| l.id).max(*read_to);
        }
    }

    /// How many lines have not been read, but for one's own.
    pub fn unread(&self, own: impl Fn(&ChatLine) -> bool) -> usize {
        let Some(read_to) = self.read_to else {
            return 0;
        };
        self.lines
            .iter()
            .filter(|l| l.id > read_to && !own(l))
            .count()
    }
}

/// Who and where a chat is: it is forgotten when any of it changes.
#[derive(Debug, Clone, Default, PartialEq)]
struct Place {
    room: String,
    server: String,
    /// The account's handle, signed in.
    account: Option<String>,
}

/// The chat of the game being watched.
#[derive(Resource, Debug, Default)]
pub struct GameChat {
    place: Option<Place>,
    /// The watch it was last read for: one that opens the game again reads it again.
    watch: u64,
    log: Log,
    /// The panel shows.
    pub open: bool,
    /// What it is on is put away (`status_board/collapse.rs`): open or not, nobody reads it.
    out_of_sight: bool,
    open_at_start: bool,
    /// The message being written.
    writing: String,
    /// The message sent and not answered yet.
    sending: Option<String>,
    /// Enter was pressed in the field.
    entered: bool,
    /// What was sent is in the chat, and goes from the field.
    sent: bool,
    /// Why the last message was not sent.
    problem: Option<Problem>,
    /// Why the last reading failed.
    unread_problem: Option<Problem>,
    /// The seats this client holds, and the name it spoke under as a spectator: whose lines are
    /// its own.
    seats: Vec<u32>,
    spoke_as: Option<String>,
}

impl GameChat {
    /// Whether this is the chat of the game in `room`: a reply for another is dropped.
    pub fn is_in(&self, room: &str) -> bool {
        self.place.as_ref().is_some_and(|p| p.room == room)
    }

    /// The server's latest lines, or why they could not be read.
    pub fn read(&mut self, result: Result<Vec<ChatLine>, Problem>) {
        match result {
            Ok(lines) => {
                self.unread_problem = None;
                self.log.read(lines);
                self.look();
            }
            Err(problem) => self.unread_problem = Some(problem),
        }
    }

    /// Somebody said something.
    pub fn arrived(&mut self, line: ChatLine) {
        self.log.push(line);
        self.look();
    }

    /// The server answered a message sent. A refused one stays in the field.
    pub fn said(&mut self, result: Result<Box<ChatLine>, Problem>) {
        let sent = self.sending.take();
        match result {
            Ok(line) => {
                self.problem = None;
                if line.seat == 0 {
                    self.spoke_as = Some(clean(&line.name, NAME_MAX));
                }
                if sent.is_some_and(|s| s == self.writing.trim()) {
                    self.writing.clear();
                    self.sent = true;
                }
                self.arrived(*line);
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// Whether what the panel is on is put away.
    pub fn is_out_of_sight(&self) -> bool {
        self.out_of_sight
    }

    /// Puts what the panel is on away, or brings it back, and what was said meanwhile is read.
    pub fn put_out_of_sight(&mut self, away: bool) {
        self.out_of_sight = away;
        self.look();
    }

    /// With the panel open, and there to be seen, what is in it is read.
    fn look(&mut self) {
        if self.open && !self.out_of_sight {
            self.log.seen();
        }
    }

    /// What is in the field, typed and not sent.
    pub fn writing(&self) -> &str {
        &self.writing
    }

    /// How many lines have not been read, but for this client's own.
    pub fn unread(&self) -> usize {
        let account = self.place.as_ref().and_then(|p| p.account.as_deref());
        self.log.unread(|l| {
            self.seats.contains(&l.seat)
                || (!l.handle.is_empty() && Some(&*l.handle) == account)
                || (l.seat == 0 && self.spoke_as.as_ref() == Some(&l.name))
        })
    }

    /// Opens the chat, which reads it again, or closes it.
    pub fn show(&mut self, net: &Net, open: bool) {
        self.open = open;
        self.look();
        // What a server dropped, or a finished game's closed socket did not bring.
        if open && let Some(place) = &self.place {
            net.send(Request::Chat {
                room: place.room.clone(),
            });
        }
    }

    /// Sends the message written, for the seat this client plays, if it has one.
    fn send(&mut self, net: &Net, table: &Table) {
        let text = self.writing.trim().to_string();
        if text.is_empty() || self.sending.is_some() || !self.is_in(&table.room_code) {
            return;
        }
        net.send(Request::Say {
            room: table.room_code.clone(),
            player_name: table.yours().map(|s| s.name.clone()),
            seats: table.game.seats.clone(),
            text: text.clone(),
        });
        self.problem = None;
        self.sending = Some(text);
    }
}

/// What a button of the chat does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatAction {
    Toggle,
    Send,
}

/// The chat's button on the game's panel, which is drawn again only when this changes.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct ChatButton {
    shown: bool,
    open: bool,
    unread: usize,
}

impl ChatButton {
    /// Whether the game's panel has the button: not while the status board is the chat's
    /// place, nor in a headset with nowhere to show it.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Whether the chat is there, over the game's panel where both are on one face.
    pub fn covers(&self) -> bool {
        self.shown && self.open
    }

    /// Its words, with its key but on a slate in the hand.
    fn label(&self, on_slate: bool) -> String {
        let name = if on_slate { "Chat" } else { "Chat (T)" };
        match self.unread {
            0 => name.to_string(),
            n => format!("{name}  ·  {n}"),
        }
    }
}

/// The chat's button, on the game's panel.
pub fn draw_button(p: &mut ChildSpawnerCommands, f: &UiFonts, chat: &ChatButton, on_slate: bool) {
    if chat.shown() {
        p.spawn(buttons()).with_children(|row| {
            row.spawn(chip(
                f,
                &chat.label(on_slate),
                Action::Chat(ChatAction::Toggle),
                chat.open,
            ));
        });
    }
}

fn tell_button(
    chat: Res<GameChat>,
    (headset, face): (Option<Res<InHeadset>>, Option<Res<OnFace>>),
    on: Option<Res<OnBoard>>,
    mut button: ResMut<ChatButton>,
) {
    // In a headset nothing of the window is seen during a game but on the slate in a hand; and the
    // status board's tab stands for the button.
    let seen = side::is_seen(headset.as_deref(), face.as_deref());
    let shown = chat.place.is_some() && seen && !on_board(on.as_deref());
    button.set_if_neq(ChatButton {
        shown,
        open: chat.open,
        unread: if shown { chat.unread() } else { 0 },
    });
}

/// Keeps the chat the watched game's: read when the game opens, and opens again.
fn follow_game(
    net: Res<Net>,
    watching: Res<WatchStatus>,
    status: Res<ServerStatus>,
    mut chat: ResMut<GameChat>,
) {
    if !watching.is_changed() && !status.is_changed() {
        return;
    }
    // A test room is nobody's to talk in.
    let Some(table) = watching.table.as_ref().filter(|t| !t.test_room()) else {
        if chat.place.is_some() {
            *chat = GameChat::default();
        }
        return;
    };
    let place = Place {
        room: table.room_code.clone(),
        server: status.server.clone(),
        account: match &status.connection {
            Connection::Ready(snap) => snap.account.as_ref().map(|a| a.handle.clone()),
            // Connecting again: nobody has changed.
            _ => chat.place.as_ref().and_then(|p| p.account.clone()),
        },
    };
    let seats: Vec<u32> = table
        .game
        .seats
        .iter()
        .filter(|s| s.yours)
        .map(|s| s.seat)
        .collect();
    let entered = chat.place.as_ref() != Some(&place);
    if entered {
        let open = chat.open_at_start;
        *chat = GameChat {
            place: Some(place),
            open,
            ..default()
        };
    }
    if entered || chat.watch != watching.id() {
        // After the request that opens the game, and so after its socket: what is said in
        // between comes on that.
        let chat = chat.bypass_change_detection();
        chat.watch = watching.id();
        net.send(Request::Chat {
            room: table.room_code.clone(),
        });
    }
    if chat.seats != seats {
        chat.seats = seats;
    }
}

/// Whether a key that opens or works a panel may be pressed: alone, with no field focused and
/// the escape menu closed.
pub fn keys_free(
    keys: &ButtonInput<KeyCode>,
    focus: &InputFocus,
    menu: Option<&EscapeMenu>,
) -> bool {
    let other = [
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ];
    !keys.any_pressed(other) && focus.get().is_none() && escape_menu::closed(menu)
}

#[allow(clippy::too_many_arguments)]
fn toggle_on_key(
    keys: Res<ButtonInput<KeyCode>>,
    mut focus: ResMut<InputFocus>,
    menu: Option<Res<EscapeMenu>>,
    headset: Option<Res<InHeadset>>,
    net: Res<Net>,
    field: Query<Entity, With<WriteField>>,
    collapsed: Option<ResMut<Collapsed>>,
    mut chat: ResMut<GameChat>,
) {
    if !keys.just_pressed(KEY)
        || !keys_free(&keys, &focus, menu.as_deref())
        || headset.is_some_and(|h| h.0)
        || chat.place.is_none()
    {
        return;
    }
    // Open on a panel put away, it comes back with it, and the keyboard goes to its field.
    if let Some(mut collapsed) = collapsed.filter(|c| c.away() && chat.open) {
        collapsed.bring_back();
        if let Ok(field) = field.single() {
            focus.set(field, FocusCause::Navigated);
        }
        return;
    }
    let open = !chat.open;
    chat.show(&net, open);
}

fn on_chat_action(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    watching: Res<WatchStatus>,
    mut focus: ResMut<InputFocus>,
    field: Query<Entity, With<WriteField>>,
    mut chat: ResMut<GameChat>,
) {
    let Ok(Action::Chat(action)) = actions.get(activate.entity) else {
        return;
    };
    match action {
        ChatAction::Toggle => {
            let open = !chat.open;
            chat.show(&net, open);
        }
        ChatAction::Send => {
            if let Some(table) = &watching.table {
                chat.send(&net, table);
            }
            // The press took the keyboard from the field.
            if let Ok(field) = field.single() {
                focus.set(field, FocusCause::Navigated);
            }
        }
    }
}

/// Enter in the field sends.
pub(crate) fn on_write_key(mut key: On<FocusedInput<KeyboardInput>>, mut chat: ResMut<GameChat>) {
    if key.input.state == ButtonState::Pressed && key.input.logical_key == Key::Enter {
        key.propagate(false);
        chat.bypass_change_detection().entered = true;
    }
}

#[derive(Component)]
struct ChatPanel;

/// Where the lines are: the panel's list, or the status board's.
#[derive(Component)]
pub(crate) struct LineList;

/// Below the list, above the field: why the last message was not sent.
#[derive(Component)]
pub(crate) struct Notice;

/// The field a message is written in.
#[derive(Component)]
pub(crate) struct WriteField;

/// A list with no lines drawn yet: the board's, built again.
fn bare_list(lists: Query<Option<&Children>, With<LineList>>) -> bool {
    lists.iter().any(|c| c.is_none_or(|c| c.is_empty()))
}

/// A notice new: the board's, built again.
fn new_notice(notices: Query<(), Added<Notice>>) -> bool {
    !notices.is_empty()
}

/// A list that stays at its end as it grows, until it is scrolled up from there.
#[derive(Component, Debug, PartialEq)]
pub struct Following {
    at_end: bool,
    /// How far the list could be scrolled when last looked at.
    range: f32,
}

impl Default for Following {
    fn default() -> Self {
        Following {
            at_end: true,
            range: 0.0,
        }
    }
}

impl Following {
    /// Scrolled from its end to something in it, which a list still growing stays at.
    pub fn let_go(&mut self) {
        self.at_end = false;
    }

    /// Back to its end.
    pub fn take_up(&mut self) {
        *self = Following {
            range: -1.0,
            ..default()
        };
    }

    /// Where the list, scrolled to `at`, should stand now that it can be scrolled to `range`.
    fn step(&mut self, at: f32, range: f32) -> f32 {
        if range == self.range {
            // Scrolled by the reader, or not.
            self.at_end = at >= range - 2.0;
        }
        self.range = range;
        if self.at_end { range } else { at.min(range) }
    }
}

/// How tall the panel is in the window, where there is room.
const TALL: f32 = 400.0;

fn spawn_panel(mut commands: Commands, column: Single<Entity, With<SideColumn>>) {
    commands.entity(*column).with_child((
        ChatPanel,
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
        TabGroup::new(2),
    ));
}

/// A chat's list, empty: [`draw_line`] fills it.
pub fn list() -> impl Bundle {
    (
        ScrollArea,
        Following::default(),
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            // Lets it shrink below its content, so it scrolls instead of overflowing.
            min_height: px(0),
            overflow: Overflow::scroll_y(),
            row_gap: px(6),
            ..default()
        },
    )
}

/// The field a chat's message is written in, holding what was written already, with the
/// keyboard.
pub fn field<'a>(
    p: &'a mut ChildSpawnerCommands,
    f: &UiFonts,
    writing: &str,
) -> EntityCommands<'a> {
    let mut field = p.spawn((text_field(f, writing), TabIndex(0), AutoFocus));
    field.insert(EditableText {
        max_characters: Some(MESSAGE_MAX),
        ..EditableText::new(writing)
    });
    field
}

/// One line of a chat's list: the dots of the seat it was said from, the name, and more about
/// who it is (`tag`), over what was said.
pub fn draw_line(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    said: &ChatLine,
    dots: Vec<Color>,
    tag: &str,
) {
    let wrapped = TextLayout {
        linebreak: LineBreak::WordOrCharacter,
        ..default()
    };
    p.spawn((
        SaidLine(said.id),
        Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            ..default()
        },
    ))
    .with_children(|block| {
        block
            .spawn(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                ..default()
            })
            .with_children(|head| {
                if !dots.is_empty() {
                    head.spawn(seat_dots(dots, 10.0));
                }
                let paint = if said.server {
                    colors::MUTED
                } else {
                    colors::GOOD
                };
                head.spawn((line(f.semibold(12.0), paint, &said.name), wrapped));
                if !tag.is_empty() {
                    head.spawn((line(f.regular(12.0), colors::MUTED, tag), wrapped));
                }
            });
        let paint = if said.server {
            colors::MUTED
        } else {
            colors::TEXT
        };
        block.spawn((line(f.regular(14.0), paint, &said.text), wrapped));
    });
}

/// A line of the list, by its id.
#[derive(Component)]
pub struct SaidLine(pub u64);

/// What a list shows (`standing`, its children) of `lines`: nothing to do (`None`), the lines
/// that came after those drawn (`Some((false, …))`), or every line again once the list is
/// emptied (`Some((true, …))`).
pub fn lines_to_draw<'a>(
    standing: &[Entity],
    drawn: &Query<&SaidLine>,
    lines: &'a [ChatLine],
) -> Option<(bool, &'a [ChatLine])> {
    let ids: Vec<u64> = standing
        .iter()
        .filter_map(|e| drawn.get(*e).ok())
        .map(|l| l.0)
        .collect();
    let goes_on = ids.len() == standing.len()
        && ids.len() <= lines.len()
        && ids.iter().zip(lines).all(|(id, l)| *id == l.id);
    if goes_on && !ids.is_empty() && ids.len() == lines.len() {
        return None;
    }
    Some(if goes_on {
        (false, &lines[ids.len()..])
    } else {
        (true, lines)
    })
}

/// What stands beside a name: that they only watch, and the account, or that it is a guest.
pub(crate) fn tag(said: &ChatLine) -> String {
    if said.server {
        return String::new();
    }
    let mut words = Vec::new();
    if said.seat == 0 {
        words.push("watching".to_string());
    }
    let handle = format!("@{}", said.handle);
    if said.guest {
        words.push("guest".to_string());
    } else if !said.handle.is_empty() && !said.name.eq_ignore_ascii_case(&handle) {
        words.push(handle);
    }
    words.join("  ·  ")
}

/// Keeps what is typed, and sends it when Enter was pressed: after what was typed in the same
/// frame has reached the field.
fn keep_typed(
    net: Res<Net>,
    watching: Res<WatchStatus>,
    field: Query<&EditableText, With<WriteField>>,
    mut chat: ResMut<GameChat>,
) {
    let Ok(field) = field.single() else {
        return;
    };
    let chat_quiet = chat.bypass_change_detection();
    // Once what was sent is to go from the field, the field holds it until it has.
    let typed = field.value().to_string();
    if chat_quiet.writing != typed && !chat_quiet.sent {
        chat_quiet.writing = typed;
    }
    if std::mem::take(&mut chat_quiet.entered)
        && let Some(table) = &watching.table
    {
        chat.send(&net, table);
    }
}

/// Takes what was sent from the field.
fn empty_field(mut chat: ResMut<GameChat>, mut field: Query<&mut EditableText, With<WriteField>>) {
    let chat = chat.bypass_change_detection();
    if std::mem::take(&mut chat.sent)
        && let Ok(mut field) = field.single_mut()
    {
        field.clear();
    }
}

/// Shows the panel, with its list and field, or takes them down.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show_panel(
    mut commands: Commands,
    chat: Res<GameChat>,
    (headset, face): (Option<Res<InHeadset>>, Option<Res<OnFace>>),
    on: Option<Res<OnBoard>>,
    fonts: Res<UiFonts>,
    mut focus: ResMut<InputFocus>,
    panel: Single<(Entity, &mut Node, Option<&Children>), With<ChatPanel>>,
    field_now: Query<Entity, (With<WriteField>, Without<BoardField>)>,
    mut was: Local<(Option<Place>, bool)>,
) {
    let (panel, mut node, children) = panel.into_inner();
    // A game with a status board has none: its chat is the board's.
    let shown = chat.open
        && chat.place.is_some()
        && side::is_seen(headset.as_deref(), face.as_deref())
        && !on_board(on.as_deref());
    let on_face = face.is_some_and(|f| f.0.is_some());
    let standing = children.is_some_and(|c| !c.is_empty());
    let moved = was.0 != chat.place || was.1 != on_face;
    if moved {
        *was = (chat.place.clone(), on_face);
    }
    if shown == standing && !(moved && standing) {
        return;
    }
    if field_now.iter().any(|e| focus.get() == Some(e)) {
        focus.clear();
    }
    node.display = if shown { Display::Flex } else { Display::None };
    side::fill_face(&mut node, on_face, TALL);
    let mut panel = commands.entity(panel);
    panel.despawn_related::<Children>();
    if !shown {
        return;
    }
    let f = &side::written(&fonts, on_face);
    panel.with_children(|p| {
        p.spawn(line(f.semibold(15.0), colors::TEXT, "Chat"));
        p.spawn((LineList, list()));
        p.spawn((
            Notice,
            Node {
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ));
        field(p, f, &chat.writing)
            .insert(WriteField)
            .observe(on_write_key);
        p.spawn(buttons()).with_children(|row| {
            row.spawn(button(f, "Send", Action::Chat(ChatAction::Send)));
            if on_face {
                // The game's panel, whose button closes it, is under it.
                row.spawn(button(
                    f,
                    side::BACK_TO_GAME,
                    Action::Chat(ChatAction::Toggle),
                ));
            }
        });
    });
}

/// Draws the lines: those that came after the ones drawn, or all of them again.
#[allow(clippy::type_complexity)]
fn draw_list(
    mut commands: Commands,
    chat: Res<GameChat>,
    watching: Res<WatchStatus>,
    appearances: Res<Appearances>,
    (fonts, face): (Res<UiFonts>, Option<Res<OnFace>>),
    list: Query<(Entity, Option<&Children>, Option<&LineArt>), With<LineList>>,
    drawn: Query<&SaidLine>,
) {
    let (Ok((list, children, art)), Some(table)) = (list.single(), &watching.table) else {
        return;
    };
    let lines = chat.log.lines();
    let standing: Vec<Entity> = children.map(|c| c.to_vec()).unwrap_or_default();
    let Some((again, new)) = lines_to_draw(&standing, &drawn, lines) else {
        return;
    };
    let mut list = commands.entity(list);
    if again {
        list.despawn_related::<Children>();
    }
    let on_face = art.is_none() && face.is_some_and(|f| f.0.is_some());
    let f = &side::written(&fonts, on_face);
    list.with_children(|p| {
        if lines.is_empty() {
            let words = if table.test_room() {
                "Nobody else is here: this is a test room."
            } else if chat.log.is_read() {
                "Nobody has said anything yet."
            } else {
                "Reading the chat…"
            };
            if chat.unread_problem.is_none() {
                let s = art.map_or(1.0, |a| a.s);
                p.spawn(line(f.regular(13.0 * s), colors::MUTED, words));
            }
        }
        if let Some(art) = art {
            for said in new {
                chat_page::line(p, f, said, art, &tag(said));
            }
            return;
        }
        for said in new {
            let dots = table
                .info
                .seats
                .iter()
                .find(|s| s.seat == said.seat)
                .map(|s| appearances.seat_paints(&table.info.id, s))
                .unwrap_or_default();
            draw_line(p, f, said, dots, &tag(said));
        }
    });
}

/// Says why a message was not sent, or the chat not read, and that one is on its way.
fn draw_foot(
    mut commands: Commands,
    chat: Res<GameChat>,
    fonts: Res<UiFonts>,
    notice: Query<Entity, With<Notice>>,
) {
    let Ok(notice) = notice.single() else {
        return;
    };
    let mut notice = commands.entity(notice);
    notice.despawn_related::<Children>();
    let f = &*fonts;
    notice.with_children(|p| {
        for problem in [&chat.problem, &chat.unread_problem].into_iter().flatten() {
            p.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
        }
        if chat.sending.is_some() {
            p.spawn(line(f.regular(13.0), colors::MUTED, "Sending…"));
        }
    });
}

/// Keeps a list at its end, for any chat's.
fn follow_latest(mut lists: Query<(&ComputedNode, &mut ScrollPosition, &mut Following)>) {
    for (node, mut scroll, mut following) in &mut lists {
        let size = (node.content_size() - node.size()) * node.inverse_scale_factor;
        let to = following.step(scroll.y, size.y.max(0.0));
        if scroll.y != to {
            scroll.y = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::session::Opened;
    use std::sync::mpsc::Receiver;

    fn said(id: u64, seat: u32, name: &str, text: &str) -> ChatLine {
        ChatLine {
            id,
            seat,
            name: name.into(),
            text: text.into(),
            ..Default::default()
        }
    }

    fn some(ids: impl IntoIterator<Item = u64>) -> Vec<ChatLine> {
        ids.into_iter().map(|id| said(id, 2, "Bo", "hi")).collect()
    }

    fn ids(log: &Log) -> Vec<u64> {
        log.lines().iter().map(|l| l.id).collect()
    }

    fn none(_: &ChatLine) -> bool {
        false
    }

    #[test]
    fn narration_too_long_is_cut_at_a_word_with_an_ellipsis() {
        assert_eq!(cut("  A short line. ", 40), "A short line.");
        assert_eq!(cut("One two three, four five", 16), "One two three…");
        assert_eq!(cut("Unbroken", 5), "Unbr…");
        assert_eq!(cut("a\u{202e}b", 10), "ab");
    }

    #[test]
    fn lines_read_and_pushed_in_either_order_are_there_once() {
        let mut log = Log::default();
        log.push(said(5, 2, "Bo", "early"));
        assert_eq!(log.unread(none), 0, "nothing is known to be new yet");
        log.read(some([2, 3, 5]));
        assert_eq!(ids(&log), [2, 3, 5]);
        assert_eq!(log.unread(none), 0, "what was said before counts as read");
        log.push(said(8, 2, "Bo", "new"));
        log.push(said(8, 2, "Bo", "new"));
        assert_eq!(log.unread(none), 1);

        // Read again: it runs on from a line held, so the older ones stay; a newer one, pushed
        // after the server answered, stays too.
        log.read(some([5, 7]));
        assert_eq!(ids(&log), [2, 3, 5, 7, 8]);
        assert_eq!(log.unread(none), 2);

        // A gap: those between may be missing, so the older ones go.
        log.read(some([20, 21]));
        assert_eq!(ids(&log), [20, 21]);
        assert_eq!(log.unread(none), 2);
        log.seen();
        assert_eq!(log.unread(none), 0);
    }

    #[test]
    fn an_empty_chat_is_read_and_a_first_line_after_it_is_new() {
        let mut log = Log::default();
        log.read(vec![]);
        assert!(log.is_read());
        log.push(said(1, 2, "Bo", "hi"));
        assert_eq!(log.unread(none), 1);
    }

    #[test]
    fn no_more_than_so_many_lines_are_held() {
        let mut log = Log::default();
        for line in some(1..=HELD as u64 + 5) {
            log.push(line);
        }
        assert_eq!(log.lines().len(), HELD);
        assert_eq!(log.lines()[0].id, 6, "the latest");
    }

    #[test]
    fn other_peoples_words_lose_what_would_change_those_around_them() {
        assert_eq!(
            clean("a\nb\u{202e}c\u{2066}d\u{2069}\u{7}e\u{2028}", 9),
            "abcde"
        );
        assert_eq!(
            clean("مرحبا é 🙂", 99),
            "مرحبا é 🙂",
            "words of any script stay"
        );
        assert_eq!(clean("abcdef", 3), "abc");
        let mut log = Log::default();
        log.push(said(1, 0, "Bo\u{202e}", "x\u{202e}y"));
        assert_eq!((&*log.lines()[0].name, &*log.lines()[0].text), ("Bo", "xy"));
    }

    #[test]
    fn a_list_stays_at_its_end_until_it_is_scrolled_up() {
        let mut f = Following::default();
        assert_eq!(f.step(0.0, 50.0), 50.0);
        assert_eq!(f.step(50.0, 50.0), 50.0);
        assert_eq!(f.step(50.0, 90.0), 90.0, "it grew");
        assert_eq!(f.step(40.0, 90.0), 40.0, "scrolled up");
        assert_eq!(f.step(40.0, 130.0), 40.0, "and left there");
        assert_eq!(f.step(130.0, 130.0), 130.0);
        assert_eq!(f.step(130.0, 150.0), 150.0, "back at the end, it follows");
    }

    #[test]
    fn the_words_beside_a_name() {
        let line = said(1, 0, "Bo", "hi");
        assert_eq!(tag(&line), "watching");
        let guest = ChatLine {
            guest: true,
            ..said(1, 1, "Bo", "hi")
        };
        assert_eq!(tag(&guest), "guest");
        let account = ChatLine {
            handle: "bo".into(),
            ..said(1, 1, "Bo", "hi")
        };
        assert_eq!(tag(&account), "@bo");
        let named = ChatLine {
            name: "@Bo".into(),
            ..account
        };
        assert_eq!(tag(&named), "");
        let server = ChatLine {
            server: true,
            ..line
        };
        assert_eq!(tag(&server), "");
    }

    fn game(room: &str, yours: &[u32]) -> Table {
        let opened = Opened {
            room_code: room.into(),
            info: serde_json::from_value(serde_json::json!({
                "id": "pebbles", "name": "Pebbles",
                "seats": [{"seat": 1, "color": "white", "label": "White"},
                          {"seat": 2, "color": "black", "label": "Black"}],
                "board": {"kind": "square", "width": 3, "height": 3}
            }))
            .unwrap(),
            game: serde_json::from_value(serde_json::json!({
                "room_code": room, "game_def_id": "pebbles", "status": "active",
                "seats": [{"seat": 1, "color": "white", "name": "Ana", "yours": yours.contains(&1)},
                          {"seat": 2, "color": "black", "name": "Bo", "yours": yours.contains(&2)}]
            }))
            .unwrap(),
            state: serde_json::from_value(serde_json::json!({
                "status": "active", "impulse_seat": 2, "move_seq": 0, "state": {"cells": {}}
            }))
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        };
        Table::new(opened)
    }

    /// An app with a game open, and the requests it makes.
    fn app(yours: &[u32]) -> (App, Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        let mut watching = WatchStatus::default();
        watching.start_for_test();
        watching.table = Some(game("AB12CD", yours));
        app.insert_resource(net)
            .insert_resource(watching)
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(UiFonts::for_test())
            .init_resource::<Appearances>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InputFocus>()
            .init_resource::<crate::friends::Friends>()
            .init_resource::<crate::net::LookBack>()
            .add_plugins(MinimalPlugins)
            .add_plugins((crate::side::SidePlugin, ChatPlugin { open: false }));
        app.update();
        (app, requests)
    }

    fn chat(app: &mut App) -> Mut<'_, GameChat> {
        app.world_mut().resource_mut::<GameChat>()
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    fn field_of(app: &mut App) -> Option<Entity> {
        app.world_mut()
            .query_filtered::<Entity, With<WriteField>>()
            .iter(app.world())
            .next()
    }

    fn drawn(app: &mut App) -> usize {
        app.world_mut()
            .query::<&SaidLine>()
            .iter(app.world())
            .count()
    }

    fn too_fast() -> Problem {
        Problem::Refused {
            status: 429,
            message: "session: you are sending messages too fast".into(),
        }
    }

    /// Its room is none of the server's, which would only refuse to read its chat.
    #[test]
    fn a_test_room_has_no_chat() {
        let (mut app, requests) = app(&[1]);
        requests.try_iter().count();
        let mut watching = app.world_mut().resource_mut::<WatchStatus>();
        let id = watching.start_for_test();
        let table = watching.table.as_mut().unwrap();
        table.room_code = crate::net::session::test_room_code(id);
        app.update();
        assert!(requests.try_iter().next().is_none());
        assert!(chat(&mut app).place.is_none());
    }

    #[test]
    fn the_chat_is_read_as_the_game_opens_and_again_and_forgotten_after_it() {
        let (mut app, requests) = app(&[1]);
        let read = Request::Chat {
            room: "AB12CD".into(),
        };
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            std::slice::from_ref(&read)
        );
        chat(&mut app).read(Ok(some([1, 2])));
        chat(&mut app).arrived(said(3, 2, "Bo", "new"));
        chat(&mut app).arrived(said(4, 1, "Ana", "from the web page"));
        app.update();
        let button = *app.world().resource::<ChatButton>();
        assert_eq!((button.shown, button.unread), (true, 1), "not one's own");
        assert_eq!(button.label(false), "Chat (T)  ·  1");
        assert_eq!(button.label(true), "Chat  ·  1", "no key in a headset");

        // The game opened again: read again, with what is unread still unread.
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            std::slice::from_ref(&read)
        );
        chat(&mut app).read(Ok(some([1, 2, 3, 4, 5])));
        app.update();
        // Line 4 was one's own, and is kept as it first came.
        assert_eq!(app.world().resource::<ChatButton>().unread, 2);

        // Opening it reads it, and asks for what may have been dropped.
        press(&mut app, KEY);
        assert!(chat(&mut app).open);
        assert_eq!(app.world().resource::<ChatButton>().unread, 0);
        assert_eq!(requests.try_iter().collect::<Vec<_>>(), [read]);
        assert_eq!(drawn(&mut app), 5);

        // Another game: nothing of this one, and a late answer for it is dropped.
        app.world_mut().resource_mut::<WatchStatus>().table = Some(game("EF34GH", &[]));
        app.update();
        assert!(!chat(&mut app).is_in("AB12CD"));
        assert!(chat(&mut app).log.lines().is_empty() && !chat(&mut app).open);
        assert_eq!(field_of(&mut app), None);
        app.world_mut().resource_mut::<WatchStatus>().table = None;
        app.update();
        assert!(!app.world().resource::<ChatButton>().shown);
    }

    #[test]
    fn a_spectators_own_lines_are_not_unread() {
        let (mut app, _requests) = app(&[]);
        let mut chat = chat(&mut app);
        chat.read(Ok(vec![]));
        chat.said(Ok(Box::new(said(1, 0, "Cy 2", "hi"))));
        chat.arrived(said(2, 0, "Cy 2", "again"));
        assert_eq!(chat.unread(), 0);
        chat.arrived(said(3, 0, "Di", "hi"));
        assert_eq!(chat.unread(), 1);
        chat.place.as_mut().unwrap().account = Some("di".into());
        chat.arrived(ChatLine {
            handle: "di".into(),
            ..said(4, 0, "Dee", "hi")
        });
        assert_eq!(chat.unread(), 1, "the account's, from elsewhere");
    }

    #[test]
    fn a_message_goes_under_the_seat_and_stays_in_the_field_when_refused() {
        let (mut app, requests) = app(&[1]);
        let table = game("AB12CD", &[1]);
        let (net, sent) = Net::for_test();
        let mut chat = chat(&mut app);
        chat.writing = "  ".into();
        chat.send(&net, &table);
        assert!(sent.try_recv().is_err(), "nothing to say");
        chat.writing = " hello ".into();
        chat.send(&net, &table);
        chat.send(&net, &table);
        let Ok(Request::Say {
            player_name, text, ..
        }) = sent.try_recv()
        else {
            panic!("sent");
        };
        assert_eq!((player_name.as_deref(), &*text), (Some("Ana"), "hello"));
        assert!(sent.try_recv().is_err(), "one at a time");

        for problem in [
            too_fast(),
            Problem::Refused {
                status: 403,
                message: "auth: you may not".into(),
            },
            Problem::Unreachable("Nothing is answering.".into()),
        ] {
            chat.sending = Some("hello".into());
            chat.said(Err(problem.clone()));
            assert_eq!(chat.writing, " hello ");
            assert_eq!(chat.problem, Some(problem));
            assert!(chat.sending.is_none() && !chat.sent);
        }
        chat.send(&net, &table);
        chat.said(Ok(Box::new(said(9, 1, "Ana", "hello"))));
        chat.arrived(said(9, 1, "Ana", "hello"));
        assert!(chat.writing.is_empty() && chat.sent && chat.problem.is_none());
        assert_eq!(chat.log.lines().len(), 1);

        // Written on meanwhile: what is being written stays.
        chat.writing = "one".into();
        chat.sent = false;
        chat.sending = Some("one".into());
        chat.writing = "one two".into();
        chat.said(Ok(Box::new(said(10, 1, "Ana", "one"))));
        assert_eq!(chat.writing, "one two");
        assert!(!chat.sent);
        drop(requests);
    }

    #[test]
    fn who_speaks_is_the_seat_on_impulse_of_several_and_nobody_for_one_who_watches() {
        let (net, sent) = Net::for_test();
        for (yours, name) in [(&[1, 2][..], Some("Bo")), (&[2], Some("Bo")), (&[], None)] {
            let table = game("AB12CD", yours);
            let mut chat = GameChat {
                place: Some(Place {
                    room: "AB12CD".into(),
                    ..default()
                }),
                writing: "hi".into(),
                ..default()
            };
            chat.send(&net, &table);
            let Ok(Request::Say {
                player_name, seats, ..
            }) = sent.try_recv()
            else {
                panic!("sent");
            };
            assert_eq!(player_name.as_deref(), name);
            assert_eq!(seats.len(), 2);
        }
    }

    #[test]
    fn the_key_types_in_a_field_and_a_line_that_comes_leaves_the_field_alone() {
        let (mut app, _requests) = app(&[1]);
        chat(&mut app).read(Ok(some([1])));
        press(&mut app, KEY);
        let field = field_of(&mut app).expect("a field");
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Navigated);
        app.world_mut()
            .entity_mut(field)
            .get_mut::<EditableText>()
            .unwrap()
            .editor_mut()
            .set_text("that was");
        press(&mut app, KEY);
        assert!(chat(&mut app).open, "typed, not pressed");
        chat(&mut app).arrived(said(2, 2, "Bo", "hi"));
        app.update();
        assert_eq!(drawn(&mut app), 2);
        assert_eq!(field_of(&mut app), Some(field));
        assert_eq!(chat(&mut app).writing, "that was");
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));

        // Enter sends; taken, it goes from the field, which keeps the keyboard.
        chat(&mut app).entered = true;
        app.update();
        assert_eq!(chat(&mut app).sending.as_deref(), Some("that was"));
        chat(&mut app).said(Err(too_fast()));
        app.update();
        assert_eq!(chat(&mut app).writing, "that was");
        chat(&mut app).entered = true;
        app.update();
        chat(&mut app).said(Ok(Box::new(said(3, 1, "Ana", "that was"))));
        app.update();
        let text = app
            .world()
            .get::<EditableText>(field)
            .unwrap()
            .value()
            .to_string();
        assert_eq!(text, "");
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));

        // Closed, the field and its keyboard go, and what was being written is kept.
        app.world_mut()
            .entity_mut(field)
            .get_mut::<EditableText>()
            .unwrap()
            .editor_mut()
            .set_text("half");
        app.update();
        chat(&mut app).open = false;
        app.update();
        assert_eq!(app.world().resource::<InputFocus>().get(), None);
        assert_eq!(field_of(&mut app), None);
        press(&mut app, KEY);
        assert!(field_of(&mut app).is_some());
        assert_eq!(chat(&mut app).writing, "half");
    }

    #[test]
    fn the_key_does_nothing_behind_the_escape_menu() {
        let (mut app, _requests) = app(&[1]);
        app.insert_resource(EscapeMenu {
            open: true,
            ..default()
        });
        press(&mut app, KEY);
        assert!(!chat(&mut app).open);
    }
}
