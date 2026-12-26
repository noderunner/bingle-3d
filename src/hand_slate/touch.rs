//! What a beam is on, on the slate in the hand, that may be clicked: it is lit, and the hand that points feels it.
//!
//! - **What may be clicked** is whatever has a button's part there (`bevy::ui_widgets`): the tabs, the seats, the
//!   heading, the small buttons under the board, the links and entries of the pages that lie over it, and a field
//!   to write in; but none that is turned off. Nothing of the board is known here, and a new button of its is lit
//!   and felt without being told of.
//! - **The light** ([`Glow`], `hand_slate/touch.wesl`) lies just over the slate's face, round the button, in the
//!   player's paint: a line about its edge, a wash that goes with the beam, and a band that crosses it once as
//!   the beam comes. It is the scene's and not the interface's, so it is as sharp and as bright as what lies
//!   on the table.
//! - **The hand feels it once** as the beam comes onto it, and a little more as it is pressed, as with the
//!   buttons on the board (`slab_buttons.rs`). The board lays itself again whenever something on it changes:
//!   a button laid again where one was is the same one ([`is_same`]).
//!
//! [`is_same`] and [`on_face`] have no Bevy systems in them.

use std::collections::HashMap;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Affine2;
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui::{CalculatedClip, InteractionDisabled, UiGlobalTransform};
use bevy::ui_widgets::{Button, TextInput};

use super::relief::Standing;
use super::{SHAPE, TheSlate};
use crate::action_panel::Now;
use crate::panel_art::{GOLD, made_light};
use crate::ray_pointer::{Pulse, RayPointer};

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/slate_touch.wesl";

/// How strongly and how long a button is felt as the beam comes onto it, and as it is pressed.
const FELT: (f32, f32) = (0.22, 0.012);
const FELT_PRESSED: (f32, f32) = (0.45, 0.022);
/// How far a button may have moved between two frames and be the same one, in the face's pixels; and how long
/// one that is gone is remembered, in seconds.
const SAME: f32 = 6.0;
const REMEMBERED: f32 = 0.15;
/// How far round the button its light goes, in the face's pixels, and the least its corners are rounded.
const MARGIN: f32 = 12.0;
const ROUND: f32 = 4.0;
/// How far over the face it lies, in metres.
const LIFT: f32 = 0.0006;
/// How long it takes to come and to go, and how long a press has it brighter, in seconds.
const COMES: f32 = 0.09;
const GOES: f32 = 0.16;
const PRESSED: f32 = 0.3;

/// What a beam is on, that may be clicked: where it is on the face, in its pixels from its upper left, how round
/// its corners are, and where the beam is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    button: Entity,
    rect: Rect,
    round: f32,
    beam: Vec2,
    down: bool,
    /// How high the button stands over the face, in metres.
    up: f32,
}

/// What each pointer is on, and what it was on last, and how long ago.
#[derive(Resource, Debug, Default)]
pub(super) struct Touched {
    now: HashMap<Entity, Touch>,
    last: HashMap<Entity, (Touch, f32)>,
}

impl Touched {
    /// Whether a pointer is on this button, and if one is, whether it is pressed.
    pub(super) fn on(&self, button: Entity) -> Option<bool> {
        let on = self.now.values().filter(|t| t.button == button);
        on.map(|t| t.down).reduce(|a, b| a || b)
    }
}

/// Whether two buttons a pointer was on, one after the other, are one, laid again or scrolled a little.
fn is_same(one: &Touch, other: &Touch) -> bool {
    one.button == other.button
        || one.rect.min.distance(other.rect.min) < SAME
            && one.rect.max.distance(other.rect.max) < SAME
}

