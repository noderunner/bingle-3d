//! A double-click on an area of a map (a board that is a picture with areas, `areas.rs`) looks closer at it:
//! the camera is carried to it, the area in the middle of the room the panels leave and all of it seen,
//! from the angle the player looks from; or, with Ctrl held, the map is drawn larger in its board
//! (`map_zoom.rs`) until the area fills what is seen of it, and the camera stays where it is. The same again,
//! with the area already so, goes back: to the board as it is framed, or the map whole.
//!
//! What a double-click is, `drag.rs` says, which reads every press on the board ([`DoubleClicked`]): the
//! second click is none of the move's, and what the first one chose is taken back. A controller that has the
//! map asks for the same with one press (`gamepad.rs`), and one in a headset with its grip tapped twice
//! (`grip_taps.rs`). An area of several parts
//! (an ocean at both ends of a map) is looked at where it was clicked ([`part`]).
//!
//! The way there is the player's own hand on the camera: nothing takes it back to the board before they
//! have seen it (`Glide::asked`, `follow.rs`).
//!
//! [`part`], [`towards`] and [`seen`] have no systems in them.

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::areas;
use crate::board::Places;
use crate::camera::{Closest, Floor, Framed, Glide, OrbitCamera, Reach, Room, StartView};
use crate::free_camera::FreeCamera;
use crate::map_zoom::MapZoom;
use crate::vr_panels::InHeadset;

pub struct AreaViewPlugin;

impl Plugin for AreaViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DoubleClicked>().add_systems(
            Update,
            look_closer
                .after(crate::drag::Dragging)
                .before(crate::camera::Orbited),
        );
    }
}

/// The outline of each position's area on the map, by its id, on the board's root: one polygon or several,
/// where they lie with the map whole.
#[derive(Component, Debug, Clone, Default)]
pub struct Outlines(pub HashMap<String, Vec<Vec<Vec2>>>);

/// A double-click on a position of a map: which, and the place of the table it hit, where that is known;
/// and whether it is the map that is to come closer, not the camera.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct DoubleClicked {
    pub at: String,
    pub hit: Option<Vec3>,
    pub map: bool,
}

/// How much further off the camera is than just fits the area: what stands at its far side has its heads
/// in the picture, and some of what is round it is seen.
const AROUND: f32 = 1.3;
/// Between what the camera is to see and a panel or the window's edge, in logical pixels.
const MARGIN: f32 = 18.0;
/// How near what it looks at (metres) and how near its distance (a share of it) a camera is there already.
const THERE: (f32, f32) = (0.004, 0.03);

/// The part of an area that is at a place of the map, or the nearest to it; all of it where no place is said.
pub fn part(outline: &[Vec<Vec2>], at: Option<Vec2>) -> Option<Rect> {
    let bounds = |polygons: &[Vec<Vec2>]| {
        let mut points = polygons.iter().flatten();
        let first = Rect::from_center_size(*points.next()?, Vec2::ZERO);
        Some(points.fold(first, |r, p| r.union_point(*p)))
    };
    let Some(at) = at else {
        return bounds(outline);
    };
    let away = |polygon: &Vec<Vec2>| {
        let one = std::slice::from_ref(polygon);
        if areas::holds(one, at) {
            0.0
        } else {
            areas::room(one, at)
        }
    };
    let nearest = outline.iter().min_by(|a, b| away(a).total_cmp(&away(b)))?;
    bounds(std::slice::from_ref(nearest))
}

/// How far from the middle of the room the panels leave to its edges, in logical pixels, across and down.
fn half(window: Vec2, room: Room, floor: Floor) -> Vec2 {
    Vec2::new(
        room.half(window.x).unwrap_or(window.x / 2.0 - MARGIN),
        floor.half(window.y).unwrap_or(window.y / 2.0 - MARGIN),
    )
}

/// Half of what lies along the table's sides, as one who looks this way round it has it: across, and in depth.
fn turned(size: Vec2, yaw: f32) -> Vec2 {
    let (sin, cos) = (yaw.sin().abs(), yaw.cos().abs());
    Vec2::new(size.x * cos + size.y * sin, size.x * sin + size.y * cos)
}

