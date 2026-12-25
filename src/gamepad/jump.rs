//! What the player with a controller has chosen, and where the directional pad takes that: to the
//! next thing a click does something to, the way it is pushed. The interface's own (a button, a
//! field) are found here; the table's are what its modules say they are, each its own
//! (`cursor::Locate`), as they say what the pointer feels there. Nothing under a panel is gone
//! to, nor anything off the window; what has been scrolled out of a list is, and the list is
//! scrolled to it.
//!
//! **What is chosen is the thing itself ([`Thing`]) and not a place in the window**: the pointer,
//! which is not drawn, is kept on it as its list is scrolled, its panel laid out anew, the camera
//! moved or the map it is on drawn larger, so the next press goes on from it. A panel that is drawn again makes new nodes:
//! the one now nearest to where the chosen one was is chosen in its place.
//!
//! The bumpers go from panel to panel instead: the table, and each root of the interface with
//! something to click in it, back to what was chosen there last.
//!
//! `score`, `toward`, `nearest` and `first` have no Bevy systems in them.

use std::collections::HashMap;

use bevy::camera::RenderTarget;
use bevy::ecs::system::SystemParam;
use bevy::input::ButtonState;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::{
    CalculatedClip, ComputedUiTargetCamera, InteractionDisabled, UiGlobalTransform, UiStack,
};
use bevy::ui_widgets::{Button, ScrollArea, ScrollIntoView};

use super::{Device, Plays};
use crate::camera::OrbitCamera;
use crate::cursor::Located;
use crate::map_zoom::{MapZoom, View};
use crate::sign_in::TakesTyping;

/// What is asked of what is chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// The next thing this way: one of the four, up being less.
    Toward(Vec2),
    /// The next panel, or the one before.
    Panel { next: bool },
    /// The first thing of what has just opened, in this many frames.
    First(u8),
    /// What is nearest to a place in the window, in this many frames.
    Near(Vec2, u8),
    /// What the pointer is on, if that is something.
    Here,
    /// Something, where nothing is chosen: what a click that has nothing to be on does. Where
    /// there is nothing to choose either, it is a click all the same, which hurries on what is
    /// being shown.
    Something,
}

/// Something a click does something to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thing {
    /// One of the interface's.
    Node(Entity),
    /// A place on the table, in the world.
    Place(Vec3),
}

/// What the player has chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chosen {
    pub thing: Thing,
    pub panel: Panel,
    /// Where it was last seen in the window, in logical pixels.
    pub rect: Rect,
    /// How many frames it may yet be out of sight in: its list is being scrolled to it.
    settling: u8,
}

#[cfg(test)]
impl Chosen {
    /// Something chosen on the table that is drawn there.
    pub fn at(rect: Rect) -> Chosen {
        Chosen {
            rect,
            ..Chosen::place(Vec3::ZERO)
        }
    }

    /// This place on the table chosen.
    pub fn place(place: Vec3) -> Chosen {
        Chosen {
            thing: Thing::Place(place),
            panel: Panel::Table,
            rect: Rect::default(),
            settling: 0,
        }
    }
}

/// How long a list may take to be scrolled to what is chosen, in frames.
const SETTLING: u8 = 4;

/// What is chosen, and what has been asked of that.
#[derive(Resource, Debug, Default)]
pub struct Jump {
    asks: Vec<Ask>,
    pub chosen: Option<Chosen>,
    /// Where in the window what was chosen last in each panel is.
    last: HashMap<Panel, Vec2>,
    /// How the map was drawn as that was last looked at (`map_zoom.rs`).
    map: View,
}

impl Jump {
    /// Asks this after whatever was asked before it: every press counts, though several come
    /// within a frame.
    pub fn ask(&mut self, ask: Ask) {
        self.asks.push(ask);
    }

    /// Asks this and nothing else: what was chosen is no longer.
    pub fn only(&mut self, ask: Ask) {
        self.let_go();
        self.asks.push(ask);
    }

    /// Nothing is chosen.
    pub fn let_go(&mut self) {
        self.asks.clear();
        self.chosen = None;
    }

    /// What is asked and not yet answered.
    #[cfg(test)]
    pub fn asked(&self) -> &[Ask] {
        &self.asks
    }
}

/// Which part of the window something is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Panel {
    Table,
    /// A root of the interface.
    Ui(Entity),
}

/// Something a click does something to: where it is in the window, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub rect: Rect,
    pub panel: Panel,
    pub thing: Thing,
    /// The list it is scrolled out of sight in.
    pub scrolled: Option<Entity>,
}

