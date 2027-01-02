//! The table in a headset, through OpenXR (SteamVR): `--vr`, in a build with the `vr` feature.
//!
//! First steps (docs/plan.md, VR): the environment chosen, at its real size, drawn for each
//! eye, with the player sat at the table, and a controller in each hand that points and
//! clicks, and a menu that opens in front of them (`vr_panels.rs`), and the game's panel beside
//! the table. The window's own camera rests meanwhile (`window_rests.rs`), and the second eye reads
//! the sun's shadows drawn for the first (`eye_shadows.rs`).
//!
//! **Where the player sits.** The headset's poses are in the room's own space, under the
//! tracking root. The root is placed so that the head, wherever it is in the room, is at the
//! eye point of someone sat at the table and turned to it (`seat_root`): once when the headset
//! is first tracked, and again whenever Home is pressed. So a chair, a sofa or the floor all
//! do, at the cost of the room's floor not being the environment's.
//!
//! **Controllers.** Each is a `RayPointer` (`ray_pointer.rs`) along its aim: the trigger is a
//! click on what it points at. One button plays the move being built and another goes back,
//! as Enter and Backspace do. What the client asks OpenXR for is a few actions (`Input`); which
//! button of which controller each is, is suggested per kind of controller (`BINDINGS`) and
//! is the runtime's to decide: SteamVR maps a controller it knows onto one of these, and lets
//! the player change it.
//!
//! **The player's own fingers.** A controller that feels them has the hand drawn with theirs (`grasp/fingers.rs`):
//! by the joints of their hand where the runtime tells of those (`Skeletons`; SteamVR does for the Steam Frame's
//! and the Index's, which feel each finger along the handle), else by what they touch (`Input::ThumbOn` and those
//! after it).
//!
//! **The HUD** (`vr_hud.rs`) is carried with the head: this module tells it where the head is
//! each frame, after the headset's eyes are placed, and turns it on and off from a button (the
//! Steam Frame's right Y; the left grip of controllers with no button to spare).
//!
//! **The action buttons** (`slab_buttons.rs`) lie on the board: this module lays them there and puts
//! them away from a button (the Steam Frame's right bumper), and has a hand feel what its pointer is
//! told to (`ray_pointer::Pulse`), through the controller's own haptics.

#[cfg(any(feature = "vr", test))]
use bevy::prelude::*;

#[cfg(any(feature = "vr", test))]
use crate::environment::SEAT_DISTANCE;
#[cfg(any(feature = "vr", test))]
use crate::grip_taps::Tapped;

/// How far above the table top the eyes of someone sat at it are, in metres: kneeling on a
/// cushion at a low table, or on a chair at a higher one.
#[cfg(any(feature = "vr", test))]
const EYE_HEIGHT: f32 = 0.45;
/// How far ahead of a cushion's middle the head of whoever kneels on it is.
#[cfg(any(feature = "vr", test))]
const HEAD_AHEAD: f32 = 0.1;
/// A table laid whose seat is further than this from where the player was sat has them sat again.
#[cfg(any(feature = "vr", test))]
const SEAT_ELSEWHERE: f32 = 0.08;

/// Whether a player sat so far from the table's middle is to be sat again at a table whose seat is there now, once a
/// game lies on it: one laid for another game may be wider or narrower (`table_size.rs`).
#[cfg(any(feature = "vr", test))]
fn sits_elsewhere(sat: f32, seat: f32, laid: bool) -> bool {
    laid && (sat - seat).abs() > SEAT_ELSEWHERE
}

/// Where the eyes of the player sat at the table are, in their own metres: on the first seat's side (+z), as
/// the flat camera starts, and `further` out at a table made larger, whose edge is as much nearer them.
#[cfg(any(feature = "vr", test))]
fn eye_point(seat_distance: Option<f32>, further: f32) -> Vec3 {
    let distance = seat_distance.unwrap_or(SEAT_DISTANCE) - HEAD_AHEAD;
    Vec3::new(0.0, EYE_HEIGHT, distance + further)
}

/// The angle round the vertical axis that turns "ahead" (−z) to this direction, if it has any
/// length along the ground.
#[cfg(any(feature = "vr", test))]
fn heading(direction: Vec3) -> Option<f32> {
    let flat = Vec2::new(direction.x, direction.z);
    (flat.length() > 1e-3).then(|| (-flat.x).atan2(-flat.y))
}

/// Where the tracking root goes so that a head at `head`, in the room's space, is at `eye` and
/// faces the table's middle. Only turned about the vertical: the room's "up" stays up. Both are in the
/// player's own metres, as at a table of its own size (`table_size::measured`).
#[cfg(any(feature = "vr", test))]
fn seat_root(head: Transform, eye: Vec3) -> Transform {
    let wanted = heading(-eye).unwrap_or(0.0);
    // Looking straight down or up, the head has no heading: leave the room as it is turned.
    let now = heading(head.rotation * Vec3::NEG_Z).unwrap_or(0.0);
    let rotation = Quat::from_rotation_y(wanted - now);
    Transform {
        translation: eye - rotation * head.translation,
        rotation,
        scale: Vec3::ONE,
    }
}

/// How fast a stick pushed all the way moves the player, in metres a second along the ground
/// and up or down, and turns them, in radians a second; and how far a stick must be pushed
/// (of 1) to count, since one at rest is seldom quite at its middle.
#[cfg(any(feature = "vr", test))]
const WALK_SPEED: f32 = 0.5;
#[cfg(any(feature = "vr", test))]
const LIFT_SPEED: f32 = 0.35;
#[cfg(any(feature = "vr", test))]
const TURN_SPEED: f32 = 1.0;
#[cfg(any(feature = "vr", test))]
const DEAD_ZONE: f32 = 0.2;
/// How fast a stick pushed all the way scrolls a panel, in lines (a mouse wheel's notches) a
/// second.
#[cfg(feature = "vr")]
const SCROLL_SPEED: f32 = 12.0;

/// A stick's push along one axis, with nothing near its middle and all of it at its edge.
#[cfg(any(feature = "vr", test))]
fn push(value: f32) -> f32 {
    let size = value.abs();
    if size <= DEAD_ZONE {
        0.0
    } else {
        value.signum() * ((size - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0)
    }
}

/// What the sticks ask for: `slide` to the player's right, `lift` up, `walk` ahead and
/// `turn` to the right, each from −1 to 1.
#[cfg(any(feature = "vr", test))]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Sticks {
    slide: f32,
    lift: f32,
    walk: f32,
    turn: f32,
}

#[cfg(any(feature = "vr", test))]
impl Sticks {
    /// The left stick walks the player ahead or back and slides them sideways; the right one
    /// turns them and lifts or lowers them.
    fn new(left: Vec2, right: Vec2) -> Self {
        Self {
            slide: push(left.x),
            walk: push(left.y),
            lift: push(right.y),
            turn: push(right.x),
        }
    }

    fn at_rest(&self) -> bool {
        *self == Self::default()
    }
}

/// The tracking root after the sticks have moved the player for `seconds`. `head` is the
/// head in the room's space, as for `seat_root`. Sideways and ahead are the head's own, along
/// the ground; a turn is about the head, so that what is under the player stays under them.
#[cfg(any(feature = "vr", test))]
fn moved_root(root: Transform, head: Transform, sticks: Sticks, seconds: f32) -> Transform {
    let head_at = root.transform_point(head.translation);
    let facing = heading(root.rotation * head.rotation * Vec3::NEG_Z).unwrap_or(0.0);
    let along = Quat::from_rotation_y(facing);
    // In the player's own metres, which are less of the world's at a table made larger.
    let step = (along * Vec3::new(sticks.slide, 0.0, -sticks.walk) * WALK_SPEED
        + Vec3::Y * sticks.lift * LIFT_SPEED)
        * root.scale.x;
    // To the right is clockwise from above: a negative angle about +y.
    let turn = Quat::from_rotation_y(-sticks.turn * TURN_SPEED * seconds);
    Transform {
        translation: head_at + turn * (root.translation - head_at) + step * seconds,
        rotation: turn * root.rotation,
        scale: root.scale,
    }
}

/// The OpenXR runtimes looked for at start, by the name of the process that is their server,
/// and what they are called.
#[cfg(any(feature = "vr", test))]
const RUNTIMES: &[(&str, &str)] = &[
    ("vrserver", "SteamVR"),
    ("monado-service", "Monado"),
    ("wivrn-server", "WiVRn"),
];

/// The runtime a process is the server of, if any: by its name, as Linux's `/proc` or
/// Windows' `tasklist` gives it.
#[cfg(any(feature = "vr", test))]
fn runtime_named(process: &str) -> Option<&'static str> {
    let name = process.trim().trim_matches('"').to_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    RUNTIMES
        .iter()
        .find(|(server, _)| *server == name)
        .map(|(_, runtime)| *runtime)
}

/// The OpenXR runtime that is running on this machine, if one is: a headset is waiting, and
/// the client starts in it. Only a runtime already running counts: asking OpenXR itself
/// would start SteamVR when it is not.
#[cfg(feature = "vr")]
pub fn runtime_running() -> Option<&'static str> {
    processes().iter().find_map(|name| runtime_named(name))
}

#[cfg(all(feature = "vr", target_os = "linux"))]
fn processes() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return vec![];
    };
    entries
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        })
        .filter_map(|e| std::fs::read_to_string(e.path().join("comm")).ok())
        .collect()
}

#[cfg(all(feature = "vr", windows))]
fn processes() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    // No console window flashing up for it.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return vec![];
    };
    // A line is `"vrserver.exe","1234",...`: the name is its first field.
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split(',').next().map(str::to_string))
        .collect()
}

#[cfg(all(feature = "vr", not(any(target_os = "linux", windows))))]
fn processes() -> Vec<String> {
    vec![]
}

/// What the client asks of a controller.
#[cfg(any(feature = "vr", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    /// Where it points.
    Aim,
    /// Where it is held: the palm of the player's hand about it.
    Palm,
    /// The trigger: a click on what it points at.
    Select,
    /// Play the move being built, as Enter does.
    Confirm,
    /// Go back a selection, as Backspace does.
    Back,
    /// A stick that walks the player ahead or back and slides them sideways.
    Shift,
    /// A stick that turns the player and lifts or lowers them.
    Turn,
    /// Sit at the table again, as Home does.
    Sit,
    /// Open the menu, and close it.
    Menu,
    /// Open the escape menu, and close it, as Esc does.
    Escape,
    /// Show the HUD, or hide it (`vr_hud.rs`).
    Hud,
    /// The grip of each hand: a map is held by both (`map_zoom.rs`).
    Grip,
    /// Lay the action buttons on the board, or what the seats have there (`slab_buttons.rs`).
    Buttons,
    /// Bring up the slate in the left hand, or put it away (`hand_slate.rs`).
    Slate,
    /// Turn the slate's tabs, while it is up.
    TabLeft,
    TabRight,
    /// Whether each hand's thumb is on the stick or a button, its first finger on the trigger and the others on
    /// the grip, and how far that is in: how its fingers lie, where the runtime does not say where they are.
    ThumbOn,
    TriggerOn,
    GripOn,
    GripIn,
    /// Each hand's own shaking (`ray_pointer::Pulse`): not something asked of it, but told it.
    Shake,
}

