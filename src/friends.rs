//! The signed-in account's friends: who is online, requests in and out, invitations to games,
//! and the settings that go with them (Bingle's ADR 0105 and 0106). What is said with a friend is
//! `direct_messages.rs`'s: while a conversation is open, the panel gives way to it.
//!
//! The list lives in [`Friends`], filled by the network thread: when the account's socket opens
//! or says the list changed, and after every change made here. Whether a friend is online is not
//! sent when it changes, so while the panel shows the list is read again every
//! [`REFRESH_EVERY`], as Bingle's own page does.
//!
//! The panel is a page of the escape menu, *Profile*, *Friends* (`escape_menu::FriendsPage`),
//! for an account; `--friends` opens the menu there once connected. Nothing of it stands on the
//! screen otherwise but its notices, small, in the corner at the window's bottom right, under
//! the column on the right, where nothing else stands (`Notices`, `place_notices`), and over the
//! escape menu's dimming too, at the window's top right: a call, with *Answer* and *Decline*
//! while it rings and its own controls while it is on, and one quiet button that says what
//! waits (invitations, friend requests, messages not read: `waiting_words`) and opens the page.

use std::collections::BTreeSet;
use std::time::Duration;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::input_focus::{AutoFocus, FocusedInput, InputFocus};
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui_widgets::{Activate, Button, ScrollArea};

use crate::browser::{Action, button, buttons, chip, colors, line};
use crate::call::{Call, DirectCalling, Phase};
use crate::direct_messages::TalkSummary;
use crate::escape_menu::{EscapeMenu, FriendsPage, Page};
use crate::fonts::UiFonts;
use crate::net::api::{FriendSettings, FriendsList};
use crate::net::session::Problem;
use crate::net::{Connection, FriendCall, Net, Request, ServerStatus, Target, WatchStatus, watch};
use crate::side::{self, SideColumn};
use crate::sign_in::text_field;

/// How often the list is read again while the panel is open, for who is online.
pub const REFRESH_EVERY: Duration = Duration::from_secs(10);

/// The longest message the server takes, in characters.
pub const MESSAGE_MAX: usize = 500;

pub struct FriendsPlugin;

impl Plugin for FriendsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (spawn_panel, spawn_notices))
            .add_observer(on_friend_action)
            .add_systems(
                Update,
                (
                    follow_account,
                    follow_game,
                    follow_menu,
                    refresh_while_open,
                    keep_typed,
                    rebuild.run_if(
                        resource_changed::<Friends>
                            .or_eager(resource_changed::<ServerStatus>)
                            .or_eager(resource_changed::<DirectCalling>)
                            .or_eager(resource_changed::<TalkSummary>),
                    ),
                    draw_notices.run_if(
                        resource_changed::<Friends>
                            .or_eager(resource_changed::<ServerStatus>)
                            .or_eager(resource_changed::<DirectCalling>)
                            .or_eager(resource_changed::<TalkSummary>)
                            .or_eager(resource_exists_and_changed::<EscapeMenu>),
                    ),
                    place_notices,
                    color_badge,
                )
                    .chain(),
            );
    }
}

/// The friends list and the panel's state.
#[derive(Resource, Debug)]
pub struct Friends {
    /// As the server last said; `None` until read, or while nobody is signed in.
    pub list: Option<FriendsList>,
    pub settings: Option<FriendSettings>,
    /// Why the last call or reading went wrong.
    pub problem: Option<Problem>,
    /// The friends' page shows (the escape menu at *Friends*: `follow_menu`), and with it the
    /// list.
    pub open: bool,
    /// The handle typed to ask.
    pub asking: String,
    /// The friend *Remove* was pressed for once: it asks before it is done.
    pub removing: Option<String>,
    /// The game this client has a seat in that has not started, to invite friends to.
    pub invite_room: Option<String>,
    /// The friends invited to it from here.
    pub invited: BTreeSet<String>,
    /// The handle field had the keyboard when the panel was last drawn.
    typing: bool,
    refresh: Timer,
    /// Whose list it is: the server and the account's handle.
    place: Option<(String, String)>,
}

impl Default for Friends {
    fn default() -> Self {
        Friends {
            list: None,
            settings: None,
            problem: None,
            open: false,
            asking: String::new(),
            removing: None,
            invite_room: None,
            invited: BTreeSet::new(),
            typing: false,
            refresh: Timer::new(REFRESH_EVERY, TimerMode::Repeating),
            place: None,
        }
    }
}

impl Friends {
    /// Requests to answer and invitations not answered yet: what the notice counts, with the
    /// messages not read.
    pub fn waiting(&self) -> usize {
        self.list.as_ref().map_or(0, |l| {
            l.incoming.len() + l.invites.iter().filter(|i| i.pending()).count()
        })
    }

