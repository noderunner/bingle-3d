//! A camera that orbits a point on the table: drag with the right mouse button (or use the arrow
//! keys) to go round, and the wheel to come closer. Drag with the middle button, or the right
//! with Shift held (or use W, A, S, D), to slide the point it looks at across the table.
//!
//! The left button is left free for the gestures that pick pieces and positions (`play.rs`).
//! Over a panel the wheel is the panel's, to scroll it, not the camera's.
//!
//! Where panels cover more of one side of the window than of the other (`Room`: a status board
//! at the right, and the game's panel standing aside at the left), or its bottom (`Floor`: the
//! action panel and its plaque, while the game's panel stands aside), the board is drawn in the
//! middle of the room they leave by shifting the camera's lens (`Lens`, a `SubCameraView`), not
//! by turning or moving the camera: the board is seen as from straight in front of it, and the
//! camera still turns about its middle. Bevy finds what a camera sees from its projection
//! alone, so the frustum is found again from the shifted one (`fit_frustum`).
//!
//! The camera may also be carried somewhere by itself (`Glide`: to what another seat played,
//! `follow.rs`), easing there; anything the player does with it stops that where it is.
//!
//! What a controller's sticks and triggers do with the camera comes as [`Steer`] (`gamepad.rs`
//! writes it): this camera's, or the free camera's while the player flies it (`free_camera.rs`),
//! when nothing the player does here moves this one.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::camera::SubCameraView;
use bevy::camera::primitives::Frustum;
use bevy::camera::visibility::VisibilitySystems;
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::HoverMap;
use bevy::picking::mesh_picking::MeshPickingCamera;
use bevy::prelude::*;
use bevy::shape::ViewFrustum;
use bevy::window::PrimaryWindow;

use crate::board::BoardBuilt;
use crate::free_camera::FreeCamera;
use crate::map_zoom::MapZoom;

pub struct OrbitCameraPlugin;

impl Plugin for OrbitCameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Reach>()
            .init_resource::<Room>()
            .init_resource::<Floor>()
            .init_resource::<Closest>()
            .init_resource::<WheelTaken>()
            .init_resource::<StartView>()
            .init_resource::<Lens>()
            .init_resource::<Framed>()
            .init_resource::<Glide>()
            .init_resource::<Steer>()
            .add_systems(Startup, spawn_camera)
            .add_systems(
                Update,
                (
                    frame_board,
                    orbit_input,
                    glide,
                    keep_within_reach,
                    apply_orbit,
                    shift_lens,
                )
                    .chain()
                    .in_set(Orbited),
            )
            .add_systems(
                PostUpdate,
                fit_frustum
                    .after(VisibilitySystems::UpdateFrusta)
                    .before(VisibilitySystems::CheckVisibility),
            );
    }
}

/// Where the orbit camera is put each frame; the free camera takes its place after
/// (`free_camera.rs`).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Orbited;

/// What the player asks of the camera this frame other than by the mouse and the keys: a
/// controller's sticks and triggers, each from -1 to 1 (`gamepad.rs`). Whichever camera the
/// player has reads it: round the table and across it, or the free camera's way.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Steer {
    /// To look: right, and up.
    pub look: Vec2,
    /// To go: right, and ahead.
    pub go: Vec2,
    /// Closer; the free camera's way up.
    pub closer: f32,
    /// How many times faster than usual the free camera goes.
    pub pace: f32,
}

/// The keys that move the camera: round the table, across it, and the free camera's up and
/// down. Pressing one does nothing else (moves waiting to be shown keep their pace:
/// `net::show_the_rest`).
pub const KEYS: [KeyCode; 13] = [
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::KeyQ,
    KeyCode::KeyE,
    KeyCode::KeyG,
];

/// How far from what it looks at the camera may go, in metres: the environment's
/// (`environment.rs`), since a place may have boughs or a roof above the table.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Reach(pub f32);

impl Default for Reach {
    fn default() -> Self {
        Reach(OrbitCamera::MAX_RADIUS)
    }
}

/// How near what it looks at the camera may come, in metres: as near as a player at a table
/// comes, unless what is looked at is a few models and nothing else (`model_view.rs`).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Closest(pub f32);

impl Default for Closest {
    fn default() -> Self {
        Closest(OrbitCamera::MIN_RADIUS)
    }
}

/// Where the camera is put at start and for each new board, when the command line says
/// (`--view`): for pictures taken by a script.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct StartView(pub Option<OrbitCamera>);

impl StartView {
    /// `YAW,PITCH,RADIUS`: degrees round the table (0 is the player's side), degrees above it,
    /// and metres from what it looks at: the table's middle, or with `,X,Z` after those, the
    /// place on the table that many metres to the right of its middle and towards the player,
    /// and with `,H` after those, that many metres over the table.
    pub fn parse(text: &str) -> Result<OrbitCamera, String> {
        let (yaw, pitch, radius, focus) = Self::numbers(text)?;
        let mut orbit = OrbitCamera {
            focus,
            radius,
            yaw: 0.0,
            pitch: 0.0,
        };
        orbit.orbit(
            yaw.to_radians(),
            pitch.to_radians(),
            1.0,
            OrbitCamera::MAX_RADIUS,
        );
        Ok(orbit)
    }

    /// What `parse` reads, as it is written: the two angles in degrees, the distance, and the
    /// place looked at. For a view that measures them its own way (`model_view.rs`).
    pub fn numbers(text: &str) -> Result<(f32, f32, f32, Vec3), String> {
        let wrong = || format!("{text:?} is not YAW,PITCH,RADIUS, nor those with ,X,Z or ,X,Z,H");
        let numbers: Vec<f32> = text
            .split(',')
            .map(|n| n.trim().parse::<f32>())
            .collect::<Result<_, _>>()
            .map_err(|_| wrong())?;
        if numbers.iter().any(|n| !n.is_finite()) {
            return Err(wrong());
        }
        match numbers[..] {
            [yaw, pitch, radius] => Ok((yaw, pitch, radius, Vec3::ZERO)),
            [yaw, pitch, radius, x, z] => Ok((yaw, pitch, radius, Vec3::new(x, 0.0, z))),
            [yaw, pitch, radius, x, z, h] => Ok((yaw, pitch, radius, Vec3::new(x, h, z))),
            _ => Err(wrong()),
        }
    }
}

/// Where the camera is, as a point it looks at and a position on a sphere round that point.
/// Distances are in metres, angles in radians.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
    pub focus: Vec3,
    pub radius: f32,
    /// Round the vertical axis; 0 looks from +Z towards the focus.
    pub yaw: f32,
    /// Above the table: 0 is level with it, π/2 straight down.
    pub pitch: f32,
}

impl OrbitCamera {
    pub const MIN_RADIUS: f32 = 0.2;
    pub const MAX_RADIUS: f32 = 3.0;
    pub const MIN_PITCH: f32 = 0.08;
    /// Just short of straight down, where yaw would stop meaning anything.
    pub const MAX_PITCH: f32 = FRAC_PI_2 - 0.05;

    /// Far enough back to see a board of this size (width and depth, in metres, centred on the
    /// focus) with some table round it, from the default angle.
    pub fn radius_to_frame(size: Vec2) -> f32 {
        (size.max_element() * 1.45).clamp(Self::NEAREST_FRAMED, Self::MAX_RADIUS)
    }

