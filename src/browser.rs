//! The main screen: which server, whether it is there, and what it has, laid out as the web
//! page's home is: tabs (*Games* and *Global Chat* are built, `global_chat.rs`; *Puzzles*,
//! *Ratings* and *Tournaments* are only shown), and in *Games* a choice between *New* (a card for
//! each game to start, with its picture, name, marks and how many play it; picking one opens
//! its setup) and *Active* (the games being played or waiting for players).
//!
//! It is a panel over the table, shown while no game is open, and rebuilt whenever what it
//! shows changes. In a headset it is laid out to be pressed from further off (`browser/large.rs`).

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, ScrollArea, observe};

use std::collections::HashMap;

use crate::appearance::Appearances;
use crate::families::{Badge, Family, families, plain_name};
use crate::fonts::UiFonts;
use crate::friends::{FriendAction, Friends};
use crate::net::api::{GameDef, Gesture, OpenGame, OwnGame};
use crate::net::session::Problem;
use crate::net::tls::Fingerprint;
use crate::net::{
    Connection, GameList, GameQuery, LobbyCall, Net, Request, Resign, ServerStatus, Target,
    TimeControl, WatchStatus, find_games, lobby, reconnect, resign, stop_watching, watch,
};
use crate::new_game::{self, Around, Fill, Form, NewGame, SetupAct};
use crate::play;
use crate::sign_in::{self, Signing};
use crate::table::Said;
use crate::test_room::{RoomAct, TestRoom};
use crate::vr_panels::InHeadset;

mod large;

pub struct BrowserPlugin {
    /// A game to open the new game form for, once connected (`--new-game`).
    pub new_game: Option<String>,
}

impl Plugin for BrowserPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(new_game::NewGamePlugin)
            .insert_resource(NewGameOnStart(self.new_game.clone()))
            .init_resource::<ChosenMembers>()
            .init_resource::<MainScreen>()
            .init_resource::<CardPictures>()
            .init_resource::<InHeadset>()
            .add_systems(Startup, spawn_panel)
            .add_systems(
                Update,
                (
                    fit_panel.run_if(resource_changed::<InHeadset>),
                    load_card_pictures.run_if(
                        resource_changed::<ServerStatus>
                            .or_eager(resource_changed::<ChosenMembers>),
                    ),
                    new_game_on_start.run_if(resource_changed::<ServerStatus>),
                    rebuild_status.run_if(
                        resource_changed::<ServerStatus>
                            .or_eager(resource_changed::<Signing>)
                            .or_eager(resource_changed::<InHeadset>),
                    ),
                    rebuild_list.run_if(
                        resource_changed::<ServerStatus>
                            .or_eager(resource_changed::<GameList>)
                            .or_eager(resource_changed::<NewGame>)
                            .or_eager(resource_changed::<ChosenMembers>)
                            .or_eager(resource_changed::<Signing>)
                            .or_eager(resource_changed::<Friends>)
                            .or_eager(resource_changed::<MainScreen>)
                            .or_eager(resource_changed::<CardPictures>)
                            .or_eager(resource_changed::<InHeadset>)
                            .or_eager(crate::test_room::lists_changed),
                    ),
                    show_while_not_watching.run_if(resource_changed::<WatchStatus>),
                    update_countdown,
                    color_buttons,
                    color_cards,
                )
                    .chain(),
            );
    }
}

pub(crate) mod colors {
    use bevy::prelude::Color;

    pub const PANEL: Color = Color::srgba(0.07, 0.08, 0.10, 0.90);
    pub const CARD: Color = Color::srgba(1.0, 1.0, 1.0, 0.05);
    pub const TEXT: Color = Color::srgb(0.93, 0.93, 0.92);
    pub const MUTED: Color = Color::srgb(0.63, 0.65, 0.68);
    pub const GOOD: Color = Color::srgb(0.55, 0.82, 0.58);
    pub const WARN: Color = Color::srgb(0.96, 0.74, 0.38);
    pub const BAD: Color = Color::srgb(0.90, 0.38, 0.33);
    pub const BUTTON: Color = Color::srgb(0.22, 0.32, 0.48);
    pub const BUTTON_HOVER: Color = Color::srgb(0.28, 0.40, 0.60);
    /// A choice that is made, among others that could be.
    pub const CHOSEN: Color = Color::srgb(0.27, 0.52, 0.42);
    pub const CHOSEN_HOVER: Color = Color::srgb(0.33, 0.60, 0.49);
    /// A field to type in, its edge, its edge under the pointer, and its edge while it has the
    /// keyboard.
    pub const FIELD: Color = Color::srgba(0.0, 0.0, 0.0, 0.35);
    pub const FIELD_EDGE: Color = Color::srgb(0.30, 0.33, 0.38);
    pub const FIELD_HOVER: Color = Color::srgb(0.52, 0.56, 0.62);
    pub const FIELD_FOCUS: Color = Color::srgb(0.45, 0.62, 0.90);
    /// What is selected in a field that has the keyboard (the cursor is the text's color).
    pub const SELECTION: Color = Color::srgb(0.20, 0.32, 0.52);
    /// The main screen's lines and edges, its chosen tab, and what is not built yet, as the web
    /// page's dark theme has them.
    pub const BORDER: Color = Color::srgb(0.23, 0.23, 0.26);
    pub const BORDER_HOVER: Color = Color::srgb(0.46, 0.45, 0.42);
    pub const ACCENT_SOFT: Color = Color::srgb(0.12, 0.23, 0.20);
    pub const DISABLED: Color = Color::srgb(0.40, 0.40, 0.42);
    /// Where a game has no picture. Opaque: the interface is blended in linear light, where a
    /// faint white over the dark panels shows far lighter than it would on the web page.
    pub const BLANK: Color = Color::srgb(0.15, 0.16, 0.18);
    /// The marks on a game's card: a prototype, and a beta.
    pub const PROTOTYPE: Color = Color::srgb(0.48, 0.65, 1.0);
    pub const BETA: Color = Color::srgb(0.88, 0.66, 0.29);
    pub const TUTORIAL: Color = Color::srgba(0.48, 0.65, 1.0, 0.18);
}

/// Where the main screen is: which of the *Games* tab's lists shows, and the game whose setup
/// is open in *New*, by its family's id.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub(crate) struct MainScreen {
    pub tab: Tab,
    pub games: GamesView,
    pub family: Option<String>,
    /// Which page of the list shows, where it is shown in pages (`browser/large.rs`).
    pub page: usize,
}

/// The main screen's tabs that are built.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Games,
    GlobalChat,
}

/// The *Games* tab's lists.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GamesView {
    /// The games to start.
    #[default]
    New,
    /// The games being played or waiting for players.
    Active,
    /// The games with a test room, and the positions kept (`test_room.rs`): there only where the
    /// server lays positions.
    TestRoom,
}

/// The main screen's tabs, as the web page's. Those with a [`Tab`] are built.
const TABS: [(&str, Option<Tab>); 5] = [
    ("Games", Some(Tab::Games)),
    ("Puzzles", None),
    ("Ratings", None),
    ("Tournaments", None),
    ("Global Chat", Some(Tab::GlobalChat)),
];

/// The pictures on the games' cards, by game id: the file a game's look names (`[card.pictures]`; made ahead of
/// time, `card_pictures.rs`), read once its card shows it, and those of the looks a server offers, as they are
/// fetched (`downloads`).
#[derive(Resource, Debug, Default)]
pub(crate) struct CardPictures(HashMap<String, Handle<Image>>);

impl CardPictures {
    /// A game's picture, unless it has one already.
    pub(crate) fn insert(&mut self, game: String, picture: Handle<Image>) {
        self.0.entry(game).or_insert(picture);
    }

    /// Whether every picture the cards show has been read, or cannot be.
    pub(crate) fn are_here(&self, server: &AssetServer) -> bool {
        (self.0.values()).all(|p| server.is_loaded(p) || server.load_state(p).is_failed())
    }

    /// A game's picture; for a game made with setup options that has none, that of the game it was made from
    /// (`appearance::said_of`).
    pub(crate) fn of(&self, game: &str) -> Option<&Handle<Image>> {
        crate::appearance::said_of(game, |id| self.0.get(id))
    }

    /// The picture on a family's card: its chosen member's, else that of the first that has one.
    fn for_family(&self, family: &Family, chosen: &str) -> Option<Handle<Image>> {
        shown_first(family, chosen)
            .find_map(|game| self.of(game))
            .cloned()
    }
}

/// The members of a family in the order their pictures are looked for: the chosen one, the default one, any other.
fn shown_first<'a>(family: &'a Family, chosen: &'a str) -> impl Iterator<Item = &'a str> {
    let others = family.members.iter().map(|m| m.def.id.as_str());
    [chosen, family.member(None).def.id.as_str()]
        .into_iter()
        .chain(others)
}