/// How large a place on the table counts as, in pixels.
pub const PLACE: f32 = 36.0;

/// How far `to` is from `from` that way (`dir`, one of the four), the less the better: how far
/// on it is, and rather more for how far it is to the side. None where it is not that way at all:
/// more than `wide` times as far to the side as it is on.
pub fn score(from: Rect, to: Rect, dir: Vec2, wide: f32) -> Option<f32> {
    let across = dir.perp();
    let off = to.center() - from.center();
    let along = off.dot(dir);
    let half = |r: Rect, axis: Vec2| r.half_size().dot(axis.abs());
    let room = |axis: Vec2| half(from, axis) + half(to, axis);
    // One beside it is not over or under it for lying a little higher or lower.
    if along < 2.0 || along < 0.5 * half(from, dir).min(half(to, dir)) {
        return None;
    }
    let gap_on = (along - room(dir)).max(0.0);
    let aside = off.dot(across).abs();
    let gap_aside = (aside - room(across)).max(0.0);
    if gap_aside > along * wide {
        return None;
    }
    Some(gap_on + 2.0 * gap_aside + 0.2 * aside + 0.1 * along)
}

/// How far to the side something may be: of the panel the pointer is in, or on the table, which
/// is in the middle of everything; and of another panel, which has to be rather straight ahead,
/// or a push up from the table would end in a corner of the window.
const WIDE: f32 = 2.5;
const NARROW: f32 = 0.8;

/// The best of `targets` that way from `from`, in the panel `here`.
pub fn toward(from: Rect, here: Panel, targets: &[Target], dir: Vec2) -> Option<Target> {
    let wide = |t: &Target| {
        if t.panel == here || t.panel == Panel::Table {
            WIDE
        } else {
            NARROW
        }
    };
    targets
        .iter()
        .filter_map(|t| Some((score(from, t.rect, dir, wide(t))?, t)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| *t)
}

/// The nearest of them to a point.
pub fn nearest<'a>(at: Vec2, targets: impl Iterator<Item = &'a Target>) -> Option<Target> {
    targets
        .min_by(|a, b| {
            let off = |t: &Target| t.rect.center().distance_squared(at);
            off(a).total_cmp(&off(b))
        })
        .copied()
}

/// The first of them as they are read: the topmost, and of a line the leftmost. One much
/// narrower than most is not what a panel is opened for (a small button in its heading).
pub fn first<'a>(targets: impl Iterator<Item = &'a Target>) -> Option<Target> {
    let targets: Vec<&Target> = targets.collect();
    let mut widths: Vec<f32> = targets.iter().map(|t| t.rect.width()).collect();
    widths.sort_by(f32::total_cmp);
    let usual = widths.get(widths.len() / 2).copied().unwrap_or(0.0);
    targets
        .into_iter()
        .filter(|t| t.rect.width() >= usual / 2.0)
        .min_by(|a, b| {
            let place = |t: &Target| t.rect.min.y + t.rect.min.x * 0.05;
            place(a).total_cmp(&place(b))
        })
        .copied()
}

type Clickable = Or<(With<Button>, TakesTyping)>;
type AnyNode = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    Option<&'static CalculatedClip>,
    Option<&'static Pickable>,
);

/// The interface as the pointer meets it.
#[derive(SystemParam)]
pub struct Interface<'w, 's> {
    stack: Res<'w, UiStack>,
    nodes: Query<'w, 's, AnyNode>,
    clickable: Query<'w, 's, (Entity, Has<InteractionDisabled>), Clickable>,
    lists: Query<'w, 's, (), With<ScrollArea>>,
    parents: Query<'w, 's, &'static ChildOf>,
    drawn: Query<'w, 's, &'static ComputedUiTargetCamera>,
    screens: Query<'w, 's, &'static RenderTarget>,
}

impl Interface<'_, '_> {
    /// Whether a node is drawn in the window, not into a picture of its own.
    fn in_window(&self, node: Entity) -> bool {
        self.drawn
            .get(node)
            .ok()
            .and_then(|c| self.screens.get(c.get()?).ok())
            .is_some_and(|t| matches!(t, RenderTarget::Window(_)))
    }

