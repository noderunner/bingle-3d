//! Direct messages between friends: what was said with one, in a panel of its own under the
//! friends panel, on the escape menu's friends' page (Bingle's ADRs 0168 and 0169). The server keeps them for days and a friend who is
//! away finds them later, so a conversation is read from the server when it is opened, and again
//! when the account's socket (`/ws-dm`) has opened again with one open.
//!
//! **What is unread is the server's count**, the same on every device: read for every
//! conversation when the socket opens (`POST /dm/threads`), and then kept by what arrives: a
//! friend's messages after the last one counted, and `dm-read` events when another device reads.
//! A count that could not be read is asked again a few times, each later than the last.
//! A conversation is marked read (`POST /dm/read`) while it is looked at: it shows, the server has
//! been asked what is in it, and the window has the focus (or the main screen shows in a headset).
//! Only people on the friends list count: the server also counts those of somebody no longer a
//! friend, which could not be opened here.
//!
//! Each conversation is a chat's [`Log`], and the list and field are the game chat's (`chat.rs`).
//! [`TalkSummary`] is what the friends panel and its notice show of them, changed only when that
//! differs, so a message redraws neither those nor the main screen. Everything is one account's on one
//! server: forgotten when either changes, kept while connecting again, never on disk.
//!
//! Names and messages are other people's words: cleaned as they arrive, drawn as plain text, never
//! logged.

use std::collections::HashMap;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui_widgets::Activate;
use bevy::window::PrimaryWindow;

use crate::browser::{Action, button, buttons, colors, line};
use crate::chat::{Log, SaidLine, clean, draw_line, field, lines_to_draw, list};
use crate::escape_menu::FriendsPage;
use crate::fonts::UiFonts;
use crate::friends::{FriendAction, Friends};
use crate::net::api::{ChatLine, DirectMessage, DirectRead, DirectThread, FriendsList};
use crate::net::session::Problem;
use crate::net::{Connection, Net, RETRY_AFTER, Request, ServerStatus, WatchStatus};
use crate::vr_panels::InHeadset;

/// How often a count that could not be read is asked again before the socket opens again.
const THREADS_TRIES: u32 = 3;

/// The longest name shown, in characters (the server takes no longer one).
const NAME_MAX: usize = 64;

pub struct DirectMessagesPlugin {
    /// Open the conversation with this friend, by handle, once the list is read (`--talk`).
    pub talk: Option<String>,
}

impl Plugin for DirectMessagesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DirectMessages>()
            .init_resource::<TalkSummary>()
            .insert_resource(TalkOnStart(self.talk.clone()))
            // After the friends panel: the page's children stand in the order they came.
            .add_systems(Startup, spawn_panel.after(crate::friends::spawn_panel))
            .add_observer(on_action)
            .add_systems(
                Update,
                (
                    follow_account,
                    retry_threads,
                    talk_on_start,
                    follow_panel,
                    mark_read,
                    show_panel,
                    (draw_list, draw_foot, empty_field).run_if(resource_changed::<DirectMessages>),
                    summarize,
                )
                    .chain()
                    .after(crate::friends::follow_menu)
                    .before(crate::friends::rebuild),
            )
            .add_systems(Last, keep_typed);
    }
}

/// What was said with one friend.
#[derive(Debug, Default)]
struct Talk {
    /// A line's `handle` is the address it came from.
    log: Log,
    /// The server has been asked what is in it since the socket opened.
    read: bool,
    /// Their messages up to `counted_to` that were not read, as the server counted.
    unread: usize,
    /// The last message the server's count knew of; `None` until it has been asked.
    counted_to: Option<u64>,
}

impl Talk {
    /// How many of theirs are unread: those the server counted, and those that came since.
    fn unread(&self, me: Option<&str>) -> usize {
        let Some(counted_to) = self.counted_to else {
            return 0;
        };
        let since = self.log.lines().iter().rev();
        self.unread
            + since
                .take_while(|l| l.id > counted_to)
                .filter(|l| me != Some(l.handle.as_str()))
                .count()
    }
}

/// Whose conversations they are.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    server: String,
    account: String,
}

/// The conversation the panel shows.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    with: String,
    /// What the friends list calls them; `None` for somebody not on it any more.
    name: Option<String>,
}

#[derive(Resource, Debug, Default)]
pub struct DirectMessages {
    place: Option<Place>,
    /// This account's own address, as its socket said.
    address: Option<String>,
    /// By the friend's address.
    talks: HashMap<String, Talk>,
    /// The friend whose conversation is open, by address.
    with: Option<String>,
    shown: Option<Shown>,
    /// It shows, to somebody who can be taken to see it.
    looked_at: bool,
    /// The message being written, and the one sent and not answered yet (to whom, and the text).
    writing: String,
    sending: Option<(String, String)>,
    /// What was written to each friend whose conversation is not open, by address.
    drafts: HashMap<String, String>,
    /// Enter was pressed in the field.
    entered: bool,
    /// What was sent is in the conversation, and goes from the field.
    sent: bool,
    /// Why the last message was not sent, and why the conversation could not be read.
    problem: Option<Problem>,
    read_problem: Option<Problem>,
    /// The count asked again after it could not be read, and how often it was since it last was.
    threads_retry: Option<Timer>,
    threads_tries: u32,
}

