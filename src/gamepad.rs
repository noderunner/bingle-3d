//! A controller: an Xbox one, a Steam Controller, or whatever else the system says is a gamepad.
//!
//! **It is a device like the mouse and the keys, not another way to play.** What it asks becomes
//! what those send (the pointer put somewhere, its button down and up, a wheel's notch, a key:
//! [`Device`]), and Bevy hands it to everything as it hands on the real ones: every click, drag,
//! hover and key the client has works from a controller as it is, a new one too. What has no such
//! event is asked for where it is done: the camera ([`Steer`]), the free camera ([`FreeCamera`]),
//! the menu.
//!
//! - **The directional pad** goes from thing to thing that may be clicked (`jump.rs`). What it is
//!   on is *chosen* ([`jump::Jump::chosen`]), and marked with a ring (`mark.rs`).
//! - **The left stick** slides the camera across the table, **the right one** turns and tilts it,
//!   or scrolls the list the chosen thing is in.
//! - **Every other button** does what the player has given it (`bindings.rs`, the escape menu's
//!   *Controller* page), the triggers as far as they are pulled.
//! - **While the button for the panel before is held**, over a map that can be drawn larger
//!   (`map_zoom.rs`), the controller has the map in place of the camera, as Ctrl gives it to the mouse
//!   ([`have_map`]): the stick that slides the camera moves the map, the triggers zoom it, the button that
//!   looks at a place zooms into it, and the one that puts the camera back shows the map whole. Let go of
//!   without any of that, and soon, it is the panel before after all.
//! - **While the free camera flies**, the left stick flies it and the right one looks, and a click
//!   takes what is in the middle of the view.
//!
//! **The player has either the controller or the mouse and the keys** ([`Plays`]), whichever was
//! used last. With the controller no pointer is drawn: it stays, unseen, on what is chosen, so
//! that everything that asks what the pointer is over still knows. A hand on the mouse, or a key
//! pressed, has it drawn again, where the mouse has it.
//!
//! A window that has not the focus takes nothing from a controller, and a button held as it comes
//! back counts only once it is pressed again. **Several controllers are one, and one at a time is
//! listened to** ([`Pad::lead`]): Steam may show the one in the player's hands and one it makes up
//! for the game, each saying the same a little apart. Taken together they were never both let go
//! of, and a pad pressed quickly was one held down. For the same reason each press is counted from
//! its own event, not from whether the button is down as a frame is drawn. Not in a headset, whose
//! controllers are `vr.rs`'s.
//!
//! `Reading`, `shaped`, `repeats`, `leads` and `flight_words` have no Bevy systems in them.

mod bindings;
mod border;
mod driver;
mod jump;
mod mark;

#[cfg(test)]
pub(crate) use border::{BorderMaterial, BorderSystems, Bordered};
#[cfg(test)]
pub(crate) use jump::Chosen;

use bevy::ecs::system::SystemParam;
use bevy::input::gamepad::{Gamepad, GamepadButton, GamepadButtonStateChangedEvent};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::{ButtonState, InputSystems};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ScrollArea};
use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};

pub use bindings::{Action, Controller, Family, Kept, Needed, PadButton};
use jump::Ask;
pub(crate) use jump::Jump;

use crate::action_panel::Opened;
use crate::area_view::DoubleClicked;
use crate::banners::OkButton;
use crate::camera::{
    Floor, Framed, Glide, Lens, OrbitCamera, PAN_STICK_SPEED, Room, StartView, Steer,
    TRIGGER_LINES, WheelTaken,
};
use crate::cursor::{Locate, Located, Under};
use crate::escape_menu::{self, EscapeMenu, Page};
use crate::free_camera::{FASTER, FreeCamera};
use crate::front::Front;
use crate::game_panel::SeatCards;
use crate::login::Screen;
use crate::map_zoom::MapZoom;
use crate::net::{LookBack, Net, Request, WatchStatus};
use crate::play::Hovering;
use crate::sign_in::TakesTyping;
use crate::spread;
use crate::status_board::card::Reading as Cards;

pub struct GamepadPlugin;

impl Plugin for GamepadPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controller>()
            .init_resource::<Pad>()
            .init_resource::<Rebinding>()
            .init_resource::<Jump>()
            .init_resource::<Plays>()
            .init_resource::<Sent>()
            .add_plugins((driver::DriverPlugin, border::BorderPlugin, mark::MarkPlugin))
            .add_systems(
                PreUpdate,
                (read, hear, whose, rebind, have_map, point, act, follow_menu)
                    .chain()
                    .after(InputSystems),
            )
            .add_systems(Update, jump::jump.after(Locate));
    }
}

/// How many buttons may be given out.
const BUTTONS: usize = PadButton::ALL.len();

/// How far down a button is that counts as pressed (a trigger's pull).
const PRESSED: f32 = 0.5;

/// How far a stick is pushed by a player who has just taken the controller up.
const PUSHED: f32 = 0.4;

/// What the controllers say now: the sticks, each shaped, the directional pad, one of the four
/// ways or none (up being less, as in the window), and how far each button is down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub left: Vec2,
    pub right: Vec2,
    pub way: Vec2,
    pub down: [f32; BUTTONS],
}

/// How far a stick at rest may lie from its middle.
const DEAD: f32 = 0.16;

/// What a stick pushed to `raw` asks: nothing near its middle, then from nothing to all of it at
/// the rim, whichever way it is pushed.
pub fn shaped(raw: Vec2) -> Vec2 {
    let far = raw.length();
    if far <= DEAD {
        return Vec2::ZERO;
    }
    raw / far * ((far - DEAD) / (0.96 - DEAD)).min(1.0)
}

impl Reading {
    /// Whether anything of it is touched.
    fn asks(&self) -> bool {
        self.left != Vec2::ZERO
            || self.right != Vec2::ZERO
            || self.way != Vec2::ZERO
            || self.down.iter().any(|d| *d >= PRESSED)
    }

    fn of(pad: &Gamepad) -> Reading {
        let on = |b| if pad.pressed(b) { 1.0 } else { 0.0 };
        let way = Vec2::new(
            on(GamepadButton::DPadRight) - on(GamepadButton::DPadLeft),
            on(GamepadButton::DPadDown) - on(GamepadButton::DPadUp),
        );
        Reading {
            left: shaped(pad.left_stick()),
            right: shaped(pad.right_stick()),
            // Two at once are neither.
            way: if way.x != 0.0 && way.y != 0.0 {
                Vec2::ZERO
            } else {
                way
            },
            down: PadButton::ALL.map(|b| {
                let code = b.code();
                pad.get(code).unwrap_or(0.0).max(on(code)).clamp(0.0, 1.0)
            }),
        }
    }
}

/// Which way a button of the directional pad is.
fn way_of(button: GamepadButton) -> Option<Vec2> {
    match button {
        GamepadButton::DPadUp => Some(-Vec2::Y),
        GamepadButton::DPadDown => Some(Vec2::Y),
        GamepadButton::DPadLeft => Some(-Vec2::X),
        GamepadButton::DPadRight => Some(Vec2::X),
        _ => None,
    }
}

/// How long the controller listened to is left alone before another is, in seconds.
const LEFT_ALONE: f32 = 0.6;

/// Which of the controllers in use (`asking`, in their order) is listened to: the one that was
/// (`lead`, `quiet` seconds since it said anything), while it says something or did a moment ago,
/// else the first that does.
pub fn leads(lead: Option<Entity>, quiet: f32, asking: &[Entity]) -> Option<Entity> {
    match lead {
        Some(lead) if asking.contains(&lead) || quiet < LEFT_ALONE => Some(lead),
        _ => asking.first().copied().or(lead),
    }
}

/// The controller as the player holds it.
#[derive(Resource, Debug, Default)]
pub struct Pad {
    now: Reading,
    was: Reading,
    /// The controller listened to, and for how long it has said nothing, in seconds.
    lead: Option<Entity>,
    silent: f32,
    /// The ways the directional pad was pressed this frame, in order.
    steps: Vec<Vec2>,
    /// The buttons that went down and up again within this frame.
    tapped: [bool; BUTTONS],
    /// Held since before they counted: not down until they are let go of.
    ignored: [bool; BUTTONS],
    /// Whose names its buttons go by, once there is one.
    pub family: Option<Family>,
    /// The pointer's button is down by it.
    clicking: bool,
    /// How long the directional pad has been held since it was last pressed, in seconds.
    held: f32,
    /// It has the map in place of the camera.
    map: Option<HasMap>,
    /// The button that gives it the map was let go of with nothing done to that: this frame it does what
    /// else it does.
    let_go: bool,
}

