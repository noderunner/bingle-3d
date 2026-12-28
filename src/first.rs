//! A piece on the board's rim beside the seat that plays first, pointing the way the turns go round the table
//! from there: for a game whose look has `[first]` (look format 105) and `[emblems]`, whose view says which
//! seat that is and which way round play goes (`FirstLook`). As another seat becomes the first it is lifted
//! over the board and set down beside that one; as play turns round, it turns about where it stands. Nothing
//! here names a game.
//!
//! The board lays it (`board.rs`, which knows where each seat's emblem lies: `emblems.rs`), out of sight until
//! the view names a seat. **It points along the rim to whoever plays next**, not by a clock's hands: the next
//! in the game's order sits at the left hand of the one before where the seats sit clockwise, and at the right
//! hand where the first seat sits in front (`seating::Seating::clockwise`).
//!
//! [`Marker::stands`] and [`carried`] have no systems in them.

use std::f32::consts::PI;

use bevy::prelude::*;

use crate::appearance::{Appearances, FirstLook};
use crate::net::WatchStatus;
use crate::net::api::Position;
use crate::sounds::Cue;
use crate::status_board::first_seat;

pub struct FirstPlugin;

impl Plugin for FirstPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>()
            .add_message::<Cue>()
            .add_systems(Update, (follow, carry).chain());
    }
}

/// How long it takes from one seat to another, and to turn about where it stands, in seconds; and how high over
/// the rim it is carried, against how far it goes.
const ACROSS: f32 = 1.3;
const ABOUT: f32 = 0.6;
const OVER: f32 = 0.22;

/// The piece, and where it may stand.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Marker {
    /// Beside each seat's emblem, by its number: standing there as the look's model points, to that seat's left.
    pub beside: Vec<(u32, Transform)>,
    /// Whether the next in the game's order sits at the left hand of the one before.
    pub clockwise: bool,
}

/// On its way from where it stood to where it is to stand, so many seconds of so many.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Goes {
    from: Transform,
    to: Transform,
    secs: f32,
    takes: f32,
}

/// Which seat plays first, and whether play goes on from it in the game's own order of its seats (or against
/// it), as the view says; none while it names no seat.
pub fn said(look: &FirstLook, position: &Position) -> Option<(u32, bool)> {
    let seat = first_seat(position, &look.view)?;
    let way = (look.way.as_ref()).and_then(|key| position.ext["view"][key.as_str()].as_i64());
    Some((seat, way.unwrap_or(1) >= 0))
}

impl Marker {
    /// Where it stands beside `seat`, turned to who plays next: on in the game's order, or back in it. None
    /// for a seat with no place on the rim.
    pub fn stands(&self, seat: u32, on: bool) -> Option<Transform> {
        let (_, at) = self.beside.iter().find(|(s, _)| *s == seat)?;
        let mut at = *at;
        if on != self.clockwise {
            at.rotate_local_y(PI);
        }
        Some(at)
    }
}

/// Where it is a share `f` of its way from `from` to `to`: lifted, carried over and set down, turning as it goes.
pub fn carried(from: Transform, to: Transform, f: f32) -> Transform {
    let f = f.clamp(0.0, 1.0);
    let along = f * f * (3.0 - 2.0 * f);
    let far = from.translation.distance(to.translation);
    let mut at = Transform {
        translation: from.translation.lerp(to.translation, along),
        rotation: from.rotation.slerp(to.rotation, along),
        scale: from.scale.lerp(to.scale, along),
    };
    at.translation.y += far * OVER * (PI * f).sin();
    at
}

/// A marker, how it stands and where it is on its way to.
type Laid = (
    Entity,
    Ref<'static, Marker>,
    &'static mut Transform,
    &'static mut Visibility,
    Option<&'static Goes>,
);

