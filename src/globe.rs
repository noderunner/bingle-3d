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

pub mod in_hand;

use std::f32::consts::{PI, TAU};

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::picking::backend::ray::RayMap;
use bevy::picking::events::PointerPress;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;

use crate::battle::Thrown;
use crate::board::{BOARD_HEIGHT, BadgeAt, BoardRoot, PieceAt};
use crate::camera::OrbitCamera;
use crate::drag::{Drag, Dragging};
use crate::escape_menu::{self, EscapeMenu};
use crate::map_zoom::{self, Beside, Fitted, GoesWith, Ground, MapDrawn, MapZoom};
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::ray_pointer::RayPointer;
use crate::sea::Rising;

pub use in_hand::Kept;
use in_hand::Placed;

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
                (
                    (hang, wrap).chain().in_set(MapDrawn).after(map_zoom::fit),
                    shade,
                )
                    .chain(),
            )
            .add_plugins(in_hand::InHandPlugin);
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

/// How far beside the ball a press still takes hold of it where nothing else is, against its radius.
const GRABBED: f32 = 1.45;

/// How far over its middle, and how wide round there, it is looked at to see all of it, against its radius: what
/// stands at its top is higher than what hangs from it.
const SEEN_UP: f32 = 0.15;
const SEEN_ROUND: f32 = 2.2;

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
    /// The middle of the flat place its pieces are laid in: high over all that stands on the board, wherever the
    /// ball is.
    pub flat: Vec3,
    /// Where its middle is, until it is put elsewhere, and how far from there its pieces stand.
    pub middle: Vec3,
    pub radius: f32,
}

/// How a globe hangs now: where its middle is, how it is turned, and how large it is against its own size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hangs {
    pub middle: Vec3,
    pub turned: Quat,
    pub size: f32,
}

/// The globe of a board as it hangs now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Globe<'a> {
    pub hung: &'a Hung,
    pub now: Hangs,
}

/// The ball itself, which is turned.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Ball;

/// What the ball hangs from, and the ring that lights it: at the ball's middle, as large as that is drawn.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Hanger;

impl Hung {
    /// As the look hangs it.
    pub fn hangs(&self) -> Hangs {
        Hangs {
            middle: self.middle,
            turned: Quat::IDENTITY,
            size: 1.0,
        }
    }

    /// How much something at this place of the board is on the ball: wholly over the flat place, not at all
    /// on the board.
    pub fn holds(&self, at: Vec3) -> f32 {
        let off = at - self.flat;
        let beside = (off.xz().length() - PI * self.radius).max(0.0);
        let over = (off.y - HELD_OVER).max(-off.y - HELD_OVER).max(0.0);
        let near = 1.0 - (beside.hypot(over) / COMES_OVER).min(1.0);
        near * near * (3.0 - 2.0 * near)
    }
}

