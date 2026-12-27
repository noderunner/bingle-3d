//! A figure had from afar (`grasp.rs`): which one a hand points at, whether the hand that has hold of it has
//! yanked at it, and how it flies into that hand. No Bevy systems in it.
//!
//! - **A figure is small and far off, and a hand shakes**: the one pointed at is the one nearest the ray by the
//!   angle between them ([`pointed_at`]), within a little, and it stays that one until another is clearly nearer.
//! - **A yank** ([`Yank`]) is the hand drawn back from where it points, or up, fast; or the wrist flicked up. It
//!   is measured in the room the player is tracked in, so that neither walking about with a stick nor a table
//!   made larger is one, and from where the hand was furthest out since it took hold.
//! - **It flies as something thrown does** ([`Bend`]): along the very line that was drawn to it, whose end is the
//!   hand, wherever that has gone to meanwhile.

use bevy::prelude::*;

use super::Figure;
use super::skeleton::smooth;

/// How far off a ray, in radians, a figure is still pointed at, and how far off it one that was already is.
const AIMED: f32 = 0.035;
const KEPT: f32 = 0.06;
/// By how much another has to be nearer the ray, in radians, to be pointed at in its place.
const NEARER: f32 = 0.008;
/// What one that stands further off than another counts as further from the ray for, in radians a metre: of two in
/// one line the one in front is meant.
const BEHIND: f32 = 0.01;
/// How far a figure goes to each side of the line up its middle, for its height.
const STOUT: f32 = 0.22;

/// How a hand is drawn back: away from what it points at, and this much up for that.
const UP: f32 = 0.6;
/// A yank: how far (in the player's own metres) and how fast (metres a second) the hand is drawn back; or how far
/// it is turned up (radians), and how fast.
const DRAWN: f32 = 0.04;
const FAST: f32 = 0.55;
const TURNED: f32 = 0.22;
const FLICKED: f32 = 3.0;
/// How soon the speeds follow the hand: the share left after a second is e to the minus this.
const FOLLOWS: f32 = 30.0;

/// How high the line to a figure stands over its middle, for its length: a bend's middle point is twice as high
/// as its line there.
const ARCH: f32 = 0.3;
/// How long a figure flies: at the least, how much longer for each of the player's own metres, and at the most, in
/// seconds.
const FLIES: [f32; 3] = [0.2, 0.25, 0.55];

/// How far off the ray a figure is, in radians, and how far along it.
fn aside(ray: Ray3d, figure: &Figure) -> Option<(f32, f32)> {
    let way = *ray.direction;
    let up = figure.top - figure.foot;
    let from = figure.foot - ray.origin;
    // Where on the line up its middle it is nearest the ray's.
    let (along, tall) = (up.dot(way), up.length_squared());
    let across = tall - along * along;
    let share = match across > 1e-9 {
        true => (along * from.dot(way) - from.dot(up)) / across,
        false => 0.5,
    };
    let at = from + up * share.clamp(0.0, 1.0);
    let far = at.dot(way);
    let off = (at - way * far).length() - tall.sqrt() * STOUT;
    (far > 1e-3).then(|| ((off.max(0.0) / far).atan(), far))
}

/// The figure a ray is on: the nearest to it, but that the one it `was` on keeps it until another is clearly
/// nearer. Where it comes near the middle of none, the one it `meets`: the rim of something wide and low, a bowl.
/// Of cards, which lie over one another, it is the very one it meets, whatever else it is near.
pub fn pointed_at(
    ray: Ray3d,
    was: Option<Entity>,
    meets: Option<Entity>,
    figures: &[Figure],
) -> Option<Figure> {
    let counts = |(off, far): (f32, f32)| off + far * BEHIND;
    if let Some(card) = figures.iter().find(|f| f.flat && Some(f.entity) == meets) {
        return Some(*card);
    }
    let of = |f: &Figure| aside(ray, f).filter(|_| !f.flat).map(|a| (*f, a));
    let first = (figures.iter())
        .filter_map(of)
        .filter(|(_, (off, _))| *off <= AIMED)
        .min_by(|a, b| counts(a.1).total_cmp(&counts(b.1)));
    let kept = (figures.iter())
        .find(|f| Some(f.entity) == was)
        .and_then(of)
        .filter(|(_, (off, _))| *off <= KEPT);
    let met = figures.iter().find(|f| Some(f.entity) == meets);
    match (first, kept) {
        (None, _) if met.is_some() => met.copied(),
        (Some(first), Some(kept)) if counts(first.1) + NEARER < counts(kept.1) => Some(first.0),
        (_, Some((kept, _))) => Some(kept),
        (first, None) => first.map(|(f, _)| f),
    }
}

