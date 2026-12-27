//! The player's own fingers in the hand that is drawn (`grasp.rs`): how each joint of the model is turned for
//! the thumb and the fingers to lie as theirs do about the controller. No Bevy systems in it.
//!
//! It is known in one of two ways, and `vr.rs` says which:
//!
//! - **From where the joints of their hand are** ([`Joints`]), which the headset's runtime works out from what
//!   the controller feels along its handle and on its buttons: SteamVR does for the Steam Frame's and the
//!   Index's. Only where the joints are is read, never how they are turned, so nothing here depends on what a
//!   runtime takes a joint's axes to be; and each length of a finger is laid along the player's own, so the
//!   model keeps the size it has.
//! - **From what they touch** ([`Touched`]), where a runtime has no joints to tell of: a finger on its button
//!   lies on it, and one that is not is held out.

use bevy::prelude::*;

#[cfg(any(feature = "vr", test))]
use super::skeleton::{BENDS, joints};
use super::skeleton::{Bent, FINGERS, Finger, Side, made, smooth};

/// The player's own thumb and fingers, as the model's joints are turned for them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fingers(pub(super) [Finger; FINGERS]);

/// Where the joints of a hand are, all in one space: its wrist, and of the thumb and each finger the three that
/// bend and the tip.
#[cfg(any(feature = "vr", test))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Joints {
    pub wrist: Vec3,
    pub fingers: [[Vec3; BENDS + 1]; FINGERS],
}

/// How far from its controller a hand is at the most, in metres: further off, it is not the one about that (a
/// headset may see a hand that has put it down).
#[cfg(any(feature = "vr", test))]
const ABOUT: f32 = 0.2;

#[cfg(any(feature = "vr", test))]
impl Joints {
    /// The model's own, held straight.
    fn of_model(side: Side) -> Self {
        Joints {
            wrist: Vec3::ZERO,
            fingers: std::array::from_fn(|which| joints(side, which)),
        }
    }

    /// How its palm is turned, by its wrist and its knuckles. The same for a hand and for the model of it.
    fn palm(&self) -> Option<Quat> {
        let [_, first, middle, _, little] = self.fingers.map(|f| f[0]);
        let ahead = (middle - self.wrist).try_normalize()?;
        let out = (first - little).cross(ahead).try_normalize()?;
        Some(Quat::from_mat3(&Mat3::from_cols(
            out.cross(ahead),
            out,
            ahead,
        )))
    }

    /// The middle of its palm.
    fn middle(&self) -> Vec3 {
        let knuckles: Vec3 = self.fingers[1..].iter().map(|f| f[0]).sum();
        (self.wrist + knuckles) / FINGERS as f32
    }

    /// How the model is turned, and where its wrist is, to lie where this hand does.
    pub fn hand(&self, side: Side) -> Option<Transform> {
        let model = Joints::of_model(side);
        let turn = (self.palm()? * model.palm()?.inverse()).normalize();
        let at = self.middle() - turn * model.middle();
        (at.is_finite() && turn.is_finite())
            .then(|| Transform::from_translation(at).with_rotation(turn))
    }

    /// The same for the hand about a controller at `at`, from where that aims; none for one that is not.
    pub fn about(&self, at: &Transform, side: Side) -> Option<Transform> {
        if self.middle().distance(at.translation) > ABOUT {
            return None;
        }
        let hand = self.hand(side)?;
        let back = at.rotation.inverse();
        Some(
            Transform::from_translation(back * (hand.translation - at.translation))
                .with_rotation(back * hand.rotation),
        )
    }

    /// How the model's fingers are turned to lie as this hand's do.
    pub fn fingers(&self, side: Side) -> Option<Fingers> {
        let model = Joints::of_model(side);
        let into = (model.palm()? * self.palm()?.inverse()).normalize();
        let mut all = [[Quat::IDENTITY; BENDS]; FINGERS];
        for (finger, (own, straight)) in
            (all.iter_mut()).zip(self.fingers.iter().zip(&model.fingers))
        {
            let mut turn = Quat::IDENTITY;
            for (i, joint) in finger.iter_mut().enumerate() {
                let rest = (straight[i + 1] - straight[i]).try_normalize()?;
                let way = (into * (own[i + 1] - own[i])).try_normalize()?;
                // From how the joint before it is turned, by the shortest way: no finger is wrung.
                *joint = Quat::from_rotation_arc(rest, turn.inverse() * way);
                turn = (turn * *joint).normalize();
            }
        }
        Some(Fingers(all))
    }
}

/// What a hand touches of its controller, and how far its trigger and its grip are in (0 to 1).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Touched {
    /// The thumb on the stick or any button under it.
    pub thumb: bool,
    /// The first finger on the trigger.
    pub trigger: bool,
    pub trigger_in: f32,
    /// The others on the grip.
    pub grip: bool,
    pub grip_in: f32,
}

