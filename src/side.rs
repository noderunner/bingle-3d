//! The column on the right of the window: the friends panel (`friends.rs`), and under it the
//! panel of the game being watched that is open (the chat, `chat.rs`, or the moves,
//! `history.rs`). Each takes the room it
//! needs, so a ringing call pushes the one below down rather than covering it. One of them is
//! open at a time: opening one closes the others.

use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::chat::GameChat;
use crate::friends::Friends;
use crate::net::LookBack;

pub struct SidePlugin;

impl Plugin for SidePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, spawn_column)
            .add_systems(Update, one_at_a_time);
    }
}

/// The column, whose children are the panels, spawned in `Startup`.
#[derive(Component)]
pub struct SideColumn;

/// How wide the column is, but while a status board wider than it heads it (`status_board.rs`).
pub const WIDTH: f32 = 300.0;

fn spawn_column(mut commands: Commands) {
    commands.spawn((
        SideColumn,
        crate::login::MainOnly,
        // Only its panels: beside and below them the table is clicked.
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            right: px(16),
            // Below the frame rate.
            top: px(40),
            // Above the rows of buttons at the bottom right.
            bottom: px(130),
            width: px(WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            ..default()
        },
    ));
}

/// The panel opened last closes the others.
pub fn one_at_a_time(
    mut friends: ResMut<Friends>,
    mut chat: ResMut<GameChat>,
    mut history: ResMut<LookBack>,
    mut were: Local<[bool; 3]>,
) {
    let open = [friends.open, chat.open, history.open];
    // The one opened just now; of those that were open, or opened together, the last.
    let stays = (0..3)
        .rev()
        .find(|i| open[*i] && !were[*i])
        .or_else(|| (0..3).rev().find(|i| open[*i]));
    if friends.open && stays != Some(0) {
        friends.open = false;
    }
    if chat.open && stays != Some(1) {
        chat.open = false;
    }
    if history.open && stays != Some(2) {
        history.open = false;
    }
    *were = [friends.open, chat.open, history.open];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_opened_last_closes_the_others() {
        let mut app = App::new();
        app.init_resource::<Friends>()
            .init_resource::<GameChat>()
            .init_resource::<LookBack>()
            .add_systems(Update, one_at_a_time);
        let open = |app: &App| {
            (
                app.world().resource::<Friends>().open,
                app.world().resource::<GameChat>().open,
                app.world().resource::<LookBack>().open,
            )
        };
        app.world_mut().resource_mut::<Friends>().open = true;
        app.update();
        app.world_mut().resource_mut::<GameChat>().open = true;
        app.update();
        assert_eq!(open(&app), (false, true, false));
        app.world_mut().resource_mut::<Friends>().open = true;
        app.update();
        assert_eq!(open(&app), (true, false, false));
        app.world_mut().resource_mut::<LookBack>().open = true;
        app.update();
        assert_eq!(open(&app), (false, false, true));
        app.world_mut().resource_mut::<GameChat>().open = true;
        app.update();
        assert_eq!(open(&app), (false, true, false));
    }
}