/// Reads the picture of each card the list shows, as the list comes and as another member is chosen: a family may
/// have fifty, which nobody has asked to see.
fn load_card_pictures(
    status: Res<ServerStatus>,
    chosen: Res<ChosenMembers>,
    appearances: Option<Res<Appearances>>,
    server: Option<Res<AssetServer>>,
    mut pictures: ResMut<CardPictures>,
) {
    let (Connection::Ready(snap), Some(looks), Some(server)) =
        (&status.connection, appearances, server)
    else {
        return;
    };
    for family in families(&snap.defs) {
        let shown = family.member(chosen.of(&family.id)).def;
        let of_a_look = shown_first(&family, &shown.id)
            .take_while(|game| pictures.of(game).is_none())
            .find_map(|game| Some((game.to_string(), looks.card_picture(game)?)));
        if let Some((game, file)) = of_a_look {
            let picture = server.load(crate::assets::path(file));
            pictures.insert(game, picture);
        }
    }
}

/// The member of each family chosen on the list (a size, a layout), by the family's id. A family
/// not in it shows its default.
#[derive(Resource, Debug, Default)]
pub(crate) struct ChosenMembers(HashMap<String, String>);

impl ChosenMembers {
    /// The member chosen of the family with this id, if one was.
    pub(crate) fn of(&self, family: &str) -> Option<&str> {
        self.0.get(family).map(String::as_str)
    }

    #[cfg(test)]
    pub(crate) fn choose(&mut self, family: &str, member: &str) {
        self.0.insert(family.into(), member.into());
    }
}

/// The panel itself, hidden while a game is watched.
#[derive(Component)]
struct BrowserPanel;

/// The client's name at the panel's head.
#[derive(Component)]
struct Title;

/// What the panel's rebuilt parts hang from: the server's status, the tabs (and the *Games*
/// tab's choice of list) above the list, and the list.
#[derive(Component)]
struct StatusArea;

#[derive(Component)]
struct HeadArea;

#[derive(Component)]
struct ListArea;

/// The label of the *Global Chat* tab, which says how many lines are unread.
#[derive(Component)]
pub(crate) struct ChatTabLabel;

/// The "trying again in N s" line.
#[derive(Component)]
struct Countdown;

/// What a button does, on this panel and the game's.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) enum Action {
    Retry,
    Trust(Fingerprint),
    /// Watch two of the server's bots play this game.
    WatchBots(String),
    /// Watch a game being played.
    Watch(String),
    /// Show once more what the others played since the player's last turn, or stop it.
    ShowAgain,
    /// Play on without the look the server offers, which is still being fetched.
    SkipLook,
    /// Play this game against the server's bots.
    PlayBots(String),
    /// Start a game of this and wait for people to join it.
    Host(String),
    /// Take an open seat in the game in this room.
    Join(String),
    /// Before the watched game starts: change the table, or start it.
    Lobby(LobbyCall),
    /// Give up the game (asked twice: the first press asks whether the player is sure).
    Resign,
    /// Not resigning after all.
    KeepPlaying,
    /// Open the form that sets up a new game of this.
    NewGame {
        def_id: String,
        name: String,
        /// With a bot in every seat, to watch.
        watch: bool,
    },
    /// On the form: who plays a seat.
    SetSeat {
        seat: u32,
        fill: Fill,
    },
    /// On the form: how the game is timed.
    SetTime(TimeControl),
    /// On the form: whether the game waits for this client's start.
    SetLobby(bool),
    /// The form's other buttons.
    Setup(SetupAct),
    /// Make the game the form set up.
    StartGame,
    /// Close the form.
    CancelNewGame,
    /// On the list: which of a family's members (a size, a layout) its buttons are for.
    ChooseMember {
        family: String,
        def_id: String,
    },
    /// List only the games with a free seat (or every one again).
    FreeSeats(bool),
    /// List only the games this client has a seat in (or every one again).
    MyGames(bool),
    /// On the main screen: show the *Games* tab's new games or its active ones.
    ShowGames(GamesView),
    /// On the main screen: open the setup of the game of this family.
    OpenFamily(String),
    /// On the main screen: close the game's setup, back to every game.
    AllGames,
    /// On the main screen, where its lists are shown in pages: turn to this one.
    ShowPage(usize),
    /// The escape menu's (`escape_menu.rs` acts on it).
    Menu(crate::escape_menu::MenuAction),
    /// The game's chat (`chat.rs` acts on it).
    Chat(crate::chat::ChatAction),
    /// On the main screen: show this tab.
    ShowTab(Tab),
    /// The global chat's (`global_chat.rs` acts on it).
    GlobalChat(crate::global_chat::GlobalAction),
    /// A link's questions, and the offer to open links here (`link_open.rs` acts on it).
    Link(crate::link_open::Answer),
    /// The update's question and its progress (`update::panel` acts on it).
    Update(crate::update::panel::Answer),
    /// List only this game's family (or every game), named as `name`.
    FindGames {
        family: Option<String>,
        name: String,
    },
    /// A choice for the move being built that is not a click on the board.
    Choose(Gesture),
    /// Play the move shown.
    Submit,
    /// Take back the last gesture or selection of the move being built.
    Undo,
    /// Ask the server again what may be played.
    AskAgain,
    /// Stop watching and go back to the list.
    Back,
    /// Go to the login screen, to log in to an account (`login.rs` acts on it).
    OpenSignIn,
    /// Send the sign-in form's step.
    SubmitSignIn,
    /// On the login screen (`login.rs` acts on it).
    Login(crate::login::LoginAction),
    /// On the sign-in form: ask for a recovery code (or the app's code again).
    UseRecoveryCode(bool),
    /// End the account's session.
    SignOut,
    /// On the friends panel (`friends.rs` acts on it).
    Friends(FriendAction),
    /// The game's moves (`history.rs` acts on it).
    History(crate::history::HistoryAction),
    /// The game's voice chat (`voice_chat.rs` acts on it).
    Voice(crate::voice_chat::VoiceAction),
    /// The test room's, and the way into one (`test_room.rs` acts on it).
    Room(crate::test_room::RoomAct),
}

/// The panel in the window, at its left.
fn fit(node: &mut Node) {
    (node.left, node.top, node.bottom) = (px(16), px(16), px(16));
    // Clear of the column on the right and the friends' notices under it
    // (`friends.rs`), as of the panel that stood there before them.
    node.right = px(332);
    node.max_width = px(1000);
    node.padding = UiRect::all(px(16));
}

/// The panel, and not its title.
type Panel = (With<BrowserPanel>, Without<Title>);

/// Lays the panel out for the window, or for a headset's screen, with nothing seen through it there.
fn fit_panel(
    headset: Res<InHeadset>,
    mut panels: Query<(&mut Node, &mut BackgroundColor), Panel>,
    mut titles: Query<&mut Node, With<Title>>,
) {
    for (mut node, mut background) in &mut panels {
        if headset.0 {
            large::fit(&mut node);
            background.0 = colors::PANEL.with_alpha(1.0);
        } else {
            fit(&mut node);
            background.0 = colors::PANEL;
        }
    }
    for mut title in &mut titles {
        title.display = if headset.0 {
            Display::None
        } else {
            Display::Flex
        };
    }
}

fn spawn_panel(mut commands: Commands, fonts: Res<UiFonts>) {
    let mut node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        row_gap: px(12),
        border_radius: BorderRadius::all(px(10)),
        ..default()
    };
    fit(&mut node);
    commands.spawn((
        BrowserPanel,
        crate::login::MainOnly,
        node,
        BackgroundColor(colors::PANEL),
        children![
            (
                Title,
                Text::new("Bingle"),
                fonts.semibold(24.0),
                TextColor(colors::TEXT)
            ),
            (
                StatusArea,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                },
            ),
            (
                HeadArea,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    ..default()
                },
            ),
            (
                ListArea,
                ScrollArea,
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    // Lets it shrink below its content, so it scrolls instead of overflowing.
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    row_gap: px(8),
                    ..default()
                },
            ),
            // The global chat's tab, filled and shown by `global_chat.rs`: apart from the list,
            // which is rebuilt as the server's lists change, so that what is typed is not lost.
            (
                crate::global_chat::Area,
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    min_height: px(0),
                    row_gap: px(8),
                    ..default()
                },
            ),
        ],
    ));
}

