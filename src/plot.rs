//! The ground a scene may change: the area its piece awakens in (`sea::Rising`), and nothing of the
//! board beside it; and of an area that goes on past the window a map drawn larger is seen in, only what is in
//! that ([`Plots::ground`]).
//!
//! A scene is watched from anywhere: from across the room, from straight above, and by a player in a
//! headset who leans over the table and looks round the back of it. So **what lies on the board ends at
//! the area's outline**, as the map itself does there, and **what stands up in the air may go past it
//! only where it is over everything that stands beside it** ([`Plot::clear`]), so that it never goes
//! through another piece. There is nothing round the board: what is to be seen behind the piece is in
//! the air about it (`air.rs`).
//!
//! The shaders are told of it by a picture of how far inside the area each place is
//! (`ice::field_over`), where that lies (`lies`), and how deep in the area any place is, how far off its
//! farthest corner is and how high the air over it is clear (`keeps`); each has an `inside_area` that
//! reads them.
//!
//! Nothing here but [`Plots`] has Bevy systems in it.

use bevy::camera::primitives::Aabb;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::areas;
use crate::board::{BadgeAt, PieceAt};
use crate::highlight::{Outline, Trace};
use crate::ice::{Field, field_image, field_over};
use crate::landmarks::Landmark;
use crate::map_zoom::Zooms;
use crate::play::Spot;
use crate::sea::{Element, Rising};

/// How far over what stands beside the area the air is clear, and how high it is over a board with
/// nothing on it (over the border round it, too), in metres.
const OVER: f32 = 0.004;
const LEAST: f32 = 0.024;
/// How far from the piece's foot what stands is counted, in metres.
const BESIDE: f32 = 0.22;

/// What the areas of a board are drawn with, as [`ground`] reads them.
type Ground = (
    &'static Spot,
    &'static Outline,
    &'static Transform,
    &'static ChildOf,
);

/// How something stands on a board, and on which position.
type Stands = (
    &'static Transform,
    &'static ChildOf,
    &'static Aabb,
    Option<&'static PieceAt>,
    Option<&'static BadgeAt>,
    Option<&'static Landmark>,
);

/// What stands on the board.
type Standing = Or<(With<PieceAt>, With<BadgeAt>, With<Landmark>)>;

/// What finds the ground of a scene that begins, as one system parameter.
#[derive(SystemParam)]
pub struct Plots<'w, 's> {
    areas: Query<'w, 's, Ground>,
    standing: Query<'w, 's, Stands, Standing>,
    maps: Query<'w, 's, &'static Zooms>,
    images: Option<ResMut<'w, Assets<Image>>>,
}

impl Plots<'_, '_> {
    /// The ground of this scene, on the board `on`, its foot there: as large as the map is while it plays.
    pub fn of(&mut self, rising: &Rising, foot: Vec3, on: Entity) -> Plot {
        let by = rising.view.scale;
        let polygons = self.ground(rising, foot.xz(), on);
        // In the board's own metres: its map may be drawn larger just now (`map_zoom.rs`).
        // Nothing else is in its own area while a piece awakens there (`clearing.rs`).
        let clears = !matches!(
            rising.element,
            Element::Breach(..) | Element::Scourge(..) | Element::Depths(..)
        );
        let tops = self
            .standing
            .iter()
            .filter_map(|(at, of, size, piece, badge, landmark)| {
                let cell = piece
                    .map(|p| &p.cell)
                    .or(badge.map(|b| &b.cell))
                    .or(landmark.map(|l| &l.cell));
                let beside = of.0 == on
                    && (at.translation - foot).xz().length() * by < BESIDE
                    && !(clears && cell == Some(&rising.cell));
                beside.then(|| (top(&(*at).into(), size) - foot.y) * by)
            });
        let clear = tops.fold(LEAST - OVER, f32::max) + OVER;
        let corners: Vec<&[Vec2]> = polygons.iter().map(Vec::as_slice).collect();
        let field = field_over(&corners);
        let farthest = corners
            .iter()
            .flat_map(|p| p.iter())
            .map(|p| p.length())
            .fold(0.0, f32::max);
        let inside = self.picture(&field);
        Plot {
            lies: lies(&field),
            keeps: Vec4::new(field.deepest, farthest, clear, 0.0),
            inside,
            polygons,
        }
    }

    /// The picture of how far inside it each place of this is.
    pub fn picture(&mut self, field: &Field) -> Handle<Image> {
        let images = self.images.as_mut();
        images
            .map(|images| images.add(field_image(field)))
            .unwrap_or_default()
    }

