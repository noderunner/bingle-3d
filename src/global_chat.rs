//! The *Global Chat* tab of the main screen: the one chat everybody on the server shares, as the
//! web page's home has it. The lines said before, those that arrive, and a line to write in
//! (Bingle's `GET` and `POST /api/chat`, and the socket `/ws-chat`).
//!
//! The lines are a [`Log`] and the list and field are the game chat's (`chat.rs`); what is
//! its own is the socket (the network thread's `GlobalLink`, open while the main screen shows
//! and closed in a game, and every time it opens the chat is read, so that what was missed is
//! there), the unread count on the tab, and who may write: an account writes under its handle,
//! a guest only where the server allows it. When one may not, the page says why instead of
//! showing a field that fails.
//!
//! What was read is remembered per server, as one number (`Config::chat_seen`), so that what
//! was said while the client was closed counts as unread at the next start; the first time on a
//! server everything counts as read.
//!
//! Names and messages are other people's words: cleaned as they arrive (`chat::clean`), drawn as
//! plain text, never links, never logged.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui_widgets::Activate;

use crate::browser::{Action, MainScreen, Tab, button, buttons, colors, line};
use crate::chat::{Log, SaidLine, clean, draw_line, field, lines_to_draw, list};
use crate::fonts::UiFonts;
use crate::net::api::ChatLine;
use crate::net::session::Problem;
use crate::net::{Connection, Net, Request, ServerStatus, WatchStatus};
use crate::new_game::NewGame;
use crate::vr_panels::InHeadset;

/// The longest name shown, in characters (the server takes no longer one).
const NAME_MAX: usize = 64;

/// How long a change of what was read waits to be written down while the tab is open.
const KEEP_AFTER: f32 = 1.0;

pub struct GlobalChatPlugin {
    /// Show the tab at start (`--global-chat`).
    pub open: bool,
}

impl Plugin for GlobalChatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GlobalChat>().add_observer(on_action);
        if self.open {
            app.add_systems(Startup, |mut screen: ResMut<MainScreen>| {
                screen.tab = Tab::GlobalChat;
            });
        }
        app.add_systems(
            Update,
            (
                follow,
                show_area,
                (draw_list, draw_foot, empty_field).run_if(resource_changed::<GlobalChat>),
                tell_tab.run_if(resource_changed::<GlobalChat>),
                keep_seen,
            )
                .chain(),
        )
        .add_systems(Last, keep_typed);
    }
}

/// What a button of the tab does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalAction {
    Send,
}

/// Whether this client may write in the global chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum May {
    /// Not asked yet, or the answer did not come: the field is shown, and the server decides.
    #[default]
    Unknown,
    Yes,
    No,
}

/// Which server and which account the chat is of: it is forgotten when the server changes.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    server: String,
    /// The account's handle, signed in.
    account: Option<String>,
}

#[derive(Resource, Debug, Default)]
pub struct GlobalChat {
    place: Option<Place>,
    log: Log,
    /// The tab shows.
    open: bool,
    may: May,
    /// The message being written, and the one sent and not answered yet.
    writing: String,
    sending: Option<String>,
    /// Enter was pressed in the field.
    entered: bool,
    /// What was sent is in the chat, and goes from the field.
    sent: bool,
    /// Why the last message was not sent, and why the chat could not be read.
    problem: Option<Problem>,
    read_problem: Option<Problem>,
    /// The name this client spoke under (a guest the server lets write).
    spoke_as: Option<String>,
    /// How far the chat read was asked to be kept, and since when something newer waits.
    kept: Option<u64>,
    waiting_since: Option<f32>,
}

