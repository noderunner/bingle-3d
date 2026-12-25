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
use crate::net::LookBack;

pub struct SidePlugin;

impl Plugin for SidePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, spawn_column)
            .add_systems(Update, one_at_a_time);
    }
}

/// The face the column is laid on in place of the window, how large in its own pixels: the slate in a
/// headset player's left hand (`hand_slate.rs`). None while it stands in the window.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct OnFace(pub Option<Vec2>);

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
/// with a gap, whatever the column shows.
pub fn clear_of(column: Option<&ComputedNode>) -> f32 {
    RIGHT + width(column) + 8.0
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
        assert_eq!(clear_of(None), RIGHT + WIDTH + 8.0);
        let wide = ComputedNode {
            size: Vec2::new(680.0, 900.0),
            inverse_scale_factor: 0.5,
            ..default()
        };
        assert_eq!(clear_of(Some(&wide)), RIGHT + 340.0 + 8.0);
    }
}
