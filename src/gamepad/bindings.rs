//! What a controller's buttons do and how its sticks feel: the player's to change on the escape
//! menu's *Controller* page, and kept in `config.toml` (`[controller]`). Plain data, with no Bevy
//! systems in it; `gamepad.rs` carries the actions out.
//!
//! The sticks and the directional pad are not given out: they are the pointer's, the camera's
//! and the jumps' (the two sticks may change places). Every other button does what the player
//! says, one button for an action at the most. **An action without which the menu could not be
//! reached again (`Action::needed`) always has a button.**

use std::collections::BTreeMap;

use bevy::input::gamepad::GamepadButton;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// What a controller's button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    /// The pointer's button: down and up with it, so a piece is dragged with it held.
    Click,
    /// Back a step from whatever is open, or in the move being built.
    Back,
    /// Play the move built, say that what is shown was read, or send a form.
    Play,
    /// The camera looks at the place under the pointer.
    LookAt,
    /// To the panel before, or the wheel a notch back.
    Previous,
    /// To the next panel, or the wheel a notch on.
    Next,
    /// The camera comes closer, or the free camera rises.
    Closer,
    /// The camera goes further, or the free camera sinks.
    Further,
    /// The free camera, begun and ended.
    FreeCamera,
    /// The camera goes back to the board as it is framed.
    Home,
    /// The escape menu, opened and closed.
    Menu,
    /// The player's seat's card, opened and closed.
    Card,
    /// The game's chat, opened and closed.
    Chat,
    /// The game's moves, opened and closed.
    Moves,
}

impl Action {
    /// Every action, in the page's order.
    pub const ALL: [Action; 14] = [
        Action::Click,
        Action::Back,
        Action::Play,
        Action::LookAt,
        Action::Previous,
        Action::Next,
        Action::Closer,
        Action::Further,
        Action::FreeCamera,
        Action::Home,
        Action::Menu,
        Action::Card,
        Action::Chat,
        Action::Moves,
    ];

    /// The word it is kept under in `config.toml`.
    pub fn word(self) -> &'static str {
        match self {
            Action::Click => "click",
            Action::Back => "back",
            Action::Play => "play",
            Action::LookAt => "look_at",
            Action::Previous => "previous",
            Action::Next => "next",
            Action::Closer => "closer",
            Action::Further => "further",
            Action::FreeCamera => "free_camera",
            Action::Home => "camera_home",
            Action::Menu => "menu",
            Action::Card => "seat_card",
            Action::Chat => "chat",
            Action::Moves => "moves",
        }
    }

    /// What it does, in a player's words.
    pub fn does(self) -> &'static str {
        match self {
            Action::Click => "Click, or hold to drag",
            Action::Back => "Go back, or undo a choice",
            Action::Play => "Play the move, or OK",
            Action::LookAt => "Look at the place pointed at",
            Action::Previous => "Previous panel, or fewer",
            Action::Next => "Next panel, or more",
            Action::Closer => "Closer (flying: up)",
            Action::Further => "Further (flying: down)",
            Action::FreeCamera => "Free camera",
            Action::Home => "Camera back to the board",
            Action::Menu => "This menu",
            Action::Card => "Your seat's card",
            Action::Chat => "The chat",
            Action::Moves => "The moves so far",
        }
    }

    /// Whether some button must do it: without it a controller could not come back to the page
    /// that gives the buttons out.
    pub fn needed(self) -> bool {
        matches!(self, Action::Click | Action::Menu)
    }

    /// The button that does it until the player says otherwise.
    pub fn default_button(self) -> Option<PadButton> {
        Some(match self {
            Action::Click => PadButton::A,
            Action::Back => PadButton::B,
            Action::Play => PadButton::X,
            Action::LookAt => PadButton::Y,
            Action::Previous => PadButton::LeftBumper,
            Action::Next => PadButton::RightBumper,
            Action::Closer => PadButton::RightTrigger,
            Action::Further => PadButton::LeftTrigger,
            Action::FreeCamera => PadButton::LeftStick,
            Action::Home => PadButton::RightStick,
            Action::Menu => PadButton::Menu,
            Action::Card => PadButton::View,
            Action::Chat | Action::Moves => return None,
        })
    }
}

/// A controller's button that may be given an action, by where it is on an Xbox controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    View,
    Menu,
    LeftStick,
    RightStick,
}

/// Whose names a controller's buttons go by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Family {
    #[default]
    Xbox,
    /// Valve's: a Steam Controller or a Steam Deck, read by itself.
    Steam,
}