/// A hand that has hold of a figure from afar, as it is drawn back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Yank {
    /// Which way is back, and where the hand was furthest out: how far along that, and how far it was turned up.
    back: Vec3,
    out: f32,
    down: f32,
    /// The same as it was last, and how fast each goes.
    last: [f32; 2],
    fast: [f32; 2],
}

impl Yank {
    /// Hold taken by a hand that is `at` in the room, pointing along its −z.
    pub fn begun(at: &Transform) -> Self {
        let back = (Vec3::from(at.back()) + Vec3::Y * UP).normalize();
        let last = [at.translation.dot(back), tilt(at)];
        Yank {
            back,
            out: last[0],
            down: last[1],
            last,
            fast: [0.0; 2],
        }
    }

    /// The hand is `at` now, `passed` seconds on: whether that was a yank.
    pub fn step(&mut self, at: &Transform, passed: f32) -> bool {
        if passed <= 0.0 {
            return false;
        }
        let now = [at.translation.dot(self.back), tilt(at)];
        let follows = 1.0 - (-FOLLOWS * passed).exp();
        for i in 0..2 {
            let speed = (now[i] - self.last[i]) / passed;
            self.fast[i] += (speed - self.fast[i]) * follows;
        }
        self.last = now;
        self.out = self.out.min(now[0]);
        self.down = self.down.min(now[1]);
        let drawn = now[0] - self.out > DRAWN && self.fast[0] > FAST;
        let flicked = now[1] - self.down > TURNED && self.fast[1] > FLICKED;
        drawn || flicked
    }

    /// How taut what is between them is, 0 to 1: how far it has been drawn, however slowly.
    pub fn taut(&self) -> f32 {
        let drawn = (self.last[0] - self.out) / (DRAWN * 2.0);
        let turned = (self.last[1] - self.down) / (TURNED * 2.0);
        smooth(0.0, 1.0, drawn.max(turned))
    }
}

/// How far up a hand points, in radians.
fn tilt(at: &Transform) -> f32 {
    at.forward().y.clamp(-1.0, 1.0).asin()
}

/// The line between a hand and a figure: bent up, as what is thrown from the one to the other goes. A point that
/// goes evenly along it goes as a thing thrown does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bend {
    pub from: Vec3,
    pub over: Vec3,
    pub to: Vec3,
}

impl Bend {
    pub fn new(from: Vec3, to: Vec3) -> Self {
        Bend {
            from,
            over: from.midpoint(to) + Vec3::Y * from.distance(to) * ARCH,
            to,
        }
    }

    /// The place so far along it, 0 to 1.
    pub fn at(&self, share: f32) -> Vec3 {
        let (a, b) = (
            self.from.lerp(self.over, share),
            self.over.lerp(self.to, share),
        );
        a.lerp(b, share)
    }
}

/// A figure on its way into a hand: how the hand was that took hold of it, where it stood, how long it has flown
/// and how long it does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    pub hold: super::Hold,
    from: Option<Transform>,
    since: f32,
    lasts: f32,
}

impl Flight {
    pub fn new(hold: super::Hold) -> Self {
        Flight {
            hold,
            from: None,
            since: 0.0,
            lasts: FLIES[0],
        }
    }

    /// It stood there, and not where it is said to as it sets off: what lay beside the board on its edge is held
    /// as it is put down.
    pub fn out_of(mut self, from: Option<Transform>) -> Self {
        self.from = from;
        self
    }

    /// It stands here as it sets off, so far from the hand in the player's own metres.
    pub fn sets_off(&mut self, from: Transform, far: f32) {
        self.lasts = (FLIES[0] + far * FLIES[1]).min(FLIES[2]);
        self.from.get_or_insert(from);
    }

    /// How far it has come, 0 to 1.
    pub fn so_far(&self) -> f32 {
        (self.since / self.lasts).min(1.0)
    }