/// What is suggested for each kind of controller OpenXR's core knows that has a trigger: the
/// lower face button confirms and the upper goes back; the left hand's menu button opens the
/// menu. Where there are sticks, the left one walks the player and slides them sideways, the
/// right one turns them and lifts or lowers them (or, with its beam on a panel, scrolls the
/// panel); pressing the left one sits them at the table again, and pressing the right one
/// opens the escape menu. A button left over shows and hides the HUD: the Steam Frame's right
/// Y, and elsewhere the left grip, as it is let go (`HudPress`). A grip tapped twice looks closer at the area of
/// a map it points at (`grip_taps.rs`). The Frame's right bumper lays the
/// action buttons on the board or puts them away (`slab_buttons.rs`), as an Index's right trackpad
/// pressed does; the others have no button left for it, and the menu does it. The left bumper, or an
/// Index's left trackpad, brings up the slate in that hand (`hand_slate.rs`), and the Frame's left
/// directional pad turns its tabs. Both grips held take hold of a map
/// (`map_zoom.rs`), on every kind of controller whose grips are not both spoken for (a Vive's right
/// one goes back).
///
/// The Steam Frame's controllers reach the client as one of these (SteamVR translates them):
/// its left *View* button is the left menu button here. Its right *Menu* button is in none of
/// them, so SteamVR's bindings screen is where it is given the escape menu. A path that the kind of
/// controller does not have would have the runtime refuse all that is suggested for it.
#[cfg(any(feature = "vr", test))]
const BINDINGS: &[(&str, &[(Input, &str)])] = &[
    // The Steam Frame's own, with its extension (`FRAME_EXTENSION`): its right Menu button and
    // left View button reach the client as themselves.
    (
        FRAME_PROFILE,
        &[
            (Input::Aim, "/user/hand/left/input/aim/pose"),
            (Input::Aim, "/user/hand/right/input/aim/pose"),
            (Input::Palm, "/user/hand/left/input/grip/pose"),
            (Input::Palm, "/user/hand/right/input/grip/pose"),
            (Input::Select, "/user/hand/left/input/trigger/value"),
            (Input::Select, "/user/hand/right/input/trigger/value"),
            (Input::Confirm, "/user/hand/left/input/dpad_down/click"),
            (Input::Confirm, "/user/hand/right/input/a/click"),
            (Input::Back, "/user/hand/left/input/dpad_up/click"),
            (Input::Back, "/user/hand/right/input/b/click"),
            (Input::Shift, "/user/hand/left/input/thumbstick"),
            (Input::Turn, "/user/hand/right/input/thumbstick"),
            (Input::Sit, "/user/hand/left/input/thumbstick/click"),
            (Input::Escape, "/user/hand/right/input/thumbstick/click"),
            (Input::Escape, "/user/hand/right/input/menu/click"),
            (Input::Menu, "/user/hand/left/input/view/click"),
            (Input::Hud, "/user/hand/right/input/y/click"),
            (Input::Buttons, "/user/hand/right/input/bumper/click"),
            (Input::Slate, "/user/hand/left/input/bumper/click"),
            (Input::TabLeft, "/user/hand/left/input/dpad_left/click"),
            (Input::TabRight, "/user/hand/left/input/dpad_right/click"),
            (Input::Grip, "/user/hand/left/input/squeeze/value"),
            (Input::Grip, "/user/hand/right/input/squeeze/value"),
            (Input::ThumbOn, "/user/hand/left/input/thumbstick/touch"),
            (Input::ThumbOn, "/user/hand/left/input/dpad_up/touch"),
            (Input::ThumbOn, "/user/hand/left/input/dpad_down/touch"),
            (Input::ThumbOn, "/user/hand/left/input/dpad_left/touch"),
            (Input::ThumbOn, "/user/hand/left/input/dpad_right/touch"),
            (Input::ThumbOn, "/user/hand/left/input/view/touch"),
            (Input::ThumbOn, "/user/hand/right/input/thumbstick/touch"),
            (Input::ThumbOn, "/user/hand/right/input/a/touch"),
            (Input::ThumbOn, "/user/hand/right/input/b/touch"),
            (Input::ThumbOn, "/user/hand/right/input/x/touch"),
            (Input::ThumbOn, "/user/hand/right/input/y/touch"),
            (Input::ThumbOn, "/user/hand/right/input/menu/touch"),
            (Input::TriggerOn, "/user/hand/left/input/trigger/touch"),
            (Input::TriggerOn, "/user/hand/right/input/trigger/touch"),
            (Input::GripOn, "/user/hand/left/input/squeeze/touch"),
            (Input::GripOn, "/user/hand/right/input/squeeze/touch"),
            (Input::GripIn, "/user/hand/left/input/squeeze/value"),
            (Input::GripIn, "/user/hand/right/input/squeeze/value"),
            (Input::Shake, "/user/hand/left/output/haptic"),
            (Input::Shake, "/user/hand/right/output/haptic"),
        ],
    ),
    (
        "/interaction_profiles/oculus/touch_controller",
        &[
            (Input::Aim, "/user/hand/left/input/aim/pose"),
            (Input::Aim, "/user/hand/right/input/aim/pose"),
            (Input::Palm, "/user/hand/left/input/grip/pose"),
            (Input::Palm, "/user/hand/right/input/grip/pose"),
            (Input::Select, "/user/hand/left/input/trigger/value"),
            (Input::Select, "/user/hand/right/input/trigger/value"),
            (Input::Confirm, "/user/hand/left/input/x/click"),
            (Input::Confirm, "/user/hand/right/input/a/click"),
            (Input::Back, "/user/hand/left/input/y/click"),
            (Input::Back, "/user/hand/right/input/b/click"),
            (Input::Shift, "/user/hand/left/input/thumbstick"),
            (Input::Turn, "/user/hand/right/input/thumbstick"),
            (Input::Sit, "/user/hand/left/input/thumbstick/click"),
            (Input::Escape, "/user/hand/right/input/thumbstick/click"),
            (Input::Menu, "/user/hand/left/input/menu/click"),
            (Input::Hud, "/user/hand/left/input/squeeze/value"),
            (Input::Grip, "/user/hand/left/input/squeeze/value"),
            (Input::Grip, "/user/hand/right/input/squeeze/value"),
            (Input::Shake, "/user/hand/left/output/haptic"),
            (Input::Shake, "/user/hand/right/output/haptic"),
        ],
    ),
    (
        "/interaction_profiles/valve/index_controller",
        &[
            (Input::Aim, "/user/hand/left/input/aim/pose"),
            (Input::Aim, "/user/hand/right/input/aim/pose"),
            (Input::Palm, "/user/hand/left/input/grip/pose"),
            (Input::Palm, "/user/hand/right/input/grip/pose"),
            (Input::Select, "/user/hand/left/input/trigger/value"),
            (Input::Select, "/user/hand/right/input/trigger/value"),
            (Input::Confirm, "/user/hand/left/input/a/click"),
            (Input::Confirm, "/user/hand/right/input/a/click"),
            (Input::Back, "/user/hand/left/input/b/click"),
            (Input::Back, "/user/hand/right/input/b/click"),
            (Input::Shift, "/user/hand/left/input/thumbstick"),
            (Input::Turn, "/user/hand/right/input/thumbstick"),
            (Input::Escape, "/user/hand/right/input/thumbstick/click"),
            (Input::Menu, "/user/hand/left/input/thumbstick/click"),
            (Input::Buttons, "/user/hand/right/input/trackpad/force"),
            (Input::Slate, "/user/hand/left/input/trackpad/force"),
            (Input::Hud, "/user/hand/left/input/squeeze/value"),
            (Input::Grip, "/user/hand/left/input/squeeze/value"),
            (Input::Grip, "/user/hand/right/input/squeeze/value"),
            (Input::ThumbOn, "/user/hand/left/input/thumbstick/touch"),
            (Input::ThumbOn, "/user/hand/left/input/trackpad/touch"),
            (Input::ThumbOn, "/user/hand/left/input/a/touch"),
            (Input::ThumbOn, "/user/hand/left/input/b/touch"),
            (Input::ThumbOn, "/user/hand/right/input/thumbstick/touch"),
            (Input::ThumbOn, "/user/hand/right/input/trackpad/touch"),
            (Input::ThumbOn, "/user/hand/right/input/a/touch"),
            (Input::ThumbOn, "/user/hand/right/input/b/touch"),
            (Input::TriggerOn, "/user/hand/left/input/trigger/touch"),
            (Input::TriggerOn, "/user/hand/right/input/trigger/touch"),
            // Its grip has no touch of its own: its value is how the hand is felt to close about it.
            (Input::GripIn, "/user/hand/left/input/squeeze/value"),
            (Input::GripIn, "/user/hand/right/input/squeeze/value"),
            (Input::Shake, "/user/hand/left/output/haptic"),
            (Input::Shake, "/user/hand/right/output/haptic"),
        ],
    ),
    (
        "/interaction_profiles/htc/vive_controller",
        &[
            (Input::Aim, "/user/hand/left/input/aim/pose"),
            (Input::Aim, "/user/hand/right/input/aim/pose"),
            (Input::Palm, "/user/hand/left/input/grip/pose"),
            (Input::Palm, "/user/hand/right/input/grip/pose"),
            (Input::Select, "/user/hand/left/input/trigger/value"),
            (Input::Select, "/user/hand/right/input/trigger/value"),
            (Input::Confirm, "/user/hand/left/input/trackpad/click"),
            (Input::Confirm, "/user/hand/right/input/trackpad/click"),
            (Input::Back, "/user/hand/right/input/squeeze/click"),
            (Input::Escape, "/user/hand/right/input/menu/click"),
            (Input::Menu, "/user/hand/left/input/menu/click"),
            (Input::Hud, "/user/hand/left/input/squeeze/click"),
            (Input::Shake, "/user/hand/left/output/haptic"),
            (Input::Shake, "/user/hand/right/output/haptic"),
        ],
    ),
    (
        "/interaction_profiles/khr/simple_controller",
        &[
            (Input::Aim, "/user/hand/left/input/aim/pose"),
            (Input::Aim, "/user/hand/right/input/aim/pose"),
            (Input::Palm, "/user/hand/left/input/grip/pose"),
            (Input::Palm, "/user/hand/right/input/grip/pose"),
            (Input::Select, "/user/hand/left/input/select/click"),
            (Input::Select, "/user/hand/right/input/select/click"),
            (Input::Back, "/user/hand/right/input/menu/click"),
            (Input::Menu, "/user/hand/left/input/menu/click"),
            (Input::Shake, "/user/hand/left/output/haptic"),
            (Input::Shake, "/user/hand/right/output/haptic"),
        ],
    ),
];