    /// The node a click at `at` (physical pixels) reaches, as Bevy's picking finds it: the
    /// topmost there that does not let the pointer through.
    fn top_at(&self, at: Vec2) -> Option<Entity> {
        self.stack.uinodes.iter().rev().copied().find(|node| {
            let Ok((computed, transform, seen, clip, pickable)) = self.nodes.get(*node) else {
                return false;
            };
            computed.size() != Vec2::ZERO
                && seen.get()
                && pickable.is_none_or(|p| p.should_block_lower)
                && computed.contains_point(*transform, at)
                && clip.is_none_or(|c| c.contains_point(at))
                && self.in_window(*node)
        })
    }

    fn root(&self, node: Entity) -> Entity {
        self.parents.root_ancestor(node)
    }

    /// The panel under a point (logical pixels).
    fn panel_at(&self, at: Vec2, scale: f32) -> Panel {
        self.top_at(at * scale)
            .map_or(Panel::Table, |n| Panel::Ui(self.root(n)))
    }

    /// The list a node is in, if it is in one.
    fn list_of(&self, node: Entity) -> Option<Entity> {
        self.parents
            .iter_ancestors(node)
            .find(|e| self.lists.contains(*e))
    }

    /// Where a node is, in logical pixels.
    fn rect(&self, node: Entity, scale: f32) -> Option<Rect> {
        let (computed, transform, ..) = self.nodes.get(node).ok()?;
        Some(Rect::from_center_size(
            transform.translation / scale,
            computed.size() / scale,
        ))
    }

    /// Whether a click at the middle of a node (logical pixels) reaches it or a part of it.
    fn reached(&self, node: Entity, middle: Vec2, scale: f32) -> bool {
        self.top_at(middle * scale)
            .is_some_and(|top| top == node || self.parents.iter_ancestors(top).any(|e| e == node))
    }

    /// Whether a node is still there and drawn, and where.
    fn there(&self, node: Entity, scale: f32) -> Option<Rect> {
        let (computed, _, seen, ..) = self.nodes.get(node).ok()?;
        let drawn = computed.size() != Vec2::ZERO && seen.get() && self.in_window(node);
        self.rect(node, scale).filter(|_| drawn)
    }

    /// Everything of the interface that a click does something to.
    fn targets(&self, window: Vec2, scale: f32) -> Vec<Target> {
        let window = Rect::from_corners(Vec2::ZERO, window);
        let mut out = Vec::new();
        for (node, disabled) in &self.clickable {
            let Ok((computed, _, seen, clip, _)) = self.nodes.get(node) else {
                continue;
            };
            if disabled || computed.size() == Vec2::ZERO || !seen.get() || !self.in_window(node) {
                continue;
            }
            let Some(rect) = self.rect(node, scale) else {
                continue;
            };
            let middle = rect.center();
            let panel = Panel::Ui(self.root(node));
            // Scrolled out of its list's sight: there, if the list itself is.
            if clip.is_some_and(|c| !c.contains_point(middle * scale)) {
                let list = self.list_of(node);
                let shown = list
                    .and_then(|l| self.rect(l, scale))
                    .and_then(|r| self.top_at(r.center() * scale))
                    .is_some_and(|top| self.root(top) == self.root(node));
                if shown {
                    out.push(Target {
                        rect,
                        panel,
                        thing: Thing::Node(node),
                        scrolled: list,
                    });
                }
                continue;
            }
            if window.contains(middle) && self.reached(node, middle, scale) {
                out.push(Target {
                    rect,
                    panel,
                    thing: Thing::Node(node),
                    scrolled: None,
                });
            }
        }
        out
    }
}

/// Everything there is to choose, and what the window looks like: what an [`Ask`] is answered
/// from.
struct Choices<'a, 'w, 's> {
    interface: &'a Interface<'w, 's>,
    targets: Vec<Target>,
    size: Vec2,
    scale: f32,
}

