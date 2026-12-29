//! The map drawn larger in the board it is set in: zoomed and moved about by the player, the camera and the
//! board staying where they are. What of it lies past the edge of its picture, where the slab begins, is
//! not seen.
//!
//! For any board that is a picture with areas (`areas.rs`), whose root the board marks [`Zooms`]. With the
//! mouse, Ctrl and the wheel zoom about the place pointed at, and Ctrl with the middle button held moves
//! the map with the pointer ([`mouse`]); Ctrl and a double-click zoom into an area (`area_view.rs`). In a
//! headset, both grips held: the hands drawn apart or put together zoom, and one of them moved while the
//! other keeps still moves the map (`map_zoom/hands.rs`, read by `vr.rs`).
//!
//! **The board's root is what is scaled** ([`settle`]), so whatever stands on the map keeps the place it
//! has on it, and all that lays a piece, a light or a die works in the map's own metres whatever is seen
//! of it. What of the board is not on the map (the slab, the seats' emblems, a track) hangs from one node
//! under the root that undoes that ([`Beside`]). **Whatever takes a place from the world to the board or
//! back goes through [`MapZoom::to_map`] or the root's own `GlobalTransform`**, never as if they were one.
//!
//! **Three kinds of things hang from the root**, and a new one is one of them:
//! - [`Beside`]: not on the map. Put it under the board's node for that (`Kit::beside`).
//! - [`Ground`]: the map itself and all that lies on it like paint: its meshes, and those of all that hangs
//!   from it, are cut off at the window's edge ([`cut_ground`], `map_zoom/cut.rs`), whatever draws them.
//! - anything else is a figure: it cannot be cut (one would look into it), so it is drawn smaller as it
//!   comes to the window's edge, and not at all past it.
//!
//! **The map grows along the table and no higher** (`map_zoom/raised.rs`): an area that stands higher than
//! the rest is as high on the table as ever, and so never over the slab's lip. The root is scaled alike
//! every way all the same, so that what stands there is; the ground is made as much thinner, and each figure
//! comes down with what it stands on ([`fit`]). That, and the figures' size at the edge, is put on just
//! before the transforms go down the tree and taken off again before anything else runs, as a breach's
//! trembling is: nothing that carries a piece knows of it.
//!
//! **An area may be a globe that hangs over the map** (`globe.rs`, which draws what stands there round it), and
//! is as large and where it is however the map is drawn. It is flat to the board, and its places are taken to
//! the world and back here, with all others: whoever asks [`MapZoom`] needs to know nothing of it.
//!
//! **What of the ground keeps its size on the table is drawn anew for each** ([`Shaped`]): the names and the
//! signs over the picture, the lip and the crag of an area's edge.
//!
//! Where the map goes on past its window it runs out into a mist (`map_zoom/veil.rs`).
//!
//! **The map is seen whole while a rite is shown over it (`rite::Rite`), and while a piece awakens or breaks
//! through the ground** (`sea::Rising`), unless the
//! player has a stage set for what awakens (`awakening.rs`), which has the map drawn larger where it does. The
//! map keeps still meanwhile, since such a scene is made in the world's metres, as large as the map was when it
//! began (`sea::Rising::on`). The player's view of it comes back after. And where the camera
//! follows what another seat does (`follow.rs`), the map is moved so that it is seen ([`MapZoom::brings`]),
//! and back as the camera goes back.
//!
//! `View`, `cut` and `Pull` have no Bevy systems in them.

mod cut;
#[cfg(any(feature = "vr", test))]
mod hands;
mod raised;
mod veil;
mod view;

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use bevy::asset::AssetEventSystems;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilitySystems;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool};
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;

use crate::awakening::Awakening;
use crate::board::{BadgeAt, BoardRoot, PieceAt};
use crate::camera::{OrbitCamera, Orbited, PIXELS_PER_LINE, PointerOverUi};
use crate::free_camera::FreeCamera;
use crate::globe::{Globe, Hangs, Hung};
use crate::hand::Held;
use crate::landmarks::Landmark;
use crate::rite::Rite;
use crate::sea::Rising;
use crate::travel::Traveller;

pub use cut::Solid;
#[cfg(feature = "vr")]
pub use hands::{Pull, pointed_at};
pub use raised::Raised;
pub use veil::Edge;
pub use view::View;

pub struct MapZoomPlugin;

impl Plugin for MapZoomPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapZoom>()
            .add_plugins(veil::VeilPlugin)
            .add_systems(First, unfit.before(crate::breach::unshake))
            .add_systems(Update, mouse.in_set(MapHand).before(Orbited))
            .add_systems(
                PostUpdate,
                (settle, cut_ground, fit)
                    .chain()
                    .in_set(MapDrawn)
                    .after(crate::breach::shake)
                    .before(TransformSystems::Propagate)
                    .before(VisibilitySystems::CalculateBounds)
                    // What is cut is drawn so in this very frame.
                    .before(AssetEventSystems),
            );
    }
}

/// Where the mouse's hand on the map is read: before whoever else reads the wheel and the middle button,
/// which ask [`MapZoom::has_mouse`].
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapHand;

/// Where what is on the map is drawn as it is seen: after all that puts something on it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MapDrawn;

/// A board whose map may be zoomed, on its root.
#[derive(Component, Debug, Clone, Default)]
pub struct Zooms {
    /// Where the map's picture lies on the table (x, z), which is the window it is seen in.
    pub map: Rect,
    /// How high it lies, and how far under the slab's lip that is.
    pub ground: f32,
    pub sunk: f32,
    /// The areas of it that stand higher.
    pub raised: Raised,
    /// The one that is a globe over it, if one is.
    pub globe: Option<Hung>,
}

/// What of a board is not on its map: a child of the root that keeps its own size and place.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Beside;

/// The map, or something that lies on it: cut off at the window's edge, with all under it.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Ground;

/// Something of the [`Ground`] that rises into the air from it, and is as much taller as the map is larger,
/// as a figure is: how high it is over each place it starts from, its own mesh says ([`Shaped`]).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Aloft;

/// How high the ground is where a thing on no position comes to rest (a die thrown): it is let down by that
/// from the first, whatever it flies over and wherever its middle is.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct RestsOn(pub f32);

/// A mesh of the ground that is not only larger as the map is: what it is on a map drawn so many times its
/// own size, in the map's metres; none where nothing of it is left. At the map's own size it is the mesh the
/// thing was spawned with.
#[derive(Component, Clone)]
pub struct Shaped(Arc<dyn Fn(f32) -> Option<Mesh> + Send + Sync>);

impl Shaped {
    pub fn by(mesh: impl Fn(f32) -> Option<Mesh> + Send + Sync + 'static) -> Self {
        Shaped(Arc::new(mesh))
    }

    /// What it is on a map drawn so many times its own size.
    pub fn at(&self, scale: f32) -> Option<Mesh> {
        (self.0)(scale)
    }
}

impl fmt::Debug for Shaped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Shaped")
    }
}

/// How high over the ground's plane something that was `high` over it on an area so high lies on a map drawn
/// `scale` times its own size, both in the map's metres: for what is [`Aloft`].
pub fn on_raised(high: f32, scale: f32) -> f32 {
    high / scale
}

/// Something that goes with another figure (the number over a crowd): drawn smaller with it.
#[derive(Component, Debug, Clone, Copy)]
pub struct GoesWith(pub Entity);

/// How much larger each notch of the wheel draws it.
const ZOOM_PER_LINE: f32 = 1.16;
/// How fast it comes to where the player's hand puts it, and to where it is moved for them (`camera.rs`'s
/// rate for a camera that glides): the share gone in a second is 1 less e to the minus this.
const BY_HAND: f32 = 16.0;
const BY_ITSELF: f32 = 5.0;