    /// Where it is `passed` seconds on, the hand having it at `held` once it is there; nothing once it is.
    pub fn step(&mut self, held: Transform, passed: f32) -> Option<Transform> {
        self.since += passed;
        let (from, share) = (self.from?, self.so_far());
        let turned = smooth(0.0, 1.0, share);
        (share < 1.0).then(|| Transform {
            translation: Bend::new(held.translation, from.translation).at(1.0 - share),
            rotation: from.rotation.slerp(held.rotation, turned),
            scale: from.scale.lerp(held.scale, turned),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Hold;
    use super::*;

    fn figure(world: &mut World, x: f32, z: f32) -> Figure {
        Figure {
            entity: world.spawn_empty().id(),
            foot: Vec3::new(x, 0.0, z),
            top: Vec3::new(x, 0.03, z),
            flat: false,
        }
    }

    /// Cards in a fan are as near a ray as each other: the one it meets is meant, and none where it meets none.
    #[test]
    fn of_cards_the_one_a_ray_meets_is_pointed_at() {
        let mut world = World::new();
        let all = [0.0, 0.01, 0.02].map(|x| Figure {
            flat: true,
            ..figure(&mut world, x, -0.3)
        });
        let hand = Vec3::new(0.0, 0.3, 0.5);
        let way = Dir3::new(Vec3::new(0.0, 0.015, -0.3) - hand).unwrap();
        let on = |was: usize, meets: Option<usize>| {
            let meets = meets.map(|i| all[i].entity);
            pointed_at(Ray3d::new(hand, way), Some(all[was].entity), meets, &all).map(|f| f.entity)
        };
        assert_eq!(on(0, Some(2)), Some(all[2].entity));
        assert_eq!(on(2, Some(1)), Some(all[1].entity));
        assert_eq!(on(0, None), None);
    }

    #[test]
    fn the_figure_nearest_a_ray_is_pointed_at_and_stays_so_until_another_clearly_is() {
        let mut world = World::new();
        let all = [
            figure(&mut world, 0.0, -0.3),
            figure(&mut world, 0.06, -0.3),
            figure(&mut world, 0.0, -0.5),
        ];
        let [a, b, behind] = all.map(|f| f.entity);
        let hand = Vec3::new(0.0, 0.3, 0.5);
        let meeting = |x: f32, z: f32, was: Option<Entity>, meets: Option<Entity>| {
            let way = Dir3::new(Vec3::new(x, 0.015, z) - hand).unwrap();
            pointed_at(Ray3d::new(hand, way), was, meets, &all).map(|f| f.entity)
        };
        let on = |x: f32, z: f32, was: Option<Entity>| meeting(x, z, was, None);
        assert_eq!(on(0.0, -0.3, None), Some(a));
        assert_eq!(on(0.06, -0.3, None), Some(b));
        assert_eq!(on(0.0, -0.5, None), Some(behind));
        // A little beside it is on it, and well beside it is not.
        assert_eq!(on(-0.03, -0.3, None), Some(a));
        assert_eq!(on(-0.12, -0.3, None), None);
        // One it is on keeps it for longer, and past the middle between two.
        assert_eq!(on(-0.055, -0.3, None), None);
        assert_eq!(on(-0.055, -0.3, Some(a)), Some(a));
        assert_eq!(on(0.033, -0.3, None), Some(b));
        assert_eq!(on(0.033, -0.3, Some(a)), Some(a));
        assert_eq!(on(0.055, -0.3, Some(a)), Some(b));
        // The rim of a wide one, well beside its middle, is on it all the same, whichever it was on; but one whose
        // middle it is at is what is meant.
        assert_eq!(meeting(-0.12, -0.3, None, Some(a)), Some(a));
        assert_eq!(meeting(-0.055, -0.3, Some(a), Some(b)), Some(b));
        assert_eq!(meeting(0.0, -0.3, None, Some(b)), Some(a));
        // Nothing behind the hand is pointed at, nor one that is gone.
        let away = Ray3d::new(hand, Dir3::Z);
        assert_eq!(pointed_at(away, Some(a), None, &all), None);
        let gone = world.spawn_empty().id();
        assert_eq!(meeting(-0.12, -0.3, Some(gone), Some(gone)), None);
    }

    /// A hand pointing ahead and a little down, moved in steps of a hundredth of a second: whether that was a
    /// yank.
    fn yanked(seconds: f32, to: impl Fn(f32) -> Transform) -> bool {
        let mut yank = Yank::begun(&to(0.0));
        let steps = (seconds * 100.0) as usize;
        (1..=steps).any(|i| yank.step(&to(i as f32 / steps as f32), 0.01))
    }

    #[test]
    fn a_hand_drawn_back_fast_or_flicked_up_yanks_and_no_other_does() {
        let at = |back: Vec3, up: f32| {
            Transform::from_translation(back).with_rotation(Quat::from_rotation_x(-0.4 + up))
        };
        // Drawn back, up and back, and only the wrist.
        assert!(yanked(0.15, |t| at(Vec3::Z * 0.2 * t, 0.0)));
        assert!(yanked(0.15, |t| at(Vec3::new(0.0, 0.1, 0.12) * t, 0.0)));
        assert!(yanked(0.15, |t| at(Vec3::ZERO, 0.8 * t)));
        // Slowly, as far, it is none; nor is a hand that shakes.
        assert!(!yanked(2.0, |t| at(Vec3::Z * 0.3 * t, 0.8 * t)));
        let shakes = |t: f32| (t * 90.0).sin();
        assert!(!yanked(1.0, |t| at(
            Vec3::splat(0.004) * shakes(t),
            0.02 * shakes(t)
        )));
        // Nor one put forward, down or across.
        assert!(!yanked(0.15, |t| at(Vec3::NEG_Z * 0.3 * t, -0.8 * t)));
        assert!(!yanked(0.15, |t| at(Vec3::X * 0.3 * t, 0.0)));
        // Put forward first, it is drawn back from there.
        let there_and_back = |t: f32| if t < 0.5 { -t } else { t - 1.0 };
        assert!(yanked(0.3, |t| at(Vec3::Z * 0.4 * there_and_back(t), 0.0)));
    }

    #[test]
    fn what_is_between_them_is_the_tauter_the_further_it_is_drawn() {
        let mut yank = Yank::begun(&Transform::IDENTITY);
        assert_eq!(yank.taut(), 0.0);
        let mut before = 0.0;
        for i in 1..=6 {
            let slowly = Transform::from_xyz(0.0, 0.0, i as f32 * 0.01);
            assert!(!yank.step(&slowly, 0.2));
            assert!(yank.taut() > before && yank.taut() < 1.0);
            before = yank.taut();
        }
        yank.step(&Transform::from_xyz(0.0, 0.0, 0.3), 2.0);
        assert_eq!(yank.taut(), 1.0);
    }

    #[test]
    fn a_figure_flies_over_the_table_and_ends_in_the_hand_wherever_that_has_gone() {
        let from = Transform::from_xyz(0.0, 0.0, -0.4);
        let hand = |t: f32| {
            Transform::from_xyz(0.1, 0.25 + 0.1 * t, 0.4 + 0.1 * t).with_scale(Vec3::splat(2.0))
        };
        let mut flight = Flight::new(Hold::default());
        flight.sets_off(from, 0.8);
        assert!(flight.lasts > FLIES[0] && flight.lasts <= FLIES[2]);
        let (mut last, mut steps, mut highest) = (from, 0, 0.0_f32);
        let end = loop {
            let held = hand(flight.so_far());
            let Some(now) = flight.step(held, 0.01) else {
                break held;
            };
            // No jump, at the start or on the way.
            assert!(now.translation.distance(last.translation) < 0.06);
            assert!(now.scale.x >= last.scale.x);
            highest = highest.max(now.translation.y);
            (last, steps) = (now, steps + 1);
        };
        assert!((steps as f32 * 0.01 - flight.lasts).abs() < 0.02);
        assert!(end.translation.distance(last.translation) < 0.06);
        // Up over the line between them, as it was drawn.
        assert!(highest > end.translation.y * 0.9, "{highest}");
        // One that is told nothing of where it stands is in the hand at once.
        assert_eq!(Flight::new(Hold::default()).step(from, 0.01), None);
        // From the other end of the room it takes no longer than it may.
        let mut far = Flight::new(Hold::default());
        far.sets_off(from, 9.0);
        assert_eq!(far.lasts, FLIES[2]);
    }
}
