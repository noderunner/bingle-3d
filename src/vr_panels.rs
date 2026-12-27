//! The panels in a headset, hung in the world (`world_panel.rs`) and pressed with a
//! controller's beam: Bevy UI like the window's, so their buttons are `Button`s and do what
//! they say through `Activate`, as the window's do.
//!
//! - **The menu** opens in front of the player (`vr.rs` opens it, from a controller's menu
//!   button): resume; play the move and go back (as Enter and Backspace); sit at the table
//!   again; whether the legal moves and the coordinates are shown; where what an action button does is
//!   told, if anywhere (`slab_tooltip.rs`); the place; quit.
//! - **The game's panel** (`game_panel.rs`) stands beside the table, at the player's front
//!   left, while a headset's session runs (`InHeadset`): the same panel as the window's,
//!   drawn into the world instead of the window, and back in the window when the session ends. While the
//!   game is played, or whenever the slate in the player's hand is up, it is on that instead (`hand_slate.rs`),
//!   but for a game with a status board.
//!   A bar over its top edge carries it with the beam and a corner beside the bar sizes it
//!   (`panel_grip.rs`): it stays where it was put for the run.
//! - **The escape menu** (`escape_menu.rs`) opens in front of the player (`vr.rs` places it),
//!   from a controller or Esc: the window's own, hung in the world, with nothing dimmed.
//! - **What is spread** (`spread.rs`: the wheels, a pile looked at, a slab, the tablets a choice
//!   offers) opens on a panel of its own in front of the player (`vr.rs` places it) while it is
//!   open: the window's own overlay, darkened as there.
//! - **A banner** (`banners.rs`: the turn passing, the phase changing) hangs over the far side
//!   of the table, above where the screen stands, on a panel of its own shown while it shows:
//!   the screen is not shown during a game.
//! - **The screen**: everything else the window shows (the login screen, the main screen, the
//!   friends' notices) is drawn on a screen before the player, as large as may be read at ease, shown
//!   while they are in the front room (`front_room.rs`): no game is being watched, or its table is not
//!   ready yet. Each of the window's UI roots is given to it while a session runs. The main screen is
//!   laid out for it (`browser/large.rs`).

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::banners::{self, BannerRoot, BannerShowing};
use crate::board::ShowLegalMoves;
use crate::browser::colors;
use crate::coordinates::ShowCoordinates;
use crate::environment::{Chosen, Environments, Own};
use crate::escape_menu::{self, EscapeMenu, MenuOverlay};
use crate::fonts::UiFonts;
use crate::front_room::FrontRoom;
use crate::game_panel::{self, GamePanel};
use crate::hand_slate::{self, HandSlate};
use crate::net::{Net, Request, ServerStatus, WatchStatus, reconnect, stop_watching};
use crate::panel_grip::{self, PanelGripPlugin};
use crate::play;
use crate::slab_buttons::ButtonsOnSlab;
use crate::slab_tooltip::ActionTips;
use crate::spread::{self, Open};
use crate::world_panel::{self, Hung, Look};

pub struct VrPanelsPlugin;

impl Plugin for VrPanelsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PanelGripPlugin)
            .init_resource::<VrMenu>()
            .init_resource::<SitAgain>()
            .init_resource::<InHeadset>()
            .init_resource::<ButtonsOnSlab>()
            .init_resource::<HandSlate>()
            .add_systems(
                Startup,
                (
                    spawn_menu,
                    hang_game_panel,
                    hang_screen,
                    hang_escape_menu,
                    hang_spread,
                    hang_banner,
                ),
            )
            .add_systems(
                Update,
                (
                    show_menu,
                    color_items,
                    move_game_panel.after(hand_slate::Laid).run_if(
                        resource_changed::<InHeadset>
                            .or_eager(resource_exists_and_changed::<game_panel::PanelOnSlate>),
                    ),
                    show_game_panel,
                    (move_to_screen, show_screen).chain(),
                    move_escape_menu.run_if(resource_changed::<InHeadset>),
                    show_escape_menu,
                    move_spread.run_if(resource_changed::<InHeadset>),
                    show_spread,
                    move_banner.run_if(resource_changed::<InHeadset>),
                    show_banner,
                ),
            );
    }
}

/// Whether a headset's session is running (`vr.rs` says): the game's panel is in the world
/// then, and in the window otherwise.
#[derive(Resource, Debug, Default)]
pub struct InHeadset(pub bool);

/// Whether the menu is open.
#[derive(Resource, Debug, Default)]
pub struct VrMenu {
    pub open: bool,
}

