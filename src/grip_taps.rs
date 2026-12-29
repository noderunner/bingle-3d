//! A controller's grip tapped twice, in a headset, looks closer at the area of the map it points at: the map is
//! drawn larger until the area fills it, its middle in the middle, and the same again has it whole (`area_view.rs`,
//! as Ctrl and a double-click do in the window).
//!
//! - **A tap** is a grip closed and opened again at once ([`Taps`]). Two of them soon after one another are the
//!   player's; one is nobody's, but that a controller whose grip has something else to do too (it shows the HUD,
//!   `vr.rs`) does that once it is known that no second one follows. A grip held is none, nor one closed with the
//!   other: that holds the map (`map_zoom.rs`). Nor is one that lets go of the slate, or takes hold of that or of a
//!   corner (`GraspHand::uses_grip`).
//! - **A globe that hangs over the map** (`globe.rs`), pointed at, goes back to where it hangs by itself and to its own
//!   size (`globe/in_hand.rs`): it is no part of the map.
//! - **What it points at** is where its beam meets the map; and of a controller that is a hand (`grasp.rs`), which
//!   has no beam there, what lies under that. A tap on a figure picks it up and puts it back, and counts as well;
//!   one that put it down somewhere else does not.
//!
//! [`Taps`] and [`area_at`] have no Bevy systems in them.

use bevy::picking::pointer::PointerId;
use bevy::prelude::*;

use crate::area_view::{DoubleClicked, Outlines};
use crate::areas;
use crate::drag::LetGoOf;
use crate::globe::Globe;
use crate::globe::in_hand::SentBack;
use crate::grasp::GraspHand;
use crate::map_zoom::MapZoom;
use crate::ray_pointer::{Pulse, RayPointer};

/// How long a tap's grip is closed at the most, and how long after it the second one is closed, in seconds.
const TAP: f32 = 0.3;
const BETWEEN: f32 = 0.35;
/// What the controller does as the second is known.
const FELT: (f32, f32) = (0.35, 0.03);
/// How far from the middle of a globe over the map a beam may go by to point at it, against its radius: at it, or at
/// what stands on it.
const BESIDE_GLOBE: f32 = 1.4;

/// The grip of a controller, on the entity of its `RayPointer`: closed or not, as whoever reads it says.
#[derive(Component, Debug, Default)]
pub struct Grip {
    pub closed: bool,
    taps: Taps,
    /// What came of it in this frame.
    pub tapped: Tapped,
}

/// What a grip has been tapped to now.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Tapped {
    #[default]
    No,
    /// Once, and it may be the first of two.
    First,
    /// Once, and no second one followed.
    Once,
    Twice,
}

/// A grip as it is tapped.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Taps {
    closed: bool,
    /// How long it has been closed, or open.
    since: f32,
    /// It was tapped once before that.
    once: bool,
    /// Closed, it did something else.
    other: bool,
}

impl Taps {
    /// `passed` seconds on, the grip `closed` or not, and closed for something `other` or not.
    fn step(&mut self, closed: bool, other: bool, passed: f32) -> Tapped {
        let was = std::mem::replace(&mut self.closed, closed);
        self.since += passed;
        match (was, closed) {
            (false, true) => {
                self.since = 0.0;
                self.other = other;
                Tapped::No
            }
            (true, true) => {
                self.other |= other;
                Tapped::No
            }
            (true, false) => {
                let tap = !self.other && !other && self.since <= TAP;
                let twice = tap && self.once;
                self.once = tap && !twice;
                self.since = 0.0;
                match (tap, twice) {
                    (_, true) => Tapped::Twice,
                    (true, _) => Tapped::First,
                    _ => Tapped::No,
                }
            }
            (false, false) if self.once && self.since > BETWEEN => {
                self.once = false;
                Tapped::Once
            }
            (false, false) => Tapped::No,
        }
    }
}

/// The area at a place of the map as it lies whole: of several that lie in one another, the smallest.
fn area_at(outlines: &Outlines, at: Vec2) -> Option<&str> {
    let size = |polygons: &[Vec<Vec2>]| -> f32 {
        let across = |p: &Vec<Vec2>| {
            Rect::from_corners(
                p.iter().copied().fold(Vec2::MAX, Vec2::min),
                p.iter().copied().fold(Vec2::MIN, Vec2::max),
            )
        };
        polygons
            .iter()
            .map(|p| across(p).size().element_product())
            .sum()
    };
    (outlines.0.iter())
        .filter(|(_, polygons)| areas::holds(polygons, at))
        .min_by(|a, b| size(a.1).total_cmp(&size(b.1)))
        .map(|(id, _)| id.as_str())
}

/// Where the grips have been counted ([`Grip::tapped`]).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Counted;

pub struct GripTapsPlugin;

impl Plugin for GripTapsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DoubleClicked>()
            .add_message::<SentBack>()
            .add_message::<LetGoOf>()
            .add_message::<Pulse>()
            .add_systems(PreUpdate, (count, look).chain().in_set(Counted));
    }
}

