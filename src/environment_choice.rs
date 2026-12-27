//! Where the table stands (`environment::Chosen`): the player's own choice
//! (`environment::Own`), made on the escape menu's *Game Options* (`choose`) and kept in
//! `config.toml` for the next run.
//!
//! Until the player chooses, or once they leave it to the game again (*As the game suggests*),
//! the table stands where the watched game's look suggests (`[environment] suggests`), and on
//! the plain table when it suggests nowhere or no game is watched (`follow_look`). From the
//! moment a game is being opened: until it is known what its board will stand on, no table is
//! drawn (`await_table`).

use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::board::BoardRoot;
use crate::downloads::Downloads;
use crate::environment::{self, Chosen, Environments, NoTableYet, Own};
use crate::net::{Net, Request, WatchStatus};
use crate::table_size::Takes;

pub struct EnvironmentChoicePlugin;

impl Plugin for EnvironmentChoicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NoTableYet>()
            .add_systems(Update, (follow_look, await_table));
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

/// Takes the table where the look of the game watched, or being opened, suggests, while the player has not chosen a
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
        .and_then(WatchStatus::game)
        .zip(looks.as_deref())
        .and_then(|(game, looks)| looks.for_game(game))
        .and_then(|look| look.environment.suggests.as_deref());
    let place = environment::place_for(None, suggested, &all);
    if chosen.0 != place {
        chosen.0 = place;
    }
}

/// Finds whether what the board will stand on is still to be found out: which it is, and, of a table that is as
/// wide as what lies on it needs, how wide.
fn await_table(
    watch: Option<Res<WatchStatus>>,
    looks: Option<Res<Appearances>>,
    downloads: Option<Res<Downloads>>,
    (boards, laid): (Query<(), With<BoardRoot>>, Query<(), With<Takes>>),
    (all, chosen): (Option<Res<Environments>>, Option<Res<Chosen>>),
    mut yet: ResMut<NoTableYet>,
) {
    let place = all.as_deref().zip(chosen.as_deref());
    let fits = (place.and_then(|(all, chosen)| all.chosen(chosen)))
        .and_then(|env| env.seating.as_ref())
        .is_some_and(|seating| seating.table.least.is_some());
    let awaited = |watch: &WatchStatus| {
        if !watch.is_watching() || watch.problem.is_some() {
            return false;
        }
        let Some(game) = watch.game() else {
            return true;
        };
        let look = looks.as_deref().and_then(|l| l.for_game(game));
        let place = look.map(|l| &l.environment);
        if watch.table.is_some() {
            let unlaid = fits && laid.is_empty();
            return (unlaid || place.is_some_and(|p| p.pedestal)) && boards.is_empty();
        }
        let fetched = downloads
            .as_deref()
            .is_none_or(|d| d.waiting(watch.id()).is_none());
        !fetched || fits || place.is_some_and(|p| p.pedestal || p.suggests.is_some())
    };
    let now = NoTableYet(watch.as_deref().is_some_and(awaited));
    yet.set_if_neq(now);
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

    #[test]
    fn no_table_is_drawn_until_it_is_known_what_the_board_stands_on() {
        use crate::net::Target;
        let mut app = following(None);
        app.world_mut().resource_mut::<Appearances>().0[0]
            .environment
            .pedestal = true;
        app.init_resource::<NoTableYet>()
            .add_systems(Update, await_table.after(follow_look));
        let yet = |app: &mut App| {
            app.update();
            app.world().resource::<NoTableYet>().0
        };
        assert!(!yet(&mut app), "no game");
        let target = |app: &mut App, target: Target| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.start_for_test();
            watch.target = Some(target);
        };
        target(&mut app, Target::Room("AB12CD".into()));
        assert!(yet(&mut app), "a game not known yet");
        let of = |id: &str| Target::AgainstBots {
            game_def_id: id.into(),
        };
        target(&mut app, of("another"));
        assert!(!yet(&mut app), "one on the plain table");
        // Where the table is as wide as what lies on it needs, until that is laid.
        app.insert_resource(Own(Some("sanctum".into())))
            .insert_resource(Chosen("sanctum".into()));
        assert!(yet(&mut app), "a table as wide as its game needs");
        app.world_mut().resource_mut::<WatchStatus>().table =
            Some(Table::new(crate::net::tests::opened()));
        app.world_mut().resource_mut::<Appearances>().0[0]
            .environment
            .pedestal = false;
        assert!(yet(&mut app), "no board, and no cards");
        let cards = app.world_mut().spawn(Takes(Vec::new())).id();
        assert!(!yet(&mut app));
        app.world_mut().despawn(cards);
        app.world_mut().resource_mut::<WatchStatus>().table = None;
        app.world_mut().resource_mut::<Appearances>().0[0]
            .environment
            .pedestal = true;
        app.insert_resource(Own(None))
            .insert_resource(Chosen(environment::DEFAULT.into()));
        target(&mut app, of("g"));
        assert!(yet(&mut app));
        assert_eq!(
            app.world().resource::<Chosen>().0,
            "sanctum",
            "there at once"
        );
        watch_g(&mut app, true);
        assert!(yet(&mut app), "its board is not built");
        app.world_mut().spawn(BoardRoot::default());
        assert!(!yet(&mut app));
    }
}
