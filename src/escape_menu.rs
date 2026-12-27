//! The menu Esc opens over a game or the main screen. In a game it is headed by the game's name
//! and its room code, which *Copy* puts on the clipboard. Its items: *Resume*, *Main Menu* (back
//! to the main screen from a game; the game goes on at the server, as the game panel's *Back*
//! leaves it), *Settings*, *Game Options*, *Profile*, *Resign* (in a game this client has a seat
//! in, while it is played: it asks first, as the game panel's does, and the menu closes once the
//! game has ended), *Logout* (back to the login screen, the account's session ended, auto-login
//! off) and *Quit* (to the desktop). On the main screen *Main Menu* and *Resign* are greyed. Not
//! on the login screen.
//!
//! Its pages ([`Page`]):
//! - *Settings*: fullscreen or a window and the resolution (`display.rs`), the chess clock,
//!   banners, the move pace, the ambience, the music and how loud it is (a slider, `volume.rs`)
//!   and game links; and two pages of its own: *Graphics*
//!   (the effects drawn, `graphics.rs`; in a headset, *Adjust HUD*, `vr_hud.rs`, instead, and where
//!   what an action button does is told, `slab_tooltip.rs`),
//!   *Key Bindings* (what every key and gesture does, `key_bindings.rs`) and, not in a headset,
//!   *Controller* (what each button of a gamepad does and how its sticks feel, the player's to
//!   change: `gamepad.rs`).
//! - *Game Options*: in a game with reactions, when the player is asked about each of theirs
//!   (`reactions.rs`); where the table stands (a place of the player's own, kept, or as the game's
//!   look suggests: `environment_choice.rs`), the board's wood (`wood_choice.rs`), and the
//!   coordinates and the legal moves lit (`toggles.rs`, also C and L). Offered on the main screen
//!   too: the place stands behind it, and every game is laid in it.
//! - *Profile*: who plays, an account or a guest; for an account, *Friends*, a page of its own:
//!   the friends' panel (`friends.rs`) and a conversation (`direct_messages.rs`), which stand in
//!   the menu's [`FriendsPage`] and are drawn by their own modules, not by this one.
//!
//! While it is open it covers the window: a click reaches neither the board nor the panels, and
//! the move keys and the camera's keys stand aside. Esc goes back a page (`Page::back`) and from
//! the first closes it; a field that takes typing gives up the keyboard to the first Esc instead,
//! and that Esc does nothing else (`escape_gives_up_field`, for every field of the client's).
//! A page taller than the window scrolls.

mod volume;

use bevy::clipboard::Clipboard;
use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::input_focus::{InputFocus, InputFocusSystems};
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, ScrollArea, SliderDragState, observe};

use bevy::window::{Monitor, OnMonitor, PrimaryMonitor, PrimaryWindow};

use crate::ambience::Ambience;
use crate::awakening::Atmospheric;
use crate::banners::BannersOn;
use crate::banners::ConfirmTurns;
use crate::board::{BoardWood, MapLayers, ShowLegalMoves, TableOptions};
use crate::browser::{Action, colors, line};
use crate::chess_clock::ChessClockOn;
use crate::coordinates::ShowCoordinates;
use crate::direct_messages::TalkSummary;
use crate::display::{self, DisplaySettings};
use crate::environment::{Chosen, Environments, Own};
use crate::families::plain_name;
use crate::follow::CameraFollows;
use crate::fonts::UiFonts;
use crate::frame_pace::{self, FrameTime};
use crate::free_camera::FreeCamera;
use crate::friends::Friends;
use crate::game_panel::SeatCards;
use crate::gamepad::{self, Controller, Pad, Rebinding};
use crate::graphics::{
    AmbientOcclusion, AntiAliasing, Graphics, HeadsetRun, HeldOff, Setting, Shadows,
};
use crate::key_bindings::{self, Group};
use crate::link_open::LinkSetting;
use crate::login::{self, LoginScreen, Screen};
use crate::music::{MusicOn, MusicVolume};
use crate::net::{
    Connection, LookBack, MovePace, Net, Request, Resign, ServerStatus, WatchStatus, reconnect,
    stop_watching,
};
use crate::other_layout::OtherLayouts;
use crate::reactions::{self, Occasion, Reactions};
use crate::sign_in::{Signing, TakesTyping};
use crate::slab_tooltip::ActionTips;
use crate::status_board::card::Reading;
use crate::toggles::{self, Toggle};
use crate::version::version_line;
use crate::vr_hud::HudAdjust;

pub struct EscapeMenuPlugin {
    /// A page to open the menu at once the main screen is connected (`--menu`, `--friends`).
    pub start: Option<Page>,
}

impl Plugin for EscapeMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EscapeMenu>()
            .insert_resource(OpenAtStart(self.start))
            // Before `Startup`, where the friends' panels are spawned into its page.
            .add_systems(PreStartup, spawn_menu)
            .add_systems(
                Update,
                (
                    open_at_start,
                    toggle_on_escape,
                    close_off_the_main_screen.run_if(resource_changed::<Screen>),
                    close_once_resigned,
                    show.run_if(redraw),
                    volume::draw.run_if(resource_exists_and_changed::<MusicVolume>),
                    volume::keep.run_if(resource_exists::<MusicVolume>),
                    color_items,
                )
                    .chain(),
            );
        take_escape_first(app);
    }
}

/// Whether the menu is open, and at which page.
#[derive(Resource, Debug, Default)]
pub struct EscapeMenu {
    pub open: bool,
    pub page: Page,
    /// The room code was put on the clipboard, since the menu last opened at its first page.
    pub copied: bool,
    /// Resigning was sent from the menu, which closes once the game has ended.
    pub resigning: bool,
}

impl EscapeMenu {
    /// Opens the menu at a page (`--friends`, a notice: `friends.rs`).
    pub fn open_at(&mut self, page: Page) {
        self.open = true;
        self.page = page;
    }

    /// Whether the friends' page shows.
    pub fn at_friends(&self) -> bool {
        self.open && self.page == Page::Friends
    }
}

/// The menu's pages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Menu,
    Settings,
    /// The effects drawn, under *Settings*.
    Graphics,
    /// What the keys, the mouse and the controllers do, under *Settings*.
    KeyBindings,
    /// What a gamepad's buttons do, under *Settings*.
    Controller,
    GameOptions,
    Profile,
    /// The friends and a conversation, under *Profile*.
    Friends,
}

impl Page {
    /// Every page, with the name `--menu` knows it by.
    pub const NAMED: [(&'static str, Page); 8] = [
        ("menu", Page::Menu),
        ("settings", Page::Settings),
        ("graphics", Page::Graphics),
        ("keys", Page::KeyBindings),
        ("controller", Page::Controller),
        ("options", Page::GameOptions),
        ("profile", Page::Profile),
        ("friends", Page::Friends),
    ];

    /// The page `--menu` names.
    pub fn named(name: &str) -> Option<Page> {
        Page::NAMED
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, page)| *page)
    }

    /// The page Esc and a page's *Back* go back to; none from the first, which Esc closes.
    pub fn back(self) -> Option<Page> {
        match self {
            Page::Menu => None,
            Page::Settings | Page::GameOptions | Page::Profile => Some(Page::Menu),
            Page::Graphics | Page::KeyBindings | Page::Controller => Some(Page::Settings),
            Page::Friends => Some(Page::Profile),
        }
    }

    /// How wide the menu is at this page, in logical pixels, where the window has room: never
    /// wider than the window. The key bindings' two columns (`BINDINGS_COLUMN`).
    pub fn width(self) -> f32 {
        match self {
            Page::KeyBindings => 1000.0,
            Page::Controller => 860.0,
            Page::Friends => 480.0,
            Page::GameOptions => 360.0,
            _ => 320.0,
        }
    }
}

/// Whether the menu is closed, for what stands aside while it is open (`play.rs`, the camera);
/// true where there is no menu at all, as in a test's app.
pub fn closed(menu: Option<&EscapeMenu>) -> bool {
    !menu.is_some_and(|m| m.open)
}

/// What the menu's items do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuAction {
    /// The menu opened from the interface (a headset's main screen).
    Open,
    Resume,
    MainMenu,
    Settings,
    GameOptions,
    Profile,
    Logout,
    Quit,
    /// Back a page (`Page::back`).
    Back,
    /// Fullscreen, or a window.
    Fullscreen,
    /// A resolution, or none: the desktop's.
    Resolution(Option<(u32, u32)>),
    /// The page of the effects drawn.
    Graphics,
    /// The page of the keys and gestures.
    KeyBindings,
    /// The page of a gamepad's buttons.
    Controller,
    /// Something of a gamepad: a button to choose, a stick's feel (`gamepad.rs`).
    Gamepad(gamepad::Change),
    /// An effect, to its next value.
    Effect(Setting),
    /// The frame limit, to its next value.
    FrameLimit,
    /// The chess clock on the table, or none.
    ChessClock,
    /// Banners over the table as the turn and the phase change, or none (`banners.rs`).
    Banners,
    /// How fast moves that arrive together are shown, to its next pace (`pace.rs`).
    MovePace,
    /// How loud the place's ambience is, to its next level (`ambience.rs`).
    Ambience,
    /// The place's music, or none (`music.rs`).
    Music,
    /// The place's music so much louder, or quieter (`volume.rs`).
    MusicVolume(i8),
    /// Whether game links open this program (`link_open.rs`).
    OpenLinks,
    /// In a headset: show the HUD with its grips, to set how far out its gadgets stand
    /// (`vr_hud.rs`).
    AdjustHud,
    /// In a headset: where what an action button does is told, to the next (`slab_tooltip.rs`).
    ActionTips,
    /// Where the table stands: a place, by id, or as the game's look suggests (`None`).
    Place(Option<String>),
    /// The board's wood.
    Wood(&'static str),
    /// The coordinates or the legal moves lit, on or off.
    Toggle(Toggle),
    /// A picture board's layers of a label, shown or hidden (`board::MapLayers`).
    Layer(String),
    /// Whether the camera follows what the other seats play (`follow.rs`).
    CameraFollows,
    /// Whether a stage is set for a piece that awakens (`awakening.rs`).
    Atmospheric,
    /// The other layout of the board's areas, by its name, or the first again (`other_layout.rs`).
    OtherLayout(String),
    /// Whether each turn of another seat waits to be confirmed (`banners.rs`).
    ConfirmTurns,
    /// A reaction, by its id, asked about on an occasion or not (`reactions.rs`).
    Reaction(String, Occasion),
    /// The friends' page, under *Profile*.
    Friends,
    /// Give up the game: the first asks whether the player is sure, the second sends it.
    Resign,
    /// Not resigning after all.
    KeepPlaying,
    /// The room code, onto the clipboard.
    CopyRoom,
}

/// The menu's items, in order: a name, and what it does (`None`: greyed). In a game, or on the
/// main screen; and whether the game may be resigned (`resign`).
fn items(in_game: bool, resign: bool) -> [(&'static str, Option<MenuAction>); 8] {
    [
        ("Resume", Some(MenuAction::Resume)),
        ("Main Menu", in_game.then_some(MenuAction::MainMenu)),
        ("Settings", Some(MenuAction::Settings)),
        ("Game Options", Some(MenuAction::GameOptions)),
        ("Profile", Some(MenuAction::Profile)),
        ("Resign", resign.then_some(MenuAction::Resign)),
        ("Logout", Some(MenuAction::Logout)),
        ("Quit", Some(MenuAction::Quit)),
    ]
}

/// Whether the game watched may be resigned from here: this client has a seat in it and it is
/// being played (as the game panel's *Resign*).
fn may_resign(watching: &WatchStatus) -> bool {
    watching
        .table
        .as_ref()
        .is_some_and(|t| !t.finished() && t.yours().is_some() && t.state.status == "active")
}

/// The menu itself, on the overlay: as wide as its page.
#[derive(Component)]
struct MenuCard;

/// What a page's items hang from, built again as it changes.
#[derive(Component)]
struct MenuItems;

/// Under the page's items: what stands while the menu is drawn again, the friends' panels
/// (`friends.rs` and `direct_messages.rs` spawn theirs into it), shown at [`Page::Friends`].
#[derive(Component)]
pub struct FriendsPage;

/// Under a page: its *Back*, which stays in sight while what is above it scrolls.
#[derive(Component)]
struct MenuFoot;

/// What covers the window while the menu is open, with the menu in its middle. A headset hangs
/// it in the world (`vr_panels.rs`).
#[derive(Component)]
pub struct MenuOverlay;

/// How the window is dimmed behind the menu.
pub const DIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);

/// How far the menu keeps from the window's edges.
const EDGE: f32 = 16.0;

/// How wide a column of the key bindings is at the least: two stand side by side where the
/// menu has room for them (1280 pixels wide and more), else one under the other.
const BINDINGS_COLUMN: f32 = 420.0;

/// An item that can be chosen (the others are greyed), and whether it is the choice made
/// among others (a setting's).
#[derive(Component)]
struct MenuItem {
    chosen: bool,
}

fn spawn_menu(mut commands: Commands) {
    commands
        .spawn((
            MenuOverlay,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                bottom: px(0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                // The room a tall page has: the menu is at most as tall as what is within.
                padding: UiRect::all(px(EDGE)),
                ..default()
            },
            // The table dimmed behind it; the overlay takes every click outside the menu.
            BackgroundColor(DIM),
            GlobalZIndex(100),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    MenuCard,
                    Node {
                        width: px(Page::Menu.width()),
                        max_width: percent(100),
                        max_height: percent(100),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(20)),
                        row_gap: px(10),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    },
                    // Opaque: blended in linear light, even a little see-through shows the
                    // table plainly.
                    BackgroundColor(Color::srgb(0.07, 0.08, 0.10)),
                    BorderColor::all(colors::BORDER),
                ))
                .with_children(|menu| {
                    menu.spawn((
                        MenuItems,
                        ScrollArea,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(10),
                            // Scrolls within the menu rather than run past the window.
                            min_height: px(0),
                            flex_shrink: 1.0,
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                    ));
                    menu.spawn((
                        FriendsPage,
                        Node {
                            display: Display::None,
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8),
                            min_height: px(0),
                            flex_shrink: 1.0,
                            ..default()
                        },
                    ));
                    menu.spawn((
                        MenuFoot,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(10),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                });
        });
}

