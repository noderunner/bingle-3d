//! Moving figures by hand. While the player may pick a figure up to put it somewhere (`picks::lifts`), each
//! controller of a headset is a hand that floats before it, in place of its beam, and the figures are taken
//! hold of with that.
//!
//! - **The hand** ([`GraspHand`]) is a model of ours (`assets/models/grab_hand.glb`), half as large as a real
//!   one and of smoked glass (`grasp/hand.wesl`), bound to its joints here (`grasp/skeleton.rs`). It goes ahead
//!   of the controller, and further ahead the further that is held out ([`stretched`]), so that the whole board
//!   is within reach of somebody who sits.
//! - **It is drawn to a figure near it** ([`nearest`]): from a little way off it leans to it, nearer it goes on
//!   it, about its upper part and from the player's own side ([`beside`]), so that the figure is seen past it;
//!   and it stays there until the player's hand is well away, or clearly nearer to another. The figure it is on
//!   glows brighter. What may be taken hold of is the board's to say ([`Graspable`]).
//! - **The grip closed on a figure picks it up** ([`grip`]): it makes the gestures a click on it does and begins
//!   a drag (`drag::Press::grasped`), so that everything that knows of a drag knows of this one. From then on it
//!   goes with the hand, turned and tilted with it ([`InHand`]); only its drawing does: before anything else
//!   runs it is back where it stands, as with a breach's trembling. A trigger does what a grip does, for a
//!   controller whose grip does something else. The controller is felt once as it takes hold.
//! - **What is under the figure** is what the controller's pointer is over (`ray_pointer::Aims::Under`), so the
//!   board shows what it would for the mouse there; and where it may be put down, the area itself lights up in
//!   the player's paint (`grasp/ground.wesl`).
//! - **The grip opened puts it down**, as letting go of any drag does: where it may go it goes, from where it was
//!   held ([`Released`]), and anywhere else it is back where it stood.
//!
//! What was moved is told on a slate past the board's far edge (`moved_slate.rs`). `--vr-hand` has one hand in
//! the window, for the mouse, to look at it there: it is where the mouse points, and the left button is its grip.
//!
//! [`stretched`], [`nearest`], [`beside`] and [`Hold`] have no Bevy systems in them.

mod skeleton;
pub mod told;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Affine3A;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;

use crate::appearance::Appearances;
use crate::aura::Aura;
use crate::board::{BoardRoot, Footing, Heights, Laid, PieceAt};
use crate::camera::{OrbitCamera, PointerOverUi};
use crate::drag::{Drag, Dragging, LetGoOf, Opened, Press};
use crate::escape_menu::{self, EscapeMenu};
use crate::highlight::Outline;
use crate::map_zoom::{Cut, MapDrawn, MapZoom};
use crate::net::api::{Gesture, PieceOnBoard};
use crate::net::{Net, WatchStatus};
use crate::panel_art::made_light;
use crate::play::{self, Hovering, LineAim, Outcome, PieceAim, SideAim, Spot, Stage};
use crate::ray_pointer::{Aims, Pulse, RayPointer, RayPointerPlugin};
use crate::stone_slate::Eyes;

pub use skeleton::Side;

/// The model, and the shaders: compiled in, as every file the scene uses is.
const MODEL: &str = "models/grab_hand.glb";
const HAND_SHADER: &str = "shaders/grasp_hand.wesl";
const GROUND_SHADER: &str = "shaders/grasp_ground.wesl";

/// How large the hand is against a real one.
const SIZE: f32 = 0.5;
/// Where what it holds is from the controller, which points along its −z, and how far the hand dips there.
const AHEAD: Vec3 = Vec3::new(0.0, -0.012, -0.09);
const DIPS: f32 = 0.2;
/// Where the player's chest is under their eyes; how far off it a controller is before the hand goes further
/// than it, over the table; how much further, for how far it is beyond that; and the furthest.
const CHEST: f32 = 0.25;
const AT_EASE: f32 = 0.38;
const FURTHER: f32 = 4.0;
const FURTHEST: f32 = 0.5;

/// From how near the hand goes on a figure, how far it is let go before it leaves it, how much nearer another
/// has to be to have it instead, and from how far off it leans to one, and how much.
const REACH: f32 = 0.048;
const KEEP: f32 = 0.07;
const NEARER: f32 = 0.7;
const LEANS_FROM: f32 = 0.095;
const LEANS: f32 = 0.35;
/// What is over a figure's head is near it still, and a height counts for less than the way across: a hand
/// is held over the figures.
const OVER_HEAD: f32 = 0.025;
const HEIGHT_COUNTS: f32 = 0.6;

/// Where on a figure it is, up from its foot; how far it is turned in towards it from the player's own side,
/// and how far its back is raised at the fingers: its wrist is low then, beside the figure and not over it.
const ABOUT: f32 = 0.8;
const TURNED_IN: f32 = 0.7;
const RAISED: f32 = 0.2;

/// How fast it comes to where it goes, closes, and appears: the share of the way left that goes in a second is
/// e to the minus this.
const COMES: f32 = 20.0;
const CLOSES: f32 = 24.0;
const APPEARS: f32 = 14.0;
/// How far it is closed with nothing near, leaning to a figure, on one, and holding it.
const OPEN: f32 = 0.12;
const NEAR: f32 = 0.4;
const ON: f32 = 0.8;
const SHUT: f32 = 1.0;

/// How long after its grip closed a hand that comes onto a figure still takes hold of it, in seconds.
const JUST_CLOSED: f32 = 0.2;
/// How far over the ground a figure is kept in the hand, in metres, and from how high over it what is under it
/// is looked for.
const CLEAR: f32 = 0.004;
const FROM_ABOVE: f32 = 0.25;
/// What the controller does as it takes hold.
const FELT: (f32, f32) = (0.6, 0.035);
/// How long the hands stay once there is nothing to take hold of: the server is asked about each move.
const LINGERS: f32 = 0.35;

/// How much brighter the figure the hand is on glows, and how much wider.
const BRIGHTER: f32 = 1.9;
const WIDER: f32 = 1.5;

/// How fast the light comes over the ground, and goes.
const LIGHTS: f32 = 3.2;
const DIMS: f32 = 6.0;
/// How far over the ground it lies.
const LIFT: f32 = 0.0006;

pub struct GraspPlugin {
    /// `--vr-hand`: a hand in the window, for the mouse.
    pub preview: bool,
}

/// Whether the hands are out, in place of the beams.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Hands {
    out: bool,
    /// How long there has been nothing to take hold of.
    idle: f32,
    /// One of them is the mouse's.
    mouse: bool,
    paint: LinearRgba,
}