impl Family {
    /// By the maker and the product a controller says it is. What Steam makes up for the games
    /// it starts is an Xbox controller, whatever the player holds.
    pub fn of(vendor: Option<u16>, product: Option<u16>) -> Family {
        const VALVE: u16 = 0x28de;
        const STEAMS_VIRTUAL: u16 = 0x11ff;
        match (vendor, product) {
            (Some(VALVE), p) if p != Some(STEAMS_VIRTUAL) => Family::Steam,
            _ => Family::Xbox,
        }
    }
}

impl PadButton {
    pub const ALL: [PadButton; 12] = [
        PadButton::A,
        PadButton::B,
        PadButton::X,
        PadButton::Y,
        PadButton::LeftBumper,
        PadButton::RightBumper,
        PadButton::LeftTrigger,
        PadButton::RightTrigger,
        PadButton::View,
        PadButton::Menu,
        PadButton::LeftStick,
        PadButton::RightStick,
    ];

    /// Bevy's name for it.
    pub fn code(self) -> GamepadButton {
        match self {
            PadButton::A => GamepadButton::South,
            PadButton::B => GamepadButton::East,
            PadButton::X => GamepadButton::West,
            PadButton::Y => GamepadButton::North,
            PadButton::LeftBumper => GamepadButton::LeftTrigger,
            PadButton::RightBumper => GamepadButton::RightTrigger,
            PadButton::LeftTrigger => GamepadButton::LeftTrigger2,
            PadButton::RightTrigger => GamepadButton::RightTrigger2,
            PadButton::View => GamepadButton::Select,
            PadButton::Menu => GamepadButton::Start,
            PadButton::LeftStick => GamepadButton::LeftThumb,
            PadButton::RightStick => GamepadButton::RightThumb,
        }
    }

    /// The word it is kept under in `config.toml`.
    pub fn word(self) -> &'static str {
        match self {
            PadButton::A => "a",
            PadButton::B => "b",
            PadButton::X => "x",
            PadButton::Y => "y",
            PadButton::LeftBumper => "lb",
            PadButton::RightBumper => "rb",
            PadButton::LeftTrigger => "lt",
            PadButton::RightTrigger => "rt",
            PadButton::View => "view",
            PadButton::Menu => "menu",
            PadButton::LeftStick => "left_stick",
            PadButton::RightStick => "right_stick",
        }
    }

    /// What it is called on the controller.
    pub fn label(self, family: Family) -> &'static str {
        let steam = family == Family::Steam;
        match self {
            PadButton::A => "A",
            PadButton::B => "B",
            PadButton::X => "X",
            PadButton::Y => "Y",
            PadButton::LeftBumper if steam => "L1",
            PadButton::RightBumper if steam => "R1",
            PadButton::LeftTrigger if steam => "L2",
            PadButton::RightTrigger if steam => "R2",
            PadButton::LeftBumper => "LB",
            PadButton::RightBumper => "RB",
            PadButton::LeftTrigger => "LT",
            PadButton::RightTrigger => "RT",
            PadButton::View => "View",
            PadButton::Menu => "Menu",
            PadButton::LeftStick => "Left stick, pressed",
            PadButton::RightStick => "Right stick, pressed",
        }
    }
}

/// How fast a stick moves something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Speed {
    Slow,
    #[default]
    Normal,
    Fast,
}

impl Speed {
    const ALL: [Speed; 3] = [Speed::Slow, Speed::Normal, Speed::Fast];

    pub fn next(self) -> Speed {
        match self {
            Speed::Slow => Speed::Normal,
            Speed::Normal => Speed::Fast,
            Speed::Fast => Speed::Slow,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Speed::Slow => "slow",
            Speed::Normal => "normal",
            Speed::Fast => "fast",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Speed::Slow => "Slow",
            Speed::Normal => "Normal",
            Speed::Fast => "Fast",
        }
    }

    /// Against the normal speed.
    pub fn times(self) -> f32 {
        match self {
            Speed::Slow => 0.6,
            Speed::Normal => 1.0,
            Speed::Fast => 1.6,
        }
    }
}

/// What the player has said of the controller: which button does what, and how the sticks feel.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    buttons: BTreeMap<Action, PadButton>,
    pub pointer: Speed,
    pub camera: Speed,
    /// To push the camera's stick up is to look down.
    pub invert: bool,
    /// The pointer is the right stick's, and the camera the left's.
    pub swap: bool,
}

