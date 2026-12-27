//! A pointer that is a ray in the world rather than a place on a screen: a controller in a
//! headset (`vr.rs`), aimed along its own −z.
//!
//! It is one of Bevy's pointers, as the mouse is. What it points at is found here with a ray
//! cast against what is `Pickable`, and its trigger is the pointer's primary button, so a pull
//! and a release on a cell is the same click the mouse makes, and nothing that listens for
//! clicks knows the difference (`play.rs`). **A new input device becomes gestures here.**
//!
//! It also points at a `Panel`: a flat interface hung in the world, drawn by a UI camera into
//! an image (`world_panel.rs`). Over one, the pointer is told it is at that pixel of the image, and
//! Bevy's UI picking does the rest: buttons there are pressed as the mouse presses them.
//!
//! And at a `Grip`: a handle a panel is moved or sized by (`panel_grip.rs`). A pull of the
//! trigger on one takes hold of it (`RayPointer::holding`) until it is let go, and is no click:
//! Bevy's picking is told nothing of it.
//!
//! And at a `Target`: a button of the headset's HUD (`vr_hud.rs`), clicked as the table is,
//! through Bevy's picking. A target, and a grip marked `OnTop`, are drawn over everything, so
//! the beam takes them before whatever is nearer: the HUD may lie behind the table, and is
//! still what the player sees there.
//!
//! A pointer that is a hand among the figures of a board (`grasp.rs`) says what its ray is for
//! meanwhile ([`Aims`]): past the board, for the panels and the buttons, or straight down from
//! what it holds. Pointing, it has the ray come out of its first finger ([`RayPointer::comes_from`]).
//!
//! **The ray is not drawn.** What of the interface it is on lights up by itself ([`Meets::Interface`]: a panel's
//! buttons, a handle, and what is laid under an [`OfInterface`]), and a figure to be had from afar and what may be
//! clicked on a panel ([`Clickables`]) have a line bent over to them from the hand (`grasp/strand.rs`). Only
//! where it meets something else on the table is there a small bead of light ([`bead`]), so that the player sees
//! which space or which bowl a trigger would click. "The beam", wherever the client speaks of one, is this ray.

use bevy::asset::uuid::Uuid;
use bevy::camera::{ImageRenderTarget, NormalizedRenderTarget};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::touch::TouchPhase;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::picking::PickingSystems;
use bevy::picking::backend::{HitData, PointerHits};
use bevy::picking::events::pointer_events;
use bevy::picking::hover::{
    HoverMap, PointerCaptureMap, generate_hovermap, update_is_directly_hovered, update_is_hovered,
};
use bevy::picking::mesh_picking::MeshPickingSettings;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility};
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Button, Slider, TextInput};

use crate::front_room::FrontRoom;
use crate::grasp::Graspable;
use crate::hand::Surface;
use crate::play::Spot;

pub struct RayPointerPlugin;

impl Plugin for RayPointerPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Pulse>()
            .add_systems(First, feed.in_set(PickingSystems::Input))
            .add_systems(PreUpdate, cast.in_set(PickingSystems::Backend))
            .init_resource::<MousesOwn>()
            .add_systems(
                PreUpdate,
                (
                    lend_hover
                        .after(generate_hovermap)
                        .before(update_is_hovered),
                    take_hover_back
                        .after(update_is_hovered)
                        .after(update_is_directly_hovered)
                        .before(pointer_events),
                )
                    .in_set(PickingSystems::Hover),
            )
            .add_systems(Update, draw_beads);
    }
}

/// The controller of a pointer shakes in the hand, `strength` of all it can (0 to 1) for `seconds`:
/// what is pointed at is felt. `vr.rs` has the controller do it; the mouse's pointer has nothing to
/// shake.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct Pulse {
    pub pointer: PointerId,
    pub strength: f32,
    pub seconds: f32,
}

/// How far a trigger must be pulled to press (of 1), and how far let go to release: apart, so
/// that a finger resting at the edge does not click over and over.
const PRESS_AT: f32 = 0.6;
const RELEASE_AT: f32 = 0.35;

/// How large the bead is where a ray meets the table, from its middle, in the player's own metres.
const BEAD: f32 = 0.0028;

/// What a pointer's ray is for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Aims {
    /// Everything that may be pointed at along its −z.
    #[default]
    Ahead,
    /// All of that but a board's spaces and what stands on them: the hand itself is at those.
    PastBoard,
    /// Nothing.
    Nothing,
    /// Only the board's space straight under this place, or the card or the cloth there.
    Under(Vec3),
}

/// What the first thing along a pointer's ray is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Meets {
    #[default]
    Nothing,
    /// A space of a board, or what stands on one; or what lies beside it that a hand may take a piece from.
    Board,
    /// Anything else of the table: a card, the cloth, a bowl nothing may be taken from now.
    Table,
    /// Something that lights up by itself where it may be pressed: a panel, a handle, a button of the HUD's or
    /// of stone.
    Interface,
}

/// What is under this is of the interface, though it lies in the world as a thing of the table does: buttons of
/// stone, a slate.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct OfInterface;

/// On an entity with a place in the world: it points along its −z.
#[derive(Component, Debug, Default)]
#[require(Transform)]
pub struct RayPointer {
    /// Whether the device knows where it is. A pointer that does not points at nothing.
    pub tracked: bool,
    /// What it is for now.
    pub aims: Aims,
    /// Where its ray comes from, in its own space.
    from: Vec3,
    /// Whether its trigger is down, and whether Bevy's picking has been told so.
    pressed: bool,
    told: bool,
    /// How far along the ray the nearest thing it could pick is, and what that is.
    pub hit: Option<f32>,
    meets: Meets,
    /// The figure a hand may take that this is, or is a part of.
    figure: Option<Entity>,
    /// Whether something else shows what it is on, and there is no bead.
    pub shown_otherwise: bool,
    /// Where on a panel's image it points, if a panel is the nearest thing.
    on_panel: Option<Location>,
    /// Where on one it was told to be last.
    was_on_panel: Option<Location>,
    /// The grip it points at, if one is the nearest thing, and the one it holds.
    on_grip: Option<Entity>,
    holding: Option<Entity>,
    /// Lines to scroll what it points at by, not yet told.
    scrolling: f32,
}

