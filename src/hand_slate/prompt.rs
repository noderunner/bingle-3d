//! What the game asks of the player now, on a section of its own over the slate in the left hand: the
//! words the plaque over the action panel has in the window (`game_panel::turn_words`: "Choose an
//! action.", what an action chosen asks next, a problem with the move first), where a headset has none.
//!
//! **It always says something while the slate is up**: on another seat's turn whose it is, with that seat's
//! dots, and at the end how the game ended, in a quieter paint than what the player is asked. While the
//! server is asked what may be played next, and while what was played is still being shown, it keeps what
//! it said, so that it does not blink between two selections.
//!
//! It is a second tablet in the slate's stone (`stone_slate::make_over`), as wide as the one under it and
//! joined to its top edge, and nothing on it is pointed at. [`Prompt::of`] and [`in_a_headset`] have no Bevy systems in them.

use bevy::prelude::*;

use super::{HandSlate, SHAPE, TheSlate};
use crate::appearance::{Appearances, Face};
use crate::browser::{self, colors};
use crate::fonts::UiFonts;
use crate::game_panel;
use crate::moment::Waits;
use crate::net::WatchStatus;
use crate::panel_art::BONE;
use crate::play::{Stage, Turn};
use crate::ray_pointer::Panel;
use crate::side::OnFace;
use crate::slab_tooltip::fit_between;
use crate::stone_slate::{self, Made, Making, Shape};
use crate::table::{Said, Table};

/// The section: as wide as the slate, for two lines of large words.
pub const OVER: Shape = Shape {
    pixels: UVec2::new(SHAPE.pixels.x, 112),
    ..SHAPE
};

/// The room round the words, at the sides and over and under them; and how large they are at the most and
/// at the least.
const PAD: Vec2 = Vec2::new(22.0, 10.0);
const LARGEST: f32 = 42.0;
const SMALLEST: f32 = 17.0;
/// How large they are while nothing is asked of the player, and their paint then.
const WAITING: f32 = 30.0;
const QUIET: Color = Color::srgb(0.66, 0.64, 0.6);

/// What the section says.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    /// A problem with the move, said first.
    pub problem: Option<String>,
    pub says: Says,
    pub face: Face,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    /// What the player is asked.
    Asks(String),
    /// How the game stands while nothing is asked of them, and the paints of each seat it names.
    Stands(Vec<Said>, Vec<(u32, Vec<Color>)>),
}

impl Prompt {
    /// What is said of a table and the player's turn at it; `None` to keep what was said. `waits`: what was
    /// played last is still being shown.
    pub fn of(
        table: &Table,
        turn: Option<&Turn>,
        appearances: &Appearances,
        waits: bool,
    ) -> Option<Self> {
        let face = appearances
            .for_game(&table.info.id)
            .and_then(|look| look.action_panel.as_ref()?.bar.as_ref())
            .map(|bar| bar.face)
            .unwrap_or_default();
        let mut problem = None;
        let mut says = None;
        if let Some(turn) = turn.filter(|_| table.to_play()) {
            if waits {
                return None;
            }
            let told = game_panel::turn_words(table, turn, appearances);
            if told.hint.is_empty() && told.problem.is_none() && turn.stage == Stage::Asking {
                return None;
            }
            problem = told.problem;
            let words = in_a_headset(&told.hint);
            if !words.is_empty() || problem.is_some() {
                says = Some(Says::Asks(words));
            }
        }
        let says = says.unwrap_or_else(|| {
            let line = table.told();
            let paints = line
                .iter()
                .filter_map(|said| match said {
                    Said::Seat(seat) => {
                        Some((*seat, game_panel::seat_paints(table, appearances, *seat)))
                    }
                    Said::Words(_) => None,
                })
                .collect();
            Says::Stands(line, paints)
        });
        Some(Prompt {
            problem,
            says,
            face,
        })
    }
}

/// What the client's own words for a turn (`game_panel::hint`) say of a mouse and a keyboard, and what is
/// said for it to a player in a headset, who points with a beam and moves figures by hand. The first that is
/// there goes first.
const FOR_A_MOUSE: [(&str, &str); 4] = [
    (" (Enter)", ""),
    ("; a right-click puts it back", ""),
    ("Click where it goes", "Put it where it goes"),
    ("Click ", "Choose "),
];

