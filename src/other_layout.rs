//! Another arrangement of a picture board's areas, for a game whose look has one (`[board.other]`,
//! format 89): the same areas, laid otherwise on a picture of its own, for a player who would sooner
//! have them so (a map whose printed board shows an area twice, at both its edges, with each once); and one
//! area of it as a globe that hangs over the board (`[board.areas.globe]`, format 95, `globe.rs`).
//! *Game Options* offers each under the name the look gives it, while the game watched has it
//! ([`OtherLayouts`]); off until it is asked for, and kept by that name (`other_layouts` in
//! `config.toml`).
//!
//! Which of the two is laid is the look's own to say from then on (`BoardLook::areas`), so all that
//! asks it where an area is has the one that is drawn. [`lay`] changes it, and the board is built again
//! (`board::BoardRoot`), as the position is, with whatever the player has begun kept.

use std::collections::BTreeSet;

use bevy::prelude::*;

use crate::appearance::{Appearance, Appearances, AreasLook};
use crate::board::Laid;
use crate::net::WatchStatus;

pub struct OtherLayoutPlugin;

impl Plugin for OtherLayoutPlugin {
    fn build(&self, app: &mut App) {
        let kept = app.world().get_resource::<Kept>().cloned();
        app.insert_resource(OtherLayouts {
            on: kept.unwrap_or_default().0.into_iter().collect(),
            offered: Vec::new(),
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

/// Which other layouts the player has asked for, by their names, and those the game watched has.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct OtherLayouts {
    pub on: BTreeSet<String>,
    pub offered: Vec<String>,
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

/// What a look offers for a game that has these positions: its other layout, and a globe for one of them.
fn offers(look: &Appearance, has: impl Fn(&str) -> bool) -> Vec<String> {
    let other = look.board.other.as_ref().map(|o| o.label.clone());
    let globe = look.board.areas().and_then(|a| a.globe.as_ref());
    let globe = globe.filter(|g| has(&g.at)).map(|g| g.label.clone());
    other.into_iter().chain(globe).collect()
}

fn asked_for_other(look: &Appearance, layouts: &OtherLayouts) -> bool {
    let other = look.board.other.as_ref();
    other.is_some_and(|o| layouts.lays(&o.label))
}

/// Whether the player asked for the globe one of these areas may be.
fn hangs(areas: &AreasLook, layouts: &OtherLayouts) -> bool {
    let globe = areas.globe.as_ref();
    globe.is_some_and(|g| layouts.lays(&g.label) && areas.at.contains_key(&g.at))
}

/// Its areas as they are printed, and as its other layout has them.
fn both(board: &mut crate::appearance::BoardLook) -> impl Iterator<Item = &mut AreasLook> {
    let other = board.other.as_mut().map(|o| &mut o.areas);
    board.areas.as_mut().into_iter().chain(other)
}

/// Whether a look lays its areas as the player asked.
fn lies(look: &Appearance, layouts: &OtherLayouts) -> bool {
    let other = look.board.other.as_ref().map(|o| &o.areas);
    let areas = look.board.areas.iter().chain(other);
    look.board.other_laid == asked_for_other(look, layouts)
        && (areas.into_iter()).all(|a| a.hung().is_some() == hangs(a, layouts))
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
    let table = watch.table.as_ref();
    let offered = table
        .and_then(|t| Some((t, appearances.for_game(&t.info.id)?)))
        .map(|(t, look)| {
            let has = |id: &str| t.info.board.positions.iter().any(|p| p.id == id);
            offers(look, has)
        })
        .unwrap_or_default();
    if layouts.offered != offered {
        layouts.offered = offered;
    }
    if (appearances.0.iter()).all(|look| lies(look, &layouts)) {
        return;
    }
    for look in &mut appearances.0 {
        look.board.other_laid = asked_for_other(look, &layouts);
        let areas = both(&mut look.board);
        for areas in areas {
            let hangs = hangs(areas, &layouts);
            areas.hang(hangs);
        }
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
    fn an_area_is_a_globe_as_the_player_asks_whichever_way_the_areas_lie() {
        let globe = crate::areas::GLOBE.replace("nowhere", "hook");
        let other = globe.replace("[board.areas", "[board.other.areas");
        let other = other.replace("material = \"slate\"", "material = \"map\"");
        let text = "\n[board.other]\nlabel = \"Hook First\"\n[board.other.areas]\npicture = \"map\"\n\
                    size = [0.8, 0.4]\ncanvas = [8, 4]\n[board.other.areas.at.hook]\n\
                    outline = [[[5, 1], [7, 1], [7, 3], [5, 3]]]\nstand = [6, 2]\n";
        let text = format!("{}{globe}{text}{other}", crate::areas::MADE_UP);
        let look = Appearance::parse(&text).unwrap();
        // Both are offered, the globe only in a game that has its position.
        assert_eq!(
            offers(&look, |id| id == "hook"),
            ["Hook First", "Round Nowhere"]
        );
        assert_eq!(offers(&look, |_| false), ["Hook First"]);

        let mut app = app(&[]);
        app.insert_resource(Appearances(vec![look]));
        let hung = |app: &App| {
            let areas = app.world().resource::<Appearances>().0[0].board.areas();
            areas.unwrap().hung().is_some()
        };
        app.update();
        assert!(!hung(&app), "flat until asked");
        for (flip, hangs, x) in [
            ("Round Nowhere", true, 6.0),
            ("Hook First", true, 6.0),
            ("Round Nowhere", false, 6.0),
            ("Hook First", false, 1.0),
        ] {
            app.world_mut().resource_mut::<OtherLayouts>().flip(flip);
            app.update();
            assert_eq!((hung(&app), stand(&app)[0]), (hangs, x), "{flip}");
        }
    }

    #[test]
    fn its_row_says_whether_it_is_laid() {
        assert_eq!(row("Hook First", true), "Hook First: On");
        assert_eq!(row("Hook First", false), "Hook First: Off");
    }
}
