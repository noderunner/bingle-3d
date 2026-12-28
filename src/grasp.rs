//! The player's hands in a headset, and moving figures by them. Each controller is a hand, always; and while the
//! player may pick a figure up to put it somewhere (`picks::lifts`), the figures are taken hold of with that.
//!
//! - **The hand** ([`GraspHand`]) is a model of ours (`assets/models/grab_hand.glb`), of smoked glass
//!   (`grasp/hand.wesl`), bound to its joints here (`grasp/skeleton.rs`). It is where the player's own hand is
//!   about the controller and turned as that is ([`palm`], by where the controller says its grip is), and as
//!   large. Held far out it goes further than that ([`stretched`]), so that the whole board is within reach of
//!   somebody who sits.
//! - **With nothing to take hold of near it, it points** ([`GraspHand::points`]): its first finger is stretched out
//!   along the controller's aim, and the pointer's beam comes out of the tip of that
//!   (`RayPointer::comes_from`), which is not drawn. Near a figure it is a hand to take that with, and has no
//!   beam; nor has one that holds a figure or the slate, or whose grip is closed about nothing for longer than a
//!   tap.
//! - **A figure it points at from afar comes to it when it is yanked at** (`grasp/yank.rs`): the figure has the
//!   line round it that one beside the hand has, and a strand of light in the player's paint is bent over from the
//!   fingertip to it (`grasp/strand.rs`). The grip closed takes hold of it there ([`Pull`]), and nothing else
//!   happens until the hand is drawn back fast or flicked up: then the figure is picked up as one beside the hand
//!   is, flies over along that line ([`InHand`]'s flight) and is caught. From there on it is in the hand like any
//!   other. The grip opened before the yank has done nothing; opened on the way, the figure goes back. Only the
//!   grip does it: a trigger pulled from afar is a click.
//! - **What it may click on a panel has the same strand** (the menus, the main screen, a game's setup, the
//!   keyboard, the slate in the other hand: `ray_pointer::Clickables`): it ends where the beam is, and is as bright
//!   as one that has hold of a figure while the trigger is down. The buttons of stone on the board have a light of
//!   their own, and none.
//! - **Its fingers are the player's own** (`grasp/fingers.rs`, [`GraspHand::fingers`]), where the headset says how
//!   they lie about the controller or what they touch: the first finger is bent on the trigger and held out off
//!   it, the thumb is up or down, and each of the others opens and closes with theirs. So is the place of the
//!   hand about the controller, by the joints of theirs ([`grip_for`]). A hand that has something in it, or is
//!   drawn onto something, is made to be about that instead: a real fist would go through the figure. The
//!   pointer's ray starts where the finger would be were it held out, whatever that does: a trigger pulled would
//!   turn the aim aside otherwise, just as it counts.
//! - **It is as large as what it is about** ([`large_near`]): a real one over the board, it gets smaller as it
//!   comes near a figure, down to what suits one of that height ([`large_on`]), about where its tips meet. What
//!   it holds grows with it as it is lifted off the board, and is as large as it stands once it is down on it
//!   again ([`grown`]): both are a matter of how high it is held, so the player's own hand does it.
//! - **The figure it would take has a line round it** ([`mark_out`], `outline::Marked`), and nothing else tells of
//!   it: the hand stays where the player has it, over whatever stands there. It is the one nearest to the place
//!   between its tips ([`nearest`]), so in a crowd the line goes from one to the next as the hand does; the one
//!   that has it keeps it only as far as keeps it from flickering between two. What may be taken hold of is the
//!   board's to say ([`Graspable`]).
//! - **The grip closed on a figure picks it up** ([`grip`]): it does what a press on it that is then dragged does
//!   and begins a drag (`drag::Press::grasped`), so that everything that knows of a drag knows of this one.
//!   [`Lifts`] is what that is: the gestures of a click on that very figure, for a look whose pieces are chosen so
//!   (`picks.rs`), a press on its space in any other game, or on what lies beside the board. What is taken from
//!   there is what the board then has wait in hand ([`Waits`], [`take_over`]), which goes back over nothing
//!   ([`PutBack`]). The rest of a stack goes along with the piece on it ([`GoesAlong`]). Only now does
//!   the hand go to it: about its upper part and from the player's own side ([`beside`]), so that the figure is
//!   seen past it. From then on it goes with the hand, turned and tilted with it ([`InHand`]); only its drawing
//!   does: before anything else runs it is back where it stands, as with a breach's trembling. A trigger does
//!   what a grip does, for a controller whose grip does something else. The controller is felt once as it takes
//!   hold.
//! - **A button of a choice that puts a new piece on the board brings that piece** ([`Brings`], which
//!   `slab_buttons.rs` says of its own): the grip closed as the beam is on it makes the choice, and the piece flies out
//!   of the button into the hand, to be put down like any other. Over nothing it goes back into the button, and
//!   the choice is not made. The trigger there is a click, as on any button.
//! - **What is under the figure** is what the controller's pointer is over (`ray_pointer::Aims::Under`), so the
//!   board shows what it would for the mouse there; and where it may be put down, the area itself lights up in
//!   the player's paint (`grasp/ground.wesl`).
//! - **The grip opened puts it down**, as letting go of any drag does: where it may go it goes, from where it was
//!   held ([`Released`]), and anywhere else it is back where it stood.
//!
//! - **While the board waits for nothing any figure may be picked up to be looked at**: on another seat's turn,
//!   and on the player's own until an action is chosen ([`looks_free`]). It goes on pointing then until it is
//!   quite near a figure ([`comes_near`]), for the buttons and the panels. The figure goes with the hand as
//!   one that is moved does, but it is no drag and makes no gesture: nothing on the board is lit for it, and
//!   wherever the grip opens it goes back to where it stands. It is put back too once the board does wait for
//!   something ([`Hands::looks`]), and where the other grip closes on nothing just after: that is the map taken
//!   hold of with both (`map_zoom.rs`).
//! - **A figure in the hand has a moment of its own** (`rig::HELD`), which its look may give it, whoever's it is and
//!   whether it is to be moved or only looked at.
//! - **What a hand has hold of it knows by itself** ([`InHand`]): the board offers no figure to be moved once the
//!   turn has one in hand, not even that one, so its [`Graspable`] is gone in the frame it is picked up.
//!
//! - **A corner of the table or of the slate, the slate's edge, and a seat's slab, are taken hold of as well**
//!   (`grasp/handhold.rs`): a hand that comes very near one is drawn onto it, and its grip closed there is that
//!   one's ([`GraspHand::takes`]) and does nothing else. So is a grip closed with something in the hand already
//!   ([`GraspHand::full`]): that is let go of. What comes of it is told where it is known.
//!
//! What a hand has moved has an arc from where it was to where it is (`arcs.rs`). `--vr-hand` has one hand in
//! the window, for the mouse, to look at it there: it is where the mouse points, and the left button is its grip.
//!
//! `--vr-pull` has one before the window's camera, to have figures from afar with.
//!
//! [`grip_for`], [`stretched`], [`nearest`], [`beside`], [`large_near`], [`grown`], [`comes_near`], [`looks_free`] and [`Hold`]
//! have no Bevy systems in them, nor have `yank.rs` and `fingers.rs`.

mod fingers;
mod handhold;
mod skeleton;
mod strand;
mod yank;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Affine3A;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;

use crate::appearance::Appearances;
use crate::battle::assign::{DiePress, Falls};
use crate::board::{BoardRoot, Footing, Heights, Laid, PieceAt};
use crate::camera::{OrbitCamera, PointerOverUi, nearer};
use crate::card_table::{self, CardLift};
use crate::drag::{self, Beside, CardPress, Drag, Dragging, LetGoOf, Opened, Press, Takes};
use crate::escape_menu::{self, EscapeMenu};
use crate::graphics::Graphics;
use crate::highlight::Outline;
use crate::map_zoom::{Cut, MapDrawn, MapZoom};
use crate::net::api::{Gesture, PieceOnBoard};
use crate::net::{Net, WatchStatus};
use crate::outline::{Marked, OutlineLook};
use crate::panel_art::made_light;
use crate::play::{self, Hovering, LineAim, Outcome, PieceAim, SideAim, Spot, Stage, Turn};
use crate::ray_pointer::{self, Aims, Clickables, Meets, Pulse, RayPointer, RayPointerPlugin};
use crate::rig;
use crate::sounds::Cue;
use crate::stone_slate::Eyes;

#[cfg(feature = "vr")]
pub use fingers::{Curls, Joints};
pub use fingers::{Fingers, Touched, curled};
pub use handhold::{Handhold, Kind};
use handhold::{Lies, OnHandhold};
pub use skeleton::Side;
use skeleton::{Pointing, Pose, smooth};
use yank::{Flight, Yank};

/// The model, and the shaders: compiled in, as every file the scene uses is.
const MODEL: &str = "models/grab_hand.glb";
const HAND_SHADER: &str = "shaders/grasp_hand.wesl";
const GROUND_SHADER: &str = "shaders/grasp_ground.wesl";

/// How large the hand is against a real one on a figure, by how tall that is (for each metre of it), at the
/// least and at the most. A real one is as large as the room the player is tracked in is drawn: 1, and less
/// about a table made larger (`table_size.rs`).
const BY_HEIGHT: f32 = 14.0;
const ON_FIGURE: [f32; 2] = [0.3, 0.8];
/// How much larger than it stands a figure in the hand is at the most, and how high over what is under it it is
/// held for that, in metres.
const GROWS: f32 = 2.5;
const LIFTED: f32 = 0.12;

/// What of the hand's model is where a controller's grip is, in the hollow of the palm, and how far the grip
/// lies aslant across that, from the root of the first finger to the heel of the hand, as one holds a handle.
const HOLLOW: Vec3 = Vec3::new(0.002, -0.026, -0.064);
const ASLANT: f32 = 0.62;
/// Where a right hand's controller has its grip from where it aims, where it does not say: how far, and how far
/// it is turned up. The Steam Frame's.
const GRIP_AT: Vec3 = Vec3::new(0.016, -0.035, 0.074);
const GRIP_TURNED: f32 = 0.747;

/// Where the player's chest is under their eyes; how far off it a controller is before the hand goes further
/// than it, over the table; how much further, for how far it is beyond that; and the furthest.
const CHEST: f32 = 0.25;
const AT_EASE: f32 = 0.45;
const FURTHER: f32 = 7.0;
const FURTHEST: f32 = 0.5;

/// From how near a hand would take a figure, how far off the one it would take still is that, how much nearer
/// another has to be to be it instead, and from how far off a hand is by one and points no more.
const REACH: f32 = 0.048;
const KEEP: f32 = 0.056;
const NEARER: f32 = 0.88;
const COMES_BY: f32 = 0.095;
/// From how far off a figure a controller is a hand to look at one with, and how far it is a beam again.
const LOOKS_FROM: f32 = 0.08;
const LOOKS_TO: f32 = 0.11;
/// From how far off it gets smaller.
const SHRINKS_FROM: f32 = 0.115;
/// What is over a figure's head is near it still, and a height counts for less than the way across: a hand
/// is held over the figures.
const OVER_HEAD: f32 = 0.025;
const HEIGHT_COUNTS: f32 = 0.6;

/// Where on a figure it has hold of it, up from its foot; how far it is turned in towards it from the player's own
/// side, how far its back is raised at the fingers, so that its wrist is low, beside the figure and not over it; how
/// far its thumb is up, from a palm that looks down; and how much of all that it takes on, the rest being how
/// the player holds their own.
const ABOUT: f32 = 0.8;
const TURNED_IN: f32 = 0.7;
const RAISED: f32 = 0.2;
const THUMB_UP: f32 = 0.6;
const TAKES_ON: f32 = 0.6;

/// How fast it comes to where it goes, closes, and appears: the share of the way left that goes in a second is
/// e to the minus this.
const COMES: f32 = 20.0;
const CLOSES: f32 = 24.0;
const APPEARS: f32 = 14.0;
/// The same for how large it is and what it holds, and for how it comes back to the player's own hand with that,
/// from the figure's place, once it is lifted.
const SIZES: f32 = 13.0;
const RETURNS: f32 = 5.0;
/// How far it is closed with nothing near (as about the controller), by a figure, on a handhold, and holding.
const OPEN: f32 = 0.42;
const NEAR: f32 = 0.55;
const ON: f32 = 0.8;
const SHUT: f32 = 1.0;

/// How long before the tip of the finger that points its ray starts, in metres of the player's own: what the
/// finger has gone through is pointed at still.
const BEFORE_TIP: f32 = 0.06;
/// How long a grip is closed about nothing before the hand is a fist, in seconds: tapped, it goes on pointing.
const TAPPED: f32 = 0.25;
/// What its edges are in with no seat of the player's to have a paint, linear.
const PLAIN: LinearRgba = LinearRgba::rgb(0.42, 0.55, 0.78);

/// How long after its grip closed a hand that comes onto a figure still takes hold of it, in seconds.
const JUST_CLOSED: f32 = 0.2;
/// How soon after one grip closed on a figure to be looked at the other closed on none has both be the map's.
const BOTH: f32 = 0.35;
/// How far over the ground a figure is kept in the hand, in metres, and from how high over it what is under it
/// is looked for.
const CLEAR: f32 = 0.004;
const FROM_ABOVE: f32 = 0.25;
/// What the controller does as it takes hold, or catches what flew to it; and from afar, as it comes to point at a
/// figure, as it takes hold of that, and as it yanks at it.
const FELT: (f32, f32) = (0.6, 0.035);
const FELT_AFAR: (f32, f32) = (0.15, 0.012);
const FELT_TAUT: (f32, f32) = (0.3, 0.02);
const FELT_YANK: (f32, f32) = (0.5, 0.03);
/// The same as it comes onto a handhold, and as it takes hold of that or lets go of what is in it.
const FELT_ON: (f32, f32) = (0.22, 0.012);
const FELT_TAKEN: (f32, f32) = (0.45, 0.022);
/// How far behind what is flat a pointer may say its ray ends, and be on it: what lies on that is no thicker.
const LIES_ON: f32 = 0.012;
/// How far ahead of where its thumb and fingers meet the tip of a finger that points is.
const TIP_AHEAD: f32 = 0.075;
/// Where on a figure the strand to it ends, up from its foot; and how far a figure has come when the hand it flies
/// to closes on it.
const STRUNG_AT: f32 = 0.6;
const CATCHES: f32 = 0.75;
/// How long the hands stay once there is nothing to take hold of: the server is asked about each move.
const LINGERS: f32 = 0.35;

/// The line round the figure a hand would take: nearly white, as no seat's paint and no glow is, and how wide, in
/// the board's metres.
const PALE: [f32; 3] = [0.9, 0.95, 1.0];
const LINE: f32 = 0.0011;

/// How fast the light comes over the ground, and goes.
const LIGHTS: f32 = 3.2;
const DIMS: f32 = 6.0;
/// How far over the ground it lies.
const LIFT: f32 = 0.0006;

pub struct GraspPlugin {
    /// A hand in the window, for the mouse.
    pub preview: Option<Preview>,
}

/// Which hand the mouse has in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    /// `--vr-hand`: one over the board, where the mouse points.
    Near,
    /// `--vr-pull`: one before the camera, that points there.
    Afar,
}

/// What the hands are for now.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Hands {
    /// To move figures: all of them, wherever they are.
    out: bool,
    /// How long there has been nothing to take hold of.
    idle: f32,
    /// Figures may be looked at: one near a figure is out.
    looks: bool,
    /// How long they may not have been.
    waits: f32,
    /// One of them is the mouse's, and that one is out.
    mouse: bool,
    mouse_out: bool,
    paint: LinearRgba,
}

impl Hands {
    /// Whether the mouse is a hand now, and nothing else on the board.
    pub fn has_mouse(&self) -> bool {
        self.mouse && (self.out || self.mouse_out)
    }
}

