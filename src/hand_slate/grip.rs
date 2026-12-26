//! The grip on the corner of the slate in the left hand, by which the other hand makes the slate larger or
//! smaller: the beam on it, the trigger pulled and held, and the hand moved.
//!
//! - **It is on the corner across from the one the left hand has** ([`at`]): a boss of stone with an arrow of
//!   two heads on it (`models/slate_grip.glb`, its shape Sculta's), along the way it is pulled.
//! - **The slate grows out of the hand that holds it**: its held corner stays where it is, and the grip goes
//!   with the beam along the line between the two ([`reach`], [`sized`]). Taking hold of it changes nothing by
//!   itself, wherever on it the beam is.
//! - Under a beam it comes up and is lit, and is felt in the hand, and again as it is taken.
//! - The size ([`SlateSize`]) is kept in `config.toml` as it is let go (`vr_slate_size`).
//!
//! A pull on it is no click: to the pointer it is a `Grip`, as a panel's are (`panel_grip.rs`). What it is made
//! of and how it is lit is the anchor's too, on the corner beside it (`hand_slate/anchor.rs`): [`Handle`].
//! [`reach`], [`sized`], [`within`] and [`at`] have no Bevy systems in them.

use bevy::picking::pointer::PointerId;
use bevy::prelude::*;

use super::prompt::OVER;
use super::{HandSlate, SHAPE, TheSlate, held_corner};
use crate::net::{Net, Request};
use crate::ray_pointer::{Grip, Pulse, RayPointer};
use crate::side::OnFace;
use crate::sounds::Cue;
use crate::stone_slate::{self, Trim};

/// The grip, its parts `body` and `trim`.
pub const MODEL: &str = "models/slate_grip.glb";

/// How small and how large the slate may be made, against its own size.
pub const SMALLEST: f32 = 0.5;
pub const LARGEST: f32 = 2.0;

/// How large a rectangle a beam takes it by, in metres: larger than it is drawn.
pub(super) const TAKEN: Vec2 = Vec2::splat(0.044);
/// How far in from the stone's corner its middle is, each way; how far over the stone the beam takes it, a
/// little over its top; and how far its foot is set in the stone.
pub(super) const IN: f32 = 0.007;
const FACE: f32 = 0.008;
const SET_IN: f32 = 0.002;
/// How much larger it is under a beam, how small it is drawn at the least on a small slate, and its paint
/// while lit.
const LARGER: f32 = 1.14;
const LEAST: f32 = 0.8;
const LIT: Color = Color::srgb(1.0, 0.85, 0.4);
/// How strongly and how long it is felt as a beam comes onto it and as it is taken.
const FELT: (f32, f32) = (0.22, 0.012);
pub(super) const FELT_TAKEN: (f32, f32) = (0.45, 0.022);
/// A beam that goes along the slate's face nearer than this (the sine of the angle) says nothing: it would
/// meet it anywhere.
const TOO_FLAT: f32 = 0.08;

/// How large the slate is, against its own size.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct SlateSize(pub f32);

impl Default for SlateSize {
    fn default() -> Self {
        SlateSize(1.0)
    }
}

/// What `config.toml` keeps (`vr_slate_size`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Kept(pub Option<f32>);

/// A size a slate may have: its own for one that is none.
pub fn within(size: f32) -> f32 {
    if size.is_finite() {
        size.clamp(SMALLEST, LARGEST)
    } else {
        1.0
    }
}

/// Something on a corner of the slate that a beam takes hold of, and whether it is lit.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Handle {
    pub(super) lit: bool,
}

/// The grip that sizes the slate.
#[derive(Component)]
pub(super) struct SizeGrip;

/// The band of a handle, and what is on its face, which are in the player's paint until it is lit.
#[derive(Component)]
pub(super) struct HandleTrim(pub(super) Entity);

/// Where the grip's middle is on the slate, from the slate's: the stone's upper right corner, over the
/// section there.
pub fn at() -> Vec2 {
    let whole = SHAPE.whole();
    Vec2::new(whole.x / 2.0 - IN, whole.y / 2.0 + OVER.tablet().y - IN)
}

/// The way from the corner that is held to the grip, on the slate.
fn way() -> Vec2 {
    (at() - held_corner().xy()).normalize()
}

/// How far a beam reaches along the `way` from the corner that is held, where it meets the slate's plane;
/// and how far along the beam that is. `held` is where that corner is and how the slate is turned. Nothing
/// for a beam that meets it from behind or nearly along it.
pub fn reach(held: Transform, way: Vec2, ray: Ray3d) -> Option<(f32, f32)> {
    let normal = held.rotation * Vec3::Z;
    let down = -ray.direction.dot(normal);
    let distance = (ray.origin - held.translation).dot(normal) / down;
    if down < TOO_FLAT || distance <= 0.0 {
        return None;
    }
    let on = held.rotation.inverse() * (ray.get_point(distance) - held.translation);
    Some((on.xy().dot(way), distance))
}