/// How the map is seen, and what the player does with it.
#[derive(Resource, Debug, Default)]
pub struct MapZoom {
    /// The map on the table, if it is one that zooms.
    map: Option<Zooms>,
    /// How the player has it, how it is while something is shown them, and how it is drawn now.
    own: View,
    shows: Option<View>,
    now: View,
    /// How the board's root lies by that: as it was last drawn, until [`settle`].
    drawn: View,
    /// A scene plays that has the map as it wants it: whole, or as it is staged (`awakening.rs`).
    scene: bool,
    staged: Option<View>,
    /// The place of the map the pointer holds.
    held: Option<Vec2>,
    /// The wheel and the middle button are the map's.
    mouse: bool,
    pace: f32,
    /// How the globe that hangs over it does so now; none until that is said.
    hangs: Option<Hangs>,
}

impl MapZoom {
    /// Where it is going, but for a scene.
    fn wanted(&self) -> View {
        self.shows.unwrap_or(self.own)
    }

    fn goal(&self) -> View {
        if self.scene {
            self.staged.unwrap_or(View::WHOLE)
        } else {
            self.wanted()
        }
    }

    /// Whether the player may zoom it now.
    pub fn zooms(&self) -> bool {
        self.map.is_some() && !self.scene
    }

    /// Whether the wheel and the middle button are the map's this frame, and nobody else's.
    pub fn has_mouse(&self) -> bool {
        self.mouse
    }

    fn put(&mut self, view: View) {
        (self.own, self.shows, self.pace) = (view, None, BY_HAND);
    }

    /// `by` times as large, about a place of the table.
    pub fn zoom(&mut self, by: f32, about: Vec2) {
        if let Some(map) = self.map.as_ref().filter(|_| !self.scene).map(|m| m.map) {
            self.put(self.wanted().zoomed(by, about, map));
        }
    }

    /// Drawn so large that this part of the map (in its own metres) fills what the camera has `seen` of the
    /// window, or all of the window; whole again where it is so already.
    pub fn zoom_to_part(&mut self, part: Rect, seen: Option<Rect>) {
        let Some(map) = self.map.as_ref().filter(|_| !self.scene).map(|m| m.map) else {
            return;
        };
        let to = View::filled(part, seen.unwrap_or(map), map);
        if self.wanted().is_near(to) {
            self.whole();
        } else {
            self.put(to);
            self.pace = BY_ITSELF;
        }
    }

    /// Has a controller at it (`gamepad.rs`): so much of the wheel's way larger about a place of the table,
    /// and the window moved so far over the map as it is drawn.
    pub fn steer(&mut self, lines: f32, about: Vec2, over: Vec2) {
        if let Some(map) = self.map.as_ref().filter(|_| !self.scene).map(|m| m.map) {
            let to = self.wanted();
            let to = to.zoomed(ZOOM_PER_LINE.powf(lines), about, map);
            self.put(to.slid(-over, map));
        }
    }

    /// Held in the player's hands and pulled so: about a place of the table, and over it.
    #[cfg(any(feature = "vr", test))]
    pub fn pull(&mut self, pulled: hands::Pulled, about: Vec2) {
        if let Some(map) = self.map.as_ref().filter(|_| !self.scene).map(|m| m.map) {
            let to = self.wanted().zoomed(pulled.by, about, map);
            self.put_at_once(to.slid(pulled.slide, map));
        }
    }

    /// In the hand, it does not lag behind it: only on its way from somewhere else.
    fn put_at_once(&mut self, view: View) {
        let there = self.now.is_near(self.wanted());
        self.put(view);
        if there {
            self.now = self.own;
        }
    }

    /// The globe that hangs over it, as it does now.
    pub fn globe(&self) -> Option<Globe<'_>> {
        let hung = self.map.as_ref()?.globe.as_ref()?;
        let now = self.hangs.unwrap_or_else(|| hung.hangs());
        Some(Globe { hung, now })
    }

    /// Whether nobody has said yet how it hangs.
    pub fn is_globe_new(&self) -> bool {
        self.hangs.is_none()
    }

    pub fn hang_globe(&mut self, now: Hangs) {
        self.hangs = Some(now);
    }

    /// Whether a place in the world is on that globe, or on what stands there.
    pub fn is_on_globe(&self, at: Vec3) -> bool {
        self.off_globe(at).is_some()
    }

    /// Where on the board as it lies whole a place in the world is that is on the globe.
    fn off_globe(&self, at: Vec3) -> Option<Vec3> {
        self.globe()?.flat(at)
    }

    /// The window it is seen in, and how high it lies.
    pub fn window(&self) -> Option<(Rect, f32)> {
        self.map.as_ref().map(|m| (m.map, m.ground))
    }

    /// Has these places of the board as it lies whole (each with how wide round it is to be seen) in the
    /// window, moving the map for a while if they are not, and says where on the table they come to be,
    /// and how wide; the player's hand on the map, or [`MapZoom::back`], ends that. Of the globe over it, all is
    /// to be seen.
    pub fn brings(&mut self, places: Vec<(Vec3, f32)>) -> Vec<(Vec3, f32)> {
        let Some(map) = self.map.as_ref().map(|m| m.map) else {
            return places;
        };
        // What is on the globe is seen however the map lies.
        let hangs = |at: Vec3| self.globe().is_some_and(|g| g.hung.holds(at) >= 1.0);
        let on_map = places.iter().filter(|(p, _)| !hangs(*p));
        let round = on_map.clone().map(|(_, r)| *r).fold(0.0, f32::max);
        let at: Vec<Vec2> = on_map.map(|(p, _)| p.xz()).collect();
        let was = self.wanted();
        let to = match at.is_empty() {
            true => was,
            false => was.showing(&at, round, map),
        };
        let found = places
            .into_iter()
            .map(|(at, wide)| {
                let globe = self.globe().filter(|_| hangs(at));
                globe.map_or((self.stands(at, to), wide * to.scale), |g| g.all())
            })
            .collect();
        if to != was {
            (self.shows, self.pace) = (Some(to), BY_ITSELF);
        }
        found
    }

    /// Back to how the player had it.
    pub fn back(&mut self) {
        if self.shows.take().is_some() {
            self.pace = BY_ITSELF;
        }
    }

    fn placed(&self, view: View) -> Transform {
        let ground = self.map.as_ref().map_or(0.0, |m| m.ground);
        Transform {
            // What lies in the map's plane stays in it.
            translation: Vec3::new(view.shift.x, ground * (1.0 - view.scale), view.shift.y),
            scale: Vec3::splat(view.scale),
            ..default()
        }
    }

    /// Where on the table a place of the board, in its own metres, is on a map seen so: over the ground
    /// there as many times higher as the map is larger, the ground itself as high as ever.
    fn stands(&self, at: Vec3, view: View) -> Vec3 {
        let high = self.map.as_ref().map_or(0.0, |m| m.raised.at(at.xz()));
        let down = Vec3::Y * raised::lower(high, view.scale);
        let on_map = self.placed(view).transform_point(at - down);
        self.globe().map_or(on_map, |globe| {
            let round = globe.wraps(Transform::from_translation(at));
            on_map.lerp(round.translation, globe.hung.holds(at))
        })
    }

    /// Where on the board, in its own metres, a place of the table is.
    pub fn to_map(&self, at: Vec3) -> Vec3 {
        if let Some(at) = self.off_globe(at) {
            return at;
        }
        let on = self.to_root(at);
        let high = self.map.as_ref().map_or(0.0, |m| m.raised.at(on.xz()));
        on + Vec3::Y * raised::lower(high, self.drawn.scale)
    }

    /// Where a place of the table is in the board's root, for what hangs from that and stands on nothing (a
    /// piece held in the hand): [`MapZoom::to_map`] but for the ground's height there.
    pub fn to_root(&self, at: Vec3) -> Vec3 {
        if let Some(at) = self.off_globe(at) {
            return at;
        }
        let root = self.placed(self.drawn);
        (at - root.translation) / root.scale
    }

    /// Where on the table a place of the board, in its own metres, is.
    pub fn on_table(&self, at: Vec3) -> Vec3 {
        self.stands(at, self.drawn)
    }

    /// Whether a place of the table is over the map, and so nowhere the map's window does not show.
    pub fn is_seen(&self, at: Vec3) -> bool {
        let Some(map) = self.map.as_ref().filter(|_| !self.drawn.is_whole()) else {
            return true;
        };
        map.map.contains(at.xz()) || self.is_on_globe(at)
    }

    /// Where on the table something of the map is that was at this place of it when the map was drawn as it
    /// `was`; none once that is past the window's edge. What stands beside the map stays where it is.
    pub fn carried(&self, at: Vec3, was: View) -> Option<Vec3> {
        let Some(map) = self.map.as_ref().filter(|_| was != self.drawn) else {
            return Some(at);
        };
        if !map.map.contains(at.xz()) || self.is_on_globe(at) {
            return Some(at);
        }
        let place = was.on_map(at.xz());
        let high = map.raised.at(place);
        // How high over the ground there, which is as high as ever.
        let over = (at.y - map.ground - high) / was.scale * self.drawn.scale;
        let to = self.drawn.on_table(place);
        let there = map.map.contains(to);
        there.then(|| Vec3::new(to.x, map.ground + high + over, to.y))
    }

    /// How the map is drawn.
    pub fn drawn(&self) -> View {
        self.drawn
    }

    /// The window as a shader is told of it, for what fades on the way to its sides.
    pub fn edge(&self) -> Edge {
        self.map
            .as_ref()
            .map_or(Edge::NONE, |m| Edge::of(self.drawn, m.map))
    }

    /// The player has it whole again.
    pub fn whole(&mut self) {
        (self.own, self.shows, self.pace) = (View::WHOLE, None, BY_ITSELF);
    }

    #[cfg(test)]
    pub fn of(map: Zooms) -> Self {
        Self {
            map: Some(map),
            pace: BY_HAND,
            ..default()
        }
    }

    #[cfg(test)]
    pub fn at_once(&mut self) {
        self.now = self.goal();
    }

    #[cfg(test)]
    pub fn now(&self) -> View {
        self.now
    }
}