    /// The nearest a camera is put to frame a board, however small.
    const NEAREST_FRAMED: f32 = 0.42;

    /// Where a camera frames a board: from the player's side, far enough back to see it with
    /// some table round it (`radius_to_frame`), and where panels cover the window's sides
    /// (`Room`), as far back as the board itself fills the room between them, but for its near
    /// corners: they are a little outside it ([`CORNERS_IN`](Self::CORNERS_IN)), and all the
    /// rest is the larger for it. In a window of this size (logical pixels), through the
    /// camera's field of view.
    pub fn framing(
        board: &BoardBuilt,
        (room, floor): (Room, Floor),
        window: Option<Vec2>,
    ) -> OrbitCamera {
        let mut orbit = OrbitCamera {
            radius: Self::radius_to_frame(board.size),
            focus: Vec3::new(board.middle.x, 0.0, board.middle.y),
            ..default()
        };
        let Some(window) = window else {
            return orbit;
        };
        let own = Rect::from_center_size(board.middle, board.size);
        let all = board.extent.map_or(own, |e| e.union(own));
        let near = all.max.y - board.middle.y;
        let far = board.middle.y - all.min.y;
        let fov = PerspectiveProjection::default().fov;
        // How far back it is to be, looking so far beyond the board's middle.
        let radius = |beyond: f32| {
            let mut radius = orbit.radius;
            if let Some(half) = room.half(window.x) {
                let [across, down] = [board.size.x / 2.0, board.size.y / 2.0];
                let whole = (across, down * Self::CORNERS_IN + beyond);
                let fit = Self::radius_to_fit(whole, orbit.pitch, fov, window.y, half);
                radius = fit.clamp(Self::NEAREST_FRAMED, Self::MAX_RADIUS);
            }
            if let Some(half) = floor.half(window.y) {
                let reach = (near + beyond, far - beyond);
                let fit = Self::radius_to_fit_depth(reach, orbit.pitch, fov, window.y, half);
                radius = radius.max(fit).min(Self::MAX_RADIUS);
            }
            radius
        };
        let Some((at, reach)) = board.over else {
            orbit.radius = radius(0.0);
            return orbit;
        };
        // What hangs over the board is drawn above it: looking a little beyond the board's middle has both
        // in the window from nearer by, so just so far that it is as near as it may be.
        let whole = (window / 2.0 - ROOM_MARGIN).max(window / 8.0);
        let halves = Vec2::new(
            room.half(window.x).unwrap_or(whole.x),
            floor.half(window.y).unwrap_or(whole.y),
        );
        let shown = |beyond: f32| {
            let at = at - orbit.focus + Vec3::Z * beyond;
            Self::radius_to_show((at, reach), orbit.pitch, fov, window.y, halves)
        };
        let both = |beyond: f32| radius(beyond).max(shown(beyond));
        let (mut least, mut most) = (0.0, board.size.y / 2.0);
        // Either way from there it is further back, the more the farther.
        for _ in 0..24 {
            let third = (most - least) / 3.0;
            if both(least + third) > both(most - third) {
                least += third;
            } else {
                most -= third;
            }
        }
        let beyond = if shown(0.0) > radius(0.0) { least } else { 0.0 };
        OrbitCamera {
            focus: orbit.focus - Vec3::Z * beyond,
            radius: both(beyond).min(Self::MAX_RADIUS),
            ..orbit
        }
    }

    /// How far back a camera at this pitch, looking from the player's side at a point on the table, must be
    /// for something that hangs over the table (`at` from that point, and how far it reaches round there, in
    /// metres) to be drawn within `halves` pixels of the window's middle, across and up, in a window `height`
    /// pixels high seen through this vertical field of view.
    pub fn radius_to_show(
        (at, reach): (Vec3, f32),
        pitch: f32,
        fov: f32,
        height: f32,
        halves: Vec2,
    ) -> f32 {
        // It is as much nearer than the point looked at as it lies along the line of sight towards the
        // camera, and as much over that line as it lies along the camera's own up.
        let k = (height / 2.0) / (fov / 2.0).tan() / halves.max(Vec2::ONE);
        let (sin, cos) = pitch.sin_cos();
        let nearer = at.y * sin + at.z * cos;
        let up = at.y * cos - at.z * sin;
        nearer + ((at.x.abs() + reach) * k.x).max((up.abs() + reach) * k.y)
    }

    /// How far towards its near edge a board framed between panels still fits the room between
    /// them, as a share of the way there from its middle: nearer than that its sides run out of
    /// the room, so its near corners are cut off a little.
    pub const CORNERS_IN: f32 = 0.6;

    /// How far back a camera at this pitch, looking from the player's side at a point on the
    /// table, must be for the near edge of a box round it (`near` towards the player, in
    /// metres) to be drawn within `half` pixels below the window's middle, and its far edge
    /// (`far` away) as far above, in a window `height` pixels high seen through this vertical
    /// field of view.
    pub fn radius_to_fit_depth(
        (near, far): (f32, f32),
        pitch: f32,
        fov: f32,
        height: f32,
        half: f32,
    ) -> f32 {
        // A point `d` towards the player is d·sin(pitch) below the line of sight, at a depth of
        // the radius less d·cos(pitch); one away from the player is above it, further off.
        let k = (height / 2.0) / ((fov / 2.0).tan() * half.max(1.0));
        let (sin, cos) = pitch.sin_cos();
        let near = near.max(0.0);
        let far = far.max(0.0);
        (near * cos + near * sin * k).max(far * sin * k - far * cos)
    }

    /// How far back a camera at this pitch, looking from the player's side at a point on the
    /// table, must be for the near corners of a box round it (`across` either way, `near`
    /// towards the player, in metres), the widest of it as seen, to lie within `half` pixels
    /// of the window's middle, in a window `height` pixels high seen through this vertical
    /// field of view.
    pub fn radius_to_fit(
        (across, near): (f32, f32),
        pitch: f32,
        fov: f32,
        height: f32,
        half: f32,
    ) -> f32 {
        // A near corner is `across` to the side, at a depth of the radius less `near`'s share
        // along the line of sight; across / (depth × tan(fov / 2)) is its share of half the
        // window's height.
        let slope = (fov / 2.0).tan();
        near * pitch.cos() + across * (height / 2.0) / (slope * half.max(1.0))
    }

    /// How far from the table's middle the camera may look: a little past the biggest board.
    pub const MAX_PAN: f32 = 0.6;

    /// Slides the point looked at across the table, by these shares of the distance to it: to
    /// the camera's right, and away from it. Seen from any angle, a drag moves the table under
    /// the pointer the same way.
    pub fn pan(&mut self, right: f32, away: f32) {
        let focus = self.focus + self.along(right, away);
        self.focus = focus.clamp_length_max(Self::MAX_PAN);
    }

    /// The way over the table that so much to the right and away is, as it is seen from here, in distances
    /// of the camera from what it looks at.
    pub fn along(&self, right: f32, away: f32) -> Vec3 {
        let right_dir = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let away_dir = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        (right_dir * right + away_dir * away) * self.radius
    }

    /// Turns by the given angles and moves in or out by a factor, keeping within limits: no
    /// further back than `reach`.
    pub fn orbit(&mut self, d_yaw: f32, d_pitch: f32, zoom_factor: f32, reach: f32) {
        self.orbit_within(d_yaw, d_pitch, zoom_factor, Self::MIN_RADIUS, reach);
    }

