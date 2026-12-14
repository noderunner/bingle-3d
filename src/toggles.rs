//! What turns parts of the table on and off: a key each, and a row each of the escape menu's
//! *Game Options* (`escape_menu.rs`). Neither is kept for the next run.
//!
//! - Coordinates (C): the board's coordinates, engraved along its edges (`coordinates.rs`).
//! - Legal moves (L): lighting every position a click would be taken on (`board.rs`). Off by
//!   default: at the start of a game every position is one, and the whole board lights up.

use bevy::input_focus::InputFocus;
use bevy::prelude::*;

use crate::board::ShowLegalMoves;
use crate::coordinates::ShowCoordinates;

pub struct TogglesPlugin;

impl Plugin for TogglesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, toggle_with_keys);
    }
}

/// What a key or a row turns on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Coordinates,
    LegalMoves,
}

impl Toggle {
    /// In the order the menu shows them.
    pub const ALL: [Toggle; 2] = [Toggle::Coordinates, Toggle::LegalMoves];

    fn key(self) -> KeyCode {
        match self {
            Toggle::Coordinates => KeyCode::KeyC,
            Toggle::LegalMoves => KeyCode::KeyL,
        }
    }

    /// The menu's row, with its key and whether it is on: "Coordinates (C): On".
    pub fn row(self, on: bool) -> String {
        let (name, key) = match self {
            Toggle::Coordinates => ("Coordinates", "C"),
            Toggle::LegalMoves => ("Legal moves", "L"),
        };
        format!("{name} ({key}): {}", if on { "On" } else { "Off" })
    }
}

/// The settings the toggles turn on and off, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Toggles<'w> {
    coordinates: ResMut<'w, ShowCoordinates>,
    legal_moves: ResMut<'w, ShowLegalMoves>,
}

impl Toggles<'_> {
    pub fn flip(&mut self, toggle: Toggle) {
        flip(
            toggle,
            Some(&mut *self.coordinates),
            Some(&mut *self.legal_moves),
        );
    }
}

/// Turns a toggle over, where there is something to turn.
pub fn flip(
    toggle: Toggle,
    coordinates: Option<&mut ShowCoordinates>,
    legal_moves: Option<&mut ShowLegalMoves>,
) {
    match toggle {
        Toggle::Coordinates => {
            if let Some(c) = coordinates {
                c.0 = !c.0;
            }
        }
        Toggle::LegalMoves => {
            if let Some(l) = legal_moves {
                l.0 = !l.0;
            }
        }
    }
}

/// Whether a toggle is on, as the menu shows it: off where there is nothing to turn on.
pub fn is_on(
    toggle: Toggle,
    coordinates: Option<&ShowCoordinates>,
    legal_moves: Option<&ShowLegalMoves>,
) -> bool {
    match toggle {
        Toggle::Coordinates => coordinates.is_some_and(|c| c.0),
        Toggle::LegalMoves => legal_moves.is_some_and(|l| l.0),
    }
}

/// C and L, whatever shows: not while a field has the keyboard.
fn toggle_with_keys(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Option<Res<InputFocus>>,
    mut toggles: Toggles,
) {
    if focus.is_some_and(|f| f.get().is_some()) {
        return;
    }
    for toggle in Toggle::ALL {
        if keys.just_pressed(toggle.key()) {
            toggles.flip(toggle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ShowCoordinates>()
            .init_resource::<ShowLegalMoves>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, toggle_with_keys);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
        keys.press(key);
        app.update();
    }

    #[test]
    fn legal_moves_start_off_and_l_turns_them_on_and_off() {
        let mut app = app();
        app.update();
        assert!(!app.world().resource::<ShowLegalMoves>().0, "off at first");
        press(&mut app, KeyCode::KeyL);
        assert!(app.world().resource::<ShowLegalMoves>().0);
        press(&mut app, KeyCode::KeyL);
        assert!(!app.world().resource::<ShowLegalMoves>().0);
        assert!(
            !app.world().resource::<ShowCoordinates>().0,
            "the other untouched"
        );
    }

    #[test]
    fn c_shows_and_hides_the_coordinates() {
        let mut app = app();
        press(&mut app, KeyCode::KeyC);
        assert!(app.world().resource::<ShowCoordinates>().0);
        press(&mut app, KeyCode::KeyC);
        assert!(!app.world().resource::<ShowCoordinates>().0);
    }

    #[test]
    fn not_while_a_field_has_the_keyboard() {
        let mut app = app();
        let field = app.world_mut().spawn_empty().id();
        app.insert_resource(InputFocus::from_entity(field));
        press(&mut app, KeyCode::KeyC);
        assert!(!app.world().resource::<ShowCoordinates>().0);
    }

    #[test]
    fn a_row_says_its_key_and_whether_it_is_on() {
        assert_eq!(Toggle::Coordinates.row(true), "Coordinates (C): On");
        assert_eq!(Toggle::LegalMoves.row(false), "Legal moves (L): Off");
        assert!(!is_on(Toggle::Coordinates, None, None));
        assert!(is_on(Toggle::LegalMoves, None, Some(&ShowLegalMoves(true))));
    }
}