impl Hands {
    /// Whether the mouse is a hand now, and nothing else on the board.
    pub fn has_mouse(&self) -> bool {
        self.mouse && self.out
    }
}

/// A figure that may be picked up to be put somewhere, as the board says: where it stands, the gestures a click
/// on it makes, and where on its model its foot and its top are.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Graspable {
    pub cell: String,
    pub gestures: Vec<Gesture>,
    pub foot: f32,
    pub top: f32,
}

/// Where a hand is: the place between its tips, and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub at: Vec3,
    pub turn: Quat,
}

impl Default for Hold {
    fn default() -> Self {
        Hold {
            at: Vec3::ZERO,
            turn: Quat::IDENTITY,
        }
    }
}

impl Hold {
    /// How far from this one `to` is, as what [`Hold::moved`] puts on it.
    fn to(self, to: Hold) -> Hold {
        Hold {
            at: to.at - self.at,
            turn: to.turn * self.turn.inverse(),
        }
    }

    fn moved(self, by: Hold) -> Hold {
        Hold {
            at: self.at + by.at,
            turn: by.turn * self.turn,
        }
    }

    fn share(self, to: Hold, share: f32) -> Hold {
        Hold {
            at: self.at.lerp(to.at, share),
            turn: self.turn.slerp(to.turn, share),
        }
    }

    fn affine(self) -> Affine3A {
        Affine3A::from_rotation_translation(self.turn, self.at)
    }

    /// Where the model is for it, `shown` so far.
    fn model(self, side: Side, shown: f32) -> Transform {
        let grown = SIZE * shown.max(1e-3);
        // Where the tips meet, whether they do now or not: closing does not move it.
        let held = skeleton::between_tips(side, 1.0) * grown;
        Transform {
            translation: self.at - self.turn * held,
            rotation: self.turn,
            scale: Vec3::splat(grown),
        }
    }
}

/// A figure within a hand's reach, in the world: its foot and its top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    pub entity: Entity,
    pub foot: Vec3,
    pub top: Vec3,
}

/// Where the hand is for a controller at `at`, with the player's chest at `chest`: ahead of it, and the further
/// the controller is held out, the further beyond it, along the table.
pub fn stretched(at: Transform, chest: Option<Vec3>) -> Hold {
    let ahead = at.translation + at.rotation * AHEAD;
    let further = chest.map_or(Vec3::ZERO, |chest| {
        let out = (ahead - chest).with_y(0.0);
        let beyond = (out.length() - AT_EASE).max(0.0);
        out.normalize_or_zero() * (FURTHER * beyond * beyond).min(FURTHEST)
    });
    Hold {
        at: ahead + further,
        turn: at.rotation * Quat::from_rotation_x(-DIPS),
    }
}

/// How far a hand at `at` is from a figure: from the line up its middle, which goes on a little over its head,
/// a height counting for less than the way across.
fn off(at: Vec3, figure: &Figure) -> f32 {
    let up = figure.top - figure.foot;
    let tall = up.length().max(1e-4);
    let way = up / tall;
    let along = (at - figure.foot)
        .dot(way)
        .clamp(tall * 0.3, tall + OVER_HEAD);
    let away = at - (figure.foot + way * along);
    Vec3::new(away.x, away.y * HEIGHT_COUNTS, away.z).length()
}

/// The figure a hand at `at` is near, how far off it, and whether the hand goes on it: the nearest, but that the
/// one it is `on` keeps it for longer and is only left for one that is clearly nearer.
pub fn nearest(at: Vec3, on: Option<Entity>, figures: &[Figure]) -> Option<(Figure, f32, bool)> {
    let far = |f: &Figure| off(at, f);
    let first = figures
        .iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map(|f| (*f, far(f)))?;
    let kept = figures
        .iter()
        .find(|f| Some(f.entity) == on)
        .map(|f| (*f, far(f)))
        .filter(|(_, d)| *d <= KEEP);
    match kept {
        Some((figure, d)) if first.1 > d * NEARER => Some((figure, d, true)),
        _ => (first.1 <= LEANS_FROM).then_some((first.0, first.1, first.1 <= REACH)),
    }
}

/// How a hand is on a figure for the player's `eyes`: about its upper part, reaching to it from the hand's own
/// side, its wrist low, so that they look past the hand at the figure.
pub fn beside(figure: &Figure, eyes: Vec3, side: Side) -> Hold {
    let to = (figure.foot - eyes).with_y(0.0);
    let to = if to.length() > 1e-3 { to } else { Vec3::NEG_Z };
    let ahead = Quat::from_rotation_y((-to.x).atan2(-to.z));
    Hold {
        at: figure.foot.lerp(figure.top, ABOUT),
        turn: ahead
            * Quat::from_rotation_y(TURNED_IN * side.sign())
            * Quat::from_rotation_x(RAISED),
    }
}

/// A controller that is a hand while the hands are out, on the entity of its `RayPointer`.
#[derive(Component, Debug)]
pub struct GraspHand {
    side: Side,
    /// Whether its grip is closed (or its trigger), as whoever reads the controller says.
    pub closed: bool,
    /// How long ago that was, until something is taken hold of or it opens.
    closing: Option<f32>,
    /// The figure it is on, and the one it holds.
    on: Option<Entity>,
    holds: Option<Entity>,
    /// How far it is drawn from where the controller has it, and how far it was as it took hold.
    aside: Hold,
    kept: Hold,
    bent: f32,
    shown: f32,
    now: Hold,
}

impl GraspHand {
    pub fn new(side: Side) -> Self {
        GraspHand {
            side,
            closed: false,
            closing: None,
            on: None,
            holds: None,
            aside: Hold::default(),
            kept: Hold::default(),
            bent: OPEN,
            shown: 0.0,
            now: Hold::default(),
        }
    }

    /// Whether it is on a figure or holds one, and its grip is that one's and nobody else's.
    pub fn is_busy(&self) -> bool {
        self.on.is_some() || self.holds.is_some()
    }

    /// Whether it holds a figure.
    pub fn holds(&self) -> bool {
        self.holds.is_some()
    }
}

/// A figure in a hand: how it lies in it, once that is known, where it is drawn in the board's own space, and
/// what it is put back to before anything else runs.
#[derive(Component, Debug)]
pub struct InHand {
    hand: Entity,
    lies: Option<Affine3A>,
    /// Its foot under its middle, on its model.
    foot: f32,
    world: Transform,
    drawn: Option<Transform>,
    own: Option<Transform>,
}