/// The player's mouse on the map, while Ctrl is held: the wheel zooms it about the place pointed at, and
/// the middle button held moves it, the place taken hold of staying under the pointer until the button is
/// let go (Ctrl or not, or the camera would take over in the middle of it).
fn mouse(
    mut zoom: ResMut<MapZoom>,
    (keys, buttons): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    scroll: Res<AccumulatedMouseScroll>,
    pointer: PointerOverUi,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    (menu, free): (
        Option<Res<crate::escape_menu::EscapeMenu>>,
        Option<Res<FreeCamera>>,
    ),
) {
    let zoom = zoom.bypass_change_detection();
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let free = !crate::escape_menu::closed(menu.as_deref()) || free.is_some_and(|f| f.flies());
    let holds = zoom.held.is_some() && buttons.pressed(MouseButton::Middle);
    zoom.mouse = zoom.map.is_some() && !free && (ctrl || holds);
    if !holds || !zoom.mouse || !zoom.zooms() {
        zoom.held = None;
    }
    if !zoom.mouse || !zoom.zooms() {
        return;
    }
    let Some((window, ground)) = zoom.window() else {
        return;
    };
    // Where the pointer is in the map's plane.
    let at = (|| {
        let cursor = windows.single().ok()?.cursor_position()?;
        let (camera, eye) = cameras.iter().find(|(c, _)| c.is_active)?;
        let ray = camera.viewport_to_world(eye, cursor).ok()?;
        let along = (ground - ray.origin.y) / ray.direction.y;
        (along.is_finite() && along > 0.0).then(|| (ray.origin + *ray.direction * along).xz())
    })();
    let Some(at) = at else {
        return;
    };
    let over_ui = pointer.is_over_ui();
    if ctrl && !over_ui && buttons.just_pressed(MouseButton::Middle) {
        zoom.held = Some(zoom.now.on_map(at.clamp(window.min, window.max)));
    }
    let lines = match scroll.unit {
        _ if over_ui || !ctrl => 0.0,
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_LINE,
    };
    if lines != 0.0 {
        zoom.zoom(ZOOM_PER_LINE.powf(lines), at);
        // Taken hold of, it goes on being held where the pointer is now.
        zoom.held = zoom.held.map(|_| zoom.wanted().on_map(at));
    } else if let Some(held) = zoom.held {
        let to = zoom.wanted();
        let by = at - to.on_table(held);
        zoom.put_at_once(to.slid(by, window));
    }
}

/// Whether a mesh, lying as the board does, can be cut off at a window's edge.
#[cfg(test)]
pub fn can_cut(mesh: &Mesh, window: Rect, solid: Option<&Solid>) -> bool {
    cut::cut(mesh, &Affine3A::IDENTITY, window, solid, 1.0).is_some()
}

/// Moves the map on to where it is going, and lays the board's root, and what is beside the map, by it.
fn settle(
    mut zoom: ResMut<MapZoom>,
    time: Res<Time>,
    mut roots: Query<(&BoardRoot, &Zooms, &mut Transform, &Children), Without<Beside>>,
    mut besides: Query<&mut Transform, With<Beside>>,
    (scenes, rites, awakening): (Query<&Rising>, Query<&Rite>, Option<Res<Awakening>>),
    mut room: Local<String>,
) {
    let zoom = zoom.bypass_change_detection();
    let Ok((board, map, mut root, children)) = roots.single_mut() else {
        *zoom = MapZoom::default();
        room.clear();
        return;
    };
    if *room != board.room() {
        *room = board.room().to_string();
        *zoom = MapZoom::default();
    }
    if zoom.map.as_ref().map(|m| &m.globe) != Some(&map.globe) {
        zoom.hangs = None;
    }
    zoom.map = Some(map.clone());
    let staged = awakening.and_then(|a| a.view());
    let scene =
        staged.is_some() || scenes.iter().any(Rising::plays) || rites.iter().any(Rite::plays);
    if (scene, staged) != (zoom.scene, zoom.staged) {
        // One that is not staged has begun already.
        let begun = scene && staged.is_none() && zoom.staged.is_none();
        zoom.pace = if begun { BY_HAND } else { BY_ITSELF };
        (zoom.scene, zoom.staged) = (scene, staged);
    }
    let to = zoom.goal();
    if zoom.now != to {
        let part = 1.0 - (-zoom.pace * time.delta_secs()).exp();
        let next = zoom.now.towards(to, part);
        zoom.now = if next.is_near(to) { to } else { next };
    }
    zoom.drawn = zoom.now;
    let now = zoom.placed(zoom.now);
    root.set_if_neq(now);
    let back = Transform {
        translation: -now.translation / now.scale,
        scale: now.scale.recip(),
        ..default()
    };
    for child in children {
        if let Ok(mut beside) = besides.get_mut(*child) {
            beside.set_if_neq(back);
        }
    }
}

/// A sheet of the ground that is seen in part: what it is whole, the mesh of what is left of it, and what
/// that was cut by: the window, how large the map was drawn, how the sheet lies on the map, and the
/// rectangle it takes there (none for one that cannot be cut).
#[derive(Component, Debug)]
pub struct Cut {
    whole: Handle<Mesh>,
    left: Option<Handle<Mesh>>,
    seen: Rect,
    scale: f32,
    at: Affine3A,
    lies: Option<Rect>,
}

impl Cut {
    /// All of the sheet, for whoever lays another over it.
    pub fn whole(&self) -> &Handle<Mesh> {
        &self.whole
    }
}

/// Whether a sheet that takes `lies` is wholly in the window (all of it is left) or wholly out of it (none
/// is); neither for one that lies across its edge.
fn wholly(lies: Rect, window: Rect) -> Option<bool> {
    let apart = lies.max.x <= window.min.x
        || lies.min.x >= window.max.x
        || lies.max.y <= window.min.y
        || lies.min.y >= window.max.y;
    let inside = window.contains(lies.min) && window.contains(lies.max);
    if apart {
        Some(false)
    } else {
        inside.then_some(true)
    }
}

