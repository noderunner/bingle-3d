//! Another arrangement of a picture board's areas, for a game whose look has one (`[board.other]`,
//! format 89): the same areas, laid otherwise on a picture of its own, for a player who would sooner
//! have them so (a map whose printed board shows an area twice, at both its edges, with each once).
//! *Game Options* offers it under the name the look gives it, while the game watched has one
//! ([`OtherLayouts`]); off until it is asked for, and kept by that name (`other_layouts` in
//! `config.toml`).
//!
//! Which of the two is laid is the look's own to say from then on (`BoardLook::areas`), so all that
//! asks it where an area is has the one that is drawn. [`lay`] changes it, and the board is built again
//! (`board::BoardRoot`), as the position is, with whatever the player has begun kept.

use std::collections::BTreeSet;

use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::board::Laid;
use crate::net::WatchStatus;

pub struct OtherLayoutPlugin;

impl Plugin for OtherLayoutPlugin {
    fn build(&self, app: &mut App) {
        let kept = app.world().get_resource::<Kept>().cloned();
        app.insert_resource(OtherLayouts {
            on: kept.unwrap_or_default().0.into_iter().collect(),
            offered: None,
        })
        .add_systems(
            Update,
            lay.run_if(
                resource_changed::<OtherLayouts>
                    .or_eager(resource_exists_and_changed::<Appearances>)
                    .or_eager(resource_changed::<WatchStatus>),
            )
            .before(Laid),
        );
    }
}

/// What `config.toml` keeps (`other_layouts`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Clone, Default)]
pub struct Kept(pub Vec<String>);

/// Which other layouts the player has asked for, by their names, and the one the game watched has.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct OtherLayouts {
    pub on: BTreeSet<String>,
    pub offered: Option<String>,
}

impl OtherLayouts {
    /// Whether the one of this name is laid.
    pub fn lays(&self, label: &str) -> bool {
        self.on.contains(label)
    }

    /// Asks for the one of this name, or for the board as it is printed again; all those asked for, to be
    /// kept.
    pub fn flip(&mut self, label: &str) -> Vec<String> {
        if !self.on.remove(label) {
            self.on.insert(label.into());
        }
        self.on.iter().cloned().collect()
    }
}

/// The row of *Game Options* for the one of this name.
pub fn row(label: &str, on: bool) -> String {
    format!("{label}: {}", if on { "On" } else { "Off" })
}

/// Has each look lay its areas as the player asked, and says what the game watched offers. Nothing is
/// touched that is so already: a change of the looks draws much again.
fn lay(
    mut layouts: ResMut<OtherLayouts>,
    appearances: Option<ResMut<Appearances>>,
    mut watch: ResMut<WatchStatus>,
) {
    let Some(mut appearances) = appearances else {
        return;
    };
    let offered = watch
        .table
        .as_ref()
        .and_then(|t| appearances.for_game(&t.info.id))
        .and_then(|l| Some(l.board.other.as_ref()?.label.clone()));
    if layouts.offered != offered {
        layouts.offered = offered;
    }
    let asked = |look: &crate::appearance::Appearance| {
        let other = look.board.other.as_ref();
        other.is_some_and(|o| layouts.lays(&o.label))
    };
    if (appearances.0.iter()).all(|look| look.board.other_laid == asked(look)) {
        return;
    }
    for look in &mut appearances.0 {
        look.board.other_laid = asked(look);
    }
    // The board follows the game watched, and all that stands on it with it.
    watch.set_changed();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;

    /// The look of `areas::MADE_UP`, and its hook in another place.
    fn look() -> Appearance {
        let other = "\n[board.other]\nlabel = \"Hook First\"\n[board.other.areas]\npicture = \"map\"\n\
                     size = [0.8, 0.4]\ncanvas = [8, 4]\n[board.other.areas.at.hook]\n\
                     outline = [[[5, 1], [7, 1], [7, 3], [5, 3]]]\nstand = [6, 2]\n";
        Appearance::parse(&format!("{}{other}", crate::areas::MADE_UP)).unwrap()
    }

    fn app(kept: &[&str]) -> App {
        let mut app = App::new();
        app.insert_resource(Kept(kept.iter().map(|k| k.to_string()).collect()))
            .insert_resource(Appearances(vec![look(), Appearance::default()]))
            .init_resource::<WatchStatus>()
            .add_plugins(OtherLayoutPlugin);
        app.update();
        app
    }

    fn stand(app: &App) -> [f32; 2] {
        let looks = app.world().resource::<Appearances>();
        looks.0[0].board.areas().unwrap().at["hook"].stand
    }

    #[test]
    fn a_look_lays_its_areas_as_the_player_asks() {
        let printed = look().board.areas().unwrap().at["hook"].stand;
        let mut app = app(&[]);
        assert_eq!(stand(&app), printed, "as printed until asked");
        let kept = app
            .world_mut()
            .resource_mut::<OtherLayouts>()
            .flip("Hook First");
        assert_eq!(kept, ["Hook First"]);
        app.update();
        assert_eq!(stand(&app), [6.0, 2.0]);
        assert!(!app.world().resource::<Appearances>().0[1].board.other_laid);
        let kept = app
            .world_mut()
            .resource_mut::<OtherLayouts>()
            .flip("Hook First");
        assert!(kept.is_empty());
        app.update();
        assert_eq!(stand(&app), printed);
    }

    #[test]
    fn what_was_kept_is_laid_from_the_first_and_a_look_that_comes_later_too() {
        let mut app = app(&["Hook First"]);
        assert_eq!(stand(&app), [6.0, 2.0]);
        app.world_mut()
            .resource_mut::<Appearances>()
            .0
            .insert(0, look());
        app.update();
        assert_eq!(stand(&app), [6.0, 2.0]);
    }

    #[test]
    fn the_looks_are_left_alone_while_they_lie_as_asked() {
        let mut app = app(&["Hook First"]);
        app.update();
        app.world_mut().resource_mut::<WatchStatus>().set_changed();
        let before = app.world().resource_ref::<Appearances>().last_changed();
        app.update();
        let after = app.world().resource_ref::<Appearances>().last_changed();
        assert_eq!(before, after);
    }

    #[test]
    fn its_row_says_whether_it_is_laid() {
        assert_eq!(row("Hook First", true), "Hook First: On");
        assert_eq!(row("Hook First", false), "Hook First: Off");
    }
}