fn rebuild_status(
    mut commands: Commands,
    status: Res<ServerStatus>,
    (signing, headset): (Res<Signing>, Res<InHeadset>),
    fonts: Res<UiFonts>,
    status_area: Single<Entity, With<StatusArea>>,
) {
    let f = &*fonts;
    commands
        .entity(*status_area)
        .despawn_related::<Children>()
        .with_children(|area| {
            let ready = matches!(status.connection, Connection::Ready(_));
            // In a headset the room is for the games: which server it is is said only if it is not there.
            if !(headset.0 && ready) {
                area.spawn(line(f.semibold(16.0), colors::TEXT, &status.server));
            }
            match &status.connection {
                Connection::Connecting => {
                    area.spawn(line(f.regular(14.0), colors::MUTED, "Connecting…"));
                }
                Connection::Ready(snap) => {
                    if !headset.0 {
                        area.spawn(line(
                            f.regular(14.0),
                            colors::GOOD,
                            &format!(
                                "Connected: Bingle {} (API {})",
                                snap.version, snap.api_version
                            ),
                        ));
                    }
                    let size = if headset.0 {
                        large::STATUS
                    } else {
                        Size::SMALL
                    };
                    let account = snap.account.as_ref();
                    sign_in::status(area, f, account, snap.session_ended, &signing, size);
                }
                Connection::Failed(problem) => {
                    problem_block(area, f, problem);
                    if *problem == Problem::NeedsAccount && signing.form.is_none() {
                        area.spawn(buttons()).with_children(|row| {
                            row.spawn(button(f, "Sign in", Action::OpenSignIn));
                        });
                    }
                }
            }
            for notice in &status.notices {
                area.spawn(line(f.regular(13.0), colors::WARN, notice));
            }
        });
}

#[expect(
    clippy::too_many_arguments,
    reason = "the list area is drawn from everything that can stand in it"
)]
fn rebuild_list(
    mut commands: Commands,
    status: Res<ServerStatus>,
    list: Res<GameList>,
    new_game: Res<NewGame>,
    screen: (Res<MainScreen>, Res<ChosenMembers>, Res<CardPictures>),
    (friends, global): (Res<Friends>, Res<crate::global_chat::GlobalChat>),
    (room, headset): (Res<TestRoom>, Res<InHeadset>),
    fonts: Res<UiFonts>,
    appearances: Res<Appearances>,
    head_area: Single<Entity, With<HeadArea>>,
    list_area: Single<(Entity, &mut ScrollPosition, &mut Node), With<ListArea>>,
) {
    let (screen, chosen, pictures) = screen;
    let (area_id, mut scroll, mut area_node) = list_area.into_inner();
    // The chat tab has an area of its own; this list stands down for it.
    let chat_tab = screen.tab == Tab::GlobalChat && new_game.form.is_none() && !headset.0;
    let display = if chat_tab {
        Display::None
    } else {
        Display::Flex
    };
    if area_node.display != display {
        area_node.display = display;
    }
    // A list read again keeps its place; a new connection starts at the top.
    if !matches!(status.connection, Connection::Ready(_)) {
        scroll.0 = Vec2::ZERO;
    }
    let f = &*fonts;
    // A page that is the window's too, on a headset's screen.
    let page = &if headset.0 {
        f.larger(large::PAGE)
    } else {
        f.clone()
    };
    // The tabs, over the lists only: a form stands alone.
    let tabs = matches!(status.connection, Connection::Ready(_)) && new_game.form.is_none();
    commands
        .entity(*head_area)
        .despawn_related::<Children>()
        .with_children(|head| {
            if tabs && headset.0 {
                let of = large::Head {
                    screen: &screen,
                    active: list.games.len(),
                    arranges: !arranged(&status).is_empty(),
                    own: &list.own,
                };
                large::head(head, f, &of);
            } else if tabs {
                tab_bar(head, f, screen.tab, &global.tab_label());
                if screen.tab == Tab::Games {
                    let arranges = !arranged(&status).is_empty();
                    games_toggle(head, f, screen.games, list.games.len(), arranges);
                }
            }
        });
    commands
        .entity(area_id)
        .despawn_related::<Children>()
        .with_children(|area| match &status.connection {
            Connection::Ready(_) if chat_tab => {}
            Connection::Ready(snap) => match &new_game.form {
                Some(form) => {
                    // A seat can be kept for a friend only by an account that has them.
                    let handles: Vec<String> = match (&snap.account, &friends.list) {
                        (Some(_), Some(list)) => {
                            list.friends.iter().map(|x| x.handle.clone()).collect()
                        }
                        _ => vec![],
                    };
                    // A layout is chosen among those of the game that this client lists.
                    let families = families(&snap.defs);
                    let layouts: Vec<_> = families
                        .iter()
                        .find(|x| x.id == form.family)
                        .into_iter()
                        .flat_map(|x| &x.members)
                        .map(|m| (m.def.id.clone(), m.def.name.clone(), m.label.clone()))
                        .collect();
                    let around = Around {
                        friends: &handles,
                        account: snap.account.is_some(),
                        layouts: &layouts,
                        appearances: &appearances,
                        ends_first: headset.0,
                    };
                    new_game::draw(area, page, form, &around)
                }
                None => match screen.games {
                    GamesView::Active if headset.0 => {
                        large::games(area, f, &list, &appearances, screen.page);
                    }
                    GamesView::Active => games_being_played(area, f, &list, &appearances),
                    GamesView::TestRoom => {
                        crate::test_room::panel::entry(area, page, &arranged(&status), &room);
                    }
                    GamesView::New => {
                        let families = families(&snap.defs);
                        match screen
                            .family
                            .as_ref()
                            .and_then(|id| families.iter().find(|x| x.id == *id))
                        {
                            Some(family) if headset.0 => {
                                large::setup(area, f, family, &chosen, &pictures);
                            }
                            None if headset.0 => {
                                large::gallery(area, f, &families, &chosen, &pictures, screen.page);
                            }
                            Some(family) => setup(area, f, family, &chosen, &pictures),
                            None => gallery(area, f, &families, &chosen, &pictures),
                        }
                    }
                },
            },
            _ => {
                area.spawn(line(
                    f.regular(14.0),
                    colors::MUTED,
                    "The server's games appear here once it is connected.",
                ));
            }
        });
}

/// The main screen's tabs, the web page's: those built can be chosen; the others are shown
/// greyed, for what is to come. `chat` is the *Global Chat* tab's label.
fn tab_bar(head: &mut ChildSpawnerCommands, f: &UiFonts, shown: Tab, chat: &str) {
    head.spawn((
        Node {
            column_gap: px(4),
            border: UiRect::bottom(px(1)),
            ..default()
        },
        BorderColor::all(colors::BORDER),
    ))
    .with_children(|bar| {
        for (name, tab) in TABS {
            let built = tab.is_some();
            let chosen = tab == Some(shown);
            let (background, edge, color) = match (chosen, built) {
                (true, _) => (colors::ACCENT_SOFT, colors::BORDER, colors::TEXT),
                (false, true) => (Color::NONE, Color::NONE, colors::MUTED),
                (false, false) => (Color::NONE, Color::NONE, colors::DISABLED),
            };
            let label = if tab == Some(Tab::GlobalChat) {
                chat
            } else {
                name
            };
            let mut node = bar.spawn((
                Node {
                    padding: UiRect::axes(px(18), px(8)),
                    border: UiRect {
                        left: px(1),
                        right: px(1),
                        top: px(1),
                        bottom: px(0),
                    },
                    border_radius: BorderRadius::top(px(8)),
                    ..default()
                },
                BackgroundColor(background),
                BorderColor::all(edge),
            ));
            node.with_children(|n| {
                let mut text = n.spawn((
                    Text::new(label),
                    f.semibold(15.0),
                    TextColor(color),
                    Pickable::IGNORE,
                ));
                if tab == Some(Tab::GlobalChat) {
                    text.insert(ChatTabLabel);
                }
            });
            if let Some(tab) = tab {
                node.insert((Button, Action::ShowTab(tab), observe(on_activate)));
            }
        }
    });
}

/// The *Games* tab's choice between its two lists.
fn games_toggle(
    head: &mut ChildSpawnerCommands,
    f: &UiFonts,
    view: GamesView,
    active: usize,
    arranges: bool,
) {
    head.spawn(Node {
        column_gap: px(2),
        ..default()
    })
    .with_children(|row| {
        row.spawn(chip(
            f,
            "New",
            Action::ShowGames(GamesView::New),
            view == GamesView::New,
        ));
        row.spawn(chip(
            f,
            &format!("Active ({active})"),
            Action::ShowGames(GamesView::Active),
            view == GamesView::Active,
        ));
        if arranges {
            row.spawn(chip(
                f,
                "Test Room",
                Action::ShowGames(GamesView::TestRoom),
                view == GamesView::TestRoom,
            ));
        }
    });
}

/// A card on the list of games to start.
#[derive(Component)]
struct GameCard;

