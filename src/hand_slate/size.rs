//! How large the slate is: a hand on any of its corners, the grip closed and the hand moved, draws it out or in.
//!
//! - **Nothing is drawn on the corners**: a hand that comes very near one is drawn onto it (`grasp::Handhold`).
//!   Either hand does it, the one that has the slate excepted, whose grip lets go of that.
//! - **What is held stays where it is**: the slate grows out of the hand that has it, and one that floats out of the
//!   corner across from the one that is drawn ([`way`]). The corner goes as far as the hand does along the line
//!   between the two, so taking hold of it changes nothing by itself.
//! - The size ([`SlateSize`]) is kept in `config.toml` as the corner is let go (`vr_slate_size`).
//!
//! [`way`], [`across`], [`within`] and [`corners`] have no Bevy systems in them.

use bevy::prelude::*;

use super::held::{Held, outline};
use super::{HandSlate, TheSlate};
use crate::grasp::{GraspHand, Handhold, Kind};
use crate::net::{Net, Request};
use crate::side::OnFace;

/// How small and how large the slate may be made, against its own size.
pub const SMALLEST: f32 = 0.5;
pub const LARGEST: f32 = 2.0;

/// How large the slate is, against its own size.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SlateSize(pub f32);

impl Default for SlateSize {
    fn default() -> Self {
        SlateSize(1.0)
    }
}

/// What `config.toml` keeps (`vr_slate_size`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Kept(pub Option<f32>);

/// A size a slate may have: its own for one that is none.
pub fn within(size: f32) -> f32 {
    if size.is_finite() {
        size.clamp(SMALLEST, LARGEST)
    } else {
        1.0
    }
}

/// A corner of the slate, to be drawn by: where it is, from the slate's middle at its own size.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Corner(pub(super) Vec2);

/// The corners of the slate with the section over it.
pub(super) fn corners() -> [Vec2; 4] {
    let whole = outline();
    [
        whole.min,
        Vec2::new(whole.max.x, whole.min.y),
        whole.max,
        Vec2::new(whole.min.x, whole.max.y),
    ]
}

/// The corner across from this one.
fn across(corner: Vec2) -> Vec2 {
    2.0 * outline().center() - corner
}

/// Which way over the slate this `corner` is drawn out, and how far off that is at the slate's own size: from the
/// place it is `held` by; but where that is near the corner, as from the corner across, or a little way would be
/// many times the size.
fn way(corner: Vec2, held: Vec2) -> (Vec2, f32) {
    let across = across(corner);
    let from = if corner.distance(held) < corner.distance(across) / 3.0 {
        across
    } else {
        held
    };
    let way = corner - from;
    (way.normalize_or_zero(), way.length())
}

pub(super) fn take_kept(kept: Option<Res<Kept>>, mut size: ResMut<SlateSize>) {
    if let Some(kept) = kept.and_then(|k| k.0) {
        size.0 = within(kept);
    }
}

pub(super) fn make(mut commands: Commands, slate: Res<TheSlate>) {
    for corner in corners() {
        commands.spawn((
            Name::new("A corner of the slate"),
            Corner(corner),
            Handhold::new(Kind::Corner),
            Transform::from_translation(corner.extend(0.0)),
            ChildOf(slate.made.node),
        ));
    }
}

/// A corner taken hold of: the hand that has it, by what the slate was held then, how large it was, and how far
/// along its way the hand was.
pub(super) struct Hold {
    hand: Entity,
    on: Vec2,
    size: f32,
    along: f32,
}

/// Makes the slate as large as the hand that has one of its corners draws it, and keeps that once it is let go.
pub(super) fn pull(
    mut hold: Local<Option<Hold>>,
    (open, face): (Res<HandSlate>, Res<OnFace>),
    corners: Query<&Corner>,
    hands: Query<(Entity, &GraspHand)>,
    mut held: ResMut<Held>,
    mut size: ResMut<SlateSize>,
    net: Option<Res<Net>>,
) {
    let has = |hand: &GraspHand| corners.get(hand.takes()?).ok().copied();
    let up = open.open && face.0.is_some();
    // The one that has it already goes on having it.
    let before = hold.as_ref().map(|h| h.hand);
    let holder = (hands.iter())
        .filter(|_| up)
        .filter_map(|(entity, hand)| Some((entity, hand, has(hand)?.0)))
        .max_by_key(|(entity, ..)| Some(*entity) == before);
    let Some((entity, hand, corner)) = holder else {
        if hold.take().is_some()
            && let Some(net) = net
        {
            net.send(Request::RememberSlateSize(size.0));
        }
        return;
    };
    // Taken now, or the slate has been taken by another place meanwhile.
    let taken = (hold.as_ref()).is_none_or(|h| h.hand != entity || h.on != held.on);
    if taken && held.by.is_none() {
        held.by_place(across(corner), size.0);
    }
    let Some(place) = held.place else {
        return;
    };
    let (way, far) = way(corner, held.on);
    let from = place.compute_affine().inverse();
    let along = from.transform_point3(hand.own_place()).xy().dot(way);
    if taken {
        *hold = Some(Hold {
            hand: entity,
            on: held.on,
            size: size.0,
            along,
        });
    }
    if let Some(hold) = hold.as_ref() {
        let drawn = within(hold.size + (along - hold.along) / far);
        size.set_if_neq(SlateSize(drawn));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hand_slate::held_corner;

    #[test]
    fn a_corner_is_drawn_from_what_is_held_or_from_the_one_across() {
        let held = held_corner().xy();
        let [by_hand, low, top, high] = corners();
        // Away from the hand that has it, the corner is under the hand that draws it at any size.
        for corner in [low, top, high] {
            let (way, far) = way(corner, held);
            assert!((held + way * far).distance(corner) < 1e-6);
        }
        // The one that hand is at goes as fast as any other does.
        let (to_hand, far) = way(by_hand, held);
        assert!((far - by_hand.distance(top)).abs() < 1e-6);
        assert!(to_hand.x < 0.0 && to_hand.y < 0.0);
        // Of one that floats, the corner across is what stays.
        for corner in corners() {
            let (_, far) = way(corner, across(corner));
            assert!((far - outline().size().length()).abs() < 1e-6);
            assert!(corners().iter().any(|c| c.distance(across(corner)) < 1e-6));
        }
    }

    #[test]
    fn a_size_is_kept_within_what_it_may_be() {
        assert_eq!(within(0.01), SMALLEST);
        assert_eq!(within(9.0), LARGEST);
        assert_eq!(within(f32::NAN), 1.0);
        assert_eq!(within(1.3), 1.3);
    }
}
