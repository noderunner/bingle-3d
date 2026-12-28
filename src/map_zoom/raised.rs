//! How high the ground is where a map has areas that stand higher than it lies (`relief.rs`), and what
//! that makes of whatever stands on it while the map is drawn larger: **an area is as high on the table as
//! ever**, however large the map is drawn, so none ever stands over the slab's lip. What stands on it is as
//! much larger as the map is, from the ground up. Arithmetic, with no systems and no game in it.

use std::sync::Arc;

use bevy::prelude::*;

use crate::areas;

/// How far past its outline a piece may stand and still be on its area, in metres: the last of a crowd.
const NEAR: f32 = 0.02;

/// An area that stands higher than the map lies.
#[derive(Debug, Clone, PartialEq)]
struct Area {
    id: String,
    outline: Vec<Vec<Vec2>>,
    bounds: Rect,
    high: f32,
}

/// The areas of a map that stand higher than it lies, in its own metres.
#[derive(Debug, Clone, Default)]
pub struct Raised(Arc<Vec<Area>>);

impl Raised {
    /// Of these areas (each by its position, with its outline and how high it is) those that have a height.
    pub fn new(areas: impl IntoIterator<Item = (String, Vec<Vec<Vec2>>, f32)>) -> Self {
        let raised = areas.into_iter().filter_map(|(id, outline, high)| {
            let mut corners = outline.iter().flatten();
            let first = Rect::from_center_size(*corners.next()?, Vec2::ZERO);
            let bounds = corners.fold(first, |r, p| r.union_point(*p));
            (high > 0.0).then_some(Area {
                id,
                outline,
                bounds,
                high,
            })
        });
        Raised(Arc::new(raised.collect()))
    }

    /// How high the ground is at a place of the map: the highest there, where one area lies over another.
    pub fn at(&self, place: Vec2) -> f32 {
        self.0
            .iter()
            .filter(|a| a.bounds.contains(place) && areas::holds(&a.outline, place))
            .map(|a| a.high)
            .fold(0.0, f32::max)
    }

    /// How high it is under something laid down so far across, each way from its middle: the highest there is
    /// under any of it, so that nothing of the ground stands up through it.
    pub fn beneath(&self, middle: Vec2, half: f32) -> f32 {
        let steps = [-1.0, -0.5, 0.0, 0.5, 1.0];
        steps
            .iter()
            .flat_map(|x| steps.map(|z| Vec2::new(*x, z)))
            .map(|step| self.at(middle + step * half))
            .fold(0.0, f32::max)
    }

    /// How high it is under what stands at this position, and is just now at this place of the map: its
    /// own area's height at it, the ground's on the way there.
    pub fn under(&self, position: &str, place: Vec2) -> f32 {
        let own = self.0.iter().find(|a| {
            a.id == position
                && a.bounds.inflate(NEAR).contains(place)
                && (areas::holds(&a.outline, place) || areas::room(&a.outline, place) < NEAR)
        });
        own.map_or_else(|| self.at(place), |a| a.high)
    }

    /// How high it is under what is carried straight from one place of the map to another: a share of the way
    /// from the one's height to the other's.
    pub fn between(&self, from: Vec2, to: Vec2, place: Vec2) -> f32 {
        let way = to - from;
        let part = (place - from).dot(way) / way.length_squared().max(1e-9);
        self.at(from).lerp(self.at(to), part.clamp(0.0, 1.0))
    }
}

/// How much lower, in the map's own metres, what stands on ground so high is drawn on a map `scale` times its
/// own size.
pub fn lower(high: f32, scale: f32) -> f32 {
    high * (1.0 - 1.0 / scale)
}

