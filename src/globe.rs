//! An area of a picture board as a globe that hangs over the board, for a game whose look has one
//! (`[board.areas.globe]`, format 95; plan, decision 49) and a player who asks for it (*Game Options*, by the
//! name the look gives it; `other_layout.rs` keeps that). What stands in the area stands all round the ball,
//! each piece upright on the ground under it, and the ball is turned with the pointer: pressed and dragged,
//! with the mouse or a headset's beam. A click on it, or on what stands there, is a click on its position, as
//! ever.
//!
//! **To all that lays, carries and lights pieces the area is flat**: a round place in the air, touching the
//! ball at its highest point (`AreasLook::hang` says so in the look; `board::Kit::raised` has it that high).
//! What is drawn close to that place is drawn wrapped round the ball ([`Hung::wraps`]: as far from the ball's
//! top along the ground as it is from the middle of the flat place, and as high over it), and what comes there
//! from the board or goes back to it passes over from the one to the other on its way. It is put so just before
//! the transforms go down the tree ([`wrap`]) and taken off again before anything reads them ([`unwrap`]), as a
//! figure on a zoomed map is. **A place in the world is taken to the board, and back, by `map_zoom::MapZoom`**,
//! which knows the globe: the pointer's hits, where a hand lets go of a figure, where the camera goes.
//!
//! The ball is beside the map (`map_zoom::Beside`): it hangs where it hangs, however the map is zoomed.
//!
//! [`Hung`], [`places`] and [`met`] have no Bevy systems in them.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::picking::backend::ray::RayMap;
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;

use crate::battle::Thrown;
use crate::board::{BadgeAt, BoardRoot, PieceAt};
use crate::camera::OrbitCamera;
use crate::drag::{Drag, Dragging};
use crate::escape_menu::{self, EscapeMenu};
use crate::map_zoom::{self, Beside, Fitted, GoesWith, Ground, MapDrawn, MapZoom};
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::ray_pointer::RayPointer;
use crate::sea::Rising;

pub struct GlobePlugin;

impl Plugin for GlobePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hold>()
            .add_message::<PointerInput>()
            .add_observer(on_press)
            .add_systems(
                First,
                unwrap.after(crate::grasp::unhold).before(map_zoom::unfit),
            )
            .add_systems(Update, turn.before(Dragging))
            .add_systems(
                PostUpdate,
                (wrap.in_set(MapDrawn).after(map_zoom::fit), shade).chain(),
            );
    }
}

/// How far a piece's flat foot is let into the ball, in metres: it would stand on the middle of it alone.
const LET_IN: f32 = 0.0012;
/// How far from the flat place, in metres, something is drawn where it is, and not round the ball any more:
/// less than there is between that and all that stands on the board.
const COMES_OVER: f32 = 0.25;
/// How high over the flat place something is on the ball as much as on it: a piece held over the ground there.
const HELD_OVER: f32 = 0.12;
/// How far round the ball, from its top, anything may stand: all but the very bottom, which is every way at
/// once.
const FARTHEST: f32 = PI * 0.96;
/// How far off the ground a place in the world is still on the ball, in metres: the top of what stands there,
/// and a figure in a hand that comes to put it there.
const REACHES: f32 = 0.08;
/// How much of the ball pieces are spread over at the least, how much more is tried at a time until they are
/// clear of one another, and the most.
const SPREAD: (f32, f32, f32) = (0.34, 0.03, 0.97);
/// How much more than the two need there is from one to the next.
const APART: f32 = 1.1;
/// The golden angle, which leaves no two of them behind one another.
const GOLDEN: f32 = TAU * 0.381_966;

/// How far, in radians, the ball is dragged before it is a turn and no click.
const TURNS_FROM: f32 = 0.06;
/// How quickly the ball takes on the pace it is dragged at, and loses it once let go: the share gone in a
/// second is 1 less e to the minus this; and the pace, in radians a second, under which it stands.
const TAKES_ON: f32 = 18.0;
const SLOWS: f32 = 1.7;
const STANDS: f32 = 0.02;
/// How quickly it comes to stand upright for what is to be looked at there.
const RIGHTS: f32 = 5.0;