/// Asked for, from the menu or a controller: sit at the table again (`vr.rs`).
#[derive(Resource, Debug, Default)]
pub struct SitAgain(pub bool);

/// The panel the menu is shown on, for `vr.rs` to place in front of the player.
#[derive(Component)]
pub struct MenuPanel;

/// The menu: 0.32 by 0.44 metres.
const MENU: Look = Look {
    size: UVec2::new(640, 880),
    scale: 1.0,
    metres: 0.0005,
    background: BACKGROUND,
};

/// The game's panel: as wide as the window's, and tall enough for a lobby, 0.32 by 0.60
/// metres; drawn sharper than the window's, and nothing where the panel does not reach.
const GAME: Look = Look {
    size: UVec2::new(game_panel::WIDTH as u32, 600),
    scale: 2.0,
    metres: 0.001,
    background: Color::NONE,
};

/// Where the game's panel stands: at the front left of a player sat at the table, its top a
/// little above the table top, turned towards them.
fn beside_table() -> Transform {
    let top = 0.42;
    let at = Vec3::new(-0.58, top - GAME.in_world().y / 2.0, 0.32);
    // Where the eyes of someone sat at the table are, about (`vr.rs`).
    let eyes = Vec3::new(0.0, 0.45, 0.75);
    let away = Vec3::new(at.x - eyes.x, 0.0, at.z - eyes.z).normalize();
    // The panel faces its +z, so its −z looks away from the player.
    Transform::from_translation(at).looking_to(away, Vec3::Y)
}

/// The screen: 1.4 by 0.92 metres, about as wide as may be looked over without turning the head far, its
/// type a third larger than a window's of the same size; nothing where the window's UI draws nothing.
pub(crate) const SCREEN: Look = Look {
    size: UVec2::new(1040, 680),
    scale: 2.0,
    metres: 0.00135,
    background: Color::NONE,
};

/// Where the screen stands: beyond where the table is, its middle a little under the eyes of a player sat
/// there, facing them.
fn before_player() -> Transform {
    Transform::from_xyz(0.0, 0.41, -0.5)
}

/// The escape menu's panel: room for its widest page (the key bindings, 640 pixels) and a
/// little about it, and for a tall page, which scrolls; nothing where the menu is not, so most
/// pages are a narrow card in its middle. 0.61 by 0.68 metres.
const ESCAPE: Look = Look {
    size: UVec2::new(680, 760),
    scale: 2.0,
    metres: 0.0009,
    background: Color::NONE,
};

/// The panel the escape menu is shown on, for `vr.rs` to place in front of the player.
#[derive(Component)]
pub struct EscapePanel;

/// What is spread: as the window shows it, a millimetre to two of its pixels, so 0.64 by 0.36
/// metres, opened half a metre ahead; drawn half as fine again.
const SPREAD: Look = Look {
    size: UVec2::new(1280, 720),
    scale: 1.5,
    metres: 0.0005,
    background: BACKGROUND,
};

/// A banner's panel: as wide as the widest, and as tall as one in a look's art with a few lines of
/// the game's words, 0.8 by 0.36 metres; nothing where it is not.
const BANNER: Look = Look {
    size: UVec2::new(800, 360),
    scale: 2.0,
    metres: 0.001,
    background: Color::NONE,
};

/// Where a banner hangs: over the far side of the table, above the board, where the player
/// looks across it. Its top stays where it is however tall the banner is, which hangs from there.
fn over_table() -> Transform {
    Transform::from_xyz(0.0, 0.50 - BANNER.in_world().y / 2.0, -0.55)
}

/// The panel what is spread is shown on, for `vr.rs` to place in front of the player.
#[derive(Component)]
pub struct SpreadPanel;

/// The spread's panel hung in the world.
#[derive(Resource)]
struct SpreadInWorld(Hung);

/// The escape menu hung in the world.
#[derive(Resource)]
struct EscapeInWorld(Hung);

/// The screen hung in the world.
#[derive(Resource)]
struct ScreenInWorld(Hung);

/// The banners' panel hung in the world.
#[derive(Resource)]
struct BannerInWorld(Hung);

/// A UI root of the window's, given to the screen.
#[derive(Component)]
pub(crate) struct OnScreen;

/// The game's panel hung in the world.
#[derive(Resource)]
struct GamePanelInWorld(Hung);

