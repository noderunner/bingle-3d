//! How a map lies in its window on the board: how large, and moved how far. A map at its own size fills
//! the window; one drawn larger goes on past the window's edges, where nothing of it is seen, and always
//! covers the whole of it, but on a stage ([`View::staged`]): there what is shown is in the middle wherever on
//! the map it is, and the window is bare past the map's edge ([`View::beyond`]). Arithmetic, with no systems
//! and no game in it.

use bevy::prelude::*;

/// The largest a map is drawn, against its own size.
pub const MOST: f32 = 5.0;
/// Of the window, how much what is shown in it (`View::showing`) may take at most; and within how much of
/// it, each way, what is there already is left where it is.
const FILLS: f32 = 0.8;
const AT_EASE: f32 = 0.7;
/// Of a long area, how much is shown on a stage to either side of what stands there, against how wide the area
/// is the other way; and how much of the window what is shown there takes.
const BESIDE: f32 = 1.1;
const FILLS_STAGE: f32 = 0.92;

/// How a map lies on the table: `scale` times its own size, and moved by `shift`, both in the board's
/// plane (x, z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub scale: f32,
    pub shift: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self::WHOLE
    }
}

impl View {
    /// The whole of it, as the board was built.
    pub const WHOLE: View = View {
        scale: 1.0,
        shift: Vec2::ZERO,
    };

    pub fn is_whole(&self) -> bool {
        *self == Self::WHOLE
    }

    /// Where a place of the map is on the table.
    pub fn on_table(&self, at: Vec2) -> Vec2 {
        at * self.scale + self.shift
    }

    /// Which place of the map is at one of the table.
    pub fn on_map(&self, at: Vec2) -> Vec2 {
        (at - self.shift) / self.scale
    }

    /// What of the map is seen in the window, which is as large as the map at its own size.
    pub fn seen(&self, map: Rect) -> Rect {
        Rect::from_corners(self.on_map(map.min), self.on_map(map.max))
    }

    /// The nearest to this that covers the whole window, no larger than [`MOST`].
    fn covering(self, map: Rect) -> Self {
        let scale = self.scale.clamp(1.0, MOST);
        if scale <= 1.0 + 1e-4 {
            return Self::WHOLE;
        }
        // Neither end of the map inside the window's.
        let (least, most) = (map.max * (1.0 - scale), map.min * (1.0 - scale));
        View {
            scale,
            shift: self.shift.clamp(least, most),
        }
    }

    /// `by` times as large, the place of the table `about` staying over the same place of the map while
    /// the map's edges let it.
    pub fn zoomed(self, by: f32, about: Vec2, map: Rect) -> Self {
        let scale = (self.scale * by).clamp(1.0, MOST);
        let held = self.on_map(about.clamp(map.min, map.max));
        View {
            scale,
            shift: about.clamp(map.min, map.max) - held * scale,
        }
        .covering(map)
    }

    /// Moved so far over the table.
    pub fn slid(self, by: Vec2, map: Rect) -> Self {
        View {
            shift: self.shift + by,
            ..self
        }
        .covering(map)
    }

    /// Moved so that these places of the map, and `round` about each, are seen: as it is where they are
    /// well within the window, else with them in its middle, smaller where they would not fit.
    pub fn showing(self, places: &[Vec2], round: f32, map: Rect) -> Self {
        let Some(first) = places.first() else {
            return self;
        };
        let all = places
            .iter()
            .fold(Rect::from_center_half_size(*first, Vec2::ZERO), |r, p| {
                r.union_point(*p)
            });
        let ease = Rect::from_center_size(self.seen(map).center(), self.seen(map).size() * AT_EASE);
        let wide = all.inflate(round);
        // Past the map's edge there is nothing to be seen.
        let wide = wide.intersect(map);
        if self.is_whole() || (ease.contains(all.min) && ease.contains(all.max)) {
            return self;
        }
        let fits = (map.size() * FILLS / wide.size().max(Vec2::splat(1e-6))).min_element();
        let scale = self.scale.min(fits).max(1.0);
        View {
            scale,
            shift: map.center() - wide.center() * scale,
        }
        .covering(map)
    }

    /// So large that this part of the map fills what is `seen` of the window (all of it, or what of it the
    /// camera has in its picture), and in the middle of that as far as the map's edges let it; whole where
    /// it fills that as it is.
    pub fn filled(part: Rect, seen: Rect, map: Rect) -> Self {
        Self::centred(part, FILLS, seen, map).covering(map)
    }

    /// So large that this part of the map takes this share of what is `seen` of the window, and in the middle
    /// of that wherever on the map it is.
    fn centred(part: Rect, fills: f32, seen: Rect, map: Rect) -> Self {
        let within = seen.intersect(map);
        let within = if within.is_empty() { map } else { within };
        let fits = within.size() * fills / part.size().max(Vec2::splat(1e-6));
        let scale = fits.min_element().clamp(1.0, MOST);
        View {
            scale,
            shift: within.center() - part.center() * scale,
        }
    }