/// The map in a controller's hands: for how long, in seconds, and whether anything was done with it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct HasMap {
    secs: f32,
    used: bool,
}

/// The button that gives a controller the map while it is held, and how soon it is let go of by a player who
/// only pressed it, in seconds.
const MAP: Action = Action::Previous;
const ONLY_PRESSED: f32 = 0.4;

fn index(button: PadButton) -> usize {
    PadButton::ALL
        .iter()
        .position(|b| *b == button)
        .unwrap_or(0)
}

impl Pad {
    /// What is asked by `action`'s button: how far down it is.
    fn value(&self, bound: &Controller, action: Action) -> f32 {
        bound
            .button(action)
            .map_or(0.0, |b| self.now.down[index(b)])
    }

    /// Whether `button` went down this frame.
    fn went_down(&self, button: PadButton) -> bool {
        let i = index(button);
        self.tapped[i] || (self.now.down[i] >= PRESSED && self.was.down[i] < PRESSED)
    }

    /// Whether the player has taken it up: a button or the directional pad pressed, or a stick
    /// pushed further than a worn one lies at rest. Not a button merely held.
    fn used(&self) -> bool {
        let pushed = |stick: Vec2| stick.length() > PUSHED;
        pushed(self.now.left)
            || pushed(self.now.right)
            || !self.steps.is_empty()
            || PadButton::ALL.into_iter().any(|b| self.went_down(b))
    }

    fn pressed(&self, bound: &Controller, action: Action) -> bool {
        bound.button(action).is_some_and(|b| self.went_down(b))
    }
}

/// Reads the controllers: which is listened to, and what it says.
fn read(
    time: Res<Time<Real>>,
    pads: Query<(Entity, &Gamepad)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut presses: MessageReader<GamepadButtonStateChangedEvent>,
    mut pad: ResMut<Pad>,
) {
    let pad = &mut *pad;
    let dt = time.delta_secs();
    let presses: Vec<_> = presses.read().copied().collect();
    // The one in the player's hands before the one Steam makes up, where both speak at once.
    let mut there: Vec<(Entity, &Gamepad)> = pads.iter().collect();
    there.sort_by_key(|(e, p)| {
        (
            Family::of(p.vendor_id(), p.product_id()) != Family::Steam,
            *e,
        )
    });
    pad.family = there
        .first()
        .map(|(_, p)| Family::of(p.vendor_id(), p.product_id()));
    let asking: Vec<Entity> = there
        .iter()
        .filter(|(e, p)| presses.iter().any(|x| x.entity == *e) || Reading::of(p).asks())
        .map(|(e, _)| *e)
        .collect();
    // One switched off or out of reach is no longer there, whatever was held on it.
    let kept = pad.lead.filter(|e| pads.contains(*e));
    let lead = leads(kept, pad.silent + dt, &asking);
    pad.silent = match lead {
        Some(e) if asking.contains(&e) => 0.0,
        _ => pad.silent + dt,
    };
    pad.lead = lead;
    let mut now = lead
        .and_then(|e| pads.get(e).ok())
        .map(|(_, p)| Reading::of(p))
        .unwrap_or_default();
    pad.steps.clear();
    pad.tapped = [false; BUTTONS];
    for press in presses.iter().filter(|p| Some(p.entity) == lead) {
        if press.state != ButtonState::Pressed {
            continue;
        }
        if let Some(way) = way_of(press.button) {
            pad.steps.push(way);
        } else if let Some(i) = PadButton::ALL.iter().position(|b| b.code() == press.button) {
            pad.tapped[i] = now.down[i] < PRESSED;
        }
    }

    let focused = windows.single().is_ok_and(|w| w.focused);
    for (value, ignored) in now.down.iter_mut().zip(&mut pad.ignored) {
        let down = *value >= PRESSED;
        *ignored = down && (*ignored || !focused);
        if *ignored {
            *value = 0.0;
        }
    }
    if !focused {
        now = Reading::default();
        pad.steps.clear();
        pad.tapped = [false; BUTTONS];
    }
    pad.was = std::mem::replace(&mut pad.now, now);
}

/// What the player plays with: whichever was used last.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Plays {
    /// The mouse and the keys: the pointer is drawn where the mouse has it.
    #[default]
    Mouse,
    /// A controller: no pointer is drawn, and what is chosen is marked.
    Pad,
}

/// What of the window's events is [`Device`]'s own and not the player's: how many it has sent
/// since they were last looked through, all of them before anything the window sends next. And
/// where the player's mouse has the pointer.
#[derive(Resource, Debug, Default)]
pub struct Sent {
    events: usize,
    mouse: Option<Vec2>,
    /// The player has just used the mouse or the keys.
    taken: bool,
    /// Where the pointer was put last, the newest at the end. Bevy has the system's pointer
    /// follow it there as anything else of the window changes, and the window then says so some
    /// frames later: an echo, and no hand on the mouse.
    pointed: Vec<Vec2>,
}

/// How many places the pointer was put in may yet be echoed.
const ECHOES: usize = 8;

/// How far the mouse has to be moved for the player to be using it, in pixels: a table that is
/// knocked, or a window that comes up under a mouse at rest, moves it less or not at all.
const NUDGED: f32 = 3.0;

/// Finds whether the player has done anything with the mouse or the keys, and where the mouse
/// has the pointer.
fn hear(mut events: MessageReader<WindowEvent>, plays: Res<Plays>, mut sent: ResMut<Sent>) {
    let own = std::mem::take(&mut sent.events);
    sent.taken = false;
    let theirs = events.read().filter(|e| {
        matches!(
            e,
            WindowEvent::CursorMoved(_)
                | WindowEvent::MouseButtonInput(_)
                | WindowEvent::MouseWheel(_)
                | WindowEvent::KeyboardInput(_)
        )
    });
    for event in theirs.skip(own) {
        match event {
            WindowEvent::CursorMoved(to) => {
                let to = to.position;
                if sent.pointed.iter().any(|at| at.distance(to) < 1.0) {
                    continue;
                }
                match sent.mouse {
                    Some(from) if from.distance(to) < NUDGED => {}
                    // The first word of where it is, as the window opens under it.
                    None if *plays == Plays::Pad => sent.mouse = Some(to),
                    _ => {
                        sent.mouse = Some(to);
                        sent.taken = true;
                    }
                }
            }
            WindowEvent::KeyboardInput(key) => sent.taken |= key.state == ButtonState::Pressed,
            _ => sent.taken = true,
        }
    }
}

/// Gives the player the controller or the mouse and the keys, and puts the pointer back where
/// the mouse has it as those are taken up again.
fn whose(
    pad: Res<Pad>,
    mut plays: ResMut<Plays>,
    (mut jump, mut located): (ResMut<Jump>, ResMut<Located>),
    mut device: Device,
) {
    let now = if pad.used() {
        Plays::Pad
    } else if device.sent.taken {
        Plays::Mouse
    } else {
        *plays
    };
    if now == *plays {
        return;
    }
    *plays = now;
    match now {
        // What the pointer is on is what the player has chosen, if it can be.
        Plays::Pad => {
            jump.ask(Ask::Here);
            located.asked = true;
        }
        Plays::Mouse => {
            jump.let_go();
            if let Some(at) = device.sent.mouse {
                device.point(at);
            }
        }
    }
}

/// The pointer, its button, the wheel and the keys, as if the player had moved the mouse or
/// pressed them. Bevy reads a mouse and keyboard from two places, the window's events (picking)
/// and each kind's own (the rest), so everything goes to both; it is seen the next frame.
#[derive(SystemParam)]
pub struct Device<'w, 's> {
    windows: Query<'w, 's, (Entity, &'static mut Window), With<PrimaryWindow>>,
    all: MessageWriter<'w, WindowEvent>,
    moved: MessageWriter<'w, CursorMoved>,
    clicked: MessageWriter<'w, MouseButtonInput>,
    turned: MessageWriter<'w, MouseWheel>,
    keyed: MessageWriter<'w, KeyboardInput>,
    sent: ResMut<'w, Sent>,
}

impl Device<'_, '_> {
    /// Sends one of the window's events, which is then known for this client's own.
    fn send(&mut self, event: WindowEvent) {
        self.sent.events += 1;
        self.all.write(event);
    }

