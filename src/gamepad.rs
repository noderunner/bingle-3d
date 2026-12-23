//! A controller: an Xbox one, a Steam Controller, or whatever else the system says is a gamepad.
//!
//! **It is a device like the mouse and the keys, not another way to play.** What the sticks and
//! the buttons ask becomes what those send (the pointer moved, its button down and up, a wheel's
//! notch, a key: [`Device`]), and Bevy hands it to everything as it hands on the real ones: every
//! click, drag, hover and key the client has works from a controller as it is, a new one too.
//! What has no such event is asked for where it is done: the camera ([`Steer`]), the free camera
//! ([`FreeCamera`]), the menu.
//!
//! - **The left stick** moves the pointer, more slowly over what a click takes; pushed past the
//!   window's edge it slides the table. **The directional pad** jumps to the next thing that may
//!   be clicked that way (`jump.rs`).
//! - **The right stick** turns the camera, or over a list scrolls it.
//! - **Every other button** does what the player has given it (`bindings.rs`, the escape menu's
//!   *Controller* page), the triggers as far as they are pulled.
//! - **While the free camera flies**, the left stick flies it and the right one looks; the pointer
//!   is kept in the middle of the view, so a click takes what is looked at.
//!
//! The pointer is one: the mouse moves it on from where the stick left it. A window that has not
//! the focus takes nothing from a controller, and a button held as it comes back counts only once
//! it is pressed again. Several controllers are one: Steam may show the one in the player's hands
//! and one it makes up for the game, both pressed at once. Not in a headset, whose controllers
//! are `vr.rs`'s.
//!
//! `Reading`, `shaped`, `repeats` and `flight_words` have no Bevy systems in them.

mod bindings;
mod jump;

use bevy::ecs::system::SystemParam;
use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::{ButtonState, InputSystems};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ScrollArea};
use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};

pub use bindings::{Action, Controller, Family, Kept, Needed, PadButton};
use jump::{Ask, Jump};

use crate::action_panel::Opened;
use crate::banners::OkButton;
use crate::camera::{Floor, Framed, Glide, Lens, Room, StartView, Steer, WheelTaken};
use crate::cursor::{Feel, HandShown, Locate, Located, Under};
use crate::escape_menu::{self, EscapeMenu, Page};
use crate::free_camera::{FASTER, FreeCamera};
use crate::front::Front;
use crate::game_panel::SeatCards;
use crate::login::Screen;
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
            .add_systems(
                PreUpdate,
                (read, rebind, point, act, follow_menu)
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

    /// This controller's and another's, as one's.
    fn with(self, other: Reading) -> Reading {
        let further = |a: Vec2, b: Vec2| if b.length() > a.length() { b } else { a };
        let mut down = self.down;
        for (a, b) in down.iter_mut().zip(other.down) {
            *a = a.max(b);
        }
        Reading {
            left: further(self.left, other.left),
            right: further(self.right, other.right),
            way: further(self.way, other.way),
            down,
        }
    }
}

/// The controller as the player holds it.
#[derive(Resource, Debug, Default)]
pub struct Pad {
    now: Reading,
    was: Reading,
    /// Held since before they counted: not down until they are let go of.
    ignored: [bool; BUTTONS],
    /// Whose names its buttons go by, once there is one.
    pub family: Option<Family>,
    /// The pointer's button is down by it.
    clicking: bool,
    /// How long the directional pad has been held, in seconds.
    held: f32,
    /// Where it last left the pointer.
    left_at: Option<Vec2>,
    /// How long since a button went down, in seconds.
    quiet: f32,
}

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
        self.now.down[i] >= PRESSED && self.was.down[i] < PRESSED
    }

    fn pressed(&self, bound: &Controller, action: Action) -> bool {
        bound.button(action).is_some_and(|b| self.went_down(b))
    }
}