/// Has it stand where the view says: at once where it was not seen yet, else on its way there.
fn follow(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut markers: Query<Laid>,
) {
    for (entity, marker, mut at, mut seen, goes) in &mut markers {
        if !watch.is_changed() && !marker.is_added() {
            continue;
        }
        let stands = watch.table.as_ref().and_then(|table| {
            let look = appearances.as_ref()?.for_game(&table.info.id)?;
            let (seat, on) = said(look.first.as_ref()?, &table.state.state)?;
            marker.stands(seat, on)
        });
        let Some(to) = stands else {
            seen.set_if_neq(Visibility::Hidden);
            commands.entity(entity).remove::<Goes>();
            continue;
        };
        if *seen == Visibility::Hidden {
            (*seen, *at) = (Visibility::Inherited, to);
            continue;
        }
        if goes.map_or(*at, |g| g.to) == to {
            continue;
        }
        let near = at.translation.distance(to.translation) < 1e-4;
        commands.entity(entity).insert(Goes {
            from: *at,
            to,
            secs: 0.0,
            takes: if near { ABOUT } else { ACROSS },
        });
    }
}

fn carry(
    mut commands: Commands,
    time: Res<Time>,
    mut going: Query<(Entity, &mut Goes, &mut Transform)>,
    mut cues: MessageWriter<Cue>,
) {
    for (entity, mut goes, mut at) in &mut going {
        goes.secs += time.delta_secs();
        *at = carried(goes.from, goes.to, goes.secs / goes.takes);
        if goes.secs >= goes.takes {
            *at = goes.to;
            commands.entity(entity).remove::<Goes>();
            cues.write(Cue::Put);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn look() -> FirstLook {
        FirstLook {
            view: "lead".into(),
            way: Some("round".into()),
            ..default()
        }
    }

    fn position(view: serde_json::Value) -> Position {
        Position {
            ext: json!({ "view": view }),
            ..default()
        }
    }

    /// Two seats across from each other: the front's rim at +z, the other's at -z.
    fn marker(clockwise: bool) -> Marker {
        let beside = |z: f32, turn: f32| {
            Transform::from_xyz(-0.1, 0.02, z).with_rotation(Quat::from_rotation_y(turn))
        };
        Marker {
            beside: vec![(1, beside(0.3, 0.0)), (2, beside(-0.3, PI))],
            clockwise,
        }
    }

    #[test]
    fn the_view_names_the_seat_and_the_way_round() {
        let of = |view| said(&look(), &position(view));
        assert_eq!(of(json!({"lead": 2, "round": 1})), Some((2, true)));
        assert_eq!(of(json!({"lead": [2, 1], "round": -1})), Some((2, false)));
        assert_eq!(of(json!({"lead": 1})), Some((1, true)), "no way said");
        assert_eq!(of(json!({"lead": 0})), Some((0, true)));
        assert_eq!(of(json!({"round": 1})), None, "nobody yet");
    }

    #[test]
    fn it_points_to_whoever_plays_next() {
        // Its model points to -x: the left hand of whoever sits in front, looking to -z.
        let points = |at: Transform| (at.rotation * Vec3::NEG_X).x.round();
        // They sit clockwise: the next in order is at the front seat's left hand.
        let sat = marker(true);
        assert_eq!(points(sat.stands(1, true).unwrap()), -1.0);
        assert_eq!(points(sat.stands(1, false).unwrap()), 1.0);
        // From across the table the left hand is the other way.
        assert_eq!(points(sat.stands(2, true).unwrap()), 1.0);
        // The first seat in front, the next at its right hand.
        assert_eq!(points(marker(false).stands(1, true).unwrap()), 1.0);
        assert_eq!(sat.stands(3, true), None, "no place on the rim");
    }

    #[test]
    fn it_is_carried_over_the_board_and_set_down() {
        let sat = marker(true);
        let (from, to) = (sat.stands(1, true).unwrap(), sat.stands(2, true).unwrap());
        assert_eq!(carried(from, to, 0.0), from);
        let half = carried(from, to, 0.5);
        assert!(half.translation.y > from.translation.y + 0.1, "{half:?}");
        let there = carried(from, to, 1.0);
        assert!(there.translation.distance(to.translation) < 1e-5);
        assert!(there.rotation.angle_between(to.rotation) < 1e-3);
        // Only turned about, it stays on the rim.
        let about = carried(from, sat.stands(1, false).unwrap(), 0.5);
        assert!((about.translation - from.translation).length() < 1e-6);
    }
}