/// A figure let go of: where on the board it was held, in the board's own space, and where it goes, if not back.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct Released {
    pub figure: Entity,
    pub piece: PieceOnBoard,
    pub to: Option<String>,
    pub from: Transform,
}

/// What a figure glowed in before a hand came on it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Reached(Aura);

impl Plugin for GraspPlugin {
    fn build(&self, app: &mut App) {
        let embedded = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, source) in [
            (HAND_SHADER, include_bytes!("grasp/hand.wesl").as_slice()),
            (
                GROUND_SHADER,
                include_bytes!("grasp/ground.wesl").as_slice(),
            ),
        ] {
            embedded.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                source,
            );
        }
        if !app.is_plugin_added::<RayPointerPlugin>() {
            app.add_plugins(RayPointerPlugin);
        }
        app.add_plugins((
            crate::moved_slate::MovedSlatePlugin,
            MaterialPlugin::<HandMaterial>::default(),
            MaterialPlugin::<GroundMaterial>::default(),
        ))
        .init_resource::<Model>()
        .add_systems(Update, (give_models, light_ground.after(Laid)));
        add_systems(app);
        app.add_systems(
            PostUpdate,
            show_hands.after(feel).before(TransformSystems::Propagate),
        );
        if self.preview {
            app.insert_resource(Hands {
                mouse: true,
                ..default()
            })
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((
                    MouseHand,
                    GraspHand::new(Side::Right),
                    RayPointer::bundle(8),
                ));
            })
            .add_systems(PreUpdate, point_with_mouse);
        }
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<Hands>()
        .init_resource::<Drag>()
        .add_message::<Released>()
        .add_message::<Opened>()
        .add_message::<LetGoOf>()
        .add_message::<Pulse>()
        .add_systems(First, unhold.before(crate::map_zoom::unfit))
        .add_systems(
            Update,
            (
                (come_out, grip).chain().before(Dragging),
                release.after(Dragging).before(Laid),
                brighten.after(Laid),
            ),
        )
        .add_systems(
            PostUpdate,
            (feel, hold)
                .chain()
                .after(MapDrawn)
                .before(TransformSystems::Propagate),
        );
}

/// The hands come out while there is a figure to take hold of, or one is held, and stay a moment longer: from
/// one figure put down to the next the server is asked.
fn come_out(
    mut hands: ResMut<Hands>,
    (watch, appearances): (Res<WatchStatus>, Option<Res<Appearances>>),
    menu: Option<Res<EscapeMenu>>,
    figures: Query<(), With<Graspable>>,
    all: Query<&GraspHand>,
    time: Res<Time>,
    mut hovering: ResMut<Hovering>,
) {
    let some = !figures.is_empty() || all.iter().any(|h| h.holds.is_some());
    let asking = (watch.turn.as_ref()).is_some_and(|t| t.stage == Stage::Asking);
    let mut next = *hands;
    next.idle = match some {
        true => 0.0,
        // As long as the server takes, but not for ever.
        false if asking => (hands.idle + time.delta_secs()).min(LINGERS * 0.9),
        false => hands.idle + time.delta_secs(),
    };
    next.out = escape_menu::closed(menu.as_deref()) && (some || hands.out && next.idle < LINGERS);
    if watch.is_changed()
        && let (Some(table), Some(appearances)) = (&watch.table, appearances)
        && let Some(seat) = table.yours()
    {
        next.paint = made_light(appearances.seat_paint(&table.info.id, &seat.color, seat.seat));
    }
    if next.out && !hands.out && hands.mouse {
        // What the mouse was over is not what the hand is over.
        hovering.0 = None;
    }
    hands.set_if_neq(next);
}

/// Takes hold of the figure a hand is on as its grip closes, and tells of its opening. A hand whose figure the
/// turn no longer has in hand lets go of it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn grip(
    mut commands: Commands,
    net: Res<Net>,
    hands: Res<Hands>,
    time: Res<Time>,
    mut watch: ResMut<WatchStatus>,
    mut drag: ResMut<Drag>,
    mut all: Query<(Entity, &PointerId, &RayPointer, &mut GraspHand)>,
    figures: Query<(&Graspable, Option<&Children>)>,
    pickables: Query<(), With<Pickable>>,
    (mut opened, mut pulses): (MessageWriter<Opened>, MessageWriter<Pulse>),
) {
    for (entity, id, pointer, mut hand) in &mut all {
        let closed = hand.closed && pointer.tracked;
        if hand.holds.is_some() {
            if !closed {
                opened.write(Opened(*id));
            }
            continue;
        }
        let closing = match (closed, hand.closing) {
            // Closed and not opened since: it has done what it does.
            (true, Some(since)) => Some(since + time.delta_secs()),
            (true, None) => Some(0.0),
            (false, _) => None,
        };
        if hand.closing != closing {
            hand.closing = closing;
        }
        let Some(on) = hand
            .on
            .filter(|_| hands.out && closing.is_some_and(|since| since <= JUST_CLOSED))
        else {
            continue;
        };
        let Ok((figure, children)) = figures.get(on) else {
            continue;
        };
        if drag.pressed() {
            continue;
        }
        let before = watch.turn.clone();
        let aim = PieceAim(Some((figure.cell.clone(), figure.gestures.clone())));
        let nothing = (&SideAim::default(), &LineAim::default(), &aim);
        hand.closing = Some(f32::MAX);
        if play::click_at(&net, &mut watch, nothing, &figure.cell) == Outcome::Ignored {
            continue;
        }
        drag.0 = Some(Press::grasped(*id, figure.cell.clone(), before));
        hand.holds = Some(on);
        hand.on = None;
        // Out of the pointer's way, with its parts: what is under it is what the pointer is over.
        commands.entity(on).insert((
            InHand {
                hand: entity,
                lies: None,
                foot: figure.foot,
                world: Transform::IDENTITY,
                drawn: None,
                own: None,
            },
            Pickable::IGNORE,
        ));
        for part in children.into_iter().flatten() {
            if pickables.contains(*part) {
                commands.entity(*part).insert(Pickable::IGNORE);
            }
        }
        pulses.write(Pulse {
            pointer: *id,
            strength: FELT.0,
            seconds: FELT.1,
        });
    }
}