impl DirectMessages {
    /// The account's socket opened, and said its address. Whatever came while it was closed is
    /// asked for.
    pub fn ready(&mut self, net: &Net, address: String) {
        if self.address.as_ref().is_some_and(|a| *a != address) {
            *self = DirectMessages::default();
        }
        self.address = Some(address);
        self.threads_tries = 0;
        self.threads_retry = None;
        for talk in self.talks.values_mut() {
            talk.read = false;
        }
        net.send(Request::DirectThreads);
        if let Some(with) = &self.with {
            net.send(Request::Messages { with: with.clone() });
        }
    }

    /// This account's own address, once its socket has said it.
    pub fn address(&self) -> Option<&str> {
        self.address.as_deref()
    }

    /// The server's count of what is unread in every conversation.
    pub fn threads(&mut self, threads: Vec<DirectThread>) {
        self.threads_tries = 0;
        self.threads_retry = None;
        for talk in self.talks.values_mut() {
            talk.counted_to.get_or_insert(0);
        }
        for thread in threads {
            let talk = self.talks.entry(thread.with).or_default();
            // One older than what is known here says nothing new.
            if talk.counted_to.is_none_or(|to| to <= thread.last_id) {
                talk.unread = thread.unread;
                talk.counted_to = Some(thread.last_id);
            }
        }
    }

    /// The server's count could not be read: it is asked again a few times, each later than the
    /// last, until it is read or the socket opens again. Not for nobody signed in.
    pub fn threads_failed(&mut self) {
        if self.place.is_none() || self.threads_tries >= THREADS_TRIES {
            return;
        }
        self.threads_tries += 1;
        let after = RETRY_AFTER * 2u32.pow(self.threads_tries - 1);
        self.threads_retry = Some(Timer::new(after, TimerMode::Once));
    }

    /// Another device (or this one) read a conversation.
    pub fn read_elsewhere(&mut self, net: &Net, read: DirectRead) {
        let talk = self.talks.entry(read.with).or_default();
        if talk.counted_to.is_some_and(|to| to > read.last_id) {
            // Older than the count held: ask again.
            net.send(Request::DirectThreads);
            return;
        }
        talk.unread = read.unread;
        talk.counted_to = Some(read.last_id);
    }

    /// The server's latest messages of a conversation, or why they could not be read.
    pub fn history(&mut self, with: &str, result: Result<Vec<DirectMessage>, Problem>) {
        match result {
            Ok(messages) => {
                self.read_problem = None;
                let lines = messages.into_iter().map(|m| self.said(m)).collect();
                let talk = self.talks.entry(with.to_string()).or_default();
                talk.log.read(lines);
                talk.read = true;
            }
            Err(problem) => {
                if self.with.as_deref() == Some(with) {
                    self.read_problem = Some(problem);
                }
            }
        }
    }

    /// A message arrived on the account's socket: to this account, or sent by it (from here or
    /// elsewhere).
    pub fn received(&mut self, message: DirectMessage) {
        let mine = self.address.as_deref() == Some(message.from.as_str());
        let with = if mine { &message.to } else { &message.from }.clone();
        let said = self.said(message);
        self.talks.entry(with).or_default().log.push(said);
    }

    /// The server answered a message sent. A refused one stays in the field, or in the draft.
    pub fn written(&mut self, to: &str, result: Result<DirectMessage, Problem>) {
        let sent = self.sending.take();
        let here = self.with.as_deref() == Some(to);
        match result {
            Ok(message) => {
                if here {
                    self.problem = None;
                    if sent.is_some_and(|(_, text)| text == self.writing.trim()) {
                        self.writing.clear();
                        self.sent = true;
                    }
                } else if let Some((_, text)) = sent
                    && self.drafts.get(to).is_some_and(|d| d.trim() == text)
                {
                    // Sent before another friend was opened.
                    self.drafts.remove(to);
                }
                self.received(message);
            }
            Err(problem) if here => self.problem = Some(problem),
            Err(_) => {}
        }
    }

    /// A message as a chat's line.
    fn said(&self, message: DirectMessage) -> ChatLine {
        let mine = self.address.as_deref() == Some(message.from.as_str());
        ChatLine {
            id: message.id,
            name: if mine { "You".into() } else { message.name },
            text: message.text,
            handle: message.from,
            ..default()
        }
    }

    /// Opens the conversation with the friend at `address`.
    fn talk_with(&mut self, net: &Net, address: &str) {
        if self.with.as_deref() != Some(address) {
            self.put_away();
            self.writing = self.drafts.remove(address).unwrap_or_default();
        }
        self.with = Some(address.to_string());
        self.entered = false;
        self.sent = false;
        self.problem = None;
        self.read_problem = None;
        net.send(Request::Messages {
            with: address.to_string(),
        });
    }

    fn stop_talking(&mut self) {
        self.put_away();
        self.problem = None;
        self.read_problem = None;
    }

    /// Closes the conversation open, keeping what was written in it as that friend's draft.
    fn put_away(&mut self) {
        let writing = std::mem::take(&mut self.writing);
        if let Some(with) = self.with.take()
            && !writing.is_empty()
        {
            self.drafts.insert(with, writing);
        }
    }

    fn talk(&self) -> Option<&Talk> {
        self.talks.get(self.with.as_ref()?)
    }

    /// Sends the message written, to the friend whose conversation shows.
    fn send(&mut self, net: &Net) {
        let Some(Shown {
            with,
            name: Some(_),
        }) = &self.shown
        else {
            return;
        };
        let text = self.writing.trim().to_string();
        if text.is_empty() || self.sending.is_some() || self.with.as_ref() != Some(with) {
            return;
        }
        net.send(Request::Write {
            to: with.clone(),
            text: text.clone(),
        });
        self.problem = None;
        self.sending = Some((with.clone(), text));
    }