    /// As [`View::filled`], for what happens at `foot` in this area: the area is in the middle of what is
    /// `seen` though it is at the map's edge, the window bare past that; and of one much longer than it is
    /// wide, only what is about `foot`.
    pub fn staged(area: Rect, foot: Vec2, seen: Rect, map: Rect) -> Self {
        let most = area.size().min_element() * BESIDE;
        let about = area.intersect(Rect::from_center_half_size(foot, Vec2::splat(most)));
        let part = if about.is_empty() { area } else { about };
        Self::centred(part, FILLS_STAGE, seen, map)
    }

    /// How far within each side of the window the map ends, on the table: the sides by least x, greatest x,
    /// least z and greatest z, 0 where it covers the window as far as that.
    pub fn beyond(&self, map: Rect) -> Vec4 {
        let (least, most) = (self.on_table(map.min), self.on_table(map.max));
        let bare = Vec4::new(
            least.x - map.min.x,
            map.max.x - most.x,
            least.y - map.min.y,
            map.max.y - most.y,
        );
        // Not what comes of reckoning it.
        Vec4::select(bare.cmpgt(Vec4::splat(1e-5)), bare, Vec4::ZERO)
    }

    /// A part of the way from this to `to`: whatever both have in the same place stays there on the way.
    pub fn towards(self, to: View, part: f32) -> Self {
        View {
            scale: self.scale + (to.scale - self.scale) * part,
            shift: self.shift.lerp(to.shift, part),
        }
    }