/// Where what awakens on it is seen from: how high over its foot is looked at and from how far off, against
/// the ball's radius, and at most how steeply down.
const SEEN_OVER: f32 = 0.5;
const SEEN_FROM: f32 = 6.0;
const SEEN_AT: f32 = 0.45;

/// The globe of a board, in the board's metres as it lies whole.
#[derive(Debug, Clone, PartialEq)]
pub struct Hung {
    /// The position it is.
    pub cell: String,
    /// Where its middle is, and how far from there its pieces stand.
    pub middle: Vec3,
    pub radius: f32,
}

/// The ball itself, which is turned.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Ball;

impl Hung {
    /// The middle of the flat place its pieces are laid in: the ball's highest point.
    pub fn top(&self) -> Vec3 {
        self.middle + Vec3::Y * self.radius
    }

    /// Where what awakens at `foot`, at the top of the ball, is seen from by a camera that was at `home`: from
    /// near by, on the same side, and low enough that it stands against what is behind it.
    pub fn seen_from(&self, foot: Vec3, home: OrbitCamera) -> OrbitCamera {
        OrbitCamera {
            focus: foot + Vec3::Y * self.radius * SEEN_OVER,
            radius: (self.radius * SEEN_FROM).max(OrbitCamera::MIN_RADIUS),
            pitch: home.pitch.min(SEEN_AT),
            ..home
        }
    }

    /// How much something at this place of the board is on the ball: wholly over the flat place, not at all
    /// on the board.
    pub fn holds(&self, at: Vec3) -> f32 {
        let off = at - self.top();
        let beside = (off.xz().length() - PI * self.radius).max(0.0);
        let over = (off.y - HELD_OVER).max(-off.y - HELD_OVER).max(0.0);
        let near = 1.0 - (beside.hypot(over) / COMES_OVER).min(1.0);
        near * near * (3.0 - 2.0 * near)
    }

    /// Something laid flat so, as it is on the ball turned so.
    pub fn wraps(&self, flat: Transform, turned: Quat) -> Transform {
        let off = flat.translation - self.top();
        let round = (off.xz().length() / self.radius).min(FARTHEST);
        let way = off.xz().normalize_or(Vec2::X);
        // The axis it is tilted about lies in the ground, a quarter turn from the way it goes.
        let tilt = Quat::from_axis_angle(Vec3::new(way.y, 0.0, -way.x), round);
        let turn = turned * tilt;
        Transform {
            translation: self.middle + turn * Vec3::Y * (self.radius + off.y),
            rotation: turn * flat.rotation,
            scale: flat.scale,
        }
    }

    /// Where a place on the ball, or a little over it, is on the flat one; none for one farther off.
    pub fn flat(&self, at: Vec3, turned: Quat) -> Option<Vec3> {
        let off = turned.inverse() * (at - self.middle);
        let high = off.length();
        if high > self.radius + REACHES || high < 1e-5 {
            return None;
        }
        let round = (off.y / high).clamp(-1.0, 1.0).acos().min(FARTHEST);
        let way = off.xz().normalize_or(Vec2::X) * round * self.radius;
        Some(self.top() + Vec3::new(way.x, high - self.radius, way.y))
    }

    /// How high over the ball's ground a place in the world is, if it is near enough to it to be put down
    /// there.
    pub fn over(&self, at: Vec3) -> Option<f32> {
        let high = at.distance(self.middle) - self.radius;
        (high < REACHES).then_some(high)
    }
}

