//! A pen beside each seat's emblem where the pieces it holds stand, for a game whose look has
//! `[captives]` (look format 28) and `[emblems]`. Nothing here names a game or says what the
//! pieces are: the look names one of a seat's details of kind `pieces` (`CaptivesLook::detail`)
//! and the piece the pen is; the server says which pieces the detail holds, in which colors.
//!
//! - **On the table**: each seat's pen lies beside its emblem, where the look puts it from the
//!   emblem's middle as the seat sees it, read from the seat's side. The detail's pieces stand
//!   on its floor, each a model of its own in its own color, facing the seat (or, a piece whose
//!   look says it looks at the seat in front, that seat), in rows from the far side: as large
//!   as on the board while they fit, all smaller together once they do not ([`lay`]). The
//!   board lays the pen and keeps what stands in it as the view says (`board.rs`: a [`Pen`]
//!   for each, a [`Floor`] under it whose children are the pieces).
//! - **Looked at by anybody**: a click on a pen shows it large over the darkened window
//!   (`spread.rs`), with what stands in it, turned to face the player; any click puts it back.
//!   It only shows.
//!
//! [`lay`] and [`held`] have no Bevy systems in them.

use bevy::picking::events::PointerClick;
use bevy::prelude::*;

use crate::appearance::{Appearances, CaptivesLook};
use crate::cursor::{Feel, Sense, TableFeel, Under};
use crate::net::WatchStatus;
use crate::net::api::Position;
use crate::spread::{self, Item, Open, Spread};

pub struct CaptivesPlugin;

impl Plugin for CaptivesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Asked>()
            .init_resource::<Shown>()
            .init_resource::<WatchStatus>()
            .add_systems(Update, look.after(spread::Waited).before(spread::Draw))
            .add_systems(Update, sense.in_set(Sense));
    }
}

/// The name of the spread of a pen looked at (`spread::Spread::who`).
pub const LOOKED: &str = "pen";

/// The most pieces a pen shows: a game that holds more is not one it was made for.
pub const MOST: usize = 48;

/// How much room each piece has against its own width, standing beside the next: at the least,
/// and at the most where the pen has room to spare.
pub const GAP: f32 = 1.12;
pub const APART: f32 = 1.6;

/// A seat's pen on the table: whose.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pen {
    pub seat: u32,
}

/// The node on a pen's floor that the pieces standing in it are under, in the pen's model's
/// own metres: whose pen it is, and what stands there now, as the board last laid it; and the
/// way a piece that looks at the seat in front (`appearance::Stands::Front`) is turned there,
/// about the vertical in the floor's own space, which is turned as the pen's emblem is.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Floor {
    pub seat: u32,
    pub holds: Vec<Held>,
    pub front: f32,
}

/// One piece standing in a pen: its kind, and its color.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Held {
    pub piece: String,
    pub color: String,
}

/// The pen the player has asked to look at: whose.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Asked(pub Option<u32>);

/// The pen spread over the window now: whose.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Shown(pub Option<u32>);

/// What stands in seat `seat`'s pen, as the view's detail says: each of its kinds as many times
/// as it counts, in the view's order, at most [`MOST`].
pub fn held(look: &CaptivesLook, position: &Position, seat: u32) -> Vec<Held> {
    position
        .view_detail_pieces(seat, &look.detail)
        .into_iter()
        .flat_map(|kind| {
            let one = Held {
                piece: kind.piece,
                color: kind.color,
            };
            std::iter::repeat_n(one, kind.count as usize)
        })
        .take(MOST)
        .collect()
}

