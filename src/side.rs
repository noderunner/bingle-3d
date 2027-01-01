//! The column on the right of the window: the status board at its head while one shows
//! (`status_board.rs`), and under it the panel of the game being watched that is open (the chat,
//! `chat.rs`, or the moves, `history.rs`). One of those is open at a time: opening one closes
//! the other. For a game with a status board, the chat and the moves are the board's tabs
//! instead, one shown at a time, and nothing opens under it. What stands along the window's
//! bottom keeps clear of it (`clear_of`). The friends are the escape menu's (`friends.rs`), and
//! their notices stand in the corner under it, which nothing else stands in.

use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::chat::GameChat;
use crate::fonts::UiFonts;
use crate::net::LookBack;
use crate::vr_panels::InHeadset;

pub struct SidePlugin;

impl Plugin for SidePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, spawn_column)
            .add_systems(Update, one_at_a_time);
    }
}

/// The face the column is laid on in place of the window, how large in its own pixels: the slate in a
/// headset player's left hand (`hand_slate.rs`). None while it stands in the window. For a game with no
/// status board, the chat and the moves cover the whole face there, over the game's panel (`game_panel::PanelOnSlate`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct OnFace(pub Option<Vec2>);

/// How much larger the panels made for the window are written on that face, which is held at arm's length.
const WRITTEN: f32 = 1.6;

/// Whether a game's panels are to be seen: in the window, and in a headset on a face for them.
pub fn is_seen(headset: Option<&InHeadset>, face: Option<&OnFace>) -> bool {
    !headset.is_some_and(|h| h.0) || face.is_some_and(|f| f.0.is_some())
}

/// The fonts a panel made for the window is written with: larger where it is `on_face`.
pub fn written(fonts: &UiFonts, on_face: bool) -> UiFonts {
    fonts.larger(if on_face { WRITTEN } else { 1.0 })
}

/// What the button that closes one says on a face, where it covers the game's panel.
pub const BACK_TO_GAME: &str = "Back to the game";

/// Has a panel of the column fill the face it is on, or be as tall as it is in the window.
pub fn fill_face(node: &mut Mut<Node>, on_face: bool, tall: f32) {
    let (height, grows) = if on_face {
        (Val::Auto, 1.0)
    } else {
        (px(tall), 0.0)
    };
    if (node.height, node.flex_grow) != (height, grows) {
        (node.height, node.flex_grow) = (height, grows);
    }
}

/// The column, whose children are the panels, spawned in `Startup`.
#[derive(Component)]
pub struct SideColumn;

/// How wide the column is, but while a status board wider than it heads it (`status_board.rs`).
pub const WIDTH: f32 = 300.0;

/// How far the column stands from the window's right edge.
pub const RIGHT: f32 = 16.0;

/// Where it stands in the window from the top, below the frame rate; and from the bottom, above the
/// corner under it, the friends' notices' (`friends.rs`): what stands along the bottom keeps left of the
/// column (`clear_of`).
pub const TOP: f32 = 40.0;
pub const BOTTOM: f32 = 130.0;

/// How far from the window's right edge what stands along the bottom (the hand, the panel of
/// actions) keeps, to stay clear of the column (`column`: its laid out size, if it has one yet)
/// with a gap, whatever the column shows; and how far while it is `slid` to that edge
/// (`status_board::Collapsed`: 0 in its place, 1 out of the window).
pub fn clear_of(column: Option<&ComputedNode>, slid: f32) -> f32 {
    RIGHT + (width(column) + 8.0) * (1.0 - slid)
}

/// How wide the column is laid out (`column`: its laid out size, if it has one yet), in logical
/// pixels: [`WIDTH`], or a status board's width where that is wider.
pub fn width(column: Option<&ComputedNode>) -> f32 {
    column
        .map(|c| c.size().x * c.inverse_scale_factor())
        .filter(|w| *w > 0.0)
        .unwrap_or(WIDTH)
}

fn spawn_column(mut commands: Commands) {
    commands.spawn((
        SideColumn,
        crate::login::MainOnly,
        // Only its panels: beside and below them the table is clicked.
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            right: px(RIGHT),
            top: px(TOP),
            bottom: px(BOTTOM),
            width: px(WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        },
    ));
}

/// The panel opened last closes the other.
pub fn one_at_a_time(
    mut chat: ResMut<GameChat>,
    mut history: ResMut<LookBack>,
    mut were: Local<[bool; 2]>,
) {
    let open = [chat.open, history.open];
    // The one opened just now; of those that were open, or opened together, the last.
    let stays = (0..2)
        .rev()
        .find(|i| open[*i] && !were[*i])
        .or_else(|| (0..2).rev().find(|i| open[*i]));
    if chat.open && stays != Some(0) {
        chat.open = false;
    }
    if history.open && stays != Some(1) {
        history.open = false;
    }
    *were = [chat.open, history.open];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_opened_last_closes_the_other() {
        let mut app = App::new();
        app.init_resource::<GameChat>()
            .init_resource::<LookBack>()
            .add_systems(Update, one_at_a_time);
        let open = |app: &App| {
            (
                app.world().resource::<GameChat>().open,
                app.world().resource::<LookBack>().open,
            )
        };
        app.world_mut().resource_mut::<GameChat>().open = true;
        app.update();
        assert_eq!(open(&app), (true, false));
        app.world_mut().resource_mut::<LookBack>().open = true;
        app.update();
        assert_eq!(open(&app), (false, true));
        app.world_mut().resource_mut::<GameChat>().open = true;
        app.update();
        assert_eq!(open(&app), (true, false));
    }

    #[test]
    fn what_stands_along_the_bottom_keeps_clear_of_the_column() {
        assert_eq!(clear_of(None, 0.0), RIGHT + WIDTH + 8.0);
        let wide = ComputedNode {
            size: Vec2::new(680.0, 900.0),
            inverse_scale_factor: 0.5,
            ..default()
        };
        assert_eq!(clear_of(Some(&wide), 0.0), RIGHT + 340.0 + 8.0);
        assert_eq!(clear_of(Some(&wide), 1.0), RIGHT, "it is put away");
    }
}