impl Choices<'_, '_, '_> {
    fn shown(&self) -> impl Iterator<Item = &Target> {
        self.targets.iter().filter(|t| t.scrolled.is_none())
    }

    fn of(&self, panel: Panel) -> impl Iterator<Item = &Target> {
        self.shown().filter(move |t| t.panel == panel)
    }

    /// What `chosen` is among them.
    fn on(&self, chosen: &Chosen) -> Option<Target> {
        let same = |t: &&Target| match (chosen.thing, t.thing) {
            (Thing::Place(a), Thing::Place(b)) => a.distance_squared(b) < 1e-6,
            (a, b) => a == b,
        };
        self.targets.iter().find(same).copied()
    }

    /// Where to begin, with nothing chosen: at the pointer on the table, and at the first thing
    /// of a panel. The pointer's panel, else the one in the middle of the window, else any.
    fn begin(&self, at: Option<Vec2>) -> Option<Target> {
        let middle = self.size / 2.0;
        let any = self.shown().next().map(|t| t.panel);
        let panel = at
            .into_iter()
            .chain([middle])
            .map(|p| self.interface.panel_at(p, self.scale))
            .find(|p| self.of(*p).next().is_some())
            .or(any)?;
        match panel {
            Panel::Table => nearest(at.unwrap_or(middle), self.of(panel)),
            Panel::Ui(_) => first(self.of(panel)),
        }
    }

    fn answer(&self, ask: Ask, jump: &mut Jump, at: Option<Vec2>) -> Option<Target> {
        let chosen = jump.chosen;
        match ask {
            Ask::Here => {
                let at = at?;
                let here = self.interface.panel_at(at, self.scale);
                self.of(here)
                    .filter(|t| t.rect.contains(at))
                    // One within another is what the pointer is on.
                    .min_by(|a, b| {
                        a.rect
                            .size()
                            .element_product()
                            .total_cmp(&b.rect.size().element_product())
                    })
                    .copied()
            }
            Ask::Toward(dir) => {
                let Some(chosen) = chosen else {
                    return self.begin(at);
                };
                let on = self.on(&chosen);
                let from = on.map_or(chosen.rect, |t| t.rect);
                let others = || self.targets.iter().filter(|t| Some(**t) != on);
                // Within the list it is in, first: what is scrolled out of that lies past its
                // edge, where other things stand.
                let list_of = |t: &Target| match t.thing {
                    Thing::Node(node) => self.interface.list_of(node),
                    Thing::Place(_) => None,
                };
                let list = on.and_then(|t| list_of(&t));
                let within: Vec<Target> = others()
                    .filter(|t| list.is_some() && list_of(t) == list)
                    .copied()
                    .collect();
                let shown: Vec<Target> =
                    others().filter(|t| t.scrolled.is_none()).copied().collect();
                toward(from, chosen.panel, &within, dir)
                    .or_else(|| toward(from, chosen.panel, &shown, dir))
            }
            Ask::Panel { next } => {
                let here = match (chosen, at) {
                    (Some(chosen), _) => {
                        jump.last.insert(chosen.panel, chosen.rect.center());
                        Some(chosen.panel)
                    }
                    (None, at) => at.map(|at| self.interface.panel_at(at, self.scale)),
                };
                let mut panels: Vec<(f32, Panel)> = Vec::new();
                for t in self.shown() {
                    match panels.iter_mut().find(|(_, p)| *p == t.panel) {
                        Some((left, _)) => *left = left.min(t.rect.center().x),
                        None => panels.push((t.rect.center().x, t.panel)),
                    }
                }
                // The table, then the panels from left to right.
                panels.sort_by(|a, b| {
                    (a.1 != Panel::Table)
                        .cmp(&(b.1 != Panel::Table))
                        .then(a.0.total_cmp(&b.0))
                });
                let n = panels.len();
                let now = panels.iter().position(|(_, p)| Some(*p) == here);
                let i = match (now, next) {
                    _ if n == 0 => return None,
                    (Some(i), true) => (i + 1) % n,
                    (Some(i), false) => (i + n - 1) % n,
                    (None, _) => 0,
                };
                let panel = panels[i].1;
                match (jump.last.get(&panel), panel) {
                    (Some(last), _) => nearest(*last, self.of(panel)),
                    (None, Panel::Table) => nearest(self.size / 2.0, self.of(panel)),
                    (None, Panel::Ui(_)) => first(self.of(panel)),
                }
            }
            Ask::Something => chosen.is_none().then(|| self.begin(at)).flatten(),
            // What opened covers the window: only what is in it is reached.
            Ask::First(_) => {
                let covering = self.interface.panel_at(self.size / 2.0, self.scale);
                match covering {
                    Panel::Table => None,
                    panel => first(self.of(panel)),
                }
            }
            Ask::Near(at, _) => {
                let there = self.interface.panel_at(at, self.scale);
                nearest(at, self.of(there)).or_else(|| nearest(at, self.shown()))
            }
        }
    }
}