/// The menu hung in the world.
#[derive(Resource)]
struct MenuInWorld(Hung);
/// How far ahead of the eyes the menu opens, and how far below them, in metres.
const AHEAD: f32 = 0.5;
const BELOW: f32 = 0.12;

const BACKGROUND: Color = Color::srgb(0.07, 0.08, 0.10);

/// Where the menu opens, for a head at `head` in the world: ahead of it along the ground, a
/// little below the eyes, upright and facing it.
pub fn place_in_front(head: Transform) -> Transform {
    let ahead = head.rotation * Vec3::NEG_Z;
    let flat = Vec3::new(ahead.x, 0.0, ahead.z)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Z);
    // In the player's own metres, as the head is (`table_size.rs`).
    let at = head.translation + (flat * AHEAD - Vec3::Y * BELOW) * head.scale;
    // The panel faces its +z: towards the head, so its −z looks away.
    Transform::from_translation(at)
        .looking_to(flat, Vec3::Y)
        .with_scale(head.scale)
}

/// What an item does.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
enum Item {
    Resume,
    /// Back to the main screen, as the escape menu's *Main Menu*.
    MainMenu,
    Play,
    Back,
    Sit,
    LegalMoves,
    Coordinates,
    /// The action buttons on the board, in place of what the seats have there (`slab_buttons.rs`).
    Buttons,
    /// The status board on a slate in the left hand (`hand_slate.rs`).
    Slate,
    /// Where what an action button does is told, if anywhere (`slab_tooltip.rs`).
    Tips(ActionTips),
    Place(String),
    Quit,
}

impl Item {
    /// Whether choosing it closes the menu: all but what is turned on and off, or chosen
    /// among others, where the player may want to try another.
    fn closes(&self) -> bool {
        !matches!(
            self,
            Item::LegalMoves
                | Item::Coordinates
                | Item::Buttons
                | Item::Slate
                | Item::Tips(_)
                | Item::Place(_)
        )
    }
}

fn spawn_menu(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    all: Res<Environments>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hung = world_panel::hang(
        &mut commands,
        &mut images,
        &mut meshes,
        &mut materials,
        MENU,
    );
    commands.entity(hung.quad).insert(MenuPanel);
    commands.insert_resource(MenuInWorld(hung));
    let f = &*fonts;
    commands
        .spawn((
            UiTargetCamera(hung.camera),
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(32)),
                row_gap: px(14),
                ..default()
            },
        ))
        .with_children(|menu| {
            menu.spawn(heading(f, "Bingle", 34.0));
            menu.spawn(row()).with_children(|row| {
                row.spawn(item(f, "Resume", Item::Resume));
                row.spawn(item(f, "Main Menu", Item::MainMenu));
            });
            menu.spawn(row()).with_children(|row| {
                row.spawn(item(f, "Play the move", Item::Play));
                row.spawn(item(f, "Go back", Item::Back));
            });
            menu.spawn(row()).with_children(|row| {
                row.spawn(item(f, "Sit at the table again", Item::Sit));
            });
            menu.spawn(heading(f, "Show", 22.0));
            menu.spawn(row()).with_children(|row| {
                row.spawn(item(f, "Legal moves", Item::LegalMoves));
                row.spawn(item(f, "Coordinates", Item::Coordinates));
            });
            menu.spawn(row()).with_children(|row| {
                row.spawn(item(f, "Action buttons", Item::Buttons));
                row.spawn(item(f, "Slate in the hand", Item::Slate));
            });
            menu.spawn(heading(f, "Action tooltips", 22.0));
            menu.spawn(row()).with_children(|row| {
                for tips in ActionTips::ALL {
                    // As wide as its words: they are not as long as each other.
                    row.spawn(item(f, tips.label(), Item::Tips(tips)))
                        .entry::<Node>()
                        .and_modify(|mut node| node.flex_basis = Val::Auto);
                }
            });
            menu.spawn(heading(f, "Place", 22.0));
            menu.spawn(row()).with_children(|row| {
                for environment in &all.0 {
                    row.spawn(item(
                        f,
                        &environment.name,
                        Item::Place(environment.id.clone()),
                    ));
                }
            });
            // Apart from the rest, so that it is not pressed by mistake.
            menu.spawn(Node {
                height: px(24),
                ..default()
            });
            menu.spawn(row()).with_children(|row| {
                row.spawn(item(f, "Quit", Item::Quit));
            });
        });
}

