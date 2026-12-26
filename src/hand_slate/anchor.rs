//! The anchor on the slate's upper left corner: a press on it lets go of the slate, which then floats in the
//! air just where it is, and another has it in the left hand again.
//!
//! - **It shows how the slate is held**: a boss of stone as the size grip's across from it, and on it a fist
//!   closed about a bar while the slate is in the hand, an open hand while it floats
//!   (`models/slate_hold.glb`, its shapes Sculta's).
//! - **Let go of, it stays in the world**, not in the room the player is tracked in: they may walk about it. Its
//!   grip sizes it there, out of the corner the hand had, and its tabs are turned as before. Put away and brought
//!   up again it is where it was left, but where that is out of sight or a walk away ([`is_near`]): then it comes
//!   to the hand, or its button would seem to do nothing.
//! - **Taken again, it comes to the hand** in a moment ([`Way`]), not all at once.
//!
//! To the pointer it is a `Grip` (`ray_pointer.rs`), so a press on it is no click on what lies behind.
//! [`at`], [`is_near`] and [`Way`] have no Bevy systems in them.

use bevy::picking::pointer::PointerId;
use bevy::prelude::*;

use super::grip::{self, FELT_TAKEN, Handle, IN, make_handle};
use super::prompt::OVER;
use super::{SHAPE, TheSlate};
use crate::panel_art::ease_out;
use crate::ray_pointer::{Pulse, RayPointer};
use crate::sounds::Cue;
use crate::words_card::Words;

/// The anchor, its parts `body` and `trim`, and its two signs, `held` and `free`.
pub const MODEL: &str = "models/slate_hold.glb";

/// How long the slate takes to come to the hand from where it floated, in seconds.
const COMES: f32 = 0.28;
/// How far from the player's eyes a slate that floats is still theirs to find, in metres, and how far to the
/// side of where they look (the cosine).
const NEAR: f32 = 1.4;
const AHEAD: f32 = 0.2;

/// Whether the slate floats, let go of, rather than being in the hand.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Floats(pub bool);

/// The anchor.
#[derive(Component)]
pub(super) struct Anchor;

/// One of its signs: whether it is the one shown while the slate floats.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sign(bool);

impl Sign {
    pub(super) const HELD: Sign = Sign(false);
    pub(super) const FREE: Sign = Sign(true);
}

/// Where the anchor's middle is on the slate, from the slate's: the stone's upper left corner, over the
/// section there.
pub fn at() -> Vec2 {
    let whole = SHAPE.whole();
    Vec2::new(IN - whole.x / 2.0, whole.y / 2.0 + OVER.tablet().y - IN)
}

/// Whether somebody whose eyes are at `eyes`, looking along their −z, has what is at `place` before them and
/// near by, in their own metres.
pub fn is_near(eyes: Transform, place: Vec3) -> bool {
    let to = (place - eyes.translation) / eyes.scale;
    to.length() <= NEAR && to.normalize_or_zero().dot(eyes.rotation * Vec3::NEG_Z) >= AHEAD
}

/// The way of the slate to the hand that takes it again: where it was, and how long ago.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    from: Transform,
    since: f32,
}

impl Way {
    pub fn begun(from: Transform) -> Self {
        Way { from, since: 0.0 }
    }

    /// `passed` seconds on, with the hand's place at `to` now: where it is, and what is left of the way.
    pub fn step(self, to: Transform, passed: f32) -> (Transform, Option<Self>) {
        let since = self.since + passed;
        if since >= COMES {
            return (to, None);
        }
        let share = ease_out(since / COMES);
        let at = Transform {
            translation: self.from.translation.lerp(to.translation, share),
            rotation: self.from.rotation.slerp(to.rotation, share),
            scale: to.scale,
        };
        (at, Some(Way { since, ..self }))
    }
}