/// How far each finger is about the controller: 0 held out, 1 closed.
pub type Curls = [f32; FINGERS];

/// How far a finger is closed that lies on the trigger or on the grip and does not press it.
const LIES: f32 = 0.55;
/// How far the third and the little finger are with nothing on the grip: they never lie as straight.
const AT_REST: [f32; 2] = [0.1, 0.15];

impl Touched {
    /// Where the fingers are that touch this.
    pub fn curls(&self) -> Curls {
        let lies = |on: bool, pressed: f32| {
            let pressed = pressed.clamp(0.0, 1.0);
            // One that presses is on it, whether it is felt or not.
            f32::from(u8::from(on || pressed > 0.0)) * (LIES + (1.0 - LIES) * pressed)
        };
        let grip = lies(self.grip, self.grip_in);
        [
            f32::from(u8::from(self.thumb)),
            lies(self.trigger, self.trigger_in),
            grip,
            grip.max(AT_REST[0]),
            grip.max(AT_REST[1]),
        ]
    }
}

/// A finger held out from its controller, and one closed about it, as `skeleton.rs` says how one is bent.
const HELD_OUT: [Bent; FINGERS] = [
    [-4.0, 0.0, 2.0, 8.0],
    [2.0, 3.0, 2.0, 0.0],
    [3.0, 5.0, 3.0, 0.0],
    [4.0, 6.0, 4.0, 0.0],
    [5.0, 8.0, 5.0, 0.0],
];
const CLOSED: [Bent; FINGERS] = [
    [16.0, 30.0, 34.0, -8.0],
    [46.0, 66.0, 36.0, 2.0],
    [58.0, 78.0, 44.0, 2.0],
    [60.0, 80.0, 44.0, 0.0],
    [58.0, 78.0, 42.0, -4.0],
];

/// The fingers of a hand that are so far closed.
pub fn curled(side: Side, curls: Curls) -> Fingers {
    Fingers(std::array::from_fn(|which| {
        let bent = std::array::from_fn(|i| {
            let (out, shut) = (HELD_OUT[which][i], CLOSED[which][i]);
            out + (shut - out) * curls[which]
        });
        made(side, which, bent)
    }))
}

/// How far a finger is bent in all, in radians, up to which it is held out, and from which it is not.
const HELD: [f32; 2] = [0.45, 1.1];

/// How far a finger is held out, to point with: 1 straight, 0 bent about something.
pub(super) fn held_out(finger: &Finger) -> f32 {
    let bent: f32 = finger.iter().map(|q| q.angle_between(Quat::IDENTITY)).sum();
    1.0 - smooth(HELD[0], HELD[1], bent)
}

#[cfg(test)]
mod tests {
    use super::super::skeleton::{Pointing, Pose, fingertip, posed};
    use super::*;

    /// The joints of a hand whose fingers are so, larger than the model and lying at `at`.
    fn hand(side: Side, fingers: Fingers, at: Transform) -> Joints {
        let pose = Pose {
            own: Some((fingers, 1.0)),
            ..default()
        };
        let all = posed(side, &pose);
        let mut own = Joints::of_model(side);
        for (which, finger) in own.fingers.iter_mut().enumerate() {
            let straight = joints(side, which);
            let turned = &all[1 + which * BENDS..][..BENDS];
            for (i, joint) in turned.iter().enumerate() {
                finger[i] = joint.translation;
                finger[i + 1] =
                    joint.translation + joint.rotation * (straight[i + 1] - straight[i]);
            }
        }
        let place = |p: Vec3| at.transform_point(p);
        Joints {
            wrist: place(own.wrist),
            fingers: own.fingers.map(|f| f.map(place)),
        }
    }

    fn somewhere() -> Transform {
        Transform::from_xyz(0.3, 1.2, -0.4)
            .with_rotation(Quat::from_euler(EulerRot::YXZ, 2.1, -0.7, 0.9))
            .with_scale(Vec3::splat(1.12))
    }

    /// Which way each length of a finger lies.
    fn ways(finger: &[Vec3; BENDS + 1]) -> [Vec3; BENDS] {
        std::array::from_fn(|i| (finger[i + 1] - finger[i]).normalize())
    }

    #[test]
    fn each_length_of_a_finger_lies_as_the_players_own_does_wherever_their_hand_is() {
        for side in [Side::Right, Side::Left] {
            // Each finger closed as far as no other is.
            let own = curled(side, [0.6, 0.0, 0.35, 0.7, 1.0]);
            let seen = hand(side, own, somewhere());
            let drawn = hand(side, seen.fingers(side).unwrap(), Transform::IDENTITY);
            let wanted = hand(side, own, Transform::IDENTITY);
            for which in 0..FINGERS {
                let both = [&drawn, &wanted].map(|h| ways(&h.fingers[which]));
                for (drawn, wanted) in both[0].iter().zip(both[1]) {
                    assert!(drawn.distance(wanted) < 1e-3, "{side:?} {which}: {drawn}");
                }
            }
        }
    }

