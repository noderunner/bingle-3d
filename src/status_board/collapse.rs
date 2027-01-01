//! The whole column on the right (`side.rs`), which the status board heads, put away to the
//! window's edge and brought back: by a button in the middle of the board's left frame, which
//! stays at the edge meanwhile, and by [`KEY`].
//!
//! - While it is away the table has its room: the camera frames the board without it
//!   (`super::leave_room`), and what stands along the window's bottom reaches to the edge
//!   (`side::clear_of`).
//! - Whatever the column shows, opened while it is away (the chat, the moves, a seat's card),
//!   brings it back. A seat's card open beside it closes as it goes, and what is said in the chat
//!   meanwhile is not read.
//! - It is the player's to choose and kept between starts ([`Kept`]), for every game with a status
//!   board. Without one, and on a face of its own (`side::OnFace`), the column stands as ever.
//!
//! [`Collapsed`] and [`from_right`] have no Bevy systems in them.

use bevy::input_focus::InputFocus;
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::ui_widgets::{Activate, Button, observe};

use super::{Board, COLUMN_RIGHT, StatusBoard, WIDTH};
use crate::action_panel::bar::approach;
use crate::browser::colors;
use crate::chat::{GameChat, keys_free};
use crate::escape_menu::EscapeMenu;
use crate::game_panel::SeatCards;
use crate::net::{LookBack, Net, Request};
use crate::panel_art::{BONE, GOLD, INK};
use crate::side::OnFace;
use crate::sounds::Cue;
use crate::textures;
use crate::vr_panels::InHeadset;
use crate::words_card::{Say, Saying, Words};

/// Puts the column away, and brings it back.
const KEY: KeyCode = KeyCode::KeyM;

/// How large the button is, and its chevron, at the board's scale 1.
pub(super) const BUTTON: Vec2 = Vec2::new(22.0, 60.0);
const ICON: f32 = 16.0;
/// A chevron that points right: the way the column goes.
const CHEVRON: &str = "textures/icons/collapse_albedo.png";
/// How fast the column slides (`approach`).
const RATE: f32 = 14.0;
/// How far past the window's edge it goes, at the board's scale 1: the light round a plaque
/// spills over its left side.
const BEYOND: f32 = 24.0;

/// What `config.toml` keeps (`panel_collapsed`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct Kept(pub Option<bool>);

/// Whether the column on the right is put away, and how far it is on its way.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Collapsed {
    /// What the player chose, which a game with no status board leaves as it is.
    chosen: bool,
    /// There is a column to put away: a status board heads it, in the window.
    stands: bool,
    slid: f32,
}

impl Collapsed {
    /// A column that is away, for a test with no status board.
    #[cfg(test)]
    pub fn put_away() -> Self {
        Collapsed {
            chosen: true,
            stands: true,
            slid: 1.0,
        }
    }

    /// Whether the column is away, or on its way there.
    pub fn away(&self) -> bool {
        self.chosen && self.stands
    }

    /// How far it is slid to the window's edge now: 0 in its place, 1 out of the window.
    pub fn slid(&self) -> f32 {
        self.slid
    }

    /// How far it is slid once it is where it goes.
    fn there(&self) -> f32 {
        if self.away() { 1.0 } else { 0.0 }
    }

    /// Whether it is on its way out or back.
    pub fn slides(&self) -> bool {
        self.slid != self.there()
    }

    /// Brings it back.
    pub fn bring_back(&mut self) {
        self.chosen = false;
    }

    fn turn(&mut self) {
        if self.stands {
            self.chosen = !self.chosen;
        }
    }
}

/// How far from the window's right edge the column's right side is, `wide` wide and `slid` of its
/// way out, beside a board drawn at `scale`.
pub(super) fn from_right(wide: f32, scale: f32, slid: f32) -> f32 {
    COLUMN_RIGHT - (COLUMN_RIGHT + wide + BEYOND * scale) * slid
}

pub(super) fn add_systems(app: &mut App) {
    let kept = app.world().get_resource::<Kept>().copied();
    app.insert_resource(Collapsed {
        chosen: kept.and_then(|k| k.0).unwrap_or(false),
        ..default()
    })
    .add_message::<Cue>()
    .add_systems(Startup, spawn_button)
    .add_systems(
        Update,
        (
            turn_on_key.before(super::build),
            (stand, light, keep).chain().after(super::widen_column),
            explain.in_set(Say),
        ),
    );
}

/// The button, over the column's left side: a part of no panel, since it stays as they go.
#[derive(Component)]
pub(super) struct CollapseButton;

fn spawn_button(mut commands: Commands, server: Option<Res<AssetServer>>) {
    let chevron = server.map_or_else(default, |server| textures::load(&server, CHEVRON));
    commands.spawn((
        Name::new("Collapse button"),
        CollapseButton,
        crate::login::MainOnly,
        Button,
        Hovered::default(),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(INK),
        BorderColor::all(GOLD),
        // Over a seat's card, which begins at the board's side.
        GlobalZIndex(31),
        observe(press),
        children![(Node::default(), ImageNode::new(chevron), Pickable::IGNORE)],
    ));
}

fn press(_: On<Activate>, mut collapsed: ResMut<Collapsed>, mut cues: MessageWriter<Cue>) {
    collapsed.turn();
    cues.write(Cue::Choose);
}

fn turn_on_key(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    focus: Option<Res<InputFocus>>,
    menu: Option<Res<EscapeMenu>>,
    mut collapsed: ResMut<Collapsed>,
) {
    let (Some(keys), Some(focus)) = (keys, focus) else {
        return;
    };
    if collapsed.stands && keys.just_pressed(KEY) && keys_free(&keys, &focus, menu.as_deref()) {
        collapsed.turn();
    }
}