/// Where a node of this size about `middle` is, but for what is clipped of it, with `scale` of those pixels to
/// each of the face's; nothing where none of it is seen.
pub(super) fn on_face(
    size: Vec2,
    middle: Vec2,
    clips: impl Iterator<Item = (Rect, Affine2)>,
    scale: f32,
) -> Option<Rect> {
    let whole = Rect::from_center_size(middle, size);
    let seen = clips.fold(whole, |seen, (clip, to_clip)| {
        let back = to_clip.inverse();
        let corners = [clip.min, clip.max].map(|c| back.transform_point2(c));
        seen.intersect(Rect::from_corners(corners[0], corners[1]))
    });
    (!seen.is_empty()).then(|| Rect::from_corners(seen.min / scale, seen.max / scale))
}

/// Whatever may be clicked.
type Clickable = (
    Or<(With<Button>, With<TextInput>)>,
    Without<InteractionDisabled>,
);

/// Finds what each beam is on, and has its hand feel that.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
pub(super) fn feel(
    slate: Option<Res<TheSlate>>,
    pointers: Query<(Entity, &PointerId, &RayPointer)>,
    hovers: Option<Res<HoverMap>>,
    buttons: Query<(&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>), Clickable>,
    (parents, targets, standing): (
        Query<&ChildOf>,
        Query<&UiTargetCamera>,
        Option<Res<Standing>>,
    ),
    time: Res<Time>,
    mut touched: ResMut<Touched>,
    mut pulses: MessageWriter<Pulse>,
) {
    let (Some(slate), Some(hovers)) = (slate, hovers) else {
        return;
    };
    let found = |id: &PointerId, pointer: &RayPointer| -> Option<Touch> {
        // The topmost, and what it is a part of.
        let (hit, _) = (hovers.get(id)?.iter()).min_by(|a, b| a.1.depth.total_cmp(&b.1.depth))?;
        let above = || std::iter::once(*hit).chain(parents.iter_ancestors(*hit));
        let on_slate = above()
            .last()
            .and_then(|root| targets.get(root).ok())
            .is_some_and(|target| target.0 == slate.made.hung.camera);
        let button = above()
            .find(|e| buttons.contains(*e))
            .filter(|_| on_slate)?;
        let (node, at, clip) = buttons.get(button).ok()?;
        let clips = match clip {
            Some(CalculatedClip::FullyClipped) => return None,
            Some(CalculatedClip::Rects(clips)) => clips.as_slice(),
            None => &[],
        };
        let rect = on_face(
            node.size(),
            at.translation,
            clips.iter().map(|c| (c.rect, c.world_to_clip_local)),
            SHAPE.scale,
        )?;
        let beam = pointer.pixel().unwrap_or(rect.center());
        Some(Touch {
            button,
            rect,
            round: (node.border_radius().top_left.max_element() / SHAPE.scale).max(ROUND),
            beam: beam.clamp(rect.min, rect.max) - rect.center(),
            down: pointer.is_down(),
            // It, or what it lies on.
            up: (standing.as_ref())
                .and_then(|s| above().skip_while(|e| *e != button).find_map(|e| s.top(e)))
                .unwrap_or(0.0),
        })
    };
    let Touched { now, last } = &mut *touched;
    for (_, since) in last.values_mut() {
        *since += time.delta_secs();
    }
    last.retain(|pointer, (_, since)| *since <= REMEMBERED && pointers.contains(*pointer));
    now.clear();
    for (pointer, id, ray) in &pointers {
        let Some(touch) = found(id, ray) else {
            continue;
        };
        let before = last
            .get(&pointer)
            .map(|(t, _)| t)
            .filter(|t| is_same(t, &touch));
        let felt = match before {
            None => Some(FELT),
            Some(before) if touch.down && !before.down => Some(FELT_PRESSED),
            Some(_) => None,
        };
        if let Some((strength, seconds)) = felt {
            pulses.write(Pulse {
                pointer: *id,
                strength,
                seconds,
            });
        }
        last.insert(pointer, (touch, 0.0));
        now.insert(pointer, touch);
    }
}