    /// The polygons (x, z from `middle`, where the piece stands) of the area it rises in, on the board
    /// `on`, as large as the map is while it plays, and only what of it the map's window shows then; a round
    /// patch where the board draws none.
    pub fn ground(&self, rising: &Rising, middle: Vec2, on: Entity) -> Vec<Vec<Vec2>> {
        let view = rising.view;
        // The window the map is seen in, from the piece's foot.
        let window = (self.maps.get(on).ok())
            .filter(|_| !view.is_whole())
            .map(|m| {
                let foot = view.on_table(middle);
                Rect::from_corners(m.map.min - foot, m.map.max - foot)
            });
        let polygons: Vec<Vec<Vec2>> = self
            .areas
            .iter()
            .filter(|(spot, outline, _, of)| {
                spot.0 == rising.cell && outline.trace == Trace::Area && of.0 == on
            })
            .map(|(_, outline, at, _)| {
                let from = at.translation.xz() - middle;
                let all: Vec<Vec2> = (outline.corners.iter())
                    .map(|p| (*p + from) * view.scale)
                    .collect();
                match window {
                    Some(window) => areas::within(&all, window),
                    None => all,
                }
            })
            .filter(|p| !p.is_empty())
            .collect();
        if polygons.is_empty() {
            vec![crate::portal::round(rising.reach * 2.2)]
        } else {
            polygons
        }
    }
}

/// How high the top of something so large stands.
pub(crate) fn top(at: &GlobalTransform, size: &Aabb) -> f32 {
    let to = at.affine();
    let half = to.matrix3.row(1).abs().dot(size.half_extents);
    to.transform_point3a(size.center).y + half
}

/// Where the first corner (x, z) of an area's distances is, and how far they reach either way.
fn lies(field: &Field) -> Vec4 {
    let span = Vec2::new(field.size[0] as f32, field.size[1] as f32) * field.texel;
    Vec4::new(field.origin.x, field.origin.y, span.x, span.y)
}

/// The ground of a scene.
#[derive(Debug, Clone, Default)]
pub struct Plot {
    /// The area's polygons (x, z from the piece's foot).
    pub polygons: Vec<Vec<Vec2>>,
    /// The picture of how far inside it each place is, against the deepest.
    pub inside: Handle<Image>,
    /// Where the first corner (x, z) of that lies from the foot, and how far it reaches either way.
    pub lies: Vec4,
    /// How deep in the area any place of it is, how far from the foot its farthest corner is, and how
    /// high over the foot the air is clear, in metres.
    pub keeps: Vec4,
}

impl Plot {
    /// The middle (x, z) of a sheet over all of it, and half its size.
    pub fn sheet(&self) -> (Vec2, Vec2) {
        let half = self.lies.zw() / 2.0;
        (self.lies.xy() + half, half)
    }

    /// How high over the foot the air is over all that stands beside the area.
    pub fn clear(&self) -> f32 {
        self.keeps.z
    }