    /// As `orbit`, no nearer than `closest`.
    pub fn orbit_within(
        &mut self,
        d_yaw: f32,
        d_pitch: f32,
        zoom_factor: f32,
        closest: f32,
        reach: f32,
    ) {
        self.yaw = (self.yaw + d_yaw).rem_euclid(TAU);
        self.pitch = (self.pitch + d_pitch).clamp(Self::MIN_PITCH, Self::MAX_PITCH);
        let furthest = reach.clamp(closest, Self::MAX_RADIUS);
        self.radius = (self.radius * zoom_factor).clamp(closest, furthest);
    }

    /// The camera's transform: on the sphere, looking at the focus, with +Y up.
    pub fn transform(&self) -> Transform {
        let offset = Vec3::new(
            self.radius * self.pitch.cos() * self.yaw.sin(),
            self.radius * self.pitch.sin(),
            self.radius * self.pitch.cos() * self.yaw.cos(),
        );
        Transform::from_translation(self.focus + offset).looking_at(self.focus, Vec3::Y)
    }
}

impl Default for OrbitCamera {
    /// Seated at the table, looking down at a board in front.
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            radius: 0.75,
            yaw: 0.0,
            pitch: 0.85,
        }
    }
}

fn spawn_camera(mut commands: Commands, start: Res<StartView>) {
    let orbit = start.0.unwrap_or_default();
    commands.spawn((
        Camera3d::default(),
        // Bevy's default near plane (10 cm) would cut into the board when zoomed in close.
        Projection::from(PerspectiveProjection {
            near: 0.01,
            ..default()
        }),
        orbit.transform(),
        orbit,
        // The board's cells and pieces are picked through it.
        MeshPickingCamera,
    ));
}

/// Radians turned per pixel dragged.
const DRAG_SPEED: f32 = 0.005;
/// The share of the distance to the focus slid per pixel dragged, and per second with a key held.
const PAN_DRAG_SPEED: f32 = 0.0016;
const PAN_KEY_SPEED: f32 = 0.8;
/// Radians turned per second with an arrow key held.
const KEY_SPEED: f32 = 1.5;
/// How much one wheel notch brings the camera in.
const ZOOM_PER_LINE: f32 = 0.9;
/// Radians turned, wheel notches brought in and the share of the distance to the focus slid per
/// second with a stick or a trigger all the way.
const STICK_SPEED: f32 = 2.2;
pub(crate) const TRIGGER_LINES: f32 = 9.0;
pub(crate) const PAN_STICK_SPEED: f32 = 0.8;

/// The wheel is the move's while it changes something there (how many of a stack are carried,
/// a flat stone or a standing one): the camera does not zoom with it then (`play.rs`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WheelTaken(pub bool);

/// What the panels standing over the table cover at the window's left and right, in logical
/// pixels: a board is framed in the room between them. None by default, and the whole window
/// frames it as it always has; only a status board says otherwise (`status_board.rs`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Room {
    pub left: f32,
    pub right: f32,
}

impl Room {
    /// How far the board's near corners may reach from the room's middle, in a window this
    /// wide: half the room less a margin, the same on both sides. None where nothing covers
    /// the window's sides.
    pub fn half(&self, width: f32) -> Option<f32> {
        let covered = self.left + self.right;
        (covered > 0.0).then(|| ((width - covered) / 2.0 - ROOM_MARGIN).max(width / 8.0))
    }

    /// How far the room's middle is from the window's, rightwards: where the board is drawn
    /// (`Lens`).
    pub fn shift(&self) -> f32 {
        (self.left - self.right) / 2.0
    }
}

/// What the panels along the window's bottom cover, in logical pixels: the board is framed
/// above it, in the middle of the room left. None by default; only the action panel says
/// otherwise, while the game's panel stands aside (`action_panel::floor`), and it changes with
/// the window, never with the turn.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Floor(pub f32);

impl Floor {
    /// How far the board's near edge may reach below the middle of the room over the floor
    /// (its far edge as far above), in a window this tall: half the room less a margin. None
    /// where nothing covers the bottom.
    pub fn half(&self, height: f32) -> Option<f32> {
        (self.0 > 0.0).then(|| ((height - self.0) / 2.0 - ROOM_MARGIN).max(height / 8.0))
    }

    /// How far the room's middle is above the window's: where the board is drawn (`Lens`).
    pub fn shift(&self) -> f32 {
        self.0 / 2.0
    }
}

/// How far the board is drawn from the window's middle now, in logical pixels, rightwards and
/// upwards: it follows the room's middle (`Room::shift`, `Floor::shift`), easing there as the
/// room changes.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Lens(pub Vec2);

/// How fast the lens follows the room (`bar::approach`'s rate).
const LENS_RATE: f32 = 10.0;

/// The part of the camera's picture a window `size` large shows to have what the camera looks
/// at drawn `shift` logical pixels right of and above the window's middle (left or below where
/// less than nothing): the window's size of it, moved against the shift, past the picture's
/// edge. Bevy spreads the field of view over the whole picture, so the picture is the window's
/// size, and the board is drawn as large as without a shift. None for no shift.
pub fn sub_view(shift: Vec2, size: Vec2) -> Option<SubCameraView> {
    let shift = shift.round();
    if shift == Vec2::ZERO || size.x < 1.0 || size.y < 1.0 {
        return None;
    }
    let size = UVec2::new(size.x.round() as u32, size.y.round() as u32);
    Some(SubCameraView {
        full_size: size,
        // From the picture's top left, y down: further left to draw it right, lower to draw
        // it higher.
        offset: Vec2::new(-shift.x, shift.y),
        size,
    })
}

/// Shifts the camera's lens so the board is drawn in the middle of the room the panels leave.
fn shift_lens(
    time: Res<Time>,
    (room, floor): (Res<Room>, Res<Floor>),
    mut lens: ResMut<Lens>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<&mut Camera, With<OrbitCamera>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let want = Vec2::new(room.shift(), floor.shift());
    let next = if lens.0.distance(want) < 0.5 {
        want
    } else {
        let ease = |now: f32, to: f32| {
            crate::action_panel::bar::approach(now, to, LENS_RATE, time.delta_secs())
        };
        Vec2::new(ease(lens.0.x, want.x), ease(lens.0.y, want.y))
    };
    lens.set_if_neq(Lens(next));
    let view = sub_view(lens.0, window.size());
    for mut camera in &mut cameras {
        if camera.sub_camera_view != view {
            camera.sub_camera_view = view;
        }
    }
}

/// Finds again what a camera with a shifted lens sees, from its shifted projection: Bevy finds
/// it from the projection alone, which would leave out what the shift brings in.
fn fit_frustum(mut cameras: Query<(&Camera, &GlobalTransform, &Projection, &mut Frustum)>) {
    for (camera, transform, projection, mut frustum) in &mut cameras {
        if camera.sub_camera_view.is_none() {
            continue;
        }
        let clip_from_world = camera.clip_from_view() * transform.affine().inverse();
        let fitted = Frustum(ViewFrustum::from_clip_from_world_custom_far(
            &clip_from_world,
            &transform.translation(),
            &transform.back(),
            projection.far(),
        ));
        *frustum = fitted;
    }
}

/// Between a board's near corners and a panel beside it, in logical pixels.
const ROOM_MARGIN: f32 = 18.0;