fn hang_game_panel(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hung = world_panel::hang(
        &mut commands,
        &mut images,
        &mut meshes,
        &mut materials,
        GAME,
    );
    commands
        .entity(hung.quad)
        .insert((beside_table(), crate::table_size::AtTheEdge));
    panel_grip::add_grips(
        &mut commands,
        &mut meshes,
        &mut materials,
        hung.quad,
        GAME.in_world(),
    );
    commands.insert_resource(GamePanelInWorld(hung));
}

fn hang_spread(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hung = world_panel::hang(
        &mut commands,
        &mut images,
        &mut meshes,
        &mut materials,
        SPREAD,
    );
    commands.entity(hung.quad).insert(SpreadPanel);
    commands.insert_resource(SpreadInWorld(hung));
}

/// Gives the spread's overlay to its panel while a headset's session runs, and back to the
/// window when it ends.
fn move_spread(
    mut commands: Commands,
    in_headset: Res<InHeadset>,
    hung: Res<SpreadInWorld>,
    overlays: Query<Entity, With<spread::Overlay>>,
) {
    for overlay in &overlays {
        if in_headset.0 {
            commands
                .entity(overlay)
                .insert(UiTargetCamera(hung.0.camera));
        } else {
            commands.entity(overlay).remove::<UiTargetCamera>();
        }
    }
}

fn hang_banner(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hung = world_panel::hang(
        &mut commands,
        &mut images,
        &mut meshes,
        &mut materials,
        BANNER,
    );
    commands.entity(hung.quad).insert(over_table());
    commands.insert_resource(BannerInWorld(hung));
}

/// Gives the banners to their panel while a headset's session runs, along its top, and back to
/// the window's top when it ends.
fn move_banner(
    mut commands: Commands,
    in_headset: Res<InHeadset>,
    hung: Res<BannerInWorld>,
    mut roots: Query<(Entity, &mut Node), With<BannerRoot>>,
) {
    for (root, mut node) in &mut roots {
        if in_headset.0 {
            commands.entity(root).insert(UiTargetCamera(hung.0.camera));
            (node.top, node.bottom) = (px(0), px(0));
            node.align_items = AlignItems::FlexStart;
        } else {
            commands.entity(root).remove::<UiTargetCamera>();
            (node.top, node.bottom) = (px(banners::TOP), Val::Auto);
            node.align_items = AlignItems::Center;
        }
    }
}

/// Shows the banners' panel while one shows, in a headset.
fn show_banner(
    in_headset: Res<InHeadset>,
    showing: Res<BannerShowing>,
    hung: Res<BannerInWorld>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    let shown = in_headset.0 && showing.0;
    world_panel::show(hung.0, shown, &mut cameras, &mut visibilities);
}

/// Shows the spread's panel while something is spread there.
fn show_spread(
    in_headset: Res<InHeadset>,
    open: Option<Res<Open>>,
    hung: Res<SpreadInWorld>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    let shown = in_headset.0 && open.is_some_and(|o| o.shown());
    world_panel::show(hung.0, shown, &mut cameras, &mut visibilities);
}

fn heading(f: &UiFonts, text: &str, size: f32) -> impl Bundle {
    (
        Text::new(text),
        f.semibold(size),
        TextColor(colors::TEXT),
        Pickable::IGNORE,
    )
}

fn row() -> Node {
    Node {
        column_gap: px(14),
        ..default()
    }
}

fn item(f: &UiFonts, label: &str, what: Item) -> impl Bundle {
    (
        what,
        Button,
        Hovered::default(),
        Node {
            // Buttons in a row share it equally; one alone in the column keeps its height.
            flex_basis: px(0),
            flex_grow: 1.0,
            padding: UiRect::axes(px(18), px(14)),
            border_radius: BorderRadius::all(px(10)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(colors::BUTTON),
        observe(on_item),
        children![(
            Text::new(label),
            f.semibold(26.0),
            TextColor(colors::TEXT),
            Pickable::IGNORE,
        )],
    )
}

/// What is shown on and off, and the place, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Settings<'w> {
    legal_moves: ResMut<'w, ShowLegalMoves>,
    coordinates: ResMut<'w, ShowCoordinates>,
    chosen: ResMut<'w, Chosen>,
    own: ResMut<'w, Own>,
    buttons: ResMut<'w, ButtonsOnSlab>,
    slate: ResMut<'w, HandSlate>,
    tips: ResMut<'w, ActionTips>,
}

impl Settings<'_> {
    /// Whether an item is on, or chosen.
    fn is_on(&self, item: &Item) -> bool {
        match item {
            Item::LegalMoves => self.legal_moves.0,
            Item::Coordinates => self.coordinates.0,
            Item::Buttons => self.buttons.0,
            Item::Slate => self.slate.open,
            Item::Tips(tips) => *self.tips == *tips,
            Item::Place(id) => self.chosen.0 == *id,
            _ => false,
        }
    }
}

