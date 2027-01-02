//! The action tray: choices shown as pieces of the game's look floating in a row along the
//! window's bottom, over the table, for a game whose look has `[action_tray]` (look format 30).
//! Nothing here names a game: the look says which of the game's choices are shown, left to
//! right, and as how many of which piece (a choice of how many stones to draw as that many
//! stones); the server, as ever, what may be chosen and what each choice is called.
//!
//! - **While the turn offers any of them**, they float there: each that many of its piece, in
//!   the color of the seat being played, grouped. The table is not darkened, and may be looked
//!   around, turned and clicked beside them as ever: only the pieces take the pointer.
//! - **The pointer over one** glows it in the seat's paint and draws it a little larger; the
//!   card of words says the choice's label and what it does.
//! - **A click on one** makes its choice, and sends the move where that is the whole of it
//!   (`Turn::end_with`); where the impulse goes on, the turn does. The game's panel offers no
//!   button for a choice the tray shows (`game_panel::your_turn`).
//!
//! In a headset with its HUD shown (`vr_hud.rs`, [`InHud`]), the HUD's gadget below the middle
//! of the view shows the same choices instead, and nothing is spread.
//!
//! The pieces are drawn as the table's are: this module says what is spread (`spread.rs`, whose
//! tray style lays them along the bottom), and `board.rs` lays them on its stage
//! (`board::lay_action_tray`). [`read`], which decides what is shown, has no Bevy in it.

use bevy::prelude::*;

use crate::appearance::{ActionTrayLook, Appearances};
use crate::browser::colors;
use crate::moment::Waits;
use crate::net::api::{GameInfo, Gesture};
use crate::net::{Net, WatchStatus};
use crate::play::{self, Outcome, Turn};
use crate::sounds::Cue;
use crate::spread::{self, Item, Open, Spread};

pub struct ActionTrayPlugin;

impl Plugin for ActionTrayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shown>()
            .init_resource::<WatchStatus>()
            .add_systems(
                Update,
                (heed, follow)
                    .chain()
                    .after(spread::Waited)
                    .before(spread::Draw),
            );
    }
}

/// The tray's name for its spread (`spread::Spread::who`).
pub const WHO: &str = "action tray";

/// One choice in the tray: the choice, what the game calls it and says it does, the piece it is
/// shown as, how many, and in which color.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub choice: Gesture,
    pub label: String,
    pub hint: String,
    pub piece: String,
    pub count: usize,
    pub color: String,
}

/// The tray's choices for this turn: each of the look's, left to right, that the turn offers
/// now, as one of `color`'s. None where it offers none of them.
pub fn read(look: &ActionTrayLook, info: &GameInfo, turn: &Turn, color: &str) -> Vec<Choice> {
    let offered = turn.choices();
    look.choices
        .iter()
        .filter_map(|said| {
            let choice = offered
                .iter()
                .find(|g| g.kind == "action" && g.value == said.choice)?;
            let action = info.actions.iter().find(|a| a.id == said.choice);
            Some(Choice {
                label: crate::game_panel::choice_label(info, choice),
                hint: action.map(|a| a.hint.clone()).unwrap_or_default(),
                piece: said.piece.clone(),
                count: said.count(),
                color: color.to_string(),
                choice: choice.clone(),
            })
        })
        .collect()
}

/// Whether the tray of `look` shows `choice`, so the game's panel offers no button for it.
pub fn shows(look: Option<&ActionTrayLook>, choice: &Gesture) -> bool {
    choice.kind == "action" && look.is_some_and(|l| l.choice(&choice.value).is_some())
}

/// The choices shown now: none, or those of the turn being played.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Shown(pub Vec<Choice>);

/// Whether the headset's HUD shows the tray's choices (`vr_hud.rs`), so nothing is spread.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InHud(pub bool);

/// Makes the choice shown `item`th, and sends the move with it where that is the whole of it: a
/// click on it, in the tray or in the HUD.
pub fn choose(
    item: usize,
    shown: &Shown,
    net: &Net,
    watching: &mut ResMut<WatchStatus>,
    cues: &mut MessageWriter<Cue>,
) {
    let Some(choice) = shown.0.get(item) else {
        return;
    };
    if play::end_with(net, watching, &choice.choice) != Outcome::Ignored {
        cues.write(Cue::Choose);
    }
}

/// What the player did with the tray: a click on a choice makes it.
fn heed(
    mut picked: MessageReader<spread::Picked>,
    shown: Res<Shown>,
    net: Option<Res<Net>>,
    mut watching: ResMut<WatchStatus>,
    mut cues: MessageWriter<Cue>,
) {
    for pick in picked.read().filter(|p| p.who == WHO) {
        if let Some(net) = &net {
            choose(pick.item, &shown, net, &mut watching, &mut cues);
        }
    }
}

/// Whether the tray is spread: with choices to show, no other spread open, and the HUD not
/// showing them.
fn spreads(choices: bool, others: bool, in_hud: bool) -> bool {
    choices && !others && !in_hud
}