/// Lets go of a figure once the drag it was is over, however it ended: it is where the hand had it, and goes on
/// from there to where it stands now (`hand::carry`), or to where the turn puts it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn release(
    mut commands: Commands,
    drag: Res<Drag>,
    zoom: Option<Res<MapZoom>>,
    mut let_go: MessageReader<LetGoOf>,
    mut all: Query<(&PointerId, &mut GraspHand)>,
    mut figures: Query<(Entity, &PieceAt, &InHand, &mut Transform, Option<&Children>)>,
    pickables: Query<(), With<Pickable>>,
    mut released: MessageWriter<Released>,
) {
    let told: Vec<LetGoOf> = let_go.read().cloned().collect();
    for (entity, piece, held, mut at, children) in &mut figures {
        let hand = all.get_mut(held.hand).ok();
        let id = hand.as_ref().map(|(id, _)| **id);
        let still = (drag.0.as_ref()).is_some_and(|p| p.grasped && Some(p.pointer) == id);
        if still {
            continue;
        }
        if let Some((_, mut hand)) = hand {
            hand.holds = None;
        }
        if let Some(drawn) = held.drawn {
            *at = drawn;
            if let Some(zoom) = &zoom {
                at.translation = zoom.to_map(held.world.translation);
            }
        }
        commands
            .entity(entity)
            .remove::<InHand>()
            .insert(Pickable::default());
        for part in children.into_iter().flatten() {
            if pickables.contains(*part) {
                commands.entity(*part).insert(Pickable::default());
            }
        }
        let to = told
            .iter()
            .find(|l| Some(l.pointer) == id)
            .and_then(|l| l.to.clone());
        released.write(Released {
            figure: entity,
            piece: piece.piece.clone(),
            to,
            from: *at,
        });
    }
    // One whose figure is gone holds nothing.
    for (_, mut hand) in &mut all {
        if hand.holds.is_some_and(|f| !figures.contains(f)) && !drag.is_grasped() {
            hand.holds = None;
        }
    }
}

/// The figure a hand is on glows brighter, and as it did once the hand has left it.
fn brighten(
    mut commands: Commands,
    all: Query<&GraspHand>,
    figures: Query<(Entity, &Aura, Option<&Reached>), With<PieceAt>>,
    left: Query<Entity, (With<Reached>, Without<Aura>)>,
) {
    for entity in &left {
        commands.entity(entity).remove::<Reached>();
    }
    for (entity, aura, was) in &figures {
        let on = all.iter().any(|h| h.on == Some(entity));
        let bright = |aura: Aura| Aura {
            width: aura.width * WIDER,
            color: (aura.color * BRIGHTER).with_w(aura.color.w),
            ..aura
        };
        match (on, was) {
            // Given another meanwhile, it glows in that.
            (true, was) if was.is_none_or(|w| bright(w.0) != *aura) => {
                commands
                    .entity(entity)
                    .insert((Reached(*aura), bright(*aura)));
            }
            (false, Some(was)) => {
                if bright(was.0) == *aura {
                    commands.entity(entity).insert(was.0);
                }
                commands.entity(entity).remove::<Reached>();
            }
            _ => {}
        }
    }
}

/// The board as a hand reads it: how high what stands on it stands, there and in the world.
#[derive(SystemParam)]
struct Board<'w, 's> {
    roots: Query<'w, 's, (Entity, &'static Footing, &'static Heights), With<BoardRoot>>,
    zoom: Option<Res<'w, MapZoom>>,
}

/// Where each hand is now, what it is near, and where what it holds is: worked out once everything on the map is
/// where it is drawn, and drawn in the same frame, so that nothing in the hand lags behind it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn feel(
    places: TransformHelper,
    eyes: Eyes,
    hands: Res<Hands>,
    (time, hovering): (Res<Time>, Res<Hovering>),
    board: Board,
    figures: Query<(Entity, &Graspable)>,
    parents: Query<&ChildOf>,
    mut all: Query<(Entity, &mut GraspHand, &mut RayPointer, Has<MouseHand>)>,
    mut held: Query<(Entity, &mut InHand)>,
) {
    let part = |rate: f32| 1.0 - (-rate * time.delta_secs()).exp();
    let eyes = eyes.at().map(|e| e.translation);
    let near: Vec<Figure> = figures
        .iter()
        .filter_map(|(entity, figure)| {
            let at = places.compute_global_transform(entity).ok()?;
            let foot = at.transform_point(Vec3::Y * figure.foot);
            let seen = board.zoom.as_ref().is_none_or(|z| z.is_seen(foot));
            seen.then(|| Figure {
                entity,
                foot,
                top: at.transform_point(Vec3::Y * figure.top),
            })
        })
        .collect();
    let taken: Vec<(Entity, Option<Entity>)> =
        all.iter().map(|(e, h, ..)| (e, h.on.or(h.holds))).collect();
    for (entity, mut hand, mut pointer, mouse) in &mut all {
        let out = hands.out && pointer.tracked;
        let shown = hand.shown + (f32::from(u8::from(out)) - hand.shown) * part(APPEARS);
        let shown = if !out && shown < 0.01 { 0.0 } else { shown };
        if hand.shown != shown {
            hand.shown = shown;
        }
        let Ok(at) = places.compute_global_transform(entity) else {
            continue;
        };
        let chest = eyes.filter(|_| !mouse).map(|e| e - Vec3::Y * CHEST);
        let free = stretched(at.compute_transform(), chest);
        if !out {
            if hand.on.is_some() || pointer.aims != Aims::Ahead && !mouse {
                hand.on = None;
                pointer.aims = Aims::Ahead;
            }
            if shown > 0.0 {
                hand.now = free.moved(hand.aside);
            }
            continue;
        }
        let mut aims = if mouse {
            Aims::Nothing
        } else {
            Aims::PastBoard
        };
        let (aside, bent);
        if let Some((figure, mut held)) = hand.holds.and_then(|f| held.get_mut(f).ok()) {
            if held.lies.is_none() {
                // Taken hold of now: it stays where it is, however far the hand had come.
                hand.kept = hand.aside;
                held.lies = (places.compute_global_transform(figure).ok())
                    .map(|figure| free.moved(hand.kept).affine().inverse() * figure.affine());
            }
            let mut holds = free.moved(hand.kept);
            let mut world = held.lies.unwrap_or_default();
            world = holds.affine() * world;
            if let Ok((root, footing, heights)) = board.roots.single()
                && let Ok(root) = places.compute_global_transform(root)
            {
                // Never into the ground under it.
                let high = hovering.0.as_ref().map_or(0.0, |cell| heights.of(cell));
                let ground = root.transform_point(Vec3::Y * footing.surface).y + high;
                let foot = world.transform_point3(Vec3::Y * held.foot).y;
                let up = Vec3::Y * (ground + CLEAR - foot).max(0.0);
                holds.at += up;
                world.translation += Vec3A::from(up);
                let middle = Vec3::from(world.translation);
                aims = Aims::Under(middle.with_y(ground + FROM_ABOVE));
            }
            held.world = Transform::from_matrix(Mat4::from(world));
            let parent = parents.get(figure).ok();
            let parent = parent.and_then(|p| places.compute_global_transform(p.parent()).ok());
            let within = parent.map_or(Affine3A::IDENTITY, |p| p.affine().inverse()) * world;
            held.drawn = Some(Transform::from_matrix(Mat4::from(within)));
            hand.now = holds;
            aside = hand.kept;
            bent = SHUT;
        } else {
            let others: Vec<Entity> = taken
                .iter()
                .filter(|(other, _)| *other != entity)
                .filter_map(|(_, figure)| *figure)
                .collect();
            let free_figures: Vec<Figure> = near
                .iter()
                .filter(|f| !others.contains(&f.entity))
                .copied()
                .collect();
            let found = nearest(free.at, hand.on, &free_figures);
            let on = found.filter(|(.., on)| *on).map(|(f, ..)| f.entity);
            if hand.on != on {
                hand.on = on;
            }
            let to = found.map(|(figure, d, on)| {
                let there = free.to(beside(&figure, eyes.unwrap_or(free.at), hand.side));
                let share = if on {
                    1.0
                } else {
                    LEANS * (1.0 - (d - REACH) / (LEANS_FROM - REACH)).clamp(0.0, 1.0)
                };
                Hold::default().share(there, share)
            });
            if on.is_some() {
                aims = Aims::Nothing;
            }
            aside = hand.aside.share(to.unwrap_or_default(), part(COMES));
            bent = match (found, on) {
                (_, None) if hand.closed => SHUT,
                (_, Some(_)) => ON,
                (Some(_), None) => NEAR,
                (None, None) => OPEN,
            };
            hand.now = free.moved(aside);
        }
        hand.aside = aside;
        hand.bent += (bent - hand.bent) * part(CLOSES);
        if pointer.aims != aims {
            pointer.aims = aims;
        }
    }
}