/// Cuts the ground to what of the map is seen, each sheet again only as what is left of it changes, and puts
/// the whole of it back as the map is seen whole; one that is [`Shaped`] is made for the map's size first. A
/// map has a hundred sheets and more, and is cut at every frame it moves in, so they are cut side by side.
#[allow(clippy::type_complexity)]
fn cut_ground(
    mut commands: Commands,
    zoom: Res<MapZoom>,
    roots: Query<&Children, (With<BoardRoot>, With<Zooms>)>,
    ground: Query<(), With<Ground>>,
    nodes: Query<(&Transform, Option<&Children>)>,
    mut sheets: Query<(
        Entity,
        &mut Mesh3d,
        Option<&mut Cut>,
        Option<&Solid>,
        Option<&Shaped>,
    )>,
    meshes: Option<ResMut<Assets<Mesh>>>,
) {
    let (Ok(children), Some(map), Some(mut meshes)) = (roots.single(), &zoom.map, meshes) else {
        return;
    };
    if zoom.now.is_whole() {
        for (entity, mut mesh, cut, ..) in &mut sheets {
            if let Some(cut) = cut {
                if cut.left.as_ref() == Some(&mesh.0) {
                    mesh.0 = cut.whole.clone();
                }
                commands.entity(entity).remove::<Cut>();
            }
        }
        return;
    }
    let (seen, scale) = (zoom.now.seen(map.map), zoom.now.scale);
    let mut to_cut: Vec<(Entity, Cut)> = Vec::new();
    let mut left: Vec<(Entity, Affine3A)> = children
        .iter()
        .filter(|c| ground.contains(*c))
        .map(|c| (c, Affine3A::IDENTITY))
        .collect();
    while let Some((entity, under)) = left.pop() {
        let Ok((lies, children)) = nodes.get(entity) else {
            continue;
        };
        let at = under * lies.compute_affine();
        left.extend(children.into_iter().flatten().map(|c| (*c, at)));
        let Ok((_, mesh, had, _, shaped)) = sheets.get_mut(entity) else {
            continue;
        };
        // What it is whole: what it was, unless it has been given another since.
        let had = had.filter(|c| c.left.as_ref() == Some(&mesh.0) || c.whole == mesh.0);
        let (whole, left, lies) = match had {
            Some(mut cut) if cut.at == at => {
                let was = cut.lies.and_then(|lies| wholly(lies, cut.seen));
                let is = cut.lies.and_then(|lies| wholly(lies, seen));
                // One made for the map's size is another at each, wherever any of it is seen.
                let same = shaped.is_none() || cut.scale == scale;
                let still = is.is_some() && is == was && (same || is == Some(false));
                if (cut.seen == seen && same) || still {
                    cut.seen = seen;
                    continue;
                }
                (cut.whole.clone(), cut.left.clone(), cut.lies)
            }
            cut => {
                let (whole, left) = cut.map_or_else(
                    || (mesh.0.clone(), None),
                    |cut| (cut.whole.clone(), cut.left.clone()),
                );
                // One not read yet is looked at again.
                let Some(from) = meshes.get(&whole) else {
                    continue;
                };
                let lies = cut::bounds(from, &at);
                (whole, left, lies)
            }
        };
        let cut = Cut {
            whole,
            left,
            seen,
            scale,
            at,
            lies,
        };
        to_cut.push((entity, cut));
    }
    if to_cut.is_empty() {
        return;
    }
    let parts = ComputeTaskPool::get_or_init(TaskPool::default).scope(|pool| {
        for (entity, sheet) in &to_cut {
            let from = meshes.get(&sheet.whole);
            let (solid, shaped) = sheets
                .get(*entity)
                .map_or((None, None), |(.., solid, shaped)| (solid, shaped));
            pool.spawn(async move {
                let from = from?;
                let Some(shaped) = shaped else {
                    return cut::cut(from, &sheet.at, seen, solid, scale);
                };
                let Some(made) = shaped.at(scale) else {
                    return cut::nothing(from).map(|m| cut::Left::Part(Box::new(m)));
                };
                Some(match cut::cut(&made, &sheet.at, seen, solid, scale) {
                    Some(part @ cut::Left::Part(_)) => part,
                    _ => cut::Left::Part(Box::new(made)),
                })
            });
        }
    });
    for ((entity, mut cut), part) in to_cut.into_iter().zip(parts) {
        let Ok((_, mut mesh, had, ..)) = sheets.get_mut(entity) else {
            continue;
        };
        let shown = match part {
            Some(cut::Left::Part(part)) => match &cut.left {
                Some(left) => {
                    let _ = meshes.insert(left, *part);
                    left.clone()
                }
                None => cut.left.insert(meshes.add(*part)).clone(),
            },
            Some(cut::Left::Whole) | None => cut.whole.clone(),
        };
        if mesh.0 != shown {
            mesh.0 = shown;
        }
        match had {
            Some(mut had) => *had = cut,
            None => {
                commands.entity(entity).insert(cut);
            }
        }
    }
}

/// How something on the map stands but for the map's size, while it is drawn otherwise for that; and, of a
/// figure, how high the ground is taken to be under it (none before it was first looked at).
#[derive(Component, Debug, Default)]
pub(crate) struct Fitted {
    own: Option<Transform>,
    high: Option<f32>,
}

impl Fitted {
    /// How it stands on the board as it lies whole, where it is drawn otherwise now.
    pub(crate) fn own(&self) -> Option<Transform> {
        self.own
    }
}

/// How fast a figure that nothing says the way of comes down, or up, to ground of another height as it goes
/// over an area's edge: as [`BY_HAND`].
const OVER_EDGE: f32 = 14.0;

/// How wide round its foot a figure is taken to be that does not say, in metres; and of how wide it is, how
/// much stands in the window at least before it is drawn smaller.
const WIDE: f32 = 0.012;
const STANDS_IN: f32 = 0.6;
/// How far past the window's edge the last of a figure is gone, in metres of the table.
const GONE: f32 = 0.003;
/// The smallest one is drawn: too small to see or to be clicked.
const LEAST: f32 = 1e-4;

/// How large a figure is drawn that stands at `foot` and is `wide` round it (in the map's metres), against
/// its own size: smaller as it comes to an edge of the window that the map goes on past, and nothing past
/// that. At the map's own edge it stands as it does on the whole map.
fn drawn(view: View, map: Rect, foot: Vec2, wide: f32) -> f32 {
    if view.is_whole() {
        return 1.0;
    }
    let seen = view.seen(map);
    // Each side: how far within the window it stands, and how much of the map is past that side.
    let sides = [
        (foot.x - seen.min.x, seen.min.x - map.min.x),
        (seen.max.x - foot.x, map.max.x - seen.max.x),
        (foot.y - seen.min.y, seen.min.y - map.min.y),
        (seen.max.y - foot.y, map.max.y - seen.max.y),
    ];
    let wants = (wide * STANDS_IN * view.scale).max(1e-4);
    sides
        .into_iter()
        .map(|(within, past)| {
            let (within, past) = (within * view.scale, (past * view.scale).max(0.0));
            let lets = (wants - past).max(0.0);
            // On the map's own edge, or a little over it, a piece is where the game has it.
            if past < 1e-5 {
                return 1.0;
            }
            ((within + lets) / wants).clamp(0.0, 1.0) * (1.0 + within / GONE).clamp(0.0, 1.0)
        })
        .fold(1.0, f32::min)
        .max(LEAST)
}

/// What says how high the ground is under a figure: the position it is at, the way it is carried, or the
/// height it comes to rest at; or that it is in the player's hand, over the plane the map lies in.
type StandsAt = (
    Option<&'static PieceAt>,
    Option<&'static BadgeAt>,
    Option<&'static Rising>,
    Option<&'static Landmark>,
    Option<&'static Traveller>,
    Option<&'static RestsOn>,
    Has<Held>,
);

/// What stands on the map or lies there: anything on the root but these.
type OnMap = (Without<Beside>, Without<Zooms>);