fn item_node() -> Node {
    Node {
        padding: UiRect::axes(px(14), px(9)),
        border_radius: BorderRadius::all(px(6)),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// A cell of a grid of choices: two to a line.
fn cell() -> Node {
    Node {
        width: Val::Percent(48.0),
        padding: UiRect::axes(px(6), px(8)),
        border_radius: BorderRadius::all(px(6)),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// A grid of cells, two to a line.
fn grid() -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::SpaceBetween,
        row_gap: px(8),
        ..default()
    }
}

fn item(f: &UiFonts, label: &str, action: MenuAction) -> impl Bundle {
    choice(f, label, action, false, item_node())
}

/// An item, shown as the choice made (`chosen`) or not, laid out as `node` says.
fn choice(f: &UiFonts, label: &str, action: MenuAction, chosen: bool, node: Node) -> impl Bundle {
    labelled(f.semibold(16.0), label, action, chosen, node)
}

fn labelled(
    font: TextFont,
    label: &str,
    action: MenuAction,
    chosen: bool,
    node: Node,
) -> impl Bundle {
    (
        MenuItem { chosen },
        Button,
        Action::Menu(action),
        Hovered::default(),
        node,
        BackgroundColor(if chosen {
            colors::CHOSEN
        } else {
            colors::BUTTON
        }),
        observe(on_item),
        children![(
            Text::new(label),
            font,
            TextColor(colors::TEXT),
            Pickable::IGNORE,
        )],
    )
}

/// An item that cannot be chosen here: shown, and greyed.
fn greyed(f: &UiFonts, label: &str) -> impl Bundle {
    greyed_in(f, label, item_node())
}

fn greyed_in(f: &UiFonts, label: &str, node: Node) -> impl Bundle {
    (
        node,
        BackgroundColor(colors::BLANK),
        children![(
            Text::new(label),
            f.semibold(16.0),
            TextColor(colors::DISABLED),
            Pickable::IGNORE,
        )],
    )
}

/// The name of a group of rows.
fn heading(f: &UiFonts, text: &str) -> impl Bundle {
    (
        Text::new(text),
        f.regular(14.0),
        TextColor(colors::MUTED),
        Pickable::IGNORE,
        Node {
            margin: UiRect::top(px(4)),
            ..default()
        },
    )
}

/// What the settings' other rows change: the frame limit, what the run holds off, the chess
/// clock, banners, game links, the move pace, the ambience, the controller and the music.
type Rows<'w> = (
    Option<ResMut<'w, FrameTime>>,
    Option<ResMut<'w, HeldOff>>,
    Option<ResMut<'w, ChessClockOn>>,
    Option<ResMut<'w, BannersOn>>,
    Option<ResMut<'w, LinkSetting>>,
    Option<ResMut<'w, MovePace>>,
    Option<ResMut<'w, Ambience>>,
    Option<ResMut<'w, Controller>>,
    Option<ResMut<'w, Rebinding>>,
    Option<ResMut<'w, MusicOn>>,
    Option<ResMut<'w, MusicVolume>>,
);

/// What leaving changes: back to the main screen, to the login screen, or out.
#[derive(SystemParam)]
struct Leaving<'w> {
    status: ResMut<'w, ServerStatus>,
    watching: ResMut<'w, WatchStatus>,
    exit: MessageWriter<'w, AppExit>,
    screen: ResMut<'w, Screen>,
    login: ResMut<'w, LoginScreen>,
    signing: ResMut<'w, Signing>,
}

/// What *Game Options* changes, and the clipboard the room code goes on.
#[derive(SystemParam)]
struct Options<'w> {
    own: Option<ResMut<'w, Own>>,
    chosen: Option<ResMut<'w, Chosen>>,
    wood: Option<ResMut<'w, BoardWood>>,
    coordinates: Option<ResMut<'w, ShowCoordinates>>,
    legal_moves: Option<ResMut<'w, ShowLegalMoves>>,
    layers: Option<ResMut<'w, MapLayers>>,
    follows: Option<ResMut<'w, CameraFollows>>,
    atmospheric: Option<ResMut<'w, Atmospheric>>,
    layouts: Option<ResMut<'w, OtherLayouts>>,
    confirms: Option<ResMut<'w, ConfirmTurns>>,
    tips: Option<ResMut<'w, ActionTips>>,
    reactions: Option<ResMut<'w, Reactions>>,
    clipboard: Option<ResMut<'w, Clipboard>>,
}

/// What makes a button drawn elsewhere (a headset's main screen's) do its [`MenuAction`] as the menu's do.
pub(crate) fn acts() -> impl Bundle {
    observe(on_item)
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy observer takes what it touches as parameters"
)]
fn on_item(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Res<Net>,
    mut menu: ResMut<EscapeMenu>,
    mut leaving: Leaving,
    display: Option<ResMut<DisplaySettings>>,
    graphics: Option<ResMut<Graphics>>,
    (
        frame_time,
        held_off,
        clock,
        banners,
        links,
        pace,
        ambience,
        controller,
        rebinding,
        music,
        volume,
    ): Rows,
    hud: Option<ResMut<HudAdjust>>,
    mut options: Options,
) {
    let Ok(Action::Menu(action)) = actions.get(activate.entity) else {
        return;
    };
    // A setting is changed with the menu open, and kept for the next run.
    let set = |change: &dyn Fn(&mut DisplaySettings)| {
        if let Some(mut display) = display {
            change(&mut display);
            net.send(Request::RememberDisplay {
                fullscreen: display.fullscreen,
                resolution: display.resolution,
            });
        }
    };
    if menu.copied && *action != MenuAction::CopyRoom {
        menu.copied = false;
    }
    match action {
        MenuAction::Open => menu.open_at(Page::Menu),
        MenuAction::Settings => menu.page = Page::Settings,
        MenuAction::GameOptions => menu.page = Page::GameOptions,
        MenuAction::Profile => menu.page = Page::Profile,
        MenuAction::Friends => menu.page = Page::Friends,
        MenuAction::Back => menu.page = menu.page.back().unwrap_or_default(),
        MenuAction::Graphics => menu.page = Page::Graphics,
        MenuAction::KeyBindings => menu.page = Page::KeyBindings,
        MenuAction::Controller => menu.page = Page::Controller,
        MenuAction::Gamepad(change) => {
            if let (Some(mut controller), Some(mut rebinding)) = (controller, rebinding) {
                gamepad::change(*change, &mut controller, &mut rebinding, &net);
            }
        }
        MenuAction::Effect(setting) => {
            if let Some(mut graphics) = graphics {
                graphics.cycle(*setting);
                // A click on Bloom itself is a choice; another row's is not one about bloom.
                // The same for depth of field.
                let mut held_off = held_off;
                if let Some(held_off) = held_off.as_deref_mut() {
                    held_off.chose(*setting);
                }
                net.send(Request::RememberGraphics {
                    graphics: *graphics,
                    keep: held_off.map(|h| *h).unwrap_or_default(),
                });
            }
        }
        MenuAction::FrameLimit => {
            if let Some(mut time) = frame_time {
                let next = frame_pace::next_limit(frame_pace::fps(*time));
                *time = FrameTime::from_fps(next);
                net.send(Request::RememberMaxFps(next));
            }
        }
        MenuAction::ChessClock => {
            if let Some(mut clock) = clock {
                clock.0 = !clock.0;
                net.send(Request::RememberChessClock(clock.0));
            }
        }
        MenuAction::Banners => {
            if let Some(mut banners) = banners {
                banners.0 = !banners.0;
                net.send(Request::RememberBanners(banners.0));
            }
        }
        MenuAction::MovePace => {
            if let Some(mut pace) = pace {
                pace.0 = pace.0.next();
                net.send(Request::RememberMovePace(pace.0.word()));
            }
        }
        MenuAction::Ambience => {
            if let Some(mut ambience) = ambience {
                ambience.0 = ambience.0.next();
                net.send(Request::RememberAmbience(ambience.0.word()));
            }
        }
        MenuAction::Music => {
            if let Some(mut music) = music {
                music.0 = !music.0;
                net.send(Request::RememberMusic(music.0));
            }
        }
        // Kept by `volume::keep`, as the slider's is.
        MenuAction::MusicVolume(by) => {
            if let Some(mut volume) = volume {
                let next = volume.moved(*by);
                volume.set_if_neq(next);
            }
        }
        MenuAction::OpenLinks => {
            if let Some(mut links) = links {
                let on = !links.on;
                links.set(&net, on);
            }
        }
        MenuAction::Fullscreen => set(&|d| d.fullscreen = !d.fullscreen),
        MenuAction::Resolution(size) => set(&|d| d.resolution = *size),
        MenuAction::Place(id) => {
            if let (Some(mut own), Some(mut chosen)) = (options.own, options.chosen) {
                crate::environment_choice::choose(id.as_deref(), &mut own, &mut chosen, Some(&net));
            }
        }
        MenuAction::Wood(wood) => {
            if let Some(mut board) = options.wood {
                crate::wood_choice::choose(&mut board, wood);
            }
        }
        MenuAction::Toggle(toggle) => toggles::flip(
            *toggle,
            options.coordinates.as_deref_mut(),
            options.legal_moves.as_deref_mut(),
        ),
        MenuAction::Layer(label) => {
            if let Some(mut layers) = options.layers {
                layers.flip(label);
            }
        }
        MenuAction::CameraFollows => {
            if let Some(mut follows) = options.follows {
                follows.0 = !follows.0;
                net.send(Request::RememberCameraFollows(follows.0));
            }
        }
        MenuAction::Atmospheric => {
            if let Some(mut on) = options.atmospheric {
                on.0 = !on.0;
                net.send(Request::RememberAtmosphericAwakening(on.0));
            }
        }
        MenuAction::OtherLayout(label) => {
            if let Some(mut layouts) = options.layouts {
                net.send(Request::RememberOtherLayouts(layouts.flip(label)));
            }
        }
        MenuAction::ConfirmTurns => {
            if let Some(mut confirms) = options.confirms {
                confirms.0 = !confirms.0;
                net.send(Request::RememberConfirmTurns(confirms.0));
            }
        }
        MenuAction::ActionTips => {
            if let Some(mut tips) = options.tips {
                *tips = tips.next();
                net.send(Request::RememberActionTips(tips.word()));
            }
        }
        MenuAction::Reaction(id, occasion) => {
            if let Some(mut reactions) = options.reactions {
                reactions.change(id, *occasion, &net, &leaving.watching);
            }
        }
        MenuAction::Resign => {
            if leaving.watching.resign == Resign::Confirming {
                crate::net::resign(&net, &mut leaving.watching);
                menu.resigning = leaving.watching.resign == Resign::Sent;
            } else if may_resign(&leaving.watching) {
                leaving.watching.resign = Resign::Confirming;
            }
        }
        MenuAction::KeepPlaying => leaving.watching.resign = Resign::No,
        MenuAction::CopyRoom => {
            let code = leaving.watching.table.as_ref().map(|t| t.room_code.clone());
            if let (Some(code), Some(clipboard)) = (code, options.clipboard.as_deref_mut()) {
                match clipboard.set_text(code) {
                    Ok(()) => menu.copied = true,
                    Err(e) => warn!("could not copy the room code: {e:?}"),
                }
            }
        }
        MenuAction::Resume
        | MenuAction::MainMenu
        | MenuAction::Logout
        | MenuAction::Quit
        | MenuAction::AdjustHud => menu.open = false,
    }
    let Leaving {
        status,
        watching,
        exit,
        screen,
        login,
        signing,
    } = &mut leaving;
    match action {
        MenuAction::MainMenu => {
            // As the game panel's Back: stop watching, and read the server's lists again.
            stop_watching(&net, watching);
            reconnect(&net, status);
        }
        MenuAction::Logout => {
            if watching.is_watching() {
                stop_watching(&net, watching);
            }
            if matches!(&status.connection, Connection::Ready(snap) if snap.account.is_some()) {
                net.send(Request::SignOut);
            }
            // Logged out, the next start asks again.
            net.send(Request::Remember {
                server: false,
                auto_login: false,
            });
            login.auto_login = false;
            login::go_to_login(&net, screen, login, status, signing);
        }
        MenuAction::Quit => {
            exit.write(AppExit::Success);
        }
        // The menu is closed, and the HUD shown to be adjusted.
        MenuAction::AdjustHud => {
            if let Some(mut hud) = hud {
                hud.0 = true;
            }
        }
        _ => {}
    }
}

/// What leaving a past position changes.
type LookingBack<'w> = (
    Option<Res<'w, Net>>,
    Option<ResMut<'w, LookBack>>,
    Option<ResMut<'w, WatchStatus>>,
);

/// Esc in a field that takes typing (`sign_in::TakesTyping`: every field of the client's, on
/// any screen) gives the field up and does nothing else: the next Esc opens the menu, or goes
/// back a page. Bevy's own field lets go of the keyboard by itself on Esc and passes the key on,
/// so by `Update` no field would have it and the same Esc would do both: the key is taken from
/// the keys here, before the field is told of it (`take_escape_first`), so nothing after sees it
/// pressed. The field is still told, and collapses its selection as it lets go.
fn escape_gives_up_field(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    focus: Option<Res<InputFocus>>,
    fields: Query<(), TakesTyping>,
    mut escaped: ResMut<EscapedField>,
) {
    if keys.just_pressed(KeyCode::Escape)
        && focus
            .and_then(|f| f.get())
            .is_some_and(|field| fields.contains(field))
    {
        keys.clear_just_pressed(KeyCode::Escape);
        escaped.0 = true;
    }
}