/// Draws what is held where the hand has it.
fn hold(mut held: Query<(&mut InHand, &mut Transform)>) {
    for (mut held, mut at) in &mut held {
        if let Some(drawn) = held.drawn {
            held.own = Some(*at);
            *at = drawn;
        }
    }
}

/// Puts it back where it stands, before anything reads where that is.
fn unhold(mut held: Query<(&mut InHand, &mut Transform)>) {
    for (mut held, mut at) in &mut held {
        if let Some(own) = held.own.take() {
            *at = own;
        }
    }
}

/// The hand's model, as it is loaded, and its meshes bound for each hand.
#[derive(Resource, Default)]
struct Model(Option<[Handle<Mesh>; 2]>);

/// A hand's model: the hand it is of, its joints, and its materials.
#[derive(Component)]
struct HandModel {
    of: Entity,
    side: Side,
    joints: Vec<Entity>,
    glass: Handle<HandMaterial>,
    trim: Handle<HandMaterial>,
}

#[derive(Component)]
struct Modelled;

/// The hand's material: what its edges and its middle are, and how it is now.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct HandMaterial {
    #[uniform(0)]
    hand: HandUniform,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct HandUniform {
    rim: Vec4,
    body: Vec4,
    now: Vec4,
}

impl Material for HandMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(HAND_SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// The light over the ground a figure may be put down on.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GroundMaterial {
    #[uniform(0)]
    ground: GroundUniform,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct GroundUniform {
    paint: Vec4,
    under: Vec4,
}

impl Material for GroundMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(GROUND_SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Gives each hand its model once that is loaded, and takes it away with the hand.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn give_models(
    mut commands: Commands,
    mut model: ResMut<Model>,
    server: Option<Res<AssetServer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut materials: ResMut<Assets<HandMaterial>>,
    hands: Query<(Entity, &GraspHand), Without<Modelled>>,
    (all, models): (Query<(), With<GraspHand>>, Query<(Entity, &HandModel)>),
) {
    for (entity, of) in &models {
        if !all.contains(of.of) {
            commands.entity(entity).despawn();
        }
    }
    if hands.is_empty() {
        return;
    }
    let Some(server) = server else {
        return;
    };
    let parts = model
        .0
        .get_or_insert_with(|| {
            ["hand", "trim"].map(|part| crate::assets::load_part(&server, MODEL, part))
        })
        .clone();
    for (entity, hand) in &hands {
        let bound: Option<Vec<Mesh>> = parts
            .iter()
            .enumerate()
            .map(|(i, part)| skeleton::bound(meshes.get(part)?, hand.side, i == 0))
            .collect();
        // Not loaded yet: again next frame.
        let Some(bound) = bound else {
            return;
        };
        let rest = skeleton::rest(hand.side);
        let inverse: Vec<Mat4> = rest.iter().map(|at| Mat4::from_translation(-*at)).collect();
        let inverse_bindposes = binds.add(SkinnedMeshInverseBindposes::from(inverse));
        let root = commands
            .spawn((
                Name::new("Hand that takes hold"),
                Transform::from_scale(Vec3::splat(1e-3)),
                Visibility::Hidden,
            ))
            .id();
        let joints: Vec<Entity> = rest
            .iter()
            .map(|at| {
                let joint = (Transform::from_translation(*at), ChildOf(root));
                commands.spawn(joint).id()
            })
            .collect();
        let made: Vec<Handle<HandMaterial>> = bound
            .into_iter()
            .map(|mesh| {
                let material = materials.add(HandMaterial {
                    hand: HandUniform::default(),
                });
                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material.clone()),
                    SkinnedMesh {
                        inverse_bindposes: inverse_bindposes.clone(),
                        joints: joints.clone(),
                    },
                    // Its box is that of the hand held straight.
                    NoFrustumCulling,
                    (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
                    ChildOf(root),
                ));
                material
            })
            .collect();
        commands.entity(root).insert(HandModel {
            of: entity,
            side: hand.side,
            joints,
            glass: made[0].clone(),
            trim: made[1].clone(),
        });
        commands.entity(entity).insert(Modelled);
    }
}

/// What the hand's middle and the bands about its wrist are of, linear.
const SMOKE: Vec4 = Vec4::new(0.035, 0.04, 0.055, 1.0);
const BRASS: Vec4 = Vec4::new(0.55, 0.33, 0.10, 1.0);
const GILT: Vec4 = Vec4::new(1.0, 0.72, 0.30, 1.0);
/// How much its middle hides, with nothing near it and on a figure.
const HIDES: [f32; 2] = [0.62, 0.3];