    /// The server answered a friends call.
    pub fn done(&mut self, call: &FriendCall, result: Result<FriendsList, Problem>) {
        match result {
            Ok(list) => {
                self.problem = None;
                match call {
                    FriendCall::Ask(_) => self.asking.clear(),
                    FriendCall::Invite { handle, .. } => {
                        self.invited.insert(handle.clone());
                    }
                    FriendCall::Remove(_) => self.removing = None,
                    _ => {}
                }
                self.read(Ok(list));
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// The list was read. Whether that changed anything, so that the panel is only drawn again
    /// when it did.
    pub fn read(&mut self, result: Result<FriendsList, Problem>) -> bool {
        match result {
            Ok(list) if self.list.as_ref() == Some(&list) => false,
            Ok(list) => {
                self.list = Some(list);
                true
            }
            Err(problem) if self.problem.as_ref() == Some(&problem) => false,
            Err(problem) => {
                self.problem = Some(problem);
                true
            }
        }
    }

    /// Somebody else is signed in, or nobody.
    fn forget(&mut self) {
        *self = Friends::default();
    }
}

/// What a button on the friends panel does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendAction {
    /// Open the escape menu at the friends' page: the notice of what waits.
    Open,
    /// Ask the handle typed.
    Ask,
    /// A friends call, as it is.
    Call(FriendCall),
    /// *Remove* pressed: the first press asks, the second removes.
    Remove(String),
    /// Not removing after all.
    KeepFriend,
    /// Accept an invitation and join its game.
    Join(String),
    Settings(FriendSettings),
    /// Open the conversation with the friend at this address.
    Talk(String),
    /// Back to the list.
    StopTalking,
    /// Send the message written.
    Send,
    /// Ring the friend at this address (or answer them), by the name they go by.
    Ring {
        address: String,
        name: String,
    },
    /// End the call, or decline it.
    HangUp,
    /// Mute the microphone in the call, or unmute it.
    Mute,
}

/// Sends what the handle field holds as a friend request.
fn ask(net: &Net, friends: &mut Friends) {
    let handle = friends
        .asking
        .trim()
        .trim_start_matches('@')
        .trim()
        .to_string();
    if !handle.is_empty() {
        net.send(Request::Friend(FriendCall::Ask(handle)));
    }
}

fn on_friend_action(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    mut friends: ResMut<Friends>,
    mut calling: ResMut<DirectCalling>,
    menu: Option<ResMut<EscapeMenu>>,
) {
    let Ok(Action::Friends(action)) = actions.get(activate.entity) else {
        return;
    };
    match action {
        FriendAction::Open => {
            if let Some(mut menu) = menu {
                menu.open_at(Page::Friends);
            }
        }
        FriendAction::Ask => ask(&net, &mut friends),
        FriendAction::Call(call) => net.send(Request::Friend(call.clone())),
        FriendAction::Remove(handle) => {
            if friends.removing.as_ref() == Some(handle) {
                net.send(Request::Friend(FriendCall::Remove(handle.clone())));
            } else {
                friends.removing = Some(handle.clone());
            }
        }
        FriendAction::KeepFriend => friends.removing = None,
        FriendAction::Join(room) => net.send(Request::Friend(FriendCall::AnswerInvite {
            room: room.clone(),
            accept: true,
        })),
        FriendAction::Settings(settings) => net.send(Request::FriendSettings(Some(*settings))),
        // The conversation itself is `direct_messages.rs`'s.
        FriendAction::Talk(_) | FriendAction::StopTalking => friends.problem = None,
        FriendAction::Send => {}
        FriendAction::Ring { address, name } => calling.ring(&net, address, name),
        FriendAction::HangUp => calling.hang_up(&net),
        FriendAction::Mute => calling.toggle_mute(),
    }
}

/// An invitation accepted: join its game (a free seat if it has one, watching otherwise).
pub fn accepted(net: &Net, watching: &mut WatchStatus, call: &FriendCall) {
    if let FriendCall::AnswerInvite { room, accept: true } = call {
        watch(net, watching, Target::Join(room.clone()));
    }
}

/// Signed in, the list and the settings are read. They are one account's on one server, as
/// the conversations are: kept while connecting again, forgotten on signing out or when either
/// changes.
fn follow_account(status: Res<ServerStatus>, net: Res<Net>, mut friends: ResMut<Friends>) {
    if !status.is_changed() {
        return;
    }
    // Connecting again: nobody has changed.
    let Connection::Ready(snap) = &status.connection else {
        return;
    };
    let place = snap
        .account
        .as_ref()
        .map(|a| (status.server.clone(), a.handle.clone()));
    if friends.place != place {
        // Before any was known, what was read is this account's.
        if friends.place.is_some() {
            let open = friends.open;
            friends.forget();
            // Still open for the next account, as it was asked to be.
            friends.open = open;
        }
        friends.place = place;
    }
    if friends.place.is_none() {
        return;
    }
    if friends.settings.is_none() {
        net.send(Request::FriendSettings(None));
    }
    net.send(Request::Friends);
}

/// The game a friend can be invited to: one this client has a seat in, not started yet.
fn follow_game(watching: Res<WatchStatus>, mut friends: ResMut<Friends>) {
    if !watching.is_changed() {
        return;
    }
    let room = watching
        .table
        .as_ref()
        .filter(|t| t.in_lobby())
        .map(|t| t.room_code.clone());
    if friends.invite_room != room {
        friends.invite_room = room;
        friends.invited.clear();
    }
}

/// The list shows while the menu is at the friends' page, and is read as it opens. Signed out
/// there, the page goes back to *Profile*.
pub(crate) fn follow_menu(
    menu: Option<ResMut<EscapeMenu>>,
    status: Res<ServerStatus>,
    net: Res<Net>,
    mut friends: ResMut<Friends>,
) {
    let Some(mut menu) = menu else {
        return;
    };
    if menu.page == Page::Friends
        && matches!(&status.connection, Connection::Ready(s) if s.account.is_none())
    {
        menu.page = Page::Profile;
    }
    let open = menu.at_friends();
    if friends.open != open {
        friends.open = open;
        if open {
            net.send(Request::Friends);
            friends.refresh.reset();
        }
    }
}

fn refresh_while_open(time: Res<Time>, net: Res<Net>, mut friends: ResMut<Friends>) {
    let friends = friends.bypass_change_detection();
    if friends.open && friends.list.is_some() && friends.refresh.tick(time.delta()).just_finished()
    {
        net.send(Request::Friends);
    }
}

/// The handle field.
#[derive(Component)]
struct AskField;

/// What is typed in the handle field, kept, so that a panel drawn again shows it; and whether it
/// has the keyboard, so that it keeps it.
fn keep_typed(
    focus: Res<InputFocus>,
    field: Query<(Entity, &EditableText), With<AskField>>,
    mut friends: ResMut<Friends>,
) {
    let friends = friends.bypass_change_detection();
    let field = field.single().ok();
    if let Some((_, text)) = field {
        let typed = text.value().to_string();
        if friends.asking != typed {
            friends.asking = typed;
        }
    }
    friends.typing = field.is_some_and(|(entity, _)| focus.get() == Some(entity));
}

#[derive(Component)]
pub struct FriendsPanel;

/// The panel, on the escape menu's friends' page, above the conversation's.
pub fn spawn_panel(mut commands: Commands, page: Single<Entity, With<FriendsPage>>) {
    commands.entity(*page).with_child((
        FriendsPanel,
        ScrollArea,
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            // Scrolls within the menu, giving the conversation under it its room.
            min_height: px(0),
            flex_shrink: 1.0,
            overflow: Overflow::scroll_y(),
            ..default()
        },
        TabGroup::new(1),
    ));
}

pub fn rebuild(
    mut commands: Commands,
    status: Res<ServerStatus>,
    friends: Res<Friends>,
    calling: Res<DirectCalling>,
    talks: Res<TalkSummary>,
    fonts: Res<UiFonts>,
    panel: Single<(Entity, &mut Node), With<FriendsPanel>>,
) {
    let (panel, mut node) = panel.into_inner();
    let signed_in = matches!(&status.connection, Connection::Ready(s) if s.account.is_some());
    node.display = if signed_in {
        Display::Flex
    } else {
        Display::None
    };
    let f = &*fonts;
    commands
        .entity(panel)
        .despawn_related::<Children>()
        .with_children(|p| {
            if signed_in {
                draw(p, f, &friends, &calling.call, &talks);
            }
        });
}

fn act(f: &UiFonts, label: &str, action: FriendAction) -> impl Bundle {
    button(f, label, Action::Friends(action))
}

/// The call: at the head of the friends' page, and its notice elsewhere (a ring must be seen).
fn call_bar(p: &mut ChildSpawnerCommands, f: &UiFonts, call: &Call) {
    if let Some(error) = &call.error {
        p.spawn(line(f.regular(13.0), colors::WARN, error));
    }
    let text = match call.phase {
        Phase::Idle => return,
        Phase::Ringing => format!("{} is calling", call.name),
        Phase::Calling => format!("Calling {}…", call.name),
        Phase::Live if !call.connected => format!("Connecting to {}…", call.name),
        Phase::Live if call.speaking => format!("In a call with {}  ·  speaking", call.name),
        Phase::Live => format!("In a call with {}", call.name),
    };
    p.spawn(line(f.semibold(14.0), colors::TEXT, &text));
    p.spawn(buttons()).with_children(|row| match call.phase {
        Phase::Ringing => {
            row.spawn(act(
                f,
                "Answer",
                FriendAction::Ring {
                    address: call.peer.clone(),
                    name: call.name.clone(),
                },
            ));
            row.spawn(act(f, "Decline", FriendAction::HangUp));
        }
        Phase::Live => {
            row.spawn(chip(
                f,
                "Mute",
                Action::Friends(FriendAction::Mute),
                call.muted,
            ));
            row.spawn(act(f, "Hang up", FriendAction::HangUp));
        }
        _ => {
            row.spawn(act(f, "Hang up", FriendAction::HangUp));
        }
    });
}

fn draw(
    p: &mut ChildSpawnerCommands,
    f: &UiFonts,
    friends: &Friends,
    call: &Call,
    talks: &TalkSummary,
) {
    // Drawn only while the page shows: its notices stand for it elsewhere.
    if !friends.open {
        return;
    }
    call_bar(p, f, call);
    if let Some(problem) = &friends.problem {
        p.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
    }
    let Some(list) = &friends.list else {
        p.spawn(line(f.regular(13.0), colors::MUTED, "Reading the list…"));
        return;
    };
    if talks.with.is_some() {
        p.spawn(buttons()).with_children(|row| {
            row.spawn(act(f, "Back to friends", FriendAction::StopTalking));
        });
        return;
    }

    for invite in &list.invites {
        let text = format!("{} invites you to {}", invite.from, invite.game);
        p.spawn(line(f.semibold(14.0), colors::TEXT, &text));
        if !invite.notice.is_empty() {
            p.spawn(line(f.regular(13.0), colors::MUTED, &invite.notice));
        }
        p.spawn(buttons()).with_children(|row| {
            if invite.pending() {
                row.spawn(act(f, "Join", FriendAction::Join(invite.room.clone())));
                row.spawn(act(
                    f,
                    "Decline",
                    FriendAction::Call(FriendCall::AnswerInvite {
                        room: invite.room.clone(),
                        accept: false,
                    }),
                ));
            } else {
                row.spawn(act(
                    f,
                    "Dismiss",
                    FriendAction::Call(FriendCall::Dismiss(invite.room.clone())),
                ));
            }
        });
    }

    for asker in &list.incoming {
        p.spawn(line(
            f.regular(14.0),
            colors::TEXT,
            &format!("{} asks to be your friend", asker.name),
        ));
        p.spawn(buttons()).with_children(|row| {
            for (label, accept) in [("Accept", true), ("Decline", false)] {
                row.spawn(act(
                    f,
                    label,
                    FriendAction::Call(FriendCall::Answer {
                        handle: asker.handle.clone(),
                        accept,
                    }),
                ));
            }
        });
    }

    if list.friends.is_empty() {
        p.spawn(line(
            f.regular(13.0),
            colors::MUTED,
            "No friends yet: ask somebody by their handle below.",
        ));
    }
    let mut friends_sorted: Vec<_> = list.friends.iter().collect();
    friends_sorted.sort_by_key(|x| (!x.online, x.handle.to_lowercase()));
    for friend in friends_sorted {
        p.spawn(Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(4),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Node {
                    width: px(10),
                    height: px(10),
                    border_radius: BorderRadius::all(px(5)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(if friend.online {
                    colors::GOOD
                } else {
                    colors::FIELD_EDGE
                }),
            ));
            let (font, color) = if friend.online {
                (f.semibold(14.0), colors::TEXT)
            } else {
                (f.regular(14.0), colors::MUTED)
            };
            row.spawn(line(font, color, &friend.name));
            if let Some(room) = &friends.invite_room {
                if friends.invited.contains(&friend.handle) {
                    row.spawn(line(f.regular(13.0), colors::MUTED, "invited"));
                } else {
                    row.spawn(act(
                        f,
                        "Invite",
                        FriendAction::Call(FriendCall::Invite {
                            handle: friend.handle.clone(),
                            room: room.clone(),
                        }),
                    ));
                }
            }
            let write = match talks.unread.get(&friend.address) {
                None => "Write".to_string(),
                Some(n) => format!("Write  ·  {n}"),
            };
            row.spawn(act(f, &write, FriendAction::Talk(friend.address.clone())));
            // Here, or hidden but has written or rung lately.
            if friend.can_call && call.phase == Phase::Idle {
                row.spawn(act(
                    f,
                    "Call",
                    FriendAction::Ring {
                        address: friend.address.clone(),
                        name: friend.name.clone(),
                    },
                ));
            }
            if friends.removing.as_ref() == Some(&friend.handle) {
                row.spawn(act(
                    f,
                    "Remove",
                    FriendAction::Remove(friend.handle.clone()),
                ));
                row.spawn(act(f, "Keep", FriendAction::KeepFriend));
            } else {
                row.spawn(act(
                    f,
                    "Remove",
                    FriendAction::Remove(friend.handle.clone()),
                ));
            }
        });
        if friends.removing.as_ref() == Some(&friend.handle) {
            p.spawn(line(
                f.regular(13.0),
                colors::WARN,
                &format!("No longer friends with {}?", friend.name),
            ));
        }
    }