    #[test]
    fn the_model_lies_where_the_players_hand_does() {
        for side in [Side::Right, Side::Left] {
            // A hand as large as the model.
            let at = somewhere().with_scale(Vec3::ONE);
            for curl in [0.0, 1.0] {
                let seen = hand(side, curled(side, [curl; FINGERS]), at);
                // How the fingers are says nothing of where the hand is.
                let found = seen.hand(side).unwrap();
                assert!(found.translation.distance(at.translation) < 1e-4);
                assert!(found.rotation.angle_between(at.rotation) < 1e-2);
                // From a controller within it, and not from one put down elsewhere.
                let mut controller = at.with_rotation(Quat::from_rotation_y(0.4));
                let from = seen.about(&controller, side).unwrap();
                let back = controller * from;
                assert!(back.translation.distance(at.translation) < 1e-4);
                assert!(back.rotation.angle_between(at.rotation) < 1e-2);
                controller.translation.x += 0.5;
                assert_eq!(seen.about(&controller, side), None);
            }
        }
    }

    #[test]
    fn joints_that_are_no_hands_say_nothing() {
        let nowhere = Joints {
            wrist: Vec3::ZERO,
            fingers: [[Vec3::ZERO; BENDS + 1]; FINGERS],
        };
        assert_eq!(nowhere.fingers(Side::Right), None);
        assert_eq!(nowhere.about(&Transform::IDENTITY, Side::Right), None);
        let mut broken = Joints::of_model(Side::Right);
        broken.fingers[2][1] = Vec3::NAN;
        assert_eq!(broken.fingers(Side::Right), None);
    }

    #[test]
    fn what_is_touched_bends_the_finger_that_touches_it() {
        let nothing = Touched::default().curls();
        assert!(nothing.iter().all(|c| *c < 0.2), "{nothing:?}");
        let on = |touched: Touched| {
            let curls = touched.curls();
            std::array::from_fn::<bool, FINGERS, _>(|i| curls[i] > nothing[i])
        };
        let thumb = Touched {
            thumb: true,
            ..default()
        };
        assert_eq!(on(thumb), [true, false, false, false, false]);
        let trigger = Touched {
            trigger: true,
            ..default()
        };
        assert_eq!(on(trigger), [false, true, false, false, false]);
        let grip = Touched {
            grip: true,
            ..default()
        };
        assert_eq!(on(grip), [false, false, true, true, true]);
        // Pressed, it closes further, also where only the press is felt.
        let pulled = Touched {
            trigger_in: 1.0,
            ..trigger
        };
        assert!(pulled.curls()[1] > trigger.curls()[1]);
        let squeezed = Touched {
            grip_in: 1.0,
            ..default()
        };
        assert_eq!(squeezed.curls()[2..], [1.0; 3]);
        // A finger closed further has its tip nearer the palm.
        for side in [Side::Right, Side::Left] {
            let tip = |curl: f32, which: usize| {
                hand(side, curled(side, [curl; FINGERS]), Transform::IDENTITY).fingers[which][BENDS]
            };
            for which in 1..FINGERS {
                let [out, lies, shut] = [0.0, LIES, 1.0].map(|c| tip(c, which));
                assert!(out.z < lies.z - 0.02 && lies.z < shut.z - 0.02, "{which}");
                assert!(out.y > lies.y + 0.02, "{which}");
            }
            let [up, down] = [0.0, 1.0].map(|c| tip(c, 0));
            assert!(up.distance(down) > 0.03 && down.y < up.y);
        }
    }

    #[test]
    fn a_first_finger_held_out_points_and_one_on_the_trigger_is_where_it_is() {
        let to = Vec3::new(0.1, 0.2, -1.0).normalize();
        for side in [Side::Right, Side::Left] {
            let points = |curl: f32, so_far: f32| {
                let pose = Pose {
                    closed: 0.4,
                    pointing: Pointing { to, so_far },
                    own: Some((curled(side, [1.0, curl, 1.0, 1.0, 1.0]), 1.0)),
                };
                let root = posed(side, &pose)[1 + BENDS].translation;
                (fingertip(side, &pose) - root).normalize()
            };
            assert!(points(0.0, 1.0).distance(to) < 1e-3, "{side:?}");
            let (points_on, own) = (points(LIES, 1.0), points(LIES, 0.0));
            assert!(points_on.distance(own) < 1e-3, "{side:?}: {points_on}");
        }
    }
}
