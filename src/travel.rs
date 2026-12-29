//! A piece another seat moved, carried across the table from where it stood to where it went as
//! the move is shown: lifted, carried over and set down, as a hand would, so that a bot's move is
//! seen being made rather than found made. The player's own moves are carried by their own hand
//! (`hand.rs`), and are not carried again.
//!
//! What a selection carried is what its `move` event says (`Played`: the kind of piece, whose,
//! from and to); nothing is worked out by comparing positions. The board (`board::carry_moved`)
//! finds the model the piece joined where it went, and lays a copy of it where it stood, which
//! this carries there (`Traveller`); a model new there waits unseen until the copy lands. It is heard as it
//! sets out, where the game's look has a sound for it (`sounds::Cue::Move`), and all the way over. While
//! one is carried, the next move waits for it (`net::Paced::hold`). Never while an earlier
//! position is shown.
//!
//! [`carried`] has no Bevy in it.

use bevy::prelude::*;

use crate::hand::{self, Route};
use crate::net::api::Played;
use crate::net::{MovePace, Paced};
use crate::pace::Pace;
use crate::sounds::Cue;

pub struct TravelPlugin;

impl Plugin for TravelPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Cue>().add_systems(Update, fly);
    }
}

/// How long a piece carried takes across, and how much higher than it stands it is lifted, at
/// the full pitch: slower and higher than the player's own, so that it is seen.
pub const ACROSS: f32 = 0.55;
pub const OVER: f32 = 0.035;
/// How long after it lands the next move waits, at *Normal*.
pub const SETTLE: f32 = 0.25;

/// What a selection carried across the board: the kind of piece and whose, from where to where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried<'a> {
    pub piece: &'a str,
    pub color: &'a str,
    pub from: &'a str,
    pub to: &'a str,
}

/// What `played` carried across the board, where it says, unless it is a move of the player's
/// own (a seat in `mine`, not made for it), which their hand carried: none for a placement (from
/// nowhere), a piece taken off (to nowhere), one that stayed where it was, or an action that
/// names no piece.
pub fn carried<'a>(played: &'a Played, mine: &[u32]) -> Option<Carried<'a>> {
    let said = |s: &'a str| (!s.trim().is_empty()).then_some(s);
    let to = played
        .path
        .last()
        .map_or(played.to.as_str(), String::as_str);
    let carried = Carried {
        piece: said(&played.piece)?,
        color: said(&played.color)?,
        from: said(&played.from)?,
        to: said(to)?,
    };
    let own = !played.made_for && played.seat.is_some_and(|s| mine.contains(&s));
    (carried.from != carried.to && !own).then_some(carried)
}

/// A copy of a piece carried from where it stood (`from`) to where it went (`to`), going by
/// `route`; `arrives` is the model it stands for there, unseen until it lands.
#[derive(Component, Debug, Clone)]
pub struct Traveller {
    pub from: Transform,
    pub to: Transform,
    pub route: Route,
    pub secs: f32,
    pub arrives: Option<Entity>,
}

impl Traveller {
    /// A piece of a board drawn at `scale` of the full pitch, carried from `from` to `to`.
    pub fn new(from: Transform, to: Transform, scale: f32, arrives: Option<Entity>) -> Self {
        Traveller {
            from,
            to,
            route: Route {
                delay: 0.0,
                over: OVER * scale,
                across: ACROSS,
                lands: None,
            },
            secs: 0.0,
            arrives,
        }
    }

    /// How long until it has landed.
    pub fn left(&self) -> f32 {
        (self.route.delay + self.route.takes() - self.secs).max(0.0)
    }
}