    for asked in &list.outgoing {
        p.spawn(buttons()).with_children(|row| {
            row.spawn(line(
                f.regular(13.0),
                colors::MUTED,
                &format!("Asked {}", asked.name),
            ));
            row.spawn(act(
                f,
                "Cancel",
                FriendAction::Call(FriendCall::Remove(asked.handle.clone())),
            ));
        });
    }

    p.spawn(line(f.semibold(14.0), colors::TEXT, "Ask a friend"));
    let mut field = p.spawn((AskField, text_field(f, &friends.asking), TabIndex(0)));
    field.observe(on_ask_key);
    if friends.typing {
        field.insert(AutoFocus);
    }
    p.spawn(buttons()).with_children(|row| {
        row.spawn(act(f, "Ask", FriendAction::Ask));
    });

    if let Some(settings) = friends.settings {
        p.spawn(line(f.semibold(14.0), colors::TEXT, "Settings"));
        let toggles = [
            (
                "Friends see when I'm here",
                settings.show_presence,
                FriendSettings {
                    show_presence: !settings.show_presence,
                    ..settings
                },
            ),
            (
                "Friends may invite me to games",
                settings.accept_invites,
                FriendSettings {
                    accept_invites: !settings.accept_invites,
                    ..settings
                },
            ),
            (
                "Mail me friend requests",
                settings.mail_requests,
                FriendSettings {
                    mail_requests: !settings.mail_requests,
                    ..settings
                },
            ),
            (
                "Mail me messages",
                settings.mail_messages,
                FriendSettings {
                    mail_messages: !settings.mail_messages,
                    ..settings
                },
            ),
        ];
        p.spawn(buttons()).with_children(|row| {
            for (label, on, then) in toggles {
                row.spawn(chip(
                    f,
                    label,
                    Action::Friends(FriendAction::Settings(then)),
                    on,
                ));
            }
        });
    }
}