    /// The conversation looked at and the message it is to be marked read up to, if it has any
    /// unread.
    fn to_mark(&self) -> Option<(String, u64)> {
        let with = self.with.as_ref().filter(|_| self.looked_at)?;
        let talk = self.talks.get(with).filter(|t| t.read)?;
        if talk.unread(self.address.as_deref()) == 0 {
            return None;
        }
        let last = talk.log.lines().last().map_or(0, |l| l.id);
        let id = last.max(talk.counted_to.unwrap_or(0));
        (id > 0).then(|| (with.clone(), id))
    }
}

/// What the friends panel shows of the conversations.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct TalkSummary {
    /// The friend whose conversation is open, by address.
    pub with: Option<String>,
    /// How many of each friend's messages are unread, by their address, where there are some.
    pub unread: HashMap<String, usize>,
}

impl TalkSummary {
    /// Unread messages of the friends on the list.
    pub fn waiting(&self, list: &FriendsList) -> usize {
        let unread = |f: &crate::net::api::Friend| self.unread.get(&f.address);
        list.friends.iter().filter_map(unread).sum()
    }
}

fn summarize(direct: Res<DirectMessages>, mut summary: ResMut<TalkSummary>) {
    if !direct.is_changed() {
        return;
    }
    let me = direct.address.as_deref();
    summary.set_if_neq(TalkSummary {
        with: direct.with.clone(),
        unread: direct
            .talks
            .iter()
            .map(|(with, talk)| (with.clone(), talk.unread(me)))
            .filter(|(_, n)| *n > 0)
            .collect(),
    });
}

/// Keeps the conversations one account's on one server.
fn follow_account(status: Res<ServerStatus>, net: Res<Net>, mut direct: ResMut<DirectMessages>) {
    // Connecting again: nobody has changed.
    let Connection::Ready(snap) = &status.connection else {
        return;
    };
    if !status.is_changed() {
        return;
    }
    let place = snap.account.as_ref().map(|a| Place {
        server: status.server.clone(),
        account: a.handle.clone(),
    });
    if direct.place == place {
        return;
    }
    // Before any was known, what the socket brought is this account's.
    if direct.place.is_some() {
        *direct = DirectMessages {
            // A renamed account's socket stays open, and does not say it again; another account's
            // says its own.
            address: direct.address.take().filter(|_| place.is_some()),
            ..default()
        };
        if place.is_some() {
            net.send(Request::DirectThreads);
        }
    }
    direct.place = place;
}

/// A count that could not be read, asked again once its time comes.
fn retry_threads(time: Res<Time>, net: Res<Net>, mut direct: ResMut<DirectMessages>) {
    // Nothing shown changes until the answer comes.
    let direct = direct.bypass_change_detection();
    let Some(retry) = direct.threads_retry.as_mut() else {
        return;
    };
    if retry.tick(time.delta()).is_finished() {
        direct.threads_retry = None;
        net.send(Request::DirectThreads);
    }
}

/// The friend `--talk` named, until the list shows their address.
#[derive(Resource)]
struct TalkOnStart(Option<String>);

fn talk_on_start(
    mut pending: ResMut<TalkOnStart>,
    net: Res<Net>,
    friends: Res<Friends>,
    mut direct: ResMut<DirectMessages>,
) {
    let Some(handle) = &pending.0 else { return };
    let handle = handle.trim_start_matches('@');
    let friend = friends
        .list
        .as_ref()
        .and_then(|l| {
            l.friends
                .iter()
                .find(|x| x.handle.eq_ignore_ascii_case(handle))
        })
        .map(|x| x.address.clone());
    if let Some(address) = friend {
        pending.0 = None;
        direct.talk_with(&net, &address);
    }
}

/// Which conversation shows, if one does, and whether it is looked at.
fn follow_panel(
    status: Res<ServerStatus>,
    friends: Res<Friends>,
    watching: Res<WatchStatus>,
    headset: Option<Res<InHeadset>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut direct: ResMut<DirectMessages>,
) {
    let signed_in = matches!(&status.connection, Connection::Ready(s) if s.account.is_some());
    let shown = match (&direct.with, &friends.list) {
        (Some(with), Some(list)) if friends.open && signed_in => Some(Shown {
            with: with.clone(),
            name: list
                .friends
                .iter()
                .find(|x| x.address == *with)
                .map(|x| clean(&x.name, NAME_MAX)),
        }),
        _ => None,
    };
    let seen = if headset.is_some_and(|h| h.0) {
        // Nothing of the window is seen during a game.
        !watching.is_watching()
    } else {
        window.single().is_ok_and(|w| w.focused)
    };
    let looked_at = seen && shown.is_some();
    if direct.shown != shown {
        direct.shown = shown;
    }
    if direct.looked_at != looked_at {
        direct.looked_at = looked_at;
    }
}

/// What is looked at is read: here at once, and on the server for every device.
fn mark_read(net: Res<Net>, mut direct: ResMut<DirectMessages>) {
    if !direct.is_changed() {
        return;
    }
    if let Some((with, id)) = direct.to_mark() {
        if let Some(talk) = direct.talks.get_mut(&with) {
            talk.unread = 0;
            talk.counted_to = Some(id);
        }
        net.send(Request::MarkRead { with, id });
    }
}

#[derive(Component)]
struct TalkPanel;

/// Where the lines are.
#[derive(Component)]
struct Lines;