fn on_item(
    activate: On<Activate>,
    items: Query<&Item>,
    net: Option<Res<Net>>,
    mut watch: ResMut<WatchStatus>,
    mut settings: Settings,
    (mut menu, mut sit, status): (
        ResMut<VrMenu>,
        ResMut<SitAgain>,
        Option<ResMut<ServerStatus>>,
    ),
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(what) = items.get(activate.entity) else {
        return;
    };
    match what {
        Item::Resume => {}
        Item::MainMenu => {
            if let (Some(net), Some(mut status)) = (&net, status)
                && watch.is_watching()
            {
                // As the escape menu's: stop watching, and read the server's lists again.
                stop_watching(net, &mut watch);
                reconnect(net, &mut status);
            }
        }
        Item::Play => {
            if let Some(net) = &net {
                play::submit(net, &mut watch);
            }
        }
        Item::Back => play::back(&mut watch),
        Item::Sit => sit.0 = true,
        Item::LegalMoves => settings.legal_moves.0 = !settings.legal_moves.0,
        Item::Coordinates => settings.coordinates.0 = !settings.coordinates.0,
        Item::Buttons => settings.buttons.0 = !settings.buttons.0,
        Item::Slate => settings.slate.open = !settings.slate.open,
        Item::Tips(tips) => {
            *settings.tips = *tips;
            if let Some(net) = &net {
                net.send(Request::RememberActionTips(tips.word()));
            }
        }
        Item::Place(id) => {
            let Settings { own, chosen, .. } = &mut settings;
            crate::environment_choice::choose(Some(id), own, chosen, net.as_deref());
        }
        Item::Quit => {
            exit.write(AppExit::Success);
        }
    }
    if what.closes() {
        menu.open = false;
    }
}

fn hang_screen(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hung = world_panel::hang(
        &mut commands,
        &mut images,
        &mut meshes,
        &mut materials,
        SCREEN,
    );
    commands
        .entity(hung.quad)
        .insert((before_player(), crate::table_size::AtTheEdge));
    commands.insert_resource(ScreenInWorld(hung));
}

fn hang_escape_menu(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hung = world_panel::hang(
        &mut commands,
        &mut images,
        &mut meshes,
        &mut materials,
        ESCAPE,
    );
    commands.entity(hung.quad).insert(EscapePanel);
    commands.insert_resource(EscapeInWorld(hung));
}

/// Gives the escape menu to its panel while a headset's session runs, with nothing dimmed
/// about it, and back to the window when it ends.
fn move_escape_menu(
    mut commands: Commands,
    in_headset: Res<InHeadset>,
    hung: Res<EscapeInWorld>,
    mut overlays: Query<(Entity, &mut BackgroundColor), With<MenuOverlay>>,
) {
    for (overlay, mut background) in &mut overlays {
        if in_headset.0 {
            commands
                .entity(overlay)
                .insert(UiTargetCamera(hung.0.camera));
            background.0 = Color::NONE;
        } else {
            commands.entity(overlay).remove::<UiTargetCamera>();
            background.0 = escape_menu::DIM;
        }
    }
}

/// Shows the escape menu in the world while it is open there.
fn show_escape_menu(
    in_headset: Res<InHeadset>,
    escape: Res<EscapeMenu>,
    hung: Res<EscapeInWorld>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    let shown = in_headset.0 && escape.open;
    world_panel::show(hung.0, shown, &mut cameras, &mut visibilities);
}

/// The window's UI roots that are not given anywhere yet: all but the game's panel, the
/// escape menu, what is spread and what is already in the world.
type WindowRoots = (
    With<Node>,
    Without<ChildOf>,
    Without<UiTargetCamera>,
    Without<GamePanel>,
    Without<MenuOverlay>,
    Without<spread::Overlay>,
    Without<BannerRoot>,
);

/// Gives the window's UI to the screen while a headset's session runs (a root made later
/// too), and back to the window when it ends.
fn move_to_screen(
    mut commands: Commands,
    in_headset: Res<InHeadset>,
    hung: Res<ScreenInWorld>,
    window_roots: Query<Entity, WindowRoots>,
    on_screen: Query<Entity, With<OnScreen>>,
) {
    if in_headset.0 {
        for root in &window_roots {
            commands
                .entity(root)
                .insert((UiTargetCamera(hung.0.camera), OnScreen));
        }
    } else if in_headset.is_changed() {
        for root in &on_screen {
            commands.entity(root).remove::<(UiTargetCamera, OnScreen)>();
        }
    }
}