pub(super) fn make(
    mut commands: Commands,
    slate: Res<TheSlate>,
    server: Option<Res<AssetServer>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (anchor, [_, held, free]) = make_handle(
        &mut commands,
        server.as_deref(),
        &mut materials,
        slate.made.node,
        ("The slate's anchor", MODEL, at()),
        ["trim", "held", "free"],
    );
    commands.entity(anchor).insert(Anchor);
    commands.entity(held).insert(Sign::HELD);
    commands.entity(free).insert(Sign::FREE);
}

/// Lets go of the slate, or takes it in the hand again, as a pointer's trigger is pulled on the anchor.
pub(super) fn press(
    mut held_by: Local<Option<Entity>>,
    anchors: Query<(), With<Anchor>>,
    pointers: Query<(Entity, &PointerId, &RayPointer)>,
    mut floats: ResMut<Floats>,
    mut pulses: MessageWriter<Pulse>,
    mut cues: MessageWriter<Cue>,
) {
    let by = (pointers.iter())
        .find(|(.., p)| p.holding().is_some_and(|handle| anchors.contains(handle)));
    let now = by.map(|(pointer, ..)| pointer);
    let before = std::mem::replace(&mut *held_by, now);
    let Some((_, id, _)) = by.filter(|_| before != now) else {
        return;
    };
    floats.0 = !floats.0;
    pulses.write(Pulse {
        pointer: *id,
        strength: FELT_TAKEN.0,
        seconds: FELT_TAKEN.1,
    });
    cues.write(Cue::Choose);
}

/// Shows the sign of how the slate is held.
pub(super) fn show_sign(floats: Res<Floats>, mut signs: Query<(&Sign, &mut Visibility)>) {
    for (sign, mut seen) in &mut signs {
        seen.set_if_neq(match sign.0 == floats.0 {
            true => Visibility::Inherited,
            false => Visibility::Hidden,
        });
    }
}

/// What a press on the anchor would do, while a beam is on it.
pub(super) fn words(
    floats: bool,
    anchors: &Query<&Handle, (With<Anchor>, Without<grip::SizeGrip>)>,
) -> Option<Words> {
    let lit = anchors.iter().any(|a| a.lit);
    lit.then(|| {
        let (heading, meaning) = match floats {
            false => ("Let go", "The slate stays where it is now"),
            true => ("Take hold", "The slate goes with your left hand again"),
        };
        Words::plain(heading.into(), meaning.into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_the_corner_beside_the_grips_and_over_the_hand() {
        let (anchor, grip) = (at(), grip::at());
        assert_eq!(anchor, Vec2::new(-grip.x, grip.y));
        // Neither is taken for the other.
        assert!(grip.x - anchor.x > 2.0 * grip::TAKEN.x);
    }

    #[test]
    fn a_slate_out_of_sight_or_a_walk_away_is_not_near() {
        let eyes = Transform::from_xyz(0.0, 0.5, 0.8).looking_at(Vec3::ZERO, Vec3::Y);
        assert!(is_near(eyes, Vec3::new(-0.4, 0.2, 0.3)));
        assert!(!is_near(eyes, Vec3::new(0.0, 0.5, 1.5)), "behind them");
        assert!(!is_near(eyes, Vec3::new(0.0, 0.0, -1.5)), "too far off");
    }

    #[test]
    fn taken_again_it_comes_to_the_hand_wherever_that_goes_meanwhile() {
        let from = Transform::from_xyz(1.0, 0.0, 0.0);
        let mut way = Some(Way::begun(from));
        let mut last = from.translation.x;
        for step in 0..40 {
            let Some(now) = way else {
                assert!(step > 10, "not all at once");
                return;
            };
            let hand = Transform::from_xyz(-0.01 * step as f32, 0.0, 0.0);
            let (at, left) = now.step(hand, 0.02);
            assert!(at.translation.x < last);
            last = at.translation.x;
            if left.is_none() {
                assert_eq!(at, hand);
            }
            way = left;
        }
        panic!("it never came");
    }

    #[test]
    fn the_model_has_the_parts_it_is_painted_by() {
        let mut parts = crate::assets::model_parts(MODEL);
        parts.sort();
        assert_eq!(parts, ["body", "free", "held", "trim"]);
    }
}