/// What taking hold of something picks up, to be put somewhere: what a click on it, or a drag from there, would.
#[derive(Debug, Clone, PartialEq)]
pub enum Lifts {
    /// The gestures a click on a piece makes, for a look that has pieces chosen so (`picks.rs`).
    Picked(Vec<Gesture>),
    /// The piece a press on its space may carry (`drag::pick_up`), and with it all of a stack it is on that goes
    /// with it.
    Piece,
    /// The piece a click on its space takes off the board (`Turn::takes_off`): it is lifted off, and put down
    /// anywhere else.
    Off,
    /// What lies beside the board (`drag::take_beside`): the thing `itself`, or one out of a bowl of them. The
    /// board says which piece that is, once it waits in hand ([`Waits`]).
    Beside { takes: Takes, itself: bool },
    /// A card, and in a patience those on it (`card_table::pick_up`).
    Card(CardLift),
    /// A die of a battle, whose result is given to whom it is put down on (`battle/assign.rs`).
    Die,
}

/// Something that may be picked up, as the board says: the space it stands on (none, beside the board), what taking
/// hold of it picks up, to be put somewhere (nothing, where it is only looked at), and where on its model its foot
/// and its top are: the ends of the line up its middle, or along what is seen of a card.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Graspable {
    pub cell: String,
    pub lifts: Option<Lifts>,
    pub foot: Vec3,
    pub top: Vec3,
}

/// On a button that stands for a choice with a piece to put on the board (`Turn::brings`): a grip closed as the
/// hand's beam is on it makes that choice, and has the piece come out of the button into the hand, to be put down
/// as any other is.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Brings(pub Gesture);

/// Something a hand may take hold of, as `grip` sees it: what that does, its parts and where it is.
type ToTake = (
    &'static Graspable,
    Option<&'static Children>,
    Option<&'static GlobalTransform>,
);

/// The button a beam is on that brings a piece, if it is on one.
#[derive(SystemParam)]
struct Bringing<'w, 's> {
    under: Option<Res<'w, HoverMap>>,
    parents: Query<'w, 's, &'static ChildOf>,
    buttons: Query<'w, 's, (Entity, &'static Brings, &'static GlobalTransform)>,
}

impl Bringing<'_, '_> {
    fn on(&self, pointer: &PointerId) -> Option<(Entity, &Gesture, Vec3)> {
        let under = self.under.as_ref()?.get(pointer)?;
        let (button, brings, at) = under.keys().find_map(|e| {
            std::iter::once(*e)
                .chain(self.parents.iter_ancestors(*e))
                .find_map(|e| self.buttons.get(e).ok())
        })?;
        Some((button, &brings.0, at.translation()))
    }
}

/// How high the ground is in its space, on what is laid that is no board (a cloth with cards): what a hand holds
/// there is over that.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Ground(pub f32);

/// What a hand took from beside the board, as the board has it wait there: it is that hand's from now on. Where on
/// its model its foot and its top are.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Waits {
    pub foot: f32,
    pub top: f32,
}

/// One of a stack whose top piece a hand holds: it goes with that, standing to it as it does.
#[derive(Component, Debug)]
pub struct GoesAlong {
    with: Entity,
    drawn: Option<Transform>,
    own: Option<Transform>,
}

impl GoesAlong {
    pub fn new(with: Entity) -> Self {
        GoesAlong {
            with,
            drawn: None,
            own: None,
        }
    }
}

/// Whether figures may be picked up to be looked at, as far as the turn goes (`picked`: a click on some piece
/// chooses it now): while the board waits for nothing. Nothing is said while the server is asked: it is as it
/// was.
pub fn looks_free(turn: Option<&Turn>, picked: bool) -> Option<bool> {
    let Some(turn) = turn else {
        return Some(true);
    };
    match turn.stage {
        Stage::Asking => None,
        Stage::Choosing => Some(!picked && turn.untouched() && !turn.asks_for_a_position()),
        Stage::Ready | Stage::Sending | Stage::Failed => Some(false),
    }
}

/// Whether a controller whose hand would be at `at` is one, to look at a figure with: near one, and for a little
/// longer once it is (`out`).
pub fn comes_near(at: Vec3, out: bool, figures: &[Figure]) -> bool {
    let most = if out { LOOKS_TO } else { LOOKS_FROM };
    figures.iter().any(|f| off(at, f) <= most)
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

    /// Where the model is for it, `large` against a real hand.
    fn model(self, side: Side, large: f32) -> Transform {
        let grown = large.max(1e-3);
        // Where the tips meet, whether they do now or not: closing does not move it.
        let held = skeleton::between_tips(side, 1.0) * grown;
        Transform {
            translation: self.at - self.turn * held,
            rotation: self.turn,
            scale: Vec3::splat(grown),
        }
    }
}

/// A figure within a hand's reach, in the world: its foot and its top. One that is `flat` (a card) lies over and
/// under others like it, and is pointed at only where it is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    pub entity: Entity,
    pub foot: Vec3,
    pub top: Vec3,
    pub flat: bool,
}

/// Where a controller of this side has its grip from where it aims, where the headset does not say.
pub fn usual_grip(side: Side) -> Transform {
    Transform::from_translation(GRIP_AT * Vec3::new(side.sign(), 1.0, 1.0))
        .with_rotation(Quat::from_rotation_x(GRIP_TURNED))
}

/// How the hand's model lies on a controller's grip: its palm on it, and turned as OpenXR says a hand is that
/// closes about one. The grip's −z goes through the hand from the little finger's side to the thumb's, and its x
/// out of the palm of the left hand and into that of the right.
fn on_grip(side: Side) -> Quat {
    let axes = Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y);
    let axes = match side {
        Side::Right => axes,
        Side::Left => Mat3::from_cols(Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    };
    Quat::from_rotation_x(ASLANT) * Quat::from_mat3(&axes)
}

/// Where a controller has its grip from where it aims, for the hand about it to lie at `hand` from there: what has
/// [`palm`] put the model at that.
#[cfg(any(feature = "vr", test))]
pub fn grip_for(hand: Transform, side: Side) -> Transform {
    let hollow = HOLLOW * Vec3::new(side.sign(), 1.0, 1.0);
    Transform::from_translation(hand.translation + hand.rotation * hollow)
        .with_rotation(hand.rotation * on_grip(side).inverse())
}

/// Where the player's own hand is about a controller at `at` whose grip is at `grip` from there: between the
/// tips of its thumb and fingers, were they closed, and how it is turned.
pub fn palm(at: Transform, grip: Transform, side: Side) -> Hold {
    let (real, grip) = (at.scale.x, at * grip);
    let turn = grip.rotation * on_grip(side);
    let hollow = HOLLOW * Vec3::new(side.sign(), 1.0, 1.0);
    Hold {
        at: grip.translation + turn * (skeleton::between_tips(side, 1.0) - hollow) * real,
        turn,
    }
}

/// Where the hand is for the player's own at `palm`, with their chest at `chest`: the same place, but held far
/// out it is beyond it, along the table, and the more so the further. How far out is in the player's own
/// metres, which are `real` of the table's.
pub fn stretched(palm: Hold, chest: Option<Vec3>, real: f32) -> Hold {
    let further = chest.map_or(Vec3::ZERO, |chest| {
        let out = (palm.at - chest).with_y(0.0);
        let beyond = (out.length() / real - AT_EASE).max(0.0);
        out.normalize_or_zero() * (FURTHER * beyond * beyond * real).min(FURTHEST)
    });
    Hold {
        at: palm.at + further,
        ..palm
    }
}

/// How large a hand is on a figure, a real one being `real`.
fn large_on(figure: &Figure, real: f32) -> f32 {
    let tall = figure.top.distance(figure.foot) / real;
    (tall * BY_HEIGHT).clamp(ON_FIGURE[0], ON_FIGURE[1]) * real
}

/// How large a hand at `at` with nothing in it is: a real one, and the smaller the nearer it is to a figure.
pub fn large_near(at: Vec3, figures: &[Figure], real: f32) -> f32 {
    let nearest = figures.iter().map(|f| (f, off(at, f)));
    nearest
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(real, |(figure, off)| {
            let on = large_on(figure, real);
            on + (real - on) * smooth(REACH, SHRINKS_FROM, off)
        })
}

/// How much larger than it stands a figure is in a hand that is `large` on it, held `high` over what is under
/// it: no more on the board, and well lifted as much as brings that hand to a real one's size.
pub fn grown(large: f32, high: f32, real: f32) -> f32 {
    let most = (real / large).clamp(1.0, GROWS);
    1.0 + (most - 1.0) * smooth(0.0, LIFTED, high)
}

/// How far a hand at `at` is from a figure: from the line up its middle, which goes on a little over its head,
/// a height counting for less than the way across. Of a card the line is as long as what is seen of it, and no
/// longer: over its edge is the next.
fn off(at: Vec3, figure: &Figure) -> f32 {
    let up = figure.top - figure.foot;
    let tall = up.length().max(1e-4);
    let way = up / tall;
    let ends = match figure.flat {
        true => [0.0, tall],
        false => [tall * 0.3, tall + OVER_HEAD],
    };
    let along = (at - figure.foot).dot(way).clamp(ends[0], ends[1]);
    let away = at - (figure.foot + way * along);
    Vec3::new(away.x, away.y * HEIGHT_COUNTS, away.z).length()
}

/// The figure a hand at `at` is by, how far off it, and whether it would take it: the nearest, but that the one it
/// is `on` is that for a little longer, and is left only for one that is nearer by more than a hand trembles.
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
        _ => (first.1 <= COMES_BY).then_some((first.0, first.1, first.1 <= REACH)),
    }
}

/// How a hand has hold of a figure for the player's `eyes`: about its upper part, reaching to it from the hand's
/// own side, its wrist low and its thumb up, so that they look past the hand at the figure.
pub fn beside(figure: &Figure, eyes: Vec3, side: Side) -> Hold {
    let to = (figure.foot - eyes).with_y(0.0);
    let to = if to.length() > 1e-3 { to } else { Vec3::NEG_Z };
    let ahead = Quat::from_rotation_y((-to.x).atan2(-to.z));
    Hold {
        at: figure.foot.lerp(figure.top, ABOUT),
        turn: ahead
            * Quat::from_rotation_y(TURNED_IN * side.sign())
            * Quat::from_rotation_x(RAISED)
            * Quat::from_rotation_z(-THUMB_UP * side.sign()),
    }
}

/// A figure a hand has hold of from afar, and waits to be yanked at.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pull {
    figure: Entity,
    yank: Yank,
    /// Where the hand was, and how it was turned, as it took hold: how it holds the figure once it has it goes by
    /// that, as it does by how it is beside one.
    hold: Hold,
}

/// A controller that is a hand while the hands are out, on the entity of its `RayPointer`.
#[derive(Component, Debug)]
pub struct GraspHand {
    side: Side,
    /// Whether its grip is closed (or its trigger), as whoever reads the controller says; whether the grip itself
    /// is; and where the controller has its grip from where it aims.
    pub closed: bool,
    pub squeezed: bool,
    pub grip: Transform,
    /// How the player's own fingers are, where that is known, as whoever reads the controller says; and as they were
    /// last, with how far the hand is drawn so (0 to 1).
    pub fingers: Option<Fingers>,
    follows: Option<(Fingers, f32)>,
    /// How long ago that was, until something is taken hold of or it opens.
    closing: Option<f32>,
    /// Whether it may take hold of a figure now, and does not only point.
    out: bool,
    /// Whether it points: which way, in its own space, how far it does, and its beam with it.
    points: bool,
    pointing: Pointing,
    /// It may not be one but to move a figure: it has something else in it.
    pub full: bool,
    /// The handhold it is on, and the one its grip is closed on.
    reaches: Option<OnHandhold>,
    takes: Option<Entity>,
    /// What it took hold of is flat, and so a thing of its own that is in the hand now: it has come to that.
    carries: bool,
    /// The one its grip would take though it is on nothing.
    by_grip: Option<OnHandhold>,
    /// Whether its grip was closed; whether it has closed just now; and whether, closed, it is a handhold's or let
    /// go of what was in the hand, and does nothing more.
    was_squeezed: bool,
    gripped: bool,
    used: bool,
    /// Where the player's own hand is, and how much further that is than the controller has it; and whether there
    /// was something in it then.
    own: Vec3,
    further: Vec3,
    was_full: bool,
    /// The figure its grip would take, and the one it holds.
    on: Option<Entity>,
    holds: Option<Entity>,
    /// It has taken something from beside the board, and waits for the board to say which piece that is.
    awaits: Option<Awaits>,
    /// Its beam is on a button that brings a piece ([`Brings`]).
    brings: bool,
    /// The figure it points at from afar, the one it has hold of there, and the strand to either, to one on its way,
    /// or to what it may click on a panel.
    far: Option<Entity>,
    pulls: Option<Pull>,
    line: Option<strand::Line>,
    /// How far it is drawn from where the controller has it; how far it is from there with what it holds; and what
    /// of the way to that it has still to come, since it took hold.
    aside: Hold,
    kept: Hold,
    to_come: Hold,
    bent: f32,
    shown: f32,
    /// How large it is drawn.
    large: f32,
    now: Hold,
}

impl GraspHand {
    pub fn new(side: Side) -> Self {
        GraspHand {
            side,
            closed: false,
            squeezed: false,
            grip: usual_grip(side),
            fingers: None,
            follows: None,
            closing: None,
            out: false,
            points: false,
            pointing: Pointing::default(),
            full: false,
            reaches: None,
            takes: None,
            carries: false,
            by_grip: None,
            was_squeezed: false,
            gripped: false,
            used: false,
            own: Vec3::ZERO,
            further: Vec3::ZERO,
            was_full: false,
            on: None,
            holds: None,
            awaits: None,
            brings: false,
            far: None,
            pulls: None,
            line: None,
            aside: Hold::default(),
            kept: Hold::default(),
            to_come: Hold::default(),
            bent: OPEN,
            shown: 0.0,
            large: 1.0,
            now: Hold::default(),
        }
    }

    /// Whether it is on a figure or a handhold or has one, and its grip is that one's and nobody else's.
    pub fn is_busy(&self) -> bool {
        let has = self.on.is_some() || self.holds.is_some() || self.awaits.is_some();
        has || self.reaches.is_some() || self.used
    }

    /// Whether a grip closed by it now is spoken for: it is busy, has something in it to let go of, points at a
    /// button that brings a piece, or is near an edge that would be taken. Whoever goes by a grip before [`Gripped`] asks this.
    #[cfg(any(feature = "vr", test))]
    pub fn has_use_for_grip(&self) -> bool {
        self.is_busy() || self.full || self.brings || self.by_grip.is_some()
    }

    pub fn side(&self) -> Side {
        self.side
    }

    /// How its fingers are drawn.
    fn pose(&self) -> Pose {
        Pose {
            closed: self.bent,
            pointing: self.pointing,
            own: self.follows,
        }
    }

    /// The handhold its grip is closed on, until that is opened.
    pub fn takes(&self) -> Option<Entity> {
        self.takes
    }

    /// Whether its grip has closed in this frame (after [`Gripped`]).
    pub fn gripped(&self) -> bool {
        self.gripped
    }

    /// Whether its grip, closed, took hold of a handhold or let go of what was in the hand: it is no tap, and no
    /// button's press.
    #[cfg(any(feature = "vr", test))]
    pub fn uses_grip(&self) -> bool {
        self.used
    }

    /// One whose grip is a handhold's, or is not.
    #[cfg(test)]
    pub fn for_test(side: Side, used: bool) -> Self {
        GraspHand {
            used,
            ..GraspHand::new(side)
        }
    }