    /// The window's size in logical pixels, and how many of its own there are to one.
    pub fn window(&self) -> Option<(Vec2, f32)> {
        let (_, window) = self.windows.single().ok()?;
        Some((window.size(), window.scale_factor()))
    }

    /// Where the pointer is.
    pub fn at(&self) -> Option<Vec2> {
        self.windows.single().ok()?.1.cursor_position()
    }

    /// Moves the pointer to a place in the window.
    pub fn point(&mut self, at: Vec2) {
        let Ok((entity, mut window)) = self.windows.single_mut() else {
            return;
        };
        let at = at.clamp(Vec2::ZERO, (window.size() - Vec2::ONE).max(Vec2::ZERO));
        let before = window.cursor_position();
        if before == Some(at) {
            return;
        }
        // Without saying the window changed: Bevy would ask the system to put its own cursor
        // there, which not every system lets a program do.
        window
            .bypass_change_detection()
            .set_cursor_position(Some(at));
        if self.sent.pointed.len() == ECHOES {
            self.sent.pointed.remove(0);
        }
        self.sent.pointed.push(at);
        let event = CursorMoved {
            window: entity,
            position: at,
            delta: before.map(|b| at - b),
        };
        self.send(event.clone().into());
        self.moved.write(event);
    }

    /// The pointer's button, down or up.
    pub fn click(&mut self, state: ButtonState) {
        let Ok((window, _)) = self.windows.single() else {
            return;
        };
        let event = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        self.send(event.into());
        self.clicked.write(event);
    }

    /// The wheel, turned away from the player by so many notches or pixels.
    fn wheel(&mut self, unit: MouseScrollUnit, y: f32) {
        let Ok((window, _)) = self.windows.single() else {
            return;
        };
        let event = MouseWheel {
            unit,
            x: 0.0,
            y,
            window,
            phase: TouchPhase::Moved,
        };
        self.send(event.into());
        self.turned.write(event);
    }

    /// A key pressed and let go of. One that writes a letter writes none.
    fn tap(&mut self, key_code: KeyCode, logical_key: Key) {
        let Ok((window, _)) = self.windows.single() else {
            return;
        };
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let event = KeyboardInput {
                key_code,
                logical_key: logical_key.clone(),
                state,
                text: None,
                repeat: false,
                window,
            };
            self.send(event.clone().into());
            self.keyed.write(event);
        }
    }

    /// A key read by where it is on the keyboard alone.
    fn shortcut(&mut self, key: KeyCode) {
        self.tap(
            key,
            Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        );
    }
}

/// An action whose button the player is choosing (*Controller*), and why the last one pressed
/// would not do.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Rebinding {
    pub action: Option<Action>,
    pub refused: Option<Needed>,
}

impl Rebinding {
    /// Waits for `action`'s button, or no longer where it already does.
    pub fn ask(&mut self, action: Action) {
        *self = Rebinding {
            action: (self.action != Some(action)).then_some(action),
            refused: None,
        };
    }
}

/// The next button pressed is the action's the player is choosing one for; the directional pad,
/// or leaving the page, chooses none.
fn rebind(
    mut pad: ResMut<Pad>,
    mut rebinding: ResMut<Rebinding>,
    mut bound: ResMut<Controller>,
    menu: Option<Res<EscapeMenu>>,
    net: Option<Res<Net>>,
) {
    let Some(action) = rebinding.action else {
        // What was refused is said while the page shows.
        if rebinding.refused.is_some() && !at_page(menu.as_deref()) {
            *rebinding = Rebinding::default();
        }
        return;
    };
    if !at_page(menu.as_deref()) || pad.now.way != Vec2::ZERO {
        *rebinding = Rebinding::default();
        return;
    }
    if let Some(button) = PadButton::ALL.into_iter().find(|b| pad.went_down(*b)) {
        // This press is only for this.
        pad.ignored[index(button)] = true;
        let given = bound.bind(action, button);
        if given.is_ok()
            && let Some(net) = net
        {
            net.send(Request::RememberController(bound.kept()));
        }
        *rebinding = Rebinding {
            action: None,
            refused: given.err(),
        };
    }
    // Nothing else is done with the controller meanwhile.
    pad.now = Reading::default();
    pad.steps.clear();
    pad.tapped = [false; BUTTONS];
}

fn at_page(menu: Option<&EscapeMenu>) -> bool {
    menu.is_some_and(|m| m.open && m.page == Page::Controller)
}

/// What there is about the pointer and the camera, for what the sticks do.
#[derive(SystemParam)]
struct Around<'w, 's> {
    menu: Option<Res<'w, EscapeMenu>>,
    front: Option<Res<'w, Front>>,
    under: Res<'w, Under>,
    lens: Res<'w, Lens>,
    lists: Query<'w, 's, (&'static Node, &'static ComputedNode), With<ScrollArea>>,
}

impl Around<'_, '_> {
    /// Whether the table is there and takes what the player does.
    fn at_table(&self) -> bool {
        escape_menu::closed(self.menu.as_deref()) && self.front.as_ref().is_none_or(|f| !f.shown)
    }

    /// Whether the pointer is over a list with more than it shows.
    fn over_list(&self) -> bool {
        self.under.ui
            && self.under.chain.iter().any(|e| {
                self.lists.get(*e).is_ok_and(|(node, computed)| {
                    node.overflow.y == OverflowAxis::Scroll
                        && computed.content_size().y > computed.size().y + 1.0
                })
            })
    }

    /// Where what the camera looks at is drawn (`camera::Lens`).
    fn middle(&self, window: Vec2) -> Vec2 {
        window / 2.0 + Vec2::new(self.lens.0.x, -self.lens.0.y)
    }
}

/// Window heights a list scrolls in a second.
const SCROLL_SPEED: f32 = 1.4;
/// How long the directional pad is held before it goes on by itself, and then how often it goes,
/// in seconds.
const HELD: f32 = 0.38;
const AGAIN: f32 = 0.13;

/// Whether what has been held `before` seconds and now `after` goes again in between.
pub fn repeats(before: f32, after: f32) -> bool {
    let count = |t: f32| {
        if t < HELD {
            0
        } else {
            1 + ((t - HELD) / AGAIN) as u32
        }
    };
    count(after) > count(before)
}

