//! What two hands do with a map they hold, both grips closed: drawn apart or put together, they zoom it, by
//! as much as the distance between them grows; one moved while the other keeps still, or both moved alike,
//! moves it. No systems, and nothing of how a headset says where the hands are.

use bevy::prelude::*;

/// How far the map goes for how far a hand does: it is at arm's length, and wider than an arm is long.
const REACH: f32 = 1.5;
/// How fast what the hands do is followed: a hand that keeps still trembles, which a moment's mean does not.
const STEADY: f32 = 18.0;
/// Of two hands that go opposite ways, how fast the slower is against the faster for that to begin to be a
/// pull, and for it to be nothing else: below that, the slower is the one that keeps still.
const STILL: f32 = 0.2;
const PULLS: f32 = 0.45;
/// How near each other the hands are taken to be at least, in metres.
const NEAR: f32 = 0.08;

/// What the hands did in a moment: how many times as large the map is to be, and how far it goes over the
/// table (x, z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulled {
    pub by: f32,
    pub slide: Vec2,
}

/// The two hands while both hold the map: where each is, its trembling evened out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    hands: [Vec3; 2],
}

impl Pull {
    /// Both grips have been closed, the hands here.
    pub fn begun(hands: [Vec3; 2]) -> Self {
        Self { hands }
    }

    /// `dt` seconds on, the hands here now.
    pub fn step(&mut self, hands: [Vec3; 2], dt: f32) -> Pulled {
        let part = 1.0 - (-STEADY * dt).exp();
        let was = self.hands;
        for (at, to) in self.hands.iter_mut().zip(hands) {
            *at = at.lerp(to, part);
        }
        let between = was[1] - was[0];
        let far = between.length();
        let along = between.normalize_or(Vec3::X);
        let went = [self.hands[0] - was[0], self.hands[1] - was[1]];
        // How far each went along the line between them, and across it.
        let on = went.map(|w| w.dot(along));
        let off = [went[0] - along * on[0], went[1] - along * on[1]];
        // Whether they go apart or together, or one of them alone.
        let pulls = if on[0] * on[1] < 0.0 {
            let (slow, fast) = (on[0].abs().min(on[1].abs()), on[0].abs().max(on[1].abs()));
            smooth(STILL, PULLS, slow / fast)
        } else {
            0.0
        };
        let grows = pulls * (on[1] - on[0]);
        let far = far.max(NEAR);
        let by = ((far + grows) / far).clamp(0.5, 2.0);
        let goes = |a: f32, b: f32| {
            if a * b > 0.0 {
                a.signum() * a.abs().max(b.abs())
            } else {
                a + b
            }
        };
        let slides = along * ((1.0 - pulls) * goes(on[0], on[1]) + pulls * (on[0] + on[1]) / 2.0)
            + Vec3::new(
                goes(off[0].x, off[1].x),
                goes(off[0].y, off[1].y),
                goes(off[0].z, off[1].z),
            );
        Pulled {
            by,
            slide: slides.xz() * REACH,
        }
    }
}

