//! What a hand takes hold of that is no figure: a corner of the table (`table_size.rs`) or of the slate
//! (`hand_slate/size.rs`), which is then drawn out or in, an edge of the slate where that floats
//! (`hand_slate/held.rs`), a seat's slab on the table (`slates/in_hand.rs`), and a globe over the board
//! (`globe/in_hand.rs`). Nothing is drawn there: a hand that comes very near one is drawn onto it, as a magnet
//! draws, and is felt, and its grip closed then is that one's ([`GraspHand::takes`](super::GraspHand::takes)).
//!
//! - **It is reached by the hand, never by its beam**, with either hand, and only with the grip: a trigger is a
//!   click. But for what is flat, or a ball, which is a thing of its own and not a part of one: that may be had from
//!   afar as a figure is, by a hand that points at it, holds its grip closed and yanks.
//! - **A corner is reached with the tip of the finger too** that a hand with nothing near it points with, since
//!   that is what is brought to it; an edge only with the hand itself, or a finger that points at what is on the
//!   slate from near by would be on its edge.
//! - **A corner goes before an edge**, which ends in it, and an edge before what is flat, which ends in that, or a ball.
//! - **A grip closed near an edge takes it from further off** than a hand is drawn onto it ([`by_grip`]): one that
//!   was drawn there from so far could not point at what is by the edge, but the grip says what is meant.
//!
//! Whoever has something to take hold of puts a [`Handhold`] there, says while it is one, and asks each hand what
//! it takes. [`reached`] and [`by_grip`] have no Bevy systems in them.

use bevy::prelude::*;

/// From how near a hand is drawn onto a corner and onto an edge, and how far it is let go before it leaves it, in
/// the player's own metres.
const CORNER: [f32; 2] = [0.04, 0.06];
const EDGE: [f32; 2] = [0.055, 0.075];
/// From how near a grip takes an edge that the hand is not drawn onto: from where the hand that has the slate at
/// first lets go of it, it is there to be taken again.
const EDGE_BY_GRIP: f32 = 0.1;

/// The same for what is flat, which lies among what else a hand reaches for on the table: from very near.
const FLAT: [f32; 2] = [0.03, 0.045];
const FLAT_BY_GRIP: f32 = 0.055;

/// The same for a ball, from its ground: what stands all round it is between that and the hand.
const BALL: [f32; 2] = [0.045, 0.065];
const BALL_BY_GRIP: f32 = 0.085;

/// A place a hand may take hold of: at its entity's origin, along its x, or anywhere on it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Handhold {
    /// Whether it may be taken hold of now.
    pub there: bool,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Corner,
    /// So far to either side of its origin.
    Edge(f32),
    /// All of something flat: what of its entity's x and z it covers.
    Flat(Rect),
    /// All of a ball about its origin, so far from there to its ground.
    Ball(f32),
}

impl Kind {
    /// Whether it is a thing of its own, which comes to the hand that takes it, and no part of one.
    pub fn is_whole(self) -> bool {
        matches!(self, Kind::Flat(_) | Kind::Ball(_))
    }

    /// From how near a hand is drawn onto it, how far it is let go before it leaves that, and from how near a grip
    /// takes it that the hand is not drawn onto, if it does.
    fn reaches(self) -> ([f32; 2], Option<f32>) {
        match self {
            Kind::Corner => (CORNER, None),
            Kind::Edge(_) => (EDGE, Some(EDGE_BY_GRIP)),
            Kind::Flat(_) => (FLAT, Some(FLAT_BY_GRIP)),
            Kind::Ball(_) => (BALL, Some(BALL_BY_GRIP)),
        }
    }
}

impl Handhold {
    /// One that is not there yet.
    pub fn new(kind: Kind) -> Self {
        Handhold { there: false, kind }
    }