/// Counts each grip's taps, while there is a map to look closer at.
fn count(
    mut grips: Query<(&PointerId, &RayPointer, &mut Grip, Option<&GraspHand>)>,
    mut let_go: MessageReader<LetGoOf>,
    zoom: Option<Res<MapZoom>>,
    time: Res<Time<Real>>,
) {
    let put_down: Vec<PointerId> = (let_go.read())
        .filter(|l| l.to.is_some())
        .map(|l| l.pointer)
        .collect();
    let map = zoom.is_some_and(|z| z.zooms());
    let both = grips.iter().filter(|(_, _, g, _)| g.closed).count() > 1;
    for (id, pointer, mut grip, hand) in &mut grips {
        let closed = grip.closed && pointer.tracked;
        let (mut taps, mut tapped) = (Taps::default(), Tapped::No);
        if map {
            taps = grip.taps;
            if put_down.contains(id) {
                // Told of a moment after the grip that did it was opened.
                taps.once = false;
            }
            let other = both || hand.is_some_and(GraspHand::uses_grip);
            tapped = taps.step(closed, other, time.delta_secs());
        }
        if (grip.taps, grip.tapped) != (taps, tapped) {
            (grip.taps, grip.tapped) = (taps, tapped);
        }
    }
}

/// Looks closer at what a grip tapped twice points at.
fn look(
    grips: Query<(
        &PointerId,
        &Grip,
        &RayPointer,
        &GlobalTransform,
        Option<&GraspHand>,
    )>,
    maps: Query<&Outlines>,
    zoom: Option<Res<MapZoom>>,
    (mut closer, mut back): (MessageWriter<DoubleClicked>, MessageWriter<SentBack>),
    mut pulses: MessageWriter<Pulse>,
) {
    let (Some(zoom), Ok(outlines)) = (zoom, maps.single()) else {
        return;
    };
    let Some((window, high)) = zoom.window() else {
        return;
    };
    for (id, _, pointer, at, hand) in grips.iter().filter(|(_, g, ..)| g.tapped == Tapped::Twice) {
        // A globe over the map goes back to where it hangs by itself.
        let ray = pointer.ray(at);
        let on_globe = |g: Globe| crate::globe::met(ray, g.now.middle, g.radius() * BESIDE_GLOBE);
        let meets = zoom.globe().and_then(on_globe);
        if !pointer.on_panel() && meets.is_some_and(|(_, meets)| meets) {
            back.write(SentBack);
            pulses.write(Pulse {
                pointer: *id,
                strength: FELT.0,
                seconds: FELT.1,
            });
            continue;
        }
        let on_map = |at: &Vec3| window.contains(at.xz());
        let under = (hand.and_then(GraspHand::is_at))
            .map(|at| at.with_y(high))
            .filter(on_map);
        let ahead = || {
            let ray = pointer.ray(at);
            let (from, way) = (ray.origin, Vec3::from(ray.direction));
            let along = (high - from.y) / way.y;
            (!pointer.on_panel() && along.is_finite() && along > 0.0)
                .then(|| from + way * along)
                .filter(on_map)
        };
        let Some(hit) = under.or_else(ahead) else {
            continue;
        };
        let Some(area) = area_at(outlines, zoom.to_map(hit).xz()) else {
            continue;
        };
        closer.write(DoubleClicked {
            at: area.to_string(),
            hit: Some(hit),
            map: true,
        });
        pulses.write(Pulse {
            pointer: *id,
            strength: FELT.0,
            seconds: FELT.1,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_zoom::Zooms;
    use bevy::picking::pointer::PointerMap;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const FRAME: f32 = 0.05;

    /// What came of a grip closed (`#`) and open (`.`), a character for each frame; `x` is closed for something
    /// else.
    fn tapped(frames: &str) -> Vec<Tapped> {
        let mut taps = Taps::default();
        let all = frames.chars().map(|c| taps.step(c != '.', c == 'x', FRAME));
        all.filter(|t| *t != Tapped::No).collect()
    }

    #[test]
    fn two_quick_taps_are_told_from_one_from_a_grip_held_and_from_one_that_did_something_else() {
        use Tapped::*;
        assert_eq!(tapped("##..##.........."), [First, Twice]);
        assert_eq!(tapped("##.............."), [First, Once]);
        // The second too late: one, and one again.
        assert_eq!(
            tapped("##..........##.........."),
            [First, Once, First, Once]
        );
        assert_eq!(tapped("##########......"), []);
        assert_eq!(tapped("##..##########......"), [First]);
        assert_eq!(tapped("#xx..##.........."), [First, Once]);
        // Four are two times two, and three are two and one.
        assert_eq!(tapped("##..##..##..##.."), [First, Twice, First, Twice]);
        assert_eq!(tapped("##..##..##.........."), [First, Twice, First, Once]);
    }

    fn square(x: f32, z: f32, half: f32) -> Vec<Vec2> {
        let r = Rect::from_center_half_size(Vec2::new(x, z), Vec2::splat(half));
        let (a, b) = (r.min, r.max);
        vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)]
    }

    struct Table {
        app: App,
        hands: [Entity; 2],
    }

    impl Table {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                    FRAME,
                )))
                .insert_resource(MapZoom::of(Zooms {
                    map: Rect::new(-0.5, -0.3, 0.5, 0.3),
                    ground: 0.0,
                    sunk: 0.0,
                    raised: Default::default(),
                    globe: None,
                }))
                .init_resource::<PointerMap>()
                .add_plugins(GripTapsPlugin);
            let areas = [
                ("meadow", vec![square(-0.25, 0.0, 0.2)]),
                ("pond", vec![square(-0.25, 0.0, 0.05)]),
                ("hill", vec![square(0.25, 0.0, 0.2)]),
            ];
            app.world_mut()
                .spawn(Outlines(areas.map(|(id, p)| (id.to_string(), p)).into()));
            let hands = [0, 1].map(|n| {
                app.world_mut()
                    .spawn((RayPointer::bundle(n), Grip::default()))
                    .id()
            });
            let mut table = Table { app, hands };
            for hand in hands {
                table.get::<RayPointer>(hand).tracked = true;
                table.points(hand, Vec3::new(0.0, 0.0, 9.0));
            }
            table
        }

        fn get<C: Component<Mutability = bevy::ecs::component::Mutable>>(
            &mut self,
            of: Entity,
        ) -> Mut<'_, C> {
            self.app.world_mut().get_mut::<C>(of).unwrap()
        }

        fn points(&mut self, hand: Entity, at: Vec3) {
            let from = Transform::from_xyz(0.0, 0.5, 0.8).looking_at(at, Vec3::Y);
            *self.get::<GlobalTransform>(hand) = from.into();
        }

        /// Taps these hands' grips, and says which areas are looked closer at.
        fn taps(&mut self, hands: &[Entity], times: usize) -> Vec<String> {
            for frame in 0..4 * times {
                for hand in hands {
                    self.get::<Grip>(*hand).closed = frame % 4 < 2;
                }
                self.app.update();
            }
            let mut told = self
                .app
                .world_mut()
                .resource_mut::<Messages<DoubleClicked>>();
            told.drain()
                .map(|d| {
                    assert!(d.map && d.hit.is_some());
                    d.at
                })
                .collect()
        }
    }

    #[test]
    fn either_grip_tapped_twice_looks_closer_at_the_area_its_beam_meets() {
        let mut table = Table::new();
        let [left, right] = table.hands;
        table.points(left, Vec3::new(0.2, 0.0, 0.1));
        table.points(right, Vec3::new(-0.4, 0.0, 0.0));
        assert_eq!(table.taps(&[left], 2), ["hill"]);
        assert_eq!(table.taps(&[right], 2), ["meadow"]);
        // Of areas in one another, the inner one.
        table.points(right, Vec3::new(-0.24, 0.0, 0.0));
        assert_eq!(table.taps(&[right], 2), ["pond"]);
        // Both together hold the map; one tap is none; and past the map there is nothing.
        assert!(table.taps(&[left, right], 2).is_empty());
        assert!(table.taps(&[left], 1).is_empty());
        (0..12).for_each(|_| table.app.update());
        table.points(left, Vec3::new(0.2, 0.0, -0.6));
        assert!(table.taps(&[left], 2).is_empty());
        table.points(left, Vec3::new(0.0, 3.0, 0.0));
        assert!(table.taps(&[left], 2).is_empty());
    }

    #[test]
    fn a_figure_put_down_between_them_is_no_tap() {
        let mut table = Table::new();
        let [left, _] = table.hands;
        table.points(left, Vec3::new(0.2, 0.0, 0.1));
        let pointer = *table.app.world().get::<PointerId>(left).unwrap();
        for (to, looks) in [(Some("hill".to_string()), 0), (None, 1)] {
            assert!(table.taps(&[left], 1).is_empty());
            table.app.world_mut().write_message(LetGoOf { pointer, to });
            assert_eq!(table.taps(&[left], 1).len(), looks);
            (0..12).for_each(|_| table.app.update());
        }
    }

    #[test]
    fn a_grip_that_a_corner_or_the_slate_has_is_no_tap() {
        let mut table = Table::new();
        let [left, _] = table.hands;
        table.points(left, Vec3::new(0.2, 0.0, 0.1));
        for (used, looks) in [(true, 0), (false, 1)] {
            let hand = GraspHand::for_test(crate::grasp::Side::Left, used);
            table.app.world_mut().entity_mut(left).insert(hand);
            assert_eq!(table.taps(&[left], 2).len(), looks);
            (0..12).for_each(|_| table.app.update());
        }
    }

    #[test]
    fn a_board_that_is_no_map_has_nothing_to_look_closer_at() {
        let mut table = Table::new();
        let [left, _] = table.hands;
        table.points(left, Vec3::new(0.2, 0.0, 0.1));
        table.app.insert_resource(MapZoom::default());
        assert!(table.taps(&[left], 2).is_empty());
        assert_eq!(table.get::<Grip>(left).tapped, Tapped::No);
    }
}