/// Where pieces of these reaches stand on a ball of this radius, from the middle of its flat place: the first
/// at its top, the others about that, over the more of it the more room they need.
pub fn places(reaches: &[f32], radius: f32) -> Vec<Vec2> {
    let count = reaches.len();
    let spread = |share: f32| -> Vec<Vec2> {
        (0..count)
            .map(|i| {
                // Of the ball's ground, as much lies between two heights wherever they are.
                let down = 2.0 * share * i as f32 / count as f32;
                let round = (1.0 - down).acos();
                Vec2::from_angle(GOLDEN * i as f32) * round * radius
            })
            .collect()
    };
    let out = |at: Vec2| {
        let (up, along) = (at.length() / radius).sin_cos();
        (at.normalize_or_zero() * up).extend(along)
    };
    let clear = |at: &[Vec2]| {
        (0..count).all(|i| {
            (0..i).all(|j| {
                let apart = out(at[i]).angle_between(out(at[j])) * radius;
                apart >= (reaches[i] + reaches[j]) * APART
            })
        })
    };
    let (least, more, most) = SPREAD;
    let mut share = least;
    loop {
        let at = spread(share);
        if share >= most || clear(&at) {
            return at;
        }
        share = (share + more).min(most);
    }
}

/// Which way from the ball's middle this ray meets it; or, where it goes past, the side it passes nearest, so
/// that a ball in hand goes on turning. And whether it meets it.
pub fn met(ray: Ray3d, middle: Vec3, radius: f32) -> Option<(Vec3, bool)> {
    let to = middle - ray.origin;
    let along = to.dot(*ray.direction);
    if along <= 0.0 {
        return None;
    }
    let past = ray.origin + *ray.direction * along - middle;
    let short = radius * radius - past.length_squared();
    let off = past - *ray.direction * short.max(0.0).sqrt();
    Some((off.try_normalize()?, short >= 0.0))
}

/// Who has hold of the ball, and how it goes on turning.
#[derive(Resource, Debug, Clone, Default)]
struct Hold {
    /// About which axis, and how fast, in radians a second.
    pace: Vec3,
    held: Option<Held>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    by: PointerId,
    /// Which way from the middle it has hold of it.
    on: Vec3,
    /// Whether it has turned it: a press that has is no click.
    turns: bool,
}

impl Hold {
    /// The hold on it is on this side now, `secs` after it was last said, and whether it is on the ball still:
    /// how much the ball turns with it, once it has gone far enough to be more than a click.
    fn drags(&mut self, (to, on_ball): (Vec3, bool), secs: f32) -> Option<Quat> {
        let held = self.held.as_mut()?;
        if !held.turns && on_ball && held.on.angle_between(to) < TURNS_FROM {
            return None;
        }
        held.turns = true;
        let by = Quat::from_rotation_arc(held.on, to);
        held.on = to;
        let part = 1.0 - (-TAKES_ON * secs).exp();
        self.pace = self.pace.lerp(by.to_scaled_axis() / secs.max(1e-3), part);
        Some(by)
    }

    /// Nobody has hold of it: how much it turns on, slower and slower.
    fn coasts(&mut self, secs: f32) -> Quat {
        let by = Quat::from_scaled_axis(self.pace * secs);
        self.pace *= (-SLOWS * secs).exp();
        if self.pace.length() < STANDS {
            self.pace = Vec3::ZERO;
        }
        by
    }
}

/// A press on the ball takes hold of it; and one on what stands there, unless it picks that up.
fn on_press(
    press: On<PointerPress>,
    balls: Query<(), With<Ball>>,
    spots: Query<&Spot>,
    zoom: Option<Res<MapZoom>>,
    watch: Option<Res<WatchStatus>>,
    menu: Option<Res<EscapeMenu>>,
    mut hold: ResMut<Hold>,
) {
    let Some((globe, _)) = zoom.as_ref().and_then(|z| z.globe()) else {
        return;
    };
    let picks_up = || {
        let turn = watch.as_ref().and_then(|w| w.turn.as_ref());
        turn.is_some_and(|t| t.grabs(&globe.cell))
    };
    let stands_there = spots.get(press.entity).is_ok_and(|s| s.0 == globe.cell);
    if press.button != PointerButton::Primary
        || hold.held.is_some()
        || !escape_menu::closed(menu.as_deref())
        || !(balls.contains(press.entity) || stands_there && !picks_up())
    {
        return;
    }
    let Some(on) = (press.hit.position).and_then(|at| (at - globe.middle).try_normalize()) else {
        return;
    };
    hold.pace = Vec3::ZERO;
    hold.held = Some(Held {
        by: press.pointer.id,
        on,
        turns: false,
    });
}