/// Whether Esc was pressed in a field, from the key taken (`escape_gives_up_field`) until the
/// field has been told of it (`let_go_after_escape`).
#[derive(Resource, Default)]
struct EscapedField(bool);

/// A field that still has the keyboard once it has been told of its Esc lets go of it: ours,
/// the password's, passes Esc on to the form without letting go (`sign_in.rs`).
fn let_go_after_escape(
    mut escaped: ResMut<EscapedField>,
    focus: Option<ResMut<InputFocus>>,
    fields: Query<(), TakesTyping>,
) {
    if std::mem::take(&mut escaped.0)
        && let Some(mut focus) = focus
    {
        let_go_of_field(&mut focus, &fields);
    }
}

/// Esc is the field's before anything else sees it: taken from the keys after they are read,
/// before they are sent to whatever has the keyboard, and the field let go of after.
pub(crate) fn take_escape_first(app: &mut App) {
    app.init_resource::<EscapedField>().add_systems(
        PreUpdate,
        (
            escape_gives_up_field
                .after(InputSystems)
                .before(InputFocusSystems::Dispatch),
            let_go_after_escape.after(InputFocusSystems::Dispatch),
        ),
    );
}

/// Lets go of the field that has the keyboard, if one that takes typing has it, and says
/// whether it did: once a field has been told of its Esc (`let_go_after_escape`), and for a
/// headset's menu button (`vr.rs`), which lets go of a field first as Esc does.
pub fn let_go_of_field(focus: &mut ResMut<InputFocus>, fields: &Query<(), TakesTyping>) -> bool {
    let typing = focus.get().is_some_and(|field| fields.contains(field));
    if typing {
        focus.clear();
    }
    typing
}

/// A seat's card open beside the status board, and the pages read beside it (`status_board::card`).
type SeatCard<'w> = (Option<ResMut<'w, Reading>>, Option<ResMut<'w, SeatCards>>);

/// Esc opens the menu, over a game or the main screen, goes back a page, and closes it from the
/// first. A past position is left first (`net::past`), then a seat's card open beside the status
/// board is closed, the page beside it before it, then the free camera is left (what goes back
/// so is what a controller's *Back* goes back from: `gamepad.rs`), and a field that takes typing gives up the
/// keyboard before this sees the key (`escape_gives_up_field`). Not on the login screen.
fn toggle_on_escape(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Option<Res<Screen>>,
    mut menu: ResMut<EscapeMenu>,
    (net, back, watch): LookingBack,
    (reading, cards): SeatCard,
    free: Option<ResMut<FreeCamera>>,
) {
    if !keys.just_pressed(KeyCode::Escape) || screen.as_deref() == Some(&Screen::Login) {
        return;
    }
    if let (false, Some(net), Some(mut back), Some(mut watch)) = (menu.open, net, back, watch)
        && back.target().is_some()
    {
        back.now(&net, &mut watch);
        return;
    }
    if let (false, Some(mut reading), Some(mut cards)) = (menu.open, reading, cards)
        && reading.escape(&mut cards)
    {
        return;
    }
    if !menu.open
        && let Some(mut free) = free.filter(|f| f.flies())
    {
        free.land();
        return;
    }
    if menu.open
        && let Some(back) = menu.page.back()
    {
        menu.page = back;
        return;
    }
    menu.open = !menu.open;
    menu.page = Page::Menu;
    menu.copied = false;
}

/// The page the menu opens at once the main screen is connected, if any.
#[derive(Resource, Debug, Default)]
pub struct OpenAtStart(pub Option<Page>);

/// `--menu` and `--friends`: the menu opens at its page once the main screen is connected; the
/// friends' page at *Profile* for a guest, which says why there are none.
fn open_at_start(
    mut start: ResMut<OpenAtStart>,
    screen: Res<Screen>,
    status: Res<ServerStatus>,
    mut menu: ResMut<EscapeMenu>,
) {
    if start.0.is_none() || *screen != Screen::Main {
        return;
    }
    let Connection::Ready(snap) = &status.connection else {
        return;
    };
    let Some(page) = start.0.take() else {
        return;
    };
    menu.open_at(match page {
        Page::Friends if snap.account.is_none() => Page::Profile,
        page => page,
    });
}

fn close_off_the_main_screen(screen: Res<Screen>, mut menu: ResMut<EscapeMenu>) {
    if *screen == Screen::Login && menu.open {
        menu.open = false;
    }
}

/// Once the game resigned from the menu has ended, the menu closes on it; if resigning failed,
/// the menu says why and stays.
fn close_once_resigned(watching: Res<WatchStatus>, mut menu: ResMut<EscapeMenu>) {
    if !menu.resigning {
        return;
    }
    let ended = watching.table.as_ref().is_none_or(|t| t.finished());
    if ended && menu.open {
        menu.open = false;
    }
    if ended || !menu.open || watching.resign != Resign::Sent {
        menu.resigning = false;
    }
}

/// What the settings' pages show.
#[derive(SystemParam)]
struct SettingsShown<'w> {
    display: Option<Res<'w, DisplaySettings>>,
    graphics: Option<Res<'w, Graphics>>,
    frame_time: Option<Res<'w, FrameTime>>,
    clock: Option<Res<'w, ChessClockOn>>,
    banners: Option<Res<'w, BannersOn>>,
    links: Option<Res<'w, LinkSetting>>,
    pace: Option<Res<'w, MovePace>>,
    ambience: Option<Res<'w, Ambience>>,
    music: Option<Res<'w, MusicOn>>,
    /// Not among what the page is drawn again for: its row follows it by itself (`volume.rs`).
    volume: Option<Res<'w, MusicVolume>>,
    headset: Option<Res<'w, HeadsetRun>>,
    tips: Option<Res<'w, ActionTips>>,
    controller: Option<Res<'w, Controller>>,
    rebinding: Option<Res<'w, Rebinding>>,
    pad: Option<Res<'w, Pad>>,
}

/// What *Game Options* and *Profile* show.
#[derive(SystemParam)]
struct OptionsShown<'w> {
    environments: Option<Res<'w, Environments>>,
    chosen: Option<Res<'w, Chosen>>,
    own: Option<Res<'w, Own>>,
    wood: Option<Res<'w, BoardWood>>,
    coordinates: Option<Res<'w, ShowCoordinates>>,
    legal_moves: Option<Res<'w, ShowLegalMoves>>,
    /// Which of them the board watched has any use for.
    offered: Option<Res<'w, TableOptions>>,
    /// The layers over its picture, and which are hidden.
    layers: Option<Res<'w, MapLayers>>,
    follows: Option<Res<'w, CameraFollows>>,
    atmospheric: Option<Res<'w, Atmospheric>>,
    layouts: Option<Res<'w, OtherLayouts>>,
    confirms: Option<Res<'w, ConfirmTurns>>,
    reactions: Option<Res<'w, Reactions>>,
    status: Option<Res<'w, ServerStatus>>,
    friends: Option<Res<'w, Friends>>,
    talks: Option<Res<'w, TalkSummary>>,
}

fn changed<T: Resource>(r: &Option<Res<T>>) -> bool {
    r.as_ref().is_some_and(|r| r.is_changed())
}

impl SettingsShown<'_> {
    fn changed(&self) -> bool {
        changed(&self.display)
            || changed(&self.graphics)
            || changed(&self.frame_time)
            || changed(&self.clock)
            || changed(&self.banners)
            || changed(&self.links)
            || changed(&self.pace)
            || changed(&self.ambience)
            || changed(&self.music)
            || changed(&self.headset)
            || changed(&self.tips)
            || changed(&self.controller)
            || changed(&self.rebinding)
    }
}

impl OptionsShown<'_> {
    fn changed(&self) -> bool {
        changed(&self.environments)
            || changed(&self.chosen)
            || changed(&self.own)
            || changed(&self.wood)
            || changed(&self.coordinates)
            || changed(&self.legal_moves)
            || changed(&self.offered)
            || changed(&self.layers)
            || changed(&self.follows)
            || changed(&self.atmospheric)
            || changed(&self.layouts)
            || changed(&self.confirms)
            || changed(&self.reactions)
            || changed(&self.status)
            || changed(&self.friends)
            || changed(&self.talks)
    }
}

/// Whether the menu is drawn again: it opened, closed or changed page, or, while it is open,
/// something a page shows changed. What changes while its slider is dragged waits until that is
/// let go of (a game goes on meanwhile): drawn again, the page would have another in its place.
fn redraw(
    menu: Res<EscapeMenu>,
    watching: Res<WatchStatus>,
    settings: SettingsShown,
    options: OptionsShown,
    sliders: Query<&SliderDragState, With<volume::Volume>>,
    mut due: Local<bool>,
) -> bool {
    *due |= menu.open && (watching.is_changed() || settings.changed() || options.changed());
    let now = menu.is_changed() || (*due && !volume::dragged(&sliders));
    if now {
        *due = false;
    }
    now
}

/// The friends' page's node, apart from the card and the overlay it stands in.
type PageNode<'w, 's> =
    Single<'w, 's, &'static mut Node, (With<FriendsPage>, Without<MenuCard>, Without<MenuOverlay>)>;

/// What a page's items hang from, and where they are scrolled to.
type ItemsNode<'w, 's> = Single<
    'w,
    's,
    (Entity, &'static mut ScrollPosition, &'static mut Node),
    (
        With<MenuItems>,
        Without<MenuCard>,
        Without<MenuOverlay>,
        Without<FriendsPage>,
    ),
>;

/// The parts of the menu a page changes: how wide it is, which part shows, and where its items
/// are scrolled to.
#[derive(SystemParam)]
struct Parts<'w, 's> {
    overlay: Single<'w, 's, &'static mut Node, With<MenuOverlay>>,
    card: Single<'w, 's, &'static mut Node, (With<MenuCard>, Without<MenuOverlay>)>,
    friends: PageNode<'w, 's>,
    items: ItemsNode<'w, 's>,
    foot: Single<'w, 's, Entity, With<MenuFoot>>,
}

/// Shows the menu at its page, or hides it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show(
    mut commands: Commands,
    menu: Res<EscapeMenu>,
    watching: Res<WatchStatus>,
    fonts: Res<UiFonts>,
    settings: SettingsShown,
    options: OptionsShown,
    window: Query<Option<&OnMonitor>, With<PrimaryWindow>>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
    parts: Parts,
    mut drawn: Local<Option<Page>>,
) {
    let Parts {
        mut overlay,
        mut card,
        friends: mut friends_page,
        items: list,
        foot,
    } = parts;
    overlay.display = if menu.open {
        Display::Flex
    } else {
        Display::None
    };
    if !menu.open {
        *drawn = None;
        return;
    }
    let page = menu.page;
    if card.width != px(page.width()) {
        card.width = px(page.width());
    }
    friends_page.display = if page == Page::Friends {
        Display::Flex
    } else {
        Display::None
    };
    let (list, mut scrolled, mut list_node) = list.into_inner();
    // The friends' page scrolls its own list, under its heading, which keeps its room.
    let shrink = if page == Page::Friends { 0.0 } else { 1.0 };
    if list_node.flex_shrink != shrink {
        list_node.flex_shrink = shrink;
    }
    if *drawn != Some(page) {
        scrolled.0 = Vec2::ZERO;
        *drawn = Some(page);
    }
    let f = &*fonts;
    let title = |list: &mut ChildSpawnerCommands, text: &str| {
        list.spawn((
            Text::new(text),
            f.semibold(22.0),
            TextColor(colors::TEXT),
            Node {
                margin: UiRect::bottom(px(6)),
                ..default()
            },
        ));
    };
    commands
        .entity(*foot)
        .despawn_related::<Children>()
        .with_children(|foot| {
            if page.back().is_some() {
                foot.spawn(item(f, "Back", MenuAction::Back));
            }
        });
    let mut list = commands.entity(list);
    list.despawn_related::<Children>();
    match page {
        Page::Graphics => {
            let graphics = settings.graphics.as_deref().copied().unwrap_or_default();
            let limit = settings.frame_time.as_deref().map(|t| frame_pace::fps(*t));
            list.with_children(|list| {
                title(list, "Graphics");
                effects(list, f, graphics, limit);
            });
        }
        Page::KeyBindings => {
            let headset = settings.headset.is_some();
            let (first, second) = key_bindings::GROUPS.split_at(key_bindings::FIRST_COLUMN);
            list.with_children(|list| {
                title(list, "Key Bindings");
                // Two columns side by side where the menu has room, else one under the other.
                list.spawn(Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(28),
                    row_gap: px(10),
                    ..default()
                })
                .with_children(|columns| {
                    let controllers = headset.then_some(&key_bindings::CONTROLLERS);
                    bindings_column(columns, f, controllers.into_iter().chain(first));
                    bindings_column(columns, f, second.iter());
                });
            });
        }
        Page::Controller => {
            let bound = settings.controller.as_deref().cloned().unwrap_or_default();
            let rebinding = settings.rebinding.as_deref().cloned().unwrap_or_default();
            let family = settings.pad.as_deref().and_then(|p| p.family);
            list.with_children(|list| {
                title(list, "Controller");
                controller_rows(list, f, &bound, &rebinding, family);
            });
        }
        Page::Settings => {
            let display = settings
                .display
                .as_deref()
                .copied()
                .unwrap_or(DisplaySettings {
                    fullscreen: true,
                    resolution: None,
                });
            let monitor = display::current_monitor(&window, &monitors);
            let clock = settings.clock.as_deref().is_none_or(|c| c.0);
            let banners = settings.banners.as_deref().is_none_or(|b| b.0);
            let links = settings.links.as_deref().filter(|l| l.shown).map(|l| l.on);
            let pace = settings
                .pace
                .as_deref()
                .map_or(crate::pace::Pace::default(), |p| p.0);
            let ambience = settings
                .ambience
                .as_deref()
                .map_or_else(Default::default, |a| a.0);
            let music = (
                settings.music.as_deref().copied().unwrap_or_default().0,
                settings.volume.as_deref().copied().unwrap_or_default(),
            );
            let headset = (settings.headset.as_deref())
                .map(|_| settings.tips.as_deref().copied().unwrap_or_default());
            list.with_children(|list| {
                title(list, "Settings");
                self::settings(
                    list,
                    f,
                    display,
                    monitor,
                    (clock, banners, links, pace, ambience, music),
                    headset,
                );
            });
        }
        Page::GameOptions => {
            list.with_children(|list| {
                title(list, "Game Options");
                reaction_rows(list, f, options.reactions.as_deref(), &watching);
                game_options(list, f, &options);
            });
        }
        Page::Profile => {
            list.with_children(|list| {
                title(list, "Profile");
                profile(list, f, &options);
            });
        }
        Page::Friends => {
            list.with_children(|list| title(list, "Friends"));
        }
        Page::Menu => {
            list.with_children(|list| {
                match watching.table.as_ref() {
                    Some(table) => {
                        list.spawn((
                            Text::new(plain_name(&table.info.name)),
                            f.semibold(18.0),
                            TextColor(colors::TEXT),
                        ));
                        // A test room has no code anybody could join by.
                        if !table.test_room() {
                            list.spawn(Node {
                                column_gap: px(10),
                                align_items: AlignItems::Center,
                                margin: UiRect::bottom(px(6)),
                                ..default()
                            })
                            .with_children(|row| {
                                row.spawn(line(
                                    f.regular(15.0),
                                    colors::MUTED,
                                    &room_line(&table.room_code),
                                ));
                                let copy = if menu.copied { "Copied" } else { "Copy" };
                                row.spawn(labelled(
                                    f.semibold(13.0),
                                    copy,
                                    MenuAction::CopyRoom,
                                    menu.copied,
                                    Node {
                                        padding: UiRect::axes(px(10), px(4)),
                                        border_radius: BorderRadius::all(px(6)),
                                        ..default()
                                    },
                                ));
                            });
                        }
                    }
                    None => title(list, "Menu"),
                }
                let resign = may_resign(&watching);
                for (label, action) in items(watching.is_watching(), resign) {
                    match action {
                        Some(MenuAction::Resign) => resigning(list, f, &watching.resign),
                        Some(action) => {
                            list.spawn(item(f, label, action));
                        }
                        None => {
                            list.spawn(greyed(f, label));
                        }
                    }
                }
                list.spawn(version_line(f));
            });
        }
    }
}