/// The map while its button is held ([`MAP`]): moved and zoomed as the camera is by the same stick and
/// triggers.
fn have_map(
    time: Res<Time<Real>>,
    mut pad: ResMut<Pad>,
    bound: Res<Controller>,
    around: Around,
    zoom: Option<ResMut<MapZoom>>,
    (free, wheel): (Option<Res<FreeCamera>>, Option<Res<WheelTaken>>),
    cameras: Query<&OrbitCamera>,
) {
    pad.let_go = false;
    let may = around.at_table()
        && !free.is_some_and(|f| f.flies())
        // What the wheel is wanted for, the button turns it for (`act`).
        && !wheel.is_some_and(|w| w.0);
    let Some(mut zoom) = zoom.filter(|z| may && z.zooms()) else {
        pad.map = None;
        return;
    };
    let down = pad.value(&bound, MAP) >= PRESSED;
    if !down {
        let had = pad.map.take();
        pad.let_go = had.is_some_and(|m| !m.used && m.secs < ONLY_PRESSED);
        return;
    }
    if pad.map.is_none() && !pad.pressed(&bound, MAP) {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut map = pad.map.unwrap_or_default();
    map.secs += dt;
    let going = if bound.swap {
        pad.now.right
    } else {
        pad.now.left
    };
    let closer = pad.value(&bound, Action::Closer) - pad.value(&bound, Action::Further);
    if (going != Vec2::ZERO || closer != 0.0)
        && let Some(camera) = cameras.iter().next()
    {
        let over = camera.along(going.x, going.y) * PAN_STICK_SPEED * dt;
        // About what the camera looks at, which is in the middle of what the player sees.
        zoom.steer(closer * TRIGGER_LINES * dt, camera.focus.xz(), over.xz());
        map.used = true;
    }
    map.used |= [Action::LookAt, Action::Home]
        .into_iter()
        .any(|a| pad.pressed(&bound, a));
    pad.map = Some(map);
}

/// The sticks, the directional pad and the triggers: the camera, the lists and what is chosen.
fn point(
    time: Res<Time<Real>>,
    mut pad: ResMut<Pad>,
    bound: Res<Controller>,
    around: Around,
    mut device: Device,
    (mut free, mut steer): (Option<ResMut<FreeCamera>>, ResMut<Steer>),
    (plays, mut jump, mut located): (Res<Plays>, ResMut<Jump>, ResMut<Located>),
) {
    let Some((window, _)) = device.window() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let (mut going, mut looking) = (pad.now.left, pad.now.right);
    if bound.swap {
        std::mem::swap(&mut going, &mut looking);
    }
    let at_table = around.at_table();
    let flies = at_table && free.as_ref().is_some_and(|f| f.flies());
    let mut next = Steer::default();

    // The player's own hand on the mouse has the pointer from there on.
    if *plays == Plays::Mouse
        && let Some(free) = free.as_mut().filter(|f| f.parked)
    {
        free.parked = false;
    }

    // What would move the camera moves the map (`have_map`).
    if at_table && pad.map.is_none() {
        next.go = going;
        next.closer = pad.value(&bound, Action::Closer) - pad.value(&bound, Action::Further);
    }
    if flies {
        let slower = pad.value(&bound, Action::Previous) >= PRESSED;
        let faster = pad.value(&bound, Action::Next) >= PRESSED;
        next.pace = match (slower, faster) {
            (true, false) => 1.0 / FASTER,
            (false, true) => FASTER,
            _ => 1.0,
        };
        if (going != Vec2::ZERO || looking != Vec2::ZERO)
            && let Some(free) = free.as_mut()
        {
            jump.let_go();
            device.point(around.middle(window));
            if !free.parked {
                free.parked = true;
            }
        }
    }
    if !flies && around.over_list() {
        if looking.y != 0.0 {
            let pixels = looking.y * SCROLL_SPEED * window.y * dt;
            device.wheel(MouseScrollUnit::Pixel, pixels);
        }
    } else if at_table {
        let up = if bound.invert { -1.0 } else { 1.0 };
        next.look = looking * looking.length() * Vec2::new(1.0, up) * bound.camera.times();
    }
    steer.set_if_neq(next);

    // Each press is a step, and one held goes on by itself after a while, counted from when it
    // was last pressed: pressed quickly, it may never be seen let go of.
    let way = pad.now.way;
    let mut steps = std::mem::take(&mut pad.steps);
    let pressed = !steps.is_empty();
    let before = if pressed || way != pad.was.way {
        0.0
    } else {
        pad.held
    };
    pad.held = if way == Vec2::ZERO { 0.0 } else { before + dt };
    if !pressed && way != Vec2::ZERO && repeats(before, pad.held) {
        steps.push(way);
    }
    if steps.is_empty() {
        return;
    }
    for way in steps {
        jump.ask(Ask::Toward(way));
    }
    located.asked = true;
    if let Some(free) = free.as_mut().filter(|f| f.parked) {
        free.parked = false;
    }
}

/// What the buttons change that no key or click does.
#[derive(SystemParam)]
struct Doing<'w, 's> {
    menu: Option<ResMut<'w, EscapeMenu>>,
    screen: Option<Res<'w, Screen>>,
    front: Option<Res<'w, Front>>,
    free: Option<ResMut<'w, FreeCamera>>,
    watch: Option<Res<'w, WatchStatus>>,
    look_back: Option<Res<'w, LookBack>>,
    cards: Option<ResMut<'w, SeatCards>>,
    card: Option<Res<'w, Cards>>,
    open: Option<ResMut<'w, spread::Open>>,
    icons: Option<ResMut<'w, Opened>>,
    left: MessageWriter<'w, spread::Left>,
    focus: Option<Res<'w, InputFocus>>,
    fields: Query<'w, 's, (), TakesTyping>,
    wheel: Option<Res<'w, WheelTaken>>,
    hovering: Option<Res<'w, Hovering>>,
    zoom: Option<ResMut<'w, MapZoom>>,
    closer: Option<MessageWriter<'w, DoubleClicked>>,
    read: Query<
        'w,
        's,
        (Entity, &'static InheritedVisibility, &'static ComputedNode),
        With<OkButton>,
    >,
}

/// What puts the camera back where the board is framed.
#[derive(SystemParam)]
struct Framing<'w> {
    glide: Option<ResMut<'w, Glide>>,
    framed: Option<Res<'w, Framed>>,
    start: Option<Res<'w, StartView>>,
    room: Option<Res<'w, Room>>,
    floor: Option<Res<'w, Floor>>,
}

impl Framing<'_> {
    fn home(&mut self, window: Vec2) {
        let (Some(glide), Some(framed)) = (self.glide.as_mut(), self.framed.as_ref()) else {
            return;
        };
        let start = self.start.as_deref().copied().unwrap_or_default();
        let room = (
            self.room.as_deref().copied().unwrap_or_default(),
            self.floor.as_deref().copied().unwrap_or_default(),
        );
        if let Some(orbit) = framed.framing(&start, room, Some(window)) {
            glide.home(orbit);
        }
    }
}

impl Doing<'_, '_> {
    fn menu_open(&self) -> bool {
        !escape_menu::closed(self.menu.as_deref())
    }

    fn typing(&self) -> bool {
        let focus = self.focus.as_ref().and_then(|f| f.get());
        focus.is_some_and(|e| self.fields.contains(e))
    }

    /// Whether Esc would go a step back from something, and not open the menu
    /// (`escape_menu::toggle_on_escape`).
    fn escapes(&self) -> bool {
        self.menu_open()
            || self.typing()
            || self
                .look_back
                .as_ref()
                .is_some_and(|b| b.target().is_some())
            || self.card.as_ref().is_some_and(|c| c.is_shown())
            || self.free.as_ref().is_some_and(|f| f.flies())
    }

    /// The button that says what is shown was read, if there is one.
    fn ok(&self) -> Option<Entity> {
        self.read
            .iter()
            .find(|(_, seen, node)| seen.get() && node.size() != Vec2::ZERO)
            .map(|(e, ..)| e)
    }
}

/// The buttons: each does what the player has given it.
fn act(
    mut commands: Commands,
    mut pad: ResMut<Pad>,
    bound: Res<Controller>,
    mut device: Device,
    mut doing: Doing,
    mut framing: Framing,
    (mut jump, mut located): (ResMut<Jump>, ResMut<Located>),
) {
    let Some((window, _)) = device.window() else {
        return;
    };
    let flies = doing.free.as_ref().is_some_and(|f| f.flies());
    let clicks = pad.value(&bound, Action::Click) >= PRESSED;
    let clicked = pad.pressed(&bound, Action::Click);
    if clicked && jump.chosen.is_none() && !flies {
        // Nothing is marked: the player is shown what there is before anything is done to it.
        jump.ask(Ask::Something);
        located.asked = true;
    } else if clicked {
        if device.at().is_none() {
            device.point(window / 2.0);
        }
        device.click(ButtonState::Pressed);
        pad.clicking = true;
    }
    if pad.clicking && !clicks {
        pad.clicking = false;
        device.click(ButtonState::Released);
    }
    let shown = doing.front.as_ref().is_some_and(|f| f.shown);
    let table = !doing.menu_open() && !shown;
    let has_map = pad.map.is_some();
    for action in Action::ALL {
        let asked = if action == MAP {
            (pad.pressed(&bound, action) && !has_map) || pad.let_go
        } else {
            pad.pressed(&bound, action)
        };
        if !asked {
            continue;
        }
        match action {
            // Read above, or in `point`, for as long as they are held.
            Action::Click | Action::Closer | Action::Further => {}
            Action::Back => {
                if doing.escapes() {
                    device.tap(KeyCode::Escape, Key::Escape);
                } else if let Some(open) = doing.open.as_mut()
                    && open.may_leave()
                {
                    spread::leave(open, &mut doing.left);
                } else if !doing.icons.as_mut().is_some_and(|i| i.shut()) {
                    device.tap(KeyCode::Backspace, Key::Backspace);
                }
            }
            Action::Play => match doing.ok().filter(|_| table) {
                Some(entity) => commands.trigger(Activate { entity }),
                None => device.tap(KeyCode::Enter, Key::Enter),
            },
            Action::LookAt if has_map => {
                let at = doing.hovering.as_ref().and_then(|h| h.0.clone());
                let chosen = jump.chosen.map(|c| c.thing);
                if let (Some(at), Some(closer)) = (at, doing.closer.as_mut()) {
                    let hit = match chosen {
                        Some(jump::Thing::Place(place)) => Some(place),
                        _ => None,
                    };
                    closer.write(DoubleClicked { at, hit, map: true });
                }
            }
            Action::Home if has_map => {
                if let Some(zoom) = doing.zoom.as_mut() {
                    zoom.whole();
                }
            }
            Action::LookAt if table && !doing.typing() => {
                if doing.hovering.as_ref().is_some_and(|h| h.0.is_some()) {
                    device.shortcut(KeyCode::KeyF);
                }
            }
            Action::LookAt => {}
            Action::Previous | Action::Next if table && flies => {}
            Action::Previous | Action::Next => {
                let next = action == Action::Next;
                if table && doing.wheel.as_ref().is_some_and(|w| w.0) {
                    device.wheel(MouseScrollUnit::Line, if next { 1.0 } else { -1.0 });
                } else {
                    jump.ask(Ask::Panel { next });
                    located.asked = true;
                }
            }
            Action::FreeCamera if table => {
                if let Some(free) = doing.free.as_mut() {
                    let family = pad.family.unwrap_or_default();
                    free.toggle(&flight_words(&bound, family));
                }
            }
            Action::FreeCamera => {}
            Action::Home if table => {
                if let Some(free) = doing.free.as_mut().filter(|f| f.flies()) {
                    free.land();
                }
                framing.home(window);
            }
            Action::Home => {}
            Action::Menu => {
                let login = doing.screen.as_deref() == Some(&Screen::Login);
                if let Some(menu) = doing.menu.as_mut().filter(|_| !login) {
                    if menu.open {
                        menu.open = false;
                    } else {
                        menu.copied = false;
                        menu.open_at(Page::Menu);
                    }
                }
            }
            Action::Card if table => {
                let table = doing.watch.as_ref().and_then(|w| w.table.as_ref());
                if let (Some(table), Some(cards)) = (table, doing.cards.as_mut()) {
                    let seat = table
                        .yours()
                        .map(|s| s.seat)
                        .or(table.state.impulse_seat)
                        .or(table.game.seats.first().map(|s| s.seat));
                    if let Some(seat) = seat {
                        cards.toggle(&table.room_code, seat);
                    }
                }
            }
            Action::Card => {}
            Action::Chat | Action::Moves if table && !doing.typing() => {
                device.shortcut(if action == Action::Chat {
                    KeyCode::KeyT
                } else {
                    KeyCode::KeyH
                });
            }
            Action::Chat | Action::Moves => {}
        }
    }
}

