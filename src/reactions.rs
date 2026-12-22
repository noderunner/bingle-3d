//! When a player is asked about what they may do on another player's turn: their *reactions*,
//! which the server declines for them unless they have asked to be asked (Bingle's `docs/api.md`,
//! `GET` and `PUT …/reactions`). The escape menu's *Game Options* shows each of them, by the
//! server's name for it, and when it is asked about: when something is aimed at the player,
//! after anything any other player does, or after what chosen players do. The choice is the
//! game's, kept by the server for the seat: nothing of it is kept here.
//!
//! What is shown is the server's answer, read as the menu's page opens and after each change; a
//! change is shown as it is made ([`Reactions::change`]), before the server has answered.
//! Nothing is offered in a game with no reactions, to a spectator, to somebody who plays several
//! seats (who is asked for each in turn), or where the choice is fixed.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use bevy::prelude::*;

use crate::escape_menu::{EscapeMenu, Page};
use crate::net::session::Problem;
use crate::net::{Net, Request, WatchStatus};
use crate::table::Table;

/// `GET /api/games/{code}/reactions`, and what a change of them answers.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReactionSettings {
    pub abilities: Vec<ReactionAbility>,
    /// When each is asked about, by its id; the three below for one not set apart.
    pub choices: BTreeMap<String, Asked>,
    pub targeted: bool,
    pub ask_all: bool,
    pub ask_seats: Vec<u32>,
    /// The other players that may be named.
    pub others: Vec<OtherSeat>,
    /// The choice cannot be changed.
    pub fixed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ReactionAbility {
    pub id: String,
    pub name: String,
    pub text: String,
    /// The player has it now, rather than may come to have it.
    pub held: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OtherSeat {
    pub seat: u32,
    pub label: String,
    pub name: String,
}

/// When a reaction is asked about.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub targeted: bool,
    pub ask_all: bool,
    pub ask_seats: Vec<u32>,
}

/// `PUT /api/games/{code}/reactions`' body: what changes, of one reaction.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReactionChange {
    pub player_name: String,
    pub ability: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targeted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask_all: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ask_seats: Option<Vec<u32>>,
}

/// One of the occasions a reaction may be asked about on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion {
    /// Something is aimed at the player.
    Aimed,
    /// Any other player has done something.
    Anybody,
    /// This seat has.
    Seat(u32),
}

impl ReactionSettings {
    /// When the reaction `id` is asked about.
    pub fn of(&self, id: &str) -> Asked {
        self.choices.get(id).cloned().unwrap_or_else(|| Asked {
            targeted: self.targeted,
            ask_all: self.ask_all,
            ask_seats: self.ask_seats.clone(),
        })
    }

    /// Whether it is on that occasion.
    pub fn on(&self, id: &str, occasion: Occasion) -> bool {
        let asked = self.of(id);
        match occasion {
            Occasion::Aimed => asked.targeted,
            Occasion::Anybody => asked.ask_all,
            Occasion::Seat(seat) => asked.ask_seats.contains(&seat),
        }
    }

    /// Turns it on or off on that occasion, and says what the server is to be told.
    fn turn(&mut self, id: &str, occasion: Occasion) -> ReactionChange {
        let mut asked = self.of(id);
        let mut change = ReactionChange {
            ability: id.to_string(),
            ..default()
        };
        match occasion {
            Occasion::Aimed => {
                asked.targeted = !asked.targeted;
                change.targeted = Some(asked.targeted);
            }
            Occasion::Anybody => {
                asked.ask_all = !asked.ask_all;
                change.ask_all = Some(asked.ask_all);
            }
            Occasion::Seat(seat) => {
                if asked.ask_seats.contains(&seat) {
                    asked.ask_seats.retain(|s| *s != seat);
                } else {
                    asked.ask_seats.push(seat);
                }
                change.ask_seats = Some(asked.ask_seats.clone());
            }
        }
        self.choices.insert(id.to_string(), asked);
        change
    }
}

/// The reactions of the player's seat in the game watched, as last read.
#[derive(Resource, Debug, Default)]
pub struct Reactions {
    /// The watch they were read for.
    watch: u64,
    settings: Option<ReactionSettings>,
    /// How many of the player's changes the server has still to answer: an earlier answer does
    /// not know of them.
    unanswered: usize,
    pub problem: Option<Problem>,
    /// The page showed them last time this looked.
    open: bool,
}

/// The one seat this client plays in a game being played, by its player's name; none for a
/// spectator or for somebody who plays several.
fn player(table: &Table) -> Option<&str> {
    let mut mine = table.game.seats.iter().filter(|s| s.yours);
    let one = mine.next().filter(|_| mine.next().is_none())?;
    (table.live().status == "active").then_some(one.name.as_str())
}

impl Reactions {
    /// What there is to choose, in the game watched as `watch`.
    pub fn shown(&self, watch: &WatchStatus) -> Option<&ReactionSettings> {
        watch.table.as_ref().and_then(player)?;
        self.settings
            .as_ref()
            .filter(|s| self.watch == watch.id() && !s.fixed && !s.abilities.is_empty())
    }

