//! How the slate is held: in a hand of the player's, which lets go of it and takes it again with its grip.
//!
//! - **A grip closed by the hand that has it lets go of it**: it floats in the air just where it is, and both hands
//!   are free. It need not be kept closed to carry it.
//! - **A hand brought to an edge of one that floats is drawn onto that** (`grasp::Handhold`), either hand and any
//!   of the four, and its grip closed there takes the slate again: by that place, and turned as it is then. The
//!   edge comes between its fingers in a moment ([`Held::step`]), and nothing else of it moves.
//! - **Let go of, it stays in the world**, not in the room the player is tracked in: they may walk about it. Put
//!   away and brought up again it is where it was left, but where that is out of sight or of reach ([`is_near`]):
//!   then it is in the left hand as at first, or its button would seem to do nothing. Put away in a hand, it comes
//!   up in the left one.
//!
//! The corners go before the edges: a grip closed on one sizes it (`hand_slate/size.rs`). [`Held`], [`outline`]
//! and [`is_near`] have no Bevy systems in them.

use bevy::prelude::*;

use super::prompt::OVER;
use super::size::{Corner, SlateSize};
use super::{HandSlate, HandsAt, SHAPE, TheSlate, held, held_corner};
use crate::grasp::{self, GraspHand, Handhold, Kind, Side};
use crate::side::OnFace;
use crate::sounds::Cue;
use crate::table_size::measured;

/// How far from the player's eyes a slate that floats is still theirs to take, in metres, which is as far as a hand
/// held out goes; and how far to the side of where they look (the cosine).
const NEAR: f32 = 1.0;
const AHEAD: f32 = 0.2;

/// An edge of the slate, to be taken by.
#[derive(Component)]
pub(super) struct Edge;

/// Which hand has the slate, by what place on it, and where that is.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// None while it floats, let go of.
    pub by: Option<Side>,
    /// The place on it, from its middle at its own size: what stays where it is as the slate is sized.
    pub(super) on: Vec2,
    /// Where that place is from the hand and how the slate is turned there, in the player's own metres; and where it
    /// comes to.
    from: Transform,
    to: Vec3,
    /// Where it is in the world, once the slate has been drawn.
    pub(super) place: Option<Transform>,
}

/// In the left hand, by its lower left corner.
impl Default for Held {
    fn default() -> Self {
        Held {
            by: Some(Side::Left),
            on: held_corner().xy(),
            from: held(),
            to: held().translation,
            place: None,
        }
    }
}

impl Held {
    /// It is held by another place `on` it from here on, and is where it was, `size` times as large as its own.
    pub(super) fn by_place(&mut self, on: Vec2, size: f32) {
        let by = (on - self.on).extend(0.0) * size;
        if let Some(place) = &mut self.place {
            place.translation = place.transform_point(by);
        }
        self.on = on;
    }

    /// Where on the slate a place `at` of the world is, from its middle at its own size.
    fn on_slate(&self, at: Vec3, size: f32) -> Option<Vec2> {
        let from = self.place?.compute_affine().inverse().transform_point3(at);
        Some(self.on + from.xy() / size)
    }

    /// The hand of this side at `hand` takes it by the place `on` it, which comes to `to` from that hand.
    fn take(&mut self, side: Side, hand: Transform, (on, size): (Vec2, f32), to: Vec3) {
        self.by_place(on, size);
        let Some(place) = self.place else {
            return;
        };
        self.by = Some(side);
        self.from = Transform {
            translation: hand
                .compute_affine()
                .inverse()
                .transform_point3(place.translation),
            rotation: hand.rotation.inverse() * place.rotation,
            scale: Vec3::ONE,
        };
        self.to = to;
    }

    /// `passed` seconds on, the hand that has it at `hand` now.
    pub(super) fn step(&mut self, hand: Transform, passed: f32) {
        let share = grasp::comes(passed);
        self.from.translation = self.from.translation.lerp(self.to, share);
        self.place = Some(hand * self.from);
    }

    /// The table has gone from one size to another (`table_size.rs`).
    pub(super) fn measure(&mut self, from: f32, to: f32) {
        self.place = self.place.map(|place| measured(place, from, to));
    }
}

/// Whether this hand has the slate in it.
#[cfg(any(feature = "vr", test))]
pub fn in_hand(slate: &HandSlate, face: &OnFace, held: &Held, side: Side) -> bool {
    slate.open && face.0.is_some() && held.by == Some(side)
}

/// The slate with the section over it, from the slate's middle.
pub(super) fn outline() -> Rect {
    let half = SHAPE.whole() / 2.0;
    Rect::from_corners(-half, half + Vec2::Y * OVER.tablet().y)
}

/// Whether somebody whose eyes are at `eyes`, looking along their −z, has what is at `place` before them and
/// near by, in their own metres.
pub fn is_near(eyes: Transform, place: Vec3) -> bool {
    let to = (place - eyes.translation) / eyes.scale;
    to.length() <= NEAR && to.normalize_or_zero().dot(eyes.rotation * Vec3::NEG_Z) >= AHEAD
}

/// Its four edges: the middle of each, half its length, and whether it is upright.
fn edges() -> [(Vec2, f32, bool); 4] {
    let whole = outline();
    let (middle, half) = (whole.center(), whole.half_size());
    [
        (middle.with_y(whole.min.y), half.x, false),
        (middle.with_y(whole.max.y), half.x, false),
        (middle.with_x(whole.min.x), half.y, true),
        (middle.with_x(whole.max.x), half.y, true),
    ]
}