/// The light round a button: whose beam is on it, how far it has come, how long ago that came, and how long
/// ago it was pressed.
#[derive(Component)]
pub(super) struct Glow {
    by: Entity,
    on: Touch,
    come: f32,
    since: f32,
    pressed: f32,
    material: Handle<TouchMaterial>,
}

/// Its material.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TouchMaterial {
    #[uniform(0)]
    touch: TouchUniform,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct TouchUniform {
    paint: Vec4,
    size: Vec4,
    beam: Vec4,
    now: Vec4,
}

impl Material for TouchMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub(super) fn add(app: &mut App) {
    let embedded = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
    embedded.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new(SHADER),
        include_bytes!("touch.wesl").as_slice(),
    );
    app.add_plugins(MaterialPlugin::<TouchMaterial>::default());
    add_systems(app);
}

fn add_systems(app: &mut App) {
    app.init_resource::<Touched>()
        .add_message::<Pulse>()
        .add_systems(Update, (feel, shine).chain());
}

/// Lights what each beam is on, and lets the light round what one has left go out.
pub(super) fn shine(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    (touched, now, time): (Res<Touched>, Option<Res<Now>>, Res<Time>),
    mut glows: Query<(Entity, &mut Glow, &mut Transform)>,
    mut quad: Local<Option<Handle<Mesh>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TouchMaterial>>,
) {
    let Some(slate) = slate else {
        return;
    };
    let passed = time.delta_secs();
    let mut lit = Vec::new();
    for (entity, mut glow, mut at) in &mut glows {
        let on =
            (touched.now.get(&glow.by)).filter(|t| !lit.contains(&glow.by) && is_same(&glow.on, t));
        glow.since += passed;
        glow.pressed += passed;
        match on {
            Some(touch) => {
                lit.push(glow.by);
                if touch.down && !glow.on.down {
                    glow.pressed = 0.0;
                }
                glow.on = *touch;
                glow.come = (glow.come + passed / COMES).min(1.0);
            }
            None => glow.come -= passed / GOES,
        }
        if glow.come <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        at.set_if_neq(lies(&glow.on));
        let paint = (now.as_ref())
            .and_then(|now| now.0.as_ref().map(|now| now.paint))
            .unwrap_or(GOLD);
        let wanted = uniform(&glow, made_light(paint));
        if let Some(mut material) = materials.get_mut(&glow.material) {
            material.touch = wanted;
        }
    }
    for (by, touch) in touched.now.iter().filter(|(by, _)| !lit.contains(by)) {
        let material = materials.add(TouchMaterial {
            touch: TouchUniform::default(),
        });
        let mesh = quad.get_or_insert_with(|| meshes.add(Rectangle::from_size(Vec2::ONE)));
        commands.spawn((
            Name::new("Light round a button of the slate"),
            Glow {
                by: *by,
                on: *touch,
                come: 0.01,
                since: 0.0,
                pressed: PRESSED,
                material: material.clone(),
            },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            lies(touch),
            Visibility::Inherited,
            (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
            ChildOf(slate.made.hung.quad),
        ));
    }
}

/// Where the light round this lies, on a quad a metre each way, from the face's middle.
fn lies(on: &Touch) -> Transform {
    let middle = on.rect.center() - SHAPE.pixels.as_vec2() / 2.0;
    let size = (on.rect.size() + 2.0 * MARGIN) * SHAPE.metres;
    Transform::from_translation((middle * Vec2::new(1.0, -1.0) * SHAPE.metres).extend(on.up + LIFT))
        .with_scale(size.extend(1.0))
}

fn uniform(glow: &Glow, paint: LinearRgba) -> TouchUniform {
    let size = glow.on.rect.size();
    let round = glow.on.round.min(size.min_element() / 2.0);
    let press = (1.0 - glow.pressed / PRESSED).clamp(0.0, 1.0);
    TouchUniform {
        paint: paint.to_vec4(),
        size: Vec4::new(size.x, size.y, round, MARGIN),
        beam: glow.on.beam.extend(0.0).extend(0.0),
        now: Vec4::new(glow.come, glow.since, press, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stone_slate::Made;
    use crate::world_panel::Hung;
    use bevy::ecs::entity::EntityHashMap;
    use bevy::picking::backend::HitData;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    struct Face {
        app: App,
        camera: Entity,
        root: Entity,
        hand: Entity,
    }

    impl Face {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    20,
                )))
                .init_resource::<bevy::picking::pointer::PointerMap>()
                .init_resource::<HoverMap>()
                .init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<TouchMaterial>>();
            add_systems(&mut app);
            let [camera, quad, other] = [0; 3].map(|_| app.world_mut().spawn_empty().id());
            let made = Made {
                node: other,
                hung: Hung { camera, quad },
                stone: other,
                trim: other,
            };
            app.insert_resource(TheSlate {
                made,
                foot: other,
                over: made,
                asks: other,
            });
            let root = app.world_mut().spawn(UiTargetCamera(camera)).id();
            let hand = app.world_mut().spawn(RayPointer::bundle(1)).id();
            Face {
                app,
                camera,
                root,
                hand,
            }
        }

        /// A button 60 by 30 of the face's pixels, its upper left corner there, and a word on it.
        fn button(&mut self, at: Vec2) -> (Entity, Entity) {
            let size = Vec2::new(60.0, 30.0) * SHAPE.scale;
            let middle = at * SHAPE.scale + size / 2.0;
            let button = self
                .app
                .world_mut()
                .spawn((
                    Button,
                    ComputedNode { size, ..default() },
                    UiGlobalTransform::from(Affine2::from_translation(middle)),
                    ChildOf(self.root),
                ))
                .id();
            let word = self.app.world_mut().spawn(ChildOf(button)).id();
            (button, word)
        }

        fn over(&mut self, what: Option<Entity>) {
            let id = *self.app.world().get::<PointerId>(self.hand).unwrap();
            let hits: EntityHashMap<HitData> = (what.into_iter())
                .map(|e| (e, HitData::new(self.camera, 0.0, None, None)))
                .collect();
            let mut hovers = self.app.world_mut().resource_mut::<HoverMap>();
            hovers.insert(id, hits);
        }

        /// The pulses of so many frames.
        fn felt(&mut self, frames: usize) -> Vec<f32> {
            let mut felt = Vec::new();
            for _ in 0..frames {
                self.app.update();
                let mut pulses = self.app.world_mut().resource_mut::<Messages<Pulse>>();
                felt.extend(pulses.drain().map(|p| p.strength));
            }
            felt
        }

        fn glows(&mut self) -> Vec<Rect> {
            let mut glows = self.app.world_mut().query::<&Glow>();
            glows.iter(self.app.world()).map(|g| g.on.rect).collect()
        }
    }

    #[test]
    fn a_button_under_a_beam_is_lit_and_felt_once_and_what_is_none_is_neither() {
        let mut face = Face::new();
        let (one, word) = face.button(Vec2::new(10.0, 20.0));
        let (two, _) = face.button(Vec2::new(10.0, 60.0));
        assert!(face.felt(3).is_empty());
        // The beam is on its word, and so on it.
        face.over(Some(word));
        assert_eq!(face.felt(10), [FELT.0]);
        assert_eq!(face.glows(), [Rect::new(10.0, 20.0, 70.0, 50.0)]);
        face.over(Some(two));
        assert_eq!(face.felt(1), [FELT.0], "the next one is felt too");
        assert_eq!(face.glows().len(), 2, "the light round the first goes out");
        face.felt(20);
        assert_eq!(face.glows(), [Rect::new(10.0, 60.0, 70.0, 90.0)]);
        // What is no button, and one that is turned off.
        let root = face.root;
        face.over(Some(root));
        assert!(face.felt(20).is_empty() && face.glows().is_empty());
        face.app
            .world_mut()
            .entity_mut(one)
            .insert(InteractionDisabled);
        face.over(Some(one));
        assert!(face.felt(20).is_empty() && face.glows().is_empty());
        // Nor is a button of another panel this slate's.
        let elsewhere = face.app.world_mut().spawn_empty().id();
        face.app
            .world_mut()
            .entity_mut(root)
            .insert(UiTargetCamera(elsewhere));
        face.over(Some(two));
        assert!(face.felt(20).is_empty() && face.glows().is_empty());
    }

    #[test]
    fn a_button_laid_again_where_it_was_is_not_felt_again() {
        let mut face = Face::new();
        let (one, _) = face.button(Vec2::new(10.0, 20.0));
        face.over(Some(one));
        assert_eq!(face.felt(5).len(), 1);
        // The board lays itself again: for a frame there is nothing under the beam.
        face.app.world_mut().despawn(one);
        face.over(None);
        assert!(face.felt(1).is_empty());
        let (again, _) = face.button(Vec2::new(10.0, 21.0));
        face.over(Some(again));
        assert!(face.felt(5).is_empty());
        assert_eq!(face.glows().len(), 1, "and its light went on");
        // Left, and come back to later, it is.
        face.over(None);
        face.felt(20);
        face.over(Some(again));
        assert_eq!(face.felt(5), [FELT.0]);
    }

    #[test]
    fn a_press_is_felt_more_than_a_touch() {
        let mut face = Face::new();
        let (one, _) = face.button(Vec2::ZERO);
        face.over(Some(one));
        face.felt(3);
        let hand = face.hand;
        let squeeze = |face: &mut Face, by: f32| {
            let mut hand = face.app.world_mut().get_mut::<RayPointer>(hand).unwrap();
            hand.squeeze(by);
        };
        squeeze(&mut face, 1.0);
        assert_eq!(face.felt(5), [FELT_PRESSED.0]);
        squeeze(&mut face, 0.0);
        assert!(face.felt(5).is_empty());
    }

    #[test]
    fn what_is_scrolled_out_of_its_list_is_not_lit() {
        let size = Vec2::new(90.0, 45.0);
        let middle = Vec2::new(150.0, 150.0);
        let whole = on_face(size, middle, std::iter::empty(), 1.5).unwrap();
        assert_eq!(whole, Rect::new(70.0, 85.0, 130.0, 115.0));
        // A list whose middle is at (150, 100) and which ends at 145.
        let list = |tall: f32| {
            let half = Vec2::new(100.0, tall / 2.0);
            let clip = Rect::from_corners(-half, half);
            let to = Affine2::from_translation(-Vec2::new(150.0, 100.0));
            std::iter::once((clip, to))
        };
        let part = on_face(size, middle, list(90.0), 1.5).unwrap();
        assert_eq!(part.min.y, 85.0);
        assert!((part.max.y - 145.0 / 1.5).abs() < 1e-3, "{part:?}");
        assert_eq!(on_face(size, middle, list(40.0), 1.5), None);
    }

    #[test]
    fn its_light_lies_over_the_button_with_a_margin_round_it() {
        let on = Touch {
            button: Entity::PLACEHOLDER,
            rect: Rect::from_center_size(SHAPE.pixels.as_vec2() / 2.0, Vec2::new(100.0, 40.0)),
            round: ROUND,
            beam: Vec2::ZERO,
            down: false,
            up: 0.0,
        };
        let at = lies(&on);
        assert!(at.translation.xy().length() < 1e-6 && at.translation.z > 0.0);
        let wide = (100.0 + 2.0 * MARGIN) * SHAPE.metres;
        assert!((at.scale.x - wide).abs() < 1e-6);
        // Up on the face is up on the slate.
        let up = Touch {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            ..on
        };
        assert!(lies(&up).translation.y > 0.0 && lies(&up).translation.x < 0.0);
    }
}
