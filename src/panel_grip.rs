//! Handles to carry a panel hung in the world (`world_panel.rs`) and to size it, with a
//! controller's beam: a bar over its top edge, and a corner at its top right. A pull of the
//! trigger on one takes hold of it (`ray_pointer::Grip`, `RayPointer::holding`) until it is let
//! go: the bar carries the panel along the beam, at the distance it was taken at, turned to face
//! the hand; the corner sizes it about the middle of its top edge, which stays where it is, as
//! far from there as the beam reaches on the panel's plane. Neither is ever a click.
//!
//! The panel keeps where it was put for the run. `carry` and `size` have no Bevy systems in them.

use std::collections::HashMap;

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

use crate::ray_pointer::{Grip, Panel, RayPointer};

pub struct PanelGripPlugin;

impl Plugin for PanelGripPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (hold, light).chain());
    }
}

/// How small and how large a panel may be made, against the size it was hung at.
pub const SMALLEST: f32 = 0.5;
pub const LARGEST: f32 = 2.5;

/// What a grip does to its panel.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Carry,
    Size,
}

/// A grip's two materials: at rest, and pointed at or held.
#[derive(Component, Clone)]
struct Paints {
    rest: Handle<StandardMaterial>,
    lit: Handle<StandardMaterial>,
}

/// How far over the panel's top edge the bar is, and its size: what it is drawn as, and the
/// larger rectangle a beam takes it by. The corner's likewise.
const BAR_ABOVE: f32 = 0.024;
const BAR: Vec3 = Vec3::new(0.12, 0.012, 0.004);
const BAR_TAKEN: Vec2 = Vec2::new(0.16, 0.03);
const CORNER: Vec3 = Vec3::new(0.026, 0.026, 0.004);
const CORNER_TAKEN: Vec2 = Vec2::new(0.04, 0.04);

/// Gives the panel shown by `quad`, `size` metres, its bar and its corner, as its children: hidden
/// with it, and carried and sized with it.
pub fn add_grips(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    quad: Entity,
    size: Vec2,
) {
    let paint = |color: Color| StandardMaterial {
        base_color: color,
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        ..default()
    };
    let paints = Paints {
        rest: materials.add(paint(Color::srgba(0.86, 0.88, 0.92, 0.55))),
        lit: materials.add(paint(Color::srgb(1.0, 0.85, 0.4))),
    };
    let top = size.y / 2.0;
    for (does, shape, taken, at) in [
        (
            Does::Carry,
            BAR,
            BAR_TAKEN,
            Vec3::new(0.0, top + BAR_ABOVE, 0.002),
        ),
        (
            Does::Size,
            CORNER,
            CORNER_TAKEN,
            Vec3::new(size.x / 2.0, top + BAR_ABOVE, 0.002),
        ),
    ] {
        commands.spawn((
            Name::new(format!("Panel's grip: {does:?}")),
            does,
            Grip { size: taken },
            Mesh3d(meshes.add(Cuboid::from_size(shape))),
            MeshMaterial3d(paints.rest.clone()),
            paints.clone(),
            NotShadowCaster,
            NotShadowReceiver,
            crate::front_room::in_both(),
            Transform::from_translation(at),
            ChildOf(quad),
        ));
    }
}

/// The panel carried by a point held at `held` in its own space (as it was hung, before its
/// scale): to where the beam is `distance` along it, upright and facing the beam's start.
pub fn carry(panel: Transform, held: Vec3, ray: Ray3d, distance: f32) -> Transform {
    let point = ray.get_point(distance);
    let away = (point - ray.origin) * Vec3::new(1.0, 0.0, 1.0);
    // The panel faces its +z, so its −z looks away from the hand.
    let rotation = away.try_normalize().map_or(panel.rotation, |away| {
        Transform::default().looking_to(away, Vec3::Y).rotation
    });
    Transform {
        translation: point - rotation * (held * panel.scale),
        rotation,
        scale: panel.scale,
    }
}