/// What a turn asks as it is said to a player in a headset ([`FOR_A_MOUSE`]).
pub fn in_a_headset(words: &str) -> String {
    FOR_A_MOUSE
        .iter()
        .fold(words.to_string(), |words, (mouse, headset)| {
            words.replace(mouse, headset)
        })
}

/// Makes the section, in the stone of `slate`, and the node its words are in.
pub fn make(commands: &mut Commands, making: &mut Making, slate: Made) -> (Made, Entity) {
    let name = "What is asked, over the slate";
    let made = stone_slate::make_over(commands, making, name, OVER, (slate, SHAPE));
    commands
        .entity(made.hung.quad)
        .remove::<Panel>()
        .insert(Pickable::IGNORE);
    let page = commands
        .spawn((
            Name::new("What is asked"),
            UiTargetCamera(made.hung.camera),
            Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::axes(px(PAD.x), px(PAD.y)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(2),
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    (made, page)
}

/// Writes what is asked on the section while the slate is up, again only as it changes.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn tell(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    (open, face): (Res<HandSlate>, Res<OnFace>),
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    waits: Waits,
    fonts: Option<Res<UiFonts>>,
    mut told: Local<Option<Prompt>>,
) {
    let (Some(slate), Some(appearances), Some(fonts)) = (slate, appearances, fonts) else {
        return;
    };
    let Some(table) = watching.table.as_ref() else {
        // Another game's words are not kept for the next one.
        if told.take().is_some() {
            commands.entity(slate.asks).despawn_related::<Children>();
        }
        return;
    };
    if !open.open || face.0.is_none() {
        return;
    }
    let waits = waits.now().panel_waits();
    let Some(next) = Prompt::of(table, watching.turn.as_ref(), &appearances, waits) else {
        return;
    };
    if told.as_ref() == Some(&next) {
        return;
    }
    write(&mut commands.entity(slate.asks), &fonts, &next);
    *told = Some(next);
}

fn write(page: &mut EntityCommands, fonts: &UiFonts, prompt: &Prompt) {
    let lettering = |px: f32| match prompt.face {
        Face::Serif => fonts.serif(px),
        Face::Sans => fonts.semibold(px),
    };
    let room = OVER.pixels.as_vec2() - 2.0 * PAD;
    page.despawn_related::<Children>().with_children(|page| {
        let mut line = |words: &str, font: TextFont, paint: Color| {
            page.spawn((
                Text::new(words.to_string()),
                font,
                TextColor(paint),
                TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                Node {
                    // In pixels: its height is found before a share of the page's width is known.
                    max_width: px(room.x),
                    ..default()
                },
            ));
        };
        match &prompt.says {
            Says::Asks(words) => {
                let paragraphs: Vec<&str> = prompt
                    .problem
                    .iter()
                    .map(String::as_str)
                    .chain([words.as_str()])
                    .filter(|p| !p.is_empty())
                    .collect();
                let size = fit_between(&paragraphs, room, SMALLEST, LARGEST);
                if let Some(problem) = &prompt.problem {
                    line(problem, fonts.semibold(size), colors::WARN);
                }
                if !words.is_empty() {
                    line(words, lettering(size), BONE);
                }
            }
            Says::Stands(said, paints) => {
                let dots = |seat: u32| {
                    paints
                        .iter()
                        .find(|(s, _)| *s == seat)
                        .map(|(_, paints)| paints.clone())
                        .unwrap_or_default()
                };
                page.spawn(browser::said(
                    lettering(WAITING),
                    QUIET,
                    said,
                    &dots,
                    WAITING * 0.7,
                ));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::api::{GameInfo, Gesture, LegalSelection, Selections};
    use crate::table::words;

    /// A game of two seats, this client the first, in this status with this seat on impulse, whose view
    /// says this is asked.
    fn table(status: &str, seat: u32, asked: &str) -> Table {
        let read = |json: String| serde_json::from_str(&json).unwrap();
        Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: GameInfo {
                id: "g".into(),
                name: "A game".into(),
                seats: serde_json::from_str(
                    r#"[{"seat":1,"color":"n","label":"North"},{"seat":2,"color":"s","label":"South"}]"#,
                )
                .unwrap(),
                ..GameInfo::default()
            },
            game: serde_json::from_str(&format!(
                r#"{{"game_def_id":"g","status":"{status}","seats":[{{"seat":1,"color":"n","name":"Ann",
                "yours":true}},{{"seat":2,"color":"s","name":"Bea"}}]}}"#
            ))
            .unwrap(),
            state: read(format!(
                r#"{{"state":{{"cells":{{}},"ext":{{"view":{{"impulse":"{asked}"}}}}}},
                "status":"{status}","move_seq":4,"impulse_seat":{seat}}}"#
            )),
            bots: vec![],
            factions: Default::default(),
        })
    }

    fn answered() -> Turn {
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![LegalSelection {
                notation: "a".into(),
                action: "place".into(),
                gestures: vec![Gesture::pos("a")],
                ..Default::default()
            }],
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    #[test]
    fn it_says_what_the_player_is_asked_on_their_turn() {
        let looks = Appearances(vec![]);
        let table = table("active", 1, "Choose an action.");
        let said = Prompt::of(&table, Some(&answered()), &looks, false).unwrap();
        assert_eq!(said.says, Says::Asks("Choose an action.".into()));
        assert_eq!(said.problem, None);
        // While the server is asked, or what was played is still shown, it keeps what it said.
        assert_eq!(
            Prompt::of(&table, Some(&Turn::new(1)), &looks, false),
            None,
            "asking"
        );
        assert_eq!(Prompt::of(&table, Some(&answered()), &looks, true), None);
    }

    #[test]
    fn it_says_whose_turn_it_is_on_another_seat_s() {
        let looks = Appearances(vec![]);
        // What the other seat is asked is not said as if the player were.
        let table = table("active", 2, "Choose an action.");
        let said = Prompt::of(&table, None, &looks, false).unwrap();
        let Says::Stands(line, paints) = said.says else {
            panic!("{said:?}");
        };
        assert_eq!(words(&line), "Bea to move.");
        assert_eq!(paints.len(), 1);
        assert_eq!(paints[0].0, 2);
        assert!(!paints[0].1.is_empty(), "its dots");
    }

    #[test]
    fn a_player_in_a_headset_is_told_of_no_mouse_and_no_keys() {
        for (window, headset) in [
            (game_panel::MOVE_HINT, "Select a piece to move."),
            (game_panel::PICK_HINT, "Choose a piece glowing red."),
            (game_panel::DESTINATION_HINT, "Select destination."),
            (
                "Select destination, or Submit (Enter) to end the move.",
                "Select destination, or Submit to end the move.",
            ),
            (
                "Click where it goes; a right-click puts it back.",
                "Put it where it goes.",
            ),
            ("Click where to play.", "Choose where to play."),
            ("Click what to move.", "Choose what to move."),
            (
                "Click where to go on, or Submit (Enter) to end the move.",
                "Choose where to go on, or Submit to end the move.",
            ),
            ("Choose an action.", "Choose an action."),
        ] {
            assert_eq!(in_a_headset(window), headset);
        }
        // What the turn says without the game's own words is said so too.
        let table = table("active", 1, "");
        let said = Prompt::of(&table, Some(&answered()), &Appearances(vec![]), false).unwrap();
        assert_eq!(said.says, Says::Asks("Choose where to play.".into()));
    }

    #[test]
    fn long_words_are_written_smaller_and_fit() {
        let room = OVER.pixels.as_vec2() - 2.0 * PAD;
        let size = |words: &str| fit_between(&[words], room, SMALLEST, LARGEST);
        assert_eq!(size("Choose an action."), LARGEST);
        let long = "Choose a unit to move, then the area it goes to, or end the turn as it is now";
        assert!((SMALLEST..LARGEST).contains(&size(long)));
        assert!(size(long) > 24.0, "still read at arm's length");
    }

    #[test]
    fn it_is_as_wide_as_the_slate_and_much_lower() {
        assert_eq!(OVER.tablet().x, SHAPE.tablet().x);
        assert!(OVER.tablet().y < SHAPE.tablet().y / 3.0);
    }
}