/// Turns the ball with whoever has hold of it, and on once it is let go; a press that turned it is no click on
/// its position. For a scene on it, or dice thrown there, it comes to stand upright.
#[allow(clippy::too_many_arguments)]
fn turn(
    time: Res<Time>,
    mut hold: ResMut<Hold>,
    zoom: Option<ResMut<MapZoom>>,
    mut balls: Query<&mut Transform, (With<Ball>, Without<Thrown>)>,
    (mut inputs, rays): (MessageReader<PointerInput>, Option<Res<RayMap>>),
    beams: Query<(&PointerId, &RayPointer, &GlobalTransform)>,
    (scenes, dice): (Query<&Rising>, Query<&Transform, With<Thrown>>),
    mut drag: ResMut<Drag>,
) {
    let secs = time.delta_secs();
    let released: Vec<PointerId> = inputs
        .read()
        .filter(|i| matches!(i.action, PointerAction::Release(PointerButton::Primary)))
        .map(|i| i.pointer_id)
        .collect();
    let Some(mut zoom) = zoom else {
        return;
    };
    let zoom = zoom.bypass_change_detection();
    let Some((globe, turned)) = zoom.globe() else {
        *hold = Hold::default();
        return;
    };
    let to_look_at = scenes.iter().any(|s| s.cell == globe.cell)
        || dice.iter().any(|d| globe.holds(d.translation) > 0.5);
    let to = hold.held.filter(|h| !released.contains(&h.by)).map(|held| {
        let beam = beams.iter().find(|(id, ..)| **id == held.by);
        let ray = beam.map(|(_, beam, at)| beam.ray(at)).or_else(|| {
            let mut rays = rays.as_ref()?.iter();
            rays.find(|(id, _)| id.pointer == held.by).map(|(_, r)| *r)
        });
        // The pointer out of the window, it stays as it is until that is back.
        ray.and_then(|r| met(r, globe.middle, globe.radius))
            .unwrap_or((held.on, true))
    });
    let next = if to_look_at {
        *hold = Hold::default();
        turned.slerp(Quat::IDENTITY, 1.0 - (-RIGHTS * secs).exp())
    } else if let Some(to) = to {
        let by = hold.drags(to, secs);
        let pointer = hold.held.map(|h| h.by);
        if by.is_some() && drag.0.as_ref().is_some_and(|p| Some(p.pointer) == pointer) {
            drag.0 = None;
        }
        by.map_or(turned, |by| by * turned)
    } else {
        hold.held = None;
        hold.coasts(secs) * turned
    };
    let next = next.normalize();
    zoom.turn_globe(next);
    for mut ball in &mut balls {
        if ball.rotation != next {
            ball.rotation = next;
        }
    }
}

/// How something stands but for being drawn on the ball, and whether it is there more than on the board.
#[derive(Component, Debug, Default)]
pub(crate) struct Wrapped {
    own: Option<Transform>,
    there: bool,
}

/// What throws no shadow because it is on the ball.
#[derive(Component, Debug)]
struct Shadeless;

/// What may be on it: anything on the board's root but what lies beside the map, or on it like paint.
type OnBoard = (Without<Beside>, Without<Ground>, Without<BoardRoot>);