/// How the room code reads at the head of the menu.
fn room_line(code: &str) -> String {
    format!("Room {code}")
}

/// *Resign*, as far as it has gone: asked whether the player is sure, sent, or refused.
fn resigning(list: &mut ChildSpawnerCommands, f: &UiFonts, resign: &Resign) {
    match resign {
        Resign::Confirming => {
            list.spawn(line(f.semibold(15.0), colors::TEXT, "Give up the game?"));
            list.spawn(grid()).with_children(|row| {
                row.spawn(choice(f, "Resign", MenuAction::Resign, false, cell()));
                row.spawn(choice(
                    f,
                    "Keep playing",
                    MenuAction::KeepPlaying,
                    false,
                    cell(),
                ));
            });
        }
        Resign::Sent => {
            list.spawn(greyed(f, "Resigning…"));
        }
        Resign::No | Resign::Failed(_) => {
            if let Resign::Failed(problem) = resign {
                list.spawn(line(f.regular(14.0), colors::WARN, &problem.message()));
            }
            list.spawn(item(f, "Resign", MenuAction::Resign));
        }
    }
}

/// A column of the key bindings' groups: half the page, or all of it where two do not fit.
fn bindings_column<'a>(
    columns: &mut ChildSpawnerCommands,
    f: &UiFonts,
    groups: impl Iterator<Item = &'a Group>,
) {
    columns
        .spawn((
            BindingsColumn,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                flex_grow: 1.0,
                flex_basis: px(BINDINGS_COLUMN),
                ..default()
            },
        ))
        .with_children(|column| {
            for group in groups {
                bindings(column, f, group);
            }
        });
}

/// A column of the key bindings.
#[derive(Component)]
struct BindingsColumn;

/// A group of the key bindings: its heading, and a line for each, what is pressed beside what
/// it does.
fn bindings(list: &mut ChildSpawnerCommands, f: &UiFonts, group: &Group) {
    list.spawn(heading(f, group.name));
    for binding in group.bindings {
        list.spawn(Node {
            column_gap: px(12),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(binding.keys),
                f.semibold(14.0),
                TextColor(colors::TEXT),
                Node {
                    width: px(170),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            row.spawn((
                Text::new(binding.does),
                f.regular(14.0),
                TextColor(colors::TEXT),
                Node {
                    flex_shrink: 1.0,
                    ..default()
                },
            ));
        });
    }
}

/// *Game Options*' first rows, in a game with reactions: when the player is asked about each of
/// theirs, a row for each occasion, the other players two to a line.
fn reaction_rows(
    list: &mut ChildSpawnerCommands,
    f: &UiFonts,
    reactions: Option<&Reactions>,
    watching: &WatchStatus,
) {
    let Some(reactions) = reactions else {
        return;
    };
    if let Some(problem) = &reactions.problem {
        let words = format!("Not changed: {}", problem.message());
        list.spawn(line(f.regular(14.0), colors::WARN, &words));
    }
    let Some(settings) = reactions.shown(watching) else {
        return;
    };
    list.spawn(heading(f, "Reactions"));
    list.spawn(line(
        f.regular(14.0),
        colors::MUTED,
        "What you may do on another player's turn. It is passed for you unless you ask to be \
         asked.",
    ));
    for ability in &settings.abilities {
        let name = crate::chat::clean(&ability.name, 60);
        let name = if ability.held {
            name
        } else {
            format!("{name}  ·  not yours yet")
        };
        list.spawn(line(f.semibold(16.0), colors::TEXT, &name));
        if !ability.text.is_empty() {
            let text = crate::chat::cut(&ability.text, 220);
            list.spawn(line(f.regular(13.0), colors::MUTED, &text));
        }
        let button = |p: &mut ChildSpawnerCommands, occasion: Occasion, node: Node| {
            let on = settings.on(&ability.id, occasion);
            let words = reactions::row(occasion, &settings.others, on);
            let action = MenuAction::Reaction(ability.id.clone(), occasion);
            p.spawn(choice(f, &words, action, on, node));
        };
        button(list, Occasion::Aimed, item_node());
        button(list, Occasion::Anybody, item_node());
        if !settings.others.is_empty() {
            list.spawn(line(
                f.regular(13.0),
                colors::MUTED,
                "Or only after what these do:",
            ));
            list.spawn(grid()).with_children(|grid| {
                for other in &settings.others {
                    button(grid, Occasion::Seat(other.seat), cell());
                }
            });
        }
    }
}

/// *Game Options*: where the table stands (as the game suggests, or a place of the player's
/// own), the board's wood, what is made of a piece's awakening, and what the table shows: of those
/// three, only what the board watched has any use for (`TableOptions`).
fn game_options(list: &mut ChildSpawnerCommands, f: &UiFonts, shown: &OptionsShown) {
    let own = shown.own.as_deref().and_then(|o| o.0.as_deref());
    list.spawn(heading(f, "Place"));
    list.spawn(choice(
        f,
        "As the game suggests",
        MenuAction::Place(None),
        own.is_none(),
        item_node(),
    ));
    list.spawn(grid()).with_children(|grid| {
        for place in shown.environments.iter().flat_map(|e| e.0.iter()) {
            grid.spawn(choice(
                f,
                &place.name,
                MenuAction::Place(Some(place.id.clone())),
                own == Some(place.id.as_str()),
                cell(),
            ));
        }
    });
    let offered = shown.offered.as_deref().copied().unwrap_or_default();
    let wood = shown.wood.as_deref().map(|w| w.0);
    if offered.wood {
        list.spawn(heading(f, "Board"));
        list.spawn(grid()).with_children(|grid| {
            for each in crate::look::BOARD_WOODS {
                grid.spawn(choice(
                    f,
                    &crate::wood_choice::label(each),
                    MenuAction::Wood(each),
                    wood == Some(each),
                    cell(),
                ));
            }
        });
    }
    if let Some(follows) = shown.follows.as_deref() {
        list.spawn(heading(f, "Camera"));
        list.spawn(choice(
            f,
            crate::follow::row(follows.0),
            MenuAction::CameraFollows,
            follows.0,
            item_node(),
        ));
    }
    if let Some(on) = shown.atmospheric.as_deref().filter(|_| offered.awakening) {
        list.spawn(heading(f, "Awakenings"));
        list.spawn(choice(
            f,
            crate::awakening::row(on.0),
            MenuAction::Atmospheric,
            on.0,
            item_node(),
        ));
    }
    if let Some(confirms) = shown.confirms.as_deref() {
        list.spawn(heading(f, "Opponents"));
        list.spawn(choice(
            f,
            crate::banners::confirm_row(confirms.0),
            MenuAction::ConfirmTurns,
            confirms.0,
            item_node(),
        ));
    }
    let toggles: Vec<Toggle> = Toggle::ALL
        .into_iter()
        .filter(|t| match t {
            Toggle::Coordinates => offered.coordinates,
            Toggle::LegalMoves => offered.legal_moves,
        })
        .collect();
    if !toggles.is_empty() {
        list.spawn(heading(f, "The table"));
    }
    for toggle in toggles {
        let on = toggles::is_on(
            toggle,
            shown.coordinates.as_deref(),
            shown.legal_moves.as_deref(),
        );
        list.spawn(choice(
            f,
            &toggle.row(on),
            MenuAction::Toggle(toggle),
            on,
            item_node(),
        ));
    }
    let layers = shown.layers.as_deref();
    let offered = layers.map_or(&[][..], |l| l.offered.as_slice());
    let layouts = shown.layouts.as_deref();
    let laid = layouts.map_or(&[][..], |l| l.offered.as_slice());
    if !offered.is_empty() || !laid.is_empty() {
        list.spawn(heading(f, "The map"));
    }
    for label in laid {
        let on = layouts.is_some_and(|l| l.lays(label));
        list.spawn(choice(
            f,
            &crate::other_layout::row(label, on),
            MenuAction::OtherLayout(label.clone()),
            on,
            item_node(),
        ));
    }
    for label in offered {
        let on = layers.is_some_and(|l| l.shows(label));
        list.spawn(choice(
            f,
            &layer_row(label, on),
            MenuAction::Layer(label.clone()),
            on,
            item_node(),
        ));
    }
}

/// A row of *Game Options* that shows or hides a picture board's layers of a label.
fn layer_row(label: &str, on: bool) -> String {
    format!("{label}: {}", if on { "Shown" } else { "Hidden" })
}

/// *Profile*: who plays here, and for an account its friends.
fn profile(list: &mut ChildSpawnerCommands, f: &UiFonts, shown: &OptionsShown) {
    let status = shown.status.as_deref();
    let snapshot = status.and_then(|s| match &s.connection {
        Connection::Ready(snap) => Some(snap),
        _ => None,
    });
    let Some(snap) = snapshot else {
        list.spawn(line(f.regular(15.0), colors::MUTED, "Not connected."));
        list.spawn(greyed(f, "Friends"));
        return;
    };
    let server = status.map_or("", |s| s.server.as_str());
    match &snap.account {
        Some(account) => {
            let who = if account.name() == account.handle {
                account.handle.clone()
            } else {
                format!("{} ({})", account.name(), account.handle)
            };
            list.spawn(line(
                f.semibold(15.0),
                colors::TEXT,
                &format!("Signed in as {who}"),
            ));
            list.spawn(line(f.regular(14.0), colors::MUTED, server));
            let waiting = shown.friends.as_deref().map_or(0, |friends| {
                friends.waiting()
                    + friends
                        .list
                        .as_ref()
                        .zip(shown.talks.as_deref())
                        .map_or(0, |(l, talks)| talks.waiting(l))
            });
            let label = match waiting {
                0 => "Friends".to_string(),
                n => format!("Friends  ·  {n} waiting"),
            };
            list.spawn(item(f, &label, MenuAction::Friends));
        }
        None => {
            list.spawn(line(f.semibold(15.0), colors::TEXT, "Playing as a guest"));
            list.spawn(line(f.regular(14.0), colors::MUTED, server));
            list.spawn(greyed(f, "Friends"));
            list.spawn(line(
                f.regular(14.0),
                colors::MUTED,
                "Friends, messages and calls need an account: log out, then log in.",
            ));
        }
    }
}

/// The settings' items: fullscreen or not, and the resolutions this monitor offers (`monitor`:
/// its size and modes, when known), in two columns under the desktop's own; the other rows,
/// and the pages under it. In a `headset`, what is only of use there.
fn settings(
    list: &mut ChildSpawnerCommands,
    f: &UiFonts,
    display: DisplaySettings,
    monitor: Option<((u32, u32), Vec<bevy::window::VideoMode>)>,
    (clock, banners, links, pace, ambience, (music, loud)): (
        bool,
        bool,
        Option<bool>,
        crate::pace::Pace,
        crate::ambience::Level,
        (bool, MusicVolume),
    ),
    headset: Option<ActionTips>,
) {
    let flat = headset.is_none();
    list.spawn(choice(
        f,
        if display.fullscreen {
            "Fullscreen: On"
        } else {
            "Fullscreen: Off"
        },
        MenuAction::Fullscreen,
        display.fullscreen,
        item_node(),
    ));
    list.spawn(heading(f, "Resolution"));
    let (size, modes) = monitor.map_or((None, Vec::new()), |(s, m)| (Some(s), m));
    let own = match (display.fullscreen, size) {
        (true, Some(size)) => format!("Desktop ({})", display::label(size)),
        (true, None) => "Desktop".to_string(),
        (false, _) => "Any size".to_string(),
    };
    list.spawn(choice(
        f,
        &own,
        MenuAction::Resolution(None),
        display.resolution.is_none(),
        item_node(),
    ));
    list.spawn(grid()).with_children(|grid| {
        for (size, usable) in display::offered(size, &modes, display.fullscreen) {
            let label = display::label(size);
            if usable {
                grid.spawn(choice(
                    f,
                    &label,
                    MenuAction::Resolution(Some(size)),
                    display.resolution == Some(size),
                    cell(),
                ));
            } else {
                grid.spawn(greyed_in(f, &label, cell()));
            }
        }
    });
    list.spawn(choice(
        f,
        if clock {
            "Chess clock: On"
        } else {
            "Chess clock: Off"
        },
        MenuAction::ChessClock,
        clock,
        item_node(),
    ));
    list.spawn(choice(
        f,
        if banners {
            "Banners (turns, moves, phases): On"
        } else {
            "Banners (turns, moves, phases): Off"
        },
        MenuAction::Banners,
        banners,
        item_node(),
    ));
    list.spawn(choice(
        f,
        &format!("Move pace: {}", pace.label()),
        MenuAction::MovePace,
        pace != crate::pace::Pace::Off,
        item_node(),
    ));
    list.spawn(choice(
        f,
        &format!("Ambience: {}", ambience.label()),
        MenuAction::Ambience,
        ambience != crate::ambience::Level::Off,
        item_node(),
    ));
    list.spawn(choice(
        f,
        if music { "Music: On" } else { "Music: Off" },
        MenuAction::Music,
        music,
        item_node(),
    ));
    volume::row(list, f, music, loud);
    // Only where links can be opened here, and the run may change it.
    if let Some(on) = links {
        list.spawn(choice(
            f,
            if on {
                "Open game links: On"
            } else {
                "Open game links: Off"
            },
            MenuAction::OpenLinks,
            on,
            item_node(),
        ));
    }
    if let Some(tips) = headset {
        list.spawn(choice(
            f,
            &format!("Action tooltips: {}", tips.label()),
            MenuAction::ActionTips,
            tips != ActionTips::Off,
            item_node(),
        ));
    }
    // A headset's cameras are its own, and none of the page means anything there; the HUD is
    // the headset's alone.
    if flat {
        list.spawn(item(f, "Graphics", MenuAction::Graphics));
    } else {
        list.spawn(greyed(f, "Graphics"));
        list.spawn(item(f, "Adjust HUD", MenuAction::AdjustHud));
    }
    list.spawn(item(f, "Key Bindings", MenuAction::KeyBindings));
    // A headset's controllers are the runtime's to give out.
    if flat {
        list.spawn(item(f, "Controller", MenuAction::Controller));
    }
}

/// The line over the *Controller* page's rows. There is always one: a line that came and went
/// would move the rows from under the pointer, which the directional pad leaves on one of them.
fn controller_says(rebinding: &Rebinding) -> (Color, String) {
    match (rebinding.action, rebinding.refused) {
        (Some(action), _) => (
            colors::TEXT,
            format!(
                "{}: press its button, or the directional pad to leave it.",
                action.does()
            ),
        ),
        (None, Some(gamepad::Needed(action))) => (
            colors::WARN,
            format!(
                "That button is needed for \u{201c}{}\u{201d}: give that another first.",
                action.does()
            ),
        ),
        (None, None) => (
            colors::MUTED,
            "Choose what a button does, then press the button for it.".into(),
        ),
    }
}

/// How wide a column of the controller's page is at the least: two side by side where the menu
/// has room.
const CONTROLLER_COLUMN: f32 = 360.0;

/// *Controller*: each action beside the button that does it, which a click chooses another for;
/// what the sticks and the directional pad do; and how the sticks feel.
fn controller_rows(
    list: &mut ChildSpawnerCommands,
    f: &UiFonts,
    bound: &Controller,
    rebinding: &Rebinding,
    family: Option<gamepad::Family>,
) {
    if family.is_none() {
        list.spawn(line(
            f.regular(14.0),
            colors::MUTED,
            "No controller is connected. One held by Steam reaches a game only when Steam starts it.",
        ));
    }
    let family = family.unwrap_or_default();
    let (color, words) = controller_says(rebinding);
    list.spawn(line(f.semibold(14.0), color, &words));
    let columns = Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(28),
        row_gap: px(6),
        ..default()
    };
    let column = || Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(6),
        flex_grow: 1.0,
        flex_basis: px(CONTROLLER_COLUMN),
        ..default()
    };
    list.spawn(columns).with_children(|columns| {
        columns.spawn(column()).with_children(|column| {
            column.spawn(heading(f, "Buttons"));
            for action in gamepad::Action::ALL {
                let waits = rebinding.action == Some(action);
                let button = bound.button(action);
                let label = match button {
                    _ if waits => "Press a button\u{2026}",
                    Some(button) => button.label(family),
                    None => "None",
                };
                let change = MenuAction::Gamepad(gamepad::Change::Button(action));
                controller_row(column, f, action.does(), label, change, waits);
            }
        });
        columns.spawn(column()).with_children(|column| {
            let on = |on: bool| if on { "On" } else { "Off" };
            column.spawn(heading(f, "Sticks"));
            for (does, value, change, lit) in [
                (
                    "Camera speed",
                    bound.camera.label(),
                    gamepad::Change::CameraSpeed,
                    false,
                ),
                (
                    "Invert camera up and down",
                    on(bound.invert),
                    gamepad::Change::Invert,
                    bound.invert,
                ),
                (
                    "Swap the sticks",
                    on(bound.swap),
                    gamepad::Change::Swap,
                    bound.swap,
                ),
            ] {
                controller_row(column, f, does, value, MenuAction::Gamepad(change), lit);
            }
            column.spawn(heading(f, "Always there"));
            for (keys, does) in gamepad::always(bound, family) {
                column
                    .spawn(Node {
                        column_gap: px(12),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn((
                            Text::new(keys),
                            f.semibold(14.0),
                            TextColor(colors::TEXT),
                            Node {
                                width: px(110),
                                flex_shrink: 0.0,
                                ..default()
                            },
                        ));
                        row.spawn((
                            Text::new(does),
                            f.regular(14.0),
                            TextColor(colors::TEXT),
                            Node {
                                flex_shrink: 1.0,
                                ..default()
                            },
                        ));
                    });
            }
            column.spawn(item(
                f,
                "Reset to defaults",
                MenuAction::Gamepad(gamepad::Change::Reset),
            ));
        });
    });
}