/// Shows the screen in the world while it has the window's UI and no game is watched, or its table is still
/// being set.
fn show_screen(
    in_headset: Res<InHeadset>,
    watching: Res<WatchStatus>,
    room: Option<Res<FrontRoom>>,
    hung: Res<ScreenInWorld>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    let waits = room.is_some_and(|r| r.covers);
    let shown = in_headset.0 && (waits || !watching.is_watching());
    world_panel::show(hung.0, shown, &mut cameras, &mut visibilities);
}

/// Shows the menu while it is open.
fn show_menu(
    menu: Res<VrMenu>,
    hung: Res<MenuInWorld>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    world_panel::show(hung.0, menu.open, &mut cameras, &mut visibilities);
}

/// Gives the game's panel to the world while a headset's session runs, and back to the
/// window when it ends; but while it is on the slate in a hand, which takes it (`hand_slate.rs`).
fn move_game_panel(
    mut commands: Commands,
    in_headset: Res<InHeadset>,
    slate: Option<Res<game_panel::PanelOnSlate>>,
    hung: Res<GamePanelInWorld>,
    panels: Query<Entity, With<GamePanel>>,
) {
    if slate.is_some_and(|s| s.0) {
        return;
    }
    for panel in &panels {
        if in_headset.0 {
            commands.entity(panel).insert(UiTargetCamera(hung.0.camera));
        } else {
            commands.entity(panel).remove::<UiTargetCamera>();
        }
    }
}

/// Shows the game's panel in the world while it is there and a game is being watched, but while
/// it stands aside (`game_panel::Aside`) or is on the slate in a hand (`game_panel::PanelOnSlate`).
fn show_game_panel(
    in_headset: Res<InHeadset>,
    watching: Res<WatchStatus>,
    (aside, slate): (
        Option<Res<game_panel::Aside>>,
        Option<Res<game_panel::PanelOnSlate>>,
    ),
    hung: Res<GamePanelInWorld>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    let aside = aside.is_some_and(|a| a.0) || slate.is_some_and(|s| s.0);
    let shown = in_headset.0 && watching.is_watching() && !aside;
    world_panel::show(hung.0, shown, &mut cameras, &mut visibilities);
}