/// Where `count` pieces stand in a room `room` wide and deep (across, and from the far side to
/// the near), each `reach` across at its full size, and how large they are against it: side by
/// side in rows, the far row first and filled first, each row about the middle; at their full
/// size while they fit, else as large as the rows that fit them largest allow, all alike. Where
/// there is room they stand further apart, up to [`APART`], and where a row has room to be
/// moved half a place aside, each row is, the other way from the one before: so a piece of a
/// row further off is seen between two of the row before it.
pub fn lay(count: usize, reach: f32, room: Vec2) -> (f32, Vec<Vec2>) {
    if count == 0 || reach <= 0.0 || room.min_element() <= 0.0 {
        return (1.0, Vec::new());
    }
    // The number of rows and of those in each that lets each piece be largest.
    let (cols, cell) = (1..=count)
        .map(|cols| {
            let rows = count.div_ceil(cols);
            (cols, (room.x / cols as f32).min(room.y / rows as f32))
        })
        .fold(
            (1, 0.0),
            |best, now| if now.1 > best.1 { now } else { best },
        );
    let scale = (cell / (reach * GAP)).min(1.0);
    let rows = count.div_ceil(cols);
    let most = reach * APART * scale;
    let step = Vec2::new(
        (room.x / cols as f32).min(most),
        (room.y / rows as f32).min(most),
    );
    // Half a place aside, where the widest row has room for it.
    let aside = if rows > 1 && (cols as f32 - 0.5) * step.x + reach * scale <= room.x + 1e-6 {
        step.x / 4.0
    } else {
        0.0
    };
    let mut out = Vec::with_capacity(count);
    for row in 0..rows {
        let here = (count - row * cols).min(cols);
        let z = (row as f32 - (rows as f32 - 1.0) / 2.0) * step.y;
        let x0 = if row % 2 == 0 { -aside } else { aside };
        for i in 0..here {
            out.push(Vec2::new(
                x0 + (i as f32 - (here as f32 - 1.0) / 2.0) * step.x,
                z,
            ));
        }
    }
    (scale, out)
}

/// A click on a seat's pen looks at it.
pub fn ask(seat: u32) -> impl Fn(On<PointerClick>, ResMut<Asked>) {
    move |click, mut asked| {
        if click.button == PointerButton::Primary {
            asked.0 = Some(seat);
        }
    }
}

/// Shows the pen asked for over the window, and puts it back when the player has done with
/// it, or when another spread takes the window.
fn look(
    mut left: MessageReader<spread::Left>,
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut asked: ResMut<Asked>,
    mut shown: ResMut<Shown>,
    mut open: ResMut<Open>,
) {
    if left.read().any(|l| l.0 == LOOKED) || open.0.as_ref().is_some_and(|s| s.who != LOOKED) {
        asked.set_if_neq(Asked(None));
    }
    let now = (|| {
        let seat = asked.0?;
        let table = watching.table.as_ref()?;
        let all = appearances.as_ref()?;
        all.for_game(&table.info.id)?.captives.as_ref()?;
        let of = table.info.seats.iter().find(|s| s.seat == seat)?;
        let spread = Spread {
            who: LOOKED,
            title: table.seat_label(seat),
            items: vec![Item::default()],
            paint: all.seat_paint(&table.info.id, &of.color, of.seat),
            leave: None,
            any_click_ends: true,
            tray: false,
        };
        Some((seat, spread))
    })();
    match now {
        Some((seat, wanted)) => {
            shown.set_if_neq(Shown(Some(seat)));
            if open.0.as_ref() != Some(&wanted) {
                open.0 = Some(wanted);
            }
        }
        None => {
            asked.set_if_neq(Asked(None));
            shown.set_if_neq(Shown(None));
            if open.0.as_ref().is_some_and(|s| s.who == LOOKED) {
                open.0 = None;
            }
        }
    }
}