/// Valve's extension that lets a game see the Steam Frame's controllers as they are, and their
/// profile (Steamworks: Steam Frame, Input). Without it SteamVR shows them as Touch
/// controllers, with no right Menu button. The name is as OpenXR lists it, ending in a nul.
#[cfg(any(feature = "vr", test))]
const FRAME_EXTENSION: &[u8] = b"XR_VALVE_frame_controller_interaction\0";
#[cfg(any(feature = "vr", test))]
const FRAME_PROFILE: &str = "/interaction_profiles/valve/frame_controller_valve";

/// Whether this is only felt of a hand, to draw its fingers by: a button that is pressed for something else is
/// touched too.
#[cfg(test)]
fn is_felt(input: Input) -> bool {
    use Input::*;
    matches!(input, ThumbOn | TriggerOn | GripOn | GripIn)
}

/// The two hands, as OpenXR names them.
#[cfg(any(feature = "vr", test))]
const HANDS: [&str; 2] = ["/user/hand/left", "/user/hand/right"];

/// The HUD's button, which on some controllers is a grip that also takes hold of a map with the other
/// one, or of a figure (`grasp.rs`), and that tapped twice looks closer at a map (`grip_taps.rs`): it does what
/// it does as it is let go, or once no second tap has followed; and nothing if it was one of those.
#[cfg(any(feature = "vr", test))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct HudPress {
    down: bool,
    held_map: bool,
    /// Tapped, and a second one may follow.
    waits: bool,
}

#[cfg(any(feature = "vr", test))]
impl HudPress {
    /// Whether the button is `down` now, whether `both` grips are, and what the left one has been `tapped` to:
    /// whether the HUD is to be shown or hidden for it.
    fn step(&mut self, down: bool, both: bool, tapped: Tapped) -> bool {
        let let_go = self.down && !down && !self.held_map;
        self.held_map = (self.held_map || both) && (down || both);
        self.down = down;
        match tapped {
            Tapped::First => {
                self.waits |= let_go;
                false
            }
            Tapped::Twice => {
                self.waits = false;
                false
            }
            Tapped::Once => std::mem::take(&mut self.waits) || let_go,
            Tapped::No => let_go,
        }
    }
}

#[cfg(feature = "vr")]
pub use headset::{VrPlugin, tell_display, with_headset};

#[cfg(feature = "vr")]
mod headset {
    use super::*;
    use crate::action_panel::Opened;
    use crate::board::BoardOutline;
    use crate::environment::{Chosen, Environments};
    use crate::escape_menu::{self, EscapeMenu};
    use crate::eye_mirror::MirroredEye;
    use crate::eye_shadows::{EyeShadowsPlugin, ShadowsOf};
    use crate::frame_pace::{self, HeadsetRate};
    use crate::grasp::{self, Curls, GraspHand, GraspPlugin, Joints, Side, Touched};
    use crate::grip_taps::{Counted, Grip, GripTapsPlugin};
    use crate::hand_slate::{
        AtSlate, Carried, HandSlate, HandSlatePlugin, HandsAt, Held, StepBack, TurnTab, in_hand,
    };
    use crate::map_zoom::{self, MapZoom, Pull};
    use crate::net::{Net, WatchStatus};
    use crate::play;
    use crate::ray_pointer::{self, Pulse, RayPointer, RayPointerPlugin};
    use crate::scene::Headset;
    use crate::side::OnFace;
    use crate::sign_in::TakesTyping;
    use crate::slab_buttons::{ButtonsOnSlab, SlabButtonsPlugin};
    use crate::spread::Open;
    use crate::table_size::{AtTheEdge, Fitted, TableSize, edge, measured, with_the_edge};
    use crate::telemetry;
    use crate::vr_hud::{self, HudHead, HudReach, HudShown, HudSystems, VrHudPlugin};
    use crate::vr_keyboard::VrKeyboardPlugin;
    use crate::vr_panels::{
        EscapePanel, InHeadset, MenuPanel, SitAgain, SpreadPanel, VrMenu, VrPanelsPlugin,
        place_in_front,
    };
    use bevy::app::PluginGroupBuilder;
    use bevy::camera::visibility::RenderLayers;
    use bevy::ecs::system::SystemParam;
    use bevy::input_focus::InputFocus;
    use bevy::picking::pointer::PointerId;
    use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
    use bevy::transform::TransformSystems;
    use bevy::window::{PresentMode, PrimaryWindow};
    use bevy::winit::{UpdateMode, WinitSettings};
    use bevy_mod_openxr::action_binding::{
        OxrActionBindingPlugin, OxrSendActionBindings, OxrSuggestActionBinding,
    };
    use bevy_mod_openxr::action_set_attaching::OxrAttachActionSet;
    use bevy_mod_openxr::action_set_syncing::{OxrActionSetSyncSet, OxrSyncActionSet};
    use bevy_mod_openxr::exts::OxrEnabledExtensions;
    use bevy_mod_openxr::init::OxrInitPlugin;
    use bevy_mod_openxr::resources::{OxrFrameState, OxrInstance};
    use bevy_mod_openxr::session::OxrSession;
    use bevy_mod_openxr::spaces::OxrSpaceLocationFlags;
    use bevy_mod_openxr::types::{AppInfo, Version};
    use bevy_mod_openxr::{add_xr_plugins, openxr_session_running};
    use bevy_mod_xr::camera::XrCamera;
    use bevy_mod_xr::hands::{HandBone, HandSide, XrHandBoneEntities};
    use bevy_mod_xr::session::{
        XrPreDestroySession, XrSessionCreated, XrState, XrTrackingRoot, session_available,
    };
    use bevy_mod_xr::spaces::{XrSpaceLocationFlags, XrSpaceSyncSet};

    /// Bevy's plugins with the headset's in them: the renderer is started on the device the
    /// OpenXR runtime asks for. With no runtime (SteamVR not running) the plugin says so in
    /// the log and the client runs in its window alone.
    pub fn with_headset(plugins: PluginGroupBuilder, pipelined: bool) -> PluginGroupBuilder {
        // Rendering in step with the simulation, unless that is traded away (`vr_trades.rs`): what the
        // hands do is a frame fresher.
        let plugins = if pipelined {
            plugins
        } else {
            plugins.disable::<PipelinedRenderingPlugin>()
        };
        let mut exts = OxrInitPlugin::default().exts;
        // Asked for, not needed: a runtime without it says so in the log and goes on.
        exts.raw_mut().other.push(FRAME_EXTENSION.to_vec());
        // To choose the display's rate (`frame_pace::HeadsetRate`); not every runtime has it.
        exts.raw_mut().fb_display_refresh_rate = true;
        add_xr_plugins(plugins).set(OxrInitPlugin {
            app_info: AppInfo {
                name: "Bingle".into(),
                // The package's version, as the runtime's own lists show it.
                version: Version(
                    env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap_or(0),
                    env!("CARGO_PKG_VERSION_MINOR").parse().unwrap_or(0),
                    env!("CARGO_PKG_VERSION_PATCH").parse().unwrap_or(0),
                ),
            },
            exts,
            ..default()
        })
    }

    pub struct VrPlugin;

    impl Plugin for VrPlugin {
        fn build(&self, app: &mut App) {
            // The plugin makes the schedule its bindings are suggested in anew when it is
            // added: systems put there before it would be dropped without a word, and the
            // controllers would do nothing.
            assert!(
                app.is_plugin_added::<OxrActionBindingPlugin>(),
                "VrPlugin goes after the plugins `with_headset` gives"
            );
            // The headset sets the pace: a window waiting for the monitor, or resting while
            // another has the keyboard, would hold every frame back.
            app.insert_resource(WinitSettings {
                focused_mode: UpdateMode::Continuous,
                unfocused_mode: UpdateMode::Continuous,
            })
            .add_plugins((
                RayPointerPlugin,
                VrPanelsPlugin,
                VrKeyboardPlugin,
                VrHudPlugin { preview: false },
                SlabButtonsPlugin { preview: false },
                HandSlatePlugin { preview: false },
                GraspPlugin { preview: None },
                GripTapsPlugin,
                EyeShadowsPlugin,
            ))
            .configure_sets(PreUpdate, Counted.after(read_hands))
            .add_observer(mark_eye)
            .add_systems(
                Startup,
                (unpace_window, make_actions.run_if(session_available)),
            )
            .add_systems(OxrSendActionBindings, suggest_bindings)
            .add_systems(XrSessionCreated, (give_hands, ask_for_rate))
            .add_systems(XrPreDestroySession, take_hands)
            .add_systems(
                PreUpdate,
                (
                    ask_for_actions.before(OxrActionSetSyncSet),
                    (
                        read_hands,
                        // By where the aim and the joints are in the same frame.
                        (tell_grips, tell_fingers).after(XrSpaceSyncSet),
                        move_about,
                        open_menu,
                        open_escape_menu,
                        toggle_hud.after(Counted),
                        toggle_buttons,
                        use_slate,
                        hold_map,
                    )
                        .after(OxrActionSetSyncSet),
                )
                    .run_if(openxr_session_running),
            )
            .add_systems(
                Update,
                (
                    report_state,
                    // Where the player sits is for the size the room is still drawn for.
                    take_seat.before(Fitted),
                    place_escape_menu,
                    place_spread,
                ),
            )
            .add_systems(PostUpdate, shake_hands.run_if(openxr_session_running))
            .add_systems(
                PostUpdate,
                measure_room
                    .before(tell_hands)
                    .before(follow_head)
                    .before(TransformSystems::Propagate),
            )
            .add_systems(PostUpdate, tell_hands.before(Carried))
            .add_systems(
                PostUpdate,
                follow_head
                    .after(bevy_mod_openxr::render::update_views)
                    .before(HudSystems),
            );
        }
    }