/// The notices at the window's bottom right: a call, and what waits.
#[derive(Component)]
pub struct Notices;

/// How far above the window's bottom the notices stand, in the corner under the column.
const NOTICES_BOTTOM: f32 = 16.0;
/// How far below the window's top they stand while the escape menu is open: level with the
/// column, which it dims.
const NOTICES_TOP: f32 = 40.0;

fn spawn_notices(mut commands: Commands) {
    commands.spawn((
        Notices,
        crate::login::MainOnly,
        // Only its cards: beside them the table is clicked.
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(NOTICES_BOTTOM),
            right: px(side::RIGHT),
            width: px(side::WIDTH),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            row_gap: px(6),
            ..default()
        },
        // Over the escape menu's dimming: a ring is answered whatever is open.
        GlobalZIndex(101),
    ));
}

/// The notice of what waits: one quiet button that opens the friends' page.
#[derive(Component)]
struct Badge;

/// What waits, as the notice says it: invitations to games not answered, friend requests and
/// messages not read; nothing when none waits.
pub fn waiting_words(invitations: usize, requests: usize, messages: usize) -> Option<String> {
    let counted = |n: usize, one: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {one}s")),
    };
    let words: Vec<String> = [
        counted(invitations, "invitation"),
        counted(requests, "friend request"),
        counted(messages, "message"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!words.is_empty()).then(|| words.join(" · "))
}

