//! What a hand takes hold of that is no figure: a corner of the table (`table_size.rs`) or of the slate
//! (`hand_slate/size.rs`), which is then drawn out or in, and an edge of the slate where that floats
//! (`hand_slate/held.rs`). Nothing is drawn there: a hand that comes very near one is drawn onto it, as a magnet
//! draws, and is felt, and its grip closed then is that one's ([`GraspHand::takes`](super::GraspHand::takes)).
//!
//! - **It is reached by the hand, never by its beam**, with either hand, and only with the grip: a trigger is a
//!   click.
//! - **A corner is reached with the tip of the finger too** that a hand with nothing near it points with, since
//!   that is what is brought to it; an edge only with the hand itself, or a finger that points at what is on the
//!   slate from near by would be on its edge.
//! - **A corner goes before an edge**, which ends in it.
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

/// A place a hand may take hold of: at its entity's origin, or along its x.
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
}

impl Handhold {
    /// One that is not there yet.
    pub fn new(kind: Kind) -> Self {
        Handhold { there: false, kind }
    }

    /// Where it is in the world, its entity being at `place`.
    pub(super) fn lies(&self, entity: Entity, place: &GlobalTransform) -> Lies {
        let half = match self.kind {
            Kind::Corner => 0.0,
            Kind::Edge(half) => half,
        };
        Lies {
            entity,
            ends: [-half, half].map(|x| place.transform_point(Vec3::X * x)),
            corner: self.kind == Kind::Corner,
        }
    }
}

/// A handhold in the world: from where to where it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Lies {
    pub entity: Entity,
    pub ends: [Vec3; 2],
    pub corner: bool,
}

impl Lies {
    /// The place on it that is nearest to `at`.
    pub fn nearest(&self, at: Vec3) -> Vec3 {
        let [from, to] = self.ends;
        let way = to - from;
        let along = (at - from).dot(way) / way.length_squared().max(1e-12);
        from + way * along.clamp(0.0, 1.0)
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
/// its tip at `tip`: the nearest corner, or else the nearest edge; the one it is `on` keeps it for a little longer.
/// A metre of the player's own is `real` of the world's.
pub(super) fn reached(
    at: Vec3,
    tip: Vec3,
    on: Option<Entity>,
    all: &[Lies],
    real: f32,
) -> Option<OnHandhold> {
    let of = |corners: bool, [reach, keep]: [f32; 2]| {
        (all.iter())
            .filter(|lies| lies.corner == corners)
            .filter_map(|lies| {
                let place = lies.nearest(at);
                let off = place.distance(at);
                let off = if corners {
                    off.min(place.distance(tip))
                } else {
                    off
                };
                let most = if on == Some(lies.entity) { keep } else { reach };
                (off <= most * real).then_some(OnHandhold {
                    entity: lies.entity,
                    at: place,
                    off,
                })
            })
            .min_by(|a, b| a.off.total_cmp(&b.off))
    };
    of(true, CORNER).or_else(|| of(false, EDGE))
}

/// The edge that a grip closed by a hand at `at`, which is on nothing, takes: the nearest.
pub(super) fn by_grip(at: Vec3, all: &[Lies], real: f32) -> Option<OnHandhold> {
    (all.iter().filter(|lies| !lies.corner))
        .map(|lies| {
            let place = lies.nearest(at);
            OnHandhold {
                entity: lies.entity,
                at: place,
                off: place.distance(at),
            }
        })
        .filter(|on| on.off <= EDGE_BY_GRIP * real)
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