/// Where a camera that is at `now` goes to look at a part of the table (at this height), all of it in the
/// room of `half` the window: round the table and over it as it is.
pub fn towards(
    now: OrbitCamera,
    (part, height): (Rect, f32),
    (window, half): (Vec2, Vec2),
    (closest, reach): (f32, f32),
) -> OrbitCamera {
    let fov = PerspectiveProjection::default().fov;
    let wide = turned(part.half_size(), now.yaw);
    let across = OrbitCamera::radius_to_fit((wide.x, wide.y), now.pitch, fov, window.y, half.x);
    let down = OrbitCamera::radius_to_fit_depth((wide.y, wide.y), now.pitch, fov, window.y, half.y);
    let furthest = reach.clamp(closest, OrbitCamera::MAX_RADIUS);
    OrbitCamera {
        focus: Vec3::new(part.center().x, height, part.center().y),
        radius: (across.max(down) * AROUND).clamp(closest, furthest),
        ..now
    }
}

/// What of the table a camera sees in the room of `half` the window: about what it looks at, as deep as wide
/// as it is seen from its angle.
pub fn seen(now: OrbitCamera, (window, half): (Vec2, Vec2)) -> Rect {
    let fov = PerspectiveProjection::default().fov;
    let each = (fov / 2.0).tan() * now.radius / (window.y / 2.0).max(1.0);
    let wide = Vec2::new(half.x * each, half.y * each / now.pitch.sin().max(0.1));
    Rect::from_center_half_size(now.focus.xz(), turned(wide, now.yaw))
}

/// What says where a camera goes: the window, and what the panels and the place leave it.
#[derive(SystemParam)]
pub struct Around<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    room: Option<Res<'w, Room>>,
    floor: Option<Res<'w, Floor>>,
    closest: Option<Res<'w, Closest>>,
    reach: Option<Res<'w, Reach>>,
    start: Option<Res<'w, StartView>>,
    framed: Option<Res<'w, Framed>>,
    headset: Option<Res<'w, InHeadset>>,
}

impl Around<'_, '_> {
    /// Where a camera frames the board, if there is one.
    pub fn home(&self) -> Option<OrbitCamera> {
        let room = self.room.as_deref().copied().unwrap_or_default();
        let floor = self.floor.as_deref().copied().unwrap_or_default();
        let start = self.start.as_deref().copied().unwrap_or_default();
        let window = self.windows.single().ok().map(Window::size);
        self.framed.as_ref()?.framing(&start, (room, floor), window)
    }

    /// What of the table one there sees in the room the panels leave ([`seen`]).
    pub fn sees(&self, from: OrbitCamera) -> Option<Rect> {
        let room = self.room.as_deref().copied().unwrap_or_default();
        let floor = self.floor.as_deref().copied().unwrap_or_default();
        let window = self.windows.single().ok()?.size();
        Some(seen(from, (window, half(window, room, floor))))
    }
}