    /// Whether this is so near `to` that nobody would see the difference.
    pub fn is_near(&self, to: View) -> bool {
        (self.scale - to.scale).abs() < 1e-3 && self.shift.distance(to.shift) < 2e-4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 900 mm by 440 mm, its middle a little off the table's.
    fn map() -> Rect {
        Rect::from_center_size(Vec2::new(0.01, -0.02), Vec2::new(0.9, 0.44))
    }

    fn near(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-5
    }

    fn covers(view: View) -> bool {
        let seen = view.seen(map());
        map().inflate(1e-5).contains(seen.min) && map().inflate(1e-5).contains(seen.max)
    }

    #[test]
    fn a_map_is_zoomed_about_the_place_pointed_at() {
        let at = Vec2::new(0.2, 0.1);
        let one = View::WHOLE.zoomed(2.0, at, map());
        assert_eq!(one.scale, 2.0);
        assert!(near(one.on_table(at), at), "it stays under the pointer");
        assert!(near(one.on_map(one.on_table(Vec2::ONE)), Vec2::ONE));
        // On from there, about another place.
        let other = Vec2::new(-0.3, 0.0);
        let held = one.on_map(other);
        let two = one.zoomed(1.5, other, map());
        assert!(near(two.on_table(held), other));
        assert!(covers(one) && covers(two));
    }

    #[test]
    fn a_map_never_leaves_a_part_of_its_window_bare() {
        let mut view = View::WHOLE.zoomed(3.0, Vec2::new(0.4, 0.2), map());
        for by in [
            Vec2::new(9.0, 0.0),
            Vec2::new(0.0, 9.0),
            Vec2::new(-9.0, 0.3),
            Vec2::new(0.1, -9.0),
        ] {
            view = view.slid(by, map());
            assert!(covers(view), "{view:?}");
        }
        // Drawn smaller again in a corner, the edges hold it in.
        for _ in 0..20 {
            view = view.zoomed(0.9, map().min, map());
            assert!(covers(view), "{view:?}");
        }
        assert!(view.is_whole(), "and it ends as it began: {view:?}");
    }

    #[test]
    fn a_map_is_never_smaller_than_its_window_nor_larger_than_the_most() {
        assert!(View::WHOLE.zoomed(0.2, Vec2::ZERO, map()).is_whole());
        assert!(View::WHOLE.slid(Vec2::ONE, map()).is_whole());
        let large = View::WHOLE.zoomed(1000.0, Vec2::ZERO, map());
        assert_eq!(large.scale, MOST);
        assert!(covers(large));
    }

    #[test]
    fn a_place_off_the_window_is_brought_into_it() {
        let view = View::WHOLE.zoomed(3.0, map().min, map());
        let far = map().center() + Vec2::new(0.2, 0.1);
        assert!(!view.seen(map()).contains(far));
        let there = view.showing(&[far], 0.05, map());
        assert!(near(there.on_table(far), map().center()));
        assert_eq!(there.scale, 3.0, "as large as it was");
        // Seen well already, it stays where it is.
        let a_little = far + Vec2::new(0.02, 0.0);
        assert_eq!(there.showing(&[a_little], 0.05, map()), there);
        // Of the whole map everything is seen, and of no place there is nothing to show.
        assert!(View::WHOLE.showing(&[far], 0.05, map()).is_whole());
        assert_eq!(view.showing(&[], 0.05, map()), view);
    }

    #[test]
    fn places_far_apart_are_both_seen_the_map_smaller_for_it() {
        let view = View::WHOLE.zoomed(4.0, Vec2::ZERO, map());
        let places = [Vec2::new(-0.25, 0.0), Vec2::new(0.2, 0.1)];
        let both = view.showing(&places, 0.03, map());
        assert!(both.scale < 4.0 && both.scale > 1.0, "{both:?}");
        assert!(covers(both));
        for p in places {
            assert!(both.seen(map()).contains(p), "{both:?} {p}");
        }
        // At two ends of the map, the whole of it.
        let ends = [map().min, map().max];
        assert!(view.showing(&ends, 0.03, map()).is_whole());
    }

    #[test]
    fn a_part_of_the_map_fills_what_is_seen_of_the_window() {
        let part = Rect::from_center_size(Vec2::new(0.15, 0.03), Vec2::new(0.12, 0.10));
        let view = View::filled(part, map(), map());
        assert!((view.scale - 0.44 * FILLS / 0.10).abs() < 1e-4, "{view:?}");
        assert!(near(view.on_table(part.center()), map().center()));
        assert!(covers(view));
        // Where the camera sees a corner of the window only, it fills that.
        let corner = Rect::from_corners(Vec2::ZERO, Vec2::new(0.6, 0.6));
        let there = View::filled(part, corner, map());
        assert!(there.scale < view.scale && covers(there));
        assert!(near(
            there.on_table(part.center()),
            corner.intersect(map()).center()
        ));
        // At the map's edge, as near the middle as leaves none of the window bare.
        let edge = Rect::from_corners(map().min, map().min + 0.1);
        let at_edge = View::filled(edge, map(), map());
        assert!(covers(at_edge) && at_edge.seen(map()).contains(edge.center()));
        // One that fills it already leaves it whole; one looked past is sought in all of it.
        assert!(View::filled(map(), map(), map()).is_whole());
        let off = Rect::from_center_size(Vec2::splat(9.0), Vec2::ONE);
        assert_eq!(View::filled(part, off, map()), view);
        assert_eq!(
            View::filled(
                Rect::from_center_size(Vec2::ZERO, Vec2::splat(1e-3)),
                map(),
                map()
            )
            .scale,
            MOST
        );
    }

    #[test]
    fn a_stage_is_in_the_middle_though_its_area_is_at_the_maps_edge() {
        // In the far left corner of the map.
        let area = Rect::from_corners(map().min, map().min + Vec2::new(0.12, 0.10));
        let foot = area.center() + Vec2::new(0.01, 0.0);
        let view = View::staged(area, foot, map(), map());
        assert!(near(view.on_table(area.center()), map().center()));
        assert!(view.scale > 3.9, "as large as one in the middle: {view:?}");
        let bare = view.beyond(map());
        assert!(bare.x > 0.1 && bare.z > 0.01, "{bare}");
        assert_eq!((bare.y, bare.w), (0.0, 0.0));
        // Where the map ends in the window, by that.
        assert!((view.on_table(map().min).x - map().min.x - bare.x).abs() < 1e-6);
        // Of a strip along the whole of an edge, what is about the piece.
        let strip = Rect::from_corners(map().min, Vec2::new(map().max.x, map().min.y + 0.08));
        let foot = strip.center() + Vec2::new(0.3, 0.0);
        let view = View::staged(strip, foot, map(), map());
        assert!(near(view.on_table(foot), map().center()), "{view:?}");
        assert!(view.scale > 4.0 && View::filled(strip, map(), map()).scale < 1.1);
        // The player's own map, or one on its way, is never bare.
        for view in [
            View::WHOLE,
            View::filled(area, map(), map()),
            View::WHOLE.towards(View::WHOLE.zoomed(3.0, map().min, map()), 0.4),
        ] {
            assert_eq!(view.beyond(map()), Vec4::ZERO);
        }
    }

    #[test]
    fn on_the_way_what_stays_stays() {
        let at = Vec2::new(0.2, 0.1);
        let to = View::WHOLE.zoomed(3.0, at, map());
        for part in [0.25, 0.5, 0.9] {
            let now = View::WHOLE.towards(to, part);
            assert!(near(now.on_table(at), at));
            assert!(covers(now));
        }
        assert!(View::WHOLE.towards(to, 1.0).is_near(to));
        assert!(!View::WHOLE.is_near(to));
    }
}