    /// Where the player's own hand is, whatever it is drawn onto, as it was drawn last.
    pub fn own_place(&self) -> Vec3 {
        self.own
    }

    /// Where it is on the handhold it is on.
    pub fn on_handhold(&self) -> Option<Vec3> {
        self.reaches.map(|r| r.at)
    }

    /// Where the player's own hand is from a controller, pointing along its −z.
    pub fn off_controller(&self) -> Vec3 {
        palm(Transform::IDENTITY, self.grip, self.side).at
    }

    /// Closed for so long, with nothing in it, that it takes hold of nothing until it is opened: it does
    /// something else.
    fn is_spent(&self) -> bool {
        self.closed && self.holds.is_none() && self.closing.is_some_and(|since| since > JUST_CLOSED)
    }

    /// Whether it is this one its grip would take, beside it or from afar.
    pub fn would_take(&self, figure: Entity) -> bool {
        [self.on, self.far].contains(&Some(figure))
    }

    /// Whether it holds a figure.
    pub fn holds(&self) -> bool {
        self.holds.is_some()
    }

    /// Whether its grip is a figure's from afar, and was not only tapped there.
    #[cfg(any(feature = "vr", test))]
    pub fn has_hold_from_afar(&self) -> bool {
        self.pulls.is_some() && self.closing.is_some_and(|since| since > TAPPED)
    }

    /// Where it is, while it is there to take hold of something and does not point.
    #[cfg(any(feature = "vr", test))]
    pub fn is_at(&self) -> Option<Vec3> {
        (self.out && !self.points && self.shown > 0.5).then_some(self.now.at)
    }
}

/// A figure in a hand: how it lies in it, once that is known, where it is drawn in the board's own space, and
/// what it is put back to before anything else runs.
#[derive(Component, Debug)]
pub struct InHand {
    hand: Entity,
    /// Only to be looked at.
    looks: bool,
    /// How long it has been in it.
    since: f32,
    /// On its way there, one had from afar.
    flight: Option<Flight>,
    lies: Option<Affine3A>,
    /// Where on its model its foot and its top are: the board says so of it (`Graspable`) only until it is in hand.
    foot: Vec3,
    top: Vec3,
    /// How large the hand was on it, and how much larger than it stands it is now.
    large: f32,
    grown: f32,
    world: Transform,
    drawn: Option<Transform>,
    own: Option<Transform>,
}

impl InHand {
    fn new(hand: Entity, foot: Vec3, top: Vec3) -> Self {
        InHand {
            hand,
            looks: false,
            since: 0.0,
            flight: None,
            lies: None,
            foot,
            top,
            large: 1.0,
            grown: 1.0,
            world: Transform::IDENTITY,
            drawn: None,
            own: None,
        }
    }

    /// Whether it is held to be put somewhere, and not only looked at.
    pub fn is_moved(&self) -> bool {
        !self.looks
    }

    /// Where it is held, in the space it stands in; not while it is still on its way to the hand.
    pub fn is_at(&self) -> Option<Vec3> {
        self.drawn
            .filter(|_| self.flight.is_none())
            .map(|at| at.translation)
    }

    /// The same, in the world.
    pub fn is_in_world(&self) -> Option<Vec3> {
        self.is_at().map(|_| self.world.translation)
    }
}

/// How a hand was that took something from beside the board, and where that stood in the world, if it is the very
/// thing.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Awaits {
    hold: Hold,
    from: Option<Transform>,
}

/// A figure let go of: where on the board it was held, in the board's own space, and where it goes, if not back.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct Released {
    pub figure: Entity,
    pub piece: PieceOnBoard,
    pub to: Option<String>,
    pub from: Transform,
}

/// What was taken from beside the board let go of where it may not go: where it was held, in the board's own space.
/// It goes back from there.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct PutBack {
    pub figure: Entity,
    pub from: Transform,
}

/// Where the grips have been read: which have closed, and on what ([`GraspHand::gripped`]).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Gripped;

/// Where what a hand held is let go of, once it is known what became of it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct LetGo;

/// Where the hands are put where they are drawn, once whatever they may take hold of is.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Felt;

/// The share of its way that what comes to a hand goes in so many seconds, as the hand itself does.
pub fn comes(seconds: f32) -> f32 {
    1.0 - (-COMES * seconds).exp()
}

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
            MaterialPlugin::<HandMaterial>::default(),
            MaterialPlugin::<GroundMaterial>::default(),
        ))
        .init_resource::<Model>()
        .add_systems(Update, (give_models, light_ground.after(Laid)));
        add_systems(app);
        strand::add(app);
        app.add_systems(
            PostUpdate,
            show_hands.after(feel).before(TransformSystems::Propagate),
        );
        if self.preview.is_some() {
            app.insert_resource(Hands {
                mouse: true,
                ..default()
            });
        }
        match self.preview {
            Some(Preview::Near) => {
                app.add_systems(Startup, |mut commands: Commands| {
                    commands.spawn((
                        MouseHand,
                        GraspHand::new(Side::Right),
                        RayPointer::bundle(8),
                    ));
                })
                .add_systems(PreUpdate, point_with_mouse);
            }
            Some(Preview::Afar) => {
                app.add_systems(Startup, hold_before_camera)
                    .add_systems(PreUpdate, pull_with_mouse);
            }
            None => {}
        }
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<Hands>()
        .init_resource::<Drag>()
        .add_message::<Released>()
        .add_message::<PutBack>()
        .add_message::<Opened>()
        .add_message::<LetGoOf>()
        .add_message::<Pulse>()
        .add_message::<Cue>()
        .add_systems(First, unhold.before(crate::map_zoom::unfit))
        .add_systems(
            Update,
            (
                (come_out, grip.in_set(Gripped)).chain().before(Dragging),
                release.in_set(LetGo).after(Dragging).before(Laid),
                mark_out.after(Laid),
            ),
        )
        .add_systems(
            PostUpdate,
            (take_over, feel.in_set(Felt), hold)
                .chain()
                .after(MapDrawn)
                .before(TransformSystems::Propagate),
        );
}

/// The hands come out while there is a figure to take hold of, or one is held, and stay a moment longer: from
/// one figure put down to the next the server is asked. And they may look at the figures while there are some for
/// that, and are none to move.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn come_out(
    mut hands: ResMut<Hands>,
    (watch, appearances): (Res<WatchStatus>, Option<Res<Appearances>>),
    menu: Option<Res<EscapeMenu>>,
    figures: Query<&Graspable>,
    held: Query<&InHand>,
    all: Query<(&GraspHand, Has<MouseHand>, Has<HeldBeforeCamera>)>,
    time: Res<Time>,
    mut hovering: ResMut<Hovering>,
) {
    let some = figures.iter().any(|f| f.lifts.is_some()) || held.iter().any(|h| !h.looks);
    let asking = (watch.turn.as_ref()).is_some_and(|t| t.stage == Stage::Asking);
    let mut next = *hands;
    next.idle = match some {
        true => 0.0,
        // As long as the server takes, but not for ever.
        false if asking => (hands.idle + time.delta_secs()).min(LINGERS * 0.9),
        false => hands.idle + time.delta_secs(),
    };
    let closed = escape_menu::closed(menu.as_deref());
    next.out = closed && (some || hands.out && next.idle < LINGERS);
    let to_look_at = figures.iter().any(|f| f.lifts.is_none());
    // The board lays its figures again as a move is shown: for a moment there may be none.
    next.waits = if to_look_at {
        0.0
    } else {
        hands.waits + time.delta_secs()
    };
    next.looks = closed && !next.out && (to_look_at || hands.looks && next.waits < LINGERS);
    next.mouse_out = all.iter().any(|(hand, near, afar)| {
        next.looks && (near && hand.out || afar) || near && (hand.reaches.is_some() || hand.carries)
    });
    if watch.is_changed() {
        next.paint = match (&watch.table, appearances) {
            (Some(table), Some(looks)) => table.yours().map_or(PLAIN, |seat| {
                made_light(looks.seat_paint(&table.info.id, &seat.color, seat.seat))
            }),
            _ => PLAIN,
        };
    }
    if next.has_mouse() && !hands.has_mouse() {
        // What the mouse was over is not what the hand is over.
        hovering.0 = None;
    }
    hands.set_if_neq(next);
}

/// Takes hold of the handhold or the figure a hand is on as its grip closes, or has one it had hold of from afar as
/// it yanks at that; and tells of its opening. A hand whose figure the turn no longer has in hand lets go of it.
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
    mut all: Query<(Entity, &PointerId, &RayPointer, &Transform, &mut GraspHand)>,
    (figures, bringing): (Query<ToTake>, Bringing),
    (looked_at, handholds): (Query<&InHand>, Query<&Handhold>),
    pickables: Query<(), With<Pickable>>,
    graphics: Option<Res<Graphics>>,
    (mut opened, mut pulses): (MessageWriter<Opened>, MessageWriter<Pulse>),
) {
    // Two grips closed on no figure are the map's.
    let squeezed: Vec<Entity> = (all.iter())
        .filter(|(.., h)| h.squeezed && !h.is_busy())
        .map(|(e, ..)| e)
        .collect();
    let feels = |pointer: &PointerId, (strength, seconds): (f32, f32)| Pulse {
        pointer: *pointer,
        strength,
        seconds,
    };
    let is_flat = |e: Entity| (handholds.get(e)).is_ok_and(|h| matches!(h.kind, Kind::Flat(_)));
    for (entity, id, pointer, at, mut hand) in &mut all {
        let squeezes = hand.squeezed && pointer.tracked;
        let gripped = squeezes && !hand.was_squeezed;
        if hand.was_squeezed != squeezes || hand.gripped != gripped {
            (hand.was_squeezed, hand.gripped) = (squeezes, gripped);
        }
        if !squeezes && hand.used {
            (hand.used, hand.takes, hand.carries) = (false, None, false);
        }
        // On a button that brings a piece, it takes that out of it.
        let button = bringing.on(id).filter(|_| pointer.tracked);
        if hand.brings != button.is_some() {
            hand.brings = button.is_some();
        }
        let free = !hand.full && !hand.is_busy() && !squeezed.iter().any(|e| *e != entity);
        if let Some((button, choice, at)) = button.filter(|_| gripped && free && !drag.pressed()) {
            let before = watch.turn.clone();
            let takes = Takes::Choice(choice.clone());
            if drag::take_beside(&net, &mut watch, &takes) {
                let beside = Beside {
                    entity: button,
                    takes,
                    button: Some(at),
                };
                drag.0 = Some(Press::grasped_beside(*id, beside, before));
                hand.awaits = Some(Awaits {
                    hold: hand.now,
                    from: None,
                });
                (hand.on, hand.far, hand.closing) = (None, None, Some(f32::MAX));
                pulses.write(feels(id, FELT_YANK));
                continue;
            }
            drag::restore(&mut watch, before);
        }
        let reaches = hand.reaches.or(hand.by_grip);
        if gripped && (hand.full || reaches.is_some()) {
            // With something in the hand, that is let go of.
            hand.reaches = reaches.filter(|_| !hand.full);
            hand.takes = hand.reaches.map(|r| r.entity);
            hand.carries = hand.takes.is_some_and(is_flat);
            hand.used = true;
            pulses.write(feels(id, FELT_TAKEN));
        }
        let closed = hand.closed && pointer.tracked;
        if let Some(held) = hand.holds {
            let held = looked_at.get(held);
            if !closed && !held.is_ok_and(|h| h.looks) {
                let flies = held.is_ok_and(|h| h.flight.is_some());
                if flies && drag.0.as_ref().is_some_and(|p| p.takes_off) {
                    // On its way to the hand still: it goes back, as any other let go of then does.
                    drag::cancel(&mut drag, &mut watch);
                } else {
                    opened.write(Opened(*id));
                }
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
        if hand.used {
            // Nor does it take hold of a figure before it is opened.
            hand.closing = Some(f32::MAX);
            continue;
        }
        let just = closing.is_some_and(|since| since <= JUST_CLOSED);
        let alone = hand.squeezed && pointer.tracked && !squeezed.iter().any(|e| *e != entity);
        let mut yanked = None;
        if let Some(mut pull) = hand.pulls {
            let there = (figures.get(pull.figure))
                .is_ok_and(|(f, ..)| f.lifts.is_some() == hands.out && (hands.out || hands.looks))
                || handholds.get(pull.figure).is_ok_and(|h| h.there);
            hand.pulls = None;
            if !(alone && there) {
                // It takes hold of nothing more until it is opened.
                hand.closing = closing.map(|_| f32::MAX);
            } else if pull.yank.step(at, time.delta_secs()) {
                yanked = Some(pull);
            } else {
                hand.pulls = Some(pull);
            }
        } else if let Some(figure) = hand.far.filter(|_| alone && just) {
            hand.pulls = Some(Pull {
                figure,
                yank: Yank::begun(at),
                hold: hand.now,
            });
            pulses.write(feels(id, FELT_TAUT));
        }
        if let Some(flat) = yanked.map(|p| p.figure).filter(|e| is_flat(*e)) {
            // It is had as by a grip closed on it, and comes to the hand.
            (hand.takes, hand.used, hand.carries) = (Some(flat), true, true);
            (hand.far, hand.closing) = (None, Some(f32::MAX));
            pulses.write(feels(id, FELT_YANK));
            continue;
        }
        let near = hand.on.filter(|_| hand.out && just);
        let Some(on) = yanked.map(|p| p.figure).or(near) else {
            continue;
        };
        let Ok((figure, children, stands)) = figures.get(on) else {
            continue;
        };
        if drag.pressed() || figure.lifts.is_some() != hands.out {
            continue;
        }
        hand.closing = Some(f32::MAX);
        let before = watch.turn.clone();
        let nothing = (&SideAim::default(), &LineAim::default());
        let felt = if yanked.is_some() { FELT_YANK } else { FELT };
        match &figure.lifts {
            None => {}
            Some(Lifts::Picked(gestures)) => {
                let aim = PieceAim(Some((figure.cell.clone(), gestures.clone())));
                let aims = (nothing.0, nothing.1, &aim);
                if play::click_at(&net, &mut watch, aims, &figure.cell) == Outcome::Ignored {
                    continue;
                }
                drag.0 = Some(Press::grasped(*id, figure.cell.clone(), before));
            }
            Some(Lifts::Piece) => {
                let aims = (nothing.0, nothing.1, &PieceAim::default());
                let (spot, carried) = drag::pick_up(&net, &mut watch, aims, &figure.cell);
                if !carried {
                    drag::restore(&mut watch, before);
                    continue;
                }
                drag.0 = Some(Press::grasped(*id, spot, before));
            }
            Some(Lifts::Off) => {
                drag.0 = Some(Press::taking_off(*id, figure.cell.clone(), before));
            }
            Some(Lifts::Beside { takes, itself }) => {
                if !drag::take_beside(&net, &mut watch, takes) {
                    drag::restore(&mut watch, before);
                    continue;
                }
                let beside = Beside {
                    entity: on,
                    takes: takes.clone(),
                    button: None,
                };
                drag.0 = Some(Press::grasped_beside(*id, beside, before));
                hand.awaits = Some(Awaits {
                    hold: yanked.map_or(hand.now, |pull| pull.hold),
                    from: stands.filter(|_| *itself).map(|s| s.compute_transform()),
                });
                (hand.on, hand.far) = (None, None);
                pulses.write(feels(id, felt));
                continue;
            }
            Some(Lifts::Card(card)) => {
                if !card_table::pick_up(&net, &mut watch, card) {
                    drag::restore(&mut watch, before);
                    continue;
                }
                drag.1 = Some(CardPress::grasped(*id, on, card, before));
            }
            Some(Lifts::Die) => drag.2 = Some(DiePress::grasped(*id, on, &watch)),
        }
        if !graphics.as_ref().is_some_and(|g| g.still_pieces) {
            commands.entity(on).insert(rig::Holds(rig::HELD.into()));
        }
        hand.holds = Some(on);
        hand.on = None;
        hand.far = None;
        let mut held = InHand::new(entity, figure.foot, figure.top);
        held.looks = figure.lifts.is_none();
        held.flight = yanked.map(|pull| Flight::new(pull.hold));
        commands.entity(on).insert(held);
        let pick = Pickable::IGNORE;
        let parts = children.into_iter().flatten();
        picked_as(&mut commands, pick, on, parts, &pickables);
        pulses.write(feels(id, felt));
    }
}

/// Puts a figure with its parts out of the pointer's way (what is under it is what the pointer is over), or back
/// in it.
fn picked_as<'a>(
    commands: &mut Commands,
    pick: Pickable,
    figure: Entity,
    parts: impl Iterator<Item = &'a Entity>,
    pickables: &Query<(), With<Pickable>>,
) {
    commands.entity(figure).insert(pick);
    for part in parts.filter(|part| pickables.contains(**part)) {
        commands.entity(*part).insert(pick);
    }
}

/// What a hand has taken from beside the board is in it once the board has that wait: it flies the little way from
/// where it lay, or the long one it was yanked.
fn take_over(
    mut commands: Commands,
    mut all: Query<(Entity, &mut GraspHand)>,
    waiting: Query<(Entity, &Waits, Option<&Children>), Without<InHand>>,
    pickables: Query<(), With<Pickable>>,
) {
    for (figure, waits, children) in &waiting {
        let Some((entity, mut hand)) = all.iter_mut().find(|(_, h)| h.awaits.is_some()) else {
            return;
        };
        let Some(awaits) = hand.awaits.take() else {
            return;
        };
        hand.holds = Some(figure);
        let [foot, top] = [waits.foot, waits.top].map(|y| Vec3::Y * y);
        let mut held = InHand::new(entity, foot, top);
        held.flight = Some(Flight::new(awaits.hold).out_of(awaits.from));
        commands.entity(figure).insert(held);
        let parts = children.into_iter().flatten();
        picked_as(&mut commands, Pickable::IGNORE, figure, parts, &pickables);
    }
}

/// Lets go of a figure once the drag it was is over, however it ended: it is where the hand had it, and goes on
/// from there to where it stands now (`hand::carry`), or to where the turn puts it. One only looked at is let go
/// of as the grip opens, or the board waits for something.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn release(
    mut commands: Commands,
    (drag, hands, time): (Res<Drag>, Res<Hands>, Res<Time>),
    zoom: Option<Res<MapZoom>>,
    mut let_go: MessageReader<LetGoOf>,
    mut all: Query<(Entity, &PointerId, &RayPointer, &mut GraspHand)>,
    mut figures: Query<(
        Entity,
        Option<&PieceAt>,
        &mut InHand,
        &mut Transform,
        Option<&Children>,
        Option<&rig::Holds>,
    )>,
    mut stack: Query<(Entity, &GoesAlong, &mut Transform, Option<&Children>), Without<InHand>>,
    pickables: Query<(), With<Pickable>>,
    (mut released, mut put_back): (MessageWriter<Released>, MessageWriter<PutBack>),
) {
    let told: Vec<LetGoOf> = let_go.read().cloned().collect();
    // A grip that has just closed on nothing.
    let other = |by: Entity| {
        all.iter()
            .any(|(entity, .., h)| entity != by && h.closed && !h.is_busy() && !h.is_spent())
    };
    let both: Vec<Entity> = (figures.iter())
        .map(|(_, _, held, ..)| held)
        .filter(|held| held.looks && held.since < BOTH && other(held.hand))
        .map(|held| held.hand)
        .collect();
    for (entity, piece, mut held, mut at, children, moment) in &mut figures {
        held.since += time.delta_secs();
        let hand = all.get_mut(held.hand).ok();
        let id = hand.as_ref().map(|(_, id, ..)| **id);
        let still = if held.looks {
            let closed = (hand.as_ref()).is_some_and(|(.., p, h)| h.closed && p.tracked);
            hands.looks && closed && !both.contains(&held.hand)
        } else {
            id.is_some() && drag.grasped_by() == id
        };
        if still {
            continue;
        }
        if let Some((.., mut hand)) = hand {
            hand.holds = None;
        }
        if let Some(drawn) = held.drawn {
            *at = drawn;
            if let Some(zoom) = &zoom {
                at.translation = zoom.to_map(held.world.translation);
            }
        }
        commands.entity(entity).remove::<InHand>();
        if moment.is_some_and(|m| m.0 == rig::HELD) {
            commands.entity(entity).remove::<rig::Holds>();
        }
        let parts = children.into_iter().flatten();
        picked_as(
            &mut commands,
            Pickable::default(),
            entity,
            parts,
            &pickables,
        );
        for (one, along, mut at, children) in &mut stack {
            if along.with != entity {
                continue;
            }
            // Those that went with it go on from where they were too.
            if let Some(drawn) = along.drawn {
                *at = drawn;
            }
            commands.entity(one).remove::<GoesAlong>();
            let parts = children.into_iter().flatten();
            picked_as(&mut commands, Pickable::default(), one, parts, &pickables);
        }
        if held.looks {
            continue;
        }
        let to = told
            .iter()
            .find(|l| Some(l.pointer) == id)
            .and_then(|l| l.to.clone());
        let from = *at;
        if let Some(piece) = piece {
            released.write(Released {
                figure: entity,
                piece: piece.piece.clone(),
                to,
                from,
            });
        } else if to.is_none() {
            put_back.write(PutBack {
                figure: entity,
                from,
            });
        }
    }
    // One whose figure is gone holds nothing.
    for (.., mut hand) in &mut all {
        if drag.is_grasped() {
            continue;
        }
        if hand.holds.is_some_and(|f| !figures.contains(f)) {
            hand.holds = None;
        }
        if hand.awaits.is_some() {
            hand.awaits = None;
        }
    }
}