/// Draws each hand where it is, as far closed as it is.
fn show_hands(
    hands: Res<Hands>,
    all: Query<&GraspHand>,
    models: Query<(Entity, &HandModel)>,
    mut places: Query<(&mut Transform, Option<&mut Visibility>)>,
    mut materials: ResMut<Assets<HandMaterial>>,
) {
    for (entity, model) in &models {
        let Ok(hand) = all.get(model.of) else {
            continue;
        };
        let Ok((mut at, visibility)) = places.get_mut(entity) else {
            continue;
        };
        let drawn = hand.shown > 0.0;
        if let Some(mut visibility) = visibility {
            visibility.set_if_neq(match drawn {
                true => Visibility::Inherited,
                false => Visibility::Hidden,
            });
        }
        if !drawn {
            continue;
        }
        *at = hand.now.model(model.side, hand.shown);
        for (joint, posed) in model
            .joints
            .iter()
            .zip(skeleton::posed(model.side, hand.bent))
        {
            if let Ok((mut at, _)) = places.get_mut(*joint) {
                at.set_if_neq(posed);
            }
        }
        // As clear as it is closed on something.
        let on = ((hand.bent - NEAR) / (ON - NEAR)).clamp(0.0, 1.0);
        let on = if hand.is_busy() { on } else { 0.0 };
        let hides = HIDES[0] + (HIDES[1] - HIDES[0]) * on;
        let now = Vec4::new(hand.shown, hides, on, 0.0);
        let paint = hands.paint.to_vec4() * 1.15;
        for (material, rim, body, now) in [
            (&model.glass, paint, SMOKE, now),
            (&model.trim, GILT, BRASS, now.with_y(hides.max(0.8))),
        ] {
            let wanted = HandUniform { rim, body, now };
            if (materials.get(material)).is_some_and(|m| m.hand != wanted)
                && let Some(mut material) = materials.get_mut(material)
            {
                material.hand = wanted;
            }
        }
    }
}

/// The light over an area, a child of it: how far it has come, and how strong it is.
#[derive(Component)]
struct GroundLight {
    come: f32,
    strong: f32,
    material: Handle<GroundMaterial>,
}

/// Lights the area under a figure in the hand where it may be put down there, from under it outwards, and lets
/// the light over any other go out.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn light_ground(
    mut commands: Commands,
    (hands, hovering, watch, time): (Res<Hands>, Res<Hovering>, Res<WatchStatus>, Res<Time>),
    held: Query<&InHand>,
    cells: Query<(Entity, &Spot, &Mesh3d, Option<&Cut>), (With<Outline>, Without<PieceAt>)>,
    mut lights: Query<(Entity, &ChildOf, &mut GroundLight)>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let under = held.iter().next().map(|h| h.world.translation.xz());
    let wanted = hovering.0.as_deref().filter(|at| {
        let stands =
            |t: &crate::table::Table| t.state.state.cells.get(*at).is_some_and(|s| !s.is_empty());
        under.is_some()
            && (watch.turn.as_ref())
                .is_some_and(|t| t.carries_to(at, watch.table.as_ref().is_some_and(stands)))
    });
    let mut lit: Vec<Entity> = Vec::new();
    for (entity, over, mut light) in &mut lights {
        let on = cells
            .get(over.parent())
            .is_ok_and(|(_, spot, ..)| Some(spot.0.as_str()) == wanted);
        let step = |rate: f32| rate * time.delta_secs();
        if on {
            lit.push(over.parent());
            light.come = (light.come + step(LIGHTS)).min(1.0);
            light.strong = (light.strong + step(DIMS)).min(1.0);
        } else {
            light.strong -= step(DIMS);
        }
        if light.strong <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if let Some(mut material) = materials.get_mut(&light.material) {
            // Quick at first, then slower.
            let come = 1.0 - (1.0 - light.come) * (1.0 - light.come);
            let at = under.unwrap_or(material.ground.under.xy());
            material.ground = GroundUniform {
                paint: hands.paint.to_vec4(),
                under: Vec4::new(at.x, at.y, come, light.strong),
            };
        }
    }
    let Some(wanted) = wanted else {
        return;
    };
    for (cell, _, mesh, cut) in cells
        .iter()
        .filter(|(e, spot, ..)| spot.0 == wanted && !lit.contains(e))
    {
        let material = materials.add(GroundMaterial {
            ground: GroundUniform::default(),
        });
        commands.spawn((
            Name::new(format!("Light over {wanted}")),
            GroundLight {
                come: 0.0,
                strong: 0.01,
                material: material.clone(),
            },
            Mesh3d(cut.map_or(&mesh.0, Cut::whole).clone()),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, LIFT, 0.0),
            Visibility::Visible,
            (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
            ChildOf(cell),
        ));
    }
}

/// The mouse as a hand (`--vr-hand`).
#[derive(Component)]
struct MouseHand;

/// How high over the board the mouse has its hand, and how much higher while that holds a figure.
const MOUSE_OVER: f32 = 0.03;
const MOUSE_LIFTS: f32 = 0.025;