/// What was open when it was last looked at: the chat, the moves, a seat's card.
#[derive(Default)]
pub(super) struct Were {
    open: [bool; 3],
    away: bool,
}

/// Slides the column on its way, and has what it shows go with it, or bring it back.
#[allow(clippy::too_many_arguments)]
pub(super) fn settle(
    time: Res<Time>,
    (board, face, headset): (Res<Board>, Res<OnFace>, Option<Res<InHeadset>>),
    mut collapsed: ResMut<Collapsed>,
    (mut chat, back): (Option<ResMut<GameChat>>, Option<Res<LookBack>>),
    mut cards: Option<ResMut<SeatCards>>,
    focus: Option<ResMut<InputFocus>>,
    mut were: Local<Were>,
) {
    let mut now = *collapsed;
    now.stands =
        board.scale().is_some() && face.0.is_none() && !headset.is_some_and(|headset| headset.0);
    let open = if now.stands {
        [
            chat.as_ref().is_some_and(|c| c.open),
            back.as_ref().is_some_and(|b| b.open),
            cards.as_ref().is_some_and(|c| c.any()),
        ]
    } else {
        // What is open already as a board comes (`--chat`) is to be seen on it.
        [false; 3]
    };
    let opened = (0..open.len()).any(|i| open[i] && !were.open[i]);
    if opened && (were.away || !collapsed.stands) {
        now.bring_back();
    }
    let away = now.away();
    if away && !were.away {
        if let Some(cards) = cards.as_mut().filter(|c| c.any()) {
            cards.close();
        }
        if let Some(mut focus) = focus.filter(|f| f.get().is_some()) {
            focus.clear();
        }
    }
    *were = Were { open, away };
    if let Some(chat) = chat.as_mut().filter(|c| c.is_out_of_sight() != away) {
        chat.put_out_of_sight(away);
    }
    // At once where a board has only now come, or gone.
    now.slid = if now.stands && collapsed.stands {
        approach(now.slid, now.there(), RATE, time.delta_secs())
    } else {
        now.there()
    };
    collapsed.set_if_neq(now);
}

/// Keeps what the player chose, as it changes.
fn keep(collapsed: Res<Collapsed>, net: Option<Res<Net>>, mut kept: Local<Option<bool>>) {
    let was = kept.replace(collapsed.chosen);
    if let Some(net) = net
        && was.is_some_and(|was| was != collapsed.chosen)
    {
        net.send(Request::RememberPanelCollapsed(collapsed.chosen));
    }
}

/// Where the board is laid out.
type Frame<'w> = (&'w ComputedNode, &'w UiGlobalTransform);
type TheButton = (With<CollapseButton>, Without<StatusBoard>);
type ItsIcon = (Without<CollapseButton>, Without<StatusBoard>);

/// Stands the button on the middle of the board's left frame, and at the window's edge, as high,
/// once the frame is past it.
fn stand(
    (board, collapsed): (Res<Board>, Res<Collapsed>),
    frame: Query<Frame, With<StatusBoard>>,
    mut buttons: Query<(&mut Node, &Children), TheButton>,
    mut icons: Query<(&mut Node, &mut ImageNode), ItsIcon>,
) {
    let Ok((mut node, children)) = buttons.single_mut() else {
        return;
    };
    // Laid out the frame before: the board's place from the top is its own, slid or not.
    let middle = frame
        .single()
        .ok()
        .filter(|(laid, _)| laid.size.y > 0.0)
        .map(|(laid, at)| at.translation.y * laid.inverse_scale_factor);
    let (Some(s), Some(middle), true) = (board.scale(), middle, collapsed.stands) else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    let size = BUTTON * s;
    let wide = super::column_width(&board);
    let side = from_right(wide, s, collapsed.slid) + WIDTH * s;
    let round = px(size.x / 2.0);
    let wanted = Node {
        display: Display::Flex,
        width: px(size.x),
        height: px(size.y),
        right: px((side - size.x / 2.0).max(0.0)),
        top: px(middle - size.y / 2.0),
        border: UiRect::all(px(1.5 * s)),
        border_radius: BorderRadius::all(round),
        ..node.clone()
    };
    node.set_if_neq(wanted);
    for child in children {
        if let Ok((mut icon, mut image)) = icons.get_mut(*child) {
            let wanted = Node {
                width: px(ICON * s),
                height: px(ICON * s),
                ..icon.clone()
            };
            icon.set_if_neq(wanted);
            if image.flip_x != collapsed.away() {
                image.flip_x = collapsed.away();
            }
        }
    }
}

type Drawn<'w> = (&'w Hovered, &'w mut BackgroundColor, &'w Children);

/// Lights the button under the pointer.
fn light(
    mut buttons: Query<Drawn, With<CollapseButton>>,
    mut icons: Query<&mut ImageNode, Without<CollapseButton>>,
) {
    for (hovered, mut ground, children) in &mut buttons {
        let (fill, paint) = if hovered.get() {
            (colors::ACCENT_SOFT, GOLD)
        } else {
            (INK, BONE)
        };
        ground.set_if_neq(BackgroundColor(fill));
        for child in children {
            if let Ok(mut icon) = icons.get_mut(*child)
                && icon.color != paint
            {
                icon.color = paint;
            }
        }
    }
}

/// The card of words for the button under the pointer: what it does, and its key.
fn explain(
    collapsed: Res<Collapsed>,
    buttons: Query<&Hovered, With<CollapseButton>>,
    mut saying: ResMut<Saying>,
) {
    if buttons.iter().any(|h| h.get()) {
        let does = if collapsed.away() { "Show" } else { "Hide" };
        saying.0 = Some(Words::plain(format!("{does} Panel (M)"), String::new()));
    }
}