    /// The controllers' actions, made once with the OpenXR instance.
    #[derive(Resource)]
    struct Actions {
        set: openxr::ActionSet,
        aim: openxr::Action<openxr::Posef>,
        palm: openxr::Action<openxr::Posef>,
        select: openxr::Action<f32>,
        confirm: openxr::Action<bool>,
        back: openxr::Action<bool>,
        shift: openxr::Action<openxr::Vector2f>,
        turn: openxr::Action<openxr::Vector2f>,
        sit: openxr::Action<bool>,
        menu: openxr::Action<bool>,
        escape: openxr::Action<bool>,
        hud: openxr::Action<bool>,
        grip: openxr::Action<bool>,
        buttons: openxr::Action<bool>,
        slate: openxr::Action<bool>,
        tab_left: openxr::Action<bool>,
        tab_right: openxr::Action<bool>,
        thumb_on: openxr::Action<bool>,
        trigger_on: openxr::Action<bool>,
        grip_on: openxr::Action<bool>,
        grip_in: openxr::Action<f32>,
        shake: openxr::Action<openxr::Haptic>,
        hands: [openxr::Path; 2],
    }

    impl Actions {
        fn make(instance: &openxr::Instance) -> openxr::Result<Self> {
            let hands = [
                instance.string_to_path(HANDS[0])?,
                instance.string_to_path(HANDS[1])?,
            ];
            let set = instance.create_action_set("table", "At the table", 0)?;
            Ok(Self {
                aim: set.create_action("aim", "Point", &hands)?,
                palm: set.create_action("palm", "The hand about the controller", &hands)?,
                select: set.create_action("select", "Click what is pointed at", &hands)?,
                confirm: set.create_action("confirm", "Play the move", &[])?,
                back: set.create_action("back", "Go back", &[])?,
                shift: set.create_action("shift", "Walk ahead and back, and sideways", &[])?,
                turn: set.create_action("turn", "Turn, and up and down", &[])?,
                menu: set.create_action("menu", "Open the menu", &[])?,
                escape: set.create_action("escape", "Open the escape menu", &[])?,
                sit: set.create_action("sit", "Sit at the table again", &[])?,
                hud: set.create_action("hud", "Show or hide the HUD", &[])?,
                grip: set.create_action("grip", "Hold the map, with both hands", &hands)?,
                buttons: set.create_action(
                    "buttons",
                    "Action buttons on the board, or what the seats have there",
                    &[],
                )?,
                slate: set.create_action("slate", "The slate in the left hand", &[])?,
                tab_left: set.create_action("tab_left", "The slate's tab to the left", &[])?,
                tab_right: set.create_action("tab_right", "The slate's tab to the right", &[])?,
                thumb_on: set.create_action("thumb_on", "The thumb on a button", &hands)?,
                trigger_on: set.create_action("trigger_on", "A finger on the trigger", &hands)?,
                grip_on: set.create_action("grip_on", "Fingers on the grip", &hands)?,
                grip_in: set.create_action("grip_in", "How far the grip is in", &hands)?,
                shake: set.create_action("shake", "Feel what is pointed at", &hands)?,
                set,
                hands,
            })
        }

        fn raw(&self, input: Input) -> openxr::sys::Action {
            match input {
                Input::Aim => self.aim.as_raw(),
                Input::Palm => self.palm.as_raw(),
                Input::Select => self.select.as_raw(),
                Input::Confirm => self.confirm.as_raw(),
                Input::Back => self.back.as_raw(),
                Input::Shift => self.shift.as_raw(),
                Input::Turn => self.turn.as_raw(),
                Input::Sit => self.sit.as_raw(),
                Input::Menu => self.menu.as_raw(),
                Input::Escape => self.escape.as_raw(),
                Input::Hud => self.hud.as_raw(),
                Input::Grip => self.grip.as_raw(),
                Input::Buttons => self.buttons.as_raw(),
                Input::Slate => self.slate.as_raw(),
                Input::TabLeft => self.tab_left.as_raw(),
                Input::TabRight => self.tab_right.as_raw(),
                Input::ThumbOn => self.thumb_on.as_raw(),
                Input::TriggerOn => self.trigger_on.as_raw(),
                Input::GripOn => self.grip_on.as_raw(),
                Input::GripIn => self.grip_in.as_raw(),
                Input::Shake => self.shake.as_raw(),
            }
        }
    }

    fn make_actions(instance: Res<OxrInstance>, mut commands: Commands) {
        match Actions::make(&instance) {
            Ok(actions) => commands.insert_resource(actions),
            Err(e) => warn!("headset: no controllers, their actions could not be made: {e}"),
        }
    }

    fn suggest_bindings(
        actions: Option<Res<Actions>>,
        enabled: Option<Res<OxrEnabledExtensions>>,
        mut suggest: MessageWriter<OxrSuggestActionBinding>,
    ) {
        let Some(actions) = actions else {
            return;
        };
        // The Frame's own profile only where the runtime took its extension: elsewhere the
        // runtime would refuse it.
        let frame = enabled.is_some_and(|e| e.0.raw().other.iter().any(|x| x == FRAME_EXTENSION));
        let kinds: Vec<_> = BINDINGS
            .iter()
            .filter(|(profile, _)| frame || *profile != FRAME_PROFILE)
            .collect();
        info!(
            "headset: suggesting what the controllers' buttons do, for {} kinds of controller{}",
            kinds.len(),
            if frame {
                ", the Steam Frame's among them"
            } else {
                ""
            }
        );
        for (profile, bindings) in kinds {
            for (input, path) in *bindings {
                suggest.write(OxrSuggestActionBinding {
                    action: actions.raw(*input),
                    interaction_profile: (*profile).into(),
                    bindings: vec![(*path).into()],
                });
            }
        }
    }

    /// A controller: 0 is the left hand's.
    #[derive(Component)]
    struct Hand(usize);

    /// The grip of a controller, as it is in the room: the palm of the hand about it.
    #[derive(Component)]
    struct Palm(usize);

    /// With a session: the actions are its own from here on, and each hand gets a pointer
    /// where its controller aims.
    fn give_hands(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        mut attach: MessageWriter<OxrAttachActionSet>,
        mut commands: Commands,
        mut meshes: ResMut<Assets<Mesh>>,
        mut materials: ResMut<Assets<StandardMaterial>>,
    ) {
        let Some(actions) = actions else {
            return;
        };
        attach.write(OxrAttachActionSet(actions.set.clone()));
        for (number, hand) in actions.hands.iter().enumerate() {
            match session.create_action_space(&actions.aim, *hand, Isometry3d::IDENTITY) {
                Ok(space) => {
                    let side = [Side::Left, Side::Right][number];
                    let pointer = RayPointer::bundle(number as u8);
                    commands
                        .spawn((space, Hand(number), pointer))
                        .insert((GraspHand::new(side), Grip::default()))
                        .with_child(ray_pointer::bead(&mut meshes, &mut materials));
                    info!("headset: a pointer for {}", HANDS[number]);
                }
                Err(e) => warn!("headset: no pointer for {}: {e}", HANDS[number]),
            }
            match session.create_action_space(&actions.palm, *hand, Isometry3d::IDENTITY) {
                Ok(space) => {
                    commands.spawn((space, Palm(number)));
                }
                Err(e) => warn!("headset: {} has no grip: {e}", HANDS[number]),
            }
        }
    }

    /// When the headset shows the frame under way, for `--telemetry`. The runtime says it as the frame begins,
    /// while there is a session: what was said of one before it is not said again.
    pub fn tell_display(
        state: Option<Res<OxrFrameState>>,
        mut display: ResMut<telemetry::Display>,
    ) {
        display.0 = state
            .filter(|state| state.is_changed())
            .map(|state| telemetry::Shown {
                at: state.predicted_display_time.as_nanos(),
                period: state.predicted_display_period.as_nanos(),
            });
    }

    /// Asks the display for the rate chosen (`frame_pace::HeadsetRate`), or the nearest it
    /// offers, where the runtime lets the client choose. The runtime then paces the frames.
    fn ask_for_rate(
        rate: Option<Res<HeadsetRate>>,
        enabled: Option<Res<OxrEnabledExtensions>>,
        session: Res<OxrSession>,
    ) {
        let Some(wanted) = rate.and_then(|r| r.0) else {
            return;
        };
        if !enabled.is_some_and(|e| e.0.raw().fb_display_refresh_rate) {
            warn!(
                "headset: {wanted} Hz was asked for, but this runtime does not let an \
                 application choose the display's rate: set it in the runtime's own settings"
            );
            return;
        }
        let offered = match session.enumerate_display_refresh_rates() {
            Ok(offered) => offered,
            Err(e) => {
                warn!("headset: the display's rates could not be read: {e}");
                return;
            }
        };
        let Some(rate) = frame_pace::headset_rate(wanted, &offered) else {
            warn!("headset: the display offers no rate to choose from");
            return;
        };
        match session.request_display_refresh_rate(rate) {
            Ok(()) => info!("headset: asked for {rate} Hz ({wanted} wanted; offered {offered:?})"),
            Err(e) => warn!("headset: {rate} Hz could not be asked for: {e}"),
        }
    }

    /// The joints of the player's hands, as the runtime tells of them (`XR_EXT_hand_tracking`): the plugin asks
    /// where they are each frame, for as long as there is a session.
    #[derive(SystemParam)]
    struct Skeletons<'w, 's> {
        hands: Query<'w, 's, (&'static HandSide, &'static XrHandBoneEntities)>,
        bones: Query<'w, 's, (&'static Transform, &'static OxrSpaceLocationFlags), With<HandBone>>,
    }

    impl Skeletons<'_, '_> {
        /// Those of this hand, in the room, while all of them are known. That one is worked out from what a
        /// controller feels and not seen does not matter, and a runtime may say so by not calling it tracked.
        fn of(&self, side: Side) -> Option<Joints> {
            let (_, bones) = self.hands.iter().find(|(of, _)| {
                matches!(
                    (of, side),
                    (HandSide::Left, Side::Left) | (HandSide::Right, Side::Right)
                )
            })?;
            let at = |bone: HandBone| {
                let (at, known) = self.bones.get(bones.0[bone as usize]).ok()?;
                known.pos_valid().then_some(at.translation)
            };
            use HandBone::*;
            let fingers = [
                [ThumbMetacarpal, ThumbProximal, ThumbDistal, ThumbTip],
                [IndexProximal, IndexIntermediate, IndexDistal, IndexTip],
                [MiddleProximal, MiddleIntermediate, MiddleDistal, MiddleTip],
                [RingProximal, RingIntermediate, RingDistal, RingTip],
                [LittleProximal, LittleIntermediate, LittleDistal, LittleTip],
            ];
            let mut joints = Joints {
                wrist: at(Wrist)?,
                fingers: [[Vec3::ZERO; 4]; 5],
            };
            for (finger, bones) in joints.fingers.iter_mut().zip(fingers) {
                for (joint, bone) in finger.iter_mut().zip(bones) {
                    *joint = at(bone)?;
                }
            }
            Some(joints)
        }
    }