impl GlobalChat {
    /// The lines read when the socket opened, or why not; and how far the chat was read the
    /// last time (before this start), which counts what is newer as unread.
    pub fn read(&mut self, result: Result<Vec<ChatLine>, Problem>, seen: Option<u64>) {
        match result {
            Ok(lines) => {
                self.read_problem = None;
                if let Some(seen) = seen {
                    self.log.start_after(seen);
                    self.kept.get_or_insert(seen);
                }
                self.log.read(lines);
                self.look();
            }
            Err(problem) => self.read_problem = Some(problem),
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
                self.spoke_as = Some(clean(&line.name, NAME_MAX));
                if sent.is_some_and(|s| s == self.writing.trim()) {
                    self.writing.clear();
                    self.sent = true;
                }
                self.arrived(*line);
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// Whether this client may write, as the server said.
    pub fn may(&mut self, result: Result<bool, Problem>) {
        self.may = match result {
            Ok(true) => May::Yes,
            Ok(false) => May::No,
            Err(_) => May::Unknown,
        };
    }

    /// With the tab shown, what is in it is read.
    fn look(&mut self) {
        if self.open {
            self.log.seen();
        }
    }

    fn account(&self) -> Option<&str> {
        self.place.as_ref().and_then(|p| p.account.as_deref())
    }

    /// Whether a line is this client's own: said under its account's handle, or its name.
    fn is_own(&self, said: &ChatLine) -> bool {
        self.account().is_some_and(|handle| {
            said.name
                .strip_prefix('@')
                .is_some_and(|h| h.eq_ignore_ascii_case(handle))
        }) || self.spoke_as.as_ref() == Some(&said.name)
    }

    fn unread(&self) -> usize {
        self.log.unread(|l| self.is_own(l))
    }

    /// The tab's name, with how many lines are unread.
    pub fn tab_label(&self) -> String {
        match self.unread() {
            0 => "Global Chat".to_string(),
            n @ 1..=99 => format!("Global Chat  ·  {n}"),
            _ => "Global Chat  ·  99+".to_string(),
        }
    }

    /// Why this client cannot write, if it cannot.
    fn why_not(&self) -> Option<&'static str> {
        if self.may != May::No {
            return None;
        }
        Some(if self.account().is_some() {
            "Writing in the global chat is not allowed for you on this server."
        } else {
            "Sign in to an account to write in the global chat."
        })
    }

    /// Sends the message written.
    fn send(&mut self, net: &Net) {
        let text = self.writing.trim().to_string();
        if text.is_empty() || self.sending.is_some() || self.may == May::No {
            return;
        }
        net.send(Request::SayGlobal { text: text.clone() });
        self.problem = None;
        self.sending = Some(text);
    }
}

/// The tab's area on the main screen, filled and shown here.
#[derive(Component)]
pub struct Area;

#[derive(Component)]
struct Lines;

#[derive(Component)]
struct Notice;

#[derive(Component)]
struct WriteField;

/// Keeps the chat the server's and the main screen's: the socket wanted while the main screen
/// shows, who and where it is, whether the tab shows.
fn follow(
    net: Res<Net>,
    watching: Res<WatchStatus>,
    status: Res<ServerStatus>,
    screen: Res<MainScreen>,
    new_game: Res<NewGame>,
    headset: Option<Res<InHeadset>>,
    mut chat: ResMut<GlobalChat>,
    mut asked: Local<Option<bool>>,
) {
    let ready = matches!(status.connection, Connection::Ready(_));
    let wanted = ready && !watching.is_watching();
    if *asked != Some(wanted) {
        *asked = Some(wanted);
        net.send(Request::GlobalChatSocket(wanted));
    }
    if let Connection::Ready(snap) = &status.connection {
        let place = Place {
            server: status.server.clone(),
            account: snap.account.as_ref().map(|a| a.handle.clone()),
        };
        if chat.place.as_ref() != Some(&place) {
            let other_server = chat
                .place
                .as_ref()
                .is_some_and(|p| p.server != place.server);
            if other_server {
                *chat = GlobalChat::default();
            }
            chat.may = May::Unknown;
            chat.place = Some(place);
            net.send(Request::MaySayGlobal);
        }
    }
    let open = wanted
        && screen.tab == Tab::GlobalChat
        && new_game.form.is_none()
        && !headset.is_some_and(|h| h.0);
    if chat.open != open {
        chat.open = open;
        chat.look();
    }
}

/// Shows the tab's area, with its list and field (or why there is none), or takes them down.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show_area(
    mut commands: Commands,
    chat: Res<GlobalChat>,
    fonts: Res<UiFonts>,
    mut focus: ResMut<InputFocus>,
    area: Single<(Entity, &mut Node, Option<&Children>), With<Area>>,
    field_now: Query<Entity, With<WriteField>>,
    mut was: Local<Option<(bool, Option<&'static str>)>>,
) {
    let (area, mut node, children) = area.into_inner();
    let now = (chat.open, chat.why_not());
    let standing = children.is_some_and(|c| !c.is_empty());
    if *was == Some(now) && standing == chat.open {
        return;
    }
    *was = Some(now);
    if field_now.iter().any(|e| focus.get() == Some(e)) {
        focus.clear();
    }
    node.display = if chat.open {
        Display::Flex
    } else {
        Display::None
    };
    let mut area = commands.entity(area);
    area.despawn_related::<Children>();
    if !chat.open {
        return;
    }
    let f = &*fonts;
    area.with_children(|p| {
        p.spawn(line(
            f.regular(13.0),
            colors::MUTED,
            "One chat for everybody on this server.",
        ));
        p.spawn((Lines, list()));
        p.spawn((
            Notice,
            Node {
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ));
        match chat.why_not() {
            Some(why) => {
                p.spawn(line(f.regular(14.0), colors::WARN, why));
            }
            None => {
                field(p, f, &chat.writing)
                    .insert(WriteField)
                    .observe(on_write_key);
                p.spawn(buttons()).with_children(|row| {
                    row.spawn(button(f, "Send", Action::GlobalChat(GlobalAction::Send)));
                });
            }
        }
    });
}

/// Enter in the field sends.
fn on_write_key(mut key: On<FocusedInput<KeyboardInput>>, mut chat: ResMut<GlobalChat>) {
    if key.input.state == ButtonState::Pressed && key.input.logical_key == Key::Enter {
        key.propagate(false);
        chat.bypass_change_detection().entered = true;
    }
}

fn on_action(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    mut focus: ResMut<InputFocus>,
    field_now: Query<Entity, With<WriteField>>,
    mut chat: ResMut<GlobalChat>,
) {
    let Ok(Action::GlobalChat(GlobalAction::Send)) = actions.get(activate.entity) else {
        return;
    };
    chat.send(&net);
    // The press took the keyboard from the field.
    if let Ok(field) = field_now.single() {
        focus.set(field, FocusCause::Navigated);
    }
}

/// Keeps what is typed, and sends it when Enter was pressed: after what was typed in the same
/// frame has reached the field.
fn keep_typed(
    net: Res<Net>,
    field_now: Query<&EditableText, With<WriteField>>,
    mut chat: ResMut<GlobalChat>,
) {
    let Ok(field) = field_now.single() else {
        return;
    };
    let quiet = chat.bypass_change_detection();
    // Once what was sent is to go from the field, the field holds it until it has.
    let typed = field.value().to_string();
    if quiet.writing != typed && !quiet.sent {
        quiet.writing = typed;
    }
    if std::mem::take(&mut quiet.entered) {
        chat.send(&net);
    }
}

/// Takes what was sent from the field.
fn empty_field(
    mut chat: ResMut<GlobalChat>,
    mut field: Query<&mut EditableText, With<WriteField>>,
) {
    let chat = chat.bypass_change_detection();
    if std::mem::take(&mut chat.sent)
        && let Ok(mut field) = field.single_mut()
    {
        field.clear();
    }
}

/// Draws the lines: those that came after the ones drawn, or all of them again.
fn draw_list(
    mut commands: Commands,
    chat: Res<GlobalChat>,
    fonts: Res<UiFonts>,
    lines: Query<(Entity, Option<&Children>), With<Lines>>,
    drawn: Query<&SaidLine>,
) {
    let Ok((list, children)) = lines.single() else {
        return;
    };
    let all = chat.log.lines();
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
        if all.is_empty() && chat.read_problem.is_none() {
            let words = if chat.log.is_read() {
                "Nobody has said anything yet."
            } else {
                "Reading the chat…"
            };
            p.spawn(line(f.regular(13.0), colors::MUTED, words));
        }
        for said in new {
            draw_line(p, f, said, Vec::new(), "");
        }
    });
}