/// Pixel-precise scrolling (touchpads) counts this many pixels as one notch.
pub(crate) const PIXELS_PER_LINE: f32 = 40.0;

#[expect(
    clippy::too_many_arguments,
    reason = "a system takes each input it reads as a parameter"
)]
fn orbit_input(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    pointer: PointerOverUi,
    focus: Option<Res<InputFocus>>,
    menu: Option<Res<crate::escape_menu::EscapeMenu>>,
    (reach, closest): (Res<Reach>, Option<Res<Closest>>),
    (taken, map): (Option<Res<WheelTaken>>, Option<Res<MapZoom>>),
    mut cameras: Query<&mut OrbitCamera>,
    glide: Option<ResMut<Glide>>,
    (steer, free): (Option<Res<Steer>>, Option<Res<FreeCamera>>),
) {
    // The escape menu covers the table: the table stays as it is behind it. While the player
    // flies the free camera, all this is that one's.
    if !crate::escape_menu::closed(menu.as_deref()) || free.is_some_and(|f| f.flies()) {
        return;
    }
    let mut turn = Vec2::ZERO;
    let mut slide = Vec2::ZERO;
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // The wheel and the middle button are a map's while Ctrl is held (`map_zoom.rs`).
    let zooms_map = map.is_some_and(|m| m.has_mouse());
    let panning = (buttons.pressed(MouseButton::Middle) && !zooms_map)
        || (buttons.pressed(MouseButton::Right) && shift);
    if panning {
        // As if the table were held and dragged: it follows the pointer.
        slide += Vec2::new(-motion.delta.x, motion.delta.y) * PAN_DRAG_SPEED;
    } else if buttons.pressed(MouseButton::Right) {
        // Dragging right moves the camera left round the table, as if pulling the table.
        turn -= motion.delta * DRAG_SPEED;
    }
    // The keys are a text field's while one has the keyboard.
    let typing = focus.is_some_and(|f| f.get().is_some());
    let key = |k: KeyCode| if keys.pressed(k) && !typing { 1.0 } else { 0.0 };
    turn += Vec2::new(
        key(KeyCode::ArrowRight) - key(KeyCode::ArrowLeft),
        key(KeyCode::ArrowUp) - key(KeyCode::ArrowDown),
    ) * KEY_SPEED
        * time.delta_secs();
    slide += Vec2::new(
        key(KeyCode::KeyD) - key(KeyCode::KeyA),
        key(KeyCode::KeyW) - key(KeyCode::KeyS),
    ) * PAN_KEY_SPEED
        * time.delta_secs();

    let lines = match scroll.unit {
        _ if zooms_map || pointer.is_over_ui() || taken.is_some_and(|t| t.0) => 0.0,
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_LINE,
    };
    let steer = steer.as_deref().copied().unwrap_or_default();
    // To look right is to go round the table to the left, as if the table were turned.
    turn += Vec2::new(-steer.look.x, steer.look.y) * STICK_SPEED * time.delta_secs();
    slide += steer.go * PAN_STICK_SPEED * time.delta_secs();
    let lines = lines + steer.closer * TRIGGER_LINES * time.delta_secs();
    let zoom = ZOOM_PER_LINE.powf(lines);

    if turn == Vec2::ZERO && slide == Vec2::ZERO && lines == 0.0 {
        return;
    }
    // The player's own hand on the camera: it stops going anywhere by itself.
    if let Some(mut glide) = glide {
        glide.stop();
    }
    for mut orbit in &mut cameras {
        let closest = closest.as_deref().copied().unwrap_or_default().0;
        orbit.orbit_within(turn.x, -turn.y, zoom, closest, reach.0);
        if slide != Vec2::ZERO {
            orbit.pan(slide.x, slide.y);
        }
    }
}

/// The board last put on the table, and where a camera framing it was last put (`framing`):
/// none once the player has moved it, when it is theirs. What goes back to the board as it is
/// framed (`Glide::home`) reads the board here, and puts the camera there again.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Framed {
    pub board: Option<BoardBuilt>,
    pub at: Option<OrbitCamera>,
}

impl Framed {
    /// Where a camera frames the board now, in the room the panels leave: none without a
    /// board, and `--view`'s place where it says.
    pub fn framing(
        &self,
        start: &StartView,
        room: (Room, Floor),
        window: Option<Vec2>,
    ) -> Option<OrbitCamera> {
        let board = self.board.as_ref()?;
        Some(
            start
                .0
                .unwrap_or_else(|| OrbitCamera::framing(board, room, window)),
        )
    }
}

/// A new board on the table: every camera comes to where it sees it whole, looking from the
/// player's side, in the room the panels leave (`Room`). While a camera is still where it was
/// put, it follows that room as it changes (a status board drawn, the window resized); once the
/// player has moved it, it is theirs.
pub(crate) fn frame_board(
    mut built: MessageReader<BoardBuilt>,
    start: Res<StartView>,
    (room, floor): (Option<Res<Room>>, Option<Res<Floor>>),
    windows: Query<&Window, With<PrimaryWindow>>,
    (mut framed, glide): (ResMut<Framed>, Option<ResMut<Glide>>),
    mut cameras: Query<&mut OrbitCamera>,
) {
    let room = (
        room.as_deref().copied().unwrap_or_default(),
        floor.as_deref().copied().unwrap_or_default(),
    );
    let window = windows.single().ok().map(Window::size);
    if let Some(board) = built.read().last() {
        framed.board = Some(*board);
        let Some(orbit) = framed.framing(&start, room, window) else {
            return;
        };
        for mut camera in &mut cameras {
            *camera = orbit;
        }
        framed.at = Some(orbit);
        // Wherever it was going, a new board is seen whole.
        if let Some(mut glide) = glide {
            glide.stop();
        }
        return;
    }
    let (Some(at), Some(orbit)) = (framed.at, framed.framing(&start, room, window)) else {
        return;
    };
    if orbit == at {
        return;
    }
    let mut followed = false;
    for mut camera in &mut cameras {
        if *camera == at {
            *camera = orbit;
            followed = true;
        }
    }
    framed.at = followed.then_some(orbit);
}

/// Where the camera is carried by itself, easing there (`follow.rs`), and whether that is the
/// board as it is framed (`home`), which it then follows as the room changes, as a camera
/// never moved does. None at rest; the player's hand on the camera stops it (`orbit_input`).
/// `asked`: the player sent it there (`area_view.rs`), which is their hand on it too.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Glide {
    pub to: Option<OrbitCamera>,
    pub home: bool,
    pub asked: bool,
}

impl Glide {
    /// To this place.
    pub fn to(&mut self, orbit: OrbitCamera) {
        *self = Glide {
            to: Some(orbit),
            ..default()
        };
    }

    /// Back to the board as it is framed: here, now.
    pub fn home(&mut self, orbit: OrbitCamera) {
        *self = Glide {
            to: Some(orbit),
            home: true,
            ..default()
        };
    }

    /// No further: it stays where it is.
    pub fn stop(&mut self) {
        if self.to.is_some() {
            *self = Glide::default();
        }
    }
}

/// How high over the table what is held before the window's camera has to be: over a small board's pieces.
const OVER_TABLE: f32 = 0.12;