/// Carries each piece on its way, and once it has landed shows the model it stands for and
/// takes it away. The next move waits for the last to land.
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    pace: Option<Res<MovePace>>,
    paced: Option<ResMut<Paced>>,
    mut travellers: Query<(Entity, &mut Traveller, &mut Transform)>,
    mut shown: Query<&mut Visibility, Without<Traveller>>,
    mut cues: MessageWriter<Cue>,
) {
    let mut longest: f32 = 0.0;
    for (entity, mut traveller, mut at) in &mut travellers {
        let set_out = traveller.secs > traveller.route.delay;
        traveller.secs += time.delta_secs();
        if !set_out && traveller.secs > traveller.route.delay {
            cues.write(Cue::Move);
        }
        let secs = traveller.secs - traveller.route.delay;
        match hand::travel_by(traveller.from, traveller.to, secs, &traveller.route) {
            Some(now) => {
                *at = now;
                longest = longest.max(traveller.left());
            }
            None => {
                if let Some(mut seen) = traveller.arrives.and_then(|a| shown.get_mut(a).ok()) {
                    *seen = Visibility::Inherited;
                }
                commands.entity(entity).despawn();
                if let Some(cue) = traveller.route.lands {
                    cues.write(cue);
                }
            }
        }
    }
    let dwell = pace.map_or(Pace::Normal, |p| p.0).dwell();
    if longest > 0.0
        && let Some(mut paced) = paced
    {
        paced.hold(longest + SETTLE * dwell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(seat: u32, from: &str, to: &str) -> Played {
        Played {
            action: "go".into(),
            piece: "pawn".into(),
            color: "red".into(),
            from: from.into(),
            to: to.into(),
            seat: Some(seat),
            ..Default::default()
        }
    }

    #[test]
    fn another_seats_piece_moved_across_the_board_is_carried() {
        assert_eq!(
            carried(&moved(2, "a1", "b3"), &[1]),
            Some(Carried {
                piece: "pawn",
                color: "red",
                from: "a1",
                to: "b3"
            })
        );
        assert_eq!(
            carried(&moved(1, "a1", "b3"), &[1]),
            None,
            "the player's own"
        );
        let made = Played {
            made_for: true,
            ..moved(1, "a1", "b3")
        };
        assert!(
            carried(&made, &[1]).is_some(),
            "made for the player: not their hand"
        );
        assert_eq!(
            carried(&moved(2, "", "b3"), &[1]),
            None,
            "placed from nowhere"
        );
        assert_eq!(carried(&moved(2, "a1", ""), &[1]), None, "taken off");
        assert_eq!(carried(&moved(2, "a1", "a1"), &[1]), None, "stayed");
        let unnamed = Played {
            piece: String::new(),
            ..moved(2, "a1", "b3")
        };
        assert_eq!(
            carried(&unnamed, &[1]),
            None,
            "an action that names no piece"
        );
        let jump = Played {
            path: vec!["c3".into(), "e5".into()],
            ..moved(2, "a1", "c3")
        };
        assert_eq!(
            carried(&jump, &[1]).map(|c| c.to),
            Some("e5"),
            "a jump lands where its path ends"
        );
    }

    #[test]
    fn a_piece_carried_lands_and_shows_what_it_stands_for() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(TravelPlugin);
        app.init_resource::<Paced>();
        let mut read = app.world().resource::<Messages<Cue>>().get_cursor();
        let mut heard = |app: &App| read.read(app.world().resource::<Messages<Cue>>()).count();
        let arrives = app.world_mut().spawn(Visibility::Hidden).id();
        let from = Transform::from_xyz(0.0, 0.0, 0.0);
        let to = Transform::from_xyz(0.5, 0.0, 0.0);
        let flying = app
            .world_mut()
            .spawn((Traveller::new(from, to, 1.0, Some(arrives)), from))
            .id();
        app.update();
        let mut longest = 0.0;
        let mut sounded = heard(&app);
        for n in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.update();
            sounded += heard(&app);
            assert!(n > 0 || sounded == 1, "heard as it sets out");
            let Some(t) = app.world().get::<Transform>(flying) else {
                break;
            };
            longest = f32::max(longest, t.translation.y);
            assert_eq!(
                app.world().get::<Visibility>(arrives),
                Some(&Visibility::Hidden),
                "unseen until it lands"
            );
        }
        assert!(app.world().get_entity(flying).is_err(), "gone once landed");
        assert!(longest > OVER * 0.5, "lifted over the board: {longest}");
        assert_eq!(sounded, 1, "and once");
        assert_eq!(
            app.world().get::<Visibility>(arrives),
            Some(&Visibility::Inherited)
        );
    }
}