/// Says why a message was not sent, or the chat not read, and that one is on its way.
fn draw_foot(
    mut commands: Commands,
    chat: Res<GlobalChat>,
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
        for problem in [&chat.problem, &chat.read_problem].into_iter().flatten() {
            p.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
        }
        if chat.sending.is_some() {
            p.spawn(line(f.regular(13.0), colors::MUTED, "Sending…"));
        }
    });
}

/// The tab's label says how many lines are unread.
fn tell_tab(
    chat: Res<GlobalChat>,
    mut label: Query<&mut Text, With<crate::browser::ChatTabLabel>>,
) {
    let words = chat.tab_label();
    for mut text in &mut label {
        if text.0 != words {
            text.0.clone_from(&words);
        }
    }
}

/// Writes down how far the chat was read: a second after it changed while the tab is open (not
/// at every line), at once when it is not.
fn keep_seen(time: Res<Time<Real>>, net: Res<Net>, mut chat: ResMut<GlobalChat>) {
    let chat = chat.bypass_change_detection();
    let Some(read) = chat.log.read_to() else {
        return;
    };
    if chat.kept == Some(read) {
        chat.waiting_since = None;
        return;
    }
    let now = time.elapsed_secs();
    let since = *chat.waiting_since.get_or_insert(now);
    if !chat.open || now - since >= KEEP_AFTER {
        net.send(Request::KeepChatSeen(read));
        chat.kept = Some(read);
        chat.waiting_since = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::session::Snapshot;
    use std::sync::mpsc::Receiver;

    fn said(id: u64, name: &str, text: &str) -> ChatLine {
        ChatLine {
            id,
            name: name.into(),
            text: text.into(),
            ..Default::default()
        }
    }

    fn some(ids: impl IntoIterator<Item = u64>) -> Vec<ChatLine> {
        ids.into_iter().map(|id| said(id, "bo", "hi")).collect()
    }

    fn snapshot(account: Option<&str>) -> Snapshot {
        Snapshot {
            server: "http://127.0.0.1:8080".into(),
            version: "1".into(),
            api_version: "1.0".into(),
            defs: vec![],
            games: vec![],
            own: vec![],
            account: account.map(|handle| crate::net::session::Account {
                handle: handle.into(),
                display_name: String::new(),
                must_change_password: false,
            }),
            session_ended: false,
        }
    }

    fn app(account: Option<&str>) -> (App, Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<MainScreen>()
            .init_resource::<NewGame>()
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Ready(snapshot(account)),
                notices: vec![],
                retry_in: None,
            })
            .insert_resource(UiFonts::for_test())
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InputFocus>()
            .add_plugins(MinimalPlugins)
            .add_plugins(GlobalChatPlugin { open: false });
        app.world_mut().spawn((
            Area,
            Node {
                display: Display::None,
                ..default()
            },
        ));
        (app, requests)
    }

    fn chat(app: &mut App) -> Mut<'_, GlobalChat> {
        app.world_mut().resource_mut::<GlobalChat>()
    }

    fn show_tab(app: &mut App, tab: Tab) {
        app.world_mut().resource_mut::<MainScreen>().tab = tab;
        app.update();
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

    #[test]
    fn the_socket_is_wanted_on_the_main_screen_and_not_in_a_game() {
        let (mut app, requests) = app(Some("ana"));
        app.update();
        let sent: Vec<Request> = requests.try_iter().collect();
        assert_eq!(
            sent,
            [Request::GlobalChatSocket(true), Request::MaySayGlobal]
        );
        app.update();
        assert!(requests.try_recv().is_err(), "asked once");
        // A game opens: the socket closes. It comes back with the main screen.
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .start_for_test();
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            [Request::GlobalChatSocket(false)]
        );
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .stop_for_test();
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            [Request::GlobalChatSocket(true)]
        );
    }

    #[test]
    fn signing_in_or_out_asks_again_who_may_write_and_keeps_the_lines() {
        let (mut app, requests) = app(None);
        app.update();
        requests.try_iter().for_each(drop);
        chat(&mut app).read(Ok(some([1, 2])), None);
        app.update();
        requests.try_iter().for_each(drop);
        chat(&mut app).may(Ok(false));
        app.world_mut().resource_mut::<ServerStatus>().connection =
            Connection::Ready(snapshot(Some("ana")));
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            [Request::MaySayGlobal]
        );
        assert_eq!(chat(&mut app).may, May::Unknown);
        assert_eq!(chat(&mut app).log.lines().len(), 2);
        // Another server: nothing of the old one stays.
        app.world_mut().resource_mut::<ServerStatus>().server = "http://other:1".into();
        app.update();
        assert!(chat(&mut app).log.lines().is_empty());
    }

    #[test]
    fn unread_counts_what_came_while_another_tab_showed_and_what_was_said_before() {
        let (mut app, _requests) = app(Some("ana"));
        app.update();
        // Never seen on this server: what is there is read.
        chat(&mut app).read(Ok(some([1, 2, 3])), None);
        assert_eq!(chat(&mut app).unread(), 0);
        chat(&mut app).arrived(said(4, "bo", "hi"));
        chat(&mut app).arrived(said(5, "@ana", "mine"));
        assert_eq!(chat(&mut app).unread(), 1, "one's own is not news");
        assert_eq!(chat(&mut app).tab_label(), "Global Chat  ·  1");
        show_tab(&mut app, Tab::GlobalChat);
        assert_eq!(chat(&mut app).unread(), 0, "reading the tab clears it");
        assert_eq!(chat(&mut app).tab_label(), "Global Chat");
        chat(&mut app).arrived(said(6, "bo", "hi"));
        assert_eq!(chat(&mut app).unread(), 0, "read as it arrives");
        show_tab(&mut app, Tab::Games);
        for id in 7..=120 {
            chat(&mut app).arrived(said(id, "bo", "hi"));
        }
        assert_eq!(chat(&mut app).tab_label(), "Global Chat  ·  99+");
    }

    #[test]
    fn what_was_said_since_the_last_start_is_unread_and_the_number_is_kept() {
        let (mut app, requests) = app(None);
        app.update();
        requests.try_iter().for_each(drop);
        // Read up to 2 last time; 3 and 4 were said since.
        chat(&mut app).read(Ok(some([1, 2, 3, 4])), Some(2));
        assert_eq!(chat(&mut app).unread(), 2);
        app.update();
        assert!(
            requests.try_recv().is_err(),
            "the number kept is that already"
        );
        // Opening the tab reads them, and the number is kept after a second, not at once.
        show_tab(&mut app, Tab::GlobalChat);
        assert_eq!(chat(&mut app).unread(), 0);
        assert!(requests.try_recv().is_err());
        std::thread::sleep(std::time::Duration::from_millis(1100));
        app.update();
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            [Request::KeepChatSeen(4)]
        );
        app.update();
        assert!(requests.try_recv().is_err(), "once");
    }

    #[test]
    fn a_first_reading_is_kept_at_once() {
        let (mut app, requests) = app(None);
        app.update();
        requests.try_iter().for_each(drop);
        chat(&mut app).read(Ok(some([7, 8])), None);
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            [Request::KeepChatSeen(8)]
        );
    }

    #[test]
    fn who_may_write_decides_what_the_tab_shows() {
        let (mut app, _requests) = app(None);
        show_tab(&mut app, Tab::GlobalChat);
        assert!(
            field_of(&mut app).is_some(),
            "not known: the server decides"
        );
        chat(&mut app).may(Ok(false));
        app.update();
        assert!(field_of(&mut app).is_none(), "no field that fails");
        assert_eq!(
            chat(&mut app).why_not(),
            Some("Sign in to an account to write in the global chat.")
        );
        // An account that is not allowed is told so, not to sign in.
        app.world_mut().resource_mut::<ServerStatus>().connection =
            Connection::Ready(snapshot(Some("ana")));
        app.update();
        chat(&mut app).may(Ok(false));
        app.update();
        assert_eq!(
            chat(&mut app).why_not(),
            Some("Writing in the global chat is not allowed for you on this server.")
        );
        chat(&mut app).may(Ok(true));
        app.update();
        assert!(field_of(&mut app).is_some());
    }

    #[test]
    fn a_refused_message_stays_in_the_field_and_a_sent_one_goes() {
        let (mut app, requests) = app(Some("ana"));
        show_tab(&mut app, Tab::GlobalChat);
        requests.try_iter().for_each(drop);
        chat(&mut app).read(Ok(some([1])), None);
        app.update();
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
        app.update();
        chat(&mut app).arrived(said(2, "bo", "hi"));
        app.update();
        assert_eq!(drawn(&mut app), 2);
        assert_eq!(
            field_of(&mut app),
            Some(field),
            "a line leaves the field alone"
        );
        assert_eq!(chat(&mut app).writing, "that was");

        chat(&mut app).entered = true;
        app.update();
        assert_eq!(
            requests.try_iter().collect::<Vec<_>>(),
            [Request::SayGlobal {
                text: "that was".into()
            }]
        );
        chat(&mut app).said(Err(too_fast()));
        app.update();
        assert_eq!(chat(&mut app).writing, "that was", "kept, with the reason");
        assert!(chat(&mut app).problem.is_some());
        chat(&mut app).entered = true;
        app.update();
        chat(&mut app).said(Ok(Box::new(said(3, "@ana", "that was"))));
        app.update();
        let text = app
            .world()
            .get::<EditableText>(field)
            .unwrap()
            .value()
            .to_string();
        assert_eq!(text, "");
        assert_eq!(chat(&mut app).unread(), 0, "one's own line is not unread");
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));
    }

    #[test]
    fn nothing_is_sent_without_the_permission_or_while_one_is_on_its_way() {
        let (mut app, requests) = app(Some("ana"));
        show_tab(&mut app, Tab::GlobalChat);
        requests.try_iter().for_each(drop);
        chat(&mut app).writing = "hi".into();
        chat(&mut app).may(Ok(false));
        let send = |app: &mut App| {
            app.world_mut()
                .resource_scope(|world, mut chat: Mut<GlobalChat>| chat.send(world.resource()));
        };
        send(&mut app);
        assert!(requests.try_recv().is_err());
        chat(&mut app).may(Ok(true));
        send(&mut app);
        send(&mut app);
        assert_eq!(requests.try_iter().count(), 1, "one at a time");
    }

    #[test]
    fn a_failed_reading_is_said_and_a_later_one_clears_it() {
        let (mut app, _requests) = app(None);
        show_tab(&mut app, Tab::GlobalChat);
        chat(&mut app).read(Err(Problem::Unreachable("down".into())), None);
        assert!(chat(&mut app).read_problem.is_some());
        assert!(!chat(&mut app).log.is_read());
        chat(&mut app).read(Ok(vec![]), None);
        assert!(chat(&mut app).read_problem.is_none());
        assert!(chat(&mut app).log.is_read());
    }

    #[test]
    fn the_tabs_label_follows_the_unread_count() {
        let (mut app, _requests) = app(None);
        let label = app
            .world_mut()
            .spawn((Text::new("Global Chat"), crate::browser::ChatTabLabel))
            .id();
        chat(&mut app).read(Ok(some([1])), None);
        chat(&mut app).arrived(said(2, "bo", "hi"));
        app.update();
        assert_eq!(
            app.world().get::<Text>(label).unwrap().0,
            "Global Chat  ·  1"
        );
    }
}