    /// Tells each hand where its controller is held from where it aims: that is the controller's own, the same
    /// however it is moved. It is where the joints of the player's own hand have it, else where the controller
    /// says its grip is; until the headset has said either, a usual one's stands (`grasp::usual_grip`).
    fn tell_grips(
        mut hands: Query<(&Hand, &Transform, &XrSpaceLocationFlags, &mut GraspHand)>,
        palms: Query<(&Palm, &Transform, &XrSpaceLocationFlags)>,
        skeletons: Skeletons,
        time: Res<Time>,
    ) {
        let seen = |at: &XrSpaceLocationFlags| at.position_tracked && at.rotation_tracked;
        for (of, aims, _, mut hand) in hands.iter_mut().filter(|(_, _, at, _)| seen(at)) {
            let side = hand.side();
            let own = (skeletons.of(side)).and_then(|joints| joints.about(aims, side));
            let grip = own.map(|own| grasp::grip_for(own, side)).or_else(|| {
                let (_, held, _) =
                    (palms.iter()).find(|(palm, _, at)| palm.0 == of.0 && seen(at))?;
                let from_aim = aims.to_matrix().inverse() * held.to_matrix();
                Some(Transform::from_matrix(from_aim))
            });
            if let Some(grip) = grip {
                // Not at once: the joints are worked out apart from where the controller is, and one a little
                // behind the other would have a hand that is moved fast tremble.
                let share = grasp::comes(time.delta_secs());
                hand.grip.translation = hand.grip.translation.lerp(grip.translation, share);
                hand.grip.rotation = hand.grip.rotation.slerp(grip.rotation, share);
            }
        }
    }