/// Draws the notices: the call and what waits, for an account, while the friends' page does not
/// show them itself. While the menu is open only the call: the menu's *Profile* says what waits.
#[allow(clippy::too_many_arguments)]
fn draw_notices(
    mut commands: Commands,
    status: Res<ServerStatus>,
    friends: Res<Friends>,
    calling: Res<DirectCalling>,
    talks: Res<TalkSummary>,
    fonts: Res<UiFonts>,
    menu: Option<Res<EscapeMenu>>,
    root: Single<Entity, With<Notices>>,
) {
    let signed_in = matches!(&status.connection, Connection::Ready(s) if s.account.is_some());
    let menu_open = menu.is_some_and(|m| m.open);
    let f = &*fonts;
    let call = &calling.call;
    commands
        .entity(*root)
        .despawn_related::<Children>()
        .with_children(|p| {
            if !signed_in || friends.open {
                return;
            }
            if call.phase != Phase::Idle || call.error.is_some() {
                p.spawn((
                    Node {
                        max_width: percent(100),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::axes(px(12), px(8)),
                        row_gap: px(2),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(8)),
                        ..default()
                    },
                    BackgroundColor(colors::PANEL),
                    BorderColor::all(colors::BORDER),
                ))
                .with_children(|card| call_bar(card, f, call));
            }
            if menu_open {
                return;
            }
            let list = friends.list.as_ref();
            let words = waiting_words(
                list.map_or(0, |l| l.invites.iter().filter(|i| i.pending()).count()),
                list.map_or(0, |l| l.incoming.len()),
                list.map_or(0, |l| talks.waiting(l)),
            );
            if let Some(words) = words {
                p.spawn((
                    Badge,
                    Button,
                    Action::Friends(FriendAction::Open),
                    Hovered::default(),
                    Node {
                        max_width: percent(100),
                        padding: UiRect::axes(px(10), px(5)),
                        column_gap: px(7),
                        align_items: AlignItems::Center,
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(13)),
                        ..default()
                    },
                    BackgroundColor(colors::PANEL),
                    BorderColor::all(colors::BORDER),
                ))
                .with_children(|badge| {
                    badge.spawn((
                        Node {
                            width: px(8),
                            height: px(8),
                            border_radius: BorderRadius::all(px(4)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(colors::GOOD),
                        Pickable::IGNORE,
                    ));
                    badge.spawn((
                        line(f.regular(13.0), colors::TEXT, &words),
                        Pickable::IGNORE,
                    ));
                });
            }
        });
}