/// A row of the controller's page: what is done, and beside it the button or the value a click
/// changes.
fn controller_row(
    column: &mut ChildSpawnerCommands,
    f: &UiFonts,
    does: &str,
    value: &str,
    action: MenuAction,
    lit: bool,
) {
    column
        .spawn(Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(12),
            ..default()
        })
        .with_children(|row| {
            row.spawn(line(f.regular(14.0), colors::TEXT, does));
            row.spawn(labelled(
                f.semibold(14.0),
                value,
                action,
                lit,
                Node {
                    width: px(170),
                    flex_shrink: 0.0,
                    padding: UiRect::axes(px(10), px(5)),
                    border_radius: BorderRadius::all(px(6)),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ));
        });
}

/// How a setting's value reads on its row.
fn value(setting: Setting, g: &Graphics) -> &'static str {
    let on = |on: bool| if on { "On" } else { "Off" };
    match setting {
        Setting::AmbientOcclusion => match g.ambient_occlusion {
            AmbientOcclusion::Off => "Off",
            AmbientOcclusion::Low => "Low",
            AmbientOcclusion::High => "High",
        },
        Setting::AntiAliasing => match g.anti_aliasing {
            AntiAliasing::Off => "Off",
            AntiAliasing::Fxaa => "FXAA",
            AntiAliasing::Smaa => "SMAA",
            AntiAliasing::Taa => "TAA",
            AntiAliasing::Msaa => "MSAA 4×",
        },
        Setting::DepthOfField => on(g.depth_of_field),
        Setting::Bloom => on(g.bloom),
        Setting::Shadows => match g.shadows {
            Shadows::Off => "Off",
            Shadows::Low => "Low",
            Shadows::Medium => "Medium",
            Shadows::High => "High",
        },
        Setting::ContactShadows => on(g.contact_shadows),
        Setting::StillPieces => on(g.still_pieces),
    }
}

/// A row's name.
fn name(setting: Setting) -> &'static str {
    match setting {
        Setting::AmbientOcclusion => "Ambient occlusion",
        Setting::AntiAliasing => "Anti-aliasing",
        Setting::DepthOfField => "Depth of field",
        Setting::Bloom => "Bloom",
        Setting::Shadows => "Shadows",
        Setting::ContactShadows => "Contact shadows",
        Setting::StillPieces => "Still pieces",
    }
}

/// The frame limit as it reads: a number, or the monitor's pace.
fn limit_label(fps: u32) -> String {
    match fps {
        0 => "Frame limit: Monitor".to_string(),
        n => format!("Frame limit: {n}"),
    }
}

/// The graphics page's rows: each effect, and the frame limit (`limit`, none known: left out),
/// one line each. A row that is on is lit; ambient occlusion is greyed with MSAA, which it
/// cannot go with.
fn effects(list: &mut ChildSpawnerCommands, f: &UiFonts, g: Graphics, limit: Option<u32>) {
    for setting in [
        Setting::AmbientOcclusion,
        Setting::AntiAliasing,
        Setting::DepthOfField,
        Setting::Bloom,
        Setting::Shadows,
        Setting::ContactShadows,
        Setting::StillPieces,
    ] {
        if setting == Setting::AmbientOcclusion && !g.can_occlude() {
            list.spawn(greyed(f, "Ambient occlusion: Off (not with MSAA)"));
            continue;
        }
        let label = format!("{}: {}", name(setting), value(setting, &g));
        let lit = value(setting, &g) != "Off";
        list.spawn(choice(
            f,
            &label,
            MenuAction::Effect(setting),
            lit,
            item_node(),
        ));
    }
    if let Some(fps) = limit {
        list.spawn(choice(
            f,
            &limit_label(fps),
            MenuAction::FrameLimit,
            false,
            item_node(),
        ));
    }
}