/// A card for each game to start, as the web page's gallery: its picture, its name, and its
/// marks and how many play it.
fn gallery(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    families: &[Family],
    chosen: &ChosenMembers,
    pictures: &CardPictures,
) {
    area.spawn(line(
        f.regular(13.0),
        colors::MUTED,
        "Pick a game to set up a match.",
    ));
    area.spawn(Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(10),
        row_gap: px(10),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|grid| {
        for family in families {
            let def = family
                .member(chosen.0.get(&family.id).map(String::as_str))
                .def;
            grid.spawn((
                GameCard,
                Button,
                Action::OpenFamily(family.id.clone()),
                Hovered::default(),
                Node {
                    width: px(156),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(colors::CARD),
                BorderColor::all(colors::BORDER),
                observe(on_activate),
            ))
            .with_children(|card| {
                picture(card, pictures.for_family(family, &def.id), 136.0);
                card.spawn((
                    Text::new(family.title.as_str()),
                    f.semibold(15.0),
                    TextColor(colors::TEXT),
                    Pickable::IGNORE,
                ));
                card.spawn(card_meta(f, family));
            });
        }
    });
}

/// A game's picture, or a blank square where it has none.
fn picture(parent: &mut ChildSpawnerCommands, image: Option<Handle<Image>>, size: f32) {
    let mut square = parent.spawn((
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        Pickable::IGNORE,
    ));
    match image {
        Some(image) => square.insert(ImageNode::new(image)),
        None => square.insert(BackgroundColor(colors::BLANK)),
    };
}

/// The line under a game's name: its marks, and how many play it.
fn card_meta(f: &UiFonts, family: &Family) -> impl Bundle + use<> {
    let badges: Vec<Badge> = family.badges();
    let players = family.players();
    (
        Node {
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(6),
            row_gap: px(4),
            ..default()
        },
        Pickable::IGNORE,
        Children::spawn((
            SpawnIter(
                badges
                    .into_iter()
                    .map(|b| badge(f, b))
                    .collect::<Vec<_>>()
                    .into_iter(),
            ),
            Spawn((
                Text::new(players),
                f.regular(12.0),
                TextColor(colors::MUTED),
                Pickable::IGNORE,
            )),
        )),
    )
}

/// A mark on a card, as the web page draws it: a rounded tag, a prototype's blue and a beta's
/// amber.
fn badge(f: &UiFonts, badge: Badge) -> impl Bundle + use<> {
    let (color, edge, background) = match badge {
        Badge::Prototype => (colors::PROTOTYPE, colors::PROTOTYPE, Color::NONE),
        Badge::Beta => (colors::BETA, colors::BETA, Color::NONE),
        Badge::Tutorial => (colors::TEXT, colors::BORDER, colors::TUTORIAL),
    };
    (
        Node {
            padding: UiRect::axes(px(7), px(1)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(999)),
            ..default()
        },
        BackgroundColor(background),
        BorderColor::all(edge),
        Pickable::IGNORE,
        children![(
            Text::new(badge.label()),
            f.semibold(10.0),
            TextColor(color),
            Pickable::IGNORE,
        )],
    )
}

/// A game picked from the cards: its picture and description, a choice of its members when it
/// has several, and what can be done with the one chosen.
fn setup(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    family: &Family,
    chosen: &ChosenMembers,
    pictures: &CardPictures,
) {
    let def = family
        .member(chosen.0.get(&family.id).map(String::as_str))
        .def;
    area.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(12),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        row.spawn(button(f, "← All games", Action::AllGames));
        row.spawn(line(f.semibold(22.0), colors::TEXT, &family.title));
    });
    area.spawn(Node {
        column_gap: px(16),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|row| {
        picture(row, pictures.for_family(family, &def.id), 220.0);
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            flex_shrink: 1.0,
            min_width: px(0),
            row_gap: px(6),
            ..default()
        })
        .with_children(|side| {
            side.spawn(card_meta(f, family));
            side.spawn(line(
                f.semibold(15.0),
                colors::TEXT,
                &describe_def(&family.title, def),
            ));
            if family.members.len() > 1 {
                side.spawn(buttons()).with_children(|row| {
                    for member in &family.members {
                        row.spawn(chip(
                            f,
                            &member.label,
                            Action::ChooseMember {
                                family: family.id.clone(),
                                def_id: member.def.id.clone(),
                            },
                            member.def.id == def.id,
                        ));
                    }
                });
            }
            if !def.description.is_empty() {
                side.spawn(line(f.regular(14.0), colors::MUTED, &def.description));
            }
            setup_buttons(side, f, family, def);
        });
    });
}

/// What can be done with a game: play it (alone, or against bots), set up a new game, watch
/// two bots, or find the games of it being played.
fn setup_buttons(side: &mut ChildSpawnerCommands, f: &UiFonts, family: &Family, def: &GameDef) {
    side.spawn(buttons()).with_children(|row| {
        for (label, action) in setup_actions(family, def) {
            row.spawn(button(f, label, action));
        }
    });
}

/// The setup's buttons for a game, in order. A game of one seat (a patience) is played at
/// once: made with this client in its seat, it starts, with nobody else to wait for.
/// The games with a test room: a family's first that has one, and what it is called.
fn arranged(status: &ServerStatus) -> Vec<(String, String)> {
    let Connection::Ready(snap) = &status.connection else {
        return Vec::new();
    };
    families(&snap.defs)
        .iter()
        .filter_map(|family| {
            let member = family.members.iter().find(|m| m.def.arranges)?;
            Some((member.def.id.clone(), family.title.clone()))
        })
        .collect()
}

fn setup_actions(family: &Family, def: &GameDef) -> Vec<(&'static str, Action)> {
    let mut out = Vec::new();
    if def.seats_required <= 1 {
        out.push(("Play", Action::Host(def.id.clone())));
    } else {
        let play = if def.seats_required == 2 {
            "Play a bot"
        } else {
            "Play bots"
        };
        out.push((play, Action::PlayBots(def.id.clone())));
        out.push((
            "New game…",
            Action::NewGame {
                def_id: def.id.clone(),
                name: def.name.clone(),
                watch: false,
            },
        ));
        if def.seats_required == 2 {
            out.push(("Watch two bots", Action::WatchBots(def.id.clone())));
        } else {
            out.push((
                "Watch bots…",
                Action::NewGame {
                    def_id: def.id.clone(),
                    name: def.name.clone(),
                    watch: true,
                },
            ));
        }
    }
    if def.arranges {
        out.push((
            "Test room…",
            Action::Room(RoomAct::SetUp {
                def_id: def.id.clone(),
                name: def.name.clone(),
            }),
        ));
    }
    out.push((
        "Find games",
        Action::FindGames {
            family: Some(family.id.clone()),
            name: family.title.clone(),
        },
    ));
    out
}

fn problem_block(area: &mut ChildSpawnerCommands, f: &UiFonts, problem: &Problem) {
    area.spawn(line(f.regular(14.0), colors::WARN, &problem.message()));
    match problem {
        Problem::Untrusted { fingerprint, .. } => {
            area.spawn(line(
                f.regular(14.0),
                colors::TEXT,
                "Its SHA-256 fingerprint is:",
            ));
            area.spawn(line(
                f.semibold(13.0),
                colors::TEXT,
                &fingerprint.two_lines(),
            ));
            area.spawn(line(
                f.regular(13.0),
                colors::MUTED,
                "A Bingle server that made its own certificate prints its fingerprint when it \
                 starts. If it is the same as this one, you can trust this certificate for this \
                 server; only this exact certificate will be trusted.",
            ));
            area.spawn(buttons()).with_children(|row| {
                row.spawn(button(
                    f,
                    "Trust this certificate",
                    Action::Trust(*fingerprint),
                ));
                row.spawn(button(f, "Try again", Action::Retry));
            });
        }
        _ => {
            if problem.worth_retrying() {
                area.spawn((Countdown, line(f.regular(13.0), colors::MUTED, "")));
            }
            area.spawn(buttons()).with_children(|row| {
                row.spawn(button(f, "Try again", Action::Retry));
            });
        }
    }
}

/// What the *Active* list may be narrowed by: a button's label, what it does, and whether it is on.
fn filters(list: &GameList) -> Vec<(&'static str, Action, bool)> {
    let (label, open_seats) = if list.query.open_seats {
        ("Show full games too", false)
    } else {
        ("Only with a free seat", true)
    };
    let mut out = vec![
        ("My Games", Action::MyGames(!list.mine), list.mine),
        (label, Action::FreeSeats(open_seats), false),
    ];
    if list.query.family.is_some() {
        let every = Action::FindGames {
            family: None,
            name: String::new(),
        };
        out.push(("Every game", every, false));
    }
    out
}

/// The paint of a seat of a game listed. The list gives each seat taken its one color (`color`), not every
/// color it plays.
fn paints_of(game: &OpenGame, seat: u32, appearances: &Appearances) -> Vec<Color> {
    game.players
        .iter()
        .find(|p| p.seat == seat)
        .map(|p| appearances.seat_paint(&game.game_def_id, &p.color, seat))
        .into_iter()
        .collect()
}