impl Globe<'_> {
    /// How far from its middle its pieces stand, as large as it is now.
    pub fn radius(&self) -> f32 {
        self.hung.radius * self.now.size
    }

    /// Its highest point.
    pub fn top(&self) -> Vec3 {
        self.now.middle + Vec3::Y * self.radius()
    }

    /// All of it, with what stands round it: the middle of that, and how wide.
    pub fn all(&self) -> (Vec3, f32) {
        let up = Vec3::Y * self.radius() * SEEN_UP;
        (self.now.middle + up, self.radius() * SEEN_ROUND)
    }

    /// Where what awakens at its top is seen from by a camera that was at `home`: from near by, on the same side,
    /// and low enough that it stands against what is behind it.
    pub fn seen_from(&self, home: OrbitCamera) -> OrbitCamera {
        OrbitCamera {
            focus: self.top() + Vec3::Y * self.radius() * SEEN_OVER,
            radius: (self.radius() * SEEN_FROM).max(OrbitCamera::MIN_RADIUS),
            pitch: home.pitch.min(SEEN_AT),
            ..home
        }
    }

    /// Something laid flat so, as it is on the ball.
    pub fn wraps(&self, flat: Transform) -> Transform {
        let Hangs {
            middle,
            turned,
            size,
        } = self.now;
        let off = flat.translation - self.hung.flat;
        let round = (off.xz().length() / self.hung.radius).min(FARTHEST);
        let way = off.xz().normalize_or(Vec2::X);
        // The axis it is tilted about lies in the ground, a quarter turn from the way it goes.
        let tilt = Quat::from_axis_angle(Vec3::new(way.y, 0.0, -way.x), round);
        let turn = turned * tilt;
        Transform {
            translation: middle + turn * Vec3::Y * (self.hung.radius + off.y) * size,
            rotation: turn * flat.rotation,
            scale: flat.scale * size,
        }
    }

    /// Where a place on the ball, or a little over it, is on the flat one; none for one farther off, nor for one
    /// that is nearer the board under it.
    pub fn flat(&self, at: Vec3) -> Option<Vec3> {
        let radius = self.hung.radius;
        self.over(at)?;
        let off = self.now.turned.inverse() * (at - self.now.middle) / self.now.size;
        let high = off.length();
        if high < 1e-5 {
            return None;
        }
        let round = (off.y / high).clamp(-1.0, 1.0).acos().min(FARTHEST);
        let way = off.xz().normalize_or(Vec2::X) * round * radius;
        Some(self.hung.flat + Vec3::new(way.x, high - radius, way.y))
    }

    /// How high over the ball's ground a place in the world is, if it is near enough to it to be put down
    /// there, and nearer than to the board under it.
    pub fn over(&self, at: Vec3) -> Option<f32> {
        let high = at.distance(self.now.middle) - self.radius();
        (high < (REACHES * self.now.size).min(at.y - BOARD_HEIGHT)).then_some(high)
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
pub(crate) struct Hold {
    /// About which axis, and how fast, in radians a second.
    pace: Vec3,
    held: Option<Held>,
    /// A headset's hand has it (`in_hand.rs`).
    in_hand: bool,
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
    /// One a pointer turns it by.
    #[cfg(test)]
    pub(crate) fn turning_for_test(by: PointerId) -> Hold {
        let held = Held {
            by,
            on: Vec3::Z,
            turns: true,
        };
        Hold {
            held: Some(held),
            ..default()
        }
    }

    /// Whether it is being turned by this pointer, whose press is then nobody else's.
    pub(crate) fn turns_with(&self, pointer: PointerId) -> bool {
        self.held.is_some_and(|h| h.turns && h.by == pointer)
    }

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

/// A press on the ball takes hold of it, or one close beside it where there is nothing else; and one on what stands
/// there, unless it picks that up.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn on_press(
    press: On<PointerPress>,
    balls: Query<(), With<Ball>>,
    windows: Query<(), With<Window>>,
    spots: Query<&Spot>,
    zoom: Option<Res<MapZoom>>,
    watch: Option<Res<WatchStatus>>,
    menu: Option<Res<EscapeMenu>>,
    pointers: Pointers,
    mut hold: ResMut<Hold>,
) {
    let Some(globe) = zoom.as_ref().and_then(|z| z.globe()) else {
        return;
    };
    let picks_up = || {
        let turn = watch.as_ref().and_then(|w| w.turn.as_ref());
        turn.is_some_and(|t| t.grabs(&globe.hung.cell))
    };
    let stands_there = spots
        .get(press.entity)
        .is_ok_and(|s| s.0 == globe.hung.cell);
    // Nothing at all under the pointer is the window's.
    let beside = windows.contains(press.entity);
    let takes = balls.contains(press.entity) || beside || stands_there && !picks_up();
    if press.button != PointerButton::Primary
        || hold.held.is_some()
        || hold.in_hand
        || !escape_menu::closed(menu.as_deref())
        || !takes
    {
        return;
    }
    let by = press.pointer.id;
    let hit = || (press.hit.position).and_then(|at| (at - globe.now.middle).try_normalize());
    let past = || {
        let ray = pointers.ray(by)?;
        met(ray, globe.now.middle, globe.radius() * GRABBED).filter(|(_, meets)| *meets)?;
        met(ray, globe.now.middle, globe.radius()).map(|(on, _)| on)
    };
    let Some(on) = (if beside { past() } else { hit() }) else {
        return;
    };
    hold.pace = Vec3::ZERO;
    hold.held = Some(Held {
        by,
        on,
        turns: false,
    });
}

/// Along what each pointer points: the mouse, or a headset's beam.
#[derive(SystemParam)]
struct Pointers<'w, 's> {
    beams: Query<
        'w,
        's,
        (
            &'static PointerId,
            &'static RayPointer,
            &'static GlobalTransform,
        ),
    >,
    rays: Option<Res<'w, RayMap>>,
}

impl Pointers<'_, '_> {
    fn ray(&self, by: PointerId) -> Option<Ray3d> {
        let beam = self.beams.iter().find(|(id, ..)| **id == by);
        beam.map(|(_, beam, at)| beam.ray(at)).or_else(|| {
            let mut rays = self.rays.as_ref()?.iter();
            rays.find(|(id, _)| id.pointer == by).map(|(_, r)| *r)
        })
    }
}

/// What is to be looked at on the ball: a scene, or dice thrown there.
#[derive(SystemParam)]
pub(crate) struct Shows<'w, 's> {
    scenes: Query<'w, 's, &'static Rising>,
    dice: Query<'w, 's, &'static Transform, With<Thrown>>,
}

impl Shows<'_, '_> {
    pub(crate) fn on(&self, hung: &Hung) -> bool {
        self.scenes.iter().any(|s| s.cell == hung.cell)
            || self.dice.iter().any(|d| hung.holds(d.translation) > 0.5)
    }
}

/// Turns the ball with whoever has hold of it, and on once it is let go; a press that turned it is no click on
/// its position. It comes to where the player has it; and for a scene on it, or dice thrown there, to stand upright,
/// as large as it is made.
fn turn(
    time: Res<Time>,
    mut hold: ResMut<Hold>,
    zoom: Option<ResMut<MapZoom>>,
    placed: Res<Placed>,
    mut inputs: MessageReader<PointerInput>,
    (pointers, shows): (Pointers, Shows),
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
    let Some(globe) = zoom.globe() else {
        *hold = Hold::default();
        return;
    };
    if hold.in_hand {
        // It goes with that (`in_hand.rs`).
        (hold.held, hold.pace) = (None, Vec3::ZERO);
        return;
    }
    let to_look_at = shows.on(globe.hung);
    let to = hold.held.filter(|h| !released.contains(&h.by)).map(|held| {
        // The pointer out of the window, it stays as it is until that is back.
        (pointers.ray(held.by))
            .and_then(|r| met(r, globe.now.middle, globe.radius()))
            .unwrap_or((held.on, true))
    });
    let mut next = globe.now;
    let rights = 1.0 - (-RIGHTS * secs).exp();
    let turned = next.turned;
    next.turned = if to_look_at {
        (hold.held, hold.pace) = (None, Vec3::ZERO);
        turned.slerp(Quat::IDENTITY, rights)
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
    }
    .normalize();
    let place = placed.of(globe.hung);
    let size = if to_look_at { 1.0 } else { place.size };
    if zoom.is_globe_new() {
        (next.middle, next.size) = (place.middle, size);
    } else {
        next.middle = near(next.middle, place.middle, rights, 1e-4);
        next.size = near(Vec3::X * next.size, Vec3::X * size, rights, 1e-3).x;
    }
    zoom.hang_globe(next);
}

/// This much of the way from the one to the other, or there once it is as near as that.
fn near(from: Vec3, to: Vec3, part: f32, there: f32) -> Vec3 {
    let next = from.lerp(to, part);
    if next.distance(to) < there { to } else { next }
}

/// Draws the ball, and what it hangs from, where it is now.
fn hang(
    zoom: Option<Res<MapZoom>>,
    mut hangers: Query<&mut Transform, (With<Hanger>, Without<Ball>)>,
    mut balls: Query<&mut Transform, With<Ball>>,
) {
    let Some(globe) = zoom.as_ref().and_then(|z| z.globe()) else {
        return;
    };
    let Hangs {
        middle,
        turned,
        size,
    } = globe.now;
    let at = Transform::from_translation(middle).with_scale(Vec3::splat(size));
    for mut hanger in &mut hangers {
        hanger.set_if_neq(at);
    }
    for mut ball in &mut balls {
        ball.set_if_neq(Transform::from_rotation(turned));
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
    let Some(globe) = zoom.as_ref().and_then(|z| z.globe()) else {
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
        let part = globe.hung.holds(own.translation);
        if part <= 0.0 {
            continue;
        }
        let mut round = globe.wraps(own);
        if piece || badge {
            let up = (round.translation - globe.now.middle).normalize_or(Vec3::Y);
            round.translation -= up * LET_IN * globe.now.size;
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

    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::backend::ray::RayId;
    use bevy::picking::events::Pointer;
    use bevy::picking::pointer::Location;
    use bevy::time::TimeUpdateStrategy;

    use super::in_hand::Place;
    use super::*;
    use crate::drag::Press;
    use crate::map_zoom::{Raised, Zooms};
    use crate::slates::ByHand;

    const MAP: Rect = Rect {
        min: Vec2::new(-0.4, -0.2),
        max: Vec2::new(0.4, 0.2),
    };

    fn hung() -> Hung {
        Hung {
            cell: "hook".into(),
            flat: Vec3::new(0.3, 0.55, 0.1),
            middle: Vec3::new(0.3, 0.2, 0.1),
            radius: 0.05,
        }
    }

    /// As it hangs by itself, but turned so.
    fn turned(hung: &Hung, turned: Quat) -> Globe<'_> {
        let now = Hangs {
            turned,
            ..hung.hangs()
        };
        Globe { hung, now }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-5
    }

    #[test]
    fn a_place_of_the_flat_round_is_one_on_the_ball_and_back() {
        let hung = hung();
        for (turned, middle, size) in [
            (Quat::IDENTITY, hung.middle, 1.0),
            (
                Quat::from_euler(EulerRot::XYZ, 0.7, -2.0, 1.3),
                hung.middle,
                1.0,
            ),
            (Quat::from_rotation_z(2.0), Vec3::new(-0.2, 0.35, 0.0), 2.0),
        ] {
            let now = Hangs {
                middle,
                turned,
                size,
            };
            let globe = Globe { hung: &hung, now };
            for i in 0..40 {
                let round = 0.05 * 2.9 * i as f32 / 40.0;
                let off = Vec2::from_angle(i as f32) * round;
                let at = hung.flat + Vec3::new(off.x, 0.01, off.y);
                let on = globe.wraps(Transform::from_translation(at));
                // As high over the ground as it was, and upright on it; as much larger as the ball.
                let out = on.translation - middle;
                assert!((out.length() - 0.06 * size).abs() < 1e-6);
                assert!(near(on.rotation * Vec3::Y, out.normalize()), "{i}");
                assert!(near(on.scale, Vec3::splat(size)));
                let back = globe.flat(on.translation).unwrap();
                assert!(near(back, at), "{i}: {back} {at}");
                // As far from the top along the ground as from the flat round's middle.
                let top = turned * Vec3::Y;
                assert!((top.angle_between(out) * 0.05 - round).abs() < 1e-4);
            }
            assert_eq!(globe.flat(middle), None);
            assert_eq!(globe.flat(Vec3::ZERO), None, "the board");
        }
    }

    #[test]
    fn low_over_the_board_what_is_nearer_that_is_on_it() {
        let hung = hung();
        let globe = turned(&hung, Quat::IDENTITY);
        let under = |high: f32| hung.middle.with_y(BOARD_HEIGHT + high);
        // A piece on the board right under it, and one on the ball's underside.
        assert_eq!(globe.flat(under(0.02)), None);
        assert!(globe.flat(hung.middle - Vec3::Y * 0.055).is_some());
    }

    #[test]
    fn it_holds_what_is_there_and_nothing_that_is_on_the_board() {
        let globe = hung();
        let top = globe.flat;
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
        let hung = hung();
        let globe = turned(&hung, Quat::IDENTITY);
        let home = OrbitCamera {
            yaw: 0.7,
            ..default()
        };
        let near = globe.seen_from(home);
        assert_eq!(near.yaw, home.yaw);
        assert!(near.pitch < home.pitch && near.radius < home.radius);
        // The ball is wholly in the window from there, and what stands on it.
        let camera = near.transform();
        let half = (PerspectiveProjection::default().fov / 2.0).tan();
        for at in [Vec3::Y * 2.0, Vec3::NEG_Y, Vec3::X, Vec3::NEG_X] {
            let at = hung.middle + at * hung.radius;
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
            let hung = Hung { radius, ..hung() };
            let globe = turned(&hung, Quat::IDENTITY);
            let on: Vec<Vec3> = at
                .iter()
                .map(|at| hung.flat + Vec3::new(at.x, 0.0, at.y))
                .map(Transform::from_translation)
                .map(|at| globe.wraps(at).translation - hung.middle)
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
        let hanger = world.spawn((Hanger, Transform::default())).id();
        let ball = world
            .spawn((Ball, Transform::default(), ChildOf(hanger)))
            .id();
        let there = Transform::from_translation(hung().flat + Vec3::X * 0.05);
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
        let flat = hung().flat + Vec3::X * 0.05;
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
        let zoom = app.world().resource::<MapZoom>();
        assert_eq!(zoom.globe().unwrap().now.turned, turned);
    }

    /// The primary button pressed over `entity`.
    fn press(app: &mut App, entity: Entity, camera: Entity) {
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: Pointer::new(PointerId::Mouse, nowhere()),
            button: PointerButton::Primary,
            hit: HitData::new(camera, 0.0, None, None),
            count: 1,
        });
        app.update();
    }

    fn nowhere() -> Location {
        Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        }
    }

    /// Beside the ball where there is nothing else, a press is meant for it; farther off it is not.
    #[test]
    fn a_press_close_beside_it_takes_hold_of_it_too() {
        let (mut app, ..) = app();
        let window = app.world_mut().spawn(Window::default()).id();
        let camera = app.world_mut().spawn_empty().id();
        for (x, takes) in [(0.03, true), (0.065, true), (0.09, false)] {
            let mut rays = RayMap::default();
            let ray = Ray3d::new(hung().middle + Vec3::new(x, 0.0, 1.0), Dir3::NEG_Z);
            rays.map.insert(RayId::new(camera, PointerId::Mouse), ray);
            app.insert_resource(rays);
            press(&mut app, window, camera);
            let mut hold = app.world_mut().resource_mut::<Hold>();
            assert_eq!(hold.held.take().is_some(), takes, "{x}");
        }
        // One on a thing of the table that lies behind it there is that thing's.
        let other = app.world_mut().spawn_empty().id();
        press(&mut app, other, camera);
        assert!(app.world().resource::<Hold>().held.is_none());
    }

    #[test]
    fn it_stands_upright_for_what_is_to_be_looked_at_there() {
        let (mut app, ball, ..) = app();
        let now = Hangs {
            turned: Quat::from_rotation_x(2.0),
            size: 1.8,
            ..hung().hangs()
        };
        app.world_mut().resource_mut::<Placed>().place = Some(Place {
            at: hung().middle - Vec3::Y * BOARD_HEIGHT,
            size: 1.8,
        });
        app.world_mut().resource_mut::<ByHand>().0 = true;
        app.world_mut().resource_mut::<MapZoom>().hang_globe(now);
        app.update();
        assert!(at(&app, ball).rotation.angle_between(Quat::IDENTITY) > 1.9);
        let size = |app: &App| {
            let zoom = app.world().resource::<MapZoom>();
            zoom.globe().unwrap().now.size
        };
        assert!((size(&app) - 1.8).abs() < 1e-4);
        let top = hung().flat;
        let die = app
            .world_mut()
            .spawn((Thrown::lying(top), Transform::from_translation(top)))
            .id();
        for _ in 0..200 {
            app.update();
        }
        assert!(at(&app, ball).rotation.angle_between(Quat::IDENTITY) < 0.01);
        assert_eq!(size(&app), 1.0, "as a scene and dice are made");
        // Then it is as the player had it.
        app.world_mut().despawn(die);
        for _ in 0..200 {
            app.update();
        }
        assert!((size(&app) - 1.8).abs() < 1e-4);
    }
}