/// How large the slate is with a beam reaching `along`, where it reached `each` for each time its own size
/// as the grip was taken.
pub fn sized(along: f32, each: f32) -> f32 {
    within(along / each)
}

pub(super) fn take_kept(kept: Option<Res<Kept>>, mut size: ResMut<SlateSize>) {
    if let Some(kept) = kept.and_then(|k| k.0) {
        size.0 = within(kept);
    }
}

pub(super) fn make(
    mut commands: Commands,
    slate: Res<TheSlate>,
    server: Option<Res<AssetServer>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let server = server.as_deref();
    let name = "The slate's grip";
    let (grip, _) = make_handle(
        &mut commands,
        server,
        &mut materials,
        slate.made.node,
        (name, MODEL, at()),
        ["trim"],
    );
    commands.entity(grip).insert(SizeGrip);
}

/// Makes a handle on the slate's `node`: its name, its model and where on the slate its middle is. The model
/// has a part `body`, in the slate's dark stone, and these `trims`, in the player's paint, which are given
/// back in their order.
pub(super) fn make_handle<const N: usize>(
    commands: &mut Commands,
    server: Option<&AssetServer>,
    materials: &mut Assets<StandardMaterial>,
    node: Entity,
    (name, model, at): (&str, &'static str, Vec2),
    trims: [&str; N],
) -> (Entity, [Entity; N]) {
    let handle = commands
        .spawn((
            Name::new(name.to_string()),
            Handle::default(),
            Grip { size: TAKEN },
            Transform::from_translation(at.extend(FACE)),
            Visibility::default(),
            ChildOf(node),
        ))
        .id();
    // It lies face up as it is made (+y): stood up, its face is towards +z and its far side up.
    let stood = Transform::from_xyz(0.0, 0.0, -FACE - SET_IN)
        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let mut spawn = |part: &str| {
        let mesh = server
            .map(|server| crate::assets::load_part(server, model, part))
            .unwrap_or_default();
        commands
            .spawn((
                Name::new(format!("{name}: {part}")),
                Mesh3d(mesh),
                stood,
                Visibility::default(),
                Pickable::IGNORE,
                ChildOf(handle),
            ))
            .id()
    };
    let body = spawn("body");
    let made = trims.map(&mut spawn);
    commands.entity(body).insert(MeshMaterial3d(
        materials.add(stone_slate::dark(stone_slate::GROUND)),
    ));
    for part in made {
        commands
            .entity(part)
            .insert((HandleTrim(handle), Trim(stone_slate::BRONZE)));
    }
    (handle, made)
}

/// The grip taken hold of: the pointer that has it, and how far its beam reached as it took it for each time
/// its own size the slate was.
pub(super) struct Hold {
    pointer: Entity,
    each: f32,
}

/// Makes the slate as large as the pointer that holds its grip has it, and keeps that once it is let go.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn pull(
    mut hold: Local<Option<Hold>>,
    slate: Option<Res<TheSlate>>,
    (open, face): (Res<HandSlate>, Res<OnFace>),
    grips: Query<(), With<SizeGrip>>,
    places: Query<&GlobalTransform>,
    mut pointers: Query<(Entity, &PointerId, &GlobalTransform, &mut RayPointer)>,
    mut size: ResMut<SlateSize>,
    net: Option<Res<Net>>,
    mut pulses: MessageWriter<Pulse>,
) {
    let holder = pointers
        .iter_mut()
        .filter(|_| open.open && face.0.is_some())
        .find(|(.., p)| p.holding().is_some_and(|g| grips.contains(g)));
    let (Some((pointer, id, place, mut ray)), Some(slate)) = (holder, slate) else {
        if hold.take().is_some()
            && let Some(net) = net
        {
            net.send(Request::RememberSlateSize(size.0));
        }
        return;
    };
    let Ok(stands) = places.get(slate.made.node) else {
        return;
    };
    let held = Transform::from_translation(stands.transform_point(held_corner()))
        .with_rotation(stands.rotation());
    let beam = Ray3d::new(place.translation(), place.forward());
    let Some((along, distance)) = reach(held, way(), beam) else {
        return;
    };
    ray.hit = Some(distance);
    if hold.as_ref().is_none_or(|h| h.pointer != pointer) {
        // Taken now. A beam that meets nothing of the way there has nothing to be measured by.
        if along <= 0.0 {
            return;
        }
        *hold = Some(Hold {
            pointer,
            each: along / size.0,
        });
        pulses.write(Pulse {
            pointer: *id,
            strength: FELT_TAKEN.0,
            seconds: FELT_TAKEN.1,
        });
    }
    if let Some(hold) = hold.as_ref() {
        size.set_if_neq(SlateSize(sized(along, hold.each)));
    }
}