/// Reads the controllers.
fn read(
    time: Res<Time<Real>>,
    pads: Query<&Gamepad>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut pad: ResMut<Pad>,
) {
    let mut now = Reading::default();
    let mut family = None;
    for each in &pads {
        now = now.with(Reading::of(each));
        let of = Family::of(each.vendor_id(), each.product_id());
        // Of two, the one Steam makes up says less than the one in the player's hands.
        if family.is_none() || of == Family::Steam {
            family = Some(of);
        }
    }
    let focused = windows.single().is_ok_and(|w| w.focused);
    let pad = &mut *pad;
    for (value, ignored) in now.down.iter_mut().zip(&mut pad.ignored) {
        let down = *value >= PRESSED;
        *ignored = down && (*ignored || !focused);
        if *ignored {
            *value = 0.0;
        }
    }
    if !focused {
        now = Reading::default();
    }
    pad.was = std::mem::replace(&mut pad.now, now);
    pad.family = family;
    pad.quiet = if PadButton::ALL.into_iter().any(|b| pad.went_down(b)) {
        0.0
    } else {
        pad.quiet + time.delta_secs()
    };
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
}

impl Device<'_, '_> {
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
        let event = CursorMoved {
            window: entity,
            position: at,
            delta: before.map(|b| at - b),
        };
        self.all.write(event.clone().into());
        self.moved.write(event);
    }

    /// The pointer's button, down or up.
    fn click(&mut self, state: ButtonState) {
        let Ok((window, _)) = self.windows.single() else {
            return;
        };
        let event = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        self.all.write(event.into());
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
        self.all.write(event.into());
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
            self.all.write(event.clone().into());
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
    hand: Res<'w, HandShown>,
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

/// Window heights the pointer goes in a second with the stick all the way, and how much of that
/// over something a click takes.
const POINTER_SPEED: f32 = 1.15;
const STICKY: f32 = 0.45;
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

/// The sticks, the directional pad and the triggers: the pointer, the lists and the camera.
fn point(
    time: Res<Time<Real>>,
    mut pad: ResMut<Pad>,
    bound: Res<Controller>,
    around: Around,
    mut device: Device,
    (mut free, mut steer): (Option<ResMut<FreeCamera>>, ResMut<Steer>),
    (mut jump, mut located): (ResMut<Jump>, ResMut<Located>),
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
    if let Some(free) = free.as_mut()
        && free.parked
        && device.at() != pad.left_at
    {
        free.parked = false;
    }

    if flies {
        next.go = going;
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
            device.point(around.middle(window));
            pad.left_at = device.at();
            jump.let_go();
            if !free.parked {
                free.parked = true;
            }
        }
    } else if going != Vec2::ZERO {
        let from = device.at().unwrap_or(window / 2.0);
        let over = around.hand.feel != Feel::Open;
        let speed = POINTER_SPEED * bound.pointer.times() * if over { STICKY } else { 1.0 };
        // Gently near the middle, for small steps.
        let step = Vec2::new(going.x, -going.y) * going.length() * speed * window.y * dt;
        let to = from + step;
        device.point(to);
        jump.let_go();
        // Pushed past the window's edge, the table goes on under the pointer.
        let edge = window - Vec2::ONE;
        if at_table {
            if to.x <= 0.0 || to.x >= edge.x {
                next.go.x = going.x;
            }
            if to.y <= 0.0 || to.y >= edge.y {
                next.go.y = going.y;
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
    if at_table {
        next.closer = pad.value(&bound, Action::Closer) - pad.value(&bound, Action::Further);
    }
    steer.set_if_neq(next);

    let way = pad.now.way;
    let before = if way == pad.was.way { pad.held } else { 0.0 };
    let first = way != Vec2::ZERO && way != pad.was.way;
    pad.held = if way == Vec2::ZERO { 0.0 } else { before + dt };
    if first || (way != Vec2::ZERO && repeats(before, pad.held)) {
        jump.ask = Some(Ask::Toward(way));
        located.asked = true;
        if let Some(free) = free.as_mut().filter(|f| f.parked) {
            free.parked = false;
        }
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
    lens: Option<Res<'w, Lens>>,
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
    let clicks = pad.value(&bound, Action::Click) >= PRESSED;
    if clicks != pad.clicking {
        pad.clicking = clicks;
        if clicks && device.at().is_none() {
            device.point(window / 2.0);
        }
        device.click(if clicks {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        });
    }
    let shown = doing.front.as_ref().is_some_and(|f| f.shown);
    let table = !doing.menu_open() && !shown;
    let flies = doing.free.as_ref().is_some_and(|f| f.flies());
    for action in Action::ALL {
        if !pad.pressed(&bound, action) {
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
            Action::LookAt if table && !doing.typing() => {
                if doing.hovering.as_ref().is_some_and(|h| h.0.is_some()) {
                    device.shortcut(KeyCode::KeyF);
                    // The place comes to the middle of the view, and the pointer with it.
                    let lens = framing.lens.as_ref().map_or(Vec2::ZERO, |l| l.0);
                    device.point(window / 2.0 + Vec2::new(lens.x, -lens.y));
                }
            }
            Action::LookAt => {}
            Action::Previous | Action::Next if table && flies => {}
            Action::Previous | Action::Next => {
                let next = action == Action::Next;
                if table && doing.wheel.as_ref().is_some_and(|w| w.0) {
                    device.wheel(MouseScrollUnit::Line, if next { 1.0 } else { -1.0 });
                } else {
                    jump.ask = Some(Ask::Panel { next });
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

/// How long after a button went down the menu may change for it, in seconds.
const ITS_DOING: f32 = 1.0;

/// As the menu opens, closes or turns to another page by the controller, the pointer goes along:
/// to the first item of a page opened, once it is drawn, and back to where it was on the page
/// gone back to, and over the table once the menu is closed.
fn follow_menu(
    menu: Option<Res<EscapeMenu>>,
    pad: Res<Pad>,
    mut jump: ResMut<Jump>,
    mut device: Device,
    mut shown: Local<Option<Page>>,
    mut left: Local<Vec<(Option<Page>, Vec2)>>,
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
    if back.is_none()
        && let Some(at) = device.at()
    {
        left.push((before, at));
    }
    if now.is_none() {
        left.clear();
    }
    // The mouse has the pointer where the player has it.
    if pad.family.is_none() || pad.quiet > ITS_DOING {
        return;
    }
    match back {
        Some(at) => device.point(at),
        None if now.is_some() => jump.ask = Some(Ask::First(2)),
        None => {}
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
    PointerSpeed,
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
        Change::PointerSpeed => bound.pointer = bound.pointer.next(),
        Change::CameraSpeed => bound.camera = bound.camera.next(),
        Change::Invert => bound.invert = !bound.invert,
        Change::Swap => bound.swap = !bound.swap,
        Change::Reset => *bound = Controller::default(),
    }
    net.send(Request::RememberController(bound.kept()));
}

/// What the sticks and the directional pad do, which no button can be given: for the page.
pub fn always(bound: &Controller) -> [(&'static str, &'static str); 4] {
    let (go, look) = if bound.swap {
        ("Right stick", "Left stick")
    } else {
        ("Left stick", "Right stick")
    };
    [
        (
            go,
            "Move the pointer; past the window's edge, slide the table",
        ),
        (look, "Turn the camera; over a list, scroll it"),
        ("D-pad", "Jump to the next thing you can choose"),
        ("Free camera", "One stick moves you, the other looks about"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;
    use bevy::input::gamepad::GamepadAxis;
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

    fn hear(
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
                .init_resource::<Located>()
                .init_resource::<Under>()
                .init_resource::<HandShown>()
                .init_resource::<Lens>()
                .init_resource::<Steer>()
                .init_resource::<FreeCamera>()
                .init_resource::<WheelTaken>()
                .init_resource::<EscapeMenu>()
                .init_resource::<Heard>()
                .add_systems(
                    PreUpdate,
                    (read, rebind, point, act, follow_menu)
                        .chain()
                        .after(InputSystems),
                )
                .add_systems(Update, hear);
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
            let pad = app.world_mut().spawn(Gamepad::default()).id();
            let mut held = Held { app, pad, window };
            held.frames(2);
            held
        }

        fn frames(&mut self, n: usize) {
            for _ in 0..n {
                self.app.update();
            }
        }

        fn gamepad(&mut self) -> Mut<'_, Gamepad> {
            self.app.world_mut().get_mut::<Gamepad>(self.pad).unwrap()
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
    fn the_left_stick_moves_the_pointer_and_past_the_edge_the_table() {
        let mut held = Held::new();
        held.left(Vec2::X);
        held.frames(10);
        let at = held.at().unwrap();
        assert!(at.x > 520.0 && (at.y - 300.0).abs() < 0.01, "{at}");
        assert_eq!(held.get::<Steer>().go, Vec2::ZERO);
        held.frames(120);
        assert_eq!(held.at().unwrap().x, 999.0, "never out of the window");
        assert!(held.get::<Steer>().go.x > 0.9, "the table goes on");
        held.left(Vec2::ZERO);
        held.frames(1);
        assert_eq!(*held.get::<Steer>(), Steer::default());
    }

    #[test]
    fn it_goes_slower_over_what_a_click_takes() {
        let went = |feel: Feel| {
            let mut held = Held::new();
            held.change::<HandShown>(|h| h.feel = feel);
            held.left(Vec2::X);
            held.frames(10);
            held.at().unwrap().x - 500.0
        };
        assert!(went(Feel::Point) < went(Feel::Open) * 0.6);
    }

    #[test]
    fn a_is_the_pointers_button_for_as_long_as_it_is_held() {
        let mut held = Held::new();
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
        assert_eq!(held.get::<Jump>().ask, Some(Ask::Panel { next: true }));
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
        held.tap(PadButton::A);
        assert_eq!(held.get::<Heard>().clicks.len(), 2);
    }

    #[test]
    fn two_controllers_that_are_one_click_once() {
        let mut held = Held::new();
        let mut other = Gamepad::default();
        other.analog_mut().set(PadButton::A.code(), 1.0);
        held.app.world_mut().spawn(other);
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
        assert_eq!(held.get::<Jump>().ask, None, "no panel is gone to");
        // The player's hand on the mouse has the pointer back.
        let window = held.window;
        let mut window = held.app.world_mut().get_mut::<Window>(window).unwrap();
        window.set_cursor_position(Some(Vec2::new(40.0, 50.0)));
        held.left(Vec2::ZERO);
        held.frames(1);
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
        assert!(matches!(held.get::<Jump>().ask, Some(Ask::First(_))));
        held.change::<EscapeMenu>(|m| m.page = Page::Settings);
        held.tap(PadButton::Menu);
        assert!(!held.get::<EscapeMenu>().open);
    }

    #[test]
    fn the_pointer_goes_back_to_where_it_was_on_the_page_before() {
        let mut held = Held::new();
        let point = |held: &mut Held, at: Vec2| {
            let window = held.window;
            let mut window = held.app.world_mut().get_mut::<Window>(window).unwrap();
            window.set_cursor_position(Some(at));
        };
        let (table, item) = (Vec2::new(100.0, 100.0), Vec2::new(500.0, 200.0));
        point(&mut held, table);
        held.tap(PadButton::Menu);
        point(&mut held, item);
        held.tap(PadButton::A);
        held.change::<Jump>(|j| j.ask = None);
        held.change::<EscapeMenu>(|m| m.page = Page::Settings);
        held.frames(1);
        let ask = held.get::<Jump>().ask;
        assert!(matches!(ask, Some(Ask::First(_))), "its first item");
        point(&mut held, Vec2::new(500.0, 400.0));
        held.tap(PadButton::B);
        held.change::<EscapeMenu>(|m| m.page = Page::Menu);
        held.frames(1);
        assert_eq!(held.at(), Some(item), "what opened the page");
        held.tap(PadButton::Menu);
        assert_eq!(held.at(), Some(table), "the table");
        // With the mouse the pointer is where the player puts it.
        held.frames(80);
        held.change::<Jump>(|j| j.ask = None);
        held.change::<EscapeMenu>(|m| m.open_at(Page::Menu));
        held.frames(2);
        assert_eq!(held.at(), Some(table));
        assert_eq!(held.get::<Jump>().ask, None);
    }
}