fn games_being_played(
    area: &mut ChildSpawnerCommands,
    f: &UiFonts,
    list: &GameList,
    appearances: &Appearances,
) {
    area.spawn(buttons()).with_children(|row| {
        for (label, action, on) in filters(list) {
            row.spawn(chip(f, label, action, on));
        }
    });
    if let Some(problem) = &list.problem {
        area.spawn(line(f.regular(13.0), colors::WARN, &problem.message()));
    }
    let rows = rows(list);
    if rows.is_empty() {
        area.spawn(line(f.regular(14.0), colors::MUTED, "None right now."));
    }
    for row in rows {
        match row {
            Row::Listed { game, mine } => {
                let (title, detail) = describe_game(game);
                let dots = |seat: u32| paints_of(game, seat, appearances);
                area.spawn(card()).with_children(|card| {
                    card.spawn(line(f.semibold(15.0), colors::TEXT, &title));
                    card.spawn(said(f.regular(13.0), colors::MUTED, &detail, &dots, 10.0));
                    if let Some((label, action)) = game_button(game, mine) {
                        card.spawn(buttons()).with_children(|row| {
                            row.spawn(button(f, label, action));
                        });
                    }
                });
            }
            Row::OwnOnly(own) => {
                area.spawn(card()).with_children(|card| {
                    card.spawn(line(f.semibold(15.0), colors::TEXT, &own_title(own)));
                    card.spawn(buttons()).with_children(|row| {
                        row.spawn(button(f, "Resume", Action::Watch(own.room_code.clone())));
                    });
                });
            }
        }
    }
}

/// One game of the *Active* list.
#[derive(Debug, PartialEq)]
enum Row<'a> {
    /// A game the server lists, and whether this client has a seat in it.
    Listed { game: &'a OpenGame, mine: bool },
    /// A game this client has a seat in that the list leaves out: all that is known of it is
    /// what `/me/games` says.
    OwnOnly(&'a OwnGame),
}

/// The games to list: those the server lists, and with *My Games* only the ones this client has a
/// seat in, with its games the list leaves out after them. Those carry neither a game's family
/// nor its free seats, so they are listed only when neither of those filters is on.
fn rows(list: &GameList) -> Vec<Row<'_>> {
    let mine = |code: &str| list.own.iter().any(|g| g.room_code == code);
    let mut rows: Vec<Row> = list
        .games
        .iter()
        .map(|game| Row::Listed {
            game,
            mine: mine(&game.room_code),
        })
        .filter(|row| !list.mine || matches!(row, Row::Listed { mine: true, .. }))
        .collect();
    if list.mine && list.query == GameQuery::default() {
        rows.extend(
            list.own
                .iter()
                .filter(|own| !list.games.iter().any(|g| g.room_code == own.room_code))
                .map(Row::OwnOnly),
        );
    }
    rows
}

/// A game's button: *Resume* on a game this client has a seat in, started or not; otherwise
/// *Watch* a game being played, or *Join* one waiting with a seat free.
fn game_button(game: &OpenGame, mine: bool) -> Option<(&'static str, Action)> {
    let code = game.room_code.clone();
    if mine {
        Some(("Resume", Action::Watch(code)))
    } else if game.status == "active" {
        Some(("Watch", Action::Watch(code)))
    } else if game.status == "waiting" && game.open_seats > 0 {
        Some(("Join", Action::Join(code)))
    } else {
        None
    }
}

fn own_title(game: &OwnGame) -> String {
    format!("{}  ·  {}", plain_name(&game.name), game.room_code)
}

/// A game's title line, and under it the number of its seats and, in a game being played, the
/// seat to move by its color (with the seat's dot), or the seats still free in one waiting.
pub fn describe_game(game: &OpenGame) -> (String, Vec<Said>) {
    let title = format!("{}  ·  {}", plain_name(&game.name), game.room_code);
    let seats = format!(
        "{} {}",
        game.seats,
        if game.seats == 1 { "seat" } else { "seats" }
    );
    let mut detail = vec![Said::words(seats)];
    match game.status.as_str() {
        "waiting" if game.open_seats > 0 => {
            detail.push(Said::words(format!(" · {} free", game.open_seats)));
        }
        "waiting" => {}
        "active" => {
            if let Some(p) = game
                .impulse_seat
                .and_then(|s| game.players.iter().find(|p| p.seat == s))
            {
                detail.push(Said::words(" · "));
                detail.push(Said::Seat(p.seat));
                detail.push(Said::words(capitalized(&p.color)));
            }
        }
        other => detail.push(Said::words(format!(" · {other}"))),
    }
    (title, detail)
}

/// A color's name with its first letter capital: `black` as `Black`.
fn capitalized(color: &str) -> String {
    let mut chars = color.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A game's title line: its family's title, and how many play the member chosen.
fn describe_def(title: &str, def: &GameDef) -> String {
    let seats = match def.seats_required {
        1 => "1 player".to_string(),
        n => format!("{n} players"),
    };
    let mut out = format!("{title}  —  {seats}");
    if def.prototype {
        out.push_str("  (prototype)");
    }
    out
}

pub(crate) fn line(font: TextFont, color: Color, text: &str) -> impl Bundle {
    (Text::new(text), font, TextColor(color))
}

/// A line of words that names seats (`Said`), each seat's dots (`dots`, its paints) before its
/// name, `size` across. Words go as they are, but for their spaces at either end, which the gap
/// between the pieces stands for.
pub(crate) fn said(
    font: TextFont,
    color: Color,
    said: &[Said],
    dots: &dyn Fn(u32) -> Vec<Color>,
    size: f32,
) -> impl Bundle + use<> {
    let pieces: Vec<Piece> = said
        .iter()
        .filter_map(|s| match s {
            Said::Words(w) => {
                let w = w.trim();
                (!w.is_empty()).then(|| Piece::Words(w.to_string()))
            }
            Said::Seat(seat) => Some(Piece::Dots(dots(*seat))),
        })
        .collect();
    (
        Node {
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(4),
            row_gap: px(2),
            ..default()
        },
        Children::spawn(SpawnIter(pieces.into_iter().map(move |piece| {
            let (text, dots) = match piece {
                Piece::Words(w) => (Some((Text::new(w), font.clone(), TextColor(color))), vec![]),
                Piece::Dots(d) => (None, d),
            };
            (
                Node {
                    column_gap: px(2),
                    align_items: AlignItems::Center,
                    ..default()
                },
                Children::spawn((
                    SpawnIter(dots.into_iter().map(move |paint| seat_dot(paint, size))),
                    SpawnIter(text.into_iter()),
                )),
            )
        }))),
    )
}

enum Piece {
    Words(String),
    Dots(Vec<Color>),
}

/// A seat's dots, one for each color it plays (`Appearances::seat_paints`), side by side.
pub(crate) fn seat_dots(paints: Vec<Color>, size: f32) -> impl Bundle {
    (
        Node {
            column_gap: px(2),
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            ..default()
        },
        Children::spawn(SpawnIter(
            paints.into_iter().map(move |paint| seat_dot(paint, size)),
        )),
    )
}

/// A seat's dot, in its paint, ringed so that a dark one still shows on a dark panel.
pub(crate) fn seat_dot(paint: Color, size: f32) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(size / 2.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(paint),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.35)),
    )
}

fn card() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
            padding: UiRect::axes(px(10), px(8)),
            border_radius: BorderRadius::all(px(6)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(colors::CARD),
    )
}

pub(crate) fn buttons() -> impl Bundle {
    Node {
        column_gap: px(8),
        row_gap: px(6),
        flex_wrap: FlexWrap::Wrap,
        margin: UiRect::top(px(4)),
        ..default()
    }
}

/// What makes a button drawn elsewhere (a status board's) do its [`Action`] as the panels'
/// buttons do: the actions this module carries out are observed on each button.
pub(crate) fn acts() -> impl Bundle {
    observe(on_activate)
}

pub(crate) fn button(f: &UiFonts, label: &str, action: Action) -> impl Bundle {
    button_in(f, label, action, false, None)
}

/// A button that names a color, with its dot (`paint`) before the name.
pub(crate) fn dotted_button(f: &UiFonts, label: &str, action: Action, paint: Color) -> impl Bundle {
    button_in(f, label, action, false, Some(paint))
}

/// Whether a button is the choice made (see [`chip`]).
#[derive(Component)]
pub(crate) struct Chosen(pub(crate) bool);

/// How large a button is: its type, and the room at either side of that and over and under it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Size {
    pub text: f32,
    beside: f32,
    over: f32,
}

impl Size {
    /// In the window.
    pub const SMALL: Size = Size::new(14.0, 12.0, 6.0);

    pub const fn new(text: f32, beside: f32, over: f32) -> Self {
        Size { text, beside, over }
    }
}

fn button_in(
    f: &UiFonts,
    label: &str,
    action: Action,
    chosen: bool,
    dot: Option<Color>,
) -> impl Bundle {
    button_of(f, label, action, chosen, dot, Size::SMALL)
}