/// Answers what was asked of what is chosen, and keeps the pointer on that.
#[allow(clippy::too_many_arguments)]
pub fn jump(
    mut commands: Commands,
    plays: Res<Plays>,
    mut jump: ResMut<Jump>,
    mut located: ResMut<Located>,
    interface: Interface,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    zoom: Option<Res<MapZoom>>,
    mut device: Device,
) {
    if let Some(zoom) = &zoom {
        let was = std::mem::replace(&mut jump.map, zoom.drawn());
        if let Some(Chosen {
            thing: Thing::Place(at),
            ..
        }) = jump.chosen
        {
            let to = zoom.carried(at, was);
            jump.chosen = jump.chosen.zip(to).map(|(chosen, to)| Chosen {
                thing: Thing::Place(to),
                ..chosen
            });
        }
    }
    let offers = std::mem::take(&mut located.at);
    located.asked = false;
    let Some((size, scale)) = device.window() else {
        return;
    };
    if *plays == Plays::Mouse {
        return;
    }
    let camera = cameras.iter().find(|(c, _)| c.is_active);
    let window = Rect::from_corners(Vec2::ZERO, size);
    let seen_at = |place: Vec3| {
        let (camera, eye) = camera?;
        let on = camera.world_to_viewport(eye, place).ok()?;
        window
            .contains(on)
            .then(|| Rect::from_center_size(on, Vec2::splat(PLACE)))
    };
    let mut now = Vec::new();
    for ask in std::mem::take(&mut jump.asks) {
        match ask {
            Ask::First(frames @ 1..) => jump.asks.push(Ask::First(frames - 1)),
            Ask::Near(at, frames @ 1..) => jump.asks.push(Ask::Near(at, frames - 1)),
            ask => now.push(ask),
        }
    }
    if !now.is_empty() {
        let mut targets = interface.targets(size, scale);
        for place in offers {
            let Some(rect) = seen_at(place) else {
                continue;
            };
            let on = rect.center();
            // Two of one place are one.
            let known =
                |t: &Target| t.panel == Panel::Table && t.rect.center().distance_squared(on) < 64.0;
            if interface.top_at(on * scale).is_none() && !targets.iter().any(known) {
                targets.push(Target {
                    rect,
                    panel: Panel::Table,
                    thing: Thing::Place(place),
                    scrolled: None,
                });
            }
        }
        let choices = Choices {
            interface: &interface,
            targets,
            size,
            scale,
        };
        let before = jump.chosen;
        for ask in now {
            let to = choices.answer(ask, &mut jump, device.at());
            if ask == Ask::Something && to.is_none() && jump.chosen.is_none() {
                device.click(ButtonState::Pressed);
                device.click(ButtonState::Released);
            }
            if let Some(to) = to {
                jump.chosen = Some(Chosen {
                    thing: to.thing,
                    panel: to.panel,
                    rect: to.rect,
                    settling: SETTLING,
                });
            }
        }
        // Once, for the last of them: each is found where it stood before any scrolling.
        if let Some(Chosen {
            thing: Thing::Node(node),
            ..
        }) = jump.chosen.filter(|c| Some(*c) != before)
            && interface.list_of(node).is_some()
        {
            commands.trigger(ScrollIntoView { entity: node });
        }
    }
    follow(
        &mut jump,
        &interface,
        (size / 2.0, scale),
        seen_at,
        &mut device,
    );
    // What waits is answered from what the table offers then.
    located.asked = !jump.asks.is_empty();
}