/// Below the list, above the field: why the last message was not sent.
#[derive(Component)]
struct Notice;

/// The field a message is written in, to the friend at this address.
#[derive(Component)]
struct WriteField(String);

fn spawn_panel(mut commands: Commands, page: Single<Entity, With<FriendsPage>>) {
    commands.entity(*page).with_child((
        TalkPanel,
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            height: px(400),
            // The room the panel above and the menu's edges leave it.
            min_height: px(0),
            flex_shrink: 1.0,
            row_gap: px(6),
            ..default()
        },
        TabGroup::new(2),
    ));
}

/// Shows the panel, with its list and field, or takes them down.
fn show_panel(
    mut commands: Commands,
    direct: Res<DirectMessages>,
    fonts: Res<UiFonts>,
    mut focus: ResMut<InputFocus>,
    panel: Single<(Entity, &mut Node), With<TalkPanel>>,
    field_now: Query<Entity, With<WriteField>>,
    mut was: Local<Option<Shown>>,
) {
    if *was == direct.shown {
        return;
    }
    was.clone_from(&direct.shown);
    if field_now.iter().any(|e| focus.get() == Some(e)) {
        focus.clear();
    }
    let (panel, mut node) = panel.into_inner();
    let mut panel = commands.entity(panel);
    panel.despawn_related::<Children>();
    let Some(shown) = &direct.shown else {
        node.display = Display::None;
        return;
    };
    node.display = Display::Flex;
    let f = &*fonts;
    panel.with_children(|p| {
        let name = shown.name.as_deref().unwrap_or("No longer a friend");
        p.spawn(line(f.semibold(15.0), colors::TEXT, name));
        p.spawn((Lines, list()));
        p.spawn((
            Notice,
            Node {
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ));
        if shown.name.is_none() {
            p.spawn(line(
                f.regular(13.0),
                colors::WARN,
                "Only friends can be written to.",
            ));
            return;
        }
        field(p, f, &direct.writing)
            .insert(WriteField(shown.with.clone()))
            .observe(on_write_key);
        p.spawn(buttons()).with_children(|row| {
            row.spawn(button(f, "Send", Action::Friends(FriendAction::Send)));
        });
    });
}

/// Enter in the field sends.
fn on_write_key(mut key: On<FocusedInput<KeyboardInput>>, mut direct: ResMut<DirectMessages>) {
    if key.input.state == ButtonState::Pressed && key.input.logical_key == Key::Enter {
        key.propagate(false);
        direct.bypass_change_detection().entered = true;
    }
}

fn on_action(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    mut focus: ResMut<InputFocus>,
    field_now: Query<Entity, With<WriteField>>,
    mut direct: ResMut<DirectMessages>,
) {
    let Ok(Action::Friends(action)) = actions.get(activate.entity) else {
        return;
    };
    match action {
        FriendAction::Talk(address) => direct.talk_with(&net, address),
        FriendAction::StopTalking => direct.stop_talking(),
        FriendAction::Send => {
            direct.send(&net);
            // The press took the keyboard from the field.
            if let Ok(field) = field_now.single() {
                focus.set(field, FocusCause::Navigated);
            }
        }
        _ => {}
    }
}

/// Keeps what is typed, and sends it when Enter was pressed: after what was typed in the same
/// frame has reached the field.
fn keep_typed(
    net: Res<Net>,
    field_now: Query<(&EditableText, &WriteField)>,
    mut direct: ResMut<DirectMessages>,
) {
    let Ok((field, to)) = field_now.single() else {
        return;
    };
    let quiet = direct.bypass_change_detection();
    if quiet.with.as_ref() != Some(&to.0) {
        return;
    }
    // Once what was sent is to go from the field, the field holds it until it has.
    let typed = field.value().to_string();
    if quiet.writing != typed && !quiet.sent {
        quiet.writing = typed;
    }
    if std::mem::take(&mut quiet.entered) {
        direct.send(&net);
    }
}

/// Takes what was sent from the field.
fn empty_field(
    mut direct: ResMut<DirectMessages>,
    mut field: Query<&mut EditableText, With<WriteField>>,
) {
    if std::mem::take(&mut direct.bypass_change_detection().sent)
        && let Ok(mut field) = field.single_mut()
    {
        field.clear();
    }
}

/// Draws the lines: those that came after the ones drawn, or all of them again.
fn draw_list(
    mut commands: Commands,
    direct: Res<DirectMessages>,
    fonts: Res<UiFonts>,
    lines: Query<(Entity, Option<&Children>), With<Lines>>,
    drawn: Query<&SaidLine>,
) {
    let Ok((list, children)) = lines.single() else {
        return;
    };
    let talk = direct.talk();
    let all = talk.map_or(&[][..], |t| t.log.lines());
    let standing: Vec<Entity> = children.map(|c| c.to_vec()).unwrap_or_default();
    let Some((again, new)) = lines_to_draw(&standing, &drawn, all) else {
        return;
    };
    let mut list = commands.entity(list);
    if again {
        list.despawn_related::<Children>();
    }
    let f = &*fonts;
    list.with_children(|p| {
        if all.is_empty() && direct.read_problem.is_none() {
            let words = if talk.is_some_and(|t| t.read) {
                "Nothing said yet."
            } else {
                "Reading the messages…"
            };
            p.spawn(line(f.regular(13.0), colors::MUTED, words));
        }
        for said in new {
            draw_line(p, f, said, Vec::new(), "");
        }
    });
}

/// Says why a message was not sent, or the conversation not read, and that one is on its way.
fn draw_foot(
    mut commands: Commands,
    direct: Res<DirectMessages>,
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
        let problems = [&direct.problem, &direct.read_problem];
        for problem in problems.into_iter().flatten() {
            p.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
        }
        if direct.sending.is_some() {
            p.spawn(line(f.regular(13.0), colors::MUTED, "Sending…"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escape_menu::{EscapeMenu, Page};
    use crate::net::api::Friend;
    use crate::net::session::{Account, Snapshot};
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn message(id: u64, from: &str, to: &str) -> DirectMessage {
        DirectMessage {
            id,
            from: from.into(),
            to: to.into(),
            name: format!("@{from}"),
            text: "hi".into(),
            at: String::new(),
        }
    }

    fn thread(with: &str, last_id: u64, unread: usize) -> DirectThread {
        DirectThread {
            with: with.into(),
            last_id,
            unread,
        }
    }

    fn read(with: &str, unread: usize, last_id: u64) -> DirectRead {
        DirectRead {
            with: with.into(),
            unread,
            last_id,
        }
    }

    fn friends(addresses: &[&str]) -> FriendsList {
        FriendsList {
            friends: addresses
                .iter()
                .map(|a| Friend {
                    handle: (*a).into(),
                    name: format!("@{a}"),
                    address: (*a).into(),
                    online: true,
                    can_call: true,
                })
                .collect(),
            ..default()
        }
    }

    fn ready_as(account: Option<&str>) -> Connection {
        Connection::Ready(Snapshot {
            server: "http://127.0.0.1:8080".into(),
            version: "1".into(),
            api_version: "1.0".into(),
            defs: vec![],
            games: vec![],
            own: vec![],
            account: account.map(|handle| Account {
                handle: handle.into(),
                display_name: String::new(),
                must_change_password: false,
            }),
            session_ended: false,
        })
    }

    /// How often the friends panel, and whatever watches the friends list, would be redrawn.
    #[derive(Resource, Default)]
    struct Redrawn {
        summary: usize,
        friends: usize,
    }

    /// An app signed in as @me (address "me"), with the friends bo and cy, the menu open at the
    /// friends' page, its window focused, and what it asked for.
    fn app() -> (App, Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: ready_as(Some("me")),
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(UiFonts::for_test())
            .init_resource::<Friends>()
            .init_resource::<crate::call::DirectCalling>()
            .init_resource::<crate::chat::GameChat>()
            .init_resource::<crate::net::LookBack>()
            .init_resource::<InHeadset>()
            .init_resource::<InputFocus>()
            .init_resource::<Redrawn>()
            .init_resource::<EscapeMenu>()
            .add_plugins(MinimalPlugins)
            .add_plugins((
                crate::friends::FriendsPlugin,
                DirectMessagesPlugin { talk: None },
            ))
            .add_systems(
                PostUpdate,
                |talks: Res<TalkSummary>, friends: Res<Friends>, mut n: ResMut<Redrawn>| {
                    n.summary += usize::from(talks.is_changed());
                    n.friends += usize::from(friends.is_changed());
                },
            );
        app.world_mut().resource_mut::<Friends>().list = Some(friends(&["bo", "cy"]));
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Friends);
        app.world_mut().spawn((Node::default(), FriendsPage));
        app.world_mut().spawn((
            PrimaryWindow,
            Window {
                focused: true,
                ..default()
            },
        ));
        app.update();
        with(&mut app, |d, net| d.ready(net, "me".into()));
        app.update();
        requests.try_iter().for_each(drop);
        (app, requests)
    }

    fn with<R>(app: &mut App, f: impl FnOnce(&mut DirectMessages, &Net) -> R) -> R {
        app.world_mut()
            .resource_scope(|world, mut d: Mut<DirectMessages>| f(&mut d, world.resource()))
    }

    fn unread(app: &App, address: &str) -> usize {
        let talks = app.world().resource::<TalkSummary>();
        talks.unread.get(address).copied().unwrap_or(0)
    }

    fn asked(requests: &Receiver<Request>) -> Vec<Request> {
        requests
            .try_iter()
            .filter(|r| {
                matches!(
                    r,
                    Request::Messages { .. }
                        | Request::DirectThreads
                        | Request::MarkRead { .. }
                        | Request::Write { .. }
                )
            })
            .collect()
    }

    fn mark(with: &str, id: u64) -> Request {
        Request::MarkRead {
            with: with.into(),
            id,
        }
    }

    fn field_of(app: &mut App) -> Option<Entity> {
        app.world_mut()
            .query_filtered::<Entity, With<WriteField>>()
            .iter(app.world())
            .next()
    }

    fn typed(app: &mut App, text: &str) {
        let field = field_of(app).expect("a field");
        app.world_mut()
            .get_mut::<EditableText>(field)
            .unwrap()
            .editor_mut()
            .set_text(text);
        app.update();
    }

    fn texts(app: &mut App) -> Vec<String> {
        app.world_mut()
            .query::<&Text>()
            .iter(app.world())
            .map(|t| t.0.clone())
            .collect()
    }

    #[test]
    fn the_servers_count_and_what_arrives_count_once_in_either_order() {
        let (mut app, _requests) = app();
        with(&mut app, |d, _| d.received(message(8, "bo", "me")));
        app.update();
        assert_eq!(unread(&app, "bo"), 0, "not known to be new yet");
        // The answer knew of message 8 already.
        with(&mut app, |d, _| d.threads(vec![thread("bo", 8, 3)]));
        app.update();
        assert_eq!(unread(&app, "bo"), 3);
        with(&mut app, |d, _| {
            d.received(message(9, "bo", "me"));
            d.received(message(9, "bo", "me"));
            d.received(message(10, "me", "bo"));
            // A first conversation, which the server's answer did not have.
            d.received(message(11, "cy", "me"));
        });
        app.update();
        assert_eq!(unread(&app, "bo"), 4, "not one's own, and each once");
        let talks = app.world().resource::<TalkSummary>();
        assert_eq!(talks.waiting(&friends(&["bo"])), 4);
        with(&mut app, |d, _| d.threads(vec![thread("bo", 10, 4)]));
        app.update();
        assert_eq!((unread(&app, "bo"), unread(&app, "cy")), (4, 1));
        // An answer from before what is known.
        with(&mut app, |d, _| d.threads(vec![thread("bo", 7, 2)]));
        app.update();
        assert_eq!(unread(&app, "bo"), 4);
    }

    #[test]
    fn somebody_no_longer_a_friend_does_not_count_and_cannot_be_written_to() {
        let (mut app, requests) = app();
        with(&mut app, |d, net| {
            d.threads(vec![thread("bo", 1, 1), thread("gone", 2, 7)]);
            d.talk_with(net, "bo");
        });
        app.update();
        let talks = app.world().resource::<TalkSummary>();
        assert_eq!(talks.waiting(&friends(&["bo", "cy"])), 1);
        assert!(field_of(&mut app).is_some());
        app.world_mut().resource_mut::<Friends>().list = Some(friends(&["cy"]));
        app.update();
        assert!(field_of(&mut app).is_none());
        assert!(texts(&mut app).contains(&"Only friends can be written to.".to_string()));
        asked(&requests);
        with(&mut app, |d, net| {
            d.writing = "hi".into();
            d.send(net);
        });
        assert_eq!(asked(&requests), []);
    }

    #[test]
    fn a_count_that_could_not_be_read_is_asked_again_a_few_times() {
        let (mut app, requests) = app();
        // A fifth of a second a frame: virtual time takes no longer step.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(200),
        ));
        let wait = |app: &mut App, seconds: u64| (0..seconds * 5).for_each(|_| app.update());
        with(&mut app, |d, _| d.threads_failed());
        wait(&mut app, 6);
        assert_eq!(asked(&requests), [Request::DirectThreads]);
        // A good answer counts, and a later failure is tried again as the first was.
        with(&mut app, |d, _| d.threads(vec![thread("bo", 5, 2)]));
        app.update();
        assert_eq!(unread(&app, "bo"), 2);
        // Bounded: each later than the last, the third after twenty seconds, and no more.
        let mut asks = 0;
        for _ in 0..5 {
            with(&mut app, |d, _| d.threads_failed());
            wait(&mut app, 22);
            asks += asked(&requests).len();
        }
        assert_eq!(asks, 3);
        // Once the socket opens again, it starts over.
        with(&mut app, |d, net| d.ready(net, "me".into()));
        assert_eq!(asked(&requests), [Request::DirectThreads]);
        with(&mut app, |d, _| d.threads_failed());
        wait(&mut app, 6);
        assert_eq!(asked(&requests), [Request::DirectThreads]);
    }

    #[test]
    fn a_count_that_could_not_be_read_is_not_asked_again_for_somebody_else() {
        for account in [None, Some("other")] {
            let (mut app, requests) = app();
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(200),
            ));
            with(&mut app, |d, _| d.threads_failed());
            app.update();
            app.world_mut().resource_mut::<ServerStatus>().connection = ready_as(account);
            app.update();
            requests.try_iter().for_each(drop);
            (0..60).for_each(|_| app.update()); // twelve seconds: the first is tried after five
            assert_eq!(asked(&requests), [], "{account:?}");
            // Nor does one that fails while signed out wait to be tried.
            if account.is_none() {
                with(&mut app, |d, _| d.threads_failed());
                (0..60).for_each(|_| app.update());
                assert_eq!(asked(&requests), []);
            }
        }
    }

    #[test]
    fn another_device_reading_clears_what_it_read_and_older_news_is_asked_again() {
        let (mut app, requests) = app();
        with(&mut app, |d, net| {
            d.threads(vec![thread("bo", 5, 2)]);
            d.received(message(6, "bo", "me"));
            d.read_elsewhere(net, read("bo", 0, 5));
        });
        app.update();
        assert_eq!(unread(&app, "bo"), 1, "message 6 came after");
        with(&mut app, |d, net| d.read_elsewhere(net, read("bo", 0, 6)));
        app.update();
        assert_eq!(unread(&app, "bo"), 0);
        assert_eq!(asked(&requests), []);
        with(&mut app, |d, net| d.read_elsewhere(net, read("bo", 3, 4)));
        assert_eq!(asked(&requests), [Request::DirectThreads]);
    }

    #[test]
    fn a_conversation_is_marked_read_once_it_is_read_and_looked_at() {
        let (mut app, requests) = app();
        with(&mut app, |d, net| {
            d.threads(vec![thread("bo", 5, 2)]);
            d.talk_with(net, "bo");
        });
        app.update();
        assert_eq!(
            asked(&requests),
            [Request::Messages { with: "bo".into() }],
            "not before what is in it is here"
        );
        with(&mut app, |d, _| {
            d.history(
                "bo",
                Ok(vec![message(4, "bo", "me"), message(5, "bo", "me")]),
            );
        });
        app.update();
        app.update();
        assert_eq!(asked(&requests), [mark("bo", 5)], "once");
        assert_eq!(unread(&app, "bo"), 0);
        with(&mut app, |d, _| d.received(message(6, "bo", "me")));
        app.update();
        assert_eq!(asked(&requests), [mark("bo", 6)], "as it arrives");
        with(&mut app, |d, _| d.received(message(7, "me", "bo")));
        app.update();
        assert_eq!(asked(&requests), [], "one's own is nothing to read");
        // The menu closes: it counts, and is read once the page opens again.
        app.world_mut().resource_mut::<EscapeMenu>().open = false;
        with(&mut app, |d, _| d.received(message(8, "bo", "me")));
        app.update();
        assert_eq!((unread(&app, "bo"), asked(&requests)), (1, vec![]));
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Friends);
        app.update();
        assert_eq!(asked(&requests), [mark("bo", 8)]);
    }

    #[test]
    fn nothing_is_read_behind_another_window_or_in_a_headsets_game() {
        let (mut app, requests) = app();
        with(&mut app, |d, net| {
            d.threads(vec![thread("bo", 5, 0)]);
            d.talk_with(net, "bo");
            d.history("bo", Ok(vec![message(5, "bo", "me")]));
        });
        app.update();
        asked(&requests);
        let focus = |app: &mut App, on: bool| {
            let mut q = app.world_mut().query::<&mut Window>();
            q.single_mut(app.world_mut()).unwrap().focused = on;
        };
        focus(&mut app, false);
        app.update();
        with(&mut app, |d, _| d.received(message(6, "bo", "me")));
        app.update();
        assert_eq!((unread(&app, "bo"), asked(&requests)), (1, vec![]));
        focus(&mut app, true);
        app.update();
        assert_eq!(asked(&requests), [mark("bo", 6)]);

        app.world_mut().resource_mut::<InHeadset>().0 = true;
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        app.update();
        with(&mut app, |d, _| d.received(message(7, "bo", "me")));
        app.update();
        assert_eq!((unread(&app, "bo"), asked(&requests)), (1, vec![]));
        // The main screen is seen in the headset, whatever has the desktop's focus.
        focus(&mut app, false);
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .stop_for_test();
        app.update();
        assert_eq!(asked(&requests), [mark("bo", 7)]);
    }

    #[test]
    fn a_message_leaves_the_field_and_the_panels_beside_it_alone() {
        let (mut app, _requests) = app();
        with(&mut app, |d, net| {
            d.threads(vec![]);
            d.talk_with(net, "bo");
            d.history("bo", Ok(vec![]));
        });
        app.update();
        assert!(texts(&mut app).contains(&"Nothing said yet.".to_string()));
        let field = field_of(&mut app);
        typed(&mut app, "that was");
        *app.world_mut().resource_mut::<Redrawn>() = Redrawn::default();
        with(&mut app, |d, _| d.received(message(6, "bo", "me")));
        app.update();
        assert!(texts(&mut app).contains(&"@bo".to_string()), "drawn");
        assert_eq!(field_of(&mut app), field);
        let redrawn = app.world().resource::<Redrawn>();
        assert_eq!((redrawn.summary, redrawn.friends), (0, 0));
        assert_eq!(with(&mut app, |d, _| d.writing.clone()), "that was");
    }

    #[test]
    fn an_opened_socket_asks_again_and_marks_nothing_before_the_answer() {
        let (mut app, requests) = app();
        with(&mut app, |d, net| {
            d.threads(vec![thread("bo", 5, 0)]);
            d.talk_with(net, "bo");
            d.history("bo", Ok(vec![message(5, "bo", "me")]));
        });
        app.update();
        asked(&requests);
        // Connecting again keeps the conversation and what was being written.
        typed(&mut app, "half a");
        app.world_mut().resource_mut::<ServerStatus>().connection = Connection::Connecting;
        app.update();
        assert!(field_of(&mut app).is_none());
        app.world_mut().resource_mut::<ServerStatus>().connection = ready_as(Some("me"));
        app.update();
        app.world_mut().resource_mut::<Friends>().list = Some(friends(&["bo", "cy"]));
        app.update();
        assert!(field_of(&mut app).is_some());
        assert_eq!(with(&mut app, |d, _| d.writing.clone()), "half a");

        with(&mut app, |d, net| {
            d.ready(net, "me".into());
            d.threads(vec![thread("bo", 8, 3)]);
        });
        app.update();
        assert_eq!(
            asked(&requests),
            [
                Request::DirectThreads,
                Request::Messages { with: "bo".into() }
            ]
        );
        with(&mut app, |d, _| {
            let missed = [5, 6, 7, 8].map(|id| message(id, "bo", "me"));
            d.history("bo", Ok(missed.into()));
        });
        app.update();
        assert_eq!(asked(&requests), [mark("bo", 8)]);
    }

    #[test]
    fn another_account_sees_nothing_of_the_first() {
        let leave = |app: &mut App| {
            with(app, |d, net| {
                d.threads(vec![thread("bo", 5, 2)]);
                d.talk_with(net, "cy");
                d.writing = "dear cy".into();
                d.talk_with(net, "bo");
                d.received(message(6, "bo", "me"));
                d.writing = "dear bo".into();
            });
            app.update();
        };
        let sign_in = |app: &mut App, account: Option<&str>| {
            app.world_mut().resource_mut::<ServerStatus>().connection = ready_as(account);
        };
        let gone = |app: &mut App| {
            with(app, |d, _| {
                assert!(d.talks.is_empty() && d.with.is_none() && d.writing.is_empty());
                assert!(d.drafts.is_empty());
            });
        };
        // Signed out.
        let (mut first, _requests) = app();
        leave(&mut first);
        sign_in(&mut first, None);
        first.update();
        gone(&mut first);
        // Straight to another account, whose socket spoke before or after it was known here.
        for before in [true, false] {
            let (mut app, _requests) = app();
            leave(&mut app);
            if !before {
                sign_in(&mut app, Some("other"));
                app.update();
                gone(&mut app);
            }
            with(&mut app, |d, net| d.ready(net, "other".into()));
            gone(&mut app);
            sign_in(&mut app, Some("other"));
            app.update();
            gone(&mut app);
            with(&mut app, |d, _| {
                assert_eq!(d.address.as_deref(), Some("other"));
            });
        }
    }

    #[test]
    fn a_refused_message_stays_and_one_typed_meanwhile_is_kept() {
        let (mut app, requests) = app();
        with(&mut app, |d, net| {
            d.talk_with(net, "bo");
            d.history("bo", Ok(vec![]));
        });
        app.update();
        asked(&requests);
        typed(&mut app, " hello ");
        let enter = |app: &mut App| {
            with(app, |d, _| d.entered = true);
            app.update();
        };
        enter(&mut app);
        enter(&mut app);
        let write = Request::Write {
            to: "bo".into(),
            text: "hello".into(),
        };
        assert_eq!(asked(&requests), [write], "one at a time");
        let refused = Problem::Refused {
            status: 429,
            message: "session: you are sending messages too fast".into(),
        };
        with(&mut app, |d, _| d.written("bo", Err(refused)));
        app.update();
        with(&mut app, |d, _| {
            assert!(d.problem.is_some());
            assert_eq!(d.writing, " hello ");
        });
        enter(&mut app);
        typed(&mut app, "hello, and");
        with(&mut app, |d, _| d.written("bo", Ok(message(1, "me", "bo"))));
        app.update();
        assert_eq!(with(&mut app, |d, _| d.writing.clone()), "hello, and");
        enter(&mut app);
        with(&mut app, |d, _| {
            d.written("bo", Ok(message(2, "me", "bo")));
            d.received(message(2, "me", "bo"));
        });
        app.update();
        app.update();
        with(&mut app, |d, _| {
            assert_eq!(d.writing, "");
            assert_eq!(d.talk().unwrap().log.lines().len(), 2, "each once");
        });
        // What is written to one friend is not in the next one's field.
        typed(&mut app, "for bo");
        with(&mut app, |d, net| d.talk_with(net, "cy"));
        app.update();
        app.update();
        assert_eq!(with(&mut app, |d, _| d.writing.clone()), "");
    }

    #[test]
    fn each_friend_keeps_what_was_written_to_them() {
        let (mut app, requests) = app();
        let open = |app: &mut App, address: &str| {
            with(app, |d, net| d.talk_with(net, address));
            app.update();
            app.update();
        };
        let shows = |app: &mut App| {
            let field = field_of(app).expect("a field");
            let text = app.world().get::<EditableText>(field).unwrap().value();
            text.to_string()
        };
        let send = |app: &mut App| {
            with(app, |d, _| d.entered = true);
            app.update();
        };
        open(&mut app, "bo");
        typed(&mut app, "for bo");
        open(&mut app, "cy");
        assert_eq!(shows(&mut app), "");
        typed(&mut app, "for cy");
        open(&mut app, "bo");
        assert_eq!(shows(&mut app), "for bo");
        open(&mut app, "bo");
        assert_eq!(shows(&mut app), "for bo", "the same friend again");
        with(&mut app, |d, _| d.stop_talking());
        app.update();
        open(&mut app, "cy");
        assert_eq!(shows(&mut app), "for cy", "after Back to friends");

        // Sent to bo, and cy opened before the answer: it was sent, so it goes.
        open(&mut app, "bo");
        asked(&requests);
        send(&mut app);
        let write = Request::Write {
            to: "bo".into(),
            text: "for bo".into(),
        };
        assert_eq!(asked(&requests), [write]);
        open(&mut app, "cy");
        with(&mut app, |d, _| d.written("bo", Ok(message(1, "me", "bo"))));
        app.update();
        assert_eq!(shows(&mut app), "for cy");
        open(&mut app, "bo");
        assert_eq!(shows(&mut app), "");

        // Sent to cy, and refused after bo was opened: it stays.
        open(&mut app, "cy");
        send(&mut app);
        open(&mut app, "bo");
        let refused = Problem::Refused {
            status: 429,
            message: "session: you are sending messages too fast".into(),
        };
        with(&mut app, |d, _| d.written("cy", Err(refused)));
        app.update();
        open(&mut app, "cy");
        assert_eq!(shows(&mut app), "for cy");
    }

    #[test]
    fn what_others_write_is_cleaned() {
        let (mut app, _requests) = app();
        with(&mut app, |d, net| {
            d.talk_with(net, "bo");
            d.received(DirectMessage {
                name: "@b\u{202e}o".into(),
                text: "a\u{7}\nb\u{2066}c".into(),
                ..message(1, "bo", "me")
            });
        });
        app.update();
        let texts = texts(&mut app);
        assert!(texts.contains(&"@bo".to_string()) && texts.contains(&"abc".to_string()));
    }
}