impl Default for Controller {
    fn default() -> Self {
        Controller {
            buttons: Action::ALL
                .into_iter()
                .filter_map(|a| Some((a, a.default_button()?)))
                .collect(),
            pointer: Speed::default(),
            camera: Speed::default(),
            invert: false,
            swap: false,
        }
    }
}

/// Why a button cannot be given an action: another cannot do without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needed(pub Action);

impl Controller {
    /// The button that does `action`, if one does.
    pub fn button(&self, action: Action) -> Option<PadButton> {
        self.buttons.get(&action).copied()
    }

    /// What `button` does, if anything.
    pub fn action(&self, button: PadButton) -> Option<Action> {
        self.buttons
            .iter()
            .find(|(_, b)| **b == button)
            .map(|(a, _)| *a)
    }

    /// Gives `action` this button. What the button did before gets the one `action` had, so
    /// that nothing is left without one that had one; where `action` had none, it is, unless it
    /// is needed.
    pub fn bind(&mut self, action: Action, button: PadButton) -> Result<(), Needed> {
        let had = self.button(action);
        let before = self.action(button).filter(|a| *a != action);
        if let Some(before) = before {
            match had {
                Some(had) => {
                    self.buttons.insert(before, had);
                }
                None if before.needed() => return Err(Needed(before)),
                None => {
                    self.buttons.remove(&before);
                }
            }
        }
        self.buttons.insert(action, button);
        Ok(())
    }

    /// As it is kept: only what is not as it comes.
    pub fn kept(&self) -> Kept {
        let usual = Controller::default();
        let speed = |now: Speed| (now != Speed::default()).then(|| now.word().to_string());
        Kept {
            buttons: Action::ALL
                .into_iter()
                .filter(|a| self.button(*a) != usual.button(*a))
                .map(|a| {
                    let word = self.button(a).map_or(NONE, PadButton::word);
                    (a.word().to_string(), word.to_string())
                })
                .collect(),
            pointer_speed: speed(self.pointer),
            camera_speed: speed(self.camera),
            invert_look: self.invert,
            swap_sticks: self.swap,
        }
    }

    /// What was kept, and what of it cannot be read (in words, for the log). Written by hand,
    /// it may give a button twice, or take one that is needed: the buttons are then as they
    /// come.
    pub fn read(kept: &Kept) -> (Controller, Vec<String>) {
        let mut out = Controller {
            invert: kept.invert_look,
            swap: kept.swap_sticks,
            ..default()
        };
        let mut problems = Vec::new();
        for (word, button) in &kept.buttons {
            let Some(action) = Action::ALL.into_iter().find(|a| a.word() == word) else {
                problems.push(format!("controller.buttons: no action {word:?}"));
                continue;
            };
            if button == NONE {
                out.buttons.remove(&action);
            } else if let Some(b) = PadButton::ALL.into_iter().find(|b| b.word() == button) {
                out.buttons.insert(action, b);
            } else {
                problems.push(format!("controller.buttons.{word}: no button {button:?}"));
            }
        }
        let twice = PadButton::ALL
            .into_iter()
            .find(|b| out.buttons.values().filter(|x| *x == b).count() > 1);
        let without = Action::ALL
            .into_iter()
            .find(|a| a.needed() && out.button(*a).is_none());
        if let Some(button) = twice {
            problems.push(format!(
                "controller.buttons: {:?} is given twice",
                button.word()
            ));
        }
        if let Some(action) = without {
            problems.push(format!(
                "controller.buttons: {:?} needs a button",
                action.word()
            ));
        }
        if twice.is_some() || without.is_some() {
            out.buttons = Controller::default().buttons;
        }
        let mut speed = |name: &str, word: &Option<String>| {
            let Some(word) = word else {
                return Speed::default();
            };
            let found = Speed::ALL.into_iter().find(|s| s.word() == word);
            if found.is_none() {
                problems.push(format!("controller.{name}: {word:?} is no speed"));
            }
            found.unwrap_or_default()
        };
        out.pointer = speed("pointer_speed", &kept.pointer_speed);
        out.camera = speed("camera_speed", &kept.camera_speed);
        (out, problems)
    }
}

/// The word for no button.
const NONE: &str = "none";

/// What `config.toml` keeps of it, under `[controller]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// How fast the pointer goes: `slow`, `normal` or `fast`; `normal` when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pointer_speed: Option<String>,
    /// How fast the camera turns: `slow`, `normal` or `fast`; `normal` when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera_speed: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invert_look: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub swap_sticks: bool,
    /// The button for each action that has not its usual one: `a`, `lb`, `left_stick`, or
    /// `none`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub buttons: BTreeMap<String, String>,
}