/// As the menu opens, closes or turns to another page while the player has the controller, what
/// is chosen goes along: the first item of a page opened, once it is drawn; back on a page, or at
/// the table, what was chosen there.
fn follow_menu(
    menu: Option<Res<EscapeMenu>>,
    plays: Res<Plays>,
    mut jump: ResMut<Jump>,
    mut shown: Local<Option<Page>>,
    mut left: Local<Vec<(Option<Page>, Option<Vec2>)>>,
) {
    let now = menu.as_ref().filter(|m| m.open).map(|m| m.page);
    if now == *shown {
        return;
    }
    let before = std::mem::replace(&mut *shown, now);
    let been = left.iter().position(|(page, _)| *page == now);
    let back = been.map(|i| {
        let (_, at) = left[i];
        left.truncate(i);
        at
    });
    if back.is_none() {
        left.push((before, jump.chosen.map(|c| c.rect.center())));
    }
    if now.is_none() {
        left.clear();
    }
    if *plays != Plays::Pad {
        return;
    }
    match back {
        Some(Some(at)) => jump.only(Ask::Near(at, 2)),
        // Nothing was chosen at the table before.
        Some(None) if now.is_none() => jump.let_go(),
        _ => jump.only(Ask::First(2)),
    }
}

/// How the free camera is flown with a controller, said as it begins.
pub fn flight_words(bound: &Controller, family: Family) -> String {
    let (go, look) = if bound.swap {
        ("Right stick", "Left stick")
    } else {
        ("Left stick", "Right stick")
    };
    let label = |action| bound.button(action).map(|b| b.label(family));
    let mut words = vec![
        "Free camera".to_string(),
        format!("{go}: move"),
        format!("{look}: look"),
    ];
    if let (Some(down), Some(up)) = (label(Action::Further), label(Action::Closer)) {
        words.push(format!("{down}, {up}: down, up"));
    }
    if let Some(faster) = label(Action::Next) {
        words.push(format!("{faster}: faster"));
    }
    if let Some(back) = label(Action::Back).or(label(Action::FreeCamera)) {
        words.push(format!("{back}: back to the table"));
    }
    words.join("   ·   ")
}

/// Something of the controller the player changes on its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The button for an action: the next one pressed.
    Button(Action),
    CameraSpeed,
    Invert,
    Swap,
    /// Everything as it comes.
    Reset,
}

/// Makes a change the player chose, and keeps it.
pub fn change(change: Change, bound: &mut Controller, rebinding: &mut Rebinding, net: &Net) {
    if let Change::Button(action) = change {
        rebinding.ask(action);
        return;
    }
    *rebinding = Rebinding::default();
    match change {
        Change::Button(_) => {}
        Change::CameraSpeed => bound.camera = bound.camera.next(),
        Change::Invert => bound.invert = !bound.invert,
        Change::Swap => bound.swap = !bound.swap,
        Change::Reset => *bound = Controller::default(),
    }
    net.send(Request::RememberController(bound.kept()));
}

/// What the sticks and the directional pad do, which no button can be given, and how a map is had: for the
/// page.
pub fn always(bound: &Controller, family: Family) -> Vec<(String, String)> {
    let (go, look) = if bound.swap {
        ("Right stick", "Left stick")
    } else {
        ("Left stick", "Right stick")
    };
    let mut out = [
        (go, "Slide the camera across the table"),
        (look, "Turn and tilt the camera; in a list, scroll it"),
        ("D-pad", "Go to the next thing you can choose"),
        ("Free camera", "One stick moves you, the other looks about"),
    ]
    .map(|(what, does)| (what.to_string(), does.to_string()))
    .to_vec();
    out.extend(map_words(bound, family));
    out
}