fn color_items(settings: Settings, mut items: Query<(&Item, &Hovered, &mut BackgroundColor)>) {
    for (item, hovered, mut bg) in &mut items {
        let color = match (settings.is_on(item), hovered.0) {
            (true, false) => colors::CHOSEN,
            (true, true) => colors::CHOSEN_HOVER,
            (false, false) => colors::BUTTON,
            (false, true) => colors::BUTTON_HOVER,
        };
        if bg.0 != color {
            bg.0 = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Request;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn the_game_panel_stands_at_the_front_left_turned_to_the_player() {
        let at = beside_table();
        assert!(at.translation.x < -0.4 && at.translation.z > 0.0);
        // Its top a little above the table top, and upright.
        let top = at.translation.y + GAME.in_world().y / 2.0;
        assert!((0.3..0.5).contains(&top));
        assert!(close(at.rotation * Vec3::Y, Vec3::Y));
        // Its face towards the eyes, along the ground.
        let face = at.rotation * Vec3::Z;
        let to_eyes = (Vec3::new(0.0, 0.45, 0.75) - at.translation) * Vec3::new(1.0, 0.0, 1.0);
        assert!(face.dot(to_eyes.normalize()) > 0.999);
    }

    #[test]
    fn the_window_s_ui_goes_to_the_screen_in_a_headset_and_comes_back() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<InHeadset>()
            .add_systems(Update, move_to_screen);
        let camera = app.world_mut().spawn_empty().id();
        let quad = app.world_mut().spawn_empty().id();
        app.insert_resource(ScreenInWorld(Hung { camera, quad }));
        let world = app.world_mut();
        let login = world.spawn(Node::default()).id();
        let inner = world.spawn((Node::default(), ChildOf(login))).id();
        let game = world.spawn((Node::default(), GamePanel)).id();
        let escape = world.spawn((Node::default(), MenuOverlay)).id();
        let spread = world.spawn((Node::default(), spread::Overlay)).id();
        let elsewhere = world.spawn_empty().id();
        let menu = world
            .spawn((Node::default(), UiTargetCamera(elsewhere)))
            .id();
        app.update();
        let target = |app: &App, e| app.world().get::<UiTargetCamera>(e).map(|t| t.0);
        assert_eq!(target(&app, login), None, "not in a headset");

        app.world_mut().resource_mut::<InHeadset>().0 = true;
        app.update();
        assert_eq!(target(&app, login), Some(camera));
        assert_eq!(target(&app, inner), None, "only roots");
        assert_eq!(target(&app, game), None, "the game's panel has its own");
        assert_eq!(target(&app, escape), None, "and so has the escape menu");
        assert_eq!(target(&app, spread), None, "and what is spread");
        assert_eq!(target(&app, menu), Some(elsewhere));
        // A root made later goes there too.
        let later = app.world_mut().spawn(Node::default()).id();
        app.update();
        assert_eq!(target(&app, later), Some(camera));

        app.world_mut().resource_mut::<InHeadset>().0 = false;
        app.update();
        assert_eq!(target(&app, login), None);
        assert_eq!(target(&app, later), None);
        assert_eq!(target(&app, menu), Some(elsewhere));
    }

    #[test]
    fn what_is_spread_has_its_own_panel_in_a_headset_shown_while_it_is_open() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<InHeadset>()
            .init_resource::<Open>()
            .add_systems(
                Update,
                (
                    move_spread.run_if(resource_changed::<InHeadset>),
                    show_spread,
                ),
            );
        let camera = app.world_mut().spawn(Camera::default()).id();
        let quad = app.world_mut().spawn(Visibility::Hidden).id();
        app.insert_resource(SpreadInWorld(Hung { camera, quad }));
        let overlay = app
            .world_mut()
            .spawn((Node::default(), spread::Overlay))
            .id();
        let shown = |app: &App| {
            (
                app.world().get::<Camera>(camera).unwrap().is_active,
                *app.world().get::<Visibility>(quad).unwrap(),
            )
        };
        app.update();
        assert!(app.world().get::<UiTargetCamera>(overlay).is_none());

        app.world_mut().resource_mut::<InHeadset>().0 = true;
        app.update();
        assert_eq!(
            app.world().get::<UiTargetCamera>(overlay).map(|t| t.0),
            Some(camera)
        );
        assert_eq!(
            shown(&app),
            (false, Visibility::Hidden),
            "nothing is spread"
        );
        app.world_mut().resource_mut::<Open>().0 = Some(spread::Spread {
            who: "test",
            title: String::new(),
            items: vec![spread::Item::default()],
            paint: Color::WHITE,
            leave: None,
            any_click_ends: true,
            tray: false,
        });
        app.update();
        assert_eq!(shown(&app), (true, Visibility::Visible));
        app.world_mut().resource_mut::<Open>().0 = None;
        app.update();
        assert_eq!(shown(&app), (false, Visibility::Hidden));

        app.world_mut().resource_mut::<InHeadset>().0 = false;
        app.update();
        assert!(app.world().get::<UiTargetCamera>(overlay).is_none());
    }

    #[test]
    fn a_banner_has_its_own_panel_over_the_table_in_a_headset_shown_while_it_shows() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<InHeadset>()
            .init_resource::<BannerShowing>()
            .add_systems(
                Update,
                (
                    move_banner.run_if(resource_changed::<InHeadset>),
                    show_banner,
                    move_to_screen,
                )
                    .chain(),
            );
        let camera = app.world_mut().spawn(Camera::default()).id();
        let quad = app.world_mut().spawn(Visibility::Hidden).id();
        let screen = app.world_mut().spawn(Camera::default()).id();
        let screen_quad = app.world_mut().spawn(Visibility::Hidden).id();
        app.insert_resource(BannerInWorld(Hung { camera, quad }))
            .insert_resource(ScreenInWorld(Hung {
                camera: screen,
                quad: screen_quad,
            }));
        let root = app.world_mut().spawn((Node::default(), BannerRoot)).id();
        let shown = |app: &App| *app.world().get::<Visibility>(quad).unwrap();
        app.update();
        assert!(app.world().get::<UiTargetCamera>(root).is_none());

        app.world_mut().resource_mut::<InHeadset>().0 = true;
        app.update();
        assert_eq!(
            app.world().get::<UiTargetCamera>(root).map(|t| t.0),
            Some(camera),
            "its own panel, not the screen, which a game hides"
        );
        assert_eq!(shown(&app), Visibility::Hidden, "none shows");
        app.world_mut().resource_mut::<BannerShowing>().0 = true;
        app.update();
        assert_eq!(shown(&app), Visibility::Visible);
        app.world_mut().resource_mut::<BannerShowing>().0 = false;
        app.update();
        assert_eq!(shown(&app), Visibility::Hidden);

        app.world_mut().resource_mut::<InHeadset>().0 = false;
        app.update();
        assert!(app.world().get::<UiTargetCamera>(root).is_none());
        assert_eq!(app.world().get::<Node>(root).unwrap().top, px(banners::TOP));
    }

    #[test]
    fn the_game_panel_has_a_bar_to_carry_it_and_a_corner_to_size_it() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_systems(Startup, hang_game_panel);
        app.update();
        let quad = app.world().resource::<GamePanelInWorld>().0.quad;
        let mut grips: Vec<_> = app
            .world_mut()
            .query::<(&panel_grip::Does, &ChildOf, &Transform)>()
            .iter(app.world())
            .filter(|(_, of, _)| of.parent() == quad)
            .map(|(does, _, at)| (*does, at.translation))
            .collect();
        grips.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let top = GAME.in_world().y / 2.0;
        assert_eq!(grips.len(), 2);
        assert_eq!(grips[0].0, panel_grip::Does::Carry);
        assert!(
            grips[0].1.x.abs() < 1e-6 && grips[0].1.y > top,
            "over the middle of its top edge"
        );
        assert_eq!(grips[1].0, panel_grip::Does::Size);
        assert!((grips[1].1.x - GAME.in_world().x / 2.0).abs() < 1e-6 && grips[1].1.y > top);
    }

    #[test]
    fn the_menu_opens_ahead_of_the_eyes_upright_and_facing_them() {
        // Turned to +x and looking down at the table.
        let head = Transform::from_xyz(1.0, 0.5, 0.3).with_rotation(
            Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.6),
        );
        let at = place_in_front(head);
        assert!(close(
            at.translation,
            Vec3::new(1.0 + AHEAD, 0.5 - BELOW, 0.3)
        ));
        // Its face (+z) towards the head, and upright.
        assert!(close(at.rotation * Vec3::Z, Vec3::NEG_X));
        assert!(close(at.rotation * Vec3::Y, Vec3::Y));
    }

    fn app() -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<ShowLegalMoves>()
            .init_resource::<ShowCoordinates>()
            .init_resource::<ButtonsOnSlab>()
            .init_resource::<HandSlate>()
            .init_resource::<ActionTips>()
            .insert_resource(Chosen("room".into()))
            .init_resource::<Own>()
            .insert_resource(VrMenu { open: true })
            .init_resource::<SitAgain>()
            .add_message::<AppExit>();
        (app, requests)
    }

    fn choose(app: &mut App, what: Item) {
        let entity = app.world_mut().spawn(what).observe(on_item).id();
        app.world_mut().trigger(Activate { entity });
        app.update();
    }

    #[test]
    fn showing_and_places_leave_it_open_and_the_rest_close_it() {
        let (mut app, requests) = app();
        choose(&mut app, Item::LegalMoves);
        choose(&mut app, Item::Coordinates);
        assert!(app.world().resource::<ShowLegalMoves>().0);
        assert!(app.world().resource::<ShowCoordinates>().0);
        choose(&mut app, Item::Buttons);
        assert!(app.world().resource::<ButtonsOnSlab>().0);
        choose(&mut app, Item::Slate);
        assert!(app.world().resource::<HandSlate>().open);
        choose(&mut app, Item::Tips(ActionTips::Across));
        assert_eq!(*app.world().resource::<ActionTips>(), ActionTips::Across);
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::RememberActionTips("across"))
        ));
        choose(&mut app, Item::Place("garden".into()));
        assert_eq!(app.world().resource::<Chosen>().0, "garden");
        assert_eq!(
            app.world().resource::<Own>().0.as_deref(),
            Some("garden"),
            "the player's own from now on"
        );
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::RememberEnvironment(Some(id))) if id == "garden"
        ));
        assert!(app.world().resource::<VrMenu>().open);

        choose(&mut app, Item::Sit);
        assert!(app.world().resource::<SitAgain>().0);
        assert!(!app.world().resource::<VrMenu>().open);
    }

    #[test]
    fn quit_quits() {
        let (mut app, _requests) = app();
        choose(&mut app, Item::Quit);
        let exits = app.world().resource::<Messages<AppExit>>();
        assert_eq!(exits.len(), 1);
    }
}