/// The panel sized so that its corner, at `corner` in its own space, is as far from `anchor`
/// (which stays where it is) as the beam reaches on the panel's plane; between `SMALLEST` and
/// `LARGEST`. A beam along the plane, or away from it, leaves it as it is.
pub fn size(panel: Transform, anchor: Vec3, corner: Vec3, ray: Ray3d) -> (Transform, f32) {
    let normal = panel.rotation * Vec3::Z;
    let along = ray.direction.dot(normal);
    let reach = (corner - anchor).length();
    let at = panel.transform_point(anchor);
    let t = (at - ray.origin).dot(normal) / along;
    if along.abs() < 1e-4 || t <= 0.0 || reach <= 0.0 {
        return (panel, t.max(0.0));
    }
    let hit = ray.get_point(t);
    let scale = ((hit - at).length() / reach).clamp(SMALLEST, LARGEST);
    (
        Transform {
            translation: at - panel.rotation * (anchor * scale),
            rotation: panel.rotation,
            scale: Vec3::splat(scale),
        },
        t,
    )
}

/// What a hold took as it began.
struct Hold {
    grip: Entity,
    panel: Entity,
    does: Does,
    /// How far along the beam it was taken, and the point held, in the panel's own space.
    distance: f32,
    held: Vec3,
}

/// Carries or sizes the panel whose grip each pointer holds.
fn hold(
    mut holds: Local<HashMap<Entity, Hold>>,
    mut pointers: Query<(Entity, &GlobalTransform, &mut RayPointer)>,
    grips: Query<(&Does, &ChildOf, &Transform), With<Grip>>,
    mut panels: Query<(&mut Transform, &Panel), Without<Grip>>,
) {
    for (entity, place, mut pointer) in &mut pointers {
        let Some(grip) = pointer.holding() else {
            holds.remove(&entity);
            continue;
        };
        let ray = pointer.ray(place);
        if holds.get(&entity).is_none_or(|h| h.grip != grip) {
            let (Ok((does, of, _)), Some(distance)) = (grips.get(grip), pointer.hit) else {
                continue;
            };
            let Ok((panel, _)) = panels.get(of.parent()) else {
                continue;
            };
            let held = panel
                .compute_affine()
                .inverse()
                .transform_point3(ray.get_point(distance));
            holds.insert(
                entity,
                Hold {
                    grip,
                    panel: of.parent(),
                    does: *does,
                    distance,
                    held,
                },
            );
        }
        let Some(hold) = holds.get(&entity) else {
            continue;
        };
        let (Ok((mut panel, shown)), Ok((_, _, at))) =
            (panels.get_mut(hold.panel), grips.get(hold.grip))
        else {
            continue;
        };
        let (moved, reach) = match hold.does {
            Does::Carry => (carry(*panel, hold.held, ray, hold.distance), hold.distance),
            Does::Size => {
                let anchor = Vec3::new(0.0, shown.size.y / 2.0, 0.0);
                size(*panel, anchor, at.translation, ray)
            }
        };
        if *panel != moved {
            *panel = moved;
        }
        pointer.hit = Some(reach);
    }
}