/// A flat interface in the world (`world_panel.rs`): an image of `pixels` (the UI's logical
/// pixels, `scale` of the image's to each), shown `size` metres wide and high, centred on its
/// origin and facing its +z. It is pointed at only while it is shown.
#[derive(Component, Clone, Debug)]
pub struct Panel {
    pub size: Vec2,
    pub pixels: UVec2,
    pub scale: f32,
    pub image: Handle<Image>,
}

/// What stands out of a panel's face, for a panel that is not flat (`hand_slate/relief.rs`): where on it, in
/// the interface's pixels, and how high, in metres. A pointer is on the front of what it is seen to be on.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct Relief(pub Vec<(Rect, f32)>);

/// Where a ray meets a panel, how far off and at which pixel: what stands out of it first, the nearest.
fn meets(
    ray: Ray3d,
    place: &GlobalTransform,
    panel: &Panel,
    relief: Option<&Relief>,
) -> Option<(f32, Vec2)> {
    let fronts = relief
        .into_iter()
        .flat_map(|r| &r.0)
        .filter_map(|(at, high)| {
            let raised = *place * Transform::from_xyz(0.0, 0.0, *high);
            panel_hit(ray, &raised, panel.size, panel.pixels)
                .filter(|(_, pixel)| at.contains(*pixel))
        });
    fronts
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .or_else(|| panel_hit(ray, place, panel.size, panel.pixels))
}

/// A handle a pointer takes hold of (`panel_grip.rs`): a rectangle `size` metres, centred on
/// its origin and facing its +z, as a panel is. It is pointed at only while it is shown.
#[derive(Component, Clone, Copy, Debug)]
pub struct Grip {
    pub size: Vec2,
}

/// A button the beam clicks through Bevy's picking (`vr_hud.rs`): a rectangle `size` metres,
/// centred on its origin and facing its +z, as a panel is. It is drawn over everything, so the
/// beam takes it before anything nearer; it is pointed at only while it is shown.
#[derive(Component, Clone, Copy, Debug)]
pub struct Target {
    pub size: Vec2,
}

/// On a `Grip`: drawn over everything (`vr_hud.rs`), so the beam takes it before anything
/// nearer, as it takes a `Target`.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct OnTop;

/// Where a ray meets a panel from its front: how far along the ray, and which pixel of its
/// image, from the top left.
pub fn panel_hit(
    ray: Ray3d,
    place: &GlobalTransform,
    size: Vec2,
    pixels: UVec2,
) -> Option<(f32, Vec2)> {
    let inverse = place.affine().inverse();
    let origin = inverse.transform_point3(ray.origin);
    let direction = inverse.transform_vector3(*ray.direction);
    // From behind, or along it.
    if direction.z >= -1e-6 || origin.z <= 0.0 {
        return None;
    }
    let at = origin + direction * (-origin.z / direction.z);
    if at.x.abs() > size.x / 2.0 || at.y.abs() > size.y / 2.0 {
        return None;
    }
    let distance = place.transform_point(at).distance(ray.origin);
    let pixel = Vec2::new(
        (at.x / size.x + 0.5) * pixels.x as f32,
        (0.5 - at.y / size.y) * pixels.y as f32,
    );
    Some((distance, pixel))
}

impl RayPointer {
    /// The pointer and its identity among Bevy's pointers: `number` tells one hand from the
    /// other.
    pub fn bundle(number: u8) -> impl Bundle {
        (
            RayPointer::default(),
            PointerId::Custom(Uuid::from_u128(
                0x6b1f_3d2a_9c44_4e07_8a51_b1e6_7c00_0000 + number as u128,
            )),
        )
    }

    /// Its ray, with the pointer at `place`: whoever has to know where it points asks this.
    pub fn ray(&self, place: &GlobalTransform) -> Ray3d {
        Ray3d::new(place.transform_point(self.from), place.forward())
    }

    /// Its ray comes out of `tip`, a place in the world, and starts `before` that, in the pointer's own metres.
    pub fn comes_from(&mut self, tip: Vec3, before: f32, place: &Transform) {
        let tip = place.compute_affine().inverse().transform_point3(tip);
        self.from = tip + Vec3::Z * before;
    }

    /// What its ray meets first.
    pub fn meets(&self) -> Meets {
        self.meets
    }

    /// The figure a hand may take that its ray meets first.
    pub fn figure(&self) -> Option<Entity> {
        self.figure
    }

    /// Meeting this, so far off, as `cast` would have it.
    #[cfg(test)]
    pub fn meets_for_test(&mut self, meets: Meets, hit: Option<f32>) {
        (self.meets, self.hit) = (meets, hit);
    }

    /// On a panel so far off, as `cast` would have it.
    #[cfg(test)]
    pub fn on_panel_for_test(&mut self, hit: f32) {
        self.meets_for_test(Meets::Interface, Some(hit));
        self.on_panel = Some(nowhere());
    }

    /// Whether its trigger is down.
    pub fn is_down(&self) -> bool {
        self.pressed
    }

    /// Whether it points at a panel.
    pub fn on_panel(&self) -> bool {
        self.on_panel.is_some()
    }

    /// Whether it points at this panel.
    pub fn is_on(&self, panel: &Panel) -> bool {
        self.on_panel.as_ref().is_some_and(|at| {
            matches!(&at.target, NormalizedRenderTarget::Image(image) if image.handle == panel.image)
        })
    }

    /// Where on a panel's image it points, in the interface's pixels.
    pub fn pixel(&self) -> Option<Vec2> {
        self.on_panel.as_ref().map(|at| at.position)
    }

    /// The grip it points at.
    pub fn on_grip(&self) -> Option<Entity> {
        self.on_grip
    }

    /// The grip it holds, its trigger down since it was pulled on it.
    pub fn holding(&self) -> Option<Entity> {
        self.holding
    }

    /// Holding `grip`, taken `distance` along the ray, as a pull on it would have it.
    #[cfg(test)]
    pub fn hold_for_test(&mut self, grip: Entity, distance: f32) {
        self.holding = Some(grip);
        self.hit = Some(distance);
    }

    /// Scrolls what it points at on a panel by this many lines (up is more than 0), as a
    /// mouse's wheel does.
    pub fn scroll(&mut self, lines: f32) {
        self.scrolling += lines;
    }