    /// What a hand's fingers are drawn by.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum FingersBy {
        Joints,
        Touch,
    }

    /// Tells each hand how the player's own fingers lie: as their joints do, else by what they touch, which is on
    /// or off, so that they go there and are not there at once.
    fn tell_fingers(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        mut hands: Query<(&Hand, &Transform, &RayPointer, &mut GraspHand)>,
        skeletons: Skeletons,
        time: Res<Time>,
        (mut curled, mut last): (Local<[Curls; 2]>, Local<[Option<FingersBy>; 2]>),
    ) {
        let Some(actions) = actions else {
            return;
        };
        for (of, aims, pointer, mut hand) in &mut hands {
            if !pointer.tracked {
                continue;
            }
            let side = hand.side();
            let own = (skeletons.of(side))
                .filter(|joints| joints.about(aims, side).is_some())
                .and_then(|joints| joints.fingers(side));
            let touched = touched(&actions, &session, actions.hands[of.0]);
            let curls = &mut curled[of.0];
            if let Some(touched) = touched {
                let share = grasp::comes(time.delta_secs());
                for (curl, to) in curls.iter_mut().zip(touched.curls()) {
                    *curl += (to - *curl) * share;
                }
            }
            let felt = touched.map(|_| grasp::curled(side, *curls));
            let by = match (&own, &felt) {
                (Some(_), _) => Some(FingersBy::Joints),
                (None, Some(_)) => Some(FingersBy::Touch),
                (None, None) => None,
            };
            if last[of.0] != by {
                last[of.0] = by;
                let how = match by {
                    Some(FingersBy::Joints) => "as the runtime says its joints are",
                    Some(FingersBy::Touch) => "by what they touch",
                    None => "as they are made: nothing is known of the player's",
                };
                info!("headset: the fingers of {} are drawn {how}", HANDS[of.0]);
            }
            hand.fingers = own.or(felt);
        }
    }

    /// What a hand touches of its controller; none, where that does not feel it.
    fn touched(actions: &Actions, session: &OxrSession, hand: openxr::Path) -> Option<Touched> {
        let on = |action: &openxr::Action<bool>| {
            let state = action.state(session, hand).ok()?;
            state.is_active.then_some(state.current_state)
        };
        let pressed = |action: &openxr::Action<f32>| {
            let state = action.state(session, hand).ok();
            state
                .filter(|s| s.is_active)
                .map_or(0.0, |s| s.current_state)
        };
        Some(Touched {
            trigger: on(&actions.trigger_on)?,
            thumb: on(&actions.thumb_on).unwrap_or(false),
            trigger_in: pressed(&actions.select),
            grip: on(&actions.grip_on).unwrap_or(false),
            grip_in: pressed(&actions.grip_in),
        })
    }

    /// A controller's aim, and its grip.
    type OfHand = Or<(With<Hand>, With<Palm>)>;

    fn take_hands(hands: Query<Entity, OfHand>, mut commands: Commands) {
        for hand in &hands {
            commands.entity(hand).despawn();
        }
    }

    fn ask_for_actions(actions: Option<Res<Actions>>, mut sync: MessageWriter<OxrSyncActionSet>) {
        if let Some(actions) = actions {
            sync.write(OxrSyncActionSet(actions.set.clone()));
        }
    }

    /// What the controllers say this frame: where each is and how far its trigger is in, for
    /// its pointer; and the buttons that play the move and go back.
    #[expect(
        clippy::too_many_arguments,
        reason = "a Bevy system takes what it reads as parameters"
    )]
    fn read_hands(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        mut hands: Query<(
            &Hand,
            &XrSpaceLocationFlags,
            &mut RayPointer,
            &mut GraspHand,
            &mut Grip,
        )>,
        menu: Option<Res<EscapeMenu>>,
        net: Res<Net>,
        (slate, face, held): (Res<HandSlate>, Res<OnFace>, Res<Held>),
        mut watch: ResMut<WatchStatus>,
        (mut opened, at_slate, mut steps): (
            ResMut<Opened>,
            Option<Res<AtSlate>>,
            MessageWriter<StepBack>,
        ),
    ) {
        let Some(actions) = actions else {
            return;
        };
        for (hand, located, mut pointer, mut grasp, mut grip) in &mut hands {
            let tracked = located.position_tracked && located.rotation_tracked;
            if pointer.tracked != tracked {
                pointer.tracked = tracked;
                let what = if tracked { "tracked" } else { "lost" };
                info!("headset: the controller of {} is {what}", HANDS[hand.0]);
            }
            let trigger = actions
                .select
                .state(&session, actions.hands[hand.0])
                .map_or(0.0, |s| if s.is_active { s.current_state } else { 0.0 });
            pointer.squeeze(trigger);
            // The grip takes hold of a figure (`grasp.rs`), and the trigger too: on some controllers the grip
            // has something else to do. Not a trigger that holds a panel's handle: the hand may go by a
            // figure with it.
            let trigger = pointer.is_down() && pointer.holding().is_none();
            let closed = is_down(&actions.grip, &session, actions.hands[hand.0]);
            grasp.closed = closed || trigger;
            grasp.squeezed = closed;
            grasp.full = in_hand(&slate, &face, &held, grasp.side());
            let taps = closed && escape_menu::closed(menu.as_deref());
            if grip.closed != taps {
                grip.closed = taps;
            }
        }
        let pressed = |action: &openxr::Action<bool>| {
            action
                .state(&session, openxr::Path::NULL)
                .is_ok_and(|s| s.is_active && s.current_state && s.changed_since_last_sync)
        };
        if !escape_menu::closed(menu.as_deref()) {
            return;
        }
        if pressed(&actions.confirm) {
            info!("headset: the button that plays the move");
            play::submit(&net, &mut watch);
        }
        if pressed(&actions.back) {
            info!("headset: the button that goes back");
            if at_slate.is_some_and(|at| at.0) {
                // It is the slate's own while the player looks at that (`hand_slate/back.rs`).
                steps.write(StepBack);
            } else if !opened.shut() {
                // What an icon opened goes first, as with a controller in the window.
                play::back(&mut watch);
            }
        }
    }

    fn unpace_window(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
        for mut window in &mut windows {
            window.present_mode = PresentMode::AutoNoVsync;
        }
    }

    /// The plugin's cameras are eyes: the scene lights them as such, and they draw the HUD. The second
    /// reads the sun's shadows drawn for the first (`eye_shadows.rs`), whose picture is the one the window
    /// may show (`eye_mirror.rs`).
    fn mark_eye(eye: On<Add<XrCamera>>, eyes: Query<(Entity, &XrCamera)>, mut commands: Commands) {
        let mut this = commands.entity(eye.entity);
        this.insert((Headset, RenderLayers::from_layers(&[0, vr_hud::LAYER])));
        let second = eyes.get(eye.entity).is_ok_and(|(_, eye)| eye.0 == 1);
        if let Some((first, _)) = eyes.iter().find(|(_, eye)| second && eye.0 == 0) {
            this.insert(ShadowsOf(first));
        }
        if !second {
            this.insert(MirroredEye);
        }
    }

    /// What stands where the player had it opened, or is the player's own room.
    type InTheRoom = (
        Or<(
            With<XrTrackingRoot>,
            With<MenuPanel>,
            With<EscapePanel>,
            With<SpreadPanel>,
        )>,
        Without<AtTheEdge>,
    );

    /// Draws the room the player is tracked in, and what was opened before them in it, as small as the table is
    /// made large (`table_size.rs`).
    fn measure_room(
        (size, slab): (Res<TableSize>, Res<BoardOutline>),
        mut rooms: Query<&mut Transform, InTheRoom>,
        mut panels: Query<&mut Transform, (With<AtTheEdge>, Without<XrTrackingRoot>)>,
        mut was: Local<Option<f32>>,
    ) {
        let before = was.replace(size.now).unwrap_or(1.0);
        if before != size.now {
            for mut at in &mut rooms {
                *at = measured(*at, before, size.now);
            }
            for mut at in &mut panels {
                *at = with_the_edge(*at, (before, size.now), edge(&slab.0));
            }
        }
    }

    /// Tells the HUD where the head is, just after the headset's eyes have been placed for the
    /// frame, so that it moves with them.
    fn follow_head(
        eyes: Query<&Transform, With<XrCamera>>,
        roots: Query<&Transform, (With<XrTrackingRoot>, Without<XrCamera>)>,
        mut head: ResMut<HudHead>,
    ) {
        // Until the runtime has located them, the eyes are both at the room's origin.
        let tracked = eyes.iter().any(|eye| eye.translation != Vec3::ZERO);
        let now = head_in_room(eyes.iter())
            .filter(|_| tracked)
            .zip(roots.single().ok())
            .map(|(head, root)| root.mul_transform(head));
        if head.0 != now {
            head.0 = now;
        }
    }

    /// The HUD's button shows it or hides it, and the choice is kept.
    fn toggle_hud(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        mut shown: ResMut<HudShown>,
        reach: Res<HudReach>,
        net: Option<Res<Net>>,
        hands: Query<(&Hand, &GraspHand, &Grip)>,
        mut press: Local<HudPress>,
    ) {
        let Some(actions) = actions else {
            return;
        };
        let down = is_down(&actions.hud, &session, openxr::Path::NULL);
        // Nor has a grip that took hold of a figure anything to do with the HUD, beside the hand or from afar, or one
        // that let go of the slate or took hold of that or of a corner.
        let has = |hand: &GraspHand| hand.holds() || hand.has_hold_from_afar() || hand.uses_grip();
        let taken = grips_closed(&actions, &session) || hands.iter().any(|(_, h, _)| has(h));
        let left = hands.iter().find(|(hand, ..)| hand.0 == 0);
        let tapped = left.map_or_else(Default::default, |(.., grip)| grip.tapped);
        if !press.step(down, taken, tapped) {
            return;
        }
        vr_hud::toggle(&mut shown, *reach, net.as_deref());
        info!(
            "headset: the HUD's button: {}",
            if shown.0 { "shown" } else { "hidden" }
        );
    }

    /// The buttons' button lays the action buttons on the board, or puts what the seats have there back.
    fn toggle_buttons(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        menu: Option<Res<EscapeMenu>>,
        mut buttons: ResMut<ButtonsOnSlab>,
    ) {
        let Some(actions) = actions else {
            return;
        };
        if escape_menu::closed(menu.as_deref()) && pressed(&actions.buttons, &session) {
            buttons.0 = !buttons.0;
            info!(
                "headset: the action buttons' button: {}",
                if buttons.0 { "laid" } else { "put away" }
            );
        }
    }

    /// The slate's button brings it up in the left hand or puts it away, and that hand's directional pad
    /// turns its tabs.
    fn use_slate(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        menu: Option<Res<EscapeMenu>>,
        mut slate: ResMut<HandSlate>,
        mut turns: MessageWriter<TurnTab>,
    ) {
        let Some(actions) = actions.filter(|_| escape_menu::closed(menu.as_deref())) else {
            return;
        };
        if pressed(&actions.slate, &session) {
            slate.open = !slate.open;
            info!(
                "headset: the slate's button: {}",
                if slate.open { "brought up" } else { "put away" }
            );
        }
        for (action, by) in [(&actions.tab_left, -1), (&actions.tab_right, 1)] {
            if pressed(action, &session) {
                turns.write(TurnTab(by));
            }
        }
    }

    /// Tells the slate where the hands are in the world, as they are this frame.
    fn tell_hands(
        hands: Query<(&Hand, &RayPointer, &Transform)>,
        roots: Query<&Transform, (With<XrTrackingRoot>, Without<Hand>)>,
        mut told: ResMut<HandsAt>,
    ) {
        let root = roots.single().ok();
        let at = |number: usize| {
            let (.., at) = hands
                .iter()
                .find(|(hand, pointer, _)| hand.0 == number && pointer.tracked)?;
            Some(root?.mul_transform(*at))
        };
        *told = HandsAt {
            left: at(0),
            right: at(1),
        };
    }

    /// Has each hand feel what its pointer was told to (`ray_pointer::Pulse`).
    fn shake_hands(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        hands: Query<(&Hand, &PointerId)>,
        mut pulses: MessageReader<Pulse>,
        mut refused: Local<bool>,
    ) {
        let Some(actions) = actions else {
            return;
        };
        for pulse in pulses.read() {
            let Some((hand, _)) = hands.iter().find(|(_, id)| **id == pulse.pointer) else {
                continue;
            };
            let shake = openxr::HapticVibration::new()
                .amplitude(pulse.strength.clamp(0.0, 1.0))
                .frequency(openxr::FREQUENCY_UNSPECIFIED)
                .duration(openxr::Duration::from_nanos((pulse.seconds * 1e9) as i64));
            let hand = actions.hands[hand.0];
            if let Err(e) = actions.shake.apply_feedback(&session, hand, &shake)
                && !*refused
            {
                // Said once: it would be at every button pointed at.
                *refused = true;
                warn!("headset: a controller could not be shaken: {e}");
            }
        }
    }

    /// Whether both grips are closed.
    fn grips_closed(actions: &Actions, session: &OxrSession) -> bool {
        (actions.hands.iter()).all(|hand| is_down(&actions.grip, session, *hand))
    }

    /// The map held with both grips closed (`map_zoom.rs`): the hands drawn apart or put together zoom it
    /// about where their beams met it as it was taken hold of, and one moved while the other keeps still
    /// moves it. The hands are read in the room they are tracked in, so that walking about with a stick
    /// moves nothing.
    #[allow(clippy::too_many_arguments)]
    fn hold_map(
        actions: Option<Res<Actions>>,
        (session, time): (Res<OxrSession>, Res<Time>),
        menu: Option<Res<EscapeMenu>>,
        hands: Query<(&Hand, &RayPointer, &Transform, &GlobalTransform)>,
        grasping: Query<&GraspHand>,
        roots: Query<&Transform, (With<XrTrackingRoot>, Without<Hand>)>,
        zoom: Option<ResMut<MapZoom>>,
        mut holds: Local<Option<(Pull, Vec2)>>,
    ) {
        let (Some(actions), Some(mut zoom), Ok(room)) = (actions, zoom, roots.single()) else {
            return;
        };
        let window = zoom.window().filter(|_| {
            zoom.zooms()
                && escape_menu::closed(menu.as_deref())
                && grips_closed(&actions, &session)
                // Held already, the map is not let go of for a figure that comes under a hand. Nor is it held by a
                // grip that lets go of the slate or takes it.
                && (holds.is_some() || !grasping.iter().any(GraspHand::has_use_for_grip))
        });
        let hand = |number: usize| {
            let (.., at, world) = hands
                .iter()
                .find(|(hand, pointer, ..)| hand.0 == number && pointer.tracked)?;
            let beam = (world.translation(), Vec3::from(world.forward()));
            Some((room.rotation * at.translation, beam))
        };
        let (Some(window), Some((left, beam)), Some((right, other))) = (window, hand(0), hand(1))
        else {
            *holds = None;
            return;
        };
        match holds.as_mut() {
            Some((pull, about)) => {
                let mut pulled = pull.step([left, right], time.delta_secs());
                pulled.slide *= room.scale.x;
                zoom.pull(pulled, *about);
            }
            None => {
                info!("headset: both grips: the map is held");
                let about = map_zoom::pointed_at([beam, other], window);
                *holds = Some((Pull::begun([left, right]), about));
            }
        }
    }

    /// Says how the headset's session stands, in the log and to the panels: the game's panel
    /// is in the world while it is ready or running.
    fn report_state(
        state: Option<Res<XrState>>,
        mut last: Local<Option<XrState>>,
        mut in_headset: ResMut<InHeadset>,
    ) {
        let now = state.map(|s| *s);
        let running = matches!(now, Some(XrState::Ready | XrState::Running));
        if in_headset.0 != running {
            in_headset.0 = running;
        }
        if now != *last {
            match now {
                Some(XrState::Unavailable) | None => {
                    warn!("no headset: OpenXR is not available (is SteamVR running?)")
                }
                Some(state) => info!("headset: {state:?}"),
            }
            *last = now;
        }
    }

    /// Where the head is in the room's space: between the eyes, turned as they are.
    fn head_in_room<'a>(eyes: impl Iterator<Item = &'a Transform>) -> Option<Transform> {
        let eyes: Vec<&Transform> = eyes.collect();
        let first = eyes.first()?;
        let middle = eyes.iter().map(|eye| eye.translation).sum::<Vec3>() / eyes.len() as f32;
        Some(Transform::from_translation(middle).with_rotation(first.rotation))
    }

    /// The sticks move the player about the place, by moving the room they are tracked in.
    fn move_about(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        time: Res<Time>,
        eyes: Query<&Transform, With<XrCamera>>,
        mut roots: Query<&mut Transform, (With<XrTrackingRoot>, Without<XrCamera>)>,
        (mut sit, mut pointers): (ResMut<SitAgain>, Query<(&Hand, &mut RayPointer)>),
    ) {
        let Some(actions) = actions else {
            return;
        };
        if pressed(&actions.sit, &session) {
            sit.0 = true;
        }
        let stick = |action: &openxr::Action<openxr::Vector2f>| {
            action
                .state(&session, openxr::Path::NULL)
                .ok()
                .filter(|s| s.is_active)
                .map_or(Vec2::ZERO, |s| {
                    Vec2::new(s.current_state.x, s.current_state.y)
                })
        };
        let mut sticks = Sticks::new(stick(&actions.shift), stick(&actions.turn));
        // With the right hand's beam on a panel, up and down scroll it instead.
        if let Some((_, mut pointer)) = pointers
            .iter_mut()
            .find(|(hand, pointer)| hand.0 == 1 && pointer.on_panel())
        {
            if sticks.lift != 0.0 {
                pointer.scroll(sticks.lift * SCROLL_SPEED * time.delta_secs());
            }
            sticks.lift = 0.0;
        }
        if sticks.at_rest() {
            return;
        }
        let Some(head) = head_in_room(eyes.iter()) else {
            return;
        };
        for mut root in &mut roots {
            *root = moved_root(*root, head, sticks, time.delta_secs());
        }
    }

    /// Whether a button is down, a hand's own where one is named.
    fn is_down(action: &openxr::Action<bool>, session: &OxrSession, hand: openxr::Path) -> bool {
        action
            .state(session, hand)
            .is_ok_and(|s| s.is_active && s.current_state)
    }

    /// Whether a button has just been pressed.
    fn pressed(action: &openxr::Action<bool>, session: &OxrSession) -> bool {
        action
            .state(session, openxr::Path::NULL)
            .is_ok_and(|s| s.is_active && s.current_state && s.changed_since_last_sync)
    }

    type Panels<'w, 's> = Query<
        'w,
        's,
        &'static mut Transform,
        (With<MenuPanel>, Without<XrCamera>, Without<XrTrackingRoot>),
    >;

    /// The menu button opens the menu in front of the player, wherever they are, and closes it.
    fn open_menu(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        eyes: Query<&Transform, With<XrCamera>>,
        roots: Query<&Transform, (With<XrTrackingRoot>, Without<XrCamera>)>,
        (mut menu, mut escape): (ResMut<VrMenu>, ResMut<EscapeMenu>),
        mut panels: Panels,
    ) {
        if !actions.is_some_and(|a| pressed(&a.menu, &session)) {
            return;
        }
        menu.open = !menu.open;
        info!("headset: the menu button");
        if menu.open {
            escape.open = false;
        }
        if menu.open
            && let (Some(head), Ok(root)) = (head_in_room(eyes.iter()), roots.single())
        {
            let head = root.mul_transform(head);
            for mut panel in &mut panels {
                *panel = place_in_front(head);
            }
        }
    }

    /// The escape menu's button opens it, and closes it, as Esc does; the menu closes. As Esc, a
    /// field that takes typing (and the keyboard before the player with it) is let go of first,
    /// and that press does nothing else.
    fn open_escape_menu(
        actions: Option<Res<Actions>>,
        session: Res<OxrSession>,
        mut escape: ResMut<EscapeMenu>,
        mut menu: ResMut<VrMenu>,
        (mut focus, fields): (ResMut<InputFocus>, Query<(), TakesTyping>),
    ) {
        if !actions.is_some_and(|a| pressed(&a.escape, &session)) {
            return;
        }
        if escape_menu::let_go_of_field(&mut focus, &fields) {
            info!("headset: the escape menu's button let go of a field");
            return;
        }
        info!("headset: the escape menu's button");
        escape.open = !escape.open;
        if escape.open {
            menu.open = false;
        }
    }

    type EscapePanels<'w, 's> = Query<
        'w,
        's,
        &'static mut Transform,
        (
            With<EscapePanel>,
            Without<XrCamera>,
            Without<XrTrackingRoot>,
        ),
    >;

    /// The escape menu opens in front of the player, however it was opened (Esc too).
    fn place_escape_menu(
        escape: Res<EscapeMenu>,
        eyes: Query<&Transform, With<XrCamera>>,
        roots: Query<&Transform, (With<XrTrackingRoot>, Without<XrCamera>)>,
        mut panels: EscapePanels,
    ) {
        if !escape.is_changed() || !escape.open {
            return;
        }
        if let (Some(head), Ok(root)) = (head_in_room(eyes.iter()), roots.single()) {
            let head = root.mul_transform(head);
            for mut panel in &mut panels {
                *panel = place_in_front(head);
            }
        }
    }

    type SpreadPanels<'w, 's> = Query<
        'w,
        's,
        &'static mut Transform,
        (
            With<SpreadPanel>,
            Without<XrCamera>,
            Without<XrTrackingRoot>,
        ),
    >;

    /// What is spread opens in front of the player, as the escape menu does: each time
    /// something is spread where nothing was.
    fn place_spread(
        open: Option<Res<Open>>,
        mut was: Local<bool>,
        eyes: Query<&Transform, With<XrCamera>>,
        roots: Query<&Transform, (With<XrTrackingRoot>, Without<XrCamera>)>,
        mut panels: SpreadPanels,
    ) {
        let shown = open.is_some_and(|o| o.shown());
        let opened = shown && !*was;
        *was = shown;
        if !opened {
            return;
        }
        if let (Some(head), Ok(root)) = (head_in_room(eyes.iter()), roots.single()) {
            let head = root.mul_transform(head);
            for mut panel in &mut panels {
                *panel = place_in_front(head);
            }
        }
    }

    /// Sits the player at the table: when the headset is first tracked, when another
    /// environment is chosen, when a table is laid whose seat is nearer or further off, and when Home
    /// or the controller's button for it is pressed.
    fn take_seat(
        keys: Res<ButtonInput<KeyCode>>,
        mut again: ResMut<SitAgain>,
        (chosen, all): (Res<Chosen>, Res<Environments>),
        eyes: Query<&Transform, With<XrCamera>>,
        mut roots: Query<&mut Transform, (With<XrTrackingRoot>, Without<XrCamera>)>,
        (table, slab): (Res<TableSize>, Res<BoardOutline>),
        (mut seated, mut sat): (Local<bool>, Local<f32>),
    ) {
        // Until the runtime has located them, the eyes are both at the room's origin.
        let tracked = eyes.iter().any(|eye| eye.translation != Vec3::ZERO);
        if !tracked {
            *seated = false;
            return;
        }
        let asked = std::mem::take(&mut again.0) || keys.just_pressed(KeyCode::Home);
        let seating = (all.chosen(&chosen)).and_then(|env| env.seating.as_ref());
        let seat_distance = table.seat.or(seating.map(|seating| seating.distance));
        let seat = seat_distance.unwrap_or(SEAT_DISTANCE);
        let elsewhere = sits_elsewhere(*sat, seat, table.seat.is_some() || !slab.0.is_empty());
        if *seated && !chosen.is_changed() && !asked && !elsewhere {
            return;
        }
        let Some(head) = head_in_room(eyes.iter()) else {
            return;
        };
        let eye = eye_point(seat_distance, (table.now - 1.0) * edge(&slab.0));
        for mut root in &mut roots {
            *root = measured(seat_root(head, eye), 1.0, table.now);
        }
        (*seated, *sat) = (true, seat);
        info!("headset: sat at the table (Home, or pressing the right stick, sits you again)");
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Bevy says so only as a system is first run, which no test has a headset for.
        #[test]
        fn no_system_of_the_hands_asks_for_the_same_thing_twice() {
            let mut world = World::new();
            IntoSystem::into_system(read_hands).initialize(&mut world);
            IntoSystem::into_system(tell_hands).initialize(&mut world);
            IntoSystem::into_system(toggle_hud).initialize(&mut world);
            IntoSystem::into_system(hold_map).initialize(&mut world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn the_eyes_are_over_the_cushion_and_a_little_ahead_of_it() {
        assert_eq!(eye_point(Some(0.86), 0.0), Vec3::new(0.0, EYE_HEIGHT, 0.76));
        assert_eq!(eye_point(None, 0.0).z, SEAT_DISTANCE - HEAD_AHEAD);
    }

    #[test]
    fn a_player_is_sat_again_at_a_table_laid_wider_or_narrower_and_not_as_one_is_cleared() {
        assert!(sits_elsewhere(1.25, 0.85, true));
        assert!(!sits_elsewhere(1.25, 0.85, false), "nothing lies on it");
        assert!(!sits_elsewhere(0.85, 0.9, true), "about where they are");
    }

    #[test]
    fn a_head_anywhere_in_the_room_is_put_at_the_eye_point_facing_the_table() {
        let eye = eye_point(None, 0.0);
        // Somewhere off the room's middle, at a chair's height, turned to the room's +x and
        // looking a little down.
        let head = Transform::from_xyz(1.3, 1.2, -0.4)
            .with_rotation(Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_x(-0.3));
        let root = seat_root(head, eye);
        assert!(close(root.transform_point(head.translation), eye));
        // What the head looks along, in the world: towards the table (−z), still a little down.
        let ahead = root.rotation * head.rotation * Vec3::NEG_Z;
        assert!(ahead.x.abs() < 1e-4 && ahead.z < 0.0 && ahead.y < 0.0);
        // The room stays upright.
        assert!(close(root.rotation * Vec3::Y, Vec3::Y));
        // A step to the head's right in the room is a step to the right at the table.
        let step = root.transform_point(head.translation + head.rotation * Vec3::X);
        assert!(step.x > eye.x + 0.9);
    }

    #[test]
    fn a_stick_near_its_middle_asks_for_nothing() {
        assert_eq!(push(0.15), 0.0);
        assert_eq!(push(-0.2), 0.0);
        assert!((push(1.0) - 1.0).abs() < 1e-6);
        assert!((push(-0.6) + 0.5).abs() < 1e-6);
        assert!(Sticks::new(Vec2::splat(0.1), Vec2::splat(-0.1)).at_rest());
        // The left stick walks and slides; the right one turns, lifts and lowers.
        let sticks = Sticks::new(Vec2::new(1.0, -1.0), Vec2::new(0.0, 1.0));
        assert_eq!(
            (sticks.slide, sticks.walk, sticks.lift, sticks.turn),
            (1.0, -1.0, 1.0, 0.0)
        );
    }

    /// Sat at the table, with the head somewhere in the room.
    fn sat() -> (Transform, Transform) {
        let head = Transform::from_xyz(0.4, 1.1, 0.2).with_rotation(Quat::from_rotation_y(0.7));
        (seat_root(head, eye_point(None, 0.0)), head)
    }

    #[test]
    fn at_a_table_made_larger_the_player_sits_as_far_from_its_edge_and_goes_as_far() {
        use crate::table_size::measured;
        let head = sat().1;
        // Twice as large, its edge 0.3 from the middle is as much further out.
        let eye = eye_point(None, 0.3);
        let root = measured(seat_root(head, eye), 1.0, 2.0);
        let at = root.transform_point(head.translation);
        let edge = |eye: Vec3, scale: f32| (eye.z - 0.3) / scale;
        assert!((edge(at, root.scale.x) - edge(eye_point(None, 0.0), 1.0)).abs() < 1e-5);
        assert!((at.y / root.scale.x - EYE_HEIGHT).abs() < 1e-5);
        let sticks = Sticks {
            slide: 1.0,
            walk: -0.5,
            lift: 0.7,
            turn: 0.3,
        };
        let was = measured(root, 2.0, 1.0);
        let (large, own) = (
            moved_root(root, head, sticks, 0.5),
            moved_root(was, head, sticks, 0.5),
        );
        let same = measured(own, 1.0, 2.0);
        assert!(
            close(large.translation, same.translation),
            "{large:?} {same:?}"
        );
        assert!(large.rotation.angle_between(same.rotation) < 1e-3);
    }

    #[test]
    fn the_player_slides_sideways_and_is_lifted() {
        let (root, head) = sat();
        let eye = eye_point(None, 0.0);
        let slide = Sticks {
            slide: 1.0,
            ..default()
        };
        let after = moved_root(root, head, slide, 1.0);
        // Facing the table (−z), the player's right is +x.
        assert!(close(
            after.transform_point(head.translation),
            eye + Vec3::X * WALK_SPEED
        ));
        assert!(after.rotation.angle_between(root.rotation) < 1e-5);
        let lift = Sticks {
            lift: -1.0,
            ..default()
        };
        let after = moved_root(root, head, lift, 2.0);
        assert!(close(
            after.transform_point(head.translation),
            eye - Vec3::Y * LIFT_SPEED * 2.0
        ));
    }

    #[test]
    fn the_player_turns_where_they_are_and_walks_where_they_face() {
        let (root, head) = sat();
        let eye = eye_point(None, 0.0);
        let turn = Sticks {
            turn: 1.0,
            ..default()
        };
        let after = moved_root(root, head, turn, 0.5);
        assert!(
            close(after.transform_point(head.translation), eye),
            "turned about the head"
        );
        // To the right: what was ahead (−z) is now towards +x.
        let ahead = after.rotation * head.rotation * Vec3::NEG_Z;
        assert!(ahead.x > 0.4 && ahead.z < 0.0);
        assert!(close(after.rotation * Vec3::Y, Vec3::Y));
        // Ahead is then where the player faces, not where the table is.
        let walk = Sticks {
            walk: 1.0,
            ..default()
        };
        let walked = moved_root(after, head, walk, 1.0);
        let step = walked.transform_point(head.translation) - eye;
        assert!((step.length() - WALK_SPEED).abs() < 1e-4 && step.y.abs() < 1e-5);
        assert!(
            step.normalize()
                .dot(Vec3::new(ahead.x, 0.0, ahead.z).normalize())
                > 0.999
        );
    }

    #[test]
    fn a_runtime_is_known_by_its_server_on_linux_and_on_windows() {
        assert_eq!(runtime_named("vrserver\n"), Some("SteamVR"));
        assert_eq!(runtime_named("\"vrserver.exe\""), Some("SteamVR"));
        assert_eq!(runtime_named("VRServer.EXE"), Some("SteamVR"));
        assert_eq!(runtime_named("monado-service"), Some("Monado"));
        assert_eq!(runtime_named("vrmonitor"), None);
        assert_eq!(runtime_named("\"steam.exe\""), None);
    }

    #[test]
    fn a_controller_with_sticks_opens_the_escape_menu_with_the_right_one() {
        for (profile, bindings) in BINDINGS {
            if bindings.iter().any(|(_, path)| path.contains("thumbstick")) {
                assert!(
                    bindings.contains(&(Input::Escape, "/user/hand/right/input/thumbstick/click")),
                    "{profile}"
                );
            }
        }
    }

    #[test]
    fn the_steam_frame_s_menu_button_opens_the_escape_menu_and_its_view_button_the_menu() {
        let (_, frame) = BINDINGS.iter().find(|(p, _)| *p == FRAME_PROFILE).unwrap();
        assert!(frame.contains(&(Input::Escape, "/user/hand/right/input/menu/click")));
        assert!(frame.contains(&(Input::Menu, "/user/hand/left/input/view/click")));
        assert_eq!(FRAME_EXTENSION.last(), Some(&0));
    }

    #[test]
    fn the_steam_frame_s_right_y_button_shows_and_hides_the_hud() {
        let (_, frame) = BINDINGS.iter().find(|(p, _)| *p == FRAME_PROFILE).unwrap();
        assert!(frame.contains(&(Input::Hud, "/user/hand/right/input/y/click")));
        // And every kind of controller with a grip has a button for it.
        for (profile, bindings) in BINDINGS {
            if !profile.ends_with("simple_controller") {
                assert!(
                    bindings.iter().any(|(input, _)| *input == Input::Hud),
                    "{profile}"
                );
            }
        }
    }

    #[test]
    fn the_steam_frame_s_right_bumper_lays_the_action_buttons_on_the_board() {
        let (_, frame) = BINDINGS.iter().find(|(p, _)| *p == FRAME_PROFILE).unwrap();
        assert!(frame.contains(&(Input::Buttons, "/user/hand/right/input/bumper/click")));
        let index = BINDINGS.iter().find(|(p, _)| p.contains("valve/index"));
        let trackpad = (Input::Buttons, "/user/hand/right/input/trackpad/force");
        assert!(index.unwrap().1.contains(&trackpad));
    }

    #[test]
    fn the_steam_frame_s_left_bumper_brings_up_the_slate_and_its_pad_turns_the_tabs() {
        let (_, frame) = BINDINGS.iter().find(|(p, _)| *p == FRAME_PROFILE).unwrap();
        for bound in [
            (Input::Slate, "/user/hand/left/input/bumper/click"),
            (Input::TabLeft, "/user/hand/left/input/dpad_left/click"),
            (Input::TabRight, "/user/hand/left/input/dpad_right/click"),
        ] {
            assert!(frame.contains(&bound), "{bound:?}");
        }
        let index = BINDINGS.iter().find(|(p, _)| p.contains("valve/index"));
        let trackpad = (Input::Slate, "/user/hand/left/input/trackpad/force");
        assert!(index.unwrap().1.contains(&trackpad));
    }

    #[test]
    fn every_kind_of_controller_is_felt_in_either_hand() {
        for (profile, bindings) in BINDINGS {
            for hand in HANDS {
                let shakes = format!("{hand}/output/haptic");
                assert!(
                    bindings.contains(&(Input::Shake, shakes.as_str())),
                    "{profile}"
                );
            }
            // And nothing else goes out to one.
            let out = bindings.iter().filter(|(_, p)| p.contains("/output/"));
            assert!(out.map(|(i, _)| *i).all(|i| i == Input::Shake), "{profile}");
        }
    }

    #[test]
    fn the_steam_frame_s_grips_hold_a_map_and_a_grip_that_does_not_shows_the_hud() {
        let grips = HANDS.map(|hand| format!("{hand}/input/squeeze/value"));
        let sticks = ["valve/frame", "oculus/touch", "valve/index"];
        for (profile, bindings) in BINDINGS {
            let bound = grips
                .iter()
                .filter(|g| bindings.contains(&(Input::Grip, g.as_str())))
                .count();
            let wanted = if sticks.iter().any(|s| profile.contains(s)) {
                2
            } else {
                0
            };
            assert_eq!(bound, wanted, "{profile}");
        }
        let mut press = HudPress::default();
        let mut steps = |all: &[(bool, bool)]| -> Vec<bool> {
            all.iter()
                .map(|(down, both)| press.step(*down, *both, Tapped::No))
                .collect()
        };
        assert_eq!(steps(&[(true, false), (false, false)]), [false, true]);
        let held = [(true, false), (true, true), (true, false), (false, false)];
        assert_eq!(steps(&held), [false; 4], "a map was held");
        // The other grip first, and this one let go first.
        let held = [(false, false), (true, true), (false, false), (false, false)];
        assert_eq!(steps(&held), [false; 4]);
        assert_eq!(steps(&[(true, false), (false, false)]), [false, true]);
        // Where two taps of it look closer at a map, one of them waits until no second one can follow.
        let mut taps = |all: &[(bool, Tapped)]| -> Vec<bool> {
            all.iter()
                .map(|(down, tapped)| press.step(*down, false, *tapped))
                .collect()
        };
        let (no, first) = ((true, Tapped::No), (false, Tapped::First));
        let once = [no, first, (false, Tapped::No), (false, Tapped::Once)];
        assert_eq!(taps(&once), [false, false, false, true]);
        let twice = [no, first, no, (false, Tapped::Twice), (false, Tapped::No)];
        assert_eq!(taps(&twice), [false; 5]);
        // Held for longer than a tap, it is known at once.
        assert_eq!(taps(&[no, (false, Tapped::No)]), [false, true]);
    }

    #[test]
    fn every_kind_of_controller_opens_the_menu() {
        for (profile, bindings) in BINDINGS {
            assert!(
                bindings.iter().any(|(input, _)| *input == Input::Menu),
                "{profile}"
            );
        }
    }

    #[test]
    fn every_kind_of_controller_says_where_each_hand_holds_it() {
        for (profile, bindings) in BINDINGS {
            for hand in HANDS {
                let grip = format!("{hand}/input/grip/pose");
                assert!(
                    bindings.contains(&(Input::Palm, grip.as_str())),
                    "{profile}"
                );
            }
        }
    }

    #[test]
    fn the_steam_frame_and_the_index_feel_the_thumb_and_the_fingers_of_either_hand() {
        for kind in ["valve/frame", "valve/index"] {
            let (_, bindings) = BINDINGS.iter().find(|(p, _)| p.contains(kind)).unwrap();
            for hand in HANDS {
                let felt = |input: Input| -> Vec<&str> {
                    let of = |(i, p): &&(Input, &str)| *i == input && p.starts_with(hand);
                    bindings.iter().filter(of).map(|(_, p)| *p).collect()
                };
                assert_eq!(
                    felt(Input::TriggerOn),
                    [format!("{hand}/input/trigger/touch")]
                );
                assert_eq!(felt(Input::GripIn), [format!("{hand}/input/squeeze/value")]);
                // The thumb on the stick, or on any button it may press.
                let thumb = felt(Input::ThumbOn);
                assert!(thumb.contains(&format!("{hand}/input/thumbstick/touch").as_str()));
                assert!(thumb.iter().all(|p| p.ends_with("/touch")), "{thumb:?}");
                let presses = (bindings.iter())
                    .filter(|(i, p)| !is_felt(*i) && p.starts_with(hand) && p.ends_with("/click"))
                    .filter(|(_, p)| !p.contains("bumper"));
                for (_, path) in presses {
                    let touch = path.replace("/click", "/touch");
                    assert!(thumb.contains(&touch.as_str()), "{kind}: {touch}");
                }
            }
        }
    }

    #[test]
    fn every_kind_of_controller_points_and_clicks_with_either_hand() {
        for (profile, bindings) in BINDINGS {
            assert!(profile.starts_with("/interaction_profiles/"));
            for hand in HANDS {
                for (input, ending) in [(Input::Aim, "/input/aim/pose"), (Input::Select, "")] {
                    assert!(
                        bindings.iter().any(|(i, path)| *i == input
                            && path.starts_with(hand)
                            && path.ends_with(ending)),
                        "{profile}: {input:?} for {hand}"
                    );
                }
            }
            for (_, path) in *bindings {
                assert!(HANDS.iter().any(|hand| path.starts_with(hand)), "{path}");
                // One button, one thing to do; but for a grip, which does its own alone, and with the
                // other one holds a map (`HudPress`).
                let does = bindings
                    .iter()
                    .filter(|(input, p)| p == path && *input != Input::Grip && !is_felt(*input))
                    .count();
                let holds = bindings.iter().filter(|b| **b == (Input::Grip, *path));
                let holds = holds.count();
                let felt = bindings.iter().filter(|(i, p)| p == path && is_felt(*i));
                let felt = felt.count();
                assert!(does <= 1 && holds <= 1 && felt <= 1, "{path}");
            }
        }
    }

    #[test]
    fn a_head_looking_straight_down_leaves_the_room_as_it_is_turned() {
        let eye = eye_point(None, 0.0);
        let head =
            Transform::from_xyz(0.2, 1.0, 0.3).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
        let root = seat_root(head, eye);
        assert!(close(root.transform_point(head.translation), eye));
        assert!(root.rotation.angle_between(Quat::IDENTITY) < 1e-4);
    }
}