/// A grip pointed at or held is lit.
fn light(
    pointers: Query<&RayPointer>,
    mut grips: Query<(Entity, &Paints, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (grip, paints, mut material) in &mut grips {
        let lit = pointers.iter().any(|p| {
            p.holding() == Some(grip) || (p.holding().is_none() && p.on_grip() == Some(grip))
        });
        let wanted = if lit { &paints.lit } else { &paints.rest };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn a_carried_panel_keeps_the_point_held_on_the_beam_and_faces_the_hand() {
        // A panel a metre ahead, facing the origin; held at its top middle.
        let panel = Transform::from_xyz(0.0, 0.0, -1.0);
        let held = Vec3::new(0.0, 0.3, 0.0);
        // The beam turned to the right, from a hand at the origin.
        let ray = Ray3d::new(Vec3::ZERO, Dir3::new(Vec3::new(1.0, 0.3, -1.0)).unwrap());
        let moved = carry(panel, held, ray, 1.2);
        assert!(close(moved.transform_point(held), ray.get_point(1.2)));
        // Upright, its face towards the hand along the ground.
        assert!(close(moved.rotation * Vec3::Y, Vec3::Y));
        let to_hand = (-ray.get_point(1.2) * Vec3::new(1.0, 0.0, 1.0)).normalize();
        assert!((moved.rotation * Vec3::Z).dot(to_hand) > 0.999);
        // Its size kept.
        let large = carry(panel.with_scale(Vec3::splat(2.0)), held, ray, 1.2);
        assert_eq!(large.scale, Vec3::splat(2.0));
        assert!(close(large.transform_point(held), ray.get_point(1.2)));
    }

    #[test]
    fn a_sized_panel_keeps_its_top_middle_and_reaches_the_beam() {
        let panel = Transform::from_xyz(0.0, 0.0, -1.0);
        let anchor = Vec3::new(0.0, 0.3, 0.0);
        let corner = Vec3::new(0.2, 0.3, 0.0);
        // The beam meets the panel's plane twice as far from the top middle as the corner is.
        let aim = |to: Vec3| Ray3d::new(Vec3::ZERO, Dir3::new(to).unwrap());
        let (larger, _) = size(panel, anchor, corner, aim(Vec3::new(0.4, 0.3, -1.0)));
        assert!((larger.scale.x - 2.0).abs() < 1e-4);
        assert!(close(
            larger.transform_point(anchor),
            Vec3::new(0.0, 0.3, -1.0)
        ));
        // Smaller, and no smaller or larger than allowed.
        let (smaller, _) = size(panel, anchor, corner, aim(Vec3::new(0.15, 0.3, -1.0)));
        assert!((smaller.scale.x - 0.75).abs() < 1e-4);
        let (least, _) = size(panel, anchor, corner, aim(Vec3::new(0.01, 0.3, -1.0)));
        assert_eq!(least.scale, Vec3::splat(SMALLEST));
        let (most, _) = size(panel, anchor, corner, aim(Vec3::new(3.0, 0.3, -1.0)));
        assert_eq!(most.scale, Vec3::splat(LARGEST));
        // A beam pointing away from the plane changes nothing.
        let (same, _) = size(panel, anchor, corner, aim(Vec3::new(0.4, 0.3, 1.0)));
        assert_eq!(same, panel);
    }

    #[test]
    fn a_pointer_holding_the_bar_carries_its_panel() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .add_plugins(PanelGripPlugin);
        let panel = app
            .world_mut()
            .spawn((
                Panel {
                    size: Vec2::new(0.4, 0.6),
                    pixels: UVec2::new(400, 600),
                    scale: 1.0,
                    image: Handle::default(),
                },
                Transform::from_xyz(0.0, 0.0, -1.0),
            ))
            .id();
        let bar = app
            .world_mut()
            .spawn((
                Does::Carry,
                Grip { size: BAR_TAKEN },
                Transform::from_xyz(0.0, 0.3 + BAR_ABOVE, 0.0),
                ChildOf(panel),
            ))
            .id();
        let hand = app.world_mut().spawn(RayPointer::default()).id();
        app.update();
        // The pointer holds the bar, a metre away, straight ahead of it.
        let aim = |app: &mut App, to: Vec3| {
            *app.world_mut().get_mut::<Transform>(hand).unwrap() =
                Transform::default().looking_to(to, Vec3::Y);
        };
        aim(&mut app, Vec3::new(0.0, 0.3 + BAR_ABOVE, -1.0));
        app.update();
        {
            let mut p = app.world_mut().get_mut::<RayPointer>(hand).unwrap();
            p.hold_for_test(bar, Vec3::new(0.0, 0.3 + BAR_ABOVE, -1.0).length());
        }
        app.update();
        let before = *app.world().get::<Transform>(panel).unwrap();
        assert!(
            close(before.translation, Vec3::new(0.0, 0.0, -1.0)),
            "taking it moves nothing"
        );
        // Turned to the left: the panel goes with the beam.
        aim(&mut app, Vec3::new(-1.0, 0.3 + BAR_ABOVE, -1.0));
        app.update();
        app.update();
        let after = *app.world().get::<Transform>(panel).unwrap();
        assert!(after.translation.x < -0.5, "{after:?}");
        assert!((after.rotation * Vec3::Z).dot(Vec3::new(1.0, 0.0, 1.0).normalize()) > 0.99);
    }
}