/// What a line is put round, or taken off.
type MayBeMarked = Or<(With<Graspable>, With<Marked>)>;
type MarkedFigure = (
    Entity,
    &'static Transform,
    Has<Marked>,
    Option<&'static Graspable>,
    Has<Falls>,
);

/// Puts a line round the figure a hand would take, beside it or from afar, and takes it off once it is another.
/// What it glows in, as one that may be moved does, it goes on glowing in.
fn mark_out(
    mut commands: Commands,
    all: Query<&GraspHand>,
    figures: Query<MarkedFigure, MayBeMarked>,
) {
    for (entity, at, marked, figure, falls) in &figures {
        // A card's is its own (`card_table.rs`): it has no solid to push a line out of.
        let is_card = figure.is_some_and(|f| matches!(f.lifts, Some(Lifts::Card(_))));
        // Nor is one that a die in the hand is over its own to say.
        if falls {
            continue;
        }
        let on = !is_card && (all.iter()).any(|h| h.would_take(entity));
        if on && !marked {
            // As wide on any figure, however large its model is drawn.
            let width = LINE / at.scale.x.max(1e-3);
            let line = OutlineLook { width, color: PALE };
            commands.entity(entity).insert(Marked(line));
        } else if marked && !on {
            commands.entity(entity).remove::<Marked>();
        }
    }
}