pub(crate) fn button_of(
    f: &UiFonts,
    label: &str,
    action: Action,
    chosen: bool,
    dot: Option<Color>,
    size: Size,
) -> impl Bundle + use<> {
    let color = if chosen {
        colors::CHOSEN
    } else {
        colors::BUTTON
    };
    (
        Button,
        action,
        Chosen(chosen),
        Hovered::default(),
        Node {
            padding: UiRect::axes(px(size.beside * f.times()), px(size.over * f.times())),
            border_radius: BorderRadius::all(px((size.over * f.times()).min(12.0))),
            column_gap: px(6),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(color),
        observe(on_activate),
        Children::spawn((
            SpawnIter(
                dot.into_iter()
                    .map(|paint| (seat_dot(paint, 12.0), Pickable::IGNORE)),
            ),
            Spawn((
                Text::new(label),
                f.semibold(size.text),
                TextColor(colors::TEXT),
                // Clicks land on the button, not its label.
                Pickable::IGNORE,
            )),
        )),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy observer takes what it touches as parameters: every panel's buttons land here"
)]
fn on_activate(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    mut status: ResMut<ServerStatus>,
    mut watching: ResMut<WatchStatus>,
    mut list: ResMut<GameList>,
    mut new_game: ResMut<NewGame>,
    mut chosen: ResMut<ChosenMembers>,
    mut signing: ResMut<Signing>,
    mut screen: ResMut<MainScreen>,
    mut list_scroll: Query<&mut ScrollPosition, With<ListArea>>,
    mut downloads: Option<ResMut<crate::downloads::Downloads>>,
    (mut again, mut paced): (
        Option<ResMut<crate::net::AgainRun>>,
        Option<ResMut<crate::net::Paced>>,
    ),
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    let mut to_top = || {
        for mut scroll in &mut list_scroll {
            scroll.0 = Vec2::ZERO;
        }
    };
    match action {
        Action::Retry => reconnect(&net, &mut status),
        Action::Trust(fingerprint) => {
            status.retry_in = None;
            status.connection = Connection::Connecting;
            net.send(Request::Trust(*fingerprint));
        }
        Action::WatchBots(game_def_id) => watch(
            &net,
            &mut watching,
            Target::Bots {
                game_def_id: game_def_id.clone(),
            },
        ),
        Action::Watch(room_code) => watch(&net, &mut watching, Target::Room(room_code.clone())),
        Action::PlayBots(game_def_id) => watch(
            &net,
            &mut watching,
            Target::AgainstBots {
                game_def_id: game_def_id.clone(),
            },
        ),
        Action::Host(game_def_id) => watch(
            &net,
            &mut watching,
            Target::Host {
                game_def_id: game_def_id.clone(),
            },
        ),
        Action::Join(room_code) => watch(&net, &mut watching, Target::Join(room_code.clone())),
        Action::ShowAgain => {
            if let Some(again) = again.as_deref_mut() {
                again.toggle(&net, &mut watching, paced.as_deref_mut());
            }
        }
        Action::Resign => match watching.resign {
            Resign::Confirming => resign(&net, &mut watching),
            _ => watching.resign = Resign::Confirming,
        },
        Action::KeepPlaying => watching.resign = Resign::No,
        Action::NewGame {
            def_id,
            name,
            watch,
        } => {
            signing.form = None;
            new_game.form = Some(Form::new(def_id, name, *watch));
            net.send(Request::Setup {
                game_def_id: def_id.clone(),
            });
            to_top();
        }
        Action::SetSeat { seat, fill } => {
            if let Some(form) = new_game.form.as_mut() {
                form.set(*seat, fill.clone());
            }
        }
        Action::SetTime(time) => {
            if let Some(form) = new_game.form.as_mut() {
                form.set_time(*time);
            }
        }
        Action::SetLobby(wait) => {
            if let Some(form) = new_game.form.as_mut() {
                form.lobby = *wait;
            }
        }
        Action::Setup(act) => {
            if let Some(request) = new_game.form.as_mut().and_then(|form| form.act(act)) {
                net.send(request);
            }
        }
        Action::Lobby(call) => lobby(&net, &mut watching, call.clone()),
        Action::StartGame => {
            if let Some(settings) = new_game.form.as_ref().and_then(Form::settings) {
                // The form stays until the game opens: if the server refuses it, it is there to
                // go back to.
                watch(&net, &mut watching, Target::Start(Box::new(settings)));
            }
        }
        Action::CancelNewGame => new_game.form = None,
        Action::ChooseMember { family, def_id } => {
            chosen.0.insert(family.clone(), def_id.clone());
        }
        Action::MyGames(on) => list.mine = *on,
        Action::FreeSeats(open_seats) => {
            let query = GameQuery {
                open_seats: *open_seats,
                ..list.query.clone()
            };
            let name = list.family_name.clone();
            find_games(&net, &mut list, query, name);
        }
        Action::FindGames { family, name } => {
            let query = GameQuery {
                family: family.clone(),
                ..list.query.clone()
            };
            find_games(&net, &mut list, query, name.clone());
            screen.games = GamesView::Active;
            screen.page = 0;
            to_top();
        }
        Action::ShowTab(tab) => {
            if screen.tab != *tab {
                screen.tab = *tab;
            }
        }
        Action::ShowGames(view) => {
            if screen.games != *view {
                screen.games = *view;
                screen.page = 0;
                to_top();
            }
        }
        Action::ShowPage(page) => screen.page = *page,
        Action::OpenFamily(family) => {
            screen.family = Some(family.clone());
            to_top();
        }
        Action::AllGames => {
            screen.family = None;
            to_top();
        }
        Action::Choose(g) => {
            play::gesture(&net, &mut watching, g);
        }
        Action::Submit => play::submit(&net, &mut watching),
        Action::Undo => play::back(&mut watching),
        Action::AskAgain => play::ask_again(&net, &mut watching),
        Action::OpenSignIn => new_game.form = None,
        Action::SubmitSignIn => sign_in::submit(&net, &mut signing),
        Action::UseRecoveryCode(recovery) => {
            if let Some(form) = signing.form.as_mut() {
                form.recovery = *recovery;
                form.code.clear();
                form.problem = None;
            }
        }
        Action::SignOut => net.send(Request::SignOut),
        Action::Friends(_)
        | Action::Voice(_)
        | Action::Chat(_)
        | Action::Room(_)
        | Action::History(_)
        | Action::GlobalChat(_)
        | Action::Menu(_)
        | Action::Login(_)
        | Action::Link(_)
        | Action::Update(_) => {}
        Action::SkipLook => {
            if let Some(downloads) = downloads.as_mut() {
                downloads.skip(&net, &mut watching);
            }
        }
        Action::Back => {
            stop_watching(&net, &mut watching);
            // The list is as old as the last connection: read it again.
            reconnect(&net, &mut status);
        }
    }
}

#[derive(Resource)]
struct NewGameOnStart(Option<String>);

fn new_game_on_start(
    mut pending: ResMut<NewGameOnStart>,
    status: Res<ServerStatus>,
    net: Res<Net>,
    mut new_game: ResMut<NewGame>,
) {
    let Connection::Ready(snap) = &status.connection else {
        return;
    };
    let Some(def_id) = pending.0.take() else {
        return;
    };
    let name = snap
        .defs
        .iter()
        .find(|d| d.id == def_id)
        .map_or_else(|| def_id.clone(), |d| d.name.clone());
    new_game.form = Some(Form::new(&def_id, &name, false));
    net.send(Request::Setup {
        game_def_id: def_id,
    });
}

fn show_while_not_watching(
    watching: Res<WatchStatus>,
    mut panel: Single<&mut Node, With<BrowserPanel>>,
) {
    let display = if watching.is_watching() {
        Display::None
    } else {
        Display::Flex
    };
    if panel.display != display {
        panel.display = display;
    }
}

type HoverChanged = (With<Action>, Changed<Hovered>);

fn color_buttons(mut buttons: Query<(&Hovered, &mut BackgroundColor, &Chosen), HoverChanged>) {
    for (hovered, mut bg, chosen) in &mut buttons {
        bg.0 = match (chosen.0, hovered.0) {
            (true, true) => colors::CHOSEN_HOVER,
            (true, false) => colors::CHOSEN,
            (false, true) => colors::BUTTON_HOVER,
            (false, false) => colors::BUTTON,
        };
    }
}

type CardHoverChanged = (With<GameCard>, Changed<Hovered>);

/// A card's edge lightens under the pointer, as on the web page.
fn color_cards(mut cards: Query<(&Hovered, &mut BorderColor), CardHoverChanged>) {
    for (hovered, mut edge) in &mut cards {
        *edge = BorderColor::all(if hovered.0 {
            colors::BORDER_HOVER
        } else {
            colors::BORDER
        });
    }
}

/// A button for one choice among several, colored when it is the one made.
pub(crate) fn chip(f: &UiFonts, label: &str, action: Action, chosen: bool) -> impl Bundle {
    button_in(f, label, action, chosen, None)
}

/// A [`chip`] with a color's dot before its name, where it has one.
pub(crate) fn dotted_chip(
    f: &UiFonts,
    label: &str,
    action: Action,
    chosen: bool,
    dot: Option<Color>,
) -> impl Bundle {
    button_in(f, label, action, chosen, dot)
}

fn update_countdown(status: Res<ServerStatus>, mut lines: Query<&mut Text, With<Countdown>>) {
    let text = match &status.retry_in {
        Some(timer) => format!(
            "Trying again in {} s.",
            timer.remaining().as_secs_f32().ceil() as u32
        ),
        None => String::new(),
    };
    for mut line in &mut lines {
        if line.0 != text {
            line.0 = text.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::Player;
    use crate::table::words;

    fn app_with(connection: Connection) -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<GameList>()
            .init_resource::<NewGame>()
            .init_resource::<ChosenMembers>()
            .init_resource::<MainScreen>()
            .init_resource::<Signing>()
            .init_resource::<crate::call::DirectCalling>()
            .insert_resource(ServerStatus {
                server: "https://box:8443".into(),
                connection,
                notices: vec![],
                retry_in: None,
            });
        (app, requests)
    }

    #[test]
    fn the_panel_fills_a_headsets_screen_and_is_put_back_in_the_window() {
        let mut app = App::new();
        app.init_resource::<InHeadset>()
            .insert_resource(UiFonts::for_test())
            .add_systems(Startup, spawn_panel)
            .add_systems(Update, fit_panel.run_if(resource_changed::<InHeadset>));
        let look = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let mut panels =
                world.query_filtered::<(&Node, &BackgroundColor), With<BrowserPanel>>();
            let (node, background) = panels.single(world).unwrap();
            let (right, alpha) = (node.right, background.0.alpha());
            let mut titles = world.query_filtered::<&Node, With<Title>>();
            (right, alpha, titles.single(world).unwrap().display)
        };
        let window = look(&mut app);
        assert_eq!((window.0, window.2), (px(332), Display::Flex));
        app.world_mut().resource_mut::<InHeadset>().0 = true;
        assert_eq!(look(&mut app), (px(0), 1.0, Display::None));
        app.world_mut().resource_mut::<InHeadset>().0 = false;
        assert_eq!(look(&mut app), window);
    }

    #[test]
    fn a_game_of_one_seat_is_played_at_once_and_one_of_more_against_bots_or_set_up() {
        let def = |id: &str, seats: u32| GameDef {
            id: id.into(),
            name: id.into(),
            seats_required: seats,
            family: None,
            description: String::new(),
            prototype: false,
            version: "1.0.0".into(),
            tutorials: 0,
            private: false,
            clients: Vec::new(),
            withdrawn: false,
            arranges: false,
        };
        let labels = |def: &GameDef| -> Vec<&str> {
            let family = &crate::families::families(std::slice::from_ref(def))[0];
            setup_actions(family, def)
                .into_iter()
                .map(|(l, _)| l)
                .collect()
        };
        let alone = def("patience", 1);
        assert_eq!(labels(&alone), ["Play", "Find games"]);
        let family = &crate::families::families(std::slice::from_ref(&alone))[0];
        assert_eq!(
            setup_actions(family, &alone)[0].1,
            Action::Host("patience".into()),
            "made with this client in its seat, which starts it"
        );
        assert_eq!(
            labels(&def("duel", 2)),
            ["Play a bot", "New game…", "Watch two bots", "Find games"]
        );
        assert_eq!(
            labels(&def("party", 4)),
            ["Play bots", "New game…", "Watch bots…", "Find games"]
        );
    }

    /// A status board's button does its action as a panel's does (its *Show again*).
    #[test]
    fn a_status_boards_button_does_its_action() {
        let fp = Fingerprint([7; 32]);
        let (mut app, requests) = app_with(Connection::Connecting);
        let fonts = UiFonts::for_test();
        let root = app.world_mut().spawn_empty().id();
        let mut button = None;
        app.world_mut().commands().entity(root).with_children(|p| {
            let action = Some(Action::Trust(fp));
            button = Some(
                crate::status_board::chat_page::press(p, 1.0, None, "Trust", &fonts, action).id(),
            );
        });
        app.world_mut().flush();
        app.world_mut().trigger(Activate {
            entity: button.unwrap(),
        });
        assert_eq!(requests.try_recv(), Ok(Request::Trust(fp)));
    }

    #[test]
    fn trust_sends_the_fingerprint_that_was_shown() {
        let fp = Fingerprint([7; 32]);
        let (mut app, requests) = app_with(Connection::Failed(Problem::Untrusted {
            fingerprint: fp,
            reason: "self-signed".into(),
        }));
        let button = app
            .world_mut()
            .spawn(Action::Trust(fp))
            .observe(on_activate)
            .id();
        app.world_mut().trigger(Activate { entity: button });
        assert_eq!(requests.try_recv(), Ok(Request::Trust(fp)));
        assert_eq!(
            app.world().resource::<ServerStatus>().connection,
            Connection::Connecting
        );
    }

    #[test]
    fn the_filters_ask_for_the_narrower_list_and_keep_each_other() {
        let (mut app, requests) = app_with(Connection::Connecting);
        let press = |app: &mut App, action: Action| {
            let button = app.world_mut().spawn(action).observe(on_activate).id();
            app.world_mut().trigger(Activate { entity: button });
        };
        press(&mut app, Action::FreeSeats(true));
        press(
            &mut app,
            Action::FindGames {
                family: Some("hex-11".into()),
                name: "Hex (7×7)".into(),
            },
        );
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(
                &asked[..],
                [
                    Request::Games { query: first, asked: 1 },
                    Request::Games { query: second, asked: 2 },
                ] if *first == GameQuery { family: None, open_seats: true }
                    && *second == GameQuery { family: Some("hex-11".into()), open_seats: true }
            ),
            "{asked:?}"
        );
        // *My Games* narrows what is already read, and keeps the other two filters.
        press(&mut app, Action::MyGames(true));
        assert!(requests.try_iter().next().is_none());
        let list = app.world().resource::<GameList>();
        assert!(list.mine);
        assert_eq!(
            list.query,
            GameQuery {
                family: Some("hex-11".into()),
                open_seats: true
            }
        );
        press(&mut app, Action::MyGames(false));
        assert!(!app.world().resource::<GameList>().mine);
    }

    #[test]
    fn the_main_screen_opens_a_games_setup_and_switches_lists() {
        let (mut app, requests) = app_with(Connection::Connecting);
        let press = |app: &mut App, action: Action| {
            let button = app.world_mut().spawn(action).observe(on_activate).id();
            app.world_mut().trigger(Activate { entity: button });
        };
        assert_eq!(*app.world().resource::<MainScreen>(), MainScreen::default());
        press(&mut app, Action::OpenFamily("go".into()));
        assert_eq!(
            app.world().resource::<MainScreen>().family.as_deref(),
            Some("go")
        );
        press(&mut app, Action::AllGames);
        assert_eq!(app.world().resource::<MainScreen>().family, None);
        press(&mut app, Action::ShowGames(GamesView::Active));
        assert_eq!(
            app.world().resource::<MainScreen>().games,
            GamesView::Active
        );
        press(&mut app, Action::ShowGames(GamesView::New));
        assert!(
            requests.try_recv().is_err(),
            "nothing is asked of the server"
        );
        // Finding a game's games shows them, in the active list.
        press(
            &mut app,
            Action::FindGames {
                family: Some("go".into()),
                name: "Go".into(),
            },
        );
        assert_eq!(
            app.world().resource::<MainScreen>().games,
            GamesView::Active
        );
        assert!(matches!(requests.try_recv(), Ok(Request::Games { .. })));
    }

    #[test]
    fn only_the_games_and_global_chat_tabs_are_built() {
        let built: Vec<&str> = TABS
            .iter()
            .filter(|(_, t)| t.is_some())
            .map(|(n, _)| *n)
            .collect();
        assert_eq!(built, ["Games", "Global Chat"]);
        assert_eq!(TABS.len(), 5);
    }

    #[test]
    fn a_tab_is_chosen_by_pressing_it() {
        let (mut app, requests) = app_with(Connection::Connecting);
        let button = app
            .world_mut()
            .spawn(Action::ShowTab(Tab::GlobalChat))
            .observe(on_activate)
            .id();
        app.world_mut().trigger(Activate { entity: button });
        assert_eq!(app.world().resource::<MainScreen>().tab, Tab::GlobalChat);
        assert!(
            requests.try_recv().is_err(),
            "nothing is asked of the server"
        );
    }

    #[test]
    fn a_card_shows_its_chosen_members_picture_or_any_members() {
        let def = |id: &str| GameDef {
            id: id.into(),
            name: format!("Sq ({id})"),
            seats_required: 2,
            family: Some("a".into()),
            description: String::new(),
            prototype: false,
            version: "1.0.0".into(),
            tutorials: 0,
            private: false,
            clients: Vec::new(),
            withdrawn: false,
            arranges: false,
        };
        let defs = [def("a"), def("b")];
        let family = &families(&defs)[0];
        let mut pictures = CardPictures::default();
        assert_eq!(pictures.for_family(family, "a"), None);
        let b = Handle::<Image>::default();
        pictures.insert("b".into(), b.clone());
        assert_eq!(pictures.for_family(family, "a"), Some(b.clone()));
        let a = Assets::<Image>::default().add(Image::default());
        pictures.insert("a".into(), a.clone());
        assert_eq!(pictures.for_family(family, "a"), Some(a.clone()));
        assert_eq!(pictures.for_family(family, "b"), Some(b));
        // The default member's stands in for one with none.
        assert_eq!(pictures.for_family(family, "c"), Some(a));
    }

    #[test]
    fn only_the_pictures_the_cards_show_are_read() {
        let def = |id: &str| -> GameDef {
            let family = if id == "no-look" { id } else { "tak-5x5" };
            let def =
                serde_json::json!({ "id": id, "name": id, "seats_required": 2, "family": family });
            serde_json::from_value(def).unwrap()
        };
        let snapshot = crate::net::session::Snapshot {
            server: "https://box:8443".into(),
            version: "1".into(),
            api_version: "1.49.0".into(),
            defs: ["tak-5x5", "tak-6x6", "no-look"].map(def).into(),
            games: vec![],
            own: vec![],
            account: None,
            session_ended: false,
        };
        let (mut app, _requests) = app_with(Connection::Ready(snapshot));
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Appearances::built_in())
            .init_resource::<CardPictures>()
            .add_systems(Update, load_card_pictures);
        let read = |app: &mut App| {
            app.update();
            let mut games: Vec<String> = (app.world().resource::<CardPictures>().0.keys())
                .cloned()
                .collect();
            games.sort();
            games
        };
        assert_eq!(read(&mut app), ["tak-5x5"]);
        let mut chosen = app.world_mut().resource_mut::<ChosenMembers>();
        chosen.choose("tak-5x5", "tak-6x6");
        assert_eq!(read(&mut app), ["tak-5x5", "tak-6x6"]);
    }

    #[test]
    fn a_members_chip_is_remembered_for_its_family() {
        let (mut app, requests) = app_with(Connection::Connecting);
        let button = app
            .world_mut()
            .spawn(Action::ChooseMember {
                family: "hex-11".into(),
                def_id: "hex-7".into(),
            })
            .observe(on_activate)
            .id();
        app.world_mut().trigger(Activate { entity: button });
        let chosen = app.world().resource::<ChosenMembers>();
        assert_eq!(chosen.0.get("hex-11").map(String::as_str), Some("hex-7"));
        assert!(
            requests.try_recv().is_err(),
            "nothing is asked of the server"
        );
    }

    #[test]
    fn try_again_connects_again() {
        let (mut app, requests) = app_with(Connection::Failed(Problem::Unreachable(
            "Nothing is answering".into(),
        )));
        let button = app
            .world_mut()
            .spawn(Action::Retry)
            .observe(on_activate)
            .id();
        app.world_mut().trigger(Activate { entity: button });
        assert_eq!(requests.try_recv(), Ok(Request::Connect));
        assert_eq!(
            app.world().resource::<ServerStatus>().connection,
            Connection::Connecting
        );
    }

    fn game(status: &str, seats: u32, players: &[(&str, &str)]) -> OpenGame {
        OpenGame {
            room_code: "N5WUVW".into(),
            game_def_id: "hex-7".into(),
            name: "Hex (7×7)".into(),
            status: status.into(),
            seats,
            open_seats: seats - players.len() as u32,
            players: players
                .iter()
                .enumerate()
                .map(|(i, (name, bot))| Player {
                    seat: i as u32 + 1,
                    color: "red".into(),
                    name: (*name).into(),
                    bot: (*bot).into(),
                })
                .collect(),
            impulse_seat: None,
            lobby: false,
            reserved_for_you: false,
        }
    }

    #[test]
    fn a_game_in_play_says_its_seats_and_whose_turn() {
        let mut g = game("active", 2, &[("Ana", ""), ("Bot (Random)", "random")]);
        g.players[1].color = "black".into();
        g.impulse_seat = Some(2);
        let (title, detail) = describe_game(&g);
        assert_eq!(title, "Hex  ·  N5WUVW");
        assert_eq!(words(&detail), "2 seats · Black");
        // The seat to move has its dot before its color.
        assert_eq!(detail[2], Said::Seat(2));
        g.impulse_seat = None;
        assert_eq!(words(&describe_game(&g).1), "2 seats");
        g.seats = 1;
        assert_eq!(words(&describe_game(&g).1), "1 seat");
    }

    #[test]
    fn a_waiting_game_says_how_many_seats_are_free() {
        let (_, detail) = describe_game(&game("waiting", 2, &[("Ana", "")]));
        assert_eq!(words(&detail), "2 seats · 1 free");
        let (_, detail) = describe_game(&game("waiting", 4, &[]));
        assert_eq!(words(&detail), "4 seats · 4 free");
        let mut full = game("waiting", 2, &[("Ana", ""), ("Bo", "")]);
        full.lobby = true;
        assert_eq!(words(&describe_game(&full).1), "2 seats");
    }

    #[test]
    fn a_status_this_client_does_not_know_is_shown_as_it_is() {
        assert_eq!(
            words(&describe_game(&game("paused", 2, &[])).1),
            "2 seats · paused"
        );
    }

    fn own(code: &str) -> OwnGame {
        OwnGame {
            room_code: code.into(),
            game_def_id: "hex-7".into(),
            name: "Hex (7×7)".into(),
            status: "active".into(),
            seats: vec!["Ana".into()],
        }
    }

    fn listed(code: &str, status: &str, open: u32) -> OpenGame {
        let mut g = game(status, 2, &[("Ana", "")]);
        g.room_code = code.into();
        g.open_seats = open;
        g
    }

    fn codes<'a>(rows: &'a [Row<'a>]) -> Vec<&'a str> {
        rows.iter()
            .map(|r| match r {
                Row::Listed { game, .. } => game.room_code.as_str(),
                Row::OwnOnly(o) => o.room_code.as_str(),
            })
            .collect()
    }

    #[test]
    fn a_game_with_a_seat_of_this_clients_says_resume_started_or_not() {
        let active = listed("AAAAAA", "active", 0);
        let waiting = listed("BBBBBB", "waiting", 1);
        let full = listed("CCCCCC", "waiting", 0);
        let button = |g: &OpenGame, mine| game_button(g, mine).map(|(label, _)| label);
        assert_eq!(button(&active, false), Some("Watch"));
        assert_eq!(button(&waiting, false), Some("Join"));
        assert_eq!(button(&full, false), None);
        for g in [&active, &waiting, &full] {
            assert_eq!(button(g, true), Some("Resume"));
        }
        assert_eq!(
            game_button(&waiting, true).unwrap().1,
            Action::Watch("BBBBBB".into()),
            "it opens the room, where the table finds the seat"
        );
    }

    #[test]
    fn my_games_narrows_the_list_and_adds_the_games_it_leaves_out() {
        let mut list = GameList::default();
        list.games = vec![
            listed("AAAAAA", "active", 0),
            listed("BBBBBB", "active", 0),
            listed("CCCCCC", "waiting", 1),
        ];
        list.own = vec![own("BBBBBB"), own("CCCCCC"), own("LEFTOU")];
        let all = rows(&list);
        assert_eq!(codes(&all), ["AAAAAA", "BBBBBB", "CCCCCC"]);
        assert!(matches!(all[0], Row::Listed { mine: false, .. }));
        assert!(matches!(all[1], Row::Listed { mine: true, .. }));
        list.mine = true;
        assert_eq!(codes(&rows(&list)), ["BBBBBB", "CCCCCC", "LEFTOU"]);
        // The games the list leaves out have no family and no free seats to filter by.
        list.query.open_seats = true;
        assert_eq!(codes(&rows(&list)), ["BBBBBB", "CCCCCC"]);
        list.query = GameQuery {
            family: Some("hex-11".into()),
            open_seats: false,
        };
        assert_eq!(codes(&rows(&list)), ["BBBBBB", "CCCCCC"]);
    }

    #[test]
    fn a_game_definition_says_how_many_play() {
        let def = GameDef {
            id: "x".into(),
            name: "Solitaire".into(),
            seats_required: 1,
            family: None,
            description: String::new(),
            prototype: true,
            version: "1.0.0".into(),
            tutorials: 0,
            private: false,
            clients: Vec::new(),
            withdrawn: false,
            arranges: false,
        };
        assert_eq!(
            describe_def("Solitaire", &def),
            "Solitaire  —  1 player  (prototype)"
        );
    }
}