    /// Turns a reaction on or off on an occasion, here and at the server.
    pub fn change(&mut self, id: &str, occasion: Occasion, net: &Net, watch: &WatchStatus) {
        let Some(name) = watch.table.as_ref().and_then(player) else {
            return;
        };
        let Some(settings) = self.settings.as_mut().filter(|_| self.watch == watch.id()) else {
            return;
        };
        let mut change = settings.turn(id, occasion);
        change.player_name = name.to_string();
        self.unanswered += 1;
        self.problem = None;
        net.send(Request::Reactions {
            watch: watch.id(),
            player_name: name.to_string(),
            change: Some(change),
        });
    }

    /// The server's answer, to a reading or to a change (`changed`).
    pub fn arrived(&mut self, changed: bool, result: Result<ReactionSettings, Problem>) {
        if changed {
            self.unanswered = self.unanswered.saturating_sub(1);
        }
        match result {
            // One that does not know of a change still on its way is set aside.
            Ok(_) if self.unanswered > 0 => {}
            Ok(settings) => self.settings = Some(settings),
            Err(problem) => {
                warn!("the reactions: {}", problem.message());
                if changed {
                    // What was shown is not so: it is read again as the page opens next.
                    self.settings = None;
                    self.problem = Some(problem);
                }
            }
        }
    }
}

pub struct ReactionsPlugin;

impl Plugin for ReactionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Reactions>().add_systems(Update, read);
    }
}

/// Reads them as the menu's *Game Options* opens over a game.
fn read(
    net: Res<Net>,
    watch: Res<WatchStatus>,
    menu: Option<Res<EscapeMenu>>,
    mut reactions: ResMut<Reactions>,
) {
    let open = menu.is_some_and(|m| m.open && m.page == Page::GameOptions);
    if reactions.watch != watch.id() {
        *reactions = Reactions {
            watch: watch.id(),
            ..default()
        };
    }
    if open == reactions.open {
        return;
    }
    let name = watch.table.as_ref().and_then(player).map(str::to_string);
    reactions.open = open;
    if let Some(player_name) = name.filter(|_| open) {
        net.send(Request::Reactions {
            watch: watch.id(),
            player_name,
            change: None,
        });
    }
}

/// How an occasion is said, on or off.
pub fn row(occasion: Occasion, others: &[OtherSeat], on: bool) -> String {
    let what = match occasion {
        Occasion::Aimed => "Ask when it is aimed at me".to_string(),
        Occasion::Anybody => "Ask after any player's action".to_string(),
        Occasion::Seat(seat) => {
            let of = others.iter().find(|o| o.seat == seat);
            let label = of.map_or("", |o| o.label.as_str());
            crate::chat::clean(if label.is_empty() { "A seat" } else { label }, 30)
        }
    };
    format!("{what}: {}", if on { "On" } else { "Off" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> ReactionSettings {
        serde_json::from_str(
            r#"{"seat": 1, "abilities": [
                {"id": "nap", "name": "Nap", "text": "Sleep.", "held": true},
                {"id": "wake", "name": "Wake", "text": "Rise.", "held": false}],
              "targeted": true, "ask_all": false, "ask_seats": [],
              "choices": {"nap": {"targeted": true, "ask_all": false, "ask_seats": [3]}},
              "others": [{"seat": 2, "color": "red", "label": "South", "name": "Ann"},
                         {"seat": 3, "color": "blue", "label": "East", "name": "Bo"}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_change_says_only_what_changes_and_is_shown_at_once() {
        let mut s = settings();
        assert!(s.on("nap", Occasion::Aimed) && s.on("nap", Occasion::Seat(3)));
        assert!(
            s.on("wake", Occasion::Aimed) && !s.on("wake", Occasion::Seat(3)),
            "one not set apart has the choice for all"
        );
        let change = s.turn("nap", Occasion::Seat(2));
        assert_eq!(
            serde_json::to_value(&change).unwrap(),
            serde_json::json!({"player_name": "", "ability": "nap", "ask_seats": [3, 2]})
        );
        assert!(s.on("nap", Occasion::Seat(2)));
        assert_eq!(s.turn("nap", Occasion::Seat(3)).ask_seats, Some(vec![2]));
        assert_eq!(s.turn("nap", Occasion::Aimed).targeted, Some(false));
        let change = s.turn("wake", Occasion::Anybody);
        assert_eq!((change.ask_all, change.targeted), (Some(true), None));
        assert!(s.on("wake", Occasion::Aimed), "the rest of it is kept");
    }

    #[test]
    fn an_answer_that_does_not_know_of_a_later_change_is_set_aside() {
        let mut r = Reactions::default();
        r.arrived(false, Ok(settings()));
        r.settings.as_mut().unwrap().turn("nap", Occasion::Anybody);
        r.settings.as_mut().unwrap().turn("nap", Occasion::Aimed);
        r.unanswered = 2;
        r.arrived(true, Ok(settings()));
        assert!(r.settings.as_ref().unwrap().on("nap", Occasion::Anybody));
        r.arrived(true, Ok(settings()));
        assert!(!r.settings.as_ref().unwrap().on("nap", Occasion::Anybody));
        r.unanswered = 1;
        r.arrived(true, Err(Problem::BadAddress("no".into())));
        assert!(r.settings.is_none() && r.problem.is_some());
    }

    #[test]
    fn an_occasion_is_said_with_the_seats_label() {
        let s = settings();
        assert_eq!(row(Occasion::Seat(3), &s.others, true), "East: On");
        assert_eq!(
            row(Occasion::Aimed, &s.others, false),
            "Ask when it is aimed at me: Off"
        );
    }
}