/// Keeps the notices in the corner under the column on the right, as wide as it: nothing else
/// stands there (the column ends above it, and what stands along the bottom keeps left of it:
/// `side::clear_of`, the panel of actions and the plaque over it, a hand of cards), while at the
/// window's top they covered what stands at its middle (a battle's card, the banners, what is
/// spread). While the menu is open, at the column's head instead, over the column it dims: the
/// menu's widest page (*Key Bindings*) reaches the window's bottom corners in a 1280×720 window,
/// its *Back* along its foot, and has nothing to click at its top. And there too while the column is
/// put away (`status_board::Collapsed`): what stands along the bottom has its corner.
fn place_notices(
    column: Query<&ComputedNode, With<SideColumn>>,
    menu: Option<Res<EscapeMenu>>,
    collapsed: Option<Res<crate::status_board::Collapsed>>,
    mut root: Single<&mut Node, With<Notices>>,
) {
    let over = menu.is_some_and(|m| m.open) || collapsed.is_some_and(|c| c.away());
    let (top, bottom) = if over {
        (px(NOTICES_TOP), Val::Auto)
    } else {
        (Val::Auto, px(NOTICES_BOTTOM))
    };
    let width = px(side::width(column.single().ok()));
    if root.top != top || root.bottom != bottom || root.width != width {
        root.top = top;
        root.bottom = bottom;
        root.width = width;
    }
}

type Badges<'w, 's> =
    Query<'w, 's, (&'static Hovered, &'static mut BorderColor), (With<Badge>, Changed<Hovered>)>;

fn color_badge(mut badges: Badges) {
    for (hovered, mut border) in &mut badges {
        *border = BorderColor::all(if hovered.0 {
            colors::BORDER_HOVER
        } else {
            colors::BORDER
        });
    }
}