    /// The trigger is this far in, from 0 to 1.
    pub fn squeeze(&mut self, value: f32) {
        if value >= PRESS_AT {
            self.pressed = true;
        } else if value <= RELEASE_AT {
            self.pressed = false;
        }
    }
}

/// Where Bevy's picking thinks the pointer is. It needs somewhere, to send what happens to
/// it; this is a target no camera draws to, so no screen's picking takes the pointer for its
/// own.
fn nowhere() -> Location {
    Location {
        target: NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        },
        position: Vec2::ZERO,
    }
}

/// Whatever of an interface may be clicked: a button, a slider, or a field to write in, but none that is
/// turned off.
type Clickable = (
    Or<(With<Button>, With<Slider>, With<TextInput>)>,
    Without<InteractionDisabled>,
);

/// What the pointers are on that may be clicked, of the interfaces drawn on the panels.
#[derive(SystemParam)]
pub struct Clickables<'w, 's> {
    hovers: Option<Res<'w, HoverMap>>,
    all: Query<'w, 's, (), Clickable>,
    parents: Query<'w, 's, &'static ChildOf>,
    targets: Query<'w, 's, &'static UiTargetCamera>,
}

impl Clickables<'_, '_> {
    /// What this pointer is on, and the camera that draws the panel it is on.
    pub fn under(&self, pointer: &PointerId) -> Option<(Entity, Entity)> {
        // The topmost, and what it is a part of.
        let hits = self.hovers.as_ref()?.get(pointer)?;
        let (hit, _) = (hits.iter()).min_by(|a, b| a.1.depth.total_cmp(&b.1.depth))?;
        let above = || std::iter::once(*hit).chain(self.parents.iter_ancestors(*hit));
        let on = above().find(|e| self.all.contains(*e))?;
        let camera = self.targets.get(above().last()?).ok()?.0;
        Some((on, camera))
    }
}

/// What the mouse itself is over, while it is lent what the rays are.
#[derive(Resource, Default)]
struct MousesOwn(Option<Option<EntityHashMap<HitData>>>);

/// Bevy says of a node that it is `Hovered` when the mouse is over it, and no other pointer: so that a
/// button on a panel is lit under a beam as under the mouse, the mouse is said to be over what the beams
/// are over too, just while Bevy sees to that. No event is told of it.
fn lend_hover(
    pointers: Query<&PointerId, With<RayPointer>>,
    hovers: Option<ResMut<HoverMap>>,
    mut own: ResMut<MousesOwn>,
) {
    let Some(mut hovers) = hovers.filter(|_| !pointers.is_empty()) else {
        return;
    };
    let over: Vec<(Entity, HitData)> = pointers
        .iter()
        .filter_map(|id| hovers.get(id))
        .flat_map(|hits| hits.iter().map(|(e, hit)| (*e, hit.clone())))
        .collect();
    if over.is_empty() {
        return;
    }
    own.0 = Some(hovers.get(&PointerId::Mouse).cloned());
    hovers.entry(PointerId::Mouse).or_default().extend(over);
}

fn take_hover_back(hovers: Option<ResMut<HoverMap>>, mut own: ResMut<MousesOwn>) {
    let (Some(mut hovers), Some(mouse)) = (hovers, own.0.take()) else {
        return;
    };
    match mouse {
        Some(mouse) => hovers.insert(PointerId::Mouse, mouse),
        None => hovers.remove(&PointerId::Mouse),
    };
}

/// Where on a panel a pointer is: where it points, or, while it drags something of one's (a slider, which
/// has it captured) and is aimed past that panel, where it was on it last. Told to be nowhere, it would have
/// dragged what it holds there: a slider pulled past its end would be back at its start.
fn place(on: Option<&Location>, was: Option<&Location>, drags: bool) -> Option<Location> {
    let on = on.filter(|on| !drags || was.is_none_or(|was| was.target == on.target));
    on.or(was.filter(|_| drags)).cloned()
}

/// Tells Bevy's picking that the pointer is there, and when its trigger goes down and up. One
/// that is lost lets go.
fn feed(
    mut pointers: Query<(&PointerId, &mut RayPointer)>,
    captured: Option<Res<PointerCaptureMap>>,
    mut inputs: MessageWriter<PointerInput>,
) {
    for (id, mut pointer) in &mut pointers {
        let drags = captured.as_ref().is_some_and(|c| c.is_captured(id));
        let there = place(
            pointer.on_panel.as_ref(),
            pointer.was_on_panel.as_ref(),
            drags,
        );
        let location = there.clone().unwrap_or_else(nowhere);
        pointer.was_on_panel = there;
        if pointer.tracked {
            inputs.write(PointerInput::new(
                *id,
                location.clone(),
                PointerAction::Move { delta: Vec2::ZERO },
            ));
        }
        let down = pointer.pressed && pointer.tracked;
        // A pull on a grip holds it, and is no press: nothing is clicked.
        if !down {
            pointer.holding = None;
        } else if !pointer.told && pointer.holding.is_none() {
            pointer.holding = pointer.on_grip;
        }
        if pointer.holding.is_some() {
            continue;
        }
        // One lost with its trigger down lets go only once it points at nothing, a frame
        // later: letting go over what it pointed at would be a click.
        let still_over = !pointer.tracked && pointer.hit.is_some();
        if down != pointer.told && !still_over {
            let action = if down {
                PointerAction::Press(PointerButton::Primary)
            } else {
                PointerAction::Release(PointerButton::Primary)
            };
            inputs.write(PointerInput::new(*id, location.clone(), action));
            pointer.told = down;
        }
        let lines = std::mem::take(&mut pointer.scrolling);
        if lines != 0.0 && pointer.on_panel.is_some() {
            inputs.write(PointerInput::new(
                *id,
                location,
                PointerAction::Scroll {
                    unit: MouseScrollUnit::Line,
                    x: 0.0,
                    y: lines,
                    phase: TouchPhase::Moved,
                },
            ));
        }
    }
}