/// Keeps the pointer on what is chosen, or finds what is there in its place.
fn follow(
    jump: &mut Jump,
    interface: &Interface,
    (middle, scale): (Vec2, f32),
    seen_at: impl Fn(Vec3) -> Option<Rect>,
    device: &mut Device,
) {
    let Some(mut chosen) = jump.chosen else {
        return;
    };
    let (rect, reached) = match chosen.thing {
        // Not one the camera has left behind, or that lies under a panel now: a click there
        // would be the panel's.
        Thing::Place(place) => {
            let clear = |r: &Rect| interface.top_at(r.center() * scale).is_none();
            let Some(rect) = seen_at(place).filter(clear) else {
                jump.chosen = None;
                device.point(middle);
                return;
            };
            (rect, true)
        }
        Thing::Node(node) => match interface.there(node, scale) {
            Some(rect) => (rect, interface.reached(node, rect.center(), scale)),
            None => (chosen.rect, false),
        },
    };
    chosen.rect = rect;
    if reached {
        // As long to come back, should it go: a panel is built anew as what it says changes.
        chosen.settling = SETTLING;
        device.point(rect.center());
    } else if chosen.settling > 0 {
        chosen.settling -= 1;
    } else {
        jump.chosen = None;
        // In its panel, or in what is there in place of that; on the table, from the middle.
        let there = interface.panel_at(rect.center(), scale);
        let near = match there {
            Panel::Table => middle,
            Panel::Ui(_) => rect.center(),
        };
        if jump.asks.is_empty() {
            jump.asks.push(Ask::Near(near, 1));
        }
        return;
    }
    jump.chosen = Some(chosen);
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Vec2 = Vec2::X;
    const DOWN: Vec2 = Vec2::Y;

    fn target(x: f32, y: f32, w: f32, h: f32) -> Target {
        Target {
            rect: Rect::from_center_size(Vec2::new(x, y), Vec2::new(w, h)),
            panel: Panel::Table,
            thing: Thing::Place(Vec3::new(x, 0.0, y)),
            scrolled: None,
        }
    }

    #[test]
    fn the_next_thing_is_the_nearest_that_way_and_rather_straight_ahead() {
        let from = target(100.0, 100.0, 40.0, 40.0);
        let ahead = target(300.0, 110.0, 40.0, 40.0);
        let near_but_aside = target(180.0, 260.0, 40.0, 40.0);
        let behind = target(20.0, 100.0, 40.0, 40.0);
        let all = [ahead, near_but_aside, behind];
        let toward = |dir| toward(from.rect, Panel::Table, &all, dir);
        assert_eq!(toward(RIGHT), Some(ahead));
        assert_eq!(toward(DOWN), Some(near_but_aside));
        assert_eq!(toward(-RIGHT), Some(behind));
        assert_eq!(toward(-DOWN), None, "nothing up there");
    }

    #[test]
    fn another_panel_is_gone_to_only_straight_ahead_and_the_table_from_anywhere() {
        let panel = Panel::Ui(Entity::from_raw_u32(1).unwrap());
        // A piece on the table at the left, and a panel's button in the window's top right.
        let piece = target(430.0, 610.0, 36.0, 36.0);
        let corner = Target {
            panel,
            ..target(1600.0, 140.0, 100.0, 30.0)
        };
        let up = |from: Target, to| toward(from.rect, from.panel, &[to], -DOWN);
        assert_eq!(up(piece, corner), None);
        assert_eq!(
            toward(piece.rect, Panel::Table, &[corner], RIGHT),
            Some(corner),
            "but to the right it is"
        );
        // From the far end of a bar under the table, up is to the table.
        let bar = Target {
            panel,
            ..target(1030.0, 1000.0, 80.0, 80.0)
        };
        assert_eq!(up(bar, piece), Some(piece));
    }

    #[test]
    fn a_wide_row_is_under_a_narrow_thing_wherever_its_middle_is() {
        // A row as wide as its panel, whose middle is far to the right, and a small button lower
        // but straight under.
        let from = target(100.0, 100.0, 60.0, 30.0);
        let row = target(500.0, 150.0, 900.0, 40.0);
        let button = target(100.0, 400.0, 60.0, 30.0);
        let below = toward(from.rect, Panel::Table, &[button, row], DOWN);
        assert_eq!(below, Some(row));
    }

    #[test]
    fn one_beside_it_a_little_lower_is_not_under_it() {
        // Tiles of a row, the one pointed at lifted a little.
        let lifted = target(100.0, 96.0, 60.0, 60.0);
        let beside = target(170.0, 100.0, 60.0, 60.0);
        let toward = |dir| toward(lifted.rect, Panel::Table, &[beside], dir);
        assert_eq!(toward(DOWN), None);
        assert_eq!(toward(RIGHT), Some(beside));
    }

    #[test]
    fn the_first_is_the_topmost_and_the_leftmost_of_its_line() {
        let a = target(300.0, 100.0, 40.0, 40.0);
        let b = target(100.0, 100.0, 40.0, 40.0);
        let c = target(50.0, 300.0, 40.0, 40.0);
        assert_eq!(first([a, b, c].iter()), Some(b));
        assert_eq!(nearest(Vec2::new(60.0, 290.0), [a, b, c].iter()), Some(c));
        assert_eq!(first([].iter()), None);
        // A menu's items, and a small button beside its heading.
        let copy = target(200.0, 50.0, 50.0, 20.0);
        let resume = target(200.0, 100.0, 280.0, 38.0);
        let quit = target(200.0, 150.0, 280.0, 38.0);
        assert_eq!(first([copy, resume, quit].iter()), Some(resume));
        // Rows of small buttons, over one as wide as the page.
        let row = |y: f32| target(200.0, y, 170.0, 26.0);
        let back = target(400.0, 300.0, 820.0, 38.0);
        let page = [back, row(200.0), row(100.0), row(150.0)];
        assert_eq!(first(page.iter()), Some(row(100.0)));
    }
}