/// Draws what is over the flat place round the ball.
#[allow(clippy::type_complexity)]
fn wrap(
    mut commands: Commands,
    zoom: Option<Res<MapZoom>>,
    roots: Query<(&Transform, &Children), With<BoardRoot>>,
    mut things: Query<
        (
            Entity,
            &mut Transform,
            Option<&Fitted>,
            Option<&mut Wrapped>,
            (Has<PieceAt>, Has<BadgeAt>, Has<GoesWith>),
        ),
        OnBoard,
    >,
) {
    let Ok((root, children)) = roots.single() else {
        return;
    };
    let Some((globe, turned)) = zoom.as_ref().and_then(|z| z.globe()) else {
        return;
    };
    let back = root.compute_affine().inverse();
    for child in children {
        let Ok((entity, mut at, fitted, wrapped, (piece, badge, with))) = things.get_mut(*child)
        else {
            continue;
        };
        let drawn = *at;
        // Where it stands on the board as it lies whole, however the map is drawn.
        let own = fitted.and_then(Fitted::own).unwrap_or(drawn);
        let part = globe.holds(own.translation);
        if part <= 0.0 {
            continue;
        }
        let mut round = globe.wraps(own, turned);
        if piece || badge {
            let up = (round.translation - globe.middle).normalize_or(Vec3::Y);
            round.translation -= up * LET_IN;
        }
        if with {
            // A number, or what else goes with a figure, is turned to whoever looks.
            round.rotation = own.rotation;
        }
        let flat = *root * drawn;
        let world = Transform {
            translation: flat.translation.lerp(round.translation, part),
            rotation: flat.rotation.slerp(round.rotation, part),
            scale: flat.scale.lerp(round.scale, part),
        };
        *at = Transform::from_matrix(Mat4::from(back * world.compute_affine()));
        let now = Wrapped {
            own: Some(drawn),
            there: part > 0.5,
        };
        match wrapped {
            Some(mut wrapped) => *wrapped = now,
            None => {
                commands.entity(entity).insert(now);
            }
        }
    }
}

/// Puts each back where it stands.
pub(crate) fn unwrap(mut things: Query<(&mut Transform, &mut Wrapped)>) {
    for (mut at, mut wrapped) in &mut things {
        if wrapped.own.is_some() || wrapped.there {
            wrapped.there = false;
            if let Some(own) = wrapped.own.take() {
                *at = own;
            }
        }
    }
}