    /// How far from the foot the area ends that way (1 long).
    pub fn ends(&self, way: Vec2) -> f32 {
        let nearest = self
            .polygons
            .iter()
            .flat_map(|p| (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()])))
            .filter_map(|(a, b)| {
                let along = b - a;
                let turn = way.perp_dot(along);
                if turn.abs() < 1e-9 {
                    return None;
                }
                let far = a.perp_dot(along) / turn;
                let on = a.perp_dot(way) / turn;
                (far > 0.0 && (0.0..=1.0).contains(&on)).then_some(far)
            })
            .fold(f32::MAX, f32::min);
        if nearest == f32::MAX { 0.0 } else { nearest }
    }

    /// How far inside the area a place is: less than nought outside it.
    pub fn depth(&self, at: Vec2) -> f32 {
        let away = areas::room(&self.polygons, at);
        if areas::holds(&self.polygons, at) {
            away
        } else {
            -away
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An L about the foot, 80 mm along and 60 mm deep, whose notch is ahead of it to the right.
    pub fn hook() -> Plot {
        let on = [(-3, -2), (5, -2), (5, 1), (1, 1), (1, 4), (-3, 4)];
        Plot {
            polygons: vec![on.map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.01).into()],
            ..default()
        }
    }

    /// On a stage, an area longer than the window ends where that does: no sea over the slab's stone.
    #[test]
    fn a_scenes_ground_ends_where_the_maps_window_does() {
        use crate::map_zoom::View;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let map = Rect::from_center_size(Vec2::ZERO, Vec2::new(0.8, 0.4));
        let board = world.spawn(Zooms { map, ..default() }).id();
        // A strip along the whole of the far side, about its own middle.
        let strip = Rect::from_center_size(Vec2::ZERO, Vec2::new(0.8, 0.08));
        let corners = vec![
            strip.min,
            Vec2::new(strip.max.x, strip.min.y),
            strip.max,
            Vec2::new(strip.min.x, strip.max.y),
        ];
        world.spawn((
            Spot("strait".into()),
            Outline::area(corners, 0.0),
            Transform::from_xyz(0.0, 0.0, -0.16),
            ChildOf(board),
        ));
        let foot = Vec2::new(0.1, -0.16);
        let ground = |world: &mut World, view: View| {
            let sea = Element::Sea(Default::default());
            let mut rising = Rising::new("strait".into(), 0.02, 0.05, sea, 1);
            rising.view = view;
            let polygons = world
                .run_system_once(move |plots: Plots| plots.ground(&rising, foot, board))
                .unwrap();
            let on_table = |p: &Vec2| *p + view.on_table(foot);
            polygons[0].iter().map(on_table).collect::<Vec<_>>()
        };
        let whole = ground(&mut world, View::WHOLE);
        assert!((areas::area(&whole) - 0.8 * 0.08).abs() < 1e-5);
        let area = Rect::from_center_size(Vec2::new(0.0, -0.16), strip.size());
        let view = View::staged(area, foot, map, map);
        let seen = ground(&mut world, view);
        assert!(view.scale > 3.0);
        assert!(
            seen.iter().all(|p| map.inflate(1e-5).contains(*p)),
            "{seen:?}"
        );
        assert!((areas::area(&seen) - 0.8 * 0.08 * view.scale).abs() < 1e-3);
    }

    #[test]
    fn it_ends_at_the_first_side_met_on_the_way() {
        let plot = hook();
        for (way, far) in [
            (Vec2::X, 0.05),
            (Vec2::NEG_X, 0.03),
            (Vec2::Y, 0.04),
            (Vec2::NEG_Y, 0.02),
            // Through the notch, and into the area no more.
            (
                Vec2::new(1.0, 0.8).normalize(),
                0.01 * (1.0 + 1.25 * 1.25f32).sqrt(),
            ),
        ] {
            assert!((plot.ends(way) - far).abs() < 1e-5, "{way} {far}");
        }
    }

    #[test]
    fn how_deep_a_place_is_is_how_far_the_nearest_side_is() {
        let plot = hook();
        assert!((plot.depth(Vec2::ZERO) - 0.01 * 2f32.sqrt()).abs() < 1e-6);
        assert!((plot.depth(Vec2::new(0.04, 0.0)) - 0.01).abs() < 1e-6);
        assert!((plot.depth(Vec2::new(0.03, 0.03)) + 0.02).abs() < 1e-6);
        assert_eq!(Plot::default().ends(Vec2::X), 0.0, "of no ground");
    }

    #[test]
    fn the_shaders_are_told_where_the_area_lies_and_how_deep_it_is() {
        let l = [(-0.02, -0.01), (0.05, -0.01), (0.05, 0.03), (-0.02, 0.03)];
        let l = l.map(|(x, z)| Vec2::new(x, z));
        let field = field_over(&[&l]);
        let lies = lies(&field);
        // All of the area, and no more than a little besides.
        let (first, span) = (lies.xy(), lies.zw());
        assert!(first.cmple(l[0]).all() && (first + span).cmpge(l[2]).all());
        assert!(
            (span - Vec2::new(0.07, 0.04)).max_element() < 0.002,
            "{span}"
        );
        let plot = Plot { lies, ..default() };
        let (middle, half) = plot.sheet();
        assert!(middle.distance(Vec2::new(0.015, 0.01)) < 0.001);
        assert!((half - span / 2.0).length() < 1e-6);
    }

    #[test]
    fn how_high_a_piece_stands_is_the_top_of_it_as_it_is_turned_and_sized() {
        let size = Aabb {
            center: Vec3::new(0.0, 0.02, 0.0).into(),
            half_extents: Vec3::new(0.01, 0.02, 0.005).into(),
        };
        let at = |t: Transform| top(&GlobalTransform::from(t), &size);
        assert!((at(Transform::from_xyz(0.0, 0.1, 0.0)) - 0.14).abs() < 1e-6);
        let grown = Transform::from_xyz(0.0, 0.1, 0.0).with_scale(Vec3::splat(2.0));
        assert!((at(grown) - 0.18).abs() < 1e-6);
        // On its side.
        let lies = Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2));
        assert!((at(lies) - 0.01).abs() < 1e-6);
    }
}