fn look_closer(
    mut clicks: MessageReader<DoubleClicked>,
    maps: Query<&Outlines>,
    (places, around): (Places, Around),
    (zoom, glide): (Option<ResMut<MapZoom>>, Option<ResMut<Glide>>),
    free: Option<ResMut<FreeCamera>>,
    cameras: Query<&OrbitCamera>,
) {
    let Some(click) = clicks.read().last() else {
        return;
    };
    let Ok(outlines) = maps.single() else {
        return;
    };
    // Where they are on the map as it lies whole.
    let hit = click.hit.map(|hit| match &zoom {
        Some(zoom) => zoom.to_map(hit).xz(),
        None => hit.xz(),
    });
    // One that is a globe over the map is no part of it (`globe.rs`): the round of it under its top.
    let globe = (zoom.as_ref().and_then(|z| z.globe())).filter(|g| g.hung.cell == click.at);
    let round = globe.map(|g| {
        let half = Vec2::splat(g.hung.radius);
        Rect::from_center_half_size(g.hung.flat.xz(), half)
    });
    let is_globe = round.is_some();
    let (Some(area), Some((middle, _))) = (
        round.or_else(|| outlines.0.get(&click.at).and_then(|o| part(o, hit))),
        places.position(&click.at),
    ) else {
        return;
    };
    if click.map && is_globe {
        return;
    }
    if click.map && around.headset.as_ref().is_some_and(|h| h.0) {
        // Whoever wears one sees the board from where they are, and no camera of the window's says what of it.
        if let Some(mut zoom) = zoom {
            zoom.zoom_to_part(area, None);
        }
        return;
    }
    let (Ok(window), Some(camera), Some(mut glide)) =
        (around.windows.single(), cameras.iter().next(), glide)
    else {
        return;
    };
    let room = around.room.as_deref().copied().unwrap_or_default();
    let floor = around.floor.as_deref().copied().unwrap_or_default();
    let window = window.size();
    let half = half(window, room, floor);
    let flies = free.as_ref().is_some_and(|f| f.flies());
    // Where it is, or is on its way to.
    let now = glide.to.unwrap_or(*camera);

    if click.map {
        if let Some(mut zoom) = zoom {
            // The free camera sees the board from anywhere: the area fills the window it is in.
            zoom.zoom_to_part(area, (!flies).then(|| seen(now, (window, half))));
        }
        return;
    }

    let on_table = |p: Vec2| {
        let p = Vec3::new(p.x, middle.y, p.y);
        zoom.as_ref().map_or(p, |z| z.on_table(p))
    };
    let (low, high) = (on_table(area.min), on_table(area.max));
    let mut there = Rect::from_corners(low.xz(), high.xz());
    // Of an area of a map drawn larger, what is in its window.
    if let Some((map, _)) = zoom.as_ref().and_then(|z| z.window())
        && !is_globe
        && !there.intersect(map).is_empty()
    {
        there = there.intersect(map);
    }
    let closest = around.closest.as_deref().copied().unwrap_or_default().0;
    let reach = around.reach.as_deref().copied().unwrap_or_default().0;
    let to = towards(now, (there, low.y), (window, half), (closest, reach));
    let is_there = !flies
        && now.focus.distance(to.focus) < THERE.0
        && (now.radius - to.radius).abs() < THERE.1 * to.radius;
    let start = around.start.as_deref().copied().unwrap_or_default();
    let whole =
        (around.framed.as_ref()).and_then(|f| f.framing(&start, (room, floor), Some(window)));
    match whole {
        Some(whole) if is_there => glide.home(whole),
        _ => glide.to(to),
    }
    glide.asked = true;
    if let Some(mut free) = free.filter(|f| f.flies()) {
        free.land();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

    fn square(x: f32, z: f32, half: f32) -> Vec<Vec2> {
        let r = Rect::from_center_half_size(Vec2::new(x, z), Vec2::splat(half));
        vec![
            r.min,
            Vec2::new(r.max.x, r.min.y),
            r.max,
            Vec2::new(r.min.x, r.max.y),
        ]
    }

    fn room() -> (Vec2, Vec2) {
        (WINDOW, half(WINDOW, Room::default(), Floor::default()))
    }

    #[test]
    fn an_area_of_two_parts_is_looked_at_where_it_was_clicked() {
        let ends = [square(-0.4, 0.0, 0.05), square(0.4, 0.1, 0.02)];
        let left = part(&ends, Some(Vec2::new(-0.38, 0.01))).unwrap();
        assert!(left.center().distance(Vec2::new(-0.4, 0.0)) < 1e-6);
        // On a piece that stands there, seen over the area's edge.
        let right = part(&ends, Some(Vec2::new(0.41, 0.06))).unwrap();
        assert!(right.center().distance(Vec2::new(0.4, 0.1)) < 1e-6);
        let both = part(&ends, None).unwrap();
        assert!((both.width() - 0.87).abs() < 1e-5);
        assert!(part(&[], Some(Vec2::ZERO)).is_none());
    }

    #[test]
    fn the_camera_comes_to_an_area_from_its_own_angle_and_sees_all_of_it() {
        let area = Rect::from_center_half_size(Vec2::new(0.2, -0.1), Vec2::new(0.08, 0.04));
        for yaw in [0.0, 0.7, 2.5] {
            let now = OrbitCamera {
                yaw,
                ..OrbitCamera::default()
            };
            let to = towards(now, (area, 0.02), room(), (0.05, 3.0));
            assert_eq!((to.yaw, to.pitch), (now.yaw, now.pitch));
            assert_eq!(to.focus, Vec3::new(0.2, 0.02, -0.1));
            assert!(to.radius < now.radius, "closer");
            let sees = seen(to, room());
            assert!(
                sees.contains(area.min) && sees.contains(area.max),
                "{sees:?}"
            );
        }
        // No nearer than it may be, nor further.
        let tiny = Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(0.001));
        let to = towards(OrbitCamera::default(), (tiny, 0.0), room(), (0.05, 3.0));
        assert_eq!(to.radius, 0.05);
        let huge = Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(9.0));
        let to = towards(OrbitCamera::default(), (huge, 0.0), room(), (0.05, 1.5));
        assert_eq!(to.radius, 1.5);
    }

    #[test]
    fn between_panels_the_camera_stays_further_off() {
        let area = Rect::from_center_half_size(Vec2::ZERO, Vec2::new(0.2, 0.02));
        let narrow = Room {
            left: 300.0,
            right: 300.0,
        };
        let now = OrbitCamera::default();
        let open = towards(now, (area, 0.0), room(), (0.05, 3.0));
        let half = half(WINDOW, narrow, Floor::default());
        let shut = towards(now, (area, 0.0), (WINDOW, half), (0.05, 3.0));
        assert!(shut.radius > open.radius);
    }
}
