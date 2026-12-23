//! Where the directional pad takes the pointer: to the next thing a click does something to, the
//! way it is pushed. The interface's own (a button, a field) are found here; the table's are
//! what its modules say they are, each its own (`cursor::Locate`), as they say what the pointer
//! feels there. Nothing under a panel is gone to, nor anything off the window; what has been
//! scrolled out of a list is, and the list is scrolled to it.
//!
//! The bumpers go from panel to panel instead: the table, and each root of the interface with
//! something to click in it, the pointer going back to where it was there last.
//!
//! `score`, `toward`, `nearest` and `first` have no Bevy systems in them.

use std::collections::HashMap;

use bevy::camera::RenderTarget;
use bevy::ecs::system::SystemParam;
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::{
    CalculatedClip, ComputedUiTargetCamera, InteractionDisabled, UiGlobalTransform, UiStack,
};
use bevy::ui_widgets::{Button, ScrollArea, ScrollIntoView};

use super::Device;
use crate::camera::OrbitCamera;
use crate::cursor::Located;
use crate::sign_in::TakesTyping;

/// Where the pointer is asked to go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ask {
    /// To the next thing this way: one of the four, up being less.
    Toward(Vec2),
    /// To the next panel, or the one before.
    Panel { next: bool },
    /// To the first thing of what has just opened, in this many frames.
    First(u8),
}

/// What the pointer has been asked, and where it was.
#[derive(Resource, Debug, Default)]
pub struct Jump {
    pub ask: Option<Ask>,
    /// Where the pointer was last in each panel.
    last: HashMap<Panel, Vec2>,
    /// What was scrolled into sight, which the pointer goes to once it is there.
    following: Option<(Entity, u8)>,
}

impl Jump {
    /// The player has moved the pointer: it follows nothing.
    pub fn let_go(&mut self) {
        self.following = None;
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
    /// The node, for one of the interface's.
    pub node: Option<Entity>,
    /// The list it is scrolled out of sight in.
    pub scrolled: Option<Entity>,
}

/// How large a place on the table counts as, in pixels.
const PLACE: f32 = 36.0;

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
                        node: Some(node),
                        scrolled: list,
                    });
                }
                continue;
            }
            let reached = self.top_at(middle * scale).is_some_and(|top| {
                top == node || self.parents.iter_ancestors(top).any(|e| e == node)
            });
            if window.contains(middle) && reached {
                out.push(Target {
                    rect,
                    panel,
                    node: Some(node),
                    scrolled: None,
                });
            }
        }
        out
    }
}

/// Takes the pointer where it was asked to go.
pub fn jump(
    mut commands: Commands,
    mut jump: ResMut<Jump>,
    mut located: ResMut<Located>,
    interface: Interface,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    mut device: Device,
) {
    let offers = std::mem::take(&mut located.at);
    located.asked = false;
    let Some((size, scale)) = device.window() else {
        return;
    };
    if let Some((node, frames)) = jump.following {
        if let Some(rect) = interface.rect(node, scale) {
            device.point(rect.center());
        }
        jump.following = frames.checked_sub(1).map(|f| (node, f));
    }
    let Some(ask) = jump.ask.take() else {
        return;
    };
    if let Ask::First(frames @ 1..) = ask {
        jump.ask = Some(Ask::First(frames - 1));
        return;
    }
    let at = device.at().unwrap_or(size / 2.0);
    let mut targets = interface.targets(size, scale);
    let camera = cameras.iter().find(|(c, _)| c.is_active);
    let seen = Rect::from_corners(Vec2::ZERO, size);
    let places = offers
        .iter()
        .filter_map(|place| {
            let (camera, eye) = camera?;
            camera.world_to_viewport(eye, *place).ok()
        })
        .filter(|on| seen.contains(*on) && interface.top_at(*on * scale).is_none());
    for on in places {
        let rect = Rect::from_center_size(on, Vec2::splat(PLACE));
        // Two of one place are one.
        let known =
            |t: &Target| t.panel == Panel::Table && t.rect.center().distance_squared(on) < 64.0;
        if !targets.iter().any(known) {
            targets.push(Target {
                rect,
                panel: Panel::Table,
                node: None,
                scrolled: None,
            });
        }
    }
    let here = interface.panel_at(at, scale);
    let on = targets
        .iter()
        .find(|t| t.scrolled.is_none() && t.panel == here && t.rect.contains(at))
        .copied();
    let to = match ask {
        Ask::Toward(dir) => {
            let from = on.map_or(Rect::from_center_size(at, Vec2::ONE), |t| t.rect);
            let others: Vec<Target> = targets
                .iter()
                .filter(|t| Some(**t) != on)
                .copied()
                .collect();
            // Within the list the pointer is in, first: what is scrolled out of it lies past its
            // edge, where other things stand.
            let list = on.and_then(|t| interface.list_of(t.node?));
            let within: Vec<Target> = others
                .iter()
                .filter(|t| list.is_some() && t.node.and_then(|n| interface.list_of(n)) == list)
                .copied()
                .collect();
            let shown: Vec<Target> = others
                .iter()
                .filter(|t| t.scrolled.is_none())
                .copied()
                .collect();
            toward(from, here, &within, dir)
                .or_else(|| toward(from, here, &shown, dir))
                // On nothing, with nothing that way: to whatever there is.
                .or_else(|| on.is_none().then(|| nearest(at, shown.iter())).flatten())
        }
        Ask::Panel { next } => {
            jump.last.insert(here, at);
            let shown = || targets.iter().filter(|t| t.scrolled.is_none());
            let mut panels: Vec<(f32, Panel)> = Vec::new();
            for t in shown() {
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
            let now = panels.iter().position(|(_, p)| *p == here);
            let to = match (now, next) {
                _ if n == 0 => None,
                (Some(i), true) => Some((i + 1) % n),
                (Some(i), false) => Some((i + n - 1) % n),
                (None, _) => Some(0),
            };
            to.and_then(|i| {
                let panel = panels[i].1;
                let there = || shown().filter(|t| t.panel == panel);
                match (jump.last.get(&panel), panel) {
                    (Some(last), _) => nearest(*last, there()),
                    (None, Panel::Table) => nearest(size / 2.0, there()),
                    (None, Panel::Ui(_)) => first(there()),
                }
            })
        }
        Ask::First(_) => {
            // What opened covers the window: only what is in it is reached.
            let covering = interface
                .top_at(size * scale / 2.0)
                .map(|n| interface.root(n));
            first(
                targets
                    .iter()
                    .filter(|t| t.scrolled.is_none() && covering.map(Panel::Ui) == Some(t.panel)),
            )
        }
    };
    let Some(to) = to else {
        return;
    };
    match (to.node, to.scrolled) {
        (Some(node), Some(_)) => {
            commands.trigger(ScrollIntoView { entity: node });
            jump.following = Some((node, 3));
        }
        _ => {
            jump.following = None;
            device.point(to.rect.center());
        }
    }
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
            node: None,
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