/// How much nearer to the window's camera, and as much smaller, something held before it is to be, for these places
/// of it (as the camera sees them) to be clear of the table: 1 where they are. It looks the same from there. A small
/// board is seen from so near that the table would hide it.
pub fn nearer(camera: &Transform, places: impl IntoIterator<Item = Vec3>) -> f32 {
    let high = (camera.translation.y - OVER_TABLE).max(0.05);
    let down = places.into_iter().map(|p| -(camera.rotation * p).y);
    down.fold(
        1.0,
        |by, down| if down * by > high { high / down } else { by },
    )
}

/// How fast a camera carried by itself comes to where it goes (`bar::approach`'s rate): most of
/// the way in half a second.
const GLIDE_RATE: f32 = 5.0;

/// One step of a camera carried from `now` towards `to`, `dt` seconds on: each of what places
/// it eased (round the table the shorter way), and `to` itself once it is all but there.
pub fn glide_step(now: OrbitCamera, to: OrbitCamera, dt: f32) -> OrbitCamera {
    let ease = |a: f32, b: f32| crate::action_panel::bar::approach(a, b, GLIDE_RATE, dt);
    // The yaw the shorter way round: `to`'s, less or more a whole turn.
    let near_yaw =
        now.yaw + (to.yaw - now.yaw + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
    let next = OrbitCamera {
        focus: Vec3::new(
            ease(now.focus.x, to.focus.x),
            ease(now.focus.y, to.focus.y),
            ease(now.focus.z, to.focus.z),
        ),
        radius: ease(now.radius, to.radius),
        yaw: ease(now.yaw, near_yaw).rem_euclid(TAU),
        pitch: ease(now.pitch, to.pitch),
    };
    let there = next.focus.distance(to.focus) < 0.001
        && (next.radius - to.radius).abs() < 0.001
        && (next.pitch - to.pitch).abs() < 0.002
        && (next.yaw - near_yaw)
            .rem_euclid(TAU)
            .min((near_yaw - next.yaw).rem_euclid(TAU))
            < 0.002;
    if there { to } else { next }
}

/// Carries each camera a step towards where it goes by itself, while the escape menu is closed
/// (the table stays as it is behind it). Home, the camera follows the room again
/// (`frame_board`).
fn glide(
    time: Res<Time>,
    menu: Option<Res<crate::escape_menu::EscapeMenu>>,
    (mut glide, mut framed): (ResMut<Glide>, ResMut<Framed>),
    mut cameras: Query<&mut OrbitCamera>,
) {
    let Some(to) = glide.to else {
        return;
    };
    if !crate::escape_menu::closed(menu.as_deref()) {
        return;
    }
    let mut there = true;
    for mut camera in &mut cameras {
        let next = glide_step(*camera, to, time.delta_secs());
        camera.set_if_neq(next);
        there &= next == to;
    }
    if there {
        if glide.home {
            framed.at = Some(to);
        }
        *glide = Glide::default();
    }
}

/// Brings a camera in when the place chosen lets it go less far than it is.
fn keep_within_reach(reach: Res<Reach>, mut cameras: Query<&mut OrbitCamera>) {
    if !reach.is_changed() {
        return;
    }
    for mut orbit in &mut cameras {
        if orbit.radius > reach.0 {
            orbit.radius = reach.0.max(OrbitCamera::MIN_RADIUS);
        }
    }
}

/// What of the interface the pointer can be found over: a node, or a part of a text of several,
/// which has no node of its own (Bevy's picking names the part, not the text).
pub(crate) type InUi = Or<(With<Node>, With<TextSpan>)>;

/// Whether the pointer is over a panel (any UI node that takes the pointer), where the wheel
/// scrolls the panel instead.
#[derive(SystemParam)]
pub(crate) struct PointerOverUi<'w, 's> {
    hovered: Res<'w, HoverMap>,
    nodes: Query<'w, 's, (), InUi>,
}

impl PointerOverUi<'_, '_> {
    pub(crate) fn is_over_ui(&self) -> bool {
        self.hovered
            .values()
            .any(|hits| hits.keys().any(|e| self.nodes.contains(*e)))
    }
}

fn apply_orbit(mut cameras: Query<(&OrbitCamera, &mut Transform), Changed<OrbitCamera>>) {
    for (orbit, mut transform) in &mut cameras {
        *transform = orbit.transform();
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::CameraProjection;

    use super::*;

    const EPS: f32 = 1e-4;

    /// A text of several parts is found by the part under the pointer, which is no node: a page of the
    /// codex scrolled with the wheel brought the camera nearer too.
    #[test]
    fn the_pointer_over_a_part_of_a_panels_text_is_over_the_panel() {
        use bevy::picking::backend::HitData;
        use bevy::picking::pointer::PointerId;

        #[derive(Resource, Default)]
        struct Over(bool);
        let mut app = App::new();
        app.init_resource::<HoverMap>()
            .init_resource::<Over>()
            .add_systems(Update, |pointer: PointerOverUi, mut over: ResMut<Over>| {
                over.0 = pointer.is_over_ui()
            });
        let camera = app.world_mut().spawn_empty().id();
        let part = app.world_mut().spawn(TextSpan::new("of a page")).id();
        let panel = app.world_mut().spawn(Node::default()).id();
        app.world_mut()
            .spawn((Text::new("The rest "), ChildOf(panel)))
            .add_child(part);
        let table = app.world_mut().spawn(Transform::default()).id();
        let mut over = |on: Option<Entity>| {
            let hits = on.map(|e| (e, HitData::new(camera, 0.0, None, None)));
            let mut map = app.world_mut().resource_mut::<HoverMap>();
            map.insert(PointerId::Mouse, hits.into_iter().collect());
            app.update();
            app.world().resource::<Over>().0
        };
        assert!(over(Some(panel)));
        assert!(over(Some(part)));
        assert!(!over(Some(table)));
        assert!(!over(None));
    }

    #[test]
    fn the_camera_sits_on_its_sphere_and_looks_at_the_focus() {
        let orbit = OrbitCamera {
            focus: Vec3::new(0.1, 0.0, -0.2),
            radius: 1.5,
            yaw: 0.7,
            pitch: 0.4,
        };
        let t = orbit.transform();
        assert!((t.translation.distance(orbit.focus) - orbit.radius).abs() < EPS);
        let towards_focus = (orbit.focus - t.translation).normalize();
        assert!(t.forward().dot(towards_focus) > 1.0 - EPS);
        assert!(t.translation.y > orbit.focus.y, "above the table");
    }

    #[test]
    fn yaw_zero_looks_from_positive_z() {
        let t = OrbitCamera {
            pitch: 0.3,
            ..default()
        }
        .transform();
        assert!(t.translation.z > 0.0);
        assert!(t.translation.x.abs() < EPS);
    }

    #[test]
    fn orbiting_keeps_within_limits() {
        let mut orbit = OrbitCamera::default();
        orbit.orbit(0.0, 10.0, 0.0001, OrbitCamera::MAX_RADIUS);
        assert_eq!(orbit.pitch, OrbitCamera::MAX_PITCH);
        assert_eq!(orbit.radius, OrbitCamera::MIN_RADIUS);
        orbit.orbit(0.0, -10.0, 10_000.0, OrbitCamera::MAX_RADIUS);
        assert_eq!(orbit.pitch, OrbitCamera::MIN_PITCH);
        assert_eq!(orbit.radius, OrbitCamera::MAX_RADIUS);
    }

    #[test]
    fn panning_slides_the_focus_across_the_table_as_the_camera_faces() {
        let mut orbit = OrbitCamera::default();
        orbit.pan(0.1, 0.0);
        assert!(
            orbit.focus.x > 0.0 && orbit.focus.z.abs() < EPS,
            "right, from +Z"
        );
        assert_eq!(orbit.focus.y, 0.0, "along the table");
        let mut orbit = OrbitCamera::default();
        orbit.pan(0.0, 0.1);
        assert!(orbit.focus.z < 0.0, "away from the camera");
        // From the other side of the table, right is the other way.
        let mut orbit = OrbitCamera {
            yaw: std::f32::consts::PI,
            ..default()
        };
        orbit.pan(0.1, 0.0);
        assert!(orbit.focus.x < 0.0);
        let mut orbit = OrbitCamera::default();
        orbit.pan(100.0, 0.0);
        assert!(
            (orbit.focus.length() - OrbitCamera::MAX_PAN).abs() < EPS,
            "not off the table"
        );
    }

    #[test]
    fn what_is_held_before_a_camera_near_the_table_is_nearer_to_be_clear_of_it() {
        let at = |high: f32| Transform::from_xyz(0.0, high, high).looking_at(Vec3::ZERO, Vec3::Y);
        let places = [Vec3::new(-0.3, 0.2, -0.6), Vec3::new(-0.3, -0.3, -0.6)];
        assert_eq!(nearer(&at(1.5), places), 1.0);
        let camera = at(0.4);
        let by = nearer(&camera, places);
        assert!(by < 0.8 && by > 0.2, "{by}");
        let low = places.map(|p| camera.transform_point(p * by).y);
        assert!((low[0].min(low[1]) - OVER_TABLE).abs() < 1e-5, "{low:?}");
    }

    #[test]
    fn a_bigger_board_is_seen_from_further_back() {
        let small = OrbitCamera::radius_to_frame(Vec2::new(0.2, 0.15));
        let big = OrbitCamera::radius_to_frame(Vec2::new(0.45, 0.35));
        assert!(small < big);
        assert!(OrbitCamera::radius_to_frame(Vec2::ZERO) >= OrbitCamera::MIN_RADIUS);
        assert!(OrbitCamera::radius_to_frame(Vec2::splat(9.0)) <= OrbitCamera::MAX_RADIUS);
    }

    #[test]
    fn a_new_board_frames_every_camera() {
        let mut app = App::new();
        app.add_message::<BoardBuilt>()
            .init_resource::<StartView>()
            .init_resource::<Framed>()
            .add_systems(Update, frame_board);
        let turned = OrbitCamera {
            yaw: 2.0,
            radius: 2.5,
            ..default()
        };
        let a = app.world_mut().spawn(turned).id();
        let b = app.world_mut().spawn(turned).id();
        app.world_mut().write_message(BoardBuilt {
            size: Vec2::new(0.3, 0.2),
            middle: Vec2::new(0.0, 0.04),
            extent: None,
            over: None,
        });
        app.update();
        for e in [a, b] {
            let orbit = app.world().get::<OrbitCamera>(e).unwrap();
            assert_eq!(orbit.yaw, 0.0);
            assert_eq!(
                orbit.radius,
                OrbitCamera::radius_to_frame(Vec2::new(0.3, 0.2))
            );
            // Looking at the middle of what it frames: here a little nearer the player.
            assert_eq!(orbit.focus, Vec3::new(0.0, 0.0, 0.04));
        }
    }

    #[test]
    fn a_place_may_keep_the_camera_closer() {
        let mut orbit = OrbitCamera::default();
        orbit.orbit(0.0, 0.0, 10_000.0, 2.0);
        assert_eq!(orbit.radius, 2.0);
        // And one that is further back is brought in when the place changes.
        let mut app = App::new();
        app.insert_resource(Reach(OrbitCamera::MAX_RADIUS))
            .add_systems(Update, keep_within_reach);
        let far = OrbitCamera {
            radius: 2.8,
            ..default()
        };
        let camera = app.world_mut().spawn(far).id();
        app.update();
        assert_eq!(app.world().get::<OrbitCamera>(camera).unwrap().radius, 2.8);
        app.world_mut().resource_mut::<Reach>().0 = 2.2;
        app.update();
        assert_eq!(app.world().get::<OrbitCamera>(camera).unwrap().radius, 2.2);
    }

    #[test]
    fn a_view_is_read_from_degrees_and_metres() {
        let view = StartView::parse("90, 30,1.5").unwrap();
        assert!((view.yaw - FRAC_PI_2).abs() < EPS);
        assert!((view.pitch - 30f32.to_radians()).abs() < EPS);
        assert_eq!(view.radius, 1.5);
        assert_eq!(view.focus, Vec3::ZERO);
        assert_eq!(
            StartView::parse("0,89.9,1").unwrap().pitch,
            OrbitCamera::MAX_PITCH
        );
        assert!(StartView::parse("1,2").is_err());
        assert!(StartView::parse("a,b,c").is_err());
        // And where on the table it looks, when that is not its middle.
        let aside = StartView::parse("0,40,0.3,0.1,-0.05").unwrap();
        assert_eq!(aside.focus, Vec3::new(0.1, 0.0, -0.05));
        assert_eq!(aside.radius, 0.3);
        assert!(StartView::parse("0,40,0.3,0.1").is_err());
        // No nearer than a player comes.
        assert_eq!(
            StartView::parse("0,40,0.05").unwrap().radius,
            OrbitCamera::MIN_RADIUS
        );
        // A sixth number is how high over the table the place looked at is.
        let high = StartView::parse("0,40,0.3,0.1,-0.2,0.05").unwrap();
        assert_eq!(high.focus, Vec3::new(0.1, 0.05, -0.2));
        assert!(StartView::parse("0,40,0.3,0.1,-0.2,0.05,1").is_err());
        assert!(StartView::parse("0,40,inf").is_err());
        assert_eq!(
            StartView::numbers("30, 20, 0").unwrap(),
            (30.0, 20.0, 0.0, Vec3::ZERO),
            "as written, for a view that reads them its own way"
        );
    }

    #[test]
    fn a_view_asked_for_is_kept_when_a_board_arrives() {
        let view = StartView::parse("120,20,1.8").unwrap();
        let mut app = App::new();
        app.add_message::<BoardBuilt>()
            .insert_resource(StartView(Some(view)))
            .init_resource::<Framed>()
            .add_systems(Update, frame_board);
        let camera = app.world_mut().spawn(OrbitCamera::default()).id();
        app.world_mut().write_message(BoardBuilt {
            size: Vec2::new(0.3, 0.2),
            middle: Vec2::ZERO,
            extent: None,
            over: None,
        });
        app.update();
        assert_eq!(*app.world().get::<OrbitCamera>(camera).unwrap(), view);
    }

    #[test]
    fn a_glide_goes_round_the_shorter_way_and_arrives_exactly() {
        let now = OrbitCamera {
            yaw: TAU - 0.1,
            ..default()
        };
        let to = OrbitCamera {
            focus: Vec3::new(0.2, 0.0, -0.1),
            radius: 0.4,
            yaw: 0.1,
            pitch: 1.0,
        };
        let step = glide_step(now, to, 1.0 / 60.0);
        // Past the full turn towards 0.1, never back down through π.
        assert!(step.yaw > TAU - 0.1 || step.yaw < 0.1, "{}", step.yaw);
        assert!(step.focus.distance(to.focus) < now.focus.distance(to.focus));
        let mut at = now;
        for _ in 0..240 {
            at = glide_step(at, to, 1.0 / 60.0);
        }
        assert_eq!(at, to, "there, exactly, in a few seconds");
    }

    #[test]
    fn the_players_hand_on_the_camera_stops_a_glide() {
        let mut glide = Glide::default();
        glide.home(OrbitCamera::default());
        assert!(glide.home && glide.to.is_some());
        glide.stop();
        assert_eq!(glide, Glide::default());
    }

    #[test]
    fn yaw_wraps_round() {
        let mut orbit = OrbitCamera::default();
        orbit.orbit(TAU + 0.5, 0.0, 1.0, OrbitCamera::MAX_RADIUS);
        assert!((orbit.yaw - 0.5).abs() < EPS);
        orbit.orbit(-1.0, 0.0, 1.0, OrbitCamera::MAX_RADIUS);
        assert!((orbit.yaw - (TAU - 0.5)).abs() < EPS);
    }

    /// Where a point on the table is drawn in a window of this size, by Bevy's own projection.
    fn drawn_at(orbit: &OrbitCamera, window: Vec2, point: Vec3) -> Vec2 {
        drawn_through(orbit, window, point, Vec2::ZERO)
    }

    /// Where a point is drawn in a window through a lens shifted by `lens` (`sub_view`), as
    /// Bevy projects it.
    fn drawn_through(orbit: &OrbitCamera, window: Vec2, point: Vec3, lens: Vec2) -> Vec2 {
        let projection = PerspectiveProjection {
            aspect_ratio: window.x / window.y,
            ..default()
        };
        let clip_from_view = match sub_view(lens, window) {
            Some(sub) => projection.get_clip_from_view_for_sub(&sub),
            None => projection.get_clip_from_view(),
        };
        let view = orbit.transform().to_matrix().inverse();
        let clip = clip_from_view * view * point.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        Vec2::new(
            (ndc.x + 1.0) / 2.0 * window.x,
            (1.0 - ndc.y) / 2.0 * window.y,
        )
    }

    #[test]
    fn a_board_is_framed_in_the_room_the_panels_leave() {
        // A board whose slab's margin reaches past its positions, more towards the player.
        let board = BoardBuilt {
            size: Vec2::new(1.1, 0.8),
            middle: Vec2::new(0.0, 0.05),
            extent: Some(Rect::new(-0.62, -0.4, 0.6, 0.52)),
            over: None,
        };
        let window = Vec2::new(1280.0, 720.0);
        // Nothing covers the window's sides: framed as it always was.
        let whole = OrbitCamera::framing(&board, Default::default(), Some(window));
        assert_eq!(whole.radius, OrbitCamera::radius_to_frame(board.size));
        // Panels at both sides: further back, the board as wide as the room between them most
        // of the way to its near edge (`CORNERS_IN`), on both sides alike of the room's middle,
        // where the lens draws it (`shift`).
        let room = Room {
            left: 336.0,
            right: 312.0,
        };
        let orbit = OrbitCamera::framing(&board, (room, Floor::default()), Some(window));
        assert!(orbit.radius > whole.radius);
        let half = room.half(window.x).unwrap();
        assert_eq!(half, (1280.0 - 336.0 - 312.0) / 2.0 - ROOM_MARGIN);
        let lens = Vec2::new(room.shift(), 0.0);
        let shift = lens.x;
        let z = 0.05 + 0.4 * OrbitCamera::CORNERS_IN;
        let widest = drawn_through(&orbit, window, Vec3::new(-0.55, 0.0, z), lens);
        let other = drawn_through(&orbit, window, Vec3::new(0.55, 0.0, z), lens);
        assert!((widest.x - (640.0 + shift - half)).abs() < 0.5, "{widest}");
        assert!((other.x - (640.0 + shift + half)).abs() < 0.5, "{other}");
        // Its near corners are a little out of the room, and no more than a little; its middle
        // and all beyond well inside.
        let corner = drawn_through(&orbit, window, Vec3::new(-0.55, 0.0, 0.45), lens);
        let out = (640.0 + shift - half) - corner.x;
        assert!((1.0..half * 0.2).contains(&out), "{out} of {half}");
        // The lens draws it as large as without a shift, only moved.
        let unshifted = drawn_at(&orbit, window, Vec3::new(-0.55, 0.0, z));
        assert!(
            (widest - unshifted - lens).length() < 0.01,
            "{widest} {unshifted}"
        );
        // The far corners, further off, are drawn nearer the middle.
        let far = drawn_through(&orbit, window, Vec3::new(-0.62, 0.0, -0.4), lens);
        assert!(far.x > widest.x);
        // What it has laid beside itself does not hold the camera back.
        let bare = BoardBuilt {
            extent: None,
            over: None,
            ..board
        };
        assert_eq!(
            OrbitCamera::framing(&bare, (room, Floor::default()), Some(window)).radius,
            orbit.radius
        );
        // A small board already fits: never brought in closer than it would be.
        let small = BoardBuilt {
            size: Vec2::new(0.2, 0.2),
            middle: Vec2::ZERO,
            extent: None,
            over: None,
        };
        let framed = OrbitCamera::framing(&small, (room, Floor::default()), Some(window));
        assert_eq!(framed.radius, OrbitCamera::radius_to_frame(small.size));
    }

    /// What hangs over the board is in the window too, clear of the panels, and the board as well, from not
    /// much further back; on a table with nothing over it nothing is other than it was.
    #[test]
    fn a_board_is_framed_with_what_hangs_over_it() {
        let window = Vec2::new(1280.0, 720.0);
        let bare = BoardBuilt {
            size: Vec2::new(1.0, 0.55),
            middle: Vec2::ZERO,
            extent: None,
            over: None,
        };
        let (at, reach) = (Vec3::new(0.3, 0.46, 0.18), 0.08);
        let hung = BoardBuilt {
            over: Some((at, reach)),
            ..bare
        };
        let panels = Room {
            left: 0.0,
            right: 300.0,
        };
        for (room, floor) in [
            (Room::default(), Floor::default()),
            (panels, Floor::default()),
            (panels, Floor(185.0)),
        ] {
            let was = OrbitCamera::framing(&bare, (room, floor), Some(window));
            let orbit = OrbitCamera::framing(&hung, (room, floor), Some(window));
            assert!(orbit.radius < 1.3 * was.radius, "{orbit:?} {was:?}");
            let lens = Vec2::new(room.shift(), floor.shift());
            let middle = window / 2.0 + Vec2::new(lens.x, -lens.y);
            let drawn = |point: Vec3| drawn_through(&orbit, window, point, lens);
            let ball = drawn(at);
            // As far round it as it reaches, a little less for its being round.
            for way in [Vec3::X, orbit.transform().up().as_vec3()] {
                let edge = drawn(at + way * reach);
                assert!(edge.y > 0.0, "{edge} {room:?} {floor:?}");
                assert!(edge.x < window.x - room.right, "{edge} {room:?} {floor:?}");
            }
            assert!(ball.y < middle.y, "over the board: {ball}");
            let near = drawn(Vec3::new(0.0, 0.0, 0.275));
            assert!(near.y < window.y - floor.0, "{near} {room:?} {floor:?}");
        }
    }

    /// The panels along the bottom cover a floor: the board's near edge is drawn above it, the
    /// board in the middle of the room over it (the lens shifted up by half the floor).
    #[test]
    fn a_board_is_framed_over_the_floor() {
        let board = BoardBuilt {
            size: Vec2::new(1.1, 0.8),
            middle: Vec2::new(0.0, 0.05),
            extent: Some(Rect::new(-0.62, -0.4, 0.6, 0.52)),
            over: None,
        };
        let window = Vec2::new(1280.0, 720.0);
        let whole = OrbitCamera::framing(&board, Default::default(), Some(window));
        let floor = Floor(260.0);
        let orbit = OrbitCamera::framing(&board, (Room::default(), floor), Some(window));
        assert!(orbit.radius > whole.radius, "further back to clear it");
        let half = floor.half(window.y).unwrap();
        assert_eq!(half, (720.0 - 260.0) / 2.0 - ROOM_MARGIN);
        // Drawn by a lens shifted up by half the floor: the board's middle in the middle of
        // the room over the floor, its near edge `half` below that, just clear of the floor and
        // its margin, and its far edge within the window.
        let lens = Vec2::new(0.0, floor.shift());
        let middle = drawn_through(&orbit, window, Vec3::new(0.0, 0.0, 0.05), lens);
        assert!((middle.y - (720.0 - 260.0) / 2.0).abs() < 0.5, "{middle}");
        let near = drawn_through(&orbit, window, Vec3::new(0.0, 0.0, 0.52), lens).y;
        assert!(near <= middle.y + half + 0.5, "{near}");
        assert!(near <= 720.0 - 260.0 - ROOM_MARGIN + 0.5, "{near}");
        let far = drawn_through(&orbit, window, Vec3::new(0.0, 0.0, -0.4), lens).y;
        assert!(far > 0.0, "{far}");
        // As large as without the shift, only higher.
        let unshifted = drawn_at(&orbit, window, Vec3::new(0.0, 0.0, 0.52)).y;
        assert!(
            (near - (unshifted - lens.y)).abs() < 0.01,
            "{near} {unshifted}"
        );
        // No floor: as it always was.
        assert_eq!(Floor::default().half(720.0), None);
    }

    /// With the game's panel aside, the room reaches the window's left edge: the board is drawn
    /// in its middle, left of the window's, by the lens alone, as large as the room lets it be.
    #[test]
    fn the_lens_draws_the_board_in_the_middle_of_the_room() {
        let window = Vec2::new(1920.0, 1080.0);
        let room = Room {
            left: 0.0,
            right: 364.0,
        };
        assert_eq!(room.shift(), -182.0);
        assert_eq!(sub_view(Vec2::ZERO, window), None);
        // Where the camera looks, drawn 182 pixels left of the window's middle; and the other
        // way, and up.
        let orbit = OrbitCamera::default();
        for lens in [
            Vec2::new(room.shift(), 0.0),
            Vec2::new(100.0, 0.0),
            Vec2::new(-50.0, 120.0),
        ] {
            let middle = drawn_through(&orbit, window, orbit.focus, lens);
            let wanted = Vec2::new(960.0 + lens.x, 540.0 - lens.y);
            assert!((middle - wanted).length() < 0.01, "{lens}: {middle}");
        }
        // The board may reach half the room less a margin either side of its middle: further
        // than half the window less the wider panel, as it could while the panel stood there.
        let half = room.half(window.x).unwrap();
        assert_eq!(half, (1920.0 - 364.0) / 2.0 - ROOM_MARGIN);
        let with_card = Room {
            left: 336.0,
            right: 364.0,
        };
        assert!(half > with_card.half(window.x).unwrap());
    }

    /// A camera with its lens shifted sees what the shift brings in: Bevy's frustum, found from
    /// the projection alone, would leave out the side of the window it moved towards.
    #[test]
    fn a_shifted_lens_sees_what_it_draws() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, fit_frustum);
        let transform = Transform::from_xyz(0.0, 1.0, 2.0).looking_at(Vec3::ZERO, Vec3::Y);
        let mut camera = Camera {
            sub_camera_view: sub_view(Vec2::new(-300.0, 0.0), Vec2::new(1280.0, 720.0)),
            ..default()
        };
        let projection = PerspectiveProjection {
            aspect_ratio: 1280.0 / 720.0,
            ..default()
        };
        camera.computed.clip_from_view =
            projection.get_clip_from_view_for_sub(&camera.sub_camera_view.unwrap());
        let e = app
            .world_mut()
            .spawn((
                camera,
                GlobalTransform::from(transform),
                Projection::Perspective(projection.clone()),
                Frustum::default(),
            ))
            .id();
        app.update();
        let frustum = app.world().get::<Frustum>(e).unwrap();
        // A point just inside the window's right edge, as the shifted lens draws it: the
        // camera looks 300 pixels left of the window's middle, so the window's right edge is
        // 940 pixels right of where it looks, past the 640 an unshifted lens reaches.
        let height = 720.0_f32;
        let slope = (projection.fov / 2.0).tan();
        let depth = 2.0;
        let x = 930.0 / (height / 2.0) * slope * depth;
        let seen = transform.transform_point(Vec3::new(x, 0.0, -depth));
        let inside = |f: &Frustum, p: Vec3| {
            f.0.half_spaces[..4]
                .iter()
                .all(|s| s.normal_d().dot(p.extend(1.0)) > 0.0)
        };
        assert!(
            inside(frustum, seen),
            "the side the shift brings in is seen"
        );
        let unshifted = projection.compute_frustum(&GlobalTransform::from(transform));
        assert!(
            !inside(&unshifted, seen),
            "an unshifted lens would not see it"
        );
    }

    #[test]
    fn a_framed_camera_follows_the_room_until_it_is_moved() {
        let mut app = App::new();
        app.add_message::<BoardBuilt>()
            .init_resource::<StartView>()
            .init_resource::<Room>()
            .init_resource::<Framed>()
            .add_systems(Update, frame_board);
        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(1280, 720),
                ..default()
            },
            PrimaryWindow,
        ));
        let camera = app.world_mut().spawn(OrbitCamera::default()).id();
        let board = BoardBuilt {
            size: Vec2::new(1.1, 0.8),
            middle: Vec2::ZERO,
            extent: None,
            over: None,
        };
        app.world_mut().write_message(board);
        app.update();
        let radius = |app: &App| app.world().get::<OrbitCamera>(camera).unwrap().radius;
        assert_eq!(radius(&app), OrbitCamera::radius_to_frame(board.size));
        // A status board is drawn after the board: the camera goes back to frame it again.
        *app.world_mut().resource_mut::<Room>() = Room {
            left: 336.0,
            right: 312.0,
        };
        app.update();
        let followed = radius(&app);
        assert!(followed > OrbitCamera::radius_to_frame(board.size));
        // The player turns it: a room changing again leaves it where they put it.
        app.world_mut()
            .get_mut::<OrbitCamera>(camera)
            .unwrap()
            .orbit(0.3, 0.0, 1.0, OrbitCamera::MAX_RADIUS);
        *app.world_mut().resource_mut::<Room>() = Room::default();
        app.update();
        assert_eq!(radius(&app), followed);
    }
}