    /// Where it is in the world, its entity being at `place`.
    pub(super) fn lies(&self, entity: Entity, place: &GlobalTransform) -> Lies {
        let (middle, half) = match self.kind {
            Kind::Corner | Kind::Ball(_) => (Vec2::ZERO, Vec2::ZERO),
            Kind::Edge(half) => (Vec2::ZERO, Vec2::X * half),
            Kind::Flat(covers) => (covers.center(), covers.half_size()),
        };
        let at = |x: f32| place.transform_point(Vec3::new(middle.x + x, 0.0, middle.y));
        Lies {
            entity,
            ends: [-half.x, half.x].map(at),
            aside: place.affine().transform_vector3(Vec3::Z * half.y),
            round: match self.kind {
                Kind::Ball(radius) => place.affine().transform_vector3(Vec3::Y * radius).length(),
                _ => 0.0,
            },
            kind: self.kind,
        }
    }
}

/// A handhold in the world: from where to where it goes, how far to either side of that, and how far all round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Lies {
    pub entity: Entity,
    pub ends: [Vec3; 2],
    pub aside: Vec3,
    pub round: f32,
    pub kind: Kind,
}

impl Lies {
    /// The place on it that is nearest to `at`.
    pub fn nearest(&self, at: Vec3) -> Vec3 {
        let [from, to] = self.ends;
        let share = |way: Vec3| (at - from).dot(way) / way.length_squared().max(1e-12);
        let way = to - from;
        let on = from
            + way * share(way).clamp(0.0, 1.0)
            + self.aside * share(self.aside).clamp(-1.0, 1.0);
        on + (at - on).normalize_or_zero() * self.round
    }

    fn is_corner(&self) -> bool {
        self.kind == Kind::Corner
    }

    /// The middle of it.
    pub fn middle(&self) -> Vec3 {
        self.ends[0].midpoint(self.ends[1])
    }

    /// How far along `ray` that meets it, if it is flat or a ball.
    pub fn met(&self, ray: Ray3d) -> Option<f32> {
        if let Kind::Ball(_) = self.kind {
            let to = self.middle() - ray.origin;
            let along = to.dot(*ray.direction);
            let short = self.round * self.round - (to.length_squared() - along * along);
            let far = along - short.max(0.0).sqrt();
            return (short >= 0.0 && far > 0.0).then_some(far);
        }
        let [from, to] = self.ends;
        let up = (to - from).cross(self.aside).try_normalize()?;
        let falls = up.dot(*ray.direction);
        let far = up.dot(from - ray.origin) / falls;
        let on = ray.get_point(far);
        let is_on = self.nearest(on).distance_squared(on) < 1e-8;
        (self.kind.is_whole() && falls.abs() > 1e-3 && far > 0.0 && is_on).then_some(far)
    }
}

/// A handhold a hand is on: which, where on it, and how far off that the hand itself is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OnHandhold {
    pub entity: Entity,
    pub at: Vec3,
    pub off: f32,
}

/// The handhold a hand is on whose thumb and fingers meet at `at`, and whose first finger, were it to point, has
/// its tip at `tip`: the nearest corner, or else the nearest edge, or else the nearest thing of its own; the one it is
/// `on` keeps it for a little longer.
/// A metre of the player's own is `real` of the world's.
pub(super) fn reached(
    at: Vec3,
    tip: Vec3,
    on: Option<Entity>,
    all: &[Lies],
    real: f32,
) -> Option<OnHandhold> {
    let of = |kind: fn(&Lies) -> bool| {
        (all.iter())
            .filter(|lies| kind(lies))
            .filter_map(|lies| {
                let place = lies.nearest(at);
                let off = place.distance(at);
                let off = if lies.is_corner() {
                    off.min(place.distance(tip))
                } else {
                    off
                };
                let ([reach, keep], _) = lies.kind.reaches();
                let most = if on == Some(lies.entity) { keep } else { reach };
                (off <= most * real).then_some(OnHandhold {
                    entity: lies.entity,
                    at: place,
                    off,
                })
            })
            .min_by(|a, b| a.off.total_cmp(&b.off))
    };
    of(Lies::is_corner)
        .or_else(|| of(|lies| !lies.is_corner() && !lies.kind.is_whole()))
        .or_else(|| of(|lies| lies.kind.is_whole()))
}