fn color_items(mut items: Query<(&MenuItem, &Hovered, &mut BackgroundColor), Changed<Hovered>>) {
    for (item, hovered, mut bg) in &mut items {
        bg.0 = match (item.chosen, hovered.0) {
            (true, false) => colors::CHOSEN,
            (true, true) => colors::CHOSEN_HOVER,
            (false, false) => colors::BUTTON,
            (false, true) => colors::BUTTON_HOVER,
        };
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::environment::{self, Environment};

    fn app() -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<WatchStatus>()
            .init_resource::<EscapeMenu>()
            .init_resource::<Signing>()
            .insert_resource(DisplaySettings {
                fullscreen: true,
                resolution: None,
            })
            .insert_resource(Graphics::default())
            .insert_resource(FrameTime::from_fps(60))
            .insert_resource(Screen::Main)
            .insert_resource(LoginScreen::new("127.0.0.1:8080", true))
            .insert_resource(ServerStatus {
                server: "http://127.0.0.1:8080".into(),
                connection: Connection::Connecting,
                notices: vec![],
                retry_in: None,
            })
            .init_resource::<OpenAtStart>()
            .add_message::<AppExit>()
            .add_systems(
                Update,
                (
                    open_at_start,
                    toggle_on_escape,
                    close_off_the_main_screen.run_if(resource_changed::<Screen>),
                    close_once_resigned,
                )
                    .chain(),
            );
        (app, requests)
    }

    /// The controller's page has its line whatever there is to say: were one added as a button
    /// is refused, the rows would move and the next press reach none of them.
    #[test]
    fn the_controllers_page_always_has_its_line() {
        let (click, chat) = (gamepad::Action::Click, gamepad::Action::Chat);
        let mut said = Vec::new();
        for (action, refused) in [
            (None, None),
            (Some(chat), None),
            (None, Some(gamepad::Needed(click))),
        ] {
            let (_, words) = controller_says(&Rebinding { action, refused });
            assert!(!words.is_empty() && !words.contains('\n'), "{words:?}");
            said.push(words);
        }
        assert!(said[1].contains(chat.does()) && said[2].contains(click.does()));
    }

    /// The menu drawn as well: its parts spawned, and drawn again as it changes.
    pub fn drawn() -> (App, std::sync::mpsc::Receiver<Request>) {
        let (mut app, requests) = app();
        app.insert_resource(UiFonts::for_test())
            .add_systems(Startup, spawn_menu)
            .add_systems(Update, show.run_if(redraw).after(close_once_resigned));
        app.update();
        (app, requests)
    }

    #[test]
    fn a_page_given_at_start_opens_once_the_main_screen_is_connected() {
        let (mut app, _requests) = app();
        app.insert_resource(OpenAtStart(Some(Page::KeyBindings)));
        app.update();
        assert!(
            !app.world().resource::<EscapeMenu>().open,
            "not connected yet"
        );
        app.world_mut().resource_mut::<ServerStatus>().connection = ready(None);
        app.update();
        let menu = app.world().resource::<EscapeMenu>();
        assert_eq!((menu.open, menu.page), (true, Page::KeyBindings));
        // Once: back through its pages and closed, it stays closed.
        for _ in 0..3 {
            press_escape(&mut app);
        }
        assert!(!app.world().resource::<EscapeMenu>().open);
        app.update();
        assert!(!app.world().resource::<EscapeMenu>().open);

        // The friends' page: an account's, else Profile, which says why.
        for (account, page) in [(Some("me"), Page::Friends), (None, Page::Profile)] {
            let (mut fresh, _requests) = self::app();
            fresh.insert_resource(OpenAtStart(Some(Page::Friends)));
            fresh.world_mut().resource_mut::<ServerStatus>().connection = ready(account);
            fresh.update();
            let menu = fresh.world().resource::<EscapeMenu>();
            assert_eq!((menu.open, menu.page), (true, page));
        }
        assert_eq!(Page::named("options"), Some(Page::GameOptions));
        assert_eq!(Page::named("nowhere"), None);
        for (name, page) in Page::NAMED {
            assert_eq!(Page::named(name), Some(page));
        }
    }

    fn press_escape(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::Escape);
        keys.clear();
    }

    fn watch_a_room(app: &mut App) {
        app.world_mut().resource_scope(|world, net: Mut<Net>| {
            let mut watching = world.resource_mut::<WatchStatus>();
            crate::net::watch(
                &net,
                &mut watching,
                crate::net::Target::Room("ABC123".into()),
            );
        });
    }

    /// A game opened in the room, with the given status, this client holding its first seat or
    /// only watching.
    fn opened(app: &mut App, status: &str, seated: bool) {
        watch_a_room(app);
        let mut table = crate::table::Table::new(crate::net::tests::opened());
        table.state.status = status.into();
        for seat in &mut table.game.seats {
            seat.yours = seated && seat.seat == 1;
        }
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
    }

    fn open(app: &App) -> bool {
        app.world().resource::<EscapeMenu>().open
    }

    fn page(app: &App) -> Page {
        app.world().resource::<EscapeMenu>().page
    }

    fn choose(app: &mut App, action: MenuAction) {
        let item = app
            .world_mut()
            .spawn(Action::Menu(action))
            .observe(on_item)
            .id();
        app.world_mut().trigger(Activate { entity: item });
    }

    /// What the menu shows, in order.
    pub(crate) fn texts(app: &mut App) -> Vec<String> {
        let mut found = Vec::new();
        let world = app.world_mut();
        let root = world
            .query_filtered::<Entity, With<MenuCard>>()
            .single(world)
            .unwrap();
        fn walk(world: &World, at: Entity, found: &mut Vec<String>) {
            if world
                .get::<Node>(at)
                .is_some_and(|n| n.display == Display::None)
            {
                return;
            }
            if let Some(text) = world.get::<Text>(at) {
                found.push(text.0.clone());
            }
            if let Some(children) = world.get::<Children>(at) {
                for child in children.iter() {
                    walk(world, child, found);
                }
            }
        }
        walk(world, root, &mut found);
        found
    }

    /// A seat's card open beside the status board is closed before the menu opens.
    #[test]
    fn escape_closes_a_seats_card_before_it_opens_the_menu() {
        let (mut app, _requests) = app();
        let mut cards = SeatCards::default();
        cards.toggle("ABC123", 1);
        app.insert_resource(cards)
            .insert_resource(Reading::on_screen("ABC123", 1));
        press_escape(&mut app);
        assert!(!open(&app), "the card closes, and nothing else");
        assert_eq!(app.world().resource::<SeatCards>().open_in("ABC123"), None);
        app.insert_resource(Reading::default());
        press_escape(&mut app);
        assert!(open(&app), "no card is on the screen any more");
        // With the menu open, Esc is the menu's, whatever lies under it.
        app.insert_resource(Reading::on_screen("ABC123", 1));
        press_escape(&mut app);
        assert!(!open(&app));
    }

    #[test]
    fn escape_opens_the_menu_over_a_game_or_the_main_screen_and_closes_it() {
        let (mut app, _requests) = app();
        press_escape(&mut app);
        assert!(open(&app), "on the main screen");
        press_escape(&mut app);
        assert!(!open(&app));
        watch_a_room(&mut app);
        press_escape(&mut app);
        assert!(open(&app));
        assert!(!closed(Some(app.world().resource::<EscapeMenu>())));
        press_escape(&mut app);
        assert!(!open(&app));
        assert!(closed(None), "an app with no menu is never held up by one");
    }

    #[test]
    fn not_on_the_login_screen() {
        let (mut app, _requests) = app();
        *app.world_mut().resource_mut::<Screen>() = Screen::Login;
        press_escape(&mut app);
        assert!(!open(&app));
    }

    /// Esc in a real text field, Bevy's own, which lets go of the keyboard by itself on Esc and
    /// passes the key on, gives the field up and does nothing else, over a game and in the menu;
    /// the next Esc opens the menu, or goes back a page. So does the password's field, ours.
    #[test]
    fn escape_in_a_text_field_only_gives_the_field_up() {
        use bevy::input::keyboard::{Key, KeyboardInput};
        use bevy::input::{ButtonState, InputPlugin};
        use bevy::input_focus::{FocusedInput, InputDispatchPlugin};
        use bevy::picking::events::{PointerRelease, PointerState};
        use bevy::ui::UiScale;
        use bevy::ui_widgets::{TextInput, TextInputPlugin};
        use bevy::window::Ime;

        let (mut app, _requests) = app();
        // The keys as the window sends them, sent on to what has the keyboard, and Bevy's field.
        app.add_plugins((InputPlugin, InputDispatchPlugin, TextInputPlugin))
            .init_resource::<InputFocus>()
            .init_resource::<PointerState>()
            .init_resource::<UiScale>()
            .add_message::<Ime>()
            .add_message::<PointerRelease>();
        take_escape_first(&mut app);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        // How many times the field was told of an Esc pressed: it collapses its selection then.
        #[derive(Resource, Default)]
        struct Told(u32);
        app.init_resource::<Told>();
        let field = app
            .world_mut()
            .spawn(TextInput)
            .observe(
                |input: On<FocusedInput<KeyboardInput>>, mut told: ResMut<Told>| {
                    if input.input.key_code == KeyCode::Escape && input.input.state.is_pressed() {
                        told.0 += 1;
                    }
                },
            )
            .id();
        let password = app.world_mut().spawn(crate::sign_in::Field).id();
        let escape = |app: &mut App| {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                app.world_mut().write_message(KeyboardInput {
                    key_code: KeyCode::Escape,
                    logical_key: Key::Escape,
                    state,
                    text: None,
                    repeat: false,
                    window,
                });
                app.update();
            }
        };
        let focused = |app: &App| app.world().resource::<InputFocus>().get();
        let page = |app: &App| {
            let menu = app.world().resource::<EscapeMenu>();
            menu.open.then_some(menu.page)
        };
        watch_a_room(&mut app);

        app.insert_resource(InputFocus::from_entity(field));
        escape(&mut app);
        assert_eq!(focused(&app), None, "the field gave the keyboard up");
        assert_eq!(app.world().resource::<Told>().0, 1, "told of its Esc");
        assert_eq!(page(&app), None, "and nothing else: the menu stays closed");
        escape(&mut app);
        assert_eq!(page(&app), Some(Page::Menu), "the next Esc opens it");

        // In the menu, on the friends' page: the field is let go of, and the page stays.
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Friends);
        for typing in [field, password] {
            app.insert_resource(InputFocus::from_entity(typing));
            escape(&mut app);
            assert_eq!(focused(&app), None);
            assert_eq!(page(&app), Some(Page::Friends), "the page stays");
        }
        escape(&mut app);
        assert_eq!(
            page(&app),
            Some(Page::Profile),
            "the next Esc goes back a page"
        );
    }

    #[test]
    fn resume_closes_the_menu_and_the_game_goes_on() {
        let (mut app, requests) = app();
        watch_a_room(&mut app);
        app.world_mut().resource_mut::<EscapeMenu>().open = true;
        requests.try_iter().count();
        choose(&mut app, MenuAction::Resume);
        assert!(!open(&app));
        assert!(app.world().resource::<WatchStatus>().is_watching());
        assert!(
            requests.try_recv().is_err(),
            "nothing is asked of the server"
        );
    }

    #[test]
    fn main_menu_leaves_the_game_for_the_main_screen() {
        let (mut app, requests) = app();
        watch_a_room(&mut app);
        app.world_mut().resource_mut::<EscapeMenu>().open = true;
        requests.try_iter().count();
        choose(&mut app, MenuAction::MainMenu);
        assert!(!open(&app));
        assert!(!app.world().resource::<WatchStatus>().is_watching());
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            asked.contains(&Request::Connect),
            "the lists are read again: {asked:?}"
        );
    }

    pub(crate) fn ready(account: Option<&str>) -> Connection {
        Connection::Ready(crate::net::session::Snapshot {
            server: "http://127.0.0.1:8080".into(),
            version: "1".into(),
            api_version: "1.7.0".into(),
            defs: vec![],
            games: vec![],
            own: vec![],
            account: account.map(|handle| crate::net::session::Account {
                handle: handle.into(),
                display_name: String::new(),
                must_change_password: false,
            }),
            session_ended: false,
        })
    }

    #[test]
    fn logout_ends_the_account_and_goes_to_the_login_screen() {
        let (mut app, requests) = app();
        watch_a_room(&mut app);
        app.world_mut().resource_mut::<ServerStatus>().connection = ready(Some("ana"));
        requests.try_iter().count();
        choose(&mut app, MenuAction::Logout);
        assert_eq!(*app.world().resource::<Screen>(), Screen::Login);
        assert!(!app.world().resource::<WatchStatus>().is_watching());
        let asked: Vec<Request> = requests.try_iter().collect();
        let sign_out = asked.iter().position(|r| *r == Request::SignOut);
        let probe = asked
            .iter()
            .position(|r| matches!(r, Request::Probe { .. }));
        assert!(
            sign_out.is_some() && sign_out < probe,
            "signed out before the server is checked again: {asked:?}"
        );
        assert!(asked.contains(&Request::Remember {
            server: false,
            auto_login: false
        }));
        assert!(!app.world().resource::<LoginScreen>().auto_login);
        let form = app.world().resource::<Signing>().form.clone().unwrap();
        assert_eq!(form.handle, "ana", "the username is filled in again");
    }

    #[test]
    fn settings_change_the_display_with_the_menu_open_and_keep_it() {
        let (mut app, requests) = app();
        press_escape(&mut app);
        choose(&mut app, MenuAction::Settings);
        assert!(open(&app));
        assert_eq!(page(&app), Page::Settings);

        choose(&mut app, MenuAction::Fullscreen);
        choose(&mut app, MenuAction::Resolution(Some((1600, 900))));
        assert!(open(&app), "still open to choose more");
        assert_eq!(
            *app.world().resource::<DisplaySettings>(),
            DisplaySettings {
                fullscreen: false,
                resolution: Some((1600, 900)),
            }
        );
        let asked: Vec<Request> = requests.try_iter().collect();
        assert_eq!(
            asked.last(),
            Some(&Request::RememberDisplay {
                fullscreen: false,
                resolution: Some((1600, 900)),
            })
        );

        // Esc goes back to the menu, then closes it; it opens again at the menu.
        press_escape(&mut app);
        assert!(open(&app));
        assert_eq!(page(&app), Page::Menu);
        choose(&mut app, MenuAction::Settings);
        choose(&mut app, MenuAction::Back);
        assert_eq!(page(&app), Page::Menu);
        press_escape(&mut app);
        assert!(!open(&app));
        app.world_mut().resource_mut::<EscapeMenu>().page = Page::Settings;
        press_escape(&mut app);
        assert_eq!(page(&app), Page::Menu, "opened at the menu");
    }

    fn graphics(app: &App) -> Graphics {
        *app.world().resource::<Graphics>()
    }

    #[test]
    fn graphics_are_a_page_of_settings_that_esc_goes_back_through() {
        let (mut app, _requests) = app();
        press_escape(&mut app);
        choose(&mut app, MenuAction::Settings);
        choose(&mut app, MenuAction::Graphics);
        assert_eq!(page(&app), Page::Graphics);
        press_escape(&mut app);
        assert!(open(&app));
        assert_eq!(page(&app), Page::Settings, "back a page");
        choose(&mut app, MenuAction::Graphics);
        choose(&mut app, MenuAction::Back);
        assert_eq!(page(&app), Page::Settings, "the page's Back");
        press_escape(&mut app);
        assert_eq!(page(&app), Page::Menu);
    }

    /// Each page opens from the one before it, and Esc goes back through them, a page at a time,
    /// to the menu's first, then closes it.
    #[test]
    fn every_page_opens_and_esc_goes_back_through_it() {
        let (mut app, _requests) = drawn();
        let pages = [
            (
                vec![MenuAction::Settings, MenuAction::KeyBindings],
                Page::KeyBindings,
            ),
            (vec![MenuAction::GameOptions], Page::GameOptions),
            (
                vec![MenuAction::Profile, MenuAction::Friends],
                Page::Friends,
            ),
        ];
        for (path, at) in pages {
            press_escape(&mut app);
            assert!(open(&app));
            for action in path {
                choose(&mut app, action);
            }
            app.update();
            assert_eq!(page(&app), at);
            let mut back = Vec::new();
            while open(&app) {
                back.push(page(&app));
                press_escape(&mut app);
            }
            let expected: Vec<Page> = std::iter::successors(Some(at), |p| p.back()).collect();
            assert_eq!(back, expected, "back from {at:?}");
        }
    }

    #[test]
    fn a_row_steps_to_its_next_value_at_once_and_is_kept() {
        let (mut app, requests) = app();
        requests.try_iter().count();
        choose(&mut app, MenuAction::Effect(Setting::Bloom));
        choose(&mut app, MenuAction::Effect(Setting::AmbientOcclusion));
        choose(&mut app, MenuAction::Effect(Setting::Shadows));
        let g = graphics(&app);
        assert!(!g.bloom);
        assert_eq!(
            g.ambient_occlusion,
            AmbientOcclusion::Off,
            "High, then round"
        );
        assert_eq!(g.shadows, Shadows::High);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert_eq!(asked.len(), 3);
        assert_eq!(
            asked.last(),
            Some(&Request::RememberGraphics {
                graphics: g,
                keep: HeldOff::default()
            })
        );
    }

    #[test]
    fn a_run_that_holds_an_effect_off_keeps_what_was_kept_of_it_until_its_row_is_clicked() {
        let (mut app, requests) = app();
        app.insert_resource(HeldOff {
            bloom: true,
            depth_of_field: true,
        });
        app.world_mut().resource_mut::<Graphics>().bloom = false;
        requests.try_iter().count();
        let kept = |asked: &Request| {
            matches!(
                asked,
                Request::RememberGraphics {
                    keep: HeldOff { bloom: true, .. },
                    ..
                }
            )
        };
        // Another row: bloom stays off in the run, and what is kept of it is left alone.
        choose(&mut app, MenuAction::Effect(Setting::Shadows));
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(kept(&asked[0]), "{asked:?}");
        assert!(!graphics(&app).bloom);
        // The Bloom row: a choice, written.
        choose(&mut app, MenuAction::Effect(Setting::Bloom));
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(!kept(&asked[0]), "{asked:?}");
        assert!(graphics(&app).bloom);
        // And from then on every row writes it.
        choose(&mut app, MenuAction::Effect(Setting::Shadows));
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(!kept(&asked[0]), "{asked:?}");
        // Depth of field, held off by `--no-dof`, is its own: still left alone, until its row.
        let sharp = |asked: &Request| {
            matches!(
                asked,
                Request::RememberGraphics {
                    keep: HeldOff {
                        depth_of_field: true,
                        ..
                    },
                    ..
                }
            )
        };
        assert!(sharp(&asked[0]), "{asked:?}");
        choose(&mut app, MenuAction::Effect(Setting::DepthOfField));
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(!sharp(&asked[0]), "{asked:?}");
    }

    #[test]
    fn msaa_turns_ambient_occlusion_off_and_the_row_says_so() {
        let (mut app, _requests) = app();
        choose(&mut app, MenuAction::Effect(Setting::AntiAliasing));
        let g = graphics(&app);
        assert_eq!(g.anti_aliasing, AntiAliasing::Msaa);
        assert_eq!(g.ambient_occlusion, AmbientOcclusion::Off);
        choose(&mut app, MenuAction::Effect(Setting::AmbientOcclusion));
        assert_eq!(
            graphics(&app).ambient_occlusion,
            AmbientOcclusion::Off,
            "not offered with MSAA"
        );
        assert_eq!(value(Setting::AntiAliasing, &g), "MSAA 4×");
    }

    #[test]
    fn the_chess_clock_is_left_out_and_put_back_and_kept() {
        let (mut app, requests) = app();
        app.insert_resource(ChessClockOn(true));
        requests.try_iter().count();
        choose(&mut app, MenuAction::ChessClock);
        assert!(!app.world().resource::<ChessClockOn>().0);
        choose(&mut app, MenuAction::ChessClock);
        assert!(app.world().resource::<ChessClockOn>().0);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(
                asked[..],
                [
                    Request::RememberChessClock(false),
                    Request::RememberChessClock(true)
                ]
            ),
            "{asked:?}"
        );
    }

    #[test]
    fn in_a_headset_what_an_action_does_is_told_elsewhere_or_nowhere_and_that_is_kept() {
        let (mut app, requests) = drawn();
        press_escape(&mut app);
        choose(&mut app, MenuAction::Settings);
        app.update();
        let row =
            |app: &mut App| (texts(app).into_iter()).find(|t| t.starts_with("Action tooltips"));
        assert_eq!(row(&mut app), None, "of no use at a window");
        app.insert_resource(HeadsetRun);
        app.init_resource::<ActionTips>();
        app.update();
        requests.try_iter().count();
        for (label, word) in [
            ("Near me", "across"),
            ("Across the board", "off"),
            ("Off", "near"),
        ] {
            let said = format!("Action tooltips: {label}");
            assert_eq!(row(&mut app), Some(said));
            choose(&mut app, MenuAction::ActionTips);
            app.update();
            assert!(matches!(
                requests.try_iter().last(),
                Some(Request::RememberActionTips(kept)) if kept == word
            ));
        }
    }

    #[test]
    fn banners_are_turned_off_and_on_and_kept() {
        let (mut app, requests) = app();
        app.insert_resource(BannersOn(true));
        requests.try_iter().count();
        choose(&mut app, MenuAction::Banners);
        assert!(!app.world().resource::<BannersOn>().0);
        choose(&mut app, MenuAction::Banners);
        assert!(app.world().resource::<BannersOn>().0);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(
                asked[..],
                [
                    Request::RememberBanners(false),
                    Request::RememberBanners(true)
                ]
            ),
            "{asked:?}"
        );
    }

    #[test]
    fn game_options_turn_the_camera_following_off_and_on_and_keep_it() {
        let (mut app, requests) = drawn();
        app.insert_resource(CameraFollows(true));
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        let shown = texts(&mut app);
        assert!(
            shown.contains(&"Camera Follows Opponents: On".to_string()),
            "{shown:?}"
        );
        requests.try_iter().count();
        choose(&mut app, MenuAction::CameraFollows);
        app.update();
        assert!(!app.world().resource::<CameraFollows>().0);
        let shown = texts(&mut app);
        assert!(
            shown.contains(&"Camera Follows Opponents: Off".to_string()),
            "{shown:?}"
        );
        choose(&mut app, MenuAction::CameraFollows);
        assert!(app.world().resource::<CameraFollows>().0);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(
                asked[..],
                [
                    Request::RememberCameraFollows(false),
                    Request::RememberCameraFollows(true)
                ]
            ),
            "{asked:?}"
        );
    }

    #[test]
    fn game_options_turn_the_stage_for_what_awakens_off_and_on_and_keep_it() {
        let (mut app, requests) = drawn();
        app.insert_resource(Atmospheric(true));
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        let has = |app: &mut App, row: &str| texts(app).contains(&row.to_string());
        assert!(has(&mut app, "Atmospheric Awakening: On"));
        requests.try_iter().count();
        choose(&mut app, MenuAction::Atmospheric);
        app.update();
        assert!(!app.world().resource::<Atmospheric>().0);
        assert!(has(&mut app, "Atmospheric Awakening: Off"));
        choose(&mut app, MenuAction::Atmospheric);
        assert!(app.world().resource::<Atmospheric>().0);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(
                asked[..],
                [
                    Request::RememberAtmosphericAwakening(false),
                    Request::RememberAtmosphericAwakening(true)
                ]
            ),
            "{asked:?}"
        );
        // Where nothing of the game watched awakens, there is no such row.
        app.insert_resource(TableOptions {
            awakening: false,
            ..TableOptions::default()
        });
        app.update();
        app.update();
        assert!(!has(&mut app, "Atmospheric Awakening: On"));
    }

    #[test]
    fn game_options_turn_confirming_the_others_turns_on_and_off_and_keep_it() {
        let (mut app, requests) = drawn();
        app.insert_resource(ConfirmTurns(false));
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        let row = "Confirm Opponents Actions: Off".to_string();
        assert!(texts(&mut app).contains(&row), "{:?}", texts(&mut app));
        requests.try_iter().count();
        choose(&mut app, MenuAction::ConfirmTurns);
        app.update();
        let row = "Confirm Opponents Actions: On".to_string();
        assert!(texts(&mut app).contains(&row), "{:?}", texts(&mut app));
        choose(&mut app, MenuAction::ConfirmTurns);
        assert!(!app.world().resource::<ConfirmTurns>().0);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(
                asked[..],
                [
                    Request::RememberConfirmTurns(true),
                    Request::RememberConfirmTurns(false)
                ]
            ),
            "{asked:?}"
        );
    }

    #[test]
    fn the_frame_limit_steps_and_is_kept() {
        let (mut app, requests) = app();
        requests.try_iter().count();
        choose(&mut app, MenuAction::FrameLimit);
        assert_eq!(
            *app.world().resource::<FrameTime>(),
            FrameTime::from_fps(120)
        );
        choose(&mut app, MenuAction::FrameLimit);
        assert_eq!(*app.world().resource::<FrameTime>(), FrameTime(None));
        let asked: Vec<Request> = requests.try_iter().collect();
        assert_eq!(
            asked,
            [Request::RememberMaxFps(120), Request::RememberMaxFps(0)]
        );
        assert_eq!(limit_label(0), "Frame limit: Monitor");
        assert_eq!(limit_label(60), "Frame limit: 60");
    }

    #[test]
    fn every_row_reads_as_a_name_and_a_value() {
        let g = Graphics::default();
        let row = |s| format!("{}: {}", name(s), value(s, &g));
        assert_eq!(row(Setting::AmbientOcclusion), "Ambient occlusion: High");
        assert_eq!(row(Setting::AntiAliasing), "Anti-aliasing: TAA");
        assert_eq!(row(Setting::DepthOfField), "Depth of field: On");
        assert_eq!(row(Setting::Bloom), "Bloom: On");
        assert_eq!(row(Setting::Shadows), "Shadows: Medium");
        assert_eq!(row(Setting::ContactShadows), "Contact shadows: On");
    }

    #[test]
    fn quit_ends_the_app() {
        let (mut app, _requests) = app();
        choose(&mut app, MenuAction::Quit);
        app.update();
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn what_is_greyed_in_a_game_and_on_the_main_screen() {
        let greyed = |in_game, resign| -> Vec<&str> {
            items(in_game, resign)
                .iter()
                .filter(|(_, a)| a.is_none())
                .map(|(n, _)| *n)
                .collect()
        };
        assert_eq!(greyed(true, true), Vec::<&str>::new());
        assert_eq!(
            greyed(true, false),
            ["Resign"],
            "watching, or the game over"
        );
        assert_eq!(greyed(false, false), ["Main Menu", "Resign"]);
        assert!(items(false, false).iter().any(|(n, _)| *n == "Logout"));
    }

    #[test]
    fn the_menu_ends_with_the_version() {
        let (mut app, _requests) = drawn();
        assert!(crate::version::shown_in(app.world_mut()).is_empty());
        press_escape(&mut app);
        app.update();
        assert_eq!(
            crate::version::shown_in(app.world_mut()),
            [crate::version::SHOWN]
        );
    }

    /// In a game the menu is headed by its name and room code, with *Copy*; not on the main
    /// screen.
    #[test]
    fn the_room_code_heads_the_menu_in_a_game_and_is_copied() {
        let (mut app, _requests) = drawn();
        press_escape(&mut app);
        let shown = texts(&mut app);
        assert_eq!(shown.first().map(String::as_str), Some("Menu"));
        assert!(!shown.iter().any(|t| t.starts_with("Room ")), "{shown:?}");
        press_escape(&mut app);

        opened(&mut app, "active", true);
        press_escape(&mut app);
        let shown = texts(&mut app);
        let table = app.world().resource::<WatchStatus>().table.clone().unwrap();
        assert_eq!(shown[0], plain_name(&table.info.name));
        assert_eq!(shown[1], room_line(&table.room_code));
        assert_eq!(shown[2], "Copy");
        assert_eq!(room_line("ABC123"), "Room ABC123");

        // No clipboard here (a test never touches the desktop's): nothing is said to be copied.
        choose(&mut app, MenuAction::CopyRoom);
        app.update();
        assert!(!app.world().resource::<EscapeMenu>().copied);
        assert_eq!(texts(&mut app)[2], "Copy");
        // Once copied, it says so until the menu changes page.
        app.world_mut().resource_mut::<EscapeMenu>().copied = true;
        app.update();
        assert_eq!(texts(&mut app)[2], "Copied");
        choose(&mut app, MenuAction::Settings);
        assert!(!app.world().resource::<EscapeMenu>().copied);
    }

    /// *Resign* asks first; *Keep playing* takes it back, and the second *Resign* sends it. The
    /// menu closes once the game has ended.
    #[test]
    fn resign_asks_first_then_sends_and_the_menu_closes_on_the_end() {
        let (mut app, requests) = drawn();
        opened(&mut app, "active", true);
        press_escape(&mut app);
        assert!(texts(&mut app).contains(&"Resign".to_string()));
        requests.try_iter().count();

        choose(&mut app, MenuAction::Resign);
        app.update();
        assert_eq!(
            app.world().resource::<WatchStatus>().resign,
            Resign::Confirming
        );
        assert!(texts(&mut app).contains(&"Give up the game?".to_string()));
        assert!(texts(&mut app).contains(&"Keep playing".to_string()));
        assert_eq!(requests.try_iter().count(), 0, "nothing sent yet");
        choose(&mut app, MenuAction::KeepPlaying);
        app.update();
        assert_eq!(app.world().resource::<WatchStatus>().resign, Resign::No);

        choose(&mut app, MenuAction::Resign);
        choose(&mut app, MenuAction::Resign);
        app.update();
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(&asked[..], [Request::Resign { player_name, .. }] if !player_name.is_empty()),
            "{asked:?}"
        );
        assert!(open(&app), "open while it is on its way");
        assert!(texts(&mut app).contains(&"Resigning…".to_string()));

        let mut watching = app.world_mut().resource_mut::<WatchStatus>();
        watching.table.as_mut().unwrap().state.status = "finished".into();
        app.update();
        assert!(!open(&app), "closed on the game's end");
    }

    /// Greyed where there is no seat to resign: watching, or the game over.
    #[test]
    fn resign_is_greyed_without_a_seat_in_a_game_being_played() {
        for (status, seated) in [("active", false), ("finished", true)] {
            let (mut app, requests) = drawn();
            opened(&mut app, status, seated);
            requests.try_iter().count();
            choose(&mut app, MenuAction::Resign);
            assert_eq!(app.world().resource::<WatchStatus>().resign, Resign::No);
            assert_eq!(requests.try_iter().count(), 0);
            assert!(!may_resign(app.world().resource::<WatchStatus>()));
        }
    }

    fn with_options(app: &mut App) {
        app.init_resource::<Environments>()
            .insert_resource(Chosen(environment::DEFAULT.into()))
            .init_resource::<Own>()
            .init_resource::<BoardWood>()
            .init_resource::<ShowCoordinates>()
            .init_resource::<ShowLegalMoves>();
    }

    /// In a game with reactions, *Game Options* reads when the player is asked about them as it
    /// opens, and a row changes it, here at once and at the server.
    #[test]
    fn game_options_choose_when_reactions_are_asked_about() {
        let (mut app, requests) = drawn();
        app.add_plugins(crate::reactions::ReactionsPlugin);
        with_options(&mut app);
        opened(&mut app, "active", true);
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        app.update();
        assert!(
            requests
                .try_iter()
                .any(|r| matches!(r, Request::Reactions { change: None, .. })),
            "read as the page opens"
        );
        let settings = serde_json::from_str(
            r#"{"abilities": [{"id": "nap", "name": "Nap", "text": "Sleep.", "held": true}],
                "targeted": true, "others": [{"seat": 2, "label": "South", "name": "Ann"}]}"#,
        )
        .unwrap();
        app.world_mut()
            .resource_mut::<Reactions>()
            .arrived(false, Ok(settings));
        app.update();
        let row = |app: &mut App, words: &str| {
            let all = texts(app);
            assert!(all.iter().any(|t| t == words), "{words}: {all:?}");
        };
        row(&mut app, "Nap");
        row(&mut app, "South: Off");
        choose(
            &mut app,
            MenuAction::Reaction("nap".into(), Occasion::Seat(2)),
        );
        app.update();
        row(&mut app, "South: On");
        let sent = requests.try_iter().find_map(|r| match r {
            Request::Reactions { change, .. } => change,
            _ => None,
        });
        assert_eq!(sent.unwrap().ask_seats, Some(vec![2]));
    }

    /// *Game Options*' rows change the place, kept for the next run (or left to the game again),
    /// the board's wood and what the table shows, and say so at once.
    #[test]
    fn game_options_change_the_place_the_wood_and_what_the_table_shows() {
        let (mut app, requests) = drawn();
        with_options(&mut app);
        app.world_mut().resource_mut::<Environments>().0 = vec![
            Environment {
                id: environment::DEFAULT.into(),
                name: "Table".into(),
                ..Environment::default()
            },
            Environment {
                id: "garden".into(),
                name: "Garden".into(),
                ..Environment::default()
            },
        ];
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        let shown = texts(&mut app);
        for row in [
            "As the game suggests",
            "Table",
            "Garden",
            "Teak",
            "Walnut",
            "Cherry",
            "Coordinates (C): Off",
            "Legal moves (L): Off",
        ] {
            assert!(shown.contains(&row.to_string()), "{row} in {shown:?}");
        }
        requests.try_iter().count();

        choose(&mut app, MenuAction::Place(Some("garden".into())));
        choose(&mut app, MenuAction::Wood("cherry"));
        choose(&mut app, MenuAction::Toggle(Toggle::Coordinates));
        choose(&mut app, MenuAction::Toggle(Toggle::LegalMoves));
        app.update();
        let world = app.world();
        assert_eq!(world.resource::<Chosen>().0, "garden");
        assert_eq!(world.resource::<Own>().0.as_deref(), Some("garden"));
        assert_eq!(world.resource::<BoardWood>().0, "cherry");
        assert!(world.resource::<ShowCoordinates>().0);
        assert!(world.resource::<ShowLegalMoves>().0);
        assert!(open(&app), "still open to choose more");
        let shown = texts(&mut app);
        assert!(
            shown.contains(&"Coordinates (C): On".to_string()),
            "{shown:?}"
        );

        choose(&mut app, MenuAction::Place(None));
        assert_eq!(app.world().resource::<Own>().0, None);
        let asked: Vec<Request> = requests.try_iter().collect();
        assert_eq!(
            asked,
            [
                Request::RememberEnvironment(Some("garden".into())),
                Request::RememberEnvironment(None),
            ],
            "the place is kept; the wood and the toggles are for the run"
        );
    }

    /// A board with no use for the wood, the coordinates or the legal moves lit (a map of stone
    /// whose look says what is lit) has no rows for them, nor a heading over none.
    #[test]
    fn game_options_leave_out_what_the_board_has_no_use_for() {
        let (mut app, _requests) = drawn();
        with_options(&mut app);
        app.insert_resource(TableOptions {
            wood: false,
            coordinates: false,
            legal_moves: false,
            awakening: false,
        });
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        let shown = texts(&mut app);
        assert!(
            shown.contains(&"As the game suggests".to_string()),
            "{shown:?}"
        );
        for gone in [
            "Board",
            "Walnut",
            "The table",
            "Coordinates (C): Off",
            "Legal moves (L): Off",
        ] {
            assert!(!shown.contains(&gone.to_string()), "{gone} in {shown:?}");
        }
        app.insert_resource(TableOptions {
            legal_moves: true,
            ..TableOptions::default()
        });
        app.world_mut().resource_mut::<TableOptions>().coordinates = false;
        app.update();
        let shown = texts(&mut app);
        assert!(
            shown.contains(&"Legal moves (L): Off".to_string()),
            "{shown:?}"
        );
        assert!(
            !shown.contains(&"Coordinates (C): Off".to_string()),
            "{shown:?}"
        );
        assert!(shown.contains(&"Walnut".to_string()), "{shown:?}");
        assert!(
            !shown.contains(&"The map".to_string()),
            "no layers, no heading"
        );
    }

    /// A picture board's layers have a row each under *The map*, which shows or hides them.
    #[test]
    fn game_options_show_and_hide_the_maps_layers() {
        let (mut app, _requests) = drawn();
        with_options(&mut app);
        app.insert_resource(MapLayers {
            offered: vec!["Names".into(), "Marks".into()],
            ..default()
        });
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        let shown = texts(&mut app);
        for row in ["The map", "Names: Shown", "Marks: Shown"] {
            assert!(shown.contains(&row.to_string()), "{row} in {shown:?}");
        }
        choose(&mut app, MenuAction::Layer("Names".into()));
        app.update();
        assert!(!app.world().resource::<MapLayers>().shows("Names"));
        let shown = texts(&mut app);
        assert!(shown.contains(&"Names: Hidden".to_string()), "{shown:?}");
        assert!(shown.contains(&"Marks: Shown".to_string()), "{shown:?}");
    }

    /// A map with another layout has a row for it, by its name, which lays it and is kept.
    #[test]
    fn game_options_lay_a_maps_other_layout_and_keep_it() {
        let (mut app, requests) = drawn();
        app.init_resource::<OtherLayouts>();
        press_escape(&mut app);
        choose(&mut app, MenuAction::GameOptions);
        app.update();
        assert!(!texts(&mut app).contains(&"The map".to_string()));
        app.world_mut().resource_mut::<OtherLayouts>().offered = vec!["Hook First".into()];
        app.update();
        let has = |app: &mut App, row: &str| texts(app).contains(&row.to_string());
        assert!(has(&mut app, "The map") && has(&mut app, "Hook First: Off"));
        requests.try_iter().count();
        choose(&mut app, MenuAction::OtherLayout("Hook First".into()));
        app.update();
        assert!(has(&mut app, "Hook First: On"));
        let asked: Vec<Request> = requests.try_iter().collect();
        assert!(
            matches!(&asked[..], [Request::RememberOtherLayouts(on)] if on == &["Hook First"]),
            "{asked:?}"
        );
    }

    /// *Profile* says who plays; *Friends* opens for an account, and is greyed for a guest.
    #[test]
    fn profile_leads_an_account_to_its_friends_and_greys_them_for_a_guest() {
        let (mut app, _requests) = drawn();
        app.init_resource::<Friends>()
            .init_resource::<TalkSummary>();
        app.world_mut().resource_mut::<ServerStatus>().connection = ready(None);
        press_escape(&mut app);
        choose(&mut app, MenuAction::Profile);
        app.update();
        let shown = texts(&mut app);
        assert!(
            shown.contains(&"Playing as a guest".to_string()),
            "{shown:?}"
        );
        let friends_item = app
            .world_mut()
            .query::<&Action>()
            .iter(app.world())
            .any(|a| *a == Action::Menu(MenuAction::Friends));
        assert!(!friends_item, "greyed: nothing to click");
        assert!(shown.contains(&"Friends".to_string()));

        app.world_mut().resource_mut::<ServerStatus>().connection = ready(Some("ana"));
        app.update();
        let shown = texts(&mut app);
        assert!(shown.contains(&"Signed in as ana".to_string()), "{shown:?}");
        let friends_item = app
            .world_mut()
            .query::<&Action>()
            .iter(app.world())
            .any(|a| *a == Action::Menu(MenuAction::Friends));
        assert!(friends_item);
        choose(&mut app, MenuAction::Friends);
        app.update();
        assert_eq!(page(&app), Page::Friends);
        let shown = texts(&mut app);
        assert_eq!(shown.first().map(String::as_str), Some("Friends"));
        assert_eq!(shown.last().map(String::as_str), Some("Back"));
    }

    #[test]
    fn the_key_bindings_page_lists_every_group() {
        let (mut app, _requests) = drawn();
        press_escape(&mut app);
        choose(&mut app, MenuAction::Settings);
        choose(&mut app, MenuAction::KeyBindings);
        app.update();
        let shown = texts(&mut app);
        for group in key_bindings::GROUPS {
            assert!(shown.contains(&group.name.to_string()), "{}", group.name);
            for binding in group.bindings {
                assert!(shown.contains(&binding.keys.to_string()), "{binding:?}");
            }
        }
        assert!(
            !shown.contains(&key_bindings::CONTROLLERS.name.to_string()),
            "the controllers only in a headset"
        );
        let world = app.world_mut();
        let width = world
            .query_filtered::<&Node, With<MenuCard>>()
            .single(world)
            .map(|n| (n.width, n.max_width))
            .ok();
        assert_eq!(
            width,
            Some((px(Page::KeyBindings.width()), percent(100))),
            "never wider than the window"
        );
        // In two columns, the first's groups and then the second's, whole.
        let columns: Vec<Entity> = world
            .query_filtered::<Entity, With<BindingsColumn>>()
            .iter(world)
            .collect();
        assert_eq!(columns.len(), 2);
        let headings = |world: &World, column: Entity| -> Vec<String> {
            world
                .get::<Children>(column)
                .into_iter()
                .flat_map(|c| c.iter())
                .filter_map(|e| world.get::<Text>(e).map(|t| t.0.clone()))
                .collect()
        };
        let mut both: Vec<Vec<String>> = columns.iter().map(|&c| headings(world, c)).collect();
        both.sort_by_key(|names| {
            key_bindings::GROUPS
                .iter()
                .position(|g| names.first() == Some(&g.name.to_string()))
        });
        let (first, second) = key_bindings::GROUPS.split_at(key_bindings::FIRST_COLUMN);
        let names = |groups: &[key_bindings::Group]| -> Vec<String> {
            groups.iter().map(|g| g.name.to_string()).collect()
        };
        assert_eq!(both, [names(first), names(second)]);
    }

    #[test]
    fn every_page_but_the_first_has_its_back_under_what_scrolls() {
        let (mut app, _requests) = drawn();
        press_escape(&mut app);
        let foot = |app: &mut App| -> Vec<String> {
            let world = app.world_mut();
            let foot = world
                .query_filtered::<Entity, With<MenuFoot>>()
                .single(world)
                .unwrap();
            world
                .get::<Children>(foot)
                .into_iter()
                .flat_map(|c| c.iter())
                .flat_map(|item| {
                    world
                        .get::<Children>(item)
                        .into_iter()
                        .flat_map(|c| c.iter())
                        .filter_map(|e| world.get::<Text>(e).map(|t| t.0.clone()))
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        assert_eq!(foot(&mut app), Vec::<String>::new(), "the menu has none");
        for (path, at) in [
            (vec![MenuAction::Settings], Page::Settings),
            (
                vec![MenuAction::Settings, MenuAction::Graphics],
                Page::Graphics,
            ),
            (
                vec![MenuAction::Settings, MenuAction::KeyBindings],
                Page::KeyBindings,
            ),
            (vec![MenuAction::GameOptions], Page::GameOptions),
            (vec![MenuAction::Profile], Page::Profile),
        ] {
            app.world_mut()
                .resource_mut::<EscapeMenu>()
                .open_at(Page::Menu);
            for action in path {
                choose(&mut app, action);
            }
            app.update();
            assert_eq!(page(&app), at, "{at:?}");
            assert_eq!(foot(&mut app), ["Back"], "{at:?}");
            let shown = texts(&mut app);
            assert_eq!(
                shown.iter().filter(|t| *t == "Back").count(),
                1,
                "{at:?}: one Back"
            );
        }
        // The friends' page scrolls its own list: the heading above it keeps its room.
        let shrink = |app: &mut App| {
            let world = app.world_mut();
            world
                .query_filtered::<&Node, With<MenuItems>>()
                .single(world)
                .map(|n| n.flex_shrink)
                .ok()
        };
        assert_eq!(shrink(&mut app), Some(1.0));
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Friends);
        app.update();
        assert_eq!(foot(&mut app), ["Back"]);
        assert_eq!(shrink(&mut app), Some(0.0));
    }
}
