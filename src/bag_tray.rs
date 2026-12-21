//! A tray the bag stands on, for a game whose look's `[bag]` has a `tray` (format 31): smaller
//! than the board and beside it where the bag would stand alone, a model of the look's own (the
//! sockets cut in it, and whatever else it carves there), a piece of each kind the bag holds
//! lying in its socket, how many of that kind the bag holds engraved beside it (the view's
//! `supply`, `Position::view_supply_of`), and the bag in the middle, smaller. **Which kinds,
//! where, and what is carved between them, are the look's**: nothing here names a piece.
//!
//! The board lays the tray (`board.rs`: `Kit::bag` is the bag's mouth on it, where what is
//! drawn comes out); this module cuts each count again as it changes. `centred` has no Bevy
//! systems in it.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::coordinates;
use crate::net::WatchStatus;

pub struct BagTrayPlugin;

impl Plugin for BagTrayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>()
            .add_systems(Update, count);
    }
}

/// Where the count of a kind is engraved on the tray: how many of `piece` the bag holds.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct TrayCount {
    pub piece: String,
}

/// The number a count is cut with now.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut(pub u32);

/// A number's figures set as type is, about its middle: each one's glyph of the engraving atlas
/// and the offset of its middle from the number's, in figures' heights (`coordinates::lying`
/// makes them one mesh).
pub fn centred(number: u32) -> Vec<(usize, f32)> {
    coordinates::words(&number.to_string()).0
}

/// Cuts each count with what the bag holds of its kind, again only when that changes: none
/// where the view does not say.
fn count(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<HashMap<u32, Handle<Mesh>>>,
    counts: Query<(Entity, &TrayCount, Option<&Cut>)>,
) {
    let Some(table) = &watch.table else {
        return;
    };
    for (entity, of, cut) in &counts {
        let now = table.state.state.view_supply_of(&of.piece);
        if cut.is_some_and(|cut| cut.0 == now) {
            continue;
        }
        let mesh = made
            .entry(now)
            .or_insert_with(|| meshes.add(coordinates::lying(&centred(now))))
            .clone();
        commands.entity(entity).insert((Mesh3d(mesh), Cut(now)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::{GameInfo, GameState};

    /// A game watched whose view says what its bag holds.
    fn watching(ext: serde_json::Value) -> WatchStatus {
        let mut state = GameState {
            status: "active".into(),
            ..Default::default()
        };
        state.state.ext = ext;
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "t-bag".into(),
                ..Default::default()
            },
            game: Default::default(),
            state,
            bots: vec![],
            factions: Default::default(),
        });
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        watch
    }

    #[test]
    fn a_count_is_set_about_its_middle() {
        let one = centred(7);
        assert_eq!(one.len(), 1);
        assert!(one[0].1.abs() < 1e-6, "a figure alone is on the middle");
        let two = centred(30);
        assert_eq!(two.len(), 2);
        assert!((two[0].1 + two[1].1).abs() < 0.2, "{two:?}");
        assert!(two[0].1 < 0.0 && two[1].1 > 0.0);
    }

    #[test]
    fn each_count_is_cut_with_what_the_bag_holds_of_its_kind() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .add_plugins(BagTrayPlugin);
        let ember = app
            .world_mut()
            .spawn(TrayCount {
                piece: "ember".into(),
            })
            .id();
        let drop = app
            .world_mut()
            .spawn(TrayCount {
                piece: "drop".into(),
            })
            .id();
        let held = |ember: u32| {
            serde_json::json!({ "view": { "supply": [
                { "piece": "ember", "color": "red", "count": ember },
                { "piece": "drop", "color": "blue", "count": 0 },
            ] } })
        };
        *app.world_mut().resource_mut::<WatchStatus>() = watching(held(30));
        app.update();
        let cut = |app: &App, e| app.world().get::<Cut>(e).copied();
        assert_eq!(cut(&app, ember), Some(Cut(30)));
        assert_eq!(cut(&app, drop), Some(Cut(0)));
        let mesh = app.world().get::<Mesh3d>(ember).unwrap().0.clone();

        // Two embers drawn: cut again, the drop left as it is.
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        watch.table.as_mut().unwrap().state.state.ext = held(28);
        app.update();
        assert_eq!(cut(&app, ember), Some(Cut(28)));
        assert_ne!(app.world().get::<Mesh3d>(ember).unwrap().0, mesh);
        assert_eq!(cut(&app, drop), Some(Cut(0)));
    }
}