/// What the turn being played offers of the tray's choices, and the spread they are shown by.
/// Another spread open (a choice the turn waits for on wheels, something looked at) comes first:
/// the tray is back once it is gone. Nothing is spread while the HUD shows them.
fn follow(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    in_hud: Option<Res<InHud>>,
    waits: Waits,
    mut shown: ResMut<Shown>,
    mut open: ResMut<Open>,
) {
    // Not before the move shown last has been seen.
    let waits = waits.now().spread_waits();
    let table = watching.table.as_ref().filter(|t| t.to_play() && !waits);
    let now = (|| {
        let table = table?;
        let look = appearances.as_ref()?.for_game(&table.info.id)?;
        let color = table.yours().map_or("", |s| s.color.as_str());
        Some(read(
            look.action_tray.as_ref()?,
            &table.info,
            watching.turn.as_ref()?,
            color,
        ))
    })()
    .unwrap_or_default();
    let ours = open.0.as_ref().is_some_and(|s| s.who == WHO);
    let others = open.0.is_some() && !ours;
    if shown.0 != now {
        shown.0 = now;
    }
    if !spreads(!shown.0.is_empty(), others, in_hud.is_some_and(|h| h.0)) {
        if ours {
            open.0 = None;
        }
        return;
    }
    // The paint of the seat being played, which a choice pointed at glows in.
    let paint = table
        .and_then(|t| {
            let seat = t.yours()?;
            let all = appearances.as_ref()?;
            Some(all.seat_paint(&t.info.id, &seat.color, seat.seat))
        })
        .unwrap_or(colors::TEXT);
    let wanted = Spread {
        who: WHO,
        title: String::new(),
        items: shown
            .0
            .iter()
            .map(|c| Item {
                paint: None,
                label: c.label.clone(),
                hint: c.hint.clone(),
                on_it: true,
            })
            .collect(),
        paint,
        leave: None,
        any_click_ends: false,
        tray: true,
    };
    if open.0.as_ref() != Some(&wanted) {
        open.0 = Some(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::ActionTrayChoice;
    use crate::net::api::{ActionDef, LegalSelection, Selections};

    fn look() -> ActionTrayLook {
        let choice = |choice: &str, piece: &str, count| ActionTrayChoice {
            choice: choice.into(),
            piece: piece.into(),
            count,
        };
        ActionTrayLook {
            choices: vec![
                choice("take0", "pawn", None),
                choice("take1", "round", Some(1)),
                choice("take2", "round", Some(2)),
            ],
        }
    }

    fn act(id: &str) -> LegalSelection {
        LegalSelection {
            notation: id.into(),
            action: id.into(),
            to: None,
            from: None,
            piece: None,
            aim: None,
            gestures: vec![Gesture {
                kind: "action".into(),
                value: id.into(),
            }],
            captures: Vec::new(),
            converts_to: Default::default(),
            puts: None,
            path: Vec::new(),
        }
    }

    fn turn(options: Vec<LegalSelection>) -> Turn {
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 1,
            made: vec![],
            options,
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    fn info() -> GameInfo {
        GameInfo {
            id: "t-tray".into(),
            name: "A game".into(),
            actions: vec![ActionDef {
                id: "take2".into(),
                label: "Take two".into(),
                kind: String::new(),
                hint: "Two from the pile.".into(),
                impulse: String::new(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn the_tray_is_spread_unless_another_is_or_the_hud_shows_it() {
        assert!(spreads(true, false, false));
        assert!(!spreads(false, false, false), "nothing to show");
        assert!(!spreads(true, true, false), "another spread first");
        assert!(!spreads(true, false, true), "the headset's HUD shows it");
    }

    #[test]
    fn the_look_s_choices_the_turn_offers_are_shown_in_the_look_s_order() {
        // Offered in another order, and one the look does not show.
        let t = turn(vec![act("take2"), act("other"), act("take0")]);
        let shown = read(&look(), &info(), &t, "green");
        let values: Vec<&str> = shown.iter().map(|c| c.choice.value.as_str()).collect();
        assert_eq!(values, ["take0", "take2"]);
        assert_eq!(
            (
                shown[1].piece.as_str(),
                shown[1].count,
                shown[1].color.as_str()
            ),
            ("round", 2, "green")
        );
        assert_eq!(
            (shown[1].label.as_str(), shown[1].hint.as_str()),
            ("Take two", "Two from the pile.")
        );
        assert_eq!(shown[0].count, 1);
        // None of them offered: nothing.
        assert!(read(&look(), &info(), &turn(vec![act("other")]), "green").is_empty());
    }

    #[test]
    fn the_panel_offers_no_button_for_a_choice_the_tray_shows() {
        let action = |v: &str| Gesture {
            kind: "action".into(),
            value: v.into(),
        };
        assert!(shows(Some(&look()), &action("take1")));
        assert!(!shows(Some(&look()), &action("other")));
        assert!(!shows(None, &action("take1")));
        assert!(!shows(Some(&look()), &Gesture::pos("take1")));
    }
}