/// The place of the table the map is zoomed about: the middle of where the hands' beams (each from where,
/// which way) meet it within its window, or the window's own where neither does.
pub fn pointed_at(beams: [(Vec3, Vec3); 2], (window, ground): (Rect, f32)) -> Vec2 {
    let on: Vec<Vec2> = beams
        .into_iter()
        .filter_map(|(from, way)| {
            let along = (ground - from.y) / way.y;
            let at = (from + way * along).xz();
            (along.is_finite() && along > 0.0 && window.contains(at)).then_some(at)
        })
        .collect();
    if on.is_empty() {
        window.center()
    } else {
        on.iter().sum::<Vec2>() / on.len() as f32
    }
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 90.0;

    /// All that comes of the hands going from here to there in a second, and then keeping still for one.
    fn done(from: [Vec3; 2], to: [Vec3; 2]) -> Pulled {
        trembling(from, to, 0.0)
    }

    fn trembling(from: [Vec3; 2], to: [Vec3; 2], by: f32) -> Pulled {
        let mut pull = Pull::begun(from);
        let mut all = Pulled {
            by: 1.0,
            slide: Vec2::ZERO,
        };
        for i in 1..=180 {
            let t = (i as f32 / 90.0).min(1.0);
            let shake = |k: usize| {
                let s = i as f32 * (2.1 + k as f32) + k as f32;
                Vec3::new(s.sin(), (s * 1.3).cos(), (s * 0.7).sin()) * by
            };
            let hands = [0, 1].map(|k| from[k].lerp(to[k], t) + shake(k));
            let now = pull.step(hands, DT);
            all.by *= now.by;
            all.slide += now.slide;
        }
        all
    }

    const HANDS: [Vec3; 2] = [Vec3::new(-0.1, 0.3, 0.6), Vec3::new(0.1, 0.3, 0.6)];

    #[test]
    fn hands_drawn_apart_zoom_in_and_put_together_zoom_out() {
        let apart = [HANDS[0] - Vec3::X * 0.1, HANDS[1] + Vec3::X * 0.1];
        let zoomed = done(HANDS, apart);
        assert!((zoomed.by - 2.0).abs() < 0.03, "twice as far: {zoomed:?}");
        assert!(zoomed.slide.length() < 1e-3, "{zoomed:?}");
        let back = done(apart, HANDS);
        assert!((back.by - 0.5).abs() < 0.02, "{back:?}");
        // One a little faster than the other is a pull all the same; up and down as well.
        let uneven = [HANDS[0] - Vec3::X * 0.07, HANDS[1] + Vec3::X * 0.13];
        assert!((done(HANDS, uneven).by - 2.0).abs() < 0.05);
        let up = [HANDS[0] - Vec3::Y * 0.1, HANDS[1] + Vec3::Y * 0.1];
        assert!(done(HANDS, up).by > 1.2);
    }

    #[test]
    fn one_hand_moved_while_the_other_keeps_still_moves_the_map_alone() {
        for (hand, by) in [
            (1, Vec3::new(0.2, 0.0, 0.0)),
            (1, Vec3::new(-0.1, 0.0, 0.0)),
            (0, Vec3::new(0.05, 0.0, -0.2)),
            (0, Vec3::new(0.0, 0.0, 0.15)),
        ] {
            let mut to = HANDS;
            to[hand] += by;
            let moved = done(HANDS, to);
            assert!((moved.by - 1.0).abs() < 1e-3, "{moved:?}");
            let wanted = by.xz() * REACH;
            assert!(moved.slide.distance(wanted) < 0.02, "{moved:?} {wanted}");
        }
    }

    #[test]
    fn a_hand_that_trembles_keeps_still() {
        let mut to = HANDS;
        to[1] += Vec3::X * 0.2;
        let moved = trembling(HANDS, to, 0.0008);
        assert!((moved.by - 1.0).abs() < 0.05, "{moved:?}");
        let still = trembling(HANDS, HANDS, 0.0008);
        assert!((still.by - 1.0).abs() < 0.05, "{still:?}");
        assert!(still.slide.length() < 0.01, "{still:?}");
    }

    #[test]
    fn a_map_is_zoomed_about_where_the_beams_meet_it() {
        let window = (
            Rect::from_center_size(Vec2::ZERO, Vec2::new(0.9, 0.4)),
            0.02,
        );
        let down = |x: f32| (Vec3::new(x, 0.52, 0.0), Vec3::NEG_Y);
        let near = |a: Vec2, b: Vec2| a.distance(b) < 1e-5;
        assert!(near(
            pointed_at([down(0.1), down(0.3)], window),
            Vec2::new(0.2, 0.0)
        ));
        assert!(near(
            pointed_at([down(0.1), down(2.0)], window),
            Vec2::new(0.1, 0.0)
        ));
        let up = (Vec3::Y, Vec3::Y);
        let level = (Vec3::Y, Vec3::X);
        assert!(near(pointed_at([up, level], window), Vec2::ZERO));
    }

    #[test]
    fn both_hands_moved_alike_move_the_map_as_one_does() {
        let by = Vec3::new(0.1, 0.0, -0.1);
        let moved = done(HANDS, HANDS.map(|h| h + by));
        assert!((moved.by - 1.0).abs() < 1e-3);
        assert!(moved.slide.distance(by.xz() * REACH) < 0.02, "{moved:?}");
    }
}
