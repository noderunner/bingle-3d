//! Where the table stands (`environment::Chosen`): the player's own choice
//! (`environment::Own`), made on the escape menu's *Game Options* (`choose`) and kept in
//! `config.toml` for the next run.
//!
//! Until the player chooses, or once they leave it to the game again (*As the game suggests*),
//! the table stands where the watched game's look suggests (`[environment] suggests`), and on
//! the plain table when it suggests nowhere or no game is watched (`follow_look`).

use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::environment::{self, Chosen, Environments, Own};
use crate::net::{Net, Request, WatchStatus};

pub struct EnvironmentChoicePlugin;

impl Plugin for EnvironmentChoicePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, follow_look);
    }
}

/// The player chooses a place (`Some`, by id), which is theirs from now on, or leaves it to the
/// game's look again (`None`); kept for the next run either way.
pub fn choose(id: Option<&str>, own: &mut Own, chosen: &mut Chosen, net: Option<&Net>) {
    if own.0.as_deref() == id {
        return;
    }
    match id {
        Some(id) => own.choose(chosen, id),
        // `follow_look` takes the table where the game says.
        None => own.0 = None,
    }
    if let Some(net) = net {
        net.send(Request::RememberEnvironment(id.map(str::to_string)));
    }
}

/// Takes the table where the watched game's look suggests, while the player has not chosen a
/// place; and back to the plain table when the game is left.
fn follow_look(
    own: Res<Own>,
    all: Res<Environments>,
    watch: Option<Res<WatchStatus>>,
    looks: Option<Res<Appearances>>,
    mut chosen: ResMut<Chosen>,
) {
    if own.0.is_some() {
        return;
    }
    let suggested = watch
        .as_deref()
        .and_then(|w| w.table.as_ref())
        .zip(looks.as_deref())
        .and_then(|(table, looks)| looks.for_game(&table.info.id))
        .and_then(|look| look.environment.suggests.as_deref());
    let place = environment::place_for(None, suggested, &all);
    if chosen.0 != place {
        chosen.0 = place;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;
    use crate::table::Table;

    /// An app following looks, with a look for the game `g` that suggests the sanctum.
    fn following(own: Option<&str>) -> App {
        let mut app = App::new();
        let look = Appearance::parse(&format!(
            "format = {}\ngames = [\"g\"]\n[environment]\nsuggests = \"sanctum\"",
            crate::appearance::FORMAT
        ))
        .unwrap();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Environments>()
            .init_resource::<WatchStatus>()
            .insert_resource(Appearances(vec![look]))
            .insert_resource(Chosen(own.unwrap_or(environment::DEFAULT).into()))
            .insert_resource(Own(own.map(String::from)))
            .add_systems(Update, follow_look);
        app
    }

    fn watch_g(app: &mut App, watching: bool) {
        app.world_mut().resource_mut::<WatchStatus>().table =
            watching.then(|| Table::new(crate::net::tests::opened()));
        app.update();
    }

    fn choose_in(app: &mut App, id: Option<&str>, net: &Net) {
        app.world_mut().resource_scope(|world, mut own: Mut<Own>| {
            choose(id, &mut own, &mut world.resource_mut::<Chosen>(), Some(net));
        });
        app.update();
    }

    #[test]
    fn a_game_s_look_takes_the_table_to_its_place_until_the_player_chooses_one() {
        let mut app = following(None);
        app.update();
        assert_eq!(app.world().resource::<Chosen>().0, environment::DEFAULT);
        watch_g(&mut app, true);
        assert_eq!(app.world().resource::<Chosen>().0, "sanctum");
        watch_g(&mut app, false);
        assert_eq!(
            app.world().resource::<Chosen>().0,
            environment::DEFAULT,
            "back to the plain table when the game is left"
        );

        // A player who has chosen keeps their place, whatever the game.
        let mut app = following(Some("garden"));
        watch_g(&mut app, true);
        assert_eq!(app.world().resource::<Chosen>().0, "garden");
        let mut app = following(Some(environment::DEFAULT));
        watch_g(&mut app, true);
        assert_eq!(app.world().resource::<Chosen>().0, environment::DEFAULT);
    }

    #[test]
    fn a_place_chosen_is_the_player_s_own_and_kept_until_they_leave_it_to_the_game() {
        let (net, requests) = Net::for_test();
        let mut app = following(None);
        watch_g(&mut app, true);
        choose_in(&mut app, Some(environment::DEFAULT), &net);
        assert_eq!(app.world().resource::<Chosen>().0, environment::DEFAULT);
        assert_eq!(
            app.world().resource::<Own>().0.as_deref(),
            Some(environment::DEFAULT)
        );
        // The same again asks nothing.
        choose_in(&mut app, Some(environment::DEFAULT), &net);
        choose_in(&mut app, None, &net);
        assert_eq!(app.world().resource::<Own>().0, None);
        assert_eq!(
            app.world().resource::<Chosen>().0,
            "sanctum",
            "where the game's look says again"
        );
        let asked: Vec<Request> = requests.try_iter().collect();
        assert_eq!(
            asked,
            [
                Request::RememberEnvironment(Some(environment::DEFAULT.into())),
                Request::RememberEnvironment(None),
            ]
        );
    }
}