/// The board as a hand reads it: how high what stands on it stands, there and in the world.
#[derive(SystemParam)]
struct Board<'w, 's> {
    roots: Query<'w, 's, (Entity, &'static Footing, &'static Heights), With<BoardRoot>>,
    grounds: Query<'w, 's, (Entity, &'static Ground)>,
    zoom: Option<Res<'w, MapZoom>>,
}

/// How high in the world what the table's things are put on is: a board, or a cloth with cards.
#[derive(SystemParam)]
struct Level<'w, 's> {
    boards: Query<'w, 's, (&'static GlobalTransform, &'static Footing), With<BoardRoot>>,
    cloths: Query<'w, 's, (&'static GlobalTransform, &'static Ground)>,
}

impl Level<'_, '_> {
    fn high(&self) -> Option<f32> {
        let board = self.boards.single().map(|(at, f)| (at, f.surface));
        let (at, high) = board
            .or_else(|_| self.cloths.single().map(|(at, g)| (at, g.0)))
            .ok()?;
        Some(at.transform_point(Vec3::Y * high).y)
    }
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
    handholds: Query<(Entity, &Handhold)>,
    (parents, clickables): (Query<&ChildOf>, Clickables),
    mut all: Query<(
        Entity,
        &PointerId,
        &mut GraspHand,
        &mut RayPointer,
        Has<MouseHand>,
    )>,
    mut held: Query<(Entity, &mut InHand)>,
    (mut pulses, mut cues): (MessageWriter<Pulse>, MessageWriter<Cue>),
) {
    let part = |rate: f32| 1.0 - (-rate * time.delta_secs()).exp();
    let eyes = eyes.at().map(|e| e.translation);
    let stands = |entity: Entity, foot: Vec3, top: Vec3| {
        let at = places.compute_global_transform(entity).ok()?;
        let [foot, top] = [foot, top].map(|at_it| at.transform_point(at_it));
        Some(Figure {
            entity,
            foot,
            top,
            flat: false,
        })
    };
    // What lies beside the board is on no map.
    let is_seen = |figure: &Graspable, f: &Figure| {
        matches!(figure.lifts, Some(Lifts::Beside { .. }))
            || board.zoom.as_ref().is_none_or(|z| z.is_seen(f.foot))
    };
    let globe = board.zoom.as_ref().and_then(|z| z.globe());
    let is_globe = |cell: &str| globe.is_some_and(|(g, _)| g.cell == cell);
    let near: Vec<Figure> = (figures.iter())
        .filter(|(_, figure)| figure.lifts.is_some() == hands.out)
        .filter_map(|(entity, figure)| {
            let stands = stands(entity, figure.foot, figure.top)?;
            is_seen(figure, &stands).then_some(Figure {
                flat: matches!(figure.lifts, Some(Lifts::Card(_))),
                ..stands
            })
        })
        .collect();
    let lie: Vec<Lies> = (handholds.iter())
        .filter(|(_, handhold)| handhold.there)
        .filter_map(|(entity, handhold)| {
            let place = places.compute_global_transform(entity).ok()?;
            Some(handhold.lies(entity, &place))
        })
        .collect();
    let has = |h: &GraspHand| h.on.or(h.holds).or(h.pulls.map(|p| p.figure));
    let taken: Vec<(Entity, Option<Entity>)> =
        all.iter().map(|(e, _, h, ..)| (e, has(h))).collect();
    for (entity, id, mut hand, mut pointer, mouse) in &mut all {
        let Ok(place) = places.compute_global_transform(entity) else {
            continue;
        };
        let at = place.compute_transform();
        let real = at.scale.x;
        let chest = eyes.filter(|_| !mouse).map(|e| e - Vec3::Y * CHEST * real);
        let own = palm(at, hand.grip, hand.side);
        // What is in it is where the controller is, and the hand with it.
        let full = hand.full || hand.carries;
        let free = match full {
            true => own,
            false => stretched(own, chest, real),
        };
        let further = free.at - own.at;
        if hand.was_full != full {
            hand.was_full = full;
            // It is drawn on from where it was.
            let by = hand.further - further;
            hand.aside.at += by;
        }
        (hand.own, hand.further) = (free.at, further);
        // A beam that is pressing something goes on being one.
        let presses = pointer.is_down() || pointer.holding().is_some();
        let looks = hands.looks
            && !hand.full
            && !hand.is_spent()
            && (hand.holds.is_some()
                || (hand.out || !presses) && comes_near(free.at, hand.out, &near));
        let out = pointer.tracked && (hands.out || looks);
        if hand.out != out {
            hand.out = out;
        }
        // A handhold: the one it took, or one it comes near with nothing else to do.
        let idle = !presses && !hand.squeezed && hand.holds.is_none() && hand.pulls.is_none();
        let reaches = if !pointer.tracked || hand.full {
            None
        } else if let Some(taken) = hand.takes {
            lie.iter().find(|l| l.entity == taken).map(|lies| {
                let at = lies.nearest(free.at);
                let off = at.distance(free.at);
                let entity = taken;
                OnHandhold { entity, at, off }
            })
        } else if idle {
            let tip = free.at + at.forward() * TIP_AHEAD * real;
            handhold::reached(free.at, tip, hand.reaches.map(|r| r.entity), &lie, real)
        } else {
            None
        };
        // Said below, where it is on nothing at all.
        hand.by_grip = None;
        // The mouse is an arrow but for what it takes hold of; a controller is a hand wherever it is.
        let there = pointer.tracked && (out || reaches.is_some() || hand.carries || !mouse);
        let shown = hand.shown + (f32::from(u8::from(there)) - hand.shown) * part(APPEARS);
        let shown = if !there && shown < 0.01 { 0.0 } else { shown };
        if hand.shown != shown {
            hand.shown = shown;
        }
        if !there {
            if hand.on.is_some() || hand.points || pointer.aims != Aims::Ahead && !mouse {
                hand.on = None;
                hand.points = false;
                pointer.aims = Aims::Ahead;
            }
            if hand.far.is_some() || hand.line.is_some() || hand.reaches.is_some() {
                (hand.far, hand.line, hand.reaches) = (None, None, None);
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
        let mut points = false;
        let mut line = None;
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
        let (aside, bent, large);
        if let Some((figure, held)) = hand.holds.and_then(|f| held.get_mut(f).ok()) {
            let held = held.into_inner();
            if held.lies.is_none() {
                // The board offers it to nobody any more: what it is the hand knows by itself.
                let known = stands(figure, held.foot, held.top);
                let stands = places.compute_global_transform(figure).ok();
                held.large = known.map_or(hand.large, |figure| large_on(&figure, real));
                // Where it is drawn now: it goes on from there.
                let was = free.moved(hand.aside);
                if let (Some(flight), Some(known), Some(stands)) = (&mut held.flight, known, stands)
                {
                    // Had from afar: it will lie in the hand as it would had that been beside it, turned as it
                    // was when it took hold.
                    let mut there = beside(&known, eyes.unwrap_or(free.at), hand.side);
                    there.turn = flight.hold.turn.slerp(there.turn, TAKES_ON);
                    hand.kept = Hold {
                        at: Vec3::ZERO,
                        ..flight.hold.to(there)
                    };
                    held.lies = Some(there.affine().inverse() * stands.affine());
                    let stands = stands.compute_transform();
                    flight.sets_off(stands, stands.translation.distance(free.at) / real);
                } else {
                    // Taken hold of now: it stays where it is, and the hand goes to it.
                    held.flight = None;
                    hand.kept = known.map_or(hand.aside, |known| {
                        let mut there = beside(&known, eyes.unwrap_or(free.at), hand.side);
                        there.turn = free.turn.slerp(there.turn, TAKES_ON);
                        free.to(there)
                    });
                    held.lies = stands
                        .map(|figure| free.moved(hand.kept).affine().inverse() * figure.affine());
                }
                hand.to_come = free.moved(hand.kept).to(was);
            }
            hand.to_come = hand.to_come.share(Hold::default(), part(COMES));
            let lies = held.lies.unwrap_or_default();
            // What is under it, and how high over that it would be held were it as large as it stands.
            let ground = board
                .roots
                .single()
                .ok()
                .and_then(|(root, footing, heights)| {
                    let root = places.compute_global_transform(root).ok()?;
                    let under = hovering.0.as_ref().filter(|cell| !is_globe(cell));
                    let high = under.map_or(0.0, |cell| heights.of(cell));
                    Some(root.transform_point(Vec3::Y * footing.surface).y + high)
                })
                .or_else(|| {
                    let (root, ground) = board.grounds.single().ok()?;
                    let root = places.compute_global_transform(root).ok()?;
                    Some(root.transform_point(Vec3::Y * ground.0).y)
                });
            let foot = |hold: Hold, grown: f32| {
                hold.affine()
                    .transform_point3(lies.transform_point3(held.foot) * grown)
            };
            let over_globe = |foot: Vec3| Some((globe?.0, globe?.0.over(foot)?));
            let height = |foot: Vec3| match over_globe(foot) {
                Some((_, high)) => high,
                None => ground.map_or(0.0, |g| foot.y - g),
            };
            let high = height(foot(free.moved(hand.kept), 1.0));
            let wanted = grown(held.large, high, real);
            let size = held.grown + (wanted - held.grown) * part(SIZES);
            // Off the board, the hand comes back to the player's own, with what it holds.
            hand.kept.at *= 1.0 - part(RETURNS) * smooth(0.0, LIFTED, high);
            let mut holds = free.moved(hand.kept);
            if let Some(ground) = ground {
                // Never into the ground under it.
                holds.at.y += (ground + CLEAR - foot(holds, size).y).max(0.0);
            }
            // Nor into a globe over the board, which it is held over when it is near that.
            let over = over_globe(foot(holds, size));
            if let Some((globe, high)) = over {
                let out = (foot(holds, size) - globe.middle).normalize_or(Vec3::Y);
                holds.at += out * (CLEAR - high).max(0.0);
            }
            held.grown = size;
            let mut world = holds.affine() * Affine3A::from_scale(Vec3::splat(size)) * lies;
            bent = match &held.flight {
                Some(flight) if flight.so_far() < CATCHES => OPEN,
                _ => SHUT,
            };
            let flies = held.flight.is_some();
            if let Some(flight) = &mut held.flight {
                let to = Transform::from_matrix(Mat4::from(world));
                if let Some(now) = flight.step(to, time.delta_secs()) {
                    world = now.compute_affine();
                    line = Some(strand::Line {
                        from: holds.at,
                        to: now.translation,
                        holds: 1.0,
                        taut: 1.0,
                        flies: true,
                        real,
                    });
                } else {
                    held.flight = None;
                    pulses.write(Pulse {
                        pointer: *id,
                        strength: FELT.0,
                        seconds: FELT.1,
                    });
                }
            }
            if flies {
                // Under it is nothing it could be put down on yet: let go of now, it goes back.
                aims = Aims::Nothing;
            } else if held.looks {
                // No matter over what: it is put down on nothing.
                aims = Aims::Nothing;
            } else if let Some((globe, _)) = over {
                aims = Aims::Under(globe.top() + Vec3::Y * FROM_ABOVE);
            } else if let Some(ground) = ground {
                aims = Aims::Under(Vec3::from(world.translation).with_y(ground + FROM_ABOVE));
            }
            if hand.reaches.is_some() {
                hand.reaches = None;
            }
            held.world = Transform::from_matrix(Mat4::from(world));
            let parent = parents.get(figure).ok();
            let parent = parent.and_then(|p| places.compute_global_transform(p.parent()).ok());
            let within = parent.map_or(Affine3A::IDENTITY, |p| p.affine().inverse()) * world;
            held.drawn = Some(Transform::from_matrix(Mat4::from(within)));
            hand.now = holds.moved(hand.to_come);
            aside = free.to(hand.now);
            large = held.large * held.grown;
        } else {
            let pulls = hand.pulls.is_some();
            let found = nearest(free.at, hand.on, &free_figures)
                .filter(|_| out && !pulls && !(presses && hand.points));
            // Of a handhold and a figure, the nearer.
            let reaches = reaches.filter(|r| {
                hand.takes.is_some() || !found.is_some_and(|(_, d, on)| on && d < r.off)
            });
            let found = found.filter(|_| reaches.is_none());
            let onto = reaches.map(|r| r.entity);
            if onto.is_some() && onto != hand.reaches.map(|r| r.entity) {
                pulses.write(Pulse {
                    pointer: *id,
                    strength: FELT_ON.0,
                    seconds: FELT_ON.1,
                });
                cues.write(Cue::Point);
            }
            if hand.reaches != reaches {
                hand.reaches = reaches;
            }
            let on = found.filter(|(.., on)| *on).map(|(f, ..)| f.entity);
            if idle && !mouse && !hand.full && on.is_none() && reaches.is_none() {
                hand.by_grip = handhold::by_grip(free.at, &lie, real);
            }
            if hand.on != on {
                hand.on = on;
            }
            // It is the player's own over the figures; on a handhold it is there, and turned as they turn theirs.
            let to = reaches.map(|r| Hold {
                at: r.at - free.at,
                ..default()
            });
            // Its grip closed about nothing, and not only tapped; or about the slate.
            let fist = hand.closed && !presses && hand.closing.is_some_and(|since| since > TAPPED);
            let fist = (fist || hand.full && !out || hand.carries) && !pulls;
            if pulls {
                // It points on at what it has hold of, and at nothing else.
                aims = Aims::Nothing;
                points = true;
            } else if on.is_some() || reaches.is_some() || fist {
                aims = Aims::Nothing;
            } else if found.is_none() && !mouse {
                aims = Aims::Ahead;
                points = true;
            }
            aside = hand.aside.share(to.unwrap_or_default(), part(COMES));
            bent = match (reaches, found) {
                (Some(_), _) if hand.takes.is_some() => SHUT,
                (Some(_), _) => ON,
                _ if on.is_none() && (fist || hand.closed && !points) => SHUT,
                (None, Some(_)) => NEAR,
                (None, None) => OPEN,
            };
            large = match &found {
                Some((figure, _, true)) => large_on(figure, real),
                _ => large_near(free.at, &free_figures, real),
            };
            hand.now = free.moved(aside);
        }
        hand.aside = aside;
        hand.large += (large - hand.large) * part(SIZES);
        hand.bent += (bent - hand.bent) * part(CLOSES);
        if hand.points != points {
            hand.points = points;
        }
        let so_far = hand.pointing.so_far;
        let so_far = so_far + (f32::from(u8::from(points)) - so_far) * part(CLOSES);
        let strung_at = |f: &Figure| f.foot.lerp(f.top, STRUNG_AT);
        let pulled = (hand.pulls)
            .and_then(|pull| Some((pull, *near.iter().find(|f| f.entity == pull.figure)?)));
        let pulled_flat = hand.pulls.and_then(|pull| {
            let flat = lie.iter().find(|l| l.entity == pull.figure)?;
            Some((pull, flat.middle()))
        });
        let ahead = Vec3::from(at.forward());
        // The finger stays on what the hand has hold of, however that is drawn back.
        let ahead = (pulled.map(|(_, f)| strung_at(&f)))
            .or(pulled_flat.map(|(_, to)| to))
            .map_or(ahead, |to| to - hand.now.at);
        hand.pointing = Pointing {
            to: hand.now.turn.inverse() * ahead,
            so_far: if so_far < 1e-3 { 0.0 } else { so_far },
        };
        // Its fingers are the player's own, but about something it has.
        let has = hand.holds.is_some() || hand.reaches.is_some() || full;
        let own = f32::from(u8::from(hand.fingers.is_some() && !has));
        let (last, share) = hand.follows.unzip();
        let share = share.unwrap_or(0.0);
        let share = share + (own - share) * part(CLOSES);
        hand.follows = (hand.fingers.or(last))
            .filter(|_| share > 1e-3)
            .map(|fingers| (fingers, share));
        if pointer.aims != aims {
            pointer.aims = aims;
        }
        if !mouse {
            let model = hand.now.model(hand.side, hand.large);
            let tip = |pose: &Pose| model.transform_point(skeleton::fingertip(hand.side, pose));
            // By the finger as it would be held out: the player's own moves as it pulls the trigger.
            pointer.comes_from(tip(&hand.pose().as_made()), BEFORE_TIP, &at);
            let tip = tip(&hand.pose());
            // A figure from afar: not one with a button or a bowl before it, which is what is pointed at then.
            let far = match pulled {
                Some((_, figure)) => Some(figure),
                None => yank::pointed_at(
                    pointer.ray(&place),
                    hand.far,
                    pointer.figure(),
                    &free_figures,
                )
                .filter(|_| {
                    points
                        && !presses
                        && !hand.full
                        && (hands.out || hands.looks)
                        && matches!(pointer.meets(), Meets::Nothing | Meets::Board)
                }),
            };
            // Something flat, where the ray is on it before it is on anything else: the bead stays there as well,
            // since a click on it may do something.
            let flat = match pulled_flat {
                Some((pull, to)) => Some((pull.figure, to)),
                None if far.is_none() && points && !presses && !hand.full => {
                    let ray = pointer.ray(&place);
                    let ends = pointer.hit.map_or(f32::MAX, |hit| hit + LIES_ON);
                    (lie.iter())
                        .filter_map(|l| Some((l.entity, l.met(ray).filter(|far| *far < ends)?)))
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(entity, far)| (entity, ray.get_point(far)))
                }
                None => None,
            };
            let pull = pulled
                .map(|(pull, _)| pull)
                .or(pulled_flat.map(|(pull, _)| pull));
            let to = (far.as_ref().map(strung_at)).or(flat.map(|(_, to)| to));
            if let Some(to) = to {
                line = Some(strand::Line {
                    from: tip,
                    to,
                    holds: f32::from(u8::from(pull.is_some())),
                    taut: pull.map_or(0.0, |pull| pull.yank.taut()),
                    flies: false,
                    real,
                });
            } else if let Some(hit) = pointer.hit.filter(|_| points && pointer.on_panel())
                && clickables.under(id).is_some()
            {
                line = Some(strand::Line {
                    from: tip,
                    to: pointer.ray(&place).get_point(hit),
                    holds: f32::from(u8::from(pointer.is_down())),
                    taut: 0.0,
                    flies: false,
                    real,
                });
            }
            let shown_otherwise = far.is_some();
            let far = far.map(|f| f.entity).or(flat.map(|(entity, _)| entity));
            if hand.far != far {
                if far.is_some() {
                    pulses.write(Pulse {
                        pointer: *id,
                        strength: FELT_AFAR.0,
                        seconds: FELT_AFAR.1,
                    });
                }
                hand.far = far;
            }
            if pointer.shown_otherwise != shown_otherwise {
                pointer.shown_otherwise = shown_otherwise;
            }
        }
        if hand.line != line {
            hand.line = line;
        }
    }
}

/// Draws what is held where the hand has it, and the stack it is the top of with it.
fn hold(
    mut held: Query<(&mut InHand, &mut Transform)>,
    mut stack: Query<(&mut GoesAlong, &mut Transform), Without<InHand>>,
) {
    for (mut held, mut at) in &mut held {
        if let Some(drawn) = held.drawn {
            held.own = Some(*at);
            *at = drawn;
        }
    }
    for (mut along, mut at) in &mut stack {
        let Some((own, drawn)) =
            (held.get(along.with).ok()).and_then(|(held, _)| Some((held.own?, held.drawn?)))
        else {
            continue;
        };
        let to_top = own.compute_affine().inverse() * at.compute_affine();
        let now = Transform::from_matrix(Mat4::from(drawn.compute_affine() * to_top));
        (along.own, along.drawn) = (Some(*at), Some(now));
        *at = now;
    }
}

/// Puts it back where it stands, before anything reads where that is.
pub(crate) fn unhold(
    mut held: Query<(&mut InHand, &mut Transform)>,
    mut stack: Query<(&mut GoesAlong, &mut Transform), Without<InHand>>,
) {
    for (mut held, mut at) in &mut held {
        if let Some(own) = held.own.take() {
            *at = own;
        }
    }
    for (mut along, mut at) in &mut stack {
        if let Some(own) = along.own.take() {
            *at = own;
        }
    }
}

/// The hand's model, as it is loaded.
#[derive(Resource, Default)]
struct Model(Option<Handle<Mesh>>);

/// A hand's model: the hand it is of, its joints, and its material.
#[derive(Component)]
struct HandModel {
    of: Entity,
    side: Side,
    joints: Vec<Entity>,
    glass: Handle<HandMaterial>,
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
    let whole = model
        .0
        .get_or_insert_with(|| crate::assets::load_part(&server, MODEL, "hand"))
        .clone();
    for (entity, hand) in &hands {
        // Not loaded yet: again next frame.
        let Some(bound) = (meshes.get(&whole)).and_then(|m| skeleton::bound(m, hand.side)) else {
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
        let glass = materials.add(HandMaterial {
            hand: HandUniform::default(),
        });
        commands.spawn((
            Mesh3d(meshes.add(bound)),
            MeshMaterial3d(glass.clone()),
            SkinnedMesh {
                inverse_bindposes,
                joints: joints.clone(),
            },
            // Its box is that of the hand held straight.
            NoFrustumCulling,
            (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
            crate::front_room::in_both(),
            ChildOf(root),
        ));
        commands.entity(root).insert(HandModel {
            of: entity,
            side: hand.side,
            joints,
            glass,
        });
        commands.entity(entity).insert(Modelled);
    }
}

/// What the hand's middle is of, linear.
const SMOKE: Vec4 = Vec4::new(0.035, 0.04, 0.055, 1.0);
/// How much its middle hides, with nothing near it and on a figure.
const HIDES: [f32; 2] = [0.5, 0.38];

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
        *at = hand.now.model(model.side, hand.large * hand.shown);
        for (joint, posed) in (model.joints.iter()).zip(skeleton::posed(model.side, &hand.pose())) {
            if let Ok((mut at, _)) = places.get_mut(*joint) {
                at.set_if_neq(posed);
            }
        }
        // As clear as it is closed on something.
        let on = ((hand.bent - NEAR) / (ON - NEAR)).clamp(0.0, 1.0);
        let on = if hand.is_busy() { on } else { 0.0 };
        let hides = HIDES[0] + (HIDES[1] - HIDES[0]) * on;
        let wanted = HandUniform {
            rim: hands.paint.to_vec4() * 1.15,
            body: SMOKE,
            now: Vec4::new(hand.shown, hides, on, 0.0),
        };
        if (materials.get(&model.glass)).is_some_and(|m| m.hand != wanted)
            && let Some(mut glass) = materials.get_mut(&model.glass)
        {
            glass.hand = wanted;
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
    (drag, held, looks): (Res<Drag>, Query<&InHand>, Option<Res<Appearances>>),
    cells: Query<(Entity, &Spot, &Mesh3d, Option<&Cut>), (With<Outline>, Without<PieceAt>)>,
    mut lights: Query<(Entity, &ChildOf, &mut GroundLight)>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    let under = held.iter().next().map(|h| h.world.translation.xz());
    let wanted = hovering.0.as_deref().filter(|at| {
        let occupied = |at: &str| drag::occupied(&watch, looks.as_deref(), at);
        under.is_some()
            && (drag.0.as_ref())
                .is_some_and(|press| drag::drops_at(press, watch.turn.as_ref(), at, occupied))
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
const MOUSE_LIFTS: f32 = 0.07;

/// The mouse's hand is over the place of the board the mouse points at, held out from the camera, and its left
/// button is its grip.
fn point_with_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    level: Level,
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
        let lifts = if hand.holds() { MOUSE_LIFTS } else { 0.0 };
        let ground = level.high()?;
        let along = (ground - ray.origin.y) / ray.direction.y;
        let to = (along > 0.0).then(|| ray.origin + *ray.direction * along)?;
        let to = to + Vec3::Y * (MOUSE_OVER + lifts);
        let (yaw, ..) = eye.rotation().to_euler(EulerRot::YXZ);
        let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.2);
        let at = Transform::from_rotation(turn);
        Some(at.with_translation(to - palm(at, hand.grip, hand.side).at))
    })();
    if pointer.tracked != found.is_some() {
        pointer.tracked = found.is_some();
    }
    if let Some(found) = found {
        *at = found;
    }
    let closed = buttons.pressed(MouseButton::Left) && (hand.closed || !over_ui.is_over_ui());
    if hand.closed != closed {
        (hand.closed, hand.squeezed) = (closed, closed);
    }
}

/// The mouse as a hand held before the camera (`--vr-pull`): where the mouse was as its grip closed, in the
/// window, and which way it pointed then.
#[derive(Component, Default)]
struct HeldBeforeCamera(Option<(Vec2, Dir3)>);

/// Where that hand is before the camera, and how far it is drawn back for the mouse drawn down all of the window,
/// in metres.
const BEFORE_CAMERA: Vec3 = Vec3::new(0.13, -0.13, -0.42);
const DRAWN_BACK: f32 = 0.7;
/// How far it reaches below that and ahead.
const BELOW: Vec3 = Vec3::new(0.0, -0.05, -0.15);

fn hold_before_camera(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let hand = (GraspHand::new(Side::Right), RayPointer::bundle(8));
    commands
        .spawn((HeldBeforeCamera::default(), hand, Visibility::default()))
        .with_child(ray_pointer::bead(&mut meshes, &mut materials));
}

/// It points at the place of the board the mouse does (or the middle of the window, with no mouse there), and its
/// grip is the left button. While that is down it keeps pointing where it did, and the mouse drawn down draws it
/// back. Its fingers are as about a controller, the first held out from it.
fn pull_with_mouse(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    level: Level,
    over_ui: PointerOverUi,
    mut hands: Query<(
        &mut Transform,
        &mut RayPointer,
        &mut GraspHand,
        &mut HeldBeforeCamera,
    )>,
) {
    let Ok((mut at, mut pointer, mut hand, mut held)) = hands.single_mut() else {
        return;
    };
    let closed = buttons.pressed(MouseButton::Left) && (hand.closed || !over_ui.is_over_ui());
    let found = (|| {
        let window = windows.single().ok()?;
        let cursor = window.cursor_position().unwrap_or(window.size() / 2.0);
        let (camera, eye) = cameras.iter().find(|(c, _)| c.is_active)?;
        let by = nearer(&eye.compute_transform(), [BEFORE_CAMERA + BELOW]);
        let from = eye.transform_point(BEFORE_CAMERA * by);
        // It is the finger that points there, a little aside of where the hand is held.
        let finger = pointer.ray(&GlobalTransform::from(*at)).origin - at.translation;
        let ray = camera.viewport_to_world(eye, cursor).ok()?;
        let ground = level.high()?;
        let along = (ground - ray.origin.y) / ray.direction.y;
        let to = (along > 0.0).then(|| ray.origin + *ray.direction * along)?;
        let (began, way) = (held.0).unwrap_or((cursor, Dir3::new(to - from - finger).ok()?));
        held.0 = closed.then_some((began, way));
        let back = (cursor.y - began.y) / window.height() * DRAWN_BACK * by;
        Some(
            Transform::from_translation(from - *way * back + Vec3::Y * back * 0.5)
                .looking_to(way, Vec3::Y)
                .with_scale(Vec3::splat(by)),
        )
    })();
    if pointer.tracked != found.is_some() {
        pointer.tracked = found.is_some();
    }
    if let Some(found) = found {
        *at = found;
    }
    if hand.closed != closed {
        (hand.closed, hand.squeezed) = (closed, closed);
    }
    let touched = Touched {
        thumb: true,
        grip: true,
        grip_in: f32::from(u8::from(closed)),
        ..default()
    };
    hand.fingers = Some(curled(hand.side, touched.curls()));
}

/// A player's two hands in another module's test, as `vr.rs` has them there: the left, the right.
#[cfg(test)]
pub mod both_hands {
    use super::*;

    pub fn add(app: &mut App) -> [Entity; 2] {
        add_systems(app);
        app.init_resource::<Hovering>()
            .init_resource::<WatchStatus>()
            .init_resource::<bevy::picking::pointer::PointerMap>();
        if !app.world().contains_resource::<Net>() {
            app.insert_resource(Net::for_test().0);
        }
        [(Side::Left, 0), (Side::Right, 1)].map(|(side, number)| {
            let hand = (GraspHand::new(side), RayPointer::bundle(number));
            let hand = app.world_mut().spawn(hand).id();
            get::<RayPointer>(app, hand).tracked = true;
            // Out of the way of everything.
            put(app, hand, Vec3::new(side.sign() * 3.0, 0.0, 3.0));
            hand
        })
    }

    pub fn get<C: Component<Mutability = bevy::ecs::component::Mutable>>(
        app: &mut App,
        of: Entity,
    ) -> Mut<'_, C> {
        app.world_mut().get_mut::<C>(of).unwrap()
    }

    /// The controller held so that the thumb and the fingers of the player's own hand meet at `at`, which held far
    /// out are beyond it.
    pub fn put(app: &mut App, hand: Entity, at: Vec3) {
        let eyes = |eyes: Eyes| eyes.at().map(|e| e.translation);
        let eyes = app.world_mut().run_system_cached(eyes).unwrap();
        let of = get::<GraspHand>(app, hand);
        let (grip, side, full) = (of.grip, of.side, of.full || of.carries);
        let mut held = get::<Transform>(app, hand);
        let real = held.scale.x;
        let chest = eyes.map(|e| e - Vec3::Y * CHEST * real);
        for _ in 0..40 {
            let own = palm(*held, grip, side);
            let is = if full {
                own
            } else {
                stretched(own, chest, real)
            };
            held.translation += (at - is.at) * 0.5;
        }
    }

    /// The controller held so far back that its ray goes from `from` to `to`, and some frames passed.
    pub fn aim(app: &mut App, hand: Entity, from: Vec3, to: Vec3) {
        *get::<Transform>(app, hand) = Transform::from_translation(from).looking_at(to, Vec3::Y);
        for _ in 0..30 {
            app.update();
            let place = GlobalTransform::from(*get::<Transform>(app, hand));
            let origin = get::<RayPointer>(app, hand).ray(&place).origin;
            get::<Transform>(app, hand).translation += from - origin;
        }
        app.update();
    }

    /// The figure it points at from afar, and the one it holds.
    pub fn has(app: &mut App, hand: Entity) -> [Option<Entity>; 2] {
        let of = get::<GraspHand>(app, hand);
        [of.far, of.holds]
    }

    /// The grip itself closed or opened, and a few frames passed.
    pub fn squeeze(app: &mut App, hand: Entity, closed: bool) {
        let mut of = get::<GraspHand>(app, hand);
        (of.closed, of.squeezed) = (closed, closed);
        (0..3).for_each(|_| app.update());
    }

    /// Where the hand is drawn.
    pub fn drawn(app: &mut App, hand: Entity) -> Vec3 {
        get::<GraspHand>(app, hand).now.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How large a real hand is about a table of its own size.
    const REAL: f32 = 1.0;
    use crate::drag::DragPlugin;
    use crate::net::Request;
    use crate::net::api::{LegalSelection, Selections};
    use crate::play::Turn;
    use bevy::ecs::entity::EntityHashMap;
    use bevy::picking::backend::HitData;
    use bevy::picking::hover::HoverMap;
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui::InteractionDisabled;
    use bevy::ui_widgets::Button;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn figure(world: &mut World, x: f32, tall: f32) -> Figure {
        Figure {
            entity: world.spawn_empty().id(),
            foot: Vec3::new(x, 0.0, 0.0),
            top: Vec3::new(x, tall, 0.0),
            flat: false,
        }
    }

    #[test]
    fn a_hand_would_take_the_nearest_figure_and_goes_from_one_to_the_next_as_it_moves() {
        let mut world = World::new();
        let all = [
            figure(&mut world, 0.0, 0.03),
            figure(&mut world, 0.06, 0.03),
        ];
        let [a, b] = all.map(|f| f.entity);
        let on = |x: f32, y: f32, was: Option<Entity>| {
            nearest(Vec3::new(x, y, 0.0), was, &all).map(|(f, _, on)| (f.entity, on))
        };
        // Beside it, or over its head. Neither has to be touched.
        assert_eq!(on(-0.03, 0.02, None), Some((a, true)));
        assert_eq!(on(0.0, 0.09, None), Some((a, true)));
        assert_eq!(on(0.062, 0.03, None), Some((b, true)));
        // Further off it is only by it, and further still by none.
        assert_eq!(on(-0.07, 0.02, None), Some((a, false)));
        assert_eq!(on(-0.2, 0.02, None), None);
        assert_eq!(on(0.0, 0.3, None), None);
        // The one it would take is that a little further off than it would have become it.
        assert_eq!(on(-0.052, 0.02, None), Some((a, false)));
        assert_eq!(on(-0.052, 0.02, Some(a)), Some((a, true)));
        assert_eq!(on(-0.06, 0.02, Some(a)), Some((a, false)));
        // Half way to the next it does not flicker, and a millimetre or two on it is the next.
        for was in [a, b] {
            assert_eq!(on(0.0305, 0.02, Some(was)), Some((was, true)));
        }
        assert_eq!(on(0.0325, 0.02, Some(a)), Some((b, true)));
        assert_eq!(on(0.0275, 0.02, Some(b)), Some((a, true)));
        // One that is gone keeps nothing.
        let gone = world.spawn_empty().id();
        assert_eq!(on(-0.2, 0.02, Some(gone)), None);
    }

    #[test]
    fn a_free_hand_is_the_players_own_about_the_controller() {
        for side in [Side::Right, Side::Left] {
            // The grip straight up, as somebody holds a stick before them: the thumb is up and the palm looks to
            // the hand's other side, the fingers go ahead.
            let grip = Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
            let hold = palm(Transform::IDENTITY, grip, side);
            let model = hold.model(side, REAL);
            let way = |v: Vec3| model.rotation * v;
            let thumb = way(Vec3::X * -side.sign());
            assert!(thumb.y > 0.7 && thumb.x.abs() < 1e-5, "{side:?} {thumb}");
            assert!((way(Vec3::NEG_Y).x + side.sign()).abs() < 1e-5, "{side:?}");
            assert!(way(Vec3::NEG_Z).z < -0.7, "{side:?}");
            // The grip is in the hollow of its palm, and as far under its skin as a handle's middle is.
            let hollow = HOLLOW * Vec3::new(side.sign(), 1.0, 1.0);
            assert!(model.transform_point(hollow).length() < 1e-5);
            // On a usual controller the fingers go about where that aims, and no part of it is far off.
            let hold = palm(Transform::IDENTITY, usual_grip(side), side);
            assert!((hold.turn * Vec3::NEG_Z).dot(Vec3::NEG_Z) > 0.9);
            assert!(hold.at.length() < 0.1, "{}", hold.at);
        }
    }

    #[test]
    fn a_hand_held_out_goes_further_than_the_players_and_no_further_than_the_table() {
        let chest = Vec3::new(0.0, 0.2, 0.8);
        let at = |z: f32| Hold {
            at: Vec3::new(0.0, 0.2, z),
            ..default()
        };
        let ahead = |z: f32| at(z).at - stretched(at(z), Some(chest), REAL).at;
        // At ease it is the player's own.
        assert!(ahead(0.4).length() < 1e-6, "{}", ahead(0.4));
        // Held out it goes on beyond that, level, and the more so the further.
        let (some, more) = (ahead(0.25), ahead(0.1));
        assert!(some.z > 0.0 && more.z > some.z * 2.0, "{some} {more}");
        assert!(some.xy().length() < 1e-6);
        // All of a table is within an arm's reach, and nothing beyond it.
        assert!((ahead(-2.0).length() - FURTHEST).abs() < 1e-5);
        // Where the player's head is, is not known: the player's own place.
        assert_eq!(stretched(at(0.0), None, REAL), at(0.0));
    }

    #[test]
    fn a_hand_is_a_real_ones_size_over_the_board_and_small_on_a_small_figure() {
        let mut world = World::new();
        let small = [figure(&mut world, 0.0, 0.03)];
        let high = |y: f32| large_near(Vec3::new(0.0, y, 0.0), &small, REAL);
        assert_eq!(high(0.3), REAL);
        assert_eq!(large_near(Vec3::ZERO, &[], REAL), REAL);
        // The nearer the smaller, all the way down, and on it as small as suits it.
        let way: Vec<f32> = [0.24, 0.2, 0.16, 0.13, 0.05].map(high).to_vec();
        assert!(way.is_sorted_by(|a, b| a >= b), "{way:?}");
        assert!(way[1] < REAL && way[2] > way[4], "{way:?}");
        assert!((way[4] - 0.42).abs() < 1e-5, "{way:?}");
        // On a taller one it is larger, and never a giant's or a real one's.
        let tall = |tall: f32| large_on(&figure(&mut World::new(), 0.0, tall), REAL);
        assert!(tall(0.045) > tall(0.03) && tall(0.01) == ON_FIGURE[0]);
        assert_eq!(tall(0.2), ON_FIGURE[1]);
        // What it holds is as it stands on the board, and grows as it is lifted to what suits a real hand.
        assert_eq!(grown(0.5, 0.0, REAL), 1.0);
        assert_eq!(grown(0.5, -0.01, REAL), 1.0);
        assert!(grown(0.5, 0.03, REAL) > 1.0 && grown(0.5, 0.06, REAL) > grown(0.5, 0.03, REAL));
        assert_eq!(grown(0.5, 0.3, REAL) * 0.5, REAL);
        assert_eq!(grown(0.3, 0.3, REAL), GROWS);
    }

    /// Everything the player's own is measured by the room they are tracked in, which is drawn half as large
    /// about a table made twice as large.
    #[test]
    fn at_a_table_made_larger_the_hand_is_the_players_own_still() {
        let half = 0.5;
        let grip = usual_grip(Side::Right);
        let at = Transform::from_xyz(0.2, 0.3, 0.4).with_rotation(Quat::from_rotation_x(-0.4));
        let (own, less) = (
            palm(at, grip, Side::Right),
            palm(at.with_scale(Vec3::splat(half)), grip, Side::Right),
        );
        let off = |hold: Hold| hold.at - at.translation;
        assert!((off(own) * half).distance(off(less)) < 1e-6);
        assert!(own.turn.angle_between(less.turn) < 1e-3);
        // Held as far out to the player it goes on as far, to them.
        let further = |real: f32| {
            let held = Hold {
                at: Vec3::NEG_Z * 0.6 * real,
                ..default()
            };
            (stretched(held, Some(Vec3::ZERO), real).at - held.at) / real
        };
        assert!(further(1.0).length() > 0.05);
        assert!(further(1.0).distance(further(half)) < 1e-5);
        // A real one's size over the board is so much less there, and on a figure it is what it is on one
        // so much taller.
        assert_eq!(large_near(Vec3::ZERO, &[], half), half);
        let on = |tall: f32, real: f32| large_on(&figure(&mut World::new(), 0.0, tall), real);
        assert!((on(0.02, half) - on(0.04, REAL) * half).abs() < 1e-6);
        assert!((grown(0.2, 0.3, half) * 0.2 - half).abs() < 1e-6);
    }

    #[test]
    fn a_hand_that_has_hold_of_a_figure_leaves_it_in_the_players_sight() {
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
                let model = hold.model(side, large_on(&figure, REAL));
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

    /// As the board does (`board::offer_to_hands`): once the turn has one in hand none is offered to be moved,
    /// not even that one, until the turn is as it was.
    fn offer(
        mut commands: Commands,
        watch: Res<WatchStatus>,
        figures: Query<(Entity, Option<&Graspable>), With<PieceAt>>,
        mut taken_off: Local<Option<Graspable>>,
    ) {
        let begun = (watch.turn.as_ref()).is_some_and(|t| !t.gestures.is_empty());
        for (entity, offered) in &figures {
            if begun && let Some(offered) = offered.filter(|o| o.lifts.is_some()) {
                *taken_off = Some(offered.clone());
                commands.entity(entity).remove::<Graspable>();
            } else if !begun && let Some(offered) = taken_off.take() {
                commands.entity(entity).insert(offered);
            }
        }
    }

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
                (
                    |figures: Query<&Transform, With<PieceAt>>, mut stood: ResMut<Stood>| {
                        stood.0 = figures.iter().next().copied();
                    },
                    offer.in_set(Laid),
                ),
            );
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
            let figure = app
                .world_mut()
                .spawn((
                    PieceAt::for_test("a1", "pawn", "white"),
                    Graspable {
                        cell: "a1".into(),
                        lifts: Some(Lifts::Picked(vec![Gesture::pos("a1")])),
                        foot: Vec3::ZERO,
                        top: Vec3::Y * 0.04,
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
            let own = palm(Transform::IDENTITY, usual_grip(Side::Right), Side::Right);
            *self.get::<Transform>(hand) = Transform::from_translation(at - own.at);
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

        // Nor does it leave the player's own hand for it: a line round the figure says which it is.
        assert!(table.is_marked());
        let own = Vec3::new(0.12, 0.05, 0.01);
        assert!(table.hand().now.at.distance(own) < 1e-4);

        table.close(true);
        assert!(table.hand().holds());
        assert!(!table.is_marked());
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
        // The hand goes to it, and not it to the hand.
        let (before, stands) = (table.drawn(), Vec3::new(0.1, 0.0, 0.0));
        assert!(before.distance(stands) < 1e-6, "{before}");
        table.put(own);
        assert!(table.drawn().distance(stands) < 1e-6, "{}", table.drawn());
        let held_by = Vec3::new(0.1, 0.04 * ABOUT, 0.0);
        assert!(table.hand().now.at.distance(held_by) < 1e-3);
        // It goes with the hand, as far as that does; for all others it is where it stands.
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
    fn a_figure_grows_with_the_hand_as_it_is_lifted_and_is_its_own_size_once_down() {
        let mut table = Table::new();
        let footing = Footing {
            surface: 0.0,
            tallest: 0.04,
            pitch: 0.1,
        };
        let root = (BoardRoot::default(), footing, Transform::default());
        table.app.world_mut().spawn(root);
        let size = |table: &Table| {
            let at = table.app.world().get::<GlobalTransform>(table.figure);
            at.unwrap().to_scale_rotation_translation().0.x
        };
        let on = table.hand().large;
        assert!((on - 0.04 * BY_HEIGHT).abs() < 0.01, "small on it: {on}");
        table.close(true);
        assert!((size(&table) - 1.0).abs() < 0.02, "as it stands");
        // Lifted, both are larger, by as much as each other, and the hand is the player's own again.
        let over = |y: f32| Vec3::new(0.12, y, 0.01);
        table.put(over(0.1));
        let some = size(&table);
        table.put(over(0.25));
        let all = size(&table);
        assert!(some > 1.1 && all > some, "{some} {all}");
        assert!((all - REAL / on).abs() < 0.02, "{all}");
        assert!((table.hand().large - REAL).abs() < 0.02);
        assert!(table.hand().now.at.distance(over(0.25)) < 0.002);
        // For all others it is as it stands.
        let stood = table.app.world().resource::<Stood>().0.unwrap();
        assert_eq!(stood.scale, Vec3::ONE);
        // Brought down again it is its own size, and stands on the board, not in it.
        table.put(over(0.0));
        assert!((size(&table) - 1.0).abs() < 0.05, "{}", size(&table));
        assert!(table.drawn().y >= CLEAR * 0.9, "{}", table.drawn());
        // Let go of high over it, it goes on from there, as large as it was.
        table.put(over(0.25));
        table.over(Some("a2"));
        table.close(false);
        let from = table.told[0].from.scale.x;
        assert!((from - all).abs() < 0.03, "{from}");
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

    impl Table {
        /// The same with nothing to move: the figure may only be looked at, and the turn is another seat's.
        fn to_look_at() -> Self {
            let mut table = Table::new();
            table.app.world_mut().resource_mut::<WatchStatus>().turn = None;
            table.waits_for(None);
            table.felt = 0;
            table.put(Vec3::new(0.12, 0.05, 0.01));
            table
        }

        /// What a click on the figure makes now.
        fn waits_for(&mut self, gestures: Option<Vec<Gesture>>) {
            let figure = self.figure;
            self.get::<Graspable>(figure).lifts = gestures.map(Lifts::Picked);
            for _ in 0..30 {
                self.update();
            }
        }

        fn is_marked(&self) -> bool {
            self.app.world().get::<Marked>(self.figure).is_some()
        }

        fn moment(&self) -> Option<&str> {
            let moment = self.app.world().get::<rig::Holds>(self.figure);
            moment.map(|m| m.0.as_str())
        }
    }

    #[test]
    fn of_a_figure_and_a_corner_the_nearer_is_taken_and_only_that() {
        let mut table = Table::new();
        let beside = Vec3::new(0.13, 0.05, 0.03);
        let corner = (
            Handhold {
                there: true,
                kind: Kind::Corner,
            },
            Transform::from_translation(beside),
        );
        let corner = table.app.world_mut().spawn(corner).id();
        // At the corner: its grip is that one's, and the figure beside it stays where it is.
        table.put(beside);
        assert_eq!(table.hand().on, None);
        assert!(table.hand().on_handhold().unwrap().distance(beside) < 1e-5);
        assert_eq!(table.aims(), Aims::Nothing, "nor does it point at anything");
        table.squeeze(true);
        assert_eq!(table.hand().takes(), Some(corner));
        assert!(table.hand().uses_grip() && !table.hand().holds());
        // Drawn away with the grip closed it has the corner still, and picks up nothing on its way.
        table.put(Vec3::new(0.1, 0.03, 0.0));
        assert_eq!(table.hand().takes(), Some(corner));
        assert!(!table.hand().holds() && !table.presses());
        table.squeeze(false);
        assert_eq!(table.hand().takes(), None);
        assert!(!table.hand().uses_grip() && table.told.is_empty());
        // With the figure nearer, the grip is the figure's; nor is a corner that is not there one.
        table.put(Vec3::new(0.1, 0.03, 0.0));
        table.squeeze(true);
        assert!(table.hand().holds() && table.hand().takes().is_none());
        table.squeeze(false);
        table.get::<Handhold>(corner).there = false;
        table.put(beside);
        assert_eq!(table.hand().on_handhold(), None);
    }

    #[test]
    fn a_grip_that_is_to_do_something_is_known_before_it_closes() {
        let mut table = Table::new();
        let away = Vec3::new(0.3, 0.1, 0.2);
        let edge = (
            Handhold {
                there: true,
                kind: Kind::Edge(0.1),
            },
            Transform::from_translation(away),
        );
        let edge = table.app.world_mut().spawn(edge).id();
        table.put(away + Vec3::Z * 0.2);
        assert!(!table.hand().has_use_for_grip());
        // Near it, and not drawn onto it, so that it can point on.
        table.put(away + Vec3::Z * 0.085);
        assert!(!table.hand().is_busy() && table.hand().has_use_for_grip());
        table.squeeze(true);
        assert_eq!(table.hand().takes(), Some(edge));
        assert!(table.hand().has_use_for_grip());
        table.squeeze(false);
        table.put(away + Vec3::Z * 0.2);
        assert!(!table.hand().has_use_for_grip());
        let hand = table.hand;
        table.get::<GraspHand>(hand).full = true;
        assert!(table.hand().has_use_for_grip(), "it has something in it");
    }

    #[test]
    fn the_trigger_takes_no_corner_and_a_hand_with_something_in_it_takes_nothing() {
        let mut table = Table::new();
        let away = Vec3::new(0.3, 0.1, 0.2);
        let corner = (
            Handhold {
                there: true,
                kind: Kind::Corner,
            },
            Transform::from_translation(away),
        );
        let corner = table.app.world_mut().spawn(corner).id();
        table.put(away);
        assert!(table.hand().on_handhold().is_some());
        table.close(true);
        assert_eq!(table.hand().takes(), None, "it is a click");
        table.close(false);
        // What is in the hand is let go of first, and the corner is taken by the next grip.
        let hand = table.hand;
        table.get::<GraspHand>(hand).full = true;
        table.put(away);
        assert_eq!(table.hand().on_handhold(), None);
        table.squeeze(true);
        assert!(table.hand().uses_grip() && table.hand().takes().is_none());
        table.get::<GraspHand>(hand).full = false;
        table.put(away);
        assert_eq!(table.hand().takes(), None, "one grip does one thing");
        table.squeeze(false);
        table.put(away);
        table.squeeze(true);
        assert_eq!(table.hand().takes(), Some(corner));
    }

    #[test]
    fn a_figure_is_picked_up_to_be_looked_at_and_is_back_wherever_the_grip_opens() {
        let mut table = Table::to_look_at();
        assert!(!table.app.world().resource::<Hands>().out);
        assert!(table.hand().out && table.hand().on == Some(table.figure));
        assert!(table.is_marked(), "there is a line round it in reach");
        table.close(true);
        assert!(table.hand().holds());
        assert_eq!(table.felt, 1);
        assert_eq!(table.aims(), Aims::Nothing, "nothing under it is lit");
        assert!(!table.app.world().resource::<Drag>().pressed());
        assert_eq!(table.moment(), Some(rig::HELD), "whoever's it is");
        // It goes with the hand, and for all others stands where it did.
        let before = table.drawn();
        table.put(Vec3::new(0.32, 0.10, 0.06));
        assert!(table.drawn().distance(before) > 0.15);
        assert!(!table.is_marked());
        let stood = table.app.world().resource::<Stood>().0.unwrap();
        assert_eq!(stood.translation, Vec3::new(0.1, 0.0, 0.0));
        table.over(Some("a2"));
        table.close(false);
        assert!(!table.hand().holds());
        assert_eq!(table.moment(), None);
        assert!(table.told.is_empty() && table.requests.try_iter().count() == 0);
        let world = table.app.world();
        assert!(world.get::<InHand>(table.figure).is_none());
        assert_eq!(
            world.get::<Pickable>(table.figure),
            Some(&Pickable::default())
        );
    }

    /// Where a hand's first finger is in the world: its first joint, and its tip.
    fn finger(hand: &GraspHand) -> [Vec3; 2] {
        let model = hand.now.model(hand.side, hand.large);
        let posed = skeleton::posed(hand.side, &hand.pose());
        let tip = skeleton::fingertip(hand.side, &hand.pose());
        [posed[4].translation, tip].map(|at| model.transform_point(at))
    }

    #[test]
    fn a_hand_with_nothing_near_it_points_and_its_ray_comes_out_of_its_finger() {
        // Whether figures may be moved now or only looked at, and with a hand over nothing.
        for mut table in [Table::new(), Table::to_look_at()] {
            assert!(!table.hand().points, "it is on the figure");
            table.put(Vec3::new(0.5, 0.05, 0.0));
            assert!(table.hand().points && table.hand().shown > 0.9);
            assert_eq!(table.aims(), Aims::Ahead);
            let world = table.app.world();
            let place = world.get::<GlobalTransform>(table.hand).unwrap();
            let ray = (world.get::<RayPointer>(table.hand).unwrap()).ray(place);
            let [root, tip] = finger(table.hand());
            assert!((ray.origin.distance(tip) - BEFORE_TIP).abs() < 1e-3);
            assert!(ray.get_point(BEFORE_TIP).distance(tip) < 1e-3);
            assert!((tip - root).normalize().distance(*ray.direction) < 1e-2);
            // It points on while its trigger is pulled, though it comes by a figure.
            let hand = table.hand;
            table.get::<RayPointer>(hand).squeeze(1.0);
            table.close(true);
            table.put(Vec3::new(0.12, 0.05, 0.01));
            assert!(table.hand().points && !table.hand().holds());
            table.get::<RayPointer>(hand).squeeze(0.0);
            table.close(false);
            table.put(Vec3::new(0.12, 0.05, 0.01));
            assert!(!table.hand().points && table.hand().on.is_some());
            assert_eq!(table.aims(), Aims::Nothing, "no beam from a hand on one");
        }
    }

    /// Fingers as they are about a controller, the first so far on its trigger.
    fn about_controller(trigger_in: f32) -> Fingers {
        let touched = Touched {
            thumb: true,
            trigger: true,
            trigger_in,
            grip: true,
            ..default()
        };
        curled(Side::Right, touched.curls())
    }

    #[test]
    fn a_trigger_pulled_bends_the_finger_and_does_not_turn_the_aim_aside() {
        let mut table = Table::new();
        table.put(Vec3::new(0.5, 0.05, 0.0));
        let hand = table.hand;
        let made = (table.ray(), finger(table.hand())[1]);
        let mut with = |fingers: Option<Fingers>| {
            table.get::<GraspHand>(hand).fingers = fingers;
            (0..30).for_each(|_| table.update());
            assert!(table.hand().points);
            (table.ray(), finger(table.hand())[1])
        };
        let on = with(Some(about_controller(0.0)));
        let pulled = with(Some(about_controller(1.0)));
        // The finger is where the player's own is, and goes in with the trigger.
        assert!(on.1.distance(made.1) > 0.03 && pulled.1.distance(on.1) > 0.01);
        for (ray, _) in [on, pulled] {
            assert!(ray.origin.distance(made.0.origin) < 1e-4);
            assert!(ray.direction.distance(*made.0.direction) < 1e-4);
        }
        // Nothing known of them any more, the hand is as it is made to be.
        assert!(with(None).1.distance(made.1) < 1e-3);
    }

    #[test]
    fn a_hand_has_the_players_fingers_until_it_has_something_in_it() {
        let mut table = Table::new();
        let hand = table.hand;
        table.get::<GraspHand>(hand).fingers = Some(about_controller(0.0));
        let follows = |table: &Table| table.hand().follows.map_or(0.0, |(_, share)| share);
        (0..30).for_each(|_| table.update());
        assert!(table.hand().on.is_some() && follows(&table) > 0.99);
        // About a figure it is made to be about that: the player's own would go through it.
        table.close(true);
        table.put(Vec3::new(0.12, 0.05, 0.01));
        assert!(table.hand().holds() && follows(&table) < 0.01);
        table.close(false);
        (0..30).for_each(|_| table.update());
        assert!(!table.hand().holds() && follows(&table) > 0.99);
        // Nor are they in the hand that has the slate.
        table.get::<GraspHand>(hand).full = true;
        (0..30).for_each(|_| table.update());
        assert!(follows(&table) < 0.01);
    }

    #[test]
    fn a_hand_lies_where_the_joints_of_the_players_own_have_it() {
        for side in [Side::Right, Side::Left] {
            let own = Transform::from_xyz(0.02, -0.03, 0.11).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                0.3,
                0.5,
                -0.2,
            ));
            let at = Transform::from_xyz(0.4, 1.0, -0.2).with_rotation(Quat::from_rotation_y(1.0));
            let model = palm(at, grip_for(own, side), side).model(side, REAL);
            let wanted = at * own;
            assert!(model.translation.distance(wanted.translation) < 1e-5);
            assert!(model.rotation.angle_between(wanted.rotation) < 1e-3);
        }
    }

    #[test]
    fn a_hand_closed_about_nothing_or_about_the_slate_has_no_beam() {
        let mut table = Table::to_look_at();
        table.put(Vec3::new(0.5, 0.05, 0.0));
        // A tap is none of that: what it is on is looked at closer.
        table.close(true);
        assert!(table.hand().points);
        table.put(Vec3::new(0.5, 0.05, 0.0));
        assert!(!table.hand().points && table.hand().bent > 0.95);
        assert_eq!(table.aims(), Aims::Nothing);
        table.close(false);
        assert!(table.hand().points);
        let hand = table.hand;
        table.get::<GraspHand>(hand).full = true;
        table.update();
        assert!(!table.hand().points && table.hand().shown > 0.9);
        assert_eq!(table.aims(), Aims::Nothing);
    }

    #[test]
    fn a_controller_is_a_hand_to_look_with_only_near_a_figure() {
        let mut table = Table::to_look_at();
        // Away from it: a beam, for the buttons and the panels.
        table.put(Vec3::new(0.4, 0.05, 0.0));
        assert!(!table.hand().out && !table.hand().is_busy());
        assert_eq!(table.aims(), Aims::Ahead);
        assert_eq!(table.hand().is_at(), None);
        assert!(table.hand().shown > 0.9, "it is a hand all the same");
        assert!(!table.is_marked(), "nor has the figure a line still");
        // Its grip closed there does nothing, nor as it then comes by a figure.
        table.close(true);
        table.put(Vec3::new(0.4, 0.06, 0.0));
        table.put(Vec3::new(0.12, 0.05, 0.01));
        assert!(!table.hand().out && !table.hand().is_busy());
        table.close(false);
        table.put(Vec3::new(0.12, 0.05, 0.01));
        assert!(table.hand().out);
        // One with something else in it is none.
        let hand = table.hand;
        table.get::<GraspHand>(hand).full = true;
        table.update();
        assert!(!table.hand().out);
    }

    #[test]
    fn a_figure_looked_at_is_put_back_once_the_board_waits_for_something() {
        let mut table = Table::to_look_at();
        table.close(true);
        table.put(Vec3::new(0.32, 0.10, 0.06));
        table.waits_for(Some(vec![Gesture::pos("a1")]));
        assert!(!table.hand().holds());
        let world = table.app.world();
        assert!(world.get::<InHand>(table.figure).is_none());
        assert!(world.resource::<Hands>().out);
    }

    impl Table {
        /// The controller held so far back that its ray goes from `from` to `to`.
        fn aim(&mut self, from: Vec3, to: Vec3) {
            let hand = self.hand;
            let way = Transform::from_translation(from).looking_at(to, Vec3::Y);
            *self.get::<Transform>(hand) = way;
            for _ in 0..30 {
                self.update();
                let origin = self.ray().origin;
                self.get::<Transform>(hand).translation += from - origin;
            }
            self.update();
        }

        /// The same, at the figure.
        fn aim_at_figure(&mut self) {
            self.aim(Vec3::new(0.1, 0.3, 0.7), Vec3::new(0.1, 0.02, 0.0));
        }

        fn ray(&self) -> Ray3d {
            let world = self.app.world();
            let place = world.get::<GlobalTransform>(self.hand).unwrap();
            (world.get::<RayPointer>(self.hand).unwrap()).ray(place)
        }

        /// The grip itself, and not the trigger.
        fn squeeze(&mut self, closed: bool) {
            let hand = self.hand;
            self.get::<GraspHand>(hand).squeezed = closed;
            self.close(closed);
        }

        /// The hand drawn back a metre a second, for so many frames.
        fn yank(&mut self, frames: usize) {
            let hand = self.hand;
            for _ in 0..frames {
                self.get::<Transform>(hand).translation.z += 0.02;
                self.update();
            }
        }

        fn pointer(&self) -> &RayPointer {
            self.app.world().get::<RayPointer>(self.hand).unwrap()
        }

        fn presses(&self) -> bool {
            self.app.world().resource::<Drag>().pressed()
        }
    }

    #[test]
    fn a_figure_pointed_at_from_afar_has_a_line_round_it_and_a_strand_to_it() {
        for mut table in [Table::new(), Table::to_look_at()] {
            table.put(Vec3::new(0.6, 0.05, 0.0));
            assert!(table.hand().far.is_none() && table.hand().line.is_none());
            assert!(!table.is_marked());
            table.felt = 0;
            table.aim_at_figure();
            assert_eq!(table.hand().far, Some(table.figure));
            assert!(!table.hand().is_busy() && table.hand().points);
            assert_eq!(table.felt, 1, "it is felt once");
            assert!(table.is_marked());
            assert!(table.pointer().shown_otherwise, "and no bead there");
            let line = table.hand().line.unwrap();
            let [_, tip] = finger(table.hand());
            assert!(line.from.distance(tip) < 1e-3);
            assert!(line.to.distance(Vec3::new(0.1, 0.024, 0.0)) < 1e-3);
            assert!(line.holds == 0.0 && !line.flies);
            // A button before it is what is pointed at, and lights by itself.
            let hand = table.hand;
            table
                .get::<RayPointer>(hand)
                .meets_for_test(Meets::Interface, Some(0.3));
            for _ in 0..30 {
                table.update();
            }
            assert!(table.hand().far.is_none() && table.hand().line.is_none());
            assert!(!table.pointer().shown_otherwise);
            assert!(!table.is_marked());
        }
    }

    #[test]
    fn what_may_be_clicked_on_a_panel_has_a_strand_to_it_and_nothing_else_has() {
        let mut table = Table::to_look_at();
        table.aim(Vec3::new(0.6, 0.3, 0.7), Vec3::new(0.6, 0.35, 0.0));
        let hand = table.hand;
        table.get::<RayPointer>(hand).on_panel_for_test(0.5);
        let world = table.app.world_mut();
        world.init_resource::<HoverMap>();
        let panel = world.spawn_empty().id();
        let root = world.spawn(UiTargetCamera(panel)).id();
        let button = world.spawn((Button, ChildOf(root))).id();
        let word = world.spawn(ChildOf(button)).id();
        let over = |table: &mut Table, what: Entity| {
            let id = *table.app.world().get::<PointerId>(hand).unwrap();
            let hits: EntityHashMap<HitData> =
                [(what, HitData::new(panel, 0.0, None, None))].into();
            let mut hovers = table.app.world_mut().resource_mut::<HoverMap>();
            hovers.insert(id, hits);
            table.update();
            table.hand().line
        };
        // The beam is on its word, and so on it: the strand goes from the finger to where that is.
        let line = over(&mut table, word).unwrap();
        let [_, tip] = finger(table.hand());
        assert!(line.from.distance(tip) < 1e-3);
        assert!(line.to.distance(table.ray().get_point(0.5)) < 1e-3);
        assert!(line.holds == 0.0 && line.taut == 0.0 && !line.flies);
        assert!(table.hand().far.is_none());
        // Pressed, it is as bright as one that has hold of a figure.
        table.get::<RayPointer>(hand).squeeze(1.0);
        assert_eq!(over(&mut table, button).unwrap().holds, 1.0);
        table.get::<RayPointer>(hand).squeeze(0.0);
        // Beside it on the panel, and on one that is turned off, there is none.
        assert_eq!(over(&mut table, root), None);
        let mut off = table.app.world_mut().entity_mut(button);
        off.insert(InteractionDisabled);
        assert_eq!(over(&mut table, word), None);
        let mut on = table.app.world_mut().entity_mut(button);
        on.remove::<InteractionDisabled>();
        assert!(over(&mut table, word).is_some());
        // Nor from a hand with the slate in it: the other's has one to what is on that.
        table.get::<GraspHand>(hand).full = true;
        assert_eq!(over(&mut table, word), None);
        table.get::<GraspHand>(hand).full = false;
        for _ in 0..30 {
            table.update();
        }
        assert!(over(&mut table, word).is_some());
    }

    #[test]
    fn a_figure_yanked_at_flies_over_and_is_caught() {
        let mut table = Table::new();
        table.aim_at_figure();
        table.felt = 0;
        table.squeeze(true);
        // Taken hold of, and nothing has happened yet, however long it is held.
        for _ in 0..40 {
            table.update();
        }
        assert_eq!(table.felt, 1);
        assert!(table.hand().pulls.is_some() && !table.hand().is_busy() && !table.presses());
        assert!(table.hand().line.unwrap().holds == 1.0 && table.hand().bent < 0.95);
        assert!(table.hand().has_hold_from_afar());
        assert_eq!(table.aims(), Aims::Nothing);
        assert_eq!(table.drawn(), Vec3::new(0.1, 0.0, 0.0));
        // Yanked at, it is in hand as one picked up beside the hand is, and on its way.
        table.yank(5);
        assert!(table.hand().holds() && table.presses());
        assert_eq!(table.felt, 2);
        assert_eq!(table.moment(), Some(rig::HELD));
        assert!(table.hand().line.unwrap().flies);
        assert_eq!(table.aims(), Aims::Nothing, "nothing is under it yet");
        let far = |t: &Table| t.drawn().distance(t.hand().now.at);
        let (hand, off) = (table.hand().now.at, far(&table));
        assert!(off > 0.3);
        let (mut frames, mut bent) = (0, 0.0_f32);
        while table.hand().line.is_some() {
            let before = table.drawn();
            table.update();
            assert!(table.drawn().distance(before) < 0.09, "it jumps nowhere");
            // How far it is over the straight way there.
            let come = 1.0 - (hand.z - table.drawn().z) / hand.z;
            bent = bent.max(table.drawn().y - hand.y * come);
            frames += 1;
            assert!(frames < 40);
        }
        assert!(frames > 8, "{frames}");
        assert!(bent > 0.05, "in an arc: {bent}");
        // Caught: that is felt, and it is in the hand like any other.
        assert_eq!(table.felt, 3);
        assert!(far(&table) < 0.1, "{}", far(&table));
        for _ in 0..30 {
            table.update();
        }
        assert!(table.hand().bent > 0.9);
        let before = table.drawn();
        let hand = table.hand;
        table.get::<Transform>(hand).translation.x += 0.2;
        table.update();
        assert!((table.drawn().x - before.x - 0.2).abs() < 0.02);
        assert_ne!(table.aims(), Aims::Nothing);
        table.over(Some("a2"));
        table.squeeze(false);
        assert!(!table.hand().holds());
        assert_eq!(table.told.len(), 1);
    }

    #[test]
    fn a_figure_not_yanked_at_or_let_go_of_on_its_way_is_where_it_stood() {
        let mut table = Table::new();
        let before = table.turn().clone();
        table.aim_at_figure();
        table.squeeze(true);
        assert!(!table.hand().has_hold_from_afar(), "no longer than a tap");
        table.squeeze(false);
        assert!(table.hand().pulls.is_none());
        table.yank(5);
        assert!(!table.hand().is_busy() && !table.presses());
        assert_eq!(table.turn(), &before);
        assert_eq!(table.requests.try_iter().count(), 0);
        // On its way, over a space it could go to.
        table.aim_at_figure();
        table.squeeze(true);
        table.yank(5);
        assert!(table.hand().holds() && table.hand().line.is_some());
        table.squeeze(false);
        table.update();
        assert!(!table.hand().holds() && !table.presses());
        assert_eq!(table.turn(), &before);
        assert_eq!(table.requests.try_iter().count(), 0);
    }

    #[test]
    fn a_figure_to_look_at_is_had_from_afar_too_and_the_trigger_pulls_none() {
        let mut table = Table::to_look_at();
        table.aim_at_figure();
        // The trigger is a click there, as from any pointer.
        table.close(true);
        assert!(table.hand().pulls.is_none());
        table.yank(5);
        assert!(!table.hand().holds());
        table.close(false);
        table.aim_at_figure();
        table.squeeze(true);
        assert_eq!(table.moment(), None, "it stands there still");
        table.yank(5);
        assert!(table.hand().holds() && !table.presses());
        assert_eq!(table.moment(), Some(rig::HELD));
        for _ in 0..40 {
            table.update();
        }
        assert!(table.hand().line.is_none());
        assert!(table.drawn().distance(table.hand().now.at) < 0.1);
        table.squeeze(false);
        assert!(!table.hand().holds() && table.told.is_empty());
    }

    #[test]
    fn both_grips_closed_are_the_maps_though_one_points_at_a_figure() {
        let mut table = Table::new();
        table.aim_at_figure();
        let other = (
            GraspHand::new(Side::Left),
            RayPointer::bundle(1),
            Transform::from_xyz(-0.6, 0.3, 0.3),
        );
        let other = table.app.world_mut().spawn(other).id();
        table.get::<RayPointer>(other).tracked = true;
        table.squeeze(true);
        assert!(table.hand().pulls.is_some());
        table.get::<GraspHand>(other).squeezed = true;
        table.get::<GraspHand>(other).closed = true;
        table.yank(5);
        assert!(table.hand().pulls.is_none() && !table.hand().holds());
        // Nor has the one still closed hold of anything once the other is open.
        table.get::<GraspHand>(other).squeezed = false;
        table.get::<GraspHand>(other).closed = false;
        table.aim_at_figure();
        table.yank(5);
        assert!(!table.hand().holds() && !table.presses());
    }

    #[test]
    fn both_grips_closed_at_once_are_the_maps_and_no_figures() {
        let mut table = Table::to_look_at();
        let other = GraspHand::new(Side::Left);
        let other = (
            other,
            RayPointer::bundle(1),
            Transform::from_xyz(-0.6, 0.3, 0.3),
        );
        let other = table.app.world_mut().spawn(other).id();
        table.get::<RayPointer>(other).tracked = true;
        table.close(true);
        assert!(table.hand().holds());
        table.get::<GraspHand>(other).closed = true;
        table.close(true);
        assert!(!table.hand().is_busy(), "it gives way");
        // Long after, the other hand is free to do what it likes.
        table.get::<GraspHand>(other).closed = false;
        table.close(false);
        table.close(true);
        table.put(Vec3::new(0.32, 0.10, 0.06));
        table.get::<GraspHand>(other).closed = true;
        table.close(true);
        assert!(table.hand().holds());
    }

    #[test]
    fn a_figure_in_the_hand_has_a_moment_of_its_own_until_it_is_let_go() {
        for mut table in [Table::new(), Table::to_look_at()] {
            assert_eq!(table.moment(), None);
            table.close(true);
            assert_eq!(table.moment(), Some(rig::HELD));
            table.close(false);
            assert_eq!(table.moment(), None);
            // Not with the pieces kept still.
            table.app.insert_resource(Graphics {
                still_pieces: true,
                ..default()
            });
            table.close(true);
            assert!(table.hand().holds());
            assert_eq!(table.moment(), None);
        }
    }

    #[test]
    fn figures_are_looked_at_while_the_board_waits_for_nothing() {
        let option = |gestures: Vec<Gesture>| LegalSelection {
            notation: "x".into(),
            action: "x".into(),
            gestures,
            ..Default::default()
        };
        let choice = |value: &str| Gesture {
            kind: "choice".into(),
            value: value.into(),
        };
        let turn = |options: Vec<LegalSelection>| {
            let mut turn = Turn::new(1);
            turn.answered(Selections {
                seat: 1,
                ply: 3,
                made: vec![],
                options,
                complete: false,
                may_end: false,
                state: None,
            });
            turn
        };
        assert_eq!(looks_free(None, false), Some(true), "another seat's turn");
        assert_eq!(looks_free(Some(&Turn::new(1)), false), None, "asking");
        // An action to be chosen first.
        let actions = turn(vec![
            option(vec![choice("walk"), Gesture::pos("a1")]),
            option(vec![choice("rest")]),
        ]);
        assert_eq!(looks_free(Some(&actions), false), Some(true));
        assert_eq!(looks_free(Some(&actions), true), Some(false), "a target");
        let place = turn(vec![
            option(vec![Gesture::pos("a1")]),
            option(vec![Gesture::pos("a2")]),
        ]);
        assert_eq!(looks_free(Some(&place), false), Some(false));
    }

    #[test]
    fn a_hand_takes_hold_of_nothing_it_is_not_on_nor_with_a_grip_closed_long_since() {
        let mut table = Table::new();
        // Closed away from it, then brought to it: too late.
        table.put(Vec3::new(0.5, 0.05, 0.0));
        assert_eq!(table.aims(), Aims::Ahead);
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