pub(super) fn make(mut commands: Commands, slate: Res<TheSlate>) {
    for (middle, half, upright) in edges() {
        let turn = if upright {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        };
        commands.spawn((
            Name::new("An edge of the slate"),
            Edge,
            Handhold::new(Kind::Edge(half)),
            Transform::from_translation(middle.extend(0.0))
                .with_rotation(Quat::from_rotation_z(turn)),
            ChildOf(slate.made.node),
        ));
    }
}

/// Lets go of the slate as the grip of the hand that has it closes, and has it in a hand whose grip closes on its
/// edge.
pub(super) fn take(
    (open, face, size): (Res<HandSlate>, Res<OnFace>, Res<SlateSize>),
    places: Res<HandsAt>,
    edges: Query<(), With<Edge>>,
    hands: Query<&GraspHand>,
    mut held: ResMut<Held>,
    mut cues: MessageWriter<Cue>,
) {
    if !open.open || face.0.is_none() {
        return;
    }
    for hand in hands.iter().filter(|h| h.gripped()) {
        if held.by == Some(hand.side()) {
            held.by = None;
            cues.write(Cue::Choose);
            continue;
        }
        let on_edge = hand.takes().is_some_and(|e| edges.contains(e));
        let at = hand.on_handhold().filter(|_| on_edge && held.by.is_none());
        let on = at.and_then(|at| held.on_slate(at, size.0));
        if let (Some(on), Some(place)) = (on, places.of(hand.side())) {
            held.take(hand.side(), place, (on, size.0), hand.off_controller());
            cues.write(Cue::Choose);
        }
    }
}

/// Says what of the slate may be taken hold of: its corners while it is up, and its edges while it floats too.
pub(super) fn offer(
    (open, face, held): (Res<HandSlate>, Res<OnFace>, Res<Held>),
    mut corners: Query<&mut Handhold, (With<Corner>, Without<Edge>)>,
    mut edges: Query<&mut Handhold, With<Edge>>,
) {
    let up = open.open && face.0.is_some();
    let say = |mut handhold: Mut<Handhold>, there: bool| {
        if handhold.there != there {
            handhold.there = there;
        }
    };
    for corner in &mut corners {
        say(corner, up);
    }
    for edge in &mut edges {
        say(edge, up && held.by.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slate_out_of_sight_or_of_reach_is_not_near() {
        let eyes = Transform::from_xyz(0.0, 0.5, 0.8).looking_at(Vec3::ZERO, Vec3::Y);
        assert!(is_near(eyes, Vec3::new(-0.4, 0.2, 0.3)));
        assert!(!is_near(eyes, Vec3::new(0.0, 0.5, 1.5)), "behind them");
        assert!(!is_near(eyes, Vec3::new(0.0, 0.0, -0.6)), "too far off");
    }

    #[test]
    fn its_edges_go_round_all_of_it() {
        let whole = outline();
        let ends = edges().map(|(middle, half, upright)| {
            let way = if upright { Vec2::Y } else { Vec2::X } * half;
            [middle - way, middle + way]
        });
        for corner in [
            whole.min,
            whole.max,
            Vec2::new(whole.min.x, whole.max.y),
            Vec2::new(whole.max.x, whole.min.y),
        ] {
            let meet = ends.iter().flatten().filter(|e| e.distance(corner) < 1e-6);
            assert_eq!(meet.count(), 2, "{corner}");
        }
    }

    #[test]
    fn taken_by_a_place_it_stays_as_it_is_and_that_comes_between_the_fingers() {
        let mut held = Held::default();
        let left = Transform::from_xyz(-0.2, 0.1, 0.4).with_rotation(Quat::from_rotation_x(-0.3));
        held.step(left, 0.02);
        held.by = None;
        let size = 1.4;
        // Where a place on it is in the world, however it is held.
        let at = |held: &Held, on: Vec2| {
            let place = held.place.unwrap();
            place.transform_point((on - held.on).extend(0.0) * size)
        };
        let (edge, other) = (Vec2::new(0.11, 0.05), Vec2::new(-0.02, 0.1));
        let before = [edge, other].map(|on| at(&held, on));
        assert!(held.on_slate(before[0], size).unwrap().distance(edge) < 1e-6);
        let right = Transform::from_translation(before[0] + Vec3::new(0.03, -0.02, 0.05))
            .with_rotation(Quat::from_rotation_y(0.4));
        let to = Vec3::new(0.0, -0.02, 0.01);
        held.take(Side::Right, right, (edge, size), to);
        assert_eq!(held.by, Some(Side::Right));
        for (on, was) in [edge, other].into_iter().zip(before) {
            assert!(at(&held, on).distance(was) < 1e-6, "nothing has moved");
        }
        let turned = held.place.unwrap().rotation;
        for _ in 0..60 {
            held.step(right, 0.02);
        }
        assert!(at(&held, edge).distance(right.transform_point(to)) < 1e-4);
        assert!(held.place.unwrap().rotation.angle_between(turned) < 1e-3);
        // From there on it goes with the hand, and turns with it.
        let moved = Transform::from_xyz(0.1, 0.3, 0.2).with_rotation(Quat::from_rotation_y(1.0));
        held.step(moved, 0.02);
        assert!(at(&held, edge).distance(moved.transform_point(to)) < 1e-4);
        let by = held.place.unwrap().rotation.angle_between(turned);
        assert!((by - 0.6).abs() < 1e-3, "{by}");
    }
}