/// Lights each handle while a beam is on it or has it, which that hand feels, and keeps it no smaller than it
/// can be pointed at on a small slate.
pub(super) fn light(
    pointers: Query<(&PointerId, &RayPointer)>,
    size: Res<SlateSize>,
    mut handles: Query<(Entity, &mut Handle, &mut Transform)>,
    mut pulses: MessageWriter<Pulse>,
    mut cues: MessageWriter<Cue>,
) {
    for (entity, mut handle, mut at) in &mut handles {
        let by = pointers.iter().find(|(_, p)| {
            p.holding() == Some(entity) || (p.holding().is_none() && p.on_grip() == Some(entity))
        });
        let lit = by.is_some();
        if let (Some((pointer, _)), false) = (by, handle.lit) {
            pulses.write(Pulse {
                pointer: *pointer,
                strength: FELT.0,
                seconds: FELT.1,
            });
            cues.write(Cue::Point);
        }
        handle.set_if_neq(Handle { lit });
        let drawn = size.0.max(LEAST) / size.0 * if lit { LARGER } else { 1.0 };
        if at.scale.x != drawn {
            at.scale = Vec3::splat(drawn);
        }
    }
}

/// The trim of a handle is in this paint, but while the handle is lit.
pub(super) fn paint(paint: Color, of: &HandleTrim, handles: &Query<&Handle>) -> Color {
    if handles.get(of.0).is_ok_and(|h| h.lit) {
        LIT
    } else {
        paint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slate whose held corner is `at`, facing the player as it would in a hand.
    fn held(at: Vec3) -> Transform {
        Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-0.4))
    }

    /// A beam from a hand at the right to this place on the slate, from its held corner.
    fn beam(held: Transform, on: Vec2) -> Ray3d {
        let from = Vec3::new(0.25, 0.0, 0.4);
        let to = held.transform_point(on.extend(0.0));
        Ray3d::new(from, Dir3::new(to - from).unwrap())
    }

    #[test]
    fn the_grip_is_on_the_corner_across_from_the_hand_and_over_no_face() {
        let (grip, corner) = (at(), held_corner());
        assert!(grip.x > 0.0 && corner.x < 0.0 && grip.y > 0.0 && corner.y < 0.0);
        // Its boss, 15 mm out from its middle, stays clear of the words' face.
        let face = Vec2::new(
            OVER.face().x / 2.0,
            SHAPE.tablet().y / 2.0 + (OVER.tablet().y + OVER.face().y) / 2.0,
        );
        assert!((grip - face).length() > 0.015, "{grip} {face}");
    }

    #[test]
    fn the_slate_is_as_large_as_the_beam_reaches_from_the_corner_that_is_held() {
        let slate = held(Vec3::new(-0.2, 0.1, 0.0));
        let way = way();
        let grip = at() - held_corner().xy();
        // Taken a little beside its middle: nothing changes by that.
        let (along, distance) = reach(slate, way, beam(slate, grip + 0.01)).unwrap();
        assert!(distance > 0.3);
        assert!((sized(along, along) - 1.0).abs() < 1e-6);
        // Half as far again along the way, it is half as large again, and the grip is under the beam.
        let at = |times: f32| reach(slate, way, beam(slate, grip * times)).unwrap().0;
        let each = at(1.0);
        assert!((sized(at(1.5), each) - 1.5).abs() < 1e-4);
        assert!((sized(at(0.7), each) - 0.7).abs() < 1e-4);
        // No smaller and no larger than it may be, the beam behind the hand that holds it too.
        assert_eq!(sized(at(0.1), each), SMALLEST);
        assert_eq!(sized(at(-1.0), each), SMALLEST);
        assert_eq!(sized(at(5.0), each), LARGEST);
        // Moved across the way, it is as large as it was.
        let across = reach(slate, way, beam(slate, grip + way.perp() * 0.05)).unwrap();
        assert!((sized(across.0, each) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_beam_from_behind_or_along_the_slate_says_nothing() {
        let slate = held(Vec3::ZERO);
        let normal = slate.rotation * Vec3::Z;
        let ray = |from: Vec3, to: Vec3| Ray3d::new(from, Dir3::new(to).unwrap());
        assert_eq!(reach(slate, way(), ray(-normal, normal)), None);
        assert_eq!(reach(slate, way(), ray(normal, normal)), None, "away");
        let along = slate.rotation * Vec3::new(1.0, 0.0, -0.01);
        assert_eq!(reach(slate, way(), ray(normal * 0.1, along)), None);
    }

    #[test]
    fn a_size_is_kept_within_what_it_may_be() {
        assert_eq!(within(0.01), SMALLEST);
        assert_eq!(within(9.0), LARGEST);
        assert_eq!(within(f32::NAN), 1.0);
        assert_eq!(within(1.3), 1.3);
    }

    #[test]
    fn the_model_has_the_parts_it_is_painted_by() {
        let parts = crate::assets::model_parts(MODEL);
        assert_eq!(parts.len(), 2, "{parts:?}");
        for part in ["body", "trim"] {
            assert!(parts.iter().any(|p| p == part), "{part}: {parts:?}");
        }
    }
}