/// Draws what is on the map as its size has it: the ground no higher on the table than ever, each figure on
/// the ground it stands on, and smaller as it comes to the window's edge.
#[allow(clippy::type_complexity)]
pub(crate) fn fit(
    mut commands: Commands,
    zoom: Res<MapZoom>,
    time: Res<Time>,
    roots: Query<&Children, (With<BoardRoot>, With<Zooms>)>,
    mut all: Query<
        (
            &mut Transform,
            Option<&mut Fitted>,
            Option<&GoesWith>,
            Option<&Aabb>,
            StandsAt,
            (Has<Ground>, Has<Aloft>),
        ),
        OnMap,
    >,
) {
    let (Ok(children), Some(map)) = (roots.single(), &zoom.map) else {
        return;
    };
    if zoom.now.is_whole() {
        return;
    }
    let scale = zoom.now.scale;
    let part = 1.0 - (-OVER_EDGE * time.delta_secs()).exp();
    // Of each figure: where its foot is, how high the ground is taken to be there, and how large it is drawn.
    let mut stand: HashMap<Entity, (Vec3, f32, f32)> = HashMap::new();
    for child in children {
        let Ok((
            at,
            was,
            None,
            size,
            (piece, badge, scene, landmark, carried, rests, held),
            (false, _),
        )) = all.get(*child)
        else {
            continue;
        };
        let foot = at.translation;
        let position = piece
            .map(|p| &p.cell)
            .or(badge.map(|b| &b.cell))
            .or(scene.map(|s| &s.cell))
            .or(landmark.map(|l| &l.cell));
        let to = match (carried, position) {
            _ if held => 0.0,
            (Some(way), _) => {
                let (from, to) = (way.from.translation.xz(), way.to.translation.xz());
                map.raised.between(from, to, foot.xz())
            }
            (None, Some(position)) => map.raised.under(position, foot.xz()),
            (None, None) => rests.map_or_else(|| map.raised.at(foot.xz()), |r| r.0),
        };
        let from = was.and_then(|f| f.high).unwrap_or(to);
        let next = from.lerp(to, part);
        let high = if (next - to).abs() < 1e-5 { to } else { next };
        if held || scene.is_some() {
            // Nothing at the window's edge makes it smaller in the player's hand, nor a scene, which keeps
            // to its area.
            stand.insert(*child, (foot, high, 1.0));
            continue;
        }
        let wide = size.map_or(WIDE, |s| {
            let reach = s.center.abs() + s.half_extents;
            reach.x.max(reach.z) * at.scale.x.max(at.scale.z)
        });
        stand.insert(
            *child,
            (foot, high, drawn(zoom.now, map.map, foot.xz(), wide)),
        );
    }
    for child in children {
        let Ok((mut at, fitted, with, _, _, (is_ground, aloft))) = all.get_mut(*child) else {
            continue;
        };
        let own = *at;
        let mut high = None;
        let now = if is_ground {
            if aloft {
                continue;
            }
            raised::flat(own, map.ground, scale)
        } else {
            let Some((foot, under, by)) = stand.get(&with.map_or(*child, |w| w.0)).copied() else {
                continue;
            };
            high = Some(under);
            let mut now = own;
            now.translation = foot + (own.translation - foot) * by;
            now.translation.y -= raised::lower(under, scale);
            now.scale = own.scale * by;
            now
        };
        let changed = now != own;
        if changed {
            *at = now;
        }
        let own = changed.then_some(own);
        match fitted {
            Some(mut fitted) => *fitted = Fitted { own, high },
            None if own.is_some() || high.is_some() => {
                commands.entity(*child).insert(Fitted { own, high });
            }
            None => {}
        }
    }
}