/// A node of the ground as it lies on a map drawn `scale` times its own size over the plane `ground`: no
/// higher on the table than on the whole map, and as thin. One turned otherwise than by quarters of a turn
/// only comes down.
pub fn flat(own: Transform, ground: f32, scale: f32) -> Transform {
    let down = Mat3::from_diagonal(Vec3::new(1.0, 1.0 / scale, 1.0));
    let turn = Mat3::from_quat(own.rotation);
    let along = turn.transpose() * down * turn;
    let each = Vec3::new(along.x_axis.x, along.y_axis.y, along.z_axis.z);
    let aside = (along - Mat3::from_diagonal(each)).to_cols_array();
    let mut out = own;
    out.translation.y = ground + (own.translation.y - ground) / scale;
    if aside.iter().all(|a| a.abs() < 1e-4) {
        out.scale *= each;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, half: f32) -> Vec<Vec<Vec2>> {
        let r = Rect::from_center_half_size(Vec2::new(x, 0.0), Vec2::splat(half));
        vec![vec![
            r.min,
            Vec2::new(r.max.x, r.min.y),
            r.max,
            Vec2::new(r.min.x, r.max.y),
        ]]
    }

    fn raised() -> Raised {
        Raised::new([
            ("hill".into(), square(-0.1, 0.05), 0.012),
            ("isle".into(), square(0.0, 0.05), 0.003),
            ("sea".into(), square(0.1, 0.05), 0.0),
            // Lies over a corner of the hill.
            ("moon".into(), square(-0.14, 0.01), 0.015),
        ])
    }

    #[test]
    fn the_ground_is_as_high_as_the_area_there() {
        let raised = raised();
        for (x, high) in [(-0.1, 0.012), (0.0, 0.003), (0.1, 0.0), (-0.14, 0.015)] {
            assert_eq!(raised.at(Vec2::new(x, 0.0)), high, "{x}");
        }
        assert_eq!(raised.at(Vec2::new(0.0, 0.3)), 0.0, "off the map");
        assert_eq!(Raised::default().at(Vec2::ZERO), 0.0);
    }

    #[test]
    fn what_is_laid_across_an_edge_lies_on_the_higher_side() {
        let raised = raised();
        let at = |x: f32| raised.beneath(Vec2::new(x, 0.0), 0.01);
        assert_eq!(at(0.0), 0.003);
        assert_eq!(
            at(-0.045),
            0.012,
            "its middle on the isle, its side on the hill"
        );
        assert_eq!(at(0.062), 0.0);
        assert_eq!(at(0.055), 0.003);
    }

    #[test]
    fn what_stands_a_little_over_its_areas_edge_is_on_it_and_what_comes_from_afar_is_not() {
        let raised = raised();
        let edge = Vec2::new(-0.045, 0.0);
        assert_eq!(raised.at(edge), 0.003);
        assert_eq!(raised.under("hill", edge), 0.012);
        assert_eq!(raised.under("hill", Vec2::new(0.02, 0.0)), 0.003);
        assert_eq!(raised.under("sea", Vec2::new(0.1, 0.0)), 0.0);
        // Carried there, it comes down with the way.
        let (from, to) = (Vec2::new(-0.1, 0.0), Vec2::new(0.1, 0.0));
        assert_eq!(raised.between(from, to, from), 0.012);
        assert!((raised.between(from, to, Vec2::ZERO) - 0.006).abs() < 1e-6);
        assert_eq!(raised.between(from, to, to), 0.0);
    }

    #[test]
    fn a_sheet_of_the_ground_is_no_higher_on_the_table_however_it_was_laid_down() {
        const GROUND: f32 = 0.02;
        let turns = [
            Quat::IDENTITY,
            Quat::from_rotation_y(0.7),
            Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        ];
        for rotation in turns {
            let own = Transform::from_xyz(0.1, GROUND + 0.012, 0.0).with_rotation(rotation);
            let scale = 4.0;
            let root = Transform {
                translation: Vec3::Y * GROUND * (1.0 - scale),
                scale: Vec3::splat(scale),
                ..default()
            };
            let was = own.compute_affine();
            let now = root.compute_affine() * flat(own, GROUND, scale).compute_affine();
            for p in [Vec3::ZERO, Vec3::X * 0.01, Vec3::Y * 0.01, Vec3::Z * 0.01] {
                let (was, now) = (was.transform_point3(p), now.transform_point3(p));
                assert!((was.y - now.y).abs() < 1e-6, "{rotation} {p}: {was} {now}");
                assert!((was.xz() * scale).distance(now.xz()) < 1e-6);
            }
        }
    }
}