/// What each pointer points at: a target or a grip drawn over everything, if it meets one; else
/// a panel, if one is nearest; else everything pickable along its ray, nearest first, up to the
/// first thing that hides what is behind it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn cast(
    (settings, room): (Option<Res<MeshPickingSettings>>, Option<Res<FrontRoom>>),
    mut pointers: Query<(Entity, &PointerId, &GlobalTransform, &mut RayPointer)>,
    panels: Query<(
        &Panel,
        &GlobalTransform,
        &InheritedVisibility,
        Option<&Relief>,
    )>,
    grips: Query<(
        Entity,
        &Grip,
        &GlobalTransform,
        &InheritedVisibility,
        Has<OnTop>,
    )>,
    targets: Query<(Entity, &Target, &GlobalTransform, &InheritedVisibility)>,
    pickables: Query<&Pickable>,
    kinds: Query<(Has<Spot>, Has<OfInterface>, Option<&Graspable>)>,
    cloths: Query<(), With<Surface>>,
    parents: Query<&ChildOf>,
    mut ray_cast: MeshRayCast,
    mut hits: MessageWriter<PointerHits>,
) {
    // The table is there before the player sees it.
    let unseen = room.is_some_and(|r| r.covers);
    let visibility = settings.map_or(RayCastVisibility::VisibleInView, |s| s.ray_cast_visibility);
    let any_up = |e: Entity, is: fn((bool, bool, Option<&Graspable>)) -> bool| {
        let is = |e: Entity| kinds.get(e).is_ok_and(is);
        is(e) || parents.iter_ancestors(e).any(is)
    };
    // A space of a board, or a part of something standing on one.
    let on_board = |e: Entity| any_up(e, |(spot, ..)| spot);
    // Cards, and what they lie on.
    let on_cloth =
        |e: Entity| cloths.contains(e) || parents.iter_ancestors(e).any(|up| cloths.contains(up));
    // Or something beside it that a hand may take a piece from: to a hand that is as a piece on the board.
    let to_take = |e: Entity| any_up(e, |(spot, _, to_take)| spot || to_take.is_some());
    let of_interface = |e: Entity| any_up(e, |(_, interface, _)| interface);
    for (entity, id, place, mut pointer) in &mut pointers {
        if pointer.meets != Meets::Nothing
            && (!pointer.tracked || matches!(pointer.aims, Aims::Nothing | Aims::Under(_)))
        {
            pointer.meets = Meets::Nothing;
            pointer.figure = None;
        }
        if !pointer.tracked {
            if pointer.hit.is_some() || pointer.on_panel.is_some() || pointer.on_grip.is_some() {
                pointer.hit = None;
                pointer.on_panel = None;
                pointer.on_grip = None;
            }
            continue;
        }
        // What holds a grip points at nothing else: `panel_grip.rs` says how far it reaches.
        if pointer.holding.is_some() {
            if pointer.on_panel.is_some() {
                pointer.on_panel = None;
            }
            continue;
        }
        if matches!(pointer.aims, Aims::Nothing | Aims::Under(_)) {
            if pointer.hit.is_some() || pointer.on_panel.is_some() || pointer.on_grip.is_some() {
                pointer.hit = None;
                pointer.on_panel = None;
                pointer.on_grip = None;
            }
            if let Aims::Under(at) = pointer.aims {
                let settings = MeshRayCastSettings {
                    visibility,
                    filter: &|e| {
                        pickables.get(e).is_ok_and(|p| p.is_hoverable)
                            && (on_board(e) || on_cloth(e))
                    },
                    early_exit_test: &|_| true,
                };
                let down = Ray3d::new(at, Dir3::NEG_Y);
                if let Some((space, hit)) = ray_cast.cast_ray(down, &settings).first() {
                    let hit = HitData::new(entity, hit.distance, Some(hit.point), Some(hit.normal));
                    hits.write(PointerHits::new(*id, vec![(*space, hit)], 0.0));
                }
            }
            continue;
        }
        let past_board = pointer.aims == Aims::PastBoard;
        let ray = pointer.ray(place);
        if let Some((distance, what)) = on_top(ray, &grips, &targets) {
            let (grip, target) = match what {
                OnTopHit::Grip(grip) => (Some(grip), None),
                OnTopHit::Target(target) => (None, Some(target)),
            };
            if pointer.hit != Some(distance) {
                pointer.hit = Some(distance);
            }
            if pointer.on_panel.is_some() {
                pointer.on_panel = None;
            }
            if pointer.on_grip != grip {
                pointer.on_grip = grip;
            }
            if pointer.meets != Meets::Interface {
                pointer.meets = Meets::Interface;
            }
            if let Some(target) = target {
                let point = ray.get_point(distance);
                let hit = HitData::new(entity, distance, Some(point), Some(-*ray.direction));
                hits.write(PointerHits::new(*id, vec![(target, hit)], 0.0));
            }
            continue;
        }
        let panel = panels
            .iter()
            .filter(|(_, _, shown, _)| shown.get())
            .filter_map(|(panel, at, _, relief)| {
                meets(ray, at, panel, relief).map(|(distance, pixel)| {
                    let location = Location {
                        target: NormalizedRenderTarget::Image(ImageRenderTarget {
                            handle: panel.image.clone(),
                            scale_factor: panel.scale,
                        }),
                        position: pixel,
                    };
                    (distance, location)
                })
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let settings = MeshRayCastSettings {
            visibility,
            filter: &|e| {
                pickables.get(e).is_ok_and(|p| p.is_hoverable) && !(past_board && to_take(e))
            },
            early_exit_test: &|e| pickables.get(e).is_ok_and(|p| p.should_block_lower),
        };
        let met = if unseen {
            &[]
        } else {
            ray_cast.cast_ray(ray, &settings)
        };
        let picks: Vec<(Entity, HitData)> = met
            .iter()
            .map(|(hit_entity, hit)| {
                (
                    *hit_entity,
                    HitData::new(entity, hit.distance, Some(hit.point), Some(hit.normal)),
                )
            })
            .collect();
        let first = picks.iter().min_by(|a, b| a.1.depth.total_cmp(&b.1.depth));
        let nearest = first.map(|(_, hit)| hit.depth);
        let meets = first.map_or(Meets::Nothing, |(e, _)| match *e {
            e if to_take(e) => Meets::Board,
            e if of_interface(e) => Meets::Interface,
            _ => Meets::Table,
        });
        let to_be_had = |e: Entity| kinds.get(e).is_ok_and(|(.., to_take)| to_take.is_some());
        let figure = first.and_then(|(e, _)| match to_be_had(*e) {
            true => Some(*e),
            false => parents.iter_ancestors(*e).find(|e| to_be_had(*e)),
        });
        // A panel in front hides what is behind it.
        let (nearest, on_panel) = match panel {
            Some((distance, location)) if nearest.is_none_or(|n| distance < n) => {
                (Some(distance), Some(location))
            }
            _ => (nearest, None),
        };
        // And so does a grip.
        let grip = grips
            .iter()
            .filter(|(_, _, _, shown, on_top)| shown.get() && !on_top)
            .filter_map(|(grip, of, at, _, _)| {
                panel_hit(ray, at, of.size, UVec2::ONE).map(|(distance, _)| (distance, grip))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (nearest, on_panel, on_grip) = match grip {
            Some((distance, grip)) if nearest.is_none_or(|n| distance < n) => {
                (Some(distance), None, Some(grip))
            }
            _ => (nearest, on_panel, None),
        };
        let meets = match on_panel.is_some() || on_grip.is_some() {
            true => Meets::Interface,
            false => meets,
        };
        let figure = figure.filter(|_| meets == Meets::Board);
        if (pointer.meets, pointer.figure) != (meets, figure) {
            (pointer.meets, pointer.figure) = (meets, figure);
        }
        if pointer.on_grip != on_grip {
            pointer.on_grip = on_grip;
        }
        if pointer.hit != nearest {
            pointer.hit = nearest;
        }
        if pointer.on_panel != on_panel {
            pointer.on_panel = on_panel;
        }
        if pointer.on_panel.is_none() && pointer.on_grip.is_none() && !picks.is_empty() {
            hits.write(PointerHits::new(*id, picks, 0.0));
        }
    }
}

/// What is drawn over everything that a pointer may be on.
enum OnTopHit {
    Grip(Entity),
    Target(Entity),
}

/// The nearest shown target, or grip drawn over everything, that `ray` meets, and how far
/// along it: drawn over everything, it is taken however near anything else is.
fn on_top(
    ray: Ray3d,
    grips: &Query<(
        Entity,
        &Grip,
        &GlobalTransform,
        &InheritedVisibility,
        Has<OnTop>,
    )>,
    targets: &Query<(Entity, &Target, &GlobalTransform, &InheritedVisibility)>,
) -> Option<(f32, OnTopHit)> {
    let grips = grips
        .iter()
        .filter(|(_, _, _, shown, on_top)| shown.get() && *on_top)
        .filter_map(|(grip, of, at, _, _)| {
            panel_hit(ray, at, of.size, UVec2::ONE).map(|(d, _)| (d, OnTopHit::Grip(grip)))
        });
    let targets = targets
        .iter()
        .filter(|(_, _, _, shown)| shown.get())
        .filter_map(|(target, of, at, _)| {
            panel_hit(ray, at, of.size, UVec2::ONE).map(|(d, _)| (d, OnTopHit::Target(target)))
        });
    grips.chain(targets).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The light where a pointer's ray meets the table, as the pointer's child.
#[derive(Component)]
pub struct Bead;

/// A bead to give a pointer as a child: small, unlit, and no part of the light.
pub fn bead(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> impl Bundle {
    (
        Bead,
        Mesh3d(meshes.add(Sphere::new(BEAD))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.96, 1.0),
            unlit: true,
            ..default()
        })),
        NotShadowCaster,
        NotShadowReceiver,
        Pickable::IGNORE,
        Visibility::Hidden,
    )
}

/// Where a pointer's bead is, in its own space, which is drawn at `scale`; nowhere for one that meets nothing
/// of the table, or whose place is shown otherwise.
fn bead_at(pointer: &RayPointer, scale: f32) -> Option<Vec3> {
    let on_table = matches!(pointer.meets, Meets::Board | Meets::Table);
    let far = pointer
        .hit
        .filter(|_| pointer.tracked && on_table && !pointer.shown_otherwise)?;
    Some(pointer.from + Vec3::NEG_Z * (far / scale))
}

fn draw_beads(
    pointers: Query<(&RayPointer, &GlobalTransform, &Children), Changed<RayPointer>>,
    mut beads: Query<(&mut Transform, &mut Visibility), With<Bead>>,
) {
    for (pointer, at, children) in &pointers {
        let place = bead_at(pointer, at.scale().x.max(1e-6));
        for child in children.iter() {
            if let Ok((mut transform, mut visibility)) = beads.get_mut(child) {
                if let Some(place) = place {
                    transform.translation = place;
                }
                visibility.set_if_neq(match place {
                    Some(_) => Visibility::Inherited,
                    None => Visibility::Hidden,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::primitives::Aabb;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
    use bevy::picking::{InteractionPlugin, PickingPlugin};

    #[derive(Resource, Default)]
    struct Seen {
        over: Vec<Entity>,
        out: Vec<Entity>,
        clicks: Vec<Entity>,
    }

    /// A pickable square a metre ahead of the origin, facing it, and a pointer at the origin.
    fn app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            PickingPlugin,
            InteractionPlugin,
            RayPointerPlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .insert_resource(MeshPickingSettings {
            require_markers: true,
            ray_cast_visibility: RayCastVisibility::Any,
        })
        .init_resource::<Seen>()
        .add_observer(|e: On<PointerOver>, mut seen: ResMut<Seen>| seen.over.push(e.entity))
        .add_observer(|e: On<PointerOut>, mut seen: ResMut<Seen>| seen.out.push(e.entity))
        .add_observer(|e: On<PointerClick>, mut seen: ResMut<Seen>| {
            if e.button == PointerButton::Primary {
                seen.clicks.push(e.entity);
            }
        });
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Rectangle::new(0.2, 0.2));
        // What the renderer's plugins would work out: the mesh's bounds, and that it is shown.
        let drawn = || {
            (
                Aabb::from_min_max(Vec3::new(-0.1, -0.1, 0.0), Vec3::new(0.1, 0.1, 0.0)),
                Visibility::default(),
            )
        };
        let square = app
            .world_mut()
            .spawn((
                Mesh3d(mesh.clone()),
                Transform::from_xyz(0.0, 0.0, -1.0),
                Pickable::default(),
                drawn(),
            ))
            .id();
        // Nearer, in the way, and not pickable: the ray goes through it.
        app.world_mut()
            .spawn((Mesh3d(mesh), Transform::from_xyz(0.0, 0.0, -0.5), drawn()));
        let pointer = app.world_mut().spawn(RayPointer::bundle(0)).id();
        app.update();
        (app, square, pointer)
    }

    fn pointer(app: &mut App, entity: Entity) -> Mut<'_, RayPointer> {
        app.world_mut().get_mut::<RayPointer>(entity).unwrap()
    }

    fn settle(app: &mut App) {
        for _ in 0..3 {
            app.update();
        }
    }

    #[test]
    fn a_trigger_presses_late_and_lets_go_later() {
        let mut p = RayPointer::default();
        p.squeeze(0.5);
        assert!(!p.pressed);
        p.squeeze(0.7);
        assert!(p.pressed);
        p.squeeze(0.5);
        assert!(p.pressed, "still held between the two");
        p.squeeze(0.2);
        assert!(!p.pressed);
    }

    #[test]
    fn a_pull_and_a_release_on_what_it_points_at_is_a_click() {
        let (mut app, square, hand) = app();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().over, vec![square]);
        let hit = pointer(&mut app, hand).hit.unwrap();
        assert!(
            (hit - 1.0).abs() < 1e-4,
            "the square, not what is in the way"
        );

        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        assert!(app.world().resource::<Seen>().clicks.is_empty());
        pointer(&mut app, hand).squeeze(0.0);
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().clicks, vec![square]);
    }

    #[test]
    fn pointing_away_leaves_it_and_a_pull_there_clicks_nothing() {
        let (mut app, square, hand) = app();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        *app.world_mut().get_mut::<Transform>(hand).unwrap() =
            Transform::from_rotation(Quat::from_rotation_y(1.0));
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().out, vec![square]);
        assert_eq!(pointer(&mut app, hand).hit, None);
        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        pointer(&mut app, hand).squeeze(0.0);
        settle(&mut app);
        assert!(app.world().resource::<Seen>().clicks.is_empty());
    }

    #[test]
    fn a_hand_points_past_the_board_or_straight_down_on_it() {
        let (mut app, square, hand) = app();
        pointer(&mut app, hand).tracked = true;
        let over = |app: &mut App, aims: Aims| {
            pointer(app, hand).aims = aims;
            *app.world_mut().resource_mut::<Seen>() = Seen::default();
            settle(app);
            let seen = app.world().resource::<Seen>();
            (seen.over.clone(), seen.out.clone())
        };
        settle(&mut app);
        // Something that is no board's is pointed at past the board, and not by a hand with a figure.
        assert_eq!(over(&mut app, Aims::PastBoard), (vec![], vec![]));
        assert!(pointer(&mut app, hand).hit.is_some());
        assert_eq!(over(&mut app, Aims::Nothing), (vec![], vec![square]));
        assert_eq!(pointer(&mut app, hand).hit, None);
        // The same as a space of the board, or as a part of what stands on one: left out ahead.
        assert_eq!(over(&mut app, Aims::Ahead).0, vec![square]);
        let space = (
            Spot("a1".into()),
            Transform::default(),
            Visibility::default(),
        );
        let space = app.world_mut().spawn(space).id();
        app.world_mut().entity_mut(square).insert(ChildOf(space));
        assert_eq!(over(&mut app, Aims::PastBoard).1, vec![square]);
        // Lying flat, it is what is straight under a place over it, and under no other.
        *app.world_mut().get_mut::<Transform>(square).unwrap() =
            Transform::from_xyz(0.0, 0.0, -1.0)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        let above = |x: f32| Aims::Under(Vec3::new(x, 0.25, -1.0));
        assert_eq!(over(&mut app, above(0.05)).0, vec![square]);
        assert_eq!(pointer(&mut app, hand).hit, None, "with no beam");
        assert_eq!(over(&mut app, above(0.5)).1, vec![square]);
    }

    #[test]
    fn a_pointer_that_is_lost_points_at_nothing_and_lets_go() {
        let (mut app, square, hand) = app();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        pointer(&mut app, hand).tracked = false;
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().out, vec![square]);
        assert!(!pointer(&mut app, hand).told);
        // Found again with the trigger still down: no click from that.
        assert!(app.world().resource::<Seen>().clicks.is_empty());
    }

    #[test]
    fn a_ray_meets_a_panel_at_a_pixel_of_its_image() {
        let size = Vec2::new(0.4, 0.5);
        let pixels = UVec2::new(800, 1000);
        // A panel a metre ahead, facing the origin.
        let place = GlobalTransform::from_xyz(0.0, 0.0, -1.0);
        let straight = Ray3d::new(Vec3::ZERO, Dir3::NEG_Z);
        let (distance, pixel) = panel_hit(straight, &place, size, pixels).unwrap();
        assert!((distance - 1.0).abs() < 1e-5);
        assert!(pixel.distance(Vec2::new(400.0, 500.0)) < 1e-3, "its middle");
        // Towards its top left corner: the image's (0, 0).
        let corner = Ray3d::new(Vec3::new(-0.19, 0.24, 0.0), Dir3::NEG_Z);
        let (_, pixel) = panel_hit(corner, &place, size, pixels).unwrap();
        assert!(pixel.distance(Vec2::new(20.0, 20.0)) < 1e-2);
        // Beside it, and from behind it.
        let beside = Ray3d::new(Vec3::new(0.3, 0.0, 0.0), Dir3::NEG_Z);
        assert!(panel_hit(beside, &place, size, pixels).is_none());
        let behind = Ray3d::new(Vec3::new(0.0, 0.0, -2.0), Dir3::Z);
        assert!(panel_hit(behind, &place, size, pixels).is_none());
    }

    #[test]
    fn a_panel_in_front_hides_the_board_and_is_pointed_at() {
        let (mut app, square, hand) = app();
        let panel = app
            .world_mut()
            .spawn((
                Panel {
                    size: Vec2::splat(0.3),
                    pixels: UVec2::splat(300),
                    scale: 1.0,
                    image: Handle::default(),
                },
                Transform::from_xyz(0.0, 0.0, -0.7),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        // Its place in the world is worked out at the end of a frame.
        app.update();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        assert!(app.world().resource::<Seen>().over.is_empty());
        let p = pointer(&mut app, hand);
        assert!((p.hit.unwrap() - 0.7).abs() < 1e-4);
        assert_eq!(p.on_panel.as_ref().unwrap().position, Vec2::splat(150.0));
        // Hidden, it is not there: the square is pointed at again.
        app.world_mut()
            .entity_mut(panel)
            .insert(InheritedVisibility::HIDDEN);
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().over, vec![square]);
        assert!(pointer(&mut app, hand).on_panel.is_none());
    }

    #[test]
    fn what_is_drawn_over_everything_takes_the_beam_though_it_is_further_off() {
        let (mut app, square, hand) = app();
        // A panel nearer than the square, and behind both a target and a grip drawn over
        // everything: the beam takes the target, and the click is its.
        app.world_mut().spawn((
            Panel {
                size: Vec2::splat(0.3),
                pixels: UVec2::splat(300),
                scale: 1.0,
                image: Handle::default(),
            },
            Transform::from_xyz(0.0, 0.0, -0.7),
            InheritedVisibility::VISIBLE,
        ));
        let target = app
            .world_mut()
            .spawn((
                Target {
                    size: Vec2::splat(0.1),
                },
                Transform::from_xyz(0.0, 0.0, -1.5),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().over, vec![target]);
        let p = pointer(&mut app, hand);
        assert!((p.hit.unwrap() - 1.5).abs() < 1e-4);
        assert!(!p.on_panel() && p.on_grip().is_none());
        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        pointer(&mut app, hand).squeeze(0.0);
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().clicks, vec![target]);

        // A grip drawn over everything, beside the target: held, and no click.
        let grip = app
            .world_mut()
            .spawn((
                Grip {
                    size: Vec2::splat(0.1),
                },
                OnTop,
                Transform::from_xyz(0.3, 0.0, -1.5),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        *app.world_mut().get_mut::<Transform>(hand).unwrap() =
            Transform::default().looking_at(Vec3::new(0.3, 0.0, -1.5), Vec3::Y);
        settle(&mut app);
        assert_eq!(pointer(&mut app, hand).on_grip(), Some(grip));
        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        assert_eq!(pointer(&mut app, hand).holding(), Some(grip));
        pointer(&mut app, hand).squeeze(0.0);
        settle(&mut app);
        assert_eq!(app.world().resource::<Seen>().clicks, vec![target]);

        // Hidden, they are not there: the panel in front of the square is pointed at again.
        for hidden in [target, grip] {
            app.world_mut()
                .entity_mut(hidden)
                .insert(InheritedVisibility::HIDDEN);
        }
        *app.world_mut().get_mut::<Transform>(hand).unwrap() = Transform::IDENTITY;
        settle(&mut app);
        assert!(pointer(&mut app, hand).on_panel());
        let _ = square;
    }

    #[test]
    fn a_pull_on_a_grip_holds_it_until_let_go_and_clicks_nothing() {
        let (mut app, square, hand) = app();
        let grip = app
            .world_mut()
            .spawn((
                Grip {
                    size: Vec2::splat(0.1),
                },
                Transform::from_xyz(0.0, 0.0, -0.6),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        assert!(
            app.world().resource::<Seen>().over.is_empty(),
            "it hides the square"
        );
        let p = pointer(&mut app, hand);
        assert_eq!(p.on_grip(), Some(grip));
        assert!((p.hit.unwrap() - 0.6).abs() < 1e-4);
        assert_eq!(p.holding(), None);

        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        assert_eq!(pointer(&mut app, hand).holding(), Some(grip));
        // Held, it stays held wherever the pointer goes.
        *app.world_mut().get_mut::<Transform>(hand).unwrap() =
            Transform::from_rotation(Quat::from_rotation_y(0.4));
        settle(&mut app);
        assert_eq!(pointer(&mut app, hand).holding(), Some(grip));
        pointer(&mut app, hand).squeeze(0.0);
        settle(&mut app);
        assert_eq!(pointer(&mut app, hand).holding(), None);
        assert!(app.world().resource::<Seen>().clicks.is_empty());

        // A trigger already down when it comes onto a grip holds nothing.
        *app.world_mut().get_mut::<Transform>(hand).unwrap() =
            Transform::from_rotation(Quat::from_rotation_y(1.2));
        settle(&mut app);
        pointer(&mut app, hand).squeeze(1.0);
        settle(&mut app);
        *app.world_mut().get_mut::<Transform>(hand).unwrap() = Transform::IDENTITY;
        settle(&mut app);
        assert_eq!(pointer(&mut app, hand).holding(), None);
        let _ = square;
    }

    #[test]
    fn a_pointer_scrolls_only_what_it_points_at_on_a_panel() {
        let (mut app, _square, hand) = app();
        pointer(&mut app, hand).tracked = true;
        settle(&mut app);
        // At the board: no scrolling, and none kept for later.
        pointer(&mut app, hand).scroll(2.0);
        app.update();
        assert_eq!(pointer(&mut app, hand).scrolling, 0.0);
        let scrolls = app
            .world()
            .resource::<Messages<PointerInput>>()
            .iter_current_update_messages()
            .filter(|m| matches!(m.action, PointerAction::Scroll { .. }))
            .count();
        assert_eq!(scrolls, 0);
        // On a panel, it is the pointer's scrolling.
        pointer(&mut app, hand).on_panel = Some(nowhere());
        pointer(&mut app, hand).scroll(1.5);
        app.world_mut().run_system_once(feed).unwrap();
        let ys: Vec<f32> = app
            .world()
            .resource::<Messages<PointerInput>>()
            .iter_current_update_messages()
            .filter_map(|m| match m.action {
                PointerAction::Scroll { y, .. } => Some(y),
                _ => None,
            })
            .collect();
        assert_eq!(ys, vec![1.5]);
    }

    #[test]
    fn a_pointer_that_drags_a_slider_stays_on_its_panel() {
        let at = |x: f32, wide: u32| Location {
            target: NormalizedRenderTarget::None {
                width: wide,
                height: 9,
            },
            position: Vec2::new(x, 5.0),
        };
        let (here, before, other) = (at(40.0, 9), at(30.0, 9), at(40.0, 7));
        // Dragging or not, where it points; past the panel, only a drag holds it there.
        for drags in [false, true] {
            let now = place(Some(&here), Some(&before), drags);
            assert_eq!(now.as_ref(), Some(&here));
        }
        assert_eq!(place(None, Some(&before), false), None);
        assert_eq!(place(None, Some(&before), true).as_ref(), Some(&before));
        // Over another panel, it is on that one, but for what it drags.
        let on_other = |drags| place(Some(&other), Some(&before), drags);
        assert_eq!(on_other(false).as_ref(), Some(&other));
        assert_eq!(on_other(true).as_ref(), Some(&before));
        assert_eq!(place(None, None, true), None);
    }

    #[test]
    fn a_bead_lies_where_a_ray_meets_the_table_and_nowhere_on_the_interface() {
        let mut p = RayPointer {
            tracked: true,
            ..default()
        };
        assert_eq!(bead_at(&p, 1.0), None, "it meets nothing");
        for on in [Meets::Board, Meets::Table] {
            p.meets_for_test(on, Some(0.8));
            assert_eq!(bead_at(&p, 1.0), Some(Vec3::NEG_Z * 0.8));
        }
        // From a hand in a room drawn half as large, it is as far off in the world.
        assert_eq!(bead_at(&p, 0.5), Some(Vec3::NEG_Z * 1.6));
        // A ray that comes out of a fingertip meets it on its own way.
        p.comes_from(Vec3::new(0.02, 0.01, 0.0), 0.06, &Transform::IDENTITY);
        let at = bead_at(&p, 1.0).unwrap();
        assert!(at.distance(Vec3::new(0.02, 0.01, -0.74)) < 1e-6, "{at}");
        p.shown_otherwise = true;
        assert_eq!(bead_at(&p, 1.0), None);
        p.shown_otherwise = false;
        p.meets_for_test(Meets::Interface, Some(0.8));
        assert_eq!(bead_at(&p, 1.0), None, "a button lights up by itself");
    }

    #[test]
    fn what_a_ray_meets_is_told_apart() {
        let (mut app, square, hand) = app();
        let meets = |app: &mut App| {
            settle(app);
            pointer(app, hand).meets()
        };
        assert_eq!(meets(&mut app), Meets::Nothing, "not tracked");
        pointer(&mut app, hand).tracked = true;
        assert_eq!(meets(&mut app), Meets::Table);
        app.world_mut().entity_mut(square).insert(Spot("a1".into()));
        assert_eq!(meets(&mut app), Meets::Board);
        assert_eq!(pointer(&mut app, hand).figure(), None, "a bare space");
        // A part of a figure a hand may take is that figure.
        let bowl = app.world_mut().spawn((
            Transform::default(),
            Graspable {
                cell: String::new(),
                lifts: None,
                foot: Vec3::ZERO,
                top: Vec3::Y * 0.1,
            },
        ));
        let bowl = bowl.id();
        app.world_mut().entity_mut(square).insert(ChildOf(bowl));
        assert_eq!(meets(&mut app), Meets::Board);
        assert_eq!(pointer(&mut app, hand).figure(), Some(bowl));
        // What hangs from something of the interface is that.
        let slate = app.world_mut().spawn((OfInterface, Transform::default()));
        let slate = slate.id();
        app.world_mut()
            .entity_mut(square)
            .remove::<Spot>()
            .insert(ChildOf(slate));
        assert_eq!(meets(&mut app), Meets::Interface);
        assert_eq!(pointer(&mut app, hand).figure(), None);
        pointer(&mut app, hand).aims = Aims::Nothing;
        assert_eq!(meets(&mut app), Meets::Nothing);
    }

    /// A button a beam is on is lit as one under the mouse is, and the mouse is told of nothing.
    #[test]
    fn what_a_beam_is_on_is_hovered_as_under_the_mouse() {
        use bevy::picking::hover::Hovered;
        let (mut app, square, pointer) = app();
        app.world_mut().spawn(PointerId::Mouse);
        app.world_mut()
            .entity_mut(square)
            .insert(Hovered::default());
        #[derive(Resource, Default)]
        struct Mouse(usize);
        app.init_resource::<Mouse>()
            .add_observer(|e: On<PointerOver>, mut told: ResMut<Mouse>| {
                told.0 += usize::from(e.pointer.id == PointerId::Mouse);
            });
        let hovered = |app: &App| app.world().get::<Hovered>(square).unwrap().get();
        let tracked = |app: &mut App, is: bool| {
            let mut beam = app.world_mut().get_mut::<RayPointer>(pointer).unwrap();
            beam.tracked = is;
            for _ in 0..4 {
                app.update();
            }
        };
        tracked(&mut app, true);
        assert!(hovered(&app));
        tracked(&mut app, false);
        assert!(!hovered(&app));
        assert_eq!(app.world().resource::<Mouse>().0, 0);
    }

    #[test]
    fn a_ray_ends_on_what_stands_out_of_a_panel_and_is_on_what_it_is_seen_to_be_on() {
        let panel = Panel {
            size: Vec2::ONE,
            pixels: UVec2::splat(100),
            scale: 1.0,
            image: default(),
        };
        let place = GlobalTransform::IDENTITY;
        let relief = Relief(vec![
            (Rect::new(40.0, 40.0, 60.0, 60.0), 0.1),
            (Rect::new(45.0, 45.0, 55.0, 55.0), 0.2),
        ]);
        let meets = |from: Vec3, to: Vec3| {
            let ray = Ray3d::new(from, Dir3::new(to - from).unwrap());
            meets(ray, &place, &panel, Some(&relief)).map(|(far, at)| (far, at.round()))
        };
        let ahead = |x: f32| meets(Vec3::new(x, 0.0, 1.0), Vec3::new(x, 0.0, 0.0)).unwrap();
        assert!((ahead(0.0).0 - 0.8).abs() < 1e-5, "the highest");
        assert!((ahead(0.08).0 - 0.9).abs() < 1e-5);
        assert!((ahead(0.3).0 - 1.0).abs() < 1e-5, "the face itself");
        // From the side it is on the front it meets, not on what is drawn behind that.
        let aslant = meets(Vec3::new(1.0, 0.0, 1.1), Vec3::new(0.08, 0.0, 0.1)).unwrap();
        assert_eq!(aslant.1, Vec2::new(58.0, 50.0));
        assert_eq!(
            meets(Vec3::new(2.0, 0.0, 1.0), Vec3::new(2.0, 0.0, 0.0)),
            None
        );
    }
}