/// What stands on the ball throws no shadow, as the ball throws none: it would lie far below on the board, a
/// blot with nothing over it.
fn shade(
    mut commands: Commands,
    things: Query<(Entity, &Wrapped)>,
    children: Query<&Children>,
    throws: Query<(), (With<Mesh3d>, Without<NotShadowCaster>)>,
    ours: Query<(), With<Shadeless>>,
) {
    for (entity, wrapped) in &things {
        for part in std::iter::once(entity).chain(children.iter_descendants(entity)) {
            if wrapped.there && throws.contains(part) {
                commands.entity(part).insert((NotShadowCaster, Shadeless));
            } else if !wrapped.there && ours.contains(part) {
                (commands.entity(part)).remove::<(NotShadowCaster, Shadeless)>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::picking::backend::ray::RayId;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::drag::Press;
    use crate::map_zoom::{Raised, Zooms};

    const MAP: Rect = Rect {
        min: Vec2::new(-0.4, -0.2),
        max: Vec2::new(0.4, 0.2),
    };

    fn hung() -> Hung {
        Hung {
            cell: "hook".into(),
            middle: Vec3::new(0.3, 0.46, 0.1),
            radius: 0.05,
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-5
    }

    #[test]
    fn a_place_of_the_flat_round_is_one_on_the_ball_and_back() {
        let globe = hung();
        for turned in [
            Quat::IDENTITY,
            Quat::from_euler(EulerRot::XYZ, 0.7, -2.0, 1.3),
        ] {
            for i in 0..40 {
                let round = 0.05 * 2.9 * i as f32 / 40.0;
                let off = Vec2::from_angle(i as f32) * round;
                let at = globe.top() + Vec3::new(off.x, 0.01, off.y);
                let on = globe.wraps(Transform::from_translation(at), turned);
                // As high over the ground as it was, and upright on it.
                let out = on.translation - globe.middle;
                assert!((out.length() - 0.06).abs() < 1e-6);
                assert!(near(on.rotation * Vec3::Y, out.normalize()), "{i}");
                let back = globe.flat(on.translation, turned).unwrap();
                assert!(near(back, at), "{i}: {back} {at}");
                // As far from the top along the ground as from the flat round's middle.
                let top = turned * Vec3::Y;
                assert!((top.angle_between(out) * 0.05 - round).abs() < 1e-4);
            }
        }
        assert_eq!(globe.flat(globe.middle, Quat::IDENTITY), None);
        assert_eq!(globe.flat(Vec3::ZERO, Quat::IDENTITY), None, "the board");
    }

    #[test]
    fn it_holds_what_is_there_and_nothing_that_is_on_the_board() {
        let globe = hung();
        let top = globe.top();
        for on in [Vec3::ZERO, Vec3::X * 0.15, Vec3::Y * 0.1] {
            assert_eq!(globe.holds(top + on), 1.0, "{on}");
        }
        // Under it, beside it, and a piece that stands there 60 mm tall.
        for off in [Vec3::ZERO, Vec3::new(0.3, 0.06, 0.1), Vec3::Z * 0.2] {
            assert_eq!(globe.holds(off), 0.0, "{off}");
        }
        // On its way from the one to the other it passes over, never back.
        let on_way: Vec<f32> = (0..=50)
            .map(|i| globe.holds(top.lerp(Vec3::new(-0.2, 0.0, 0.0), i as f32 / 50.0)))
            .collect();
        assert!(on_way.windows(2).all(|w| w[0] >= w[1]));
        assert!(on_way.iter().any(|part| (0.2..0.8).contains(part)));
    }

    #[test]
    fn what_awakens_on_it_is_seen_from_near_by_on_the_players_own_side() {
        let globe = hung();
        let home = OrbitCamera {
            yaw: 0.7,
            ..default()
        };
        let near = globe.seen_from(globe.top(), home);
        assert_eq!(near.yaw, home.yaw);
        assert!(near.pitch < home.pitch && near.radius < home.radius);
        // The ball is wholly in the window from there, and what stands on it.
        let camera = near.transform();
        let half = (PerspectiveProjection::default().fov / 2.0).tan();
        for at in [Vec3::Y * 2.0, Vec3::NEG_Y, Vec3::X, Vec3::NEG_X] {
            let at = globe.middle + at * globe.radius;
            let seen = camera.to_matrix().inverse().transform_point3(at);
            assert!(seen.z < 0.0 && seen.xy().abs().max_element() < -seen.z * half);
        }
    }

    #[test]
    fn its_pieces_stand_all_round_it_clear_of_one_another() {
        let radius = 0.057;
        assert!(places(&[], radius).is_empty());
        assert_eq!(places(&[0.02], radius), [Vec2::ZERO], "one at its top");
        for count in 2..=16 {
            let reaches: Vec<f32> = (0..count)
                .map(|i| if i == 0 { 0.018 } else { 0.010 })
                .collect();
            let at = places(&reaches, radius);
            assert_eq!(at[0], Vec2::ZERO);
            let globe = Hung { radius, ..hung() };
            let on: Vec<Vec3> = at
                .iter()
                .map(|at| globe.top() + Vec3::new(at.x, 0.0, at.y))
                .map(Transform::from_translation)
                .map(|at| globe.wraps(at, Quat::IDENTITY).translation - globe.middle)
                .collect();
            for (i, a) in on.iter().enumerate() {
                for (j, b) in on.iter().enumerate().take(i) {
                    let apart = a.angle_between(*b) * radius;
                    assert!(apart >= reaches[i] + reaches[j], "{count}: {i} {j} {apart}");
                }
            }
        }
        // More than it has room for are all there still, none in the very same place.
        let many = places(&[0.03; 30], radius);
        assert_eq!(many.len(), 30);
        assert!((1..30).all(|i| many[i].distance(many[i - 1]) > 0.005));
    }

    #[test]
    fn a_ray_meets_it_or_goes_past_by_a_side_of_it() {
        let middle = Vec3::new(0.0, 0.5, 0.0);
        let from = |x: f32| Ray3d::new(Vec3::new(x, 0.5, 1.0), Dir3::NEG_Z);
        let (on, meets) = met(from(0.0), middle, 0.05).unwrap();
        assert!(meets && near(on, Vec3::Z));
        let (on, meets) = met(from(0.03), middle, 0.05).unwrap();
        assert!(meets && near(on, Vec3::new(0.6, 0.0, 0.8)), "{on}");
        let (on, meets) = met(from(0.2), middle, 0.05).unwrap();
        assert!(!meets && near(on, Vec3::X), "{on}");
        let away = Ray3d::new(Vec3::new(0.0, 0.5, 1.0), Dir3::Z);
        assert_eq!(met(away, middle, 0.05), None);
    }

    fn held_on(on: Vec3) -> Hold {
        Hold {
            held: Some(Held {
                by: PointerId::Mouse,
                on,
                turns: false,
            }),
            ..default()
        }
    }

    #[test]
    fn a_little_way_is_a_click_and_farther_turns_it_with_the_hand() {
        let mut hold = held_on(Vec3::Z);
        let to = |by: f32| Quat::from_rotation_y(by) * Vec3::Z;
        assert_eq!(hold.drags((to(0.04), true), 0.016), None);
        assert!(!hold.held.unwrap().turns);
        // What was under the pointer as it was pressed comes to be under it now.
        let by = hold.drags((to(0.3), true), 0.016).unwrap();
        assert!(near(by * Vec3::Z, to(0.3)));
        // Then every little way of it.
        let by = hold.drags((to(0.31), true), 0.016).unwrap();
        assert!(near(by * to(0.3), to(0.31)));
        // Drawn off its edge at once, it is a turn, however little.
        let mut hold = held_on(Vec3::X);
        assert!(hold.drags((Vec3::X, false), 0.016).is_some());
        assert_eq!(Hold::default().drags((Vec3::X, true), 0.016), None);
    }

    #[test]
    fn let_go_it_turns_on_a_while_and_comes_to_stand() {
        let mut hold = held_on(Vec3::Z);
        for i in 1..=30 {
            let to = Quat::from_rotation_y(0.05 * i as f32) * Vec3::Z;
            hold.drags((to, true), 0.016);
        }
        // About as fast as the hand went.
        assert!((hold.pace.length() - 0.05 / 0.016).abs() < 0.2, "{hold:?}");
        hold.held = None;
        let first = hold.coasts(0.016).to_scaled_axis().length();
        assert!(first > 0.04);
        let mut turned = Quat::IDENTITY;
        for _ in 0..400 {
            turned = hold.coasts(0.016) * turned;
        }
        assert_eq!(hold.pace, Vec3::ZERO);
        assert_eq!(hold.coasts(0.016), Quat::IDENTITY);
    }

    /// A board with a globe over it, and something laid on each.
    fn app() -> (App, Entity, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .init_resource::<Drag>()
            .insert_resource(MapZoom::of(Zooms {
                map: MAP,
                ground: 0.0,
                sunk: 0.0,
                raised: Raised::default(),
                globe: Some(hung()),
            }))
            .add_plugins(GlobePlugin);
        let world = app.world_mut();
        let root = world
            .spawn((BoardRoot::default(), Transform::default()))
            .id();
        let ball = world.spawn((Ball, Transform::default())).id();
        let there = Transform::from_translation(hung().top() + Vec3::X * 0.05);
        let there = world.spawn((there, ChildOf(root))).id();
        let here = Transform::from_xyz(0.1, 0.0, 0.1);
        let here = world.spawn((here, ChildOf(root))).id();
        app.update();
        (app, ball, there, here)
    }

    fn at(app: &App, entity: Entity) -> Transform {
        *app.world().get::<Transform>(entity).unwrap()
    }

    #[test]
    fn what_is_laid_there_is_drawn_round_the_ball_and_read_where_it_lies() {
        let (mut app, _, there, here) = app();
        // As it is drawn, a twentieth round: 1 radian from the top.
        let out = at(&app, there).translation - hung().middle;
        assert!(near(out, Vec3::new(1f32.sin(), 1f32.cos(), 0.0) * 0.05));
        assert!(near(at(&app, there).rotation * Vec3::Y, out.normalize()));
        assert_eq!(at(&app, here), Transform::from_xyz(0.1, 0.0, 0.1));
        // To whoever reads it, it lies flat; also a frame on, and a zoomed map changes nothing of it.
        app.world_mut().run_schedule(First);
        let flat = hung().top() + Vec3::X * 0.05;
        assert!(near(at(&app, there).translation, flat));
        let mut q = app
            .world_mut()
            .query_filtered::<&mut Transform, With<BoardRoot>>();
        let mut root = q.single_mut(app.world_mut()).unwrap();
        *root = Transform::from_xyz(-0.2, 0.0, 0.0).with_scale(Vec3::splat(2.0));
        let root = *root;
        app.world_mut().run_schedule(PostUpdate);
        let drawn = root.mul_transform(at(&app, there));
        assert!(
            near(drawn.translation, hung().middle + out),
            "{}",
            drawn.translation
        );
        assert!((drawn.scale - Vec3::ONE).length() < 1e-4);
    }

    #[test]
    fn what_is_there_throws_no_shadow_until_it_is_back_on_the_board() {
        let (mut app, _, there, here) = app();
        let part = app.world_mut().spawn((Mesh3d::default(), ChildOf(there)));
        let part = part.id();
        let silent = (Mesh3d::default(), NotShadowCaster, ChildOf(there));
        let silent = app.world_mut().spawn(silent).id();
        app.world_mut().entity_mut(here).insert(Mesh3d::default());
        app.update();
        let throws = |app: &App, e: Entity| !app.world().entity(e).contains::<NotShadowCaster>();
        assert!(!throws(&app, part) && throws(&app, here));
        app.world_mut().run_schedule(First);
        *app.world_mut().get_mut::<Transform>(there).unwrap() = Transform::default();
        app.update();
        app.update();
        assert!(throws(&app, part));
        assert!(!throws(&app, silent), "it never did");
    }

    #[test]
    fn a_press_drawn_over_the_ball_turns_it_and_is_no_click() {
        let (mut app, ball, there, _) = app();
        let globe = hung();
        app.world_mut().resource_mut::<Hold>().held = held_on(Vec3::Z).held;
        let pressed = Press::grasped(PointerId::Mouse, "hook".into(), None);
        app.world_mut().resource_mut::<Drag>().0 = Some(pressed);
        let camera = app.world_mut().spawn_empty().id();
        let points = |app: &mut App, x: f32| {
            let mut rays = RayMap::default();
            let ray = Ray3d::new(globe.middle + Vec3::new(x, 0.0, 1.0), Dir3::NEG_Z);
            rays.map.insert(RayId::new(camera, PointerId::Mouse), ray);
            app.insert_resource(rays);
            app.update();
        };
        points(&mut app, 0.001);
        assert_eq!(at(&app, ball).rotation, Quat::IDENTITY, "held still");
        assert!(app.world().resource::<Drag>().0.is_some(), "a click yet");
        points(&mut app, 0.03);
        let turned = at(&app, ball).rotation;
        assert!(near(turned * Vec3::Z, Vec3::new(0.6, 0.0, 0.8)));
        assert!(app.world().resource::<Drag>().0.is_none(), "no click");
        // What stands there goes with it.
        let out = at(&app, there).translation - globe.middle;
        let was = Vec3::new(1f32.sin(), 1f32.cos(), 0.0) * 0.05;
        assert!(near(out, turned * was));
        assert_eq!(app.world().resource::<MapZoom>().globe().unwrap().1, turned);
    }

    #[test]
    fn it_stands_upright_for_what_is_to_be_looked_at_there() {
        let (mut app, ball, ..) = app();
        app.world_mut()
            .resource_mut::<MapZoom>()
            .turn_globe(Quat::from_rotation_x(2.0));
        app.update();
        assert!(at(&app, ball).rotation.angle_between(Quat::IDENTITY) > 1.9);
        let top = hung().top();
        app.world_mut()
            .spawn((Thrown::lying(top), Transform::from_translation(top)));
        for _ in 0..200 {
            app.update();
        }
        assert!(at(&app, ball).rotation.angle_between(Quat::IDENTITY) < 0.01);
    }
}