impl Kept {
    /// Whether everything is as it comes, and nothing need be written.
    pub fn is_usual(&self) -> bool {
        *self == Kept::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_button_does_something_and_none_does_two_things() {
        let usual = Controller::default();
        for button in PadButton::ALL {
            assert!(usual.action(button).is_some(), "{button:?}");
        }
        let given: BTreeSet<PadButton> = Action::ALL
            .iter()
            .filter_map(|a| a.default_button())
            .collect();
        assert_eq!(given.len(), PadButton::ALL.len());
        let words: BTreeSet<&str> = Action::ALL.iter().map(|a| a.word()).collect();
        assert_eq!(
            words.len(),
            Action::ALL.len(),
            "each kept under its own word"
        );
        let words: BTreeSet<&str> = PadButton::ALL.iter().map(|b| b.word()).collect();
        assert_eq!(words.len(), PadButton::ALL.len());
    }

    #[test]
    fn a_button_given_to_another_action_changes_places_with_its_own() {
        let mut c = Controller::default();
        c.bind(Action::Play, PadButton::Y).unwrap();
        assert_eq!(c.button(Action::Play), Some(PadButton::Y));
        assert_eq!(c.button(Action::LookAt), Some(PadButton::X), "what Y did");
        // Its own again: nothing changes.
        let before = c.clone();
        c.bind(Action::Play, PadButton::Y).unwrap();
        assert_eq!(c, before);
    }

    #[test]
    fn an_action_with_no_button_takes_one_but_not_the_last_way_to_the_menu() {
        let mut c = Controller::default();
        assert_eq!(c.button(Action::Chat), None);
        c.bind(Action::Chat, PadButton::View).unwrap();
        assert_eq!(c.button(Action::Card), None, "View was its");
        assert_eq!(
            c.bind(Action::Moves, PadButton::A),
            Err(Needed(Action::Click))
        );
        assert_eq!(c.button(Action::Click), Some(PadButton::A), "as it was");
        // With one of its own, a needed action's button is only exchanged.
        c.bind(Action::Chat, PadButton::A).unwrap();
        assert_eq!(c.button(Action::Click), Some(PadButton::View));
    }

    #[test]
    fn what_is_kept_is_read_back_and_only_what_was_changed_is_kept() {
        assert!(Controller::default().kept().is_usual());
        let mut c = Controller {
            camera: Speed::Fast,
            invert: true,
            ..default()
        };
        c.bind(Action::Chat, PadButton::View).unwrap();
        c.bind(Action::Play, PadButton::B).unwrap();
        let kept = c.kept();
        assert_eq!(kept.buttons["seat_card"], "none");
        assert_eq!(kept.buttons.len(), 4, "{:?}", kept.buttons);
        let text = toml::to_string(&kept).unwrap();
        let read: Kept = toml::from_str(&text).unwrap();
        assert_eq!(Controller::read(&read), (c, vec![]));
    }

    #[test]
    fn what_cannot_be_read_is_said_and_left_as_it_comes() {
        let read = |text: &str| Controller::read(&toml::from_str(text).unwrap());
        let (c, problems) =
            read("pointer_speed = \"warp\"\n[buttons]\nclick = \"q\"\ndance = \"a\"\n");
        assert_eq!(c, Controller::default());
        assert_eq!(problems.len(), 3, "{problems:?}");
        let (c, problems) = read("[buttons]\nplay = \"a\"\n");
        assert_eq!(c, Controller::default(), "A is the click's");
        assert_eq!(problems.len(), 1);
        let (c, problems) = read("[buttons]\nmenu = \"none\"\n");
        assert_eq!(c, Controller::default(), "the menu needs one");
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn a_controller_is_named_as_it_is_labelled() {
        let steam = Family::of(Some(0x28de), Some(0x1302));
        assert_eq!(steam, Family::Steam);
        assert_eq!(PadButton::LeftBumper.label(steam), "L1");
        // What Steam makes up for a game is an Xbox controller.
        for (vendor, product) in [(0x28de, 0x11ff), (0x045e, 0x0b12), (0x046d, 0xc21d)] {
            let family = Family::of(Some(vendor), Some(product));
            assert_eq!(PadButton::LeftBumper.label(family), "LB");
        }
        assert_eq!(Family::of(None, None), Family::Xbox);
    }
}