/// The mouse's hand is over the board where the mouse points, held out from the camera, and its left button is
/// its grip.
fn point_with_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    roots: Query<(&GlobalTransform, &Footing), With<BoardRoot>>,
    over_ui: PointerOverUi,
    mut hands: Query<(&mut Transform, &mut RayPointer, &mut GraspHand), With<MouseHand>>,
) {
    let Ok((mut at, mut pointer, mut hand)) = hands.single_mut() else {
        return;
    };
    let found = (|| {
        let cursor = windows.single().ok()?.cursor_position()?;
        let (camera, eye) = cameras.iter().find(|(c, _)| c.is_active)?;
        let ray = camera.viewport_to_world(eye, cursor).ok()?;
        let (root, footing) = roots.single().ok()?;
        let lifts = if hand.holds() { MOUSE_LIFTS } else { 0.0 };
        let high = root.transform_point(Vec3::Y * footing.surface).y + MOUSE_OVER + lifts;
        let along = (high - ray.origin.y) / ray.direction.y;
        let to = (along > 0.0).then(|| ray.origin + *ray.direction * along)?;
        let (yaw, ..) = eye.rotation().to_euler(EulerRot::YXZ);
        let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.2);
        Some(Transform::from_translation(to - turn * AHEAD).with_rotation(turn))
    })();
    if pointer.tracked != found.is_some() {
        pointer.tracked = found.is_some();
    }
    if let Some(found) = found {
        *at = found;
    }
    let closed = buttons.pressed(MouseButton::Left) && (hand.closed || !over_ui.is_over_ui());
    if hand.closed != closed {
        hand.closed = closed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drag::DragPlugin;
    use crate::net::Request;
    use crate::net::api::{LegalSelection, Selections};
    use crate::play::Turn;
    use bevy::time::TimeUpdateStrategy;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn figure(world: &mut World, x: f32, tall: f32) -> Figure {
        Figure {
            entity: world.spawn_empty().id(),
            foot: Vec3::new(x, 0.0, 0.0),
            top: Vec3::new(x, tall, 0.0),
        }
    }

    #[test]
    fn a_hand_is_drawn_to_the_nearest_figure_and_stays_on_it_until_it_is_well_away() {
        let mut world = World::new();
        let all = [
            figure(&mut world, 0.0, 0.03),
            figure(&mut world, 0.06, 0.03),
        ];
        let [a, b] = all.map(|f| f.entity);
        let on = |x: f32, y: f32, was: Option<Entity>| {
            nearest(Vec3::new(x, y, 0.0), was, &all).map(|(f, _, on)| (f.entity, on))
        };
        // Beside it, or over its head: on it. Neither has to be touched.
        assert_eq!(on(-0.03, 0.02, None), Some((a, true)));
        assert_eq!(on(0.0, 0.09, None), Some((a, true)));
        assert_eq!(on(0.062, 0.03, None), Some((b, true)));
        // Further off it only leans to it, and further still it is free.
        assert_eq!(on(-0.07, 0.02, None), Some((a, false)));
        assert_eq!(on(-0.2, 0.02, None), None);
        assert_eq!(on(0.0, 0.3, None), None);
        // The one it is on keeps it from where it would not have had it, and half way to the next.
        assert_eq!(on(-0.06, 0.02, Some(a)), Some((a, true)));
        assert_eq!(on(-0.08, 0.02, Some(a)), Some((a, false)));
        assert_eq!(on(0.033, 0.02, None), Some((b, true)));
        assert_eq!(on(0.033, 0.02, Some(a)), Some((a, true)));
        // One clearly nearer has it.
        assert_eq!(on(0.045, 0.02, Some(a)), Some((b, true)));
        // One that is gone keeps nothing.
        let gone = world.spawn_empty().id();
        assert_eq!(on(-0.2, 0.02, Some(gone)), None);
    }

    #[test]
    fn a_hand_held_out_goes_further_than_the_controller_and_no_further_than_the_table() {
        let chest = Vec3::new(0.0, 0.2, 0.8);
        let at = |z: f32| Transform::from_xyz(0.0, 0.2, z);
        let ahead = |z: f32| at(z).translation + AHEAD - stretched(at(z), Some(chest)).at;
        // At ease it is where the controller is.
        assert!(ahead(0.6).length() < 1e-6, "{}", ahead(0.6));
        // Held out it goes on beyond that, level, and the more so the further.
        let (some, more) = (ahead(0.3), ahead(0.1));
        assert!(some.z > 0.0 && more.z > some.z * 2.0, "{some} {more}");
        assert!(some.xy().length() < 1e-6);
        // All of a table is within an arm's reach, and nothing beyond it.
        assert!((ahead(-2.0).length() - FURTHEST).abs() < 1e-5);
        // Where the player's head is, is not known: the controller's own place.
        assert_eq!(stretched(at(0.0), None).at, at(0.0).translation + AHEAD);
    }

    #[test]
    fn a_hand_on_a_figure_leaves_it_in_the_players_sight() {
        let mut world = World::new();
        let figure = figure(&mut world, 0.1, 0.04);
        for eyes in [
            Vec3::new(0.0, 0.45, 0.75),
            Vec3::new(0.6, 0.5, 0.4),
            Vec3::new(-0.7, 0.3, -0.2),
        ] {
            let to = (figure.foot - eyes).with_y(0.0).normalize();
            let right = to.cross(Vec3::Y);
            for side in [Side::Right, Side::Left] {
                let hold = beside(&figure, eyes, side);
                assert!((hold.at.y - 0.04 * ABOUT).abs() < 1e-6, "about its head");
                // The wrist and the knuckles are to the hand's own side of the line of sight, not on it.
                let model = hold.model(side, 1.0);
                for part in [Vec3::ZERO, Vec3::new(0.0, 0.0, -0.09)] {
                    let away = (model.transform_point(part) - figure.foot).dot(right);
                    assert!(away * side.sign() > 0.012, "{side:?} from {eyes}: {away}");
                }
                // It reaches away from the player, not back at them.
                assert!((hold.turn * Vec3::NEG_Z).dot(to) > 0.5);
            }
        }
    }

    /// What was seen of the figure in `Update`, where everything else reads it.
    #[derive(Resource, Default)]
    struct Stood(Option<Transform>);

    struct Table {
        app: App,
        requests: Receiver<Request>,
        hand: Entity,
        figure: Entity,
        told: Vec<Released>,
        felt: usize,
    }

    impl Table {
        /// A figure at a1 that may go to a2, and a hand over it.
        fn new() -> Self {
            let (net, requests) = Net::for_test();
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options: vec![LegalSelection {
                    notation: "a1-a2".into(),
                    action: "step".into(),
                    from: Some("a1".into()),
                    to: Some("a2".into()),
                    gestures: vec![Gesture::pos("a1"), Gesture::pos("a2")],
                    ..Default::default()
                }],
                complete: false,
                may_end: false,
                state: None,
            });
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, DragPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    20,
                )))
                .insert_resource(net)
                .init_resource::<bevy::picking::pointer::PointerMap>()
                .init_resource::<Stood>()
                .init_resource::<WatchStatus>();
            add_systems(&mut app);
            app.add_systems(
                Update,
                |figures: Query<&Transform, With<Graspable>>, mut stood: ResMut<Stood>| {
                    stood.0 = figures.iter().next().copied();
                },
            );
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            let figure = app
                .world_mut()
                .spawn((
                    PieceAt::for_test("a1", "pawn", "white"),
                    Graspable {
                        cell: "a1".into(),
                        gestures: vec![Gesture::pos("a1")],
                        foot: 0.0,
                        top: 0.04,
                    },
                    Transform::from_xyz(0.1, 0.0, 0.0),
                    Pickable::default(),
                ))
                .id();
            let hand = app
                .world_mut()
                .spawn((GraspHand::new(Side::Right), RayPointer::bundle(0)))
                .id();
            let mut table = Table {
                app,
                requests,
                hand,
                figure,
                told: Vec::new(),
                felt: 0,
            };
            table.get::<RayPointer>(hand).tracked = true;
            table.put(Vec3::new(0.12, 0.05, 0.01));
            table
        }

        fn get<C: Component<Mutability = bevy::ecs::component::Mutable>>(
            &mut self,
            of: Entity,
        ) -> Mut<'_, C> {
            self.app.world_mut().get_mut::<C>(of).unwrap()
        }

        fn update(&mut self) {
            self.app.update();
            let mut told = self.app.world_mut().resource_mut::<Messages<Released>>();
            self.told.extend(told.drain());
            let mut felt = self.app.world_mut().resource_mut::<Messages<Pulse>>();
            self.felt += felt.drain().count();
        }

        /// The controller moved so that a free hand is at `at`.
        fn put(&mut self, at: Vec3) {
            let hand = self.hand;
            *self.get::<Transform>(hand) = Transform::from_translation(at - AHEAD);
            for _ in 0..30 {
                self.update();
            }
        }

        fn close(&mut self, closed: bool) {
            let hand = self.hand;
            self.get::<GraspHand>(hand).closed = closed;
            for _ in 0..3 {
                self.update();
            }
        }

        fn over(&mut self, spot: Option<&str>) {
            self.app.world_mut().resource_mut::<Hovering>().0 = spot.map(String::from);
            self.update();
        }

        fn drawn(&self) -> Vec3 {
            let at = self.app.world().get::<GlobalTransform>(self.figure);
            at.unwrap().translation()
        }

        fn hand(&self) -> &GraspHand {
            self.app.world().get::<GraspHand>(self.hand).unwrap()
        }

        fn aims(&self) -> Aims {
            self.app.world().get::<RayPointer>(self.hand).unwrap().aims
        }

        fn turn(&self) -> &Turn {
            let watch = self.app.world().resource::<WatchStatus>();
            watch.turn.as_ref().unwrap()
        }
    }

    #[test]
    fn a_grip_closed_on_a_figure_picks_it_up_and_opened_where_it_may_go_puts_it_there() {
        let mut table = Table::new();
        assert!(table.app.world().resource::<Hands>().out);
        assert_eq!(table.hand().on, Some(table.figure));
        assert!(table.hand().is_busy() && !table.hand().holds());
        assert_eq!(table.aims(), Aims::Nothing);
        assert!(
            table.turn().gestures.is_empty(),
            "a hand on it does nothing"
        );

        table.close(true);
        assert!(table.hand().holds());
        assert_eq!(table.felt, 1, "felt once");
        assert_eq!(table.turn().gestures, [Gesture::pos("a1")]);
        let drag = table.app.world().resource::<Drag>();
        assert!(drag.is_grasped() && drag.pressed());
        assert_eq!(
            drag.carried(),
            None,
            "held in the hand, not under a pointer"
        );
        let picked = table.app.world().get::<Pickable>(table.figure);
        assert_eq!(picked, Some(&Pickable::IGNORE));
        // It goes with the hand, as far as that does; for all others it is where it stands.
        let (before, stands) = (table.drawn(), Vec3::new(0.1, 0.0, 0.0));
        table.put(Vec3::new(0.32, 0.10, 0.06));
        let went = table.drawn() - before;
        assert!(went.distance(Vec3::new(0.2, 0.05, 0.05)) < 1e-4, "{went}");
        let stood = table.app.world().resource::<Stood>().0.unwrap();
        assert_eq!(stood.translation, stands);

        table.over(Some("a2"));
        let held = table.drawn();
        table.close(false);
        assert!(!table.hand().holds());
        assert_eq!(table.turn().made_notations(), ["a1-a2"]);
        assert_eq!(table.requests.try_iter().count(), 1);
        let [told] = &table.told[..] else {
            panic!("told once: {:?}", table.told)
        };
        assert_eq!(told.to.as_deref(), Some("a2"));
        assert!(told.from.translation.distance(held) < 1e-4);
        let world = table.app.world();
        assert!(world.get::<InHand>(table.figure).is_none());
        assert_eq!(
            world.get::<Pickable>(table.figure),
            Some(&Pickable::default())
        );
        assert!(!world.resource::<Drag>().pressed());
        assert_eq!(table.felt, 1);
    }

    #[test]
    fn a_figure_let_go_where_it_may_not_go_is_back_where_it_stood() {
        for elsewhere in [None, Some("a1"), Some("c3")] {
            let mut table = Table::new();
            let before = table.turn().clone();
            table.close(true);
            table.put(Vec3::new(0.32, 0.10, 0.06));
            table.over(elsewhere);
            table.close(false);
            assert_eq!(*table.turn(), before, "let go over {elsewhere:?}");
            assert_eq!(table.told.len(), 1);
            assert_eq!(table.told[0].to, None);
            assert_eq!(table.requests.try_iter().count(), 0);
        }
    }

    #[test]
    fn a_hand_takes_hold_of_nothing_it_is_not_on_nor_with_a_grip_closed_long_since() {
        let mut table = Table::new();
        // Closed away from it, then brought to it: too late.
        table.put(Vec3::new(0.5, 0.05, 0.0));
        assert_eq!(table.aims(), Aims::PastBoard);
        table.close(true);
        table.put(Vec3::new(0.5, 0.06, 0.0));
        table.put(Vec3::new(0.12, 0.05, 0.01));
        assert!(table.hand().is_busy() && !table.hand().holds());
        assert!(table.turn().gestures.is_empty());
        // Opened and closed again on it: that takes it.
        table.close(false);
        table.close(true);
        assert!(table.hand().holds());
    }

    #[test]
    fn the_hands_are_out_only_while_there_is_something_to_take_hold_of() {
        let mut table = Table::new();
        let figure = table.figure;
        table
            .app
            .world_mut()
            .entity_mut(figure)
            .remove::<Graspable>();
        table.update();
        assert!(table.app.world().resource::<Hands>().out, "a moment longer");
        for _ in 0..30 {
            table.update();
        }
        assert!(!table.app.world().resource::<Hands>().out);
        assert!(!table.hand().is_busy());
        assert_eq!(table.aims(), Aims::Ahead, "a beam again");
        // A controller that is lost holds nothing on.
        let mut table = Table::new();
        table.close(true);
        let hand = table.hand;
        table.get::<RayPointer>(hand).tracked = false;
        for _ in 0..3 {
            table.update();
        }
        assert!(!table.hand().holds());
        assert_eq!(table.told[0].to, None);
    }
}