/// The pointer over a pen, or what stands in it, points at it: a click looks at it.
fn sense(under: Res<Under>, pens: Query<(), With<Pen>>, mut table: ResMut<TableFeel>) {
    if under.ui {
        return;
    }
    if under.chain.iter().any(|e| pens.contains(*e)) {
        table.set_if_neq(TableFeel(Feel::Point));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_that_fit_stand_at_their_full_size_about_the_middle() {
        let (scale, at) = lay(1, 0.01, Vec2::new(0.1, 0.04));
        assert_eq!(scale, 1.0);
        assert_eq!(at, [Vec2::ZERO]);
        let (scale, at) = lay(3, 0.01, Vec2::new(0.1, 0.04));
        assert_eq!(scale, 1.0);
        // Room to spare: as far apart as they ever stand.
        let step = 0.01 * APART;
        assert_eq!(at.len(), 3);
        for (got, x) in at.iter().zip([-step, 0.0, step]) {
            assert!((got.x - x).abs() < 1e-6 && got.y.abs() < 1e-6, "{at:?}");
        }
    }

    #[test]
    fn pieces_that_do_not_fit_are_all_smaller_together_in_rows_the_far_one_filled_first() {
        let room = Vec2::new(0.1, 0.04);
        let (scale, at) = lay(20, 0.02, room);
        assert!(scale < 1.0, "{scale}");
        assert_eq!(at.len(), 20);
        let half = room / 2.0;
        let reach = 0.02 * scale / 2.0;
        for p in &at {
            assert!(
                p.x.abs() + reach <= half.x + 1e-6 && p.y.abs() + reach <= half.y + 1e-6,
                "{p:?}"
            );
        }
        for (i, a) in at.iter().enumerate() {
            for b in &at[..i] {
                assert!(a.distance(*b) >= 0.02 * scale - 1e-6, "{a:?} {b:?}");
            }
        }
        // Rows from the far side: none nearer than one laid after it.
        assert!(at.windows(2).all(|w| w[0].y <= w[1].y + 1e-6));
        // As large as any number of rows allows: one more or one fewer is no larger.
        let (fewer, _) = lay(19, 0.02, room);
        assert!(fewer >= scale);
    }

    #[test]
    fn each_row_stands_half_a_place_aside_of_the_one_before_where_there_is_room() {
        let (scale, at) = lay(6, 0.01, Vec2::new(0.1, 0.04));
        assert_eq!(scale, 1.0);
        let (far, near): (Vec<Vec2>, Vec<Vec2>) = at.iter().partition(|p| p.y < 0.0);
        assert_eq!((far.len(), near.len()), (3, 3), "{at:?}");
        let middle = |row: &[Vec2]| row.iter().map(|p| p.x).sum::<f32>() / row.len() as f32;
        let step = far[1].x - far[0].x;
        assert!(
            (middle(&near) - middle(&far) - step / 2.0).abs() < 1e-6,
            "{at:?}"
        );
        // Without room for it, a row of a pen as full as it gets stands about the middle.
        let (_, at) = lay(5, 0.01, Vec2::new(0.03, 0.03));
        let last: Vec<&Vec2> = at.iter().filter(|p| (p.y - at[4].y).abs() < 1e-6).collect();
        let middle: f32 = last.iter().map(|p| p.x).sum::<f32>() / last.len() as f32;
        assert!(middle.abs() < 1e-6, "{at:?}");
    }

    #[test]
    fn nothing_stands_in_a_pen_with_no_room_or_nothing_to_hold() {
        assert!(lay(0, 0.01, Vec2::splat(0.1)).1.is_empty());
        assert!(lay(3, 0.0, Vec2::splat(0.1)).1.is_empty());
        assert!(lay(3, 0.01, Vec2::new(0.0, 0.1)).1.is_empty());
    }

    #[test]
    fn a_pen_holds_each_kind_of_its_detail_as_many_times_as_it_counts() {
        let position: Position = serde_json::from_value(serde_json::json!({
            "cells": {},
            "ext": {"view": {"seats": {"3": {"details": [
                {"id": "pool", "label": "Pool", "kind": "pieces",
                 "pieces": [{"piece": "pawn", "color": "red", "count": 4}]},
                {"id": "captured", "label": "Captured", "kind": "pieces",
                 "pieces": [{"piece": "pawn", "color": "green", "count": 2},
                            {"piece": "priest", "color": "blue", "count": 1}]}
            ]}}}}
        }))
        .unwrap();
        let look = CaptivesLook {
            detail: "captured".into(),
            ..Default::default()
        };
        let got: Vec<(String, String)> = held(&look, &position, 3)
            .into_iter()
            .map(|h| (h.piece, h.color))
            .collect();
        let want = [("pawn", "green"), ("pawn", "green"), ("priest", "blue")];
        assert_eq!(got.len(), 3);
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.0.as_str(), g.1.as_str()), w);
        }
        assert!(held(&look, &position, 2).is_empty());
    }
}