/// How a controller zooms a map in its board, and by which button held, if one is.
fn map_words(bound: &Controller, family: Family) -> Option<(String, String)> {
    let label = |action| bound.button(action).map(|b| b.label(family));
    let go = if bound.swap {
        "right stick"
    } else {
        "left stick"
    };
    let mut does = vec![format!("the {go} moves it")];
    if let (Some(out), Some(closer)) = (label(Action::Further), label(Action::Closer)) {
        does.push(format!("{out} and {closer} zoom it"));
    }
    if let Some(at) = label(Action::LookAt) {
        does.push(format!("{at} zooms into the place chosen"));
    }
    if let Some(whole) = label(Action::Home) {
        let whole = whole.replace("Right stick", "the right stick");
        let whole = whole.replace("Left stick", "the left stick");
        does.push(format!("{whole} shows it whole"));
    }
    let does = format!("The map, not the camera: {}", does.join("; "));
    Some((format!("{}, held", label(MAP)?), does))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;
    use bevy::input::gamepad::{
        GamepadAxis, GamepadSettings, RawGamepadButtonChangedEvent, RawGamepadEvent,
    };
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn a_stick_asks_nothing_at_rest_and_everything_at_its_rim_whichever_way() {
        assert_eq!(shaped(Vec2::new(0.1, -0.1)), Vec2::ZERO, "worn, at rest");
        for angle in [0.0_f32, 0.7, 2.0, 4.4] {
            let way = Vec2::from_angle(angle);
            assert!((shaped(way).length() - 1.0).abs() < 1e-5);
            let half = shaped(way * 0.5);
            assert!(half.length() > 0.3 && half.length() < 0.6);
            assert!(half.normalize().dot(way) > 0.9999, "the same way");
        }
        // A square rim's corner asks no more.
        assert!(shaped(Vec2::ONE).length() <= 1.0 + 1e-5);
    }

    #[test]
    fn a_way_held_goes_on_by_itself_after_a_moment() {
        let mut held = 0.0;
        let mut went = Vec::new();
        while held < 1.0 {
            let after = held + 0.01;
            if repeats(held, after) {
                went.push(after);
            }
            held = after;
        }
        assert_eq!(went.len(), 5, "{went:?}");
        assert!((went[0] - HELD).abs() < 0.02 && (went[1] - went[0] - AGAIN).abs() < 0.02);
    }

    #[test]
    fn a_flights_words_name_the_buttons_as_they_are_given() {
        let mut bound = Controller::default();
        let words = flight_words(&bound, Family::Xbox);
        assert!(words.contains("LT, RT: down, up"), "{words}");
        assert!(words.contains("B: back to the table"), "{words}");
        bound.bind(Action::Back, PadButton::Y).unwrap();
        bound.swap = true;
        let words = flight_words(&bound, Family::Steam);
        assert!(words.contains("L2, R2: down, up"), "{words}");
        assert!(words.contains("Right stick: move"), "{words}");
        assert!(words.contains("Y: back to the table"), "{words}");
    }

    /// What reached the client as if from the mouse and the keys.
    #[derive(Resource, Default)]
    struct Heard {
        clicks: Vec<ButtonState>,
        keys: Vec<KeyCode>,
        notches: Vec<f32>,
    }

    fn listen(
        mut heard: ResMut<Heard>,
        mut clicks: MessageReader<MouseButtonInput>,
        mut keys: MessageReader<KeyboardInput>,
        mut wheel: MessageReader<MouseWheel>,
    ) {
        heard.clicks.extend(clicks.read().map(|c| c.state));
        let down = keys.read().filter(|k| k.state == ButtonState::Pressed);
        heard.keys.extend(down.map(|k| k.key_code));
        heard.notches.extend(wheel.read().map(|w| w.y));
    }

    /// A window with the focus and a controller, a sixtieth of a second a frame, with none of
    /// what the pointer and the pad find on the table.
    struct Held {
        app: App,
        pad: Entity,
        window: Entity,
    }

    impl Held {
        fn new() -> Held {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, InputPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(
                    16_667,
                )))
                .add_message::<WindowEvent>()
                .add_message::<CursorMoved>()
                .add_message::<spread::Left>()
                .init_resource::<Controller>()
                .init_resource::<Pad>()
                .init_resource::<Rebinding>()
                .init_resource::<Jump>()
                .init_resource::<Plays>()
                .init_resource::<Sent>()
                .init_resource::<Located>()
                .init_resource::<Under>()
                .init_resource::<Lens>()
                .init_resource::<Steer>()
                .init_resource::<FreeCamera>()
                .init_resource::<WheelTaken>()
                .init_resource::<EscapeMenu>()
                .init_resource::<Heard>()
                .add_systems(
                    PreUpdate,
                    (read, hear, whose, rebind, have_map, point, act, follow_menu)
                        .chain()
                        .after(InputSystems),
                )
                .add_systems(Update, listen);
            let window = app
                .world_mut()
                .spawn((
                    Window {
                        resolution: (1000, 600).into(),
                        focused: true,
                        ..default()
                    },
                    PrimaryWindow,
                ))
                .id();
            let pad = app
                .world_mut()
                .spawn((Gamepad::default(), GamepadSettings::default()))
                .id();
            let mut held = Held { app, pad, window };
            held.frames(2);
            held
        }

        /// Has something chosen at a place in the window.
        fn choose(&mut self, at: Vec2) {
            let rect = Rect::from_center_size(at, Vec2::splat(20.0));
            self.change::<Jump>(|j| {
                j.let_go();
                j.chosen = Some(jump::Chosen::at(rect));
            });
        }

        fn frames(&mut self, n: usize) {
            for _ in 0..n {
                self.app.update();
            }
        }

        fn gamepad(&mut self) -> Mut<'_, Gamepad> {
            self.app.world_mut().get_mut::<Gamepad>(self.pad).unwrap()
        }

        /// What a controller says as its driver says it.
        fn raw(&mut self, pad: Entity, button: GamepadButton, value: f32) {
            let event = RawGamepadButtonChangedEvent::new(pad, button, value);
            let event = RawGamepadEvent::from(event);
            self.app.world_mut().write_message(event);
        }

        /// The player's mouse, moved to a place as the window says it.
        fn mouse(&mut self, to: Vec2) {
            let window = self.window;
            let event = CursorMoved {
                window,
                position: to,
                delta: None,
            };
            let world = self.app.world_mut();
            let mut there = world.get_mut::<Window>(window).unwrap();
            there.set_cursor_position(Some(to));
            world.write_message(WindowEvent::from(event));
        }

        /// A key pressed on the player's keyboard.
        fn key(&mut self, key_code: KeyCode) {
            let event = KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: self.window,
            };
            self.app.world_mut().write_message(WindowEvent::from(event));
        }

        fn device(&mut self, does: impl FnOnce(&mut Device)) {
            let world = self.app.world_mut();
            let mut state = bevy::ecs::system::SystemState::<Device>::new(world);
            let mut device = state.get_mut(world).unwrap();
            does(&mut device);
            state.apply(world);
        }

        fn hold(&mut self, button: PadButton, down: f32) {
            self.gamepad().analog_mut().set(button.code(), down);
        }

        fn tap(&mut self, button: PadButton) {
            self.hold(button, 1.0);
            self.frames(2);
            self.hold(button, 0.0);
            self.frames(2);
        }

        fn stick(&mut self, x: GamepadAxis, y: GamepadAxis, to: Vec2) {
            let mut pad = self.gamepad();
            pad.analog_mut().set(x, to.x);
            pad.analog_mut().set(y, to.y);
        }

        fn left(&mut self, to: Vec2) {
            self.stick(GamepadAxis::LeftStickX, GamepadAxis::LeftStickY, to);
        }

        fn right(&mut self, to: Vec2) {
            self.stick(GamepadAxis::RightStickX, GamepadAxis::RightStickY, to);
        }

        fn at(&self) -> Option<Vec2> {
            let window = self.app.world().get::<Window>(self.window).unwrap();
            window.cursor_position()
        }

        fn get<R: Resource>(&self) -> &R {
            self.app.world().resource::<R>()
        }

        fn change<R: Resource<Mutability = bevy::ecs::component::Mutable>>(
            &mut self,
            how: impl FnOnce(&mut R),
        ) {
            how(&mut self.app.world_mut().resource_mut::<R>());
        }
    }

    #[test]
    fn the_left_stick_slides_the_table_and_never_moves_the_pointer() {
        let mut held = Held::new();
        held.left(Vec2::new(1.0, 0.0));
        held.frames(30);
        assert!(held.get::<Steer>().go.x > 0.9);
        assert_eq!(held.at(), None);
        held.left(Vec2::ZERO);
        held.frames(1);
        assert_eq!(*held.get::<Steer>(), Steer::default());
        // Nothing slides behind the menu.
        held.change::<EscapeMenu>(|m| m.open = true);
        held.left(Vec2::X);
        held.frames(2);
        assert_eq!(*held.get::<Steer>(), Steer::default());
    }

    fn asked(held: &Held) -> Vec<Ask> {
        held.get::<Jump>().asked().to_vec()
    }

    #[test]
    fn every_press_of_the_directional_pad_is_a_step_though_two_come_within_a_frame() {
        let mut held = Held::new();
        for _ in 0..2 {
            held.raw(held.pad, GamepadButton::DPadRight, 1.0);
            held.raw(held.pad, GamepadButton::DPadRight, 0.0);
        }
        held.raw(held.pad, GamepadButton::DPadDown, 1.0);
        held.frames(1);
        let (right, down) = (Ask::Toward(Vec2::X), Ask::Toward(Vec2::Y));
        assert_eq!(asked(&held), [Ask::Here, right, right, down]);
    }

    #[test]
    fn a_pad_pressed_quickly_is_not_one_held() {
        // Never seen let go of: up and down again between two frames, for a second.
        let mut held = Held::new();
        held.raw(held.pad, GamepadButton::DPadRight, 1.0);
        held.frames(1);
        for _ in 0..12 {
            held.frames(4);
            held.raw(held.pad, GamepadButton::DPadRight, 0.0);
            held.raw(held.pad, GamepadButton::DPadRight, 1.0);
            held.frames(1);
        }
        assert_eq!(asked(&held).len(), 1 + 13, "one for each press");
        // Held, it goes on by itself.
        held.frames(60);
        assert!(asked(&held).len() > 1 + 13 + 3);
    }

    #[test]
    fn two_controllers_that_are_one_are_not_both_listened_to() {
        // What Steam makes up says the same a little after the one in the player's hands.
        let mut held = Held::new();
        let other = (Gamepad::default(), GamepadSettings::default());
        let other = held.app.world_mut().spawn(other).id();
        let right = GamepadButton::DPadRight;
        for _ in 0..10 {
            held.raw(held.pad, right, 1.0);
            held.frames(1);
            held.raw(other, right, 1.0);
            held.frames(3);
            held.raw(held.pad, right, 0.0);
            held.frames(1);
            held.raw(held.pad, right, 1.0);
            held.raw(other, right, 0.0);
            held.frames(4);
            held.raw(held.pad, right, 0.0);
            held.frames(4);
        }
        assert_eq!(asked(&held).len(), 1 + 20);
    }

    #[test]
    fn the_controller_listened_to_is_the_one_in_use() {
        let of = |n| Entity::from_raw_u32(n).unwrap();
        let (a, b) = (of(1), of(2));
        assert_eq!(leads(None, 9.0, &[a, b]), Some(a), "the first of two");
        assert_eq!(leads(Some(b), 0.0, &[a, b]), Some(b), "the one it was");
        assert_eq!(leads(Some(a), 0.2, &[b]), Some(a), "it spoke just now");
        assert_eq!(leads(Some(a), 2.0, &[b]), Some(b), "taken up in its place");
        assert_eq!(
            leads(None, 0.0, &[b]),
            Some(b),
            "the other was switched off"
        );
        assert_eq!(leads(Some(a), 5.0, &[]), Some(a));
    }

    #[test]
    fn one_switched_off_lets_go_of_everything() {
        let mut held = Held::new();
        held.choose(Vec2::new(500.0, 300.0));
        held.hold(PadButton::A, 1.0);
        held.left(Vec2::Y);
        held.frames(3);
        assert_eq!(held.get::<Heard>().clicks, [ButtonState::Pressed]);
        let pad = held.pad;
        held.app.world_mut().entity_mut(pad).remove::<Gamepad>();
        held.frames(3);
        let both = [ButtonState::Pressed, ButtonState::Released];
        assert_eq!(held.get::<Heard>().clicks, both);
        assert_eq!(*held.get::<Steer>(), Steer::default());
        assert_eq!(held.get::<Pad>().family, None);
        // Back again, it is listened to at once.
        let again = (Gamepad::default(), GamepadSettings::default());
        held.app.world_mut().entity_mut(pad).insert(again);
        held.frames(1);
        held.tap(PadButton::X);
        assert_eq!(held.get::<Heard>().keys, [KeyCode::Enter]);
    }

    #[test]
    fn the_player_has_the_controller_or_the_mouse_whichever_was_used_last() {
        let mut held = Held::new();
        assert_eq!(*held.get::<Plays>(), Plays::Mouse);
        held.mouse(Vec2::new(40.0, 50.0));
        held.frames(1);
        held.tap(PadButton::X);
        held.frames(3);
        assert_eq!(
            *held.get::<Plays>(),
            Plays::Pad,
            "its own key is not the player's"
        );
        held.change::<EscapeMenu>(|m| m.open = true);
        held.tap(PadButton::B);
        held.tap(PadButton::A);
        held.frames(3);
        assert_eq!(*held.get::<Plays>(), Plays::Pad, "nor its own click");
        // Nor is the system's pointer that follows the client's, heard of a few frames later.
        held.device(|d| d.point(Vec2::new(200.0, 100.0)));
        held.device(|d| d.point(Vec2::new(200.0, 140.0)));
        held.frames(3);
        held.mouse(Vec2::new(200.0, 100.5));
        held.frames(1);
        assert_eq!(*held.get::<Plays>(), Plays::Pad);
        // A table knocked is no hand on the mouse.
        held.mouse(Vec2::new(41.0, 50.0));
        held.frames(1);
        assert_eq!(*held.get::<Plays>(), Plays::Pad);
        held.mouse(Vec2::new(60.0, 50.0));
        held.frames(1);
        assert_eq!(*held.get::<Plays>(), Plays::Mouse);
        assert_eq!(held.at(), Some(Vec2::new(60.0, 50.0)));
        // A key has the pointer where the mouse left it.
        held.tap(PadButton::X);
        held.device(|d| d.point(Vec2::new(300.0, 300.0)));
        held.frames(2);
        assert_eq!(*held.get::<Plays>(), Plays::Pad);
        held.key(KeyCode::KeyH);
        held.frames(1);
        assert_eq!(*held.get::<Plays>(), Plays::Mouse);
        assert_eq!(held.at(), Some(Vec2::new(60.0, 50.0)));
    }

    #[test]
    fn a_is_the_pointers_button_for_as_long_as_it_is_held() {
        let mut held = Held::new();
        held.hold(PadButton::A, 1.0);
        held.frames(2);
        assert_eq!(asked(&held), [Ask::Here, Ask::Something]);
        assert!(held.get::<Heard>().clicks.is_empty(), "nothing is chosen");
        held.hold(PadButton::A, 0.0);
        held.frames(1);
        held.choose(Vec2::new(500.0, 300.0));
        held.hold(PadButton::A, 1.0);
        held.frames(20);
        assert_eq!(held.get::<Heard>().clicks, [ButtonState::Pressed]);
        assert_eq!(
            held.at(),
            Some(Vec2::new(500.0, 300.0)),
            "somewhere to click"
        );
        held.hold(PadButton::A, 0.0);
        held.frames(3);
        let both = [ButtonState::Pressed, ButtonState::Released];
        assert_eq!(held.get::<Heard>().clicks, both);
    }

    #[test]
    fn b_goes_back_as_a_key_does_and_never_opens_the_menu() {
        let mut held = Held::new();
        held.tap(PadButton::B);
        assert_eq!(held.get::<Heard>().keys, [KeyCode::Backspace]);
        // With something for Esc to go back from, it is that.
        held.change::<EscapeMenu>(|m| m.open = true);
        held.tap(PadButton::B);
        assert_eq!(held.get::<Heard>().keys[1], KeyCode::Escape);
    }

    #[test]
    fn x_plays_and_the_bumpers_turn_the_wheel_while_it_counts_something() {
        let mut held = Held::new();
        held.tap(PadButton::X);
        assert_eq!(held.get::<Heard>().keys, [KeyCode::Enter]);
        held.tap(PadButton::RightBumper);
        assert!(held.get::<Heard>().notches.is_empty());
        assert_eq!(asked(&held), [Ask::Here, Ask::Panel { next: true }]);
        held.change::<WheelTaken>(|w| w.0 = true);
        held.tap(PadButton::RightBumper);
        held.tap(PadButton::LeftBumper);
        assert_eq!(held.get::<Heard>().notches, [1.0, -1.0]);
    }

    #[test]
    fn the_right_stick_and_the_triggers_are_the_cameras() {
        let mut held = Held::new();
        held.right(Vec2::Y);
        held.hold(PadButton::RightTrigger, 0.4);
        held.frames(1);
        let steer = *held.get::<Steer>();
        assert!(steer.look.y > 0.9 && (steer.closer - 0.4).abs() < 1e-5);
        held.change::<Controller>(|c| c.invert = true);
        held.frames(1);
        assert!(held.get::<Steer>().look.y < -0.9, "the other way up");
        held.change::<EscapeMenu>(|m| m.open = true);
        held.frames(1);
        assert_eq!(*held.get::<Steer>(), Steer::default(), "behind the menu");
    }

    #[test]
    fn a_window_without_the_focus_takes_nothing_nor_what_is_held_as_it_comes_back() {
        let mut held = Held::new();
        let focus = |held: &mut Held, on: bool| {
            let window = held.window;
            let mut window = held.app.world_mut().get_mut::<Window>(window).unwrap();
            window.focused = on;
        };
        focus(&mut held, false);
        held.left(Vec2::X);
        held.hold(PadButton::A, 1.0);
        held.frames(5);
        assert_eq!(held.at(), None);
        focus(&mut held, true);
        held.left(Vec2::ZERO);
        held.frames(5);
        assert!(held.get::<Heard>().clicks.is_empty(), "pressed elsewhere");
        held.hold(PadButton::A, 0.0);
        held.frames(1);
        held.choose(Vec2::new(500.0, 300.0));
        held.tap(PadButton::A);
        assert_eq!(held.get::<Heard>().clicks.len(), 2);
    }

    #[test]
    fn two_controllers_that_are_one_click_once() {
        let mut held = Held::new();
        let mut other = Gamepad::default();
        other.analog_mut().set(PadButton::A.code(), 1.0);
        held.app.world_mut().spawn(other);
        held.choose(Vec2::new(500.0, 300.0));
        held.hold(PadButton::A, 1.0);
        held.frames(3);
        assert_eq!(held.get::<Heard>().clicks, [ButtonState::Pressed]);
    }

    #[test]
    fn the_stick_pressed_flies_and_the_sticks_go_and_look() {
        let mut held = Held::new();
        held.tap(PadButton::LeftStick);
        assert!(held.get::<FreeCamera>().flies());
        held.left(Vec2::Y);
        held.hold(PadButton::RightBumper, 1.0);
        held.frames(3);
        let steer = *held.get::<Steer>();
        assert!(steer.go.y > 0.9);
        assert_eq!(steer.pace, FASTER);
        assert_eq!(held.at(), Some(Vec2::new(500.0, 300.0)), "in the middle");
        assert!(held.get::<FreeCamera>().parked);
        assert_eq!(asked(&held), [], "no panel is gone to");
        // The player's hand on the mouse has the pointer back.
        held.left(Vec2::ZERO);
        held.frames(1);
        for x in [30.0, 40.0] {
            held.mouse(Vec2::new(x, 50.0));
            held.frames(1);
        }
        assert!(!held.get::<FreeCamera>().parked);
    }

    #[test]
    fn the_next_button_is_the_actions_being_given_one_and_does_nothing_else() {
        let mut held = Held::new();
        held.change::<EscapeMenu>(|m| m.open_at(Page::Controller));
        held.change::<Rebinding>(|r| r.ask(Action::Play));
        held.hold(PadButton::Y, 1.0);
        held.frames(5);
        let button = held.get::<Controller>().button(Action::Play);
        assert_eq!(button, Some(PadButton::Y));
        assert_eq!(held.get::<Rebinding>().action, None);
        assert!(held.get::<Heard>().keys.is_empty(), "it does not play yet");
        held.hold(PadButton::Y, 0.0);
        held.frames(1);
        held.tap(PadButton::Y);
        assert_eq!(held.get::<Heard>().keys, [KeyCode::Enter], "now it does");
        // One another action cannot do without is refused, and said.
        held.change::<Rebinding>(|r| r.ask(Action::Chat));
        held.tap(PadButton::A);
        let refused = held.get::<Rebinding>().refused;
        assert_eq!(refused, Some(Needed(Action::Click)));
        assert!(held.get::<Heard>().clicks.is_empty());
        // Leaving the page leaves it.
        held.change::<Rebinding>(|r| r.ask(Action::Chat));
        held.change::<EscapeMenu>(|m| m.page = Page::Settings);
        held.frames(1);
        assert_eq!(*held.get::<Rebinding>(), Rebinding::default());
    }

    #[test]
    fn the_menus_button_opens_it_and_closes_it_from_any_page() {
        let mut held = Held::new();
        held.tap(PadButton::Menu);
        assert!(held.get::<EscapeMenu>().open);
        assert!(matches!(asked(&held)[..], [Ask::First(_)]));
        held.change::<EscapeMenu>(|m| m.page = Page::Settings);
        held.tap(PadButton::Menu);
        assert!(!held.get::<EscapeMenu>().open);
    }

    #[test]
    fn what_was_chosen_on_the_page_before_is_chosen_again() {
        let mut held = Held::new();
        let (table, item) = (Vec2::new(100.0, 100.0), Vec2::new(500.0, 200.0));
        held.tap(PadButton::X);
        held.choose(table);
        held.tap(PadButton::Menu);
        assert!(matches!(asked(&held)[..], [Ask::First(_)]));
        held.choose(item);
        held.change::<EscapeMenu>(|m| m.page = Page::Settings);
        held.frames(1);
        assert!(
            matches!(asked(&held)[..], [Ask::First(_)]),
            "its first item"
        );
        held.choose(Vec2::new(500.0, 400.0));
        held.change::<EscapeMenu>(|m| m.page = Page::Menu);
        held.frames(1);
        assert_eq!(asked(&held), [Ask::Near(item, 2)], "what opened the page");
        held.tap(PadButton::Menu);
        assert_eq!(asked(&held), [Ask::Near(table, 2)], "and at the table");
        // With the mouse nothing is chosen.
        held.change::<Jump>(|j| j.let_go());
        held.key(KeyCode::Escape);
        held.change::<EscapeMenu>(|m| m.open_at(Page::Menu));
        held.frames(2);
        assert_eq!(asked(&held), []);
    }

    /// A controller over a map that can be drawn larger, seen from its usual place.
    fn over_a_map() -> Held {
        let mut held = Held::new();
        held.app
            .insert_resource(MapZoom::of(crate::map_zoom::Zooms {
                map: Rect::from_center_size(Vec2::ZERO, Vec2::new(0.9, 0.45)),
                ground: 0.02,
                ..default()
            }))
            .add_message::<DoubleClicked>();
        held.app.world_mut().spawn(OrbitCamera::default());
        held
    }

    /// How the map is wanted.
    fn map(held: &mut Held) -> crate::map_zoom::View {
        held.change::<MapZoom>(|z| z.at_once());
        held.get::<MapZoom>().now()
    }

    #[test]
    fn with_its_button_held_the_sticks_and_triggers_have_the_map_and_not_the_camera() {
        let mut held = over_a_map();
        held.hold(PadButton::RightTrigger, 1.0);
        held.frames(3);
        assert!(held.get::<Steer>().closer > 0.9, "the camera's");
        assert!(map(&mut held).is_whole());
        held.hold(PadButton::LeftBumper, 1.0);
        held.frames(20);
        assert_eq!(*held.get::<Steer>(), Steer::default());
        let larger = map(&mut held);
        assert!(larger.scale > 1.3, "{larger:?}");
        // To the right is to see more of what lies there.
        held.hold(PadButton::RightTrigger, 0.0);
        held.left(Vec2::X);
        held.frames(10);
        let moved = map(&mut held);
        assert_eq!(moved.scale, larger.scale);
        assert!(moved.shift.x < larger.shift.x && moved.shift.y == larger.shift.y);
        // Let go of, the stick is the camera's again, and no panel was gone to.
        held.hold(PadButton::LeftBumper, 0.0);
        held.frames(2);
        assert!(held.get::<Steer>().go.x > 0.9);
        assert_eq!(map(&mut held), moved);
        assert!(!asked(&held).contains(&Ask::Panel { next: false }));
        // The stick that puts the camera back shows the whole map.
        held.left(Vec2::ZERO);
        held.hold(PadButton::LeftBumper, 1.0);
        held.frames(2);
        held.tap(PadButton::RightStick);
        assert!(map(&mut held).is_whole());
    }

    #[test]
    fn only_pressed_the_maps_button_goes_to_the_panel_before() {
        let before = Ask::Panel { next: false };
        let mut held = over_a_map();
        held.hold(PadButton::LeftBumper, 1.0);
        held.frames(3);
        assert!(!asked(&held).contains(&before), "it may yet be held");
        held.hold(PadButton::LeftBumper, 0.0);
        held.frames(2);
        assert_eq!(asked(&held).iter().filter(|a| **a == before).count(), 1);
        // Held, and thought better of.
        held.change::<Jump>(|j| j.let_go());
        held.hold(PadButton::LeftBumper, 1.0);
        held.frames(40);
        held.hold(PadButton::LeftBumper, 0.0);
        held.frames(2);
        assert_eq!(asked(&held), []);
        // Over a board that does not zoom it is at once, as ever.
        held.app.insert_resource(MapZoom::default());
        held.hold(PadButton::LeftBumper, 1.0);
        held.frames(1);
        assert_eq!(asked(&held), [before]);
    }

    #[test]
    fn the_map_is_zoomed_into_the_place_chosen_and_the_camera_does_not_look_there() {
        let mut held = over_a_map();
        held.app.insert_resource(Hovering(Some("isles".into())));
        held.hold(PadButton::LeftBumper, 1.0);
        held.frames(2);
        held.choose(Vec2::new(500.0, 300.0));
        held.hold(PadButton::Y, 1.0);
        held.frames(1);
        let mut told = held
            .app
            .world_mut()
            .resource_mut::<Messages<DoubleClicked>>();
        let told: Vec<_> = told.drain().collect();
        assert_eq!(told.len(), 1);
        assert!(told[0].at == "isles" && told[0].map, "{told:?}");
        assert!(!held.get::<Heard>().keys.contains(&KeyCode::KeyF));
    }

    #[test]
    fn the_page_names_the_buttons_that_have_the_map() {
        let mut bound = Controller::default();
        let said = |bound: &Controller| always(bound, Family::Xbox).last().unwrap().clone();
        let (button, does) = said(&bound);
        assert_eq!(button, "LB, held");
        assert!(
            does.contains("the left stick moves it; LT and RT zoom it"),
            "{does}"
        );
        bound.swap = true;
        bound.bind(MAP, PadButton::View).unwrap();
        let (button, does) = said(&bound);
        assert_eq!(button, "View, held");
        assert!(does.contains("the right stick moves it"), "{does}");
    }
}
