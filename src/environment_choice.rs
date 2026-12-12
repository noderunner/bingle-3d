//! A row of buttons choosing where the table stands (`environment::Chosen`), at the bottom right
//! above the other stopgap rows. A stopgap until the interface has a place for settings like this
//! one. The choice is the player's own from then on (`environment::Own`), kept in `config.toml`
//! for the next run.
//!
//! Until the player chooses, the table stands where the watched game's look suggests
//! (`[environment] suggests`), and on the plain table when it suggests nowhere or no game is
//! watched (`follow_look`).

use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::appearance::Appearances;
use crate::browser::colors;
use crate::environment::{self, Chosen, Environments, Own};
use crate::fonts::UiFonts;
use crate::net::{Net, Request, WatchStatus};

pub struct EnvironmentChoicePlugin;

impl Plugin for EnvironmentChoicePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_buttons)
            .add_systems(Update, (follow_look, color_buttons).chain());
    }
}

/// A button that takes the table to this environment, by id.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct PlaceButton(String);

fn spawn_buttons(mut commands: Commands, fonts: Res<UiFonts>, all: Res<Environments>) {
    commands
        .spawn((
            crate::login::MainOnly,
            crate::hud::BottomRight,
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                bottom: px(98),
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new("Place"),
                fonts.regular(14.0),
                TextColor(colors::MUTED),
                Pickable::IGNORE,
            ));
            for environment in &all.0 {
                row.spawn((
                    Button,
                    PlaceButton(environment.id.clone()),
                    Hovered::default(),
                    Node {
                        padding: UiRect::axes(px(10), px(4)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(colors::BUTTON),
                    observe(choose),
                    children![(
                        Text::new(environment.name.clone()),
                        fonts.semibold(13.0),
                        TextColor(colors::TEXT),
                        // Clicks land on the button, not its label.
                        Pickable::IGNORE,
                    )],
                ));
            }
        });
}

fn choose(
    activate: On<Activate>,
    buttons: Query<&PlaceButton>,
    mut chosen: ResMut<Chosen>,
    mut own: ResMut<Own>,
    net: Option<Res<Net>>,
) {
    if let Ok(button) = buttons.get(activate.entity)
        && own.0.as_deref() != Some(&button.0)
    {
        own.choose(&mut chosen, &button.0);
        if let Some(net) = net {
            net.send(Request::RememberEnvironment(button.0.clone()));
        }
    }
}

/// Takes the table where the watched game's look suggests, while the player has never chosen
/// a place; and back to the plain table when the game is left.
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

fn color_buttons(
    chosen: Res<Chosen>,
    mut buttons: Query<(&Hovered, &PlaceButton, &mut BackgroundColor)>,
) {
    for (hovered, button, mut background) in &mut buttons {
        let color = match (button.0 == chosen.0, hovered.0) {
            (true, false) => colors::CHOSEN,
            (true, true) => colors::CHOSEN_HOVER,
            (false, false) => colors::BUTTON,
            (false, true) => colors::BUTTON_HOVER,
        };
        if background.0 != color {
            background.0 = color;
        }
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
    fn a_button_makes_the_place_the_player_s_own() {
        let mut app = following(None);
        watch_g(&mut app, true);
        let button = app
            .world_mut()
            .spawn((PlaceButton(environment::DEFAULT.into()), observe(choose)))
            .id();
        app.world_mut().trigger(Activate { entity: button });
        app.update();
        assert_eq!(app.world().resource::<Chosen>().0, environment::DEFAULT);
        assert_eq!(
            app.world().resource::<Own>().0.as_deref(),
            Some(environment::DEFAULT)
        );
    }

    #[test]
    fn a_button_chooses_its_place_and_shows_it_is_chosen() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Chosen>()
            .init_resource::<Own>()
            .add_systems(Update, color_buttons);
        let garden = app
            .world_mut()
            .spawn((
                PlaceButton("garden".into()),
                Hovered::default(),
                BackgroundColor(colors::BUTTON),
                observe(choose),
            ))
            .id();
        app.world_mut().trigger(Activate { entity: garden });
        app.update();
        assert_eq!(app.world().resource::<Chosen>().0, "garden");
        assert_eq!(
            app.world().get::<BackgroundColor>(garden).unwrap().0,
            colors::CHOSEN
        );
    }
}