/// Puts back how each stands, before anything reads where it is.
pub(crate) fn unfit(mut on_map: Query<(&mut Transform, &mut Fitted)>) {
    for (mut at, mut fitted) in &mut on_map {
        if fitted.own.is_some()
            && let Some(own) = fitted.own.take()
        {
            *at = own;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::mouse::MouseScrollUnit;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const MAP: Rect = Rect {
        min: Vec2::new(-0.4, -0.2),
        max: Vec2::new(0.4, 0.2),
    };
    const GROUND: f32 = 0.02;

    /// The board's root, what is beside its map, a sheet of the map and what lies on that, and a figure
    /// with its number.
    struct Laid {
        root: Entity,
        beside: Entity,
        sheet: Entity,
        on_it: Entity,
        figure: Entity,
        number: Entity,
    }

    /// A hill 12 mm high, its middle 0.1 to the left of the map's.
    fn raised() -> Raised {
        let hill = Rect::from_center_half_size(Vec2::new(-0.1, 0.0), Vec2::splat(0.03));
        let round = [
            hill.min,
            Vec2::new(hill.max.x, hill.min.y),
            hill.max,
            Vec2::new(hill.min.x, hill.max.y),
        ];
        Raised::new([("hill".to_string(), vec![round.to_vec()], HIGH)])
    }
    const HIGH: f32 = 0.012;

    fn app(at: Vec3) -> (App, Laid) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .init_resource::<MapZoom>()
        .add_systems(First, unfit)
        .add_systems(
            PostUpdate,
            (settle, cut_ground, fit)
                .chain()
                .before(TransformSystems::Propagate),
        );
        let world = app.world_mut();
        let sheet = |size: Vec2| Mesh::from(Rectangle::from_size(size));
        let (whole, small) = {
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            (
                meshes.add(sheet(MAP.size())),
                meshes.add(sheet(Vec2::splat(0.1))),
            )
        };
        // Lying down.
        let lies = Transform::from_xyz(0.0, GROUND, 0.0)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        let root = world
            .spawn((
                BoardRoot::default(),
                Zooms {
                    map: MAP,
                    ground: GROUND,
                    sunk: 0.02,
                    raised: raised(),
                    globe: None,
                },
                Transform::default(),
            ))
            .id();
        let beside = world
            .spawn((Beside, Transform::default(), ChildOf(root)))
            .id();
        let sheet = world
            .spawn((Mesh3d(whole), lies, Ground, ChildOf(root)))
            .id();
        let on_it = world
            .spawn((
                Mesh3d(small),
                Transform::from_xyz(0.35, 0.0, 0.001),
                ChildOf(sheet),
            ))
            .id();
        let figure = world
            .spawn((Transform::from_translation(at), ChildOf(root)))
            .id();
        let number = world
            .spawn((
                Transform::from_translation(at + Vec3::Y * 0.04),
                GoesWith(figure),
                ChildOf(root),
            ))
            .id();
        app.update();
        let laid = Laid {
            root,
            beside,
            sheet,
            on_it,
            figure,
            number,
        };
        (app, laid)
    }

    fn zoom_to(app: &mut App, by: f32, about: Vec2) {
        app.world_mut().resource_mut::<MapZoom>().zoom(by, about);
        for _ in 0..90 {
            app.update();
        }
    }

    fn at(app: &App, entity: Entity) -> GlobalTransform {
        *app.world().get::<GlobalTransform>(entity).unwrap()
    }

    /// How far each way what is drawn of a sheet reaches, on the table.
    fn reaches(app: &App, entity: Entity) -> Option<Rect> {
        let mesh = &app.world().get::<Mesh3d>(entity).unwrap().0;
        let mesh = app.world().resource::<Assets<Mesh>>().get(mesh).unwrap();
        cut::bounds(mesh, &at(app, entity).affine())
            .filter(|r| r.width() > 1e-6 && r.height() > 1e-6)
    }

    fn same(a: Rect, b: Rect) -> bool {
        a.min.distance(b.min) < 1e-4 && a.max.distance(b.max) < 1e-4
    }

    /// A globe over the map is where it is, and as large, however that is drawn; a place on it is one of the
    /// board's and back, turned as it is.
    #[test]
    fn a_globe_over_the_map_is_taken_to_the_board_and_back() {
        let globe = Hung {
            cell: "pond".into(),
            flat: Vec3::new(0.2, 0.55, 0.0),
            middle: Vec3::new(0.2, 0.2, 0.0),
            radius: 0.05,
        };
        let mut zoom = MapZoom::of(Zooms {
            map: MAP,
            ground: GROUND,
            sunk: 0.02,
            raised: raised(),
            globe: Some(globe.clone()),
        });
        assert!(zoom.is_globe_new());
        assert_eq!(zoom.globe().unwrap().now, globe.hangs());
        // Put elsewhere, turned and drawn larger.
        zoom.hang_globe(Hangs {
            middle: Vec3::new(-0.1, 0.3, 0.1),
            turned: Quat::from_rotation_z(0.8),
            size: 1.5,
        });
        let there = globe.flat + Vec3::new(0.03, 0.0, -0.05);
        let drawn = (zoom.globe().unwrap()).wraps(Transform::from_translation(there));
        assert!((drawn.translation.distance(Vec3::new(-0.1, 0.3, 0.1)) - 0.075).abs() < 1e-5);
        for zoomed in [false, true] {
            if zoomed {
                zoom.zoom(3.0, MAP.min);
                zoom.at_once();
            }
            assert!(zoom.is_on_globe(drawn.translation));
            assert!(zoom.to_map(drawn.translation).distance(there) < 1e-5);
            assert!(zoom.on_table(there).distance(drawn.translation) < 1e-5);
            assert!(zoom.is_seen(there));
        }
        // What is looked at there leaves the map as the player has it.
        let own = zoom.goal();
        let brought = zoom.brings(vec![(there, 0.02)]);
        assert_eq!(zoom.goal(), own);
        // All of the ball is, whatever of it is asked for.
        let (at, wide) = brought[0];
        let globe = zoom.globe().unwrap();
        assert!(wide - at.distance(globe.now.middle) > globe.radius());
        // A place on the board is as it would be with no globe.
        let at = Vec3::new(0.0, GROUND, 0.05);
        assert!(!zoom.is_on_globe(at));
        assert!(zoom.to_map(zoom.on_table(at)).distance(at) < 1e-5);
    }

    #[test]
    fn a_stage_has_the_map_as_it_wants_it_and_gives_it_back_as_the_player_had_it() {
        use crate::awakening::Stage;
        let (mut app, laid) = app(Vec3::new(0.3, GROUND, 0.15));
        zoom_to(&mut app, 2.0, Vec2::new(0.2, 0.1));
        let own = app.world().resource::<MapZoom>().now();
        let hill = Rect::from_center_half_size(Vec2::new(-0.1, 0.0), Vec2::splat(0.03));
        let view = View::filled(hill, MAP, MAP);
        assert!(view.scale > own.scale);
        let rising = Rising::new(
            "hill".into(),
            0.02,
            0.07,
            crate::sea::Element::Sea(default()),
            1,
        );
        let staged = crate::awakening::Staged {
            lead: 1.0,
            view,
            ..default()
        };
        let foot = Vec3::new(-0.1, GROUND + HIGH, 0.0);
        let scene = rising.on(staged);
        let on = (scene.lies(foot), scene, ChildOf(laid.root));
        let scene = app.world_mut().spawn(on).id();
        let mut stage = Stage::for_test(1, default());
        stage.view = Some(view);
        app.insert_resource(Awakening::of(stage));
        for _ in 0..200 {
            app.update();
        }
        assert_eq!(app.world().resource::<MapZoom>().now(), view);
        // The scene is in the table's metres there, on the ground, which is as high as ever.
        let there = at(&app, scene).compute_transform();
        assert!((there.scale - Vec3::ONE).length() < 1e-4, "{there:?}");
        let on = view.on_table(foot.xz());
        assert!(there.translation.distance(Vec3::new(on.x, foot.y, on.y)) < 1e-4);
        // The player's hand does nothing to it meanwhile.
        let mut zoom = app.world_mut().resource_mut::<MapZoom>();
        assert!(!zoom.zooms());
        zoom.zoom(0.1, Vec2::ZERO);

        app.world_mut().entity_mut(scene).despawn();
        app.insert_resource(Awakening::default());
        for _ in 0..200 {
            app.update();
        }
        assert_eq!(app.world().resource::<MapZoom>().now(), own);
    }

    #[test]
    fn a_zoomed_map_is_seen_in_its_window_alone_and_all_beside_it_stays() {
        let (mut app, laid) = app(Vec3::new(0.0, GROUND, 0.0));
        let before = app.world().get::<Mesh3d>(laid.sheet).unwrap().0.clone();
        zoom_to(&mut app, 2.0, Vec2::ZERO);
        let root = at(&app, laid.root);
        assert!((root.scale() - Vec3::splat(2.0)).length() < 1e-4);
        assert!(
            at(&app, laid.beside)
                .affine()
                .abs_diff_eq(Affine3A::IDENTITY, 1e-5)
        );
        let seen = reaches(&app, laid.sheet).unwrap();
        assert!(same(seen, MAP), "{seen:?}");
        assert!(reaches(&app, laid.on_it).is_none(), "past the edge");
        // The figure stands where it stood, twice as large, on the map's own plane.
        let figure = at(&app, laid.figure);
        assert!(figure.translation().distance(Vec3::Y * GROUND) < 1e-5);
        assert!((figure.scale().x - 2.0).abs() < 1e-3);
        // Zoomed at the edge, what lies there is seen, cut there.
        zoom_to(&mut app, 0.1, Vec2::ZERO);
        zoom_to(&mut app, 2.0, Vec2::new(0.4, 0.0));
        let seen = reaches(&app, laid.on_it).unwrap();
        assert!(
            MAP.contains(seen.min) && seen.max.x <= 0.4 + 1e-5,
            "{seen:?}"
        );
        // Whole again, everything is what it was.
        zoom_to(&mut app, 0.1, Vec2::ZERO);
        assert_eq!(app.world().get::<Mesh3d>(laid.sheet).unwrap().0, before);
        assert!(app.world().get::<Cut>(laid.sheet).is_none());
        assert_eq!(
            *app.world().get::<Transform>(laid.root).unwrap(),
            Transform::default()
        );
    }

    #[test]
    fn a_sheet_is_cut_again_only_where_the_windows_edge_crosses_it() {
        let window = Rect::new(-0.1, -0.1, 0.1, 0.1);
        let lies = |x: f32| Rect::from_center_half_size(Vec2::new(x, 0.0), Vec2::splat(0.02));
        assert_eq!(wholly(lies(0.0), window), Some(true));
        assert_eq!(wholly(lies(0.09), window), None);
        assert_eq!(wholly(lies(0.13), window), Some(false));
        assert_eq!(wholly(window.inflate(0.1), window), None, "all round it");

        // Out of the window as it goes on moving, then in it, a sheet is what it should be each time.
        let (mut app, laid) = app(Vec3::new(0.0, GROUND, 0.0));
        zoom_to(&mut app, 2.0, Vec2::ZERO);
        let left = app.world().get::<Mesh3d>(laid.on_it).unwrap().0.clone();
        zoom_to(&mut app, 1.2, Vec2::ZERO);
        assert_eq!(app.world().get::<Mesh3d>(laid.on_it).unwrap().0, left);
        assert!(reaches(&app, laid.on_it).is_none());
        zoom_to(&mut app, 0.1, Vec2::ZERO);
        zoom_to(&mut app, 1.3, MAP.max);
        assert!(reaches(&app, laid.on_it).is_some());
    }

    #[test]
    fn a_figure_shrinks_away_at_the_windows_edge_and_nobody_that_moves_it_knows() {
        let foot = Vec3::new(0.3, GROUND, 0.0);
        let (mut app, laid) = app(foot);
        zoom_to(&mut app, 2.0, Vec2::ZERO);
        assert!(at(&app, laid.figure).scale().x < 1e-3, "past the edge");
        let number = at(&app, laid.number);
        assert!(number.scale().x < 1e-3, "and its number with it");
        assert!(
            number
                .translation()
                .distance(at(&app, laid.figure).translation())
                < 1e-3
        );
        app.world_mut().run_system_once(unfit).unwrap();
        let own = *app.world().get::<Transform>(laid.figure).unwrap();
        assert_eq!(own, Transform::from_translation(foot));
        zoom_to(&mut app, 0.1, Vec2::ZERO);
        assert!(at(&app, laid.figure).translation().distance(foot) < 1e-5);
        assert_eq!(at(&app, laid.figure).scale(), Vec3::ONE);
    }

    #[test]
    fn an_area_is_no_higher_on_a_map_drawn_larger_and_what_stands_there_stands_on_it() {
        let foot = Vec3::new(-0.1, GROUND + HIGH, 0.0);
        let (mut app, laid) = app(foot);
        let world = app.world_mut();
        let block = world
            .spawn((
                Transform::from_xyz(0.0, GROUND + HIGH, 0.0),
                Ground,
                ChildOf(laid.root),
            ))
            .id();
        let hangs = world
            .spawn((Transform::from_xyz(-0.1, -HIGH, 0.0), ChildOf(block)))
            .id();
        for by in [1.5, 2.0] {
            zoom_to(&mut app, by, Vec2::new(-0.1, 0.0));
            let top = at(&app, block).translation().y;
            assert!((top - GROUND - HIGH).abs() < 1e-6, "{top}");
            assert!((at(&app, hangs).translation().y - GROUND).abs() < 1e-6);
            let figure = at(&app, laid.figure);
            assert!((figure.translation().y - top).abs() < 1e-6, "{figure:?}");
            // What is over it is as much higher as it is larger.
            let scale = app.world().resource::<MapZoom>().now().scale;
            let number = at(&app, laid.number).translation().y;
            assert!((number - top - 0.04 * scale).abs() < 1e-5, "{number}");
            // A place of the board is on the table where that is drawn, and back again.
            let zoom = app.world().resource::<MapZoom>();
            for over in [Vec3::ZERO, Vec3::Y * 0.03] {
                let there = zoom.on_table(foot + over);
                assert!((there.y - top - over.y * scale).abs() < 1e-5, "{there}");
                assert!(zoom.to_map(there).distance(foot + over) < 1e-5);
            }
        }
        app.world_mut().run_system_once(unfit).unwrap();
        let own = |e: Entity| *app.world().get::<Transform>(e).unwrap();
        assert_eq!(own(laid.figure), Transform::from_translation(foot));
        assert_eq!(own(block), Transform::from_xyz(0.0, GROUND + HIGH, 0.0));
    }

    #[test]
    fn what_goes_over_an_areas_edge_comes_down_with_it_and_not_in_a_jump() {
        let (mut app, laid) = app(Vec3::new(-0.1, GROUND + 0.03, 0.0));
        zoom_to(&mut app, 3.0, Vec2::new(-0.07, 0.0));
        let mut last = at(&app, laid.figure).translation().y;
        for i in 0..60 {
            // As whatever carries it finds it, within a frame.
            app.world_mut().run_system_once(unfit).unwrap();
            let mut place = app.world_mut().get_mut::<Transform>(laid.figure).unwrap();
            place.translation.x = -0.1 + 0.001 * i as f32;
            app.update();
            let now = at(&app, laid.figure).translation().y;
            assert!((now - last).abs() < 0.008, "{last} {now}");
            last = now;
        }
        for _ in 0..60 {
            app.update();
        }
        let now = at(&app, laid.figure).translation().y;
        assert!((now - GROUND - 0.09).abs() < 1e-5, "over the plane: {now}");
    }

    #[test]
    fn what_comes_to_rest_across_an_edge_lies_on_the_ground_it_was_laid_on() {
        // Its middle is just past the hill, which it lies on by a side.
        let foot = Vec3::new(-0.068, GROUND + HIGH + 0.005, 0.0);
        let (mut app, laid) = app(foot);
        let figure = laid.figure;
        app.world_mut().entity_mut(figure).insert(RestsOn(HIGH));
        zoom_to(&mut app, 2.0, Vec2::new(-0.068, 0.0));
        let now = at(&app, figure).translation().y;
        assert!((now - GROUND - HIGH - 0.01).abs() < 1e-5, "{now}");
    }

    #[test]
    fn a_place_chosen_goes_with_the_map_until_it_is_past_the_window() {
        let (mut app, _) = app(Vec3::new(-0.1, GROUND + HIGH, 0.0));
        let place = Vec3::new(-0.1, GROUND + HIGH, 0.0);
        let beside = Vec3::new(MAP.max.x + 0.1, 0.0, 0.0);
        zoom_to(&mut app, 2.0, Vec2::new(-0.1, 0.0));
        let zoom = app.world().resource::<MapZoom>();
        let there = zoom.carried(place, View::WHOLE).expect("in the window");
        assert!(there.distance(zoom.on_table(place)) < 1e-5);
        assert_eq!(zoom.carried(beside, View::WHOLE), Some(beside));
        let far = Vec3::new(MAP.max.x - 0.01, GROUND, 0.0);
        assert_eq!(zoom.carried(far, View::WHOLE), None);
        assert!(zoom.is_seen(there) && !zoom.is_seen(zoom.on_table(far)));
        // And back again as the map is.
        let was = zoom.drawn();
        zoom_to(&mut app, 0.05, Vec2::ZERO);
        let zoom = app.world().resource::<MapZoom>();
        assert!(zoom.carried(there, was).unwrap().distance(place) < 1e-5);
    }

    #[test]
    fn what_is_shaped_is_made_for_the_maps_size_and_is_itself_again_on_the_whole_map() {
        let (mut app, laid) = app(Vec3::new(0.0, GROUND, 0.0));
        // A sign 0.1 wide, as large on the table however large the map is.
        let sign = |scale: f32| Mesh::from(Rectangle::from_size(Vec2::splat(0.1 / scale)));
        let whole = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(sign(1.0));
        let on = Transform::from_xyz(-0.05, 0.0, 0.002);
        let gone = |scale: f32| (scale < 1.5).then(|| Mesh::from(Rectangle::from_length(0.02)));
        let [entity, gone] = [Shaped::by(move |s| Some(sign(s))), Shaped::by(gone)].map(|shaped| {
            let it = (Mesh3d(whole.clone()), on, shaped, ChildOf(laid.sheet));
            app.world_mut().spawn(it).id()
        });
        for by in [2.0, 1.5] {
            zoom_to(&mut app, by, Vec2::new(-0.05, 0.0));
            let wide = reaches(&app, entity).unwrap();
            assert!((wide.width() - 0.1).abs() < 1e-4, "{wide:?}");
            assert!(reaches(&app, gone).is_none());
        }
        zoom_to(&mut app, 0.05, Vec2::ZERO);
        for entity in [entity, gone] {
            assert_eq!(app.world().get::<Mesh3d>(entity).unwrap().0, whole);
        }
    }

    #[test]
    fn a_figure_at_the_maps_own_edge_stands_there_as_large_as_ever() {
        let view = View::WHOLE.zoomed(2.0, MAP.max, MAP);
        for at in [MAP.max, MAP.max + 0.004, MAP.max - 0.001] {
            assert_eq!(drawn(view, MAP, at, 0.02), 1.0);
        }
        // Never larger nor in a jump, on the way over an edge the map goes on past.
        let view = View::WHOLE.zoomed(3.0, Vec2::ZERO, MAP);
        let mut last = drawn(view, MAP, Vec2::ZERO, 0.02);
        assert_eq!(last, 1.0);
        for i in 0..2000 {
            let now = drawn(view, MAP, Vec2::new(i as f32 * 1e-4, 0.0), 0.02);
            assert!(now <= last && last - now < 0.06, "{last} {now}");
            last = now;
        }
        assert_eq!(last, LEAST);
        // Just begun to be zoomed, nothing at the edge has changed.
        let view = View::WHOLE.zoomed(1.002, Vec2::ZERO, MAP);
        assert!(drawn(view, MAP, MAP.max - 0.003, 0.02) > 0.9);
    }

    #[test]
    fn a_scene_has_the_whole_map_and_the_players_view_comes_back() {
        let mut zoom = MapZoom::of(Zooms {
            map: MAP,
            ground: GROUND,
            sunk: 0.02,
            raised: raised(),
            globe: None,
        });
        zoom.zoom(3.0, Vec2::new(0.1, 0.0));
        let own = zoom.goal();
        zoom.scene = true;
        assert!(zoom.goal().is_whole());
        zoom.zoom(1.5, Vec2::ZERO);
        zoom.scene = false;
        assert_eq!(zoom.goal(), own, "nor may it be zoomed meanwhile");
    }

    #[test]
    fn what_is_shown_is_brought_into_the_window_and_the_map_goes_back_after() {
        let mut zoom = MapZoom::of(Zooms {
            map: MAP,
            ground: GROUND,
            sunk: 0.02,
            raised: raised(),
            globe: None,
        });
        let far = (Vec3::new(0.3, GROUND, 0.1), 0.03);
        assert_eq!(zoom.brings(vec![far]), [far], "whole, all is seen");
        zoom.zoom(3.0, MAP.min);
        let own = zoom.goal();
        let brought = zoom.brings(vec![far]);
        assert!(MAP.contains(brought[0].0.xz()));
        assert!((brought[0].1 - 0.09).abs() < 1e-5, "as wide as it is drawn");
        zoom.at_once();
        zoom.drawn = zoom.now();
        assert!(zoom.to_map(brought[0].0).distance(far.0) < 1e-5);
        assert!(zoom.on_table(far.0).distance(brought[0].0) < 1e-5);
        zoom.back();
        assert_eq!(zoom.goal(), own);
        // The player's hand on it meanwhile keeps it.
        zoom.brings(vec![far]);
        zoom.zoom(1.1, Vec2::ZERO);
        let theirs = zoom.goal();
        zoom.back();
        assert_eq!(zoom.goal(), theirs);
    }

    #[test]
    fn it_is_zoomed_into_a_part_and_the_same_again_has_it_whole() {
        let mut zoom = MapZoom::of(Zooms {
            map: MAP,
            ground: GROUND,
            sunk: 0.02,
            raised: raised(),
            globe: None,
        });
        let part = Rect::from_center_size(Vec2::new(0.1, 0.05), Vec2::splat(0.08));
        zoom.zoom_to_part(part, None);
        let into = zoom.goal();
        assert!(into.scale > 2.0 && into.seen(MAP).contains(part.center()));
        assert!(
            !zoom.now().is_near(into),
            "it goes there by itself, seen on its way"
        );
        // Another part from there, the same as from the whole map.
        let other = Rect::from_center_size(Vec2::new(-0.2, 0.0), Vec2::splat(0.1));
        zoom.zoom_to_part(other, None);
        assert_ne!(zoom.goal(), into);
        zoom.zoom_to_part(part, None);
        assert_eq!(zoom.goal(), into);
        zoom.zoom_to_part(part, None);
        assert!(zoom.goal().is_whole());
        // Not while a scene has the map.
        zoom.scene = true;
        zoom.zoom_to_part(part, None);
        zoom.scene = false;
        assert!(zoom.goal().is_whole());
    }

    #[test]
    fn hands_that_hold_it_move_it_with_them() {
        let mut zoom = MapZoom::of(Zooms {
            map: MAP,
            ground: GROUND,
            sunk: 0.02,
            raised: raised(),
            globe: None,
        });
        zoom.zoom(2.0, Vec2::ZERO);
        zoom.at_once();
        let slide = Vec2::new(0.05, -0.02);
        zoom.pull(hands::Pulled { by: 1.0, slide }, Vec2::ZERO);
        assert!(zoom.now().shift.distance(slide) < 1e-6, "at once");
        zoom.pull(
            hands::Pulled {
                by: 1.5,
                slide: Vec2::ZERO,
            },
            Vec2::ZERO,
        );
        assert!((zoom.now().scale - 3.0).abs() < 1e-5);
    }

    /// A window with the camera right over the map, the pointer at `cursor` from its middle.
    fn mouse_app() -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(MapZoom::of(Zooms {
            map: MAP,
            ground: GROUND,
            sunk: 0.02,
            raised: raised(),
            globe: None,
        }))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<bevy::picking::hover::HoverMap>();
        let size = Vec2::new(1000.0, 1000.0);
        let mut window = Window {
            resolution: (1000, 1000).into(),
            ..default()
        };
        window.set_cursor_position(Some(size / 2.0));
        let window = app.world_mut().spawn((window, PrimaryWindow)).id();
        // A metre of the map's plane across the window.
        let eye = Transform::from_xyz(0.0, GROUND + 1.0, 0.0).looking_to(Vec3::NEG_Y, Vec3::NEG_Z);
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: size.as_uvec2(),
            scale_factor: 1.0,
        });
        // Depth runs from 1 at the eye to 0 five metres on.
        camera.computed.clip_from_view = Mat4::from_cols_array(&[
            2.0, 0.0, 0.0, 0.0, //
            0.0, 2.0, 0.0, 0.0, //
            0.0, 0.0, 0.2, 0.0, //
            0.0, 0.0, 1.0, 1.0,
        ]);
        app.world_mut().spawn((
            OrbitCamera::default(),
            camera,
            eye,
            GlobalTransform::from(eye),
        ));
        (app, window)
    }

    fn point(app: &mut App, window: Entity, at: Vec2) {
        let mut window = app.world_mut().get_mut::<Window>(window).unwrap();
        window.set_cursor_position(Some(Vec2::splat(500.0) + at * 1000.0));
    }

    fn step(app: &mut App) {
        app.world_mut().run_system_once(mouse).unwrap();
    }

    #[test]
    fn ctrl_and_the_wheel_zoom_about_the_pointer_and_the_wheel_alone_is_the_cameras() {
        let (mut app, window) = mouse_app();
        point(&mut app, window, Vec2::new(0.2, 0.1));
        *app.world_mut().resource_mut::<AccumulatedMouseScroll>() = AccumulatedMouseScroll {
            unit: MouseScrollUnit::Line,
            delta: Vec2::Y * 3.0,
        };
        step(&mut app);
        let zoom = app.world().resource::<MapZoom>();
        assert!(zoom.goal().is_whole() && !zoom.has_mouse());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ControlLeft);
        step(&mut app);
        let zoom = app.world().resource::<MapZoom>();
        assert!(zoom.has_mouse());
        let to = zoom.goal();
        assert!((to.scale - ZOOM_PER_LINE.powi(3)).abs() < 1e-4);
        let under = to.on_map(Vec2::new(0.2, 0.1));
        assert!(under.distance(Vec2::new(0.2, 0.1)) < 1e-4, "{under}");
        // And out again, to the whole of it and no further.
        app.world_mut()
            .resource_mut::<AccumulatedMouseScroll>()
            .delta = Vec2::Y * -9.0;
        step(&mut app);
        assert!(app.world().resource::<MapZoom>().goal().is_whole());
    }

    #[test]
    fn the_place_taken_hold_of_stays_under_the_pointer_until_the_button_is_let_go() {
        let (mut app, window) = mouse_app();
        {
            let mut zoom = app.world_mut().resource_mut::<MapZoom>();
            zoom.zoom(3.0, Vec2::ZERO);
            zoom.at_once();
        }
        let from = Vec2::new(0.1, 0.0);
        let held = app.world().resource::<MapZoom>().now().on_map(from);
        point(&mut app, window, from);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ControlRight);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Middle);
        step(&mut app);
        // Ctrl may be let go of: it is still held.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ControlRight);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        let to = Vec2::new(-0.05, 0.08);
        point(&mut app, window, to);
        step(&mut app);
        let zoom = app.world().resource::<MapZoom>();
        assert!(zoom.has_mouse());
        assert!(zoom.now().on_table(held).distance(to) < 1e-4, "at once");
        // Pulled far, the window is still covered.
        point(&mut app, window, Vec2::new(-0.49, 0.0));
        step(&mut app);
        let seen = app.world().resource::<MapZoom>().now().seen(MAP);
        assert!(seen.max.x <= MAP.max.x + 1e-5);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Middle);
        step(&mut app);
        assert!(!app.world().resource::<MapZoom>().has_mouse());
    }
}