/// The edge, or thing of its own, that a grip closed by a hand at `at`, which is on nothing, takes: the nearest.
pub(super) fn by_grip(at: Vec3, all: &[Lies], real: f32) -> Option<OnHandhold> {
    (all.iter())
        .filter_map(|lies| {
            let place = lies.nearest(at);
            let (_, most) = lies.kind.reaches();
            let most = most?;
            let off = place.distance(at);
            (off <= most * real).then_some(OnHandhold {
                entity: lies.entity,
                at: place,
                off,
            })
        })
        .min_by(|a, b| a.off.total_cmp(&b.off))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A corner at the origin, and an edge that goes 0.3 m from it along +x.
    fn all() -> (World, [Lies; 2]) {
        let mut world = World::new();
        let [corner, edge] = [Kind::Corner, Kind::Edge(0.15)].map(Handhold::new);
        let at = |x: f32| GlobalTransform::from(Transform::from_xyz(x, 0.0, 0.0));
        let lies = [
            corner.lies(world.spawn_empty().id(), &at(0.0)),
            edge.lies(world.spawn_empty().id(), &at(0.15)),
        ];
        (world, lies)
    }

    /// A hand there, its finger out of reach of everything.
    fn on(at: Vec3, was: Option<Entity>, all: &[Lies]) -> Option<(Entity, Vec3)> {
        reached(at, Vec3::Y * 9.0, was, all, 1.0).map(|r| (r.entity, r.at))
    }

    #[test]
    fn a_hand_is_drawn_onto_a_corner_from_very_near_and_leaves_it_a_little_later() {
        let (_, all) = all();
        let [corner, _] = all.map(|l| l.entity);
        let at = |x: f32| Vec3::new(x, 0.0, 0.0);
        assert_eq!(on(at(-0.03), None, &all), Some((corner, Vec3::ZERO)));
        assert_eq!(on(at(-0.08), None, &all), None);
        assert_eq!(on(at(-0.05), None, &all[..1]), None, "not from there");
        assert_eq!(
            on(at(-0.05), Some(corner), &all[..1]),
            Some((corner, Vec3::ZERO)),
            "but it stays on it"
        );
        assert_eq!(on(at(-0.08), Some(corner), &all), None);
        // The tip of its finger brought to it is enough, but not to an edge.
        let far = Vec3::new(-0.05, 0.0, 0.09);
        assert_eq!(on(far, None, &all), None);
        let by_tip = |tip: Vec3, all: &[Lies]| reached(far, tip, None, all, 1.0).map(|r| r.entity);
        assert_eq!(by_tip(at(0.01), &all), Some(corner));
        assert_eq!(by_tip(at(0.15), &all), None);
    }

    #[test]
    fn an_edge_is_taken_anywhere_along_it_and_a_corner_goes_before_it() {
        let (_, all) = all();
        let [corner, edge] = all.map(|l| l.entity);
        let at = Vec3::new(0.12, -0.04, 0.02);
        let (which, place) = on(at, None, &all).unwrap();
        assert_eq!(which, edge);
        assert!(place.distance(Vec3::new(0.12, 0.0, 0.0)) < 1e-6);
        // Nearer to the edge than to the corner it ends in: the corner all the same.
        let by_corner = Vec3::new(0.03, -0.01, 0.0);
        assert_eq!(on(by_corner, Some(edge), &all).unwrap().0, corner);
        // Past its end it is not taken by the line it is on.
        assert_eq!(on(Vec3::new(0.4, 0.0, 0.0), None, &all), None);
    }

    #[test]
    fn a_grip_takes_an_edge_from_further_off_and_never_a_corner() {
        let (_, all) = all();
        let edge = all[1].entity;
        let at = Vec3::new(0.12, 0.0, 0.08);
        assert_eq!(on(at, None, &all), None, "not drawn onto it");
        let taken = by_grip(at, &all, 1.0).unwrap();
        assert_eq!(taken.entity, edge);
        assert!(taken.at.distance(Vec3::new(0.12, 0.0, 0.0)) < 1e-6);
        assert_eq!(by_grip(at, &all[..1], 1.0), None);
        assert_eq!(by_grip(at, &all, 0.5), None);
        assert_eq!(by_grip(at.with_z(0.12), &all, 1.0), None);
    }

    /// A thing 0.2 m by 0.1 m, askew, its middle beside its origin.
    #[test]
    fn what_is_flat_is_taken_anywhere_on_it_and_met_by_a_ray_within_it() {
        let mut world = World::new();
        let covers = Rect::from_center_size(Vec2::new(0.02, 0.0), Vec2::new(0.2, 0.1));
        let place = GlobalTransform::from(
            Transform::from_xyz(0.3, 0.1, 0.0).with_rotation(Quat::from_rotation_y(0.6)),
        );
        let entity = world.spawn_empty().id();
        let flat = Handhold::new(Kind::Flat(covers)).lies(entity, &place);
        let at = |x: f32, y: f32, z: f32| place.transform_point(Vec3::new(x, y, z));
        // Over it, the place under the hand; beside it, its nearest edge.
        for (hand, nearest) in [
            (at(0.1, 0.02, -0.04), at(0.1, 0.0, -0.04)),
            (at(-0.1, 0.0, 0.03), at(-0.08, 0.0, 0.03)),
            (at(0.13, 0.0, 0.06), at(0.12, 0.0, 0.05)),
        ] {
            let (which, on) = on(hand, None, &[flat]).unwrap();
            assert_eq!(which, entity);
            assert!(on.distance(nearest) < 1e-5, "{on} {nearest}");
        }
        let over = at(0.0, 0.05, 0.0);
        assert_eq!(on(over, None, &[flat]), None, "not from so high");
        assert_eq!(by_grip(over, &[flat], 1.0).unwrap().entity, entity);
        assert_eq!(by_grip(at(0.0, 0.07, 0.0), &[flat], 1.0), None);
        // Its edge, where it has one, goes before it.
        let edge = Handhold::new(Kind::Edge(0.1)).lies(world.spawn_empty().id(), &place);
        assert_eq!(
            on(at(0.0, 0.01, 0.0), None, &[flat, edge]).unwrap().0,
            edge.entity
        );
        // From afar.
        let eye = Vec3::new(0.0, 0.6, 0.7);
        let met = |to: Vec3| flat.met(Ray3d::new(eye, Dir3::new(to - eye).unwrap()));
        let far = met(at(0.11, 0.0, 0.04)).unwrap();
        assert!((far - eye.distance(at(0.11, 0.0, 0.04))).abs() < 1e-5);
        assert_eq!(met(at(0.13, 0.0, 0.04)), None);
        assert_eq!(edge.met(Ray3d::new(eye, Dir3::NEG_Y)), None);
        let away = Ray3d::new(eye, Dir3::new(eye - at(0.0, 0.0, 0.0)).unwrap());
        assert_eq!(flat.met(away), None);
    }

    #[test]
    fn how_near_is_measured_in_the_players_own_metres() {
        let (_, all) = all();
        let at = Vec3::new(-0.03, 0.0, 0.0);
        let far = Vec3::Y * 9.0;
        assert!(reached(at, far, None, &all, 1.0).is_some());
        assert!(reached(at, far, None, &all, 0.5).is_none());
        assert!(reached(at * 0.5, far, None, &all, 0.5).is_some());
    }
}