/// Enter in the handle field asks.
fn on_ask_key(
    mut key: On<FocusedInput<KeyboardInput>>,
    net: Res<Net>,
    mut friends: ResMut<Friends>,
) {
    if key.input.state == ButtonState::Pressed && key.input.logical_key == Key::Enter {
        key.propagate(false);
        ask(&net, &mut friends);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::{Friend, FriendInvite};

    fn friend(handle: &str, online: bool) -> Friend {
        Friend {
            handle: handle.into(),
            name: format!("@{handle}"),
            address: format!("addr-{handle}"),
            online,
            can_call: online,
        }
    }

    fn invite(room: &str, status: &str) -> FriendInvite {
        FriendInvite {
            room: room.into(),
            game: "Hex (7×7)".into(),
            from: "@bo".into(),
            status: status.into(),
            notice: String::new(),
        }
    }

    #[test]
    fn requests_and_pending_invitations_are_what_waits() {
        let mut friends = Friends::default();
        assert_eq!(friends.waiting(), 0);
        friends.read(Ok(FriendsList {
            friends: vec![friend("bo", true)],
            incoming: vec![friend("cy", false)],
            outgoing: vec![friend("di", false)],
            invites: vec![invite("AB12CD", "pending"), invite("EF34GH", "accepted")],
        }));
        assert_eq!(friends.waiting(), 2);
    }

    #[test]
    fn a_call_done_clears_what_it_was_about_and_a_refusal_is_kept() {
        let mut friends = Friends {
            asking: "bo".into(),
            removing: Some("cy".into()),
            ..Default::default()
        };
        let list = FriendsList {
            outgoing: vec![friend("bo", false)],
            ..Default::default()
        };
        friends.done(&FriendCall::Ask("bo".into()), Ok(list.clone()));
        assert_eq!(friends.asking, "");
        assert_eq!(friends.list, Some(list));

        friends.done(
            &FriendCall::Invite {
                handle: "bo".into(),
                room: "AB12CD".into(),
            },
            Ok(FriendsList::default()),
        );
        assert!(friends.invited.contains("bo"));

        let nobody = Problem::Refused {
            status: 404,
            message: "session: there is no account with that handle".into(),
        };
        friends.done(&FriendCall::Ask("zz".into()), Err(nobody.clone()));
        assert_eq!(friends.problem, Some(nobody));
        assert_eq!(friends.removing.as_deref(), Some("cy"), "untouched");
    }

    fn ready_as(server: &str, account: Option<&str>) -> ServerStatus {
        ServerStatus {
            server: server.into(),
            connection: Connection::Ready(crate::net::session::Snapshot {
                server: server.into(),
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
            }),
            notices: vec![],
            retry_in: None,
        }
    }

    #[test]
    fn connecting_again_keeps_the_list_and_another_server_or_account_forgets_it() {
        const HERE: &str = "http://127.0.0.1:8080";
        let (net, _requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .insert_resource(ready_as(HERE, Some("me")))
            .init_resource::<Friends>()
            .add_systems(Update, follow_account);
        app.update();
        let settings = FriendSettings {
            mail_requests: true,
            show_presence: false,
            accept_invites: true,
            mail_messages: false,
        };
        let fill = |app: &mut App| {
            let mut f = app.world_mut().resource_mut::<Friends>();
            f.list = Some(FriendsList {
                friends: vec![friend("bo", true)],
                ..Default::default()
            });
            f.settings = Some(settings);
            f.asking = "c".into();
            f.open = true;
        };
        let set = |app: &mut App, status: ServerStatus| {
            *app.world_mut().resource_mut::<ServerStatus>() = status;
            app.update();
        };
        let kept = |app: &App| {
            let f = app.world().resource::<Friends>();
            (
                f.list.is_some(),
                f.settings.is_some(),
                f.asking.clone(),
                f.open,
            )
        };
        fill(&mut app);
        let mut lost = ready_as(HERE, Some("me"));
        lost.connection = Connection::Connecting;
        set(&mut app, lost.clone());
        assert_eq!(
            kept(&app),
            (true, true, "c".into(), true),
            "connecting again"
        );
        lost.connection = Connection::Failed(Problem::Unreachable("down".into()));
        set(&mut app, lost);
        assert_eq!(
            kept(&app),
            (true, true, "c".into(), true),
            "while it is down"
        );
        set(&mut app, ready_as(HERE, Some("me")));
        assert_eq!(
            kept(&app),
            (true, true, "c".into(), true),
            "back as the same account"
        );

        // Signed out, another account, another server: forgotten, the panel still open.
        let gone = (false, false, String::new(), true);
        for status in [
            ready_as(HERE, None),
            ready_as(HERE, Some("other")),
            ready_as("http://127.0.0.1:9090", Some("me")),
        ] {
            set(&mut app, ready_as(HERE, Some("me")));
            fill(&mut app);
            set(&mut app, status.clone());
            assert_eq!(kept(&app), gone, "{status:?}");
        }
    }

    #[test]
    fn what_waits_is_said_in_a_few_words() {
        assert_eq!(waiting_words(0, 0, 0), None);
        assert_eq!(waiting_words(1, 0, 0).as_deref(), Some("1 invitation"));
        assert_eq!(
            waiting_words(2, 1, 3).as_deref(),
            Some("2 invitations · 1 friend request · 3 messages")
        );
        assert_eq!(waiting_words(0, 0, 1).as_deref(), Some("1 message"));
    }

    /// An app signed in as @me, with the friends' plugin, the menu closed, and what it asked.
    fn notices_app() -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .insert_resource(ready_as("http://127.0.0.1:8080", Some("me")))
            .insert_resource(crate::fonts::UiFonts::for_test())
            .init_resource::<Friends>()
            .init_resource::<DirectCalling>()
            .init_resource::<TalkSummary>()
            .init_resource::<WatchStatus>()
            .init_resource::<InputFocus>()
            .init_resource::<EscapeMenu>()
            // What a button's click reads besides (`browser::on_activate`).
            .init_resource::<crate::net::GameList>()
            .init_resource::<crate::new_game::NewGame>()
            .init_resource::<crate::browser::ChosenMembers>()
            .init_resource::<crate::browser::MainScreen>()
            .init_resource::<crate::sign_in::Signing>()
            .add_plugins(FriendsPlugin);
        app.world_mut().spawn((Node::default(), FriendsPage));
        app.update();
        (app, requests)
    }

    /// The words under the notices, in order.
    fn noticed(app: &mut App) -> Vec<String> {
        fn walk(world: &World, at: Entity, found: &mut Vec<String>) {
            if let Some(text) = world.get::<Text>(at) {
                found.push(text.0.clone());
            }
            for child in world.get::<Children>(at).into_iter().flat_map(|c| c.iter()) {
                walk(world, child, found);
            }
        }
        let world = app.world_mut();
        let root = world
            .query_filtered::<Entity, With<Notices>>()
            .single(world)
            .unwrap();
        let mut found = Vec::new();
        walk(world, root, &mut found);
        found
    }

    fn press(app: &mut App, action: FriendAction) {
        let world = app.world_mut();
        let button = world
            .query::<(Entity, &Action)>()
            .iter(world)
            .find(|(_, a)| **a == Action::Friends(action.clone()))
            .map(|(e, _)| e)
            .unwrap_or_else(|| panic!("no {action:?}"));
        world.trigger(Activate { entity: button });
        app.update();
    }

    #[test]
    fn a_ringing_call_is_noticed_and_answered_there() {
        let (mut app, requests) = notices_app();
        assert_eq!(noticed(&mut app), Vec::<String>::new(), "nothing waits");
        app.world_mut()
            .resource_mut::<DirectCalling>()
            .call
            .heard_ring("addr-bo", "@bo");
        app.update();
        assert_eq!(noticed(&mut app), ["@bo is calling", "Answer", "Decline"]);
        requests.try_iter().count();
        press(
            &mut app,
            FriendAction::Ring {
                address: "addr-bo".into(),
                name: "@bo".into(),
            },
        );
        assert_eq!(
            app.world().resource::<DirectCalling>().call.phase,
            Phase::Live
        );
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            asked.contains(&Request::Call {
                to: "addr-bo".into(),
                join: true
            }),
            "{asked:?}"
        );
        assert_eq!(
            noticed(&mut app),
            ["Connecting to @bo…", "Mute", "Hang up"],
            "the call's own controls while it is on"
        );
        press(&mut app, FriendAction::HangUp);
        assert_eq!(noticed(&mut app), Vec::<String>::new());
    }

    #[test]
    fn what_waits_is_one_quiet_notice_that_opens_the_friends_page() {
        let (mut app, requests) = notices_app();
        app.world_mut().resource_mut::<Friends>().list = Some(FriendsList {
            friends: vec![friend("bo", true)],
            incoming: vec![friend("cy", false)],
            outgoing: vec![],
            invites: vec![invite("AB12CD", "pending"), invite("EF34GH", "accepted")],
        });
        app.update();
        assert_eq!(noticed(&mut app), ["1 invitation · 1 friend request"]);
        requests.try_iter().count();
        press(&mut app, FriendAction::Open);
        assert!(app.world().resource::<EscapeMenu>().at_friends());
        assert!(app.world().resource::<Friends>().open, "the list shows");
        assert!(
            requests.try_iter().any(|r| r == Request::Friends),
            "and is read as it opens"
        );
        assert_eq!(
            noticed(&mut app),
            Vec::<String>::new(),
            "the page shows it all"
        );
    }

    #[test]
    fn over_the_menu_only_a_call_is_noticed_at_the_window_edge() {
        let (mut app, _requests) = notices_app();
        app.world_mut().resource_mut::<Friends>().list = Some(FriendsList {
            friends: vec![friend("bo", true)],
            incoming: vec![friend("cy", false)],
            outgoing: vec![],
            invites: vec![],
        });
        app.update();
        assert_eq!(noticed(&mut app), ["1 friend request"]);
        // The menu says what waits on its Profile page.
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Settings);
        app.update();
        assert_eq!(noticed(&mut app), Vec::<String>::new());
        // A ring is seen whatever is open.
        app.world_mut()
            .resource_mut::<DirectCalling>()
            .call
            .heard_ring("addr-bo", "@bo");
        app.update();
        assert_eq!(noticed(&mut app), ["@bo is calling", "Answer", "Decline"]);
        app.world_mut().resource_mut::<EscapeMenu>().open = false;
        app.update();
        assert_eq!(
            noticed(&mut app),
            ["@bo is calling", "Answer", "Decline", "1 friend request"]
        );
    }

    /// The notices stand in the corner under the column, as wide as it is laid out (a status
    /// board's width where that is wider), clear of what stands at the window's top middle;
    /// while the menu is open, at the column's head, which it dims.
    #[test]
    fn the_notices_stand_under_the_column_and_at_its_head_over_the_menu() {
        let (mut app, _requests) = notices_app();
        let laid = |wide: f32| ComputedNode {
            size: Vec2::new(wide, 1600.0),
            inverse_scale_factor: 0.5,
            ..default()
        };
        let column = app.world_mut().spawn((SideColumn, laid(600.0))).id();
        let place = |app: &mut App| {
            let world = app.world_mut();
            let node = world
                .query_filtered::<&Node, With<Notices>>()
                .single(world)
                .unwrap();
            (node.top, node.bottom, node.right, node.width)
        };
        app.update();
        assert_eq!(
            place(&mut app),
            (Val::Auto, px(16), px(side::RIGHT), px(side::WIDTH)),
            "under the column, at the window's bottom"
        );
        *app.world_mut().get_mut::<ComputedNode>(column).unwrap() = laid(696.0);
        app.update();
        assert_eq!(
            place(&mut app).3,
            px(348),
            "as wide as a status board that widens it"
        );
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Menu);
        app.update();
        assert_eq!(
            place(&mut app),
            (px(40), Val::Auto, px(side::RIGHT), px(348)),
            "the menu open: at the column's head"
        );
        app.world_mut().resource_mut::<EscapeMenu>().open = false;
        app.insert_resource(crate::status_board::Collapsed::put_away());
        app.update();
        assert_eq!(
            place(&mut app).0,
            px(40),
            "the column put away: its corner is the bar of actions'"
        );
    }

    /// What stands along the window's bottom keeps left of the column, so it never reaches the
    /// notices under it: the panel of actions and the plaque over it (`action_panel::strip`,
    /// which the plaque keeps to), beside a status board in a window 720 and 1080 pixels tall,
    /// with the game's panel or while it stands aside, and with no status board.
    #[test]
    fn the_panel_of_actions_and_its_plaque_keep_clear_of_the_notices() {
        for wide in [side::WIDTH, 348.0] {
            let column = ComputedNode {
                size: Vec2::new(wide, 600.0),
                inverse_scale_factor: 1.0,
                ..default()
            };
            // The notices' left edge, from the window's right.
            let notices = side::RIGHT + side::width(Some(&column));
            let board = crate::camera::Room {
                left: 0.0,
                right: crate::status_board::COLUMN_RIGHT + wide,
            };
            for (aside, room) in [(false, board), (true, board), (false, default())] {
                let (_, right) =
                    crate::action_panel::strip(aside, side::clear_of(Some(&column), 0.0), room);
                assert!(
                    right > notices,
                    "the strip ends {right} from the right, the notices begin {notices} from it"
                );
            }
        }
    }

    #[test]
    fn the_same_list_read_again_changes_nothing() {
        let mut friends = Friends::default();
        let list = FriendsList {
            friends: vec![friend("bo", false)],
            ..Default::default()
        };
        assert!(friends.read(Ok(list.clone())));
        assert!(
            !friends.read(Ok(list)),
            "so the panel is not drawn again every ten seconds for nothing"
        );
        assert!(
            friends.read(Ok(FriendsList {
                friends: vec![friend("bo", true)],
                ..Default::default()
            })),
            "bo came online"
        );
    }
}
