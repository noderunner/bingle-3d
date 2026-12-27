//! The slab of a table made larger, as thick to the player as it was. The player's room is what is scaled
//! (`table_size.rs`), so a slab made twice as large would stand twice as high: it is let down into the table it lies
//! on by what is too much of it ([`sunk`]), and all that is on it with it.
//!
//! - **It is the board's root that is let down**, and stays so while the table has that size: what is measured on the
//!   board, in its own metres, knows nothing of it, and whoever goes by where a thing is in the world finds it where
//!   it is drawn. A pointer's place in the world is taken to the board's by [`TableSize::sunk`] (`hand.rs`).
//! - **What stands beside the slab stands on the table still** (a bowl, a supply, the chess clock, a piece taken):
//!   it is lifted by as much, only as it is drawn ([`let_down`]), and is back before anything reads where it stands
//!   ([`put_back`]), as what a hand holds is (`grasp::hold`). A piece on its way between the two is lifted by its
//!   part of the way.
//! - Not a board on a pedestal, which is part of that, nor a map that zooms, which has a hollow and heights of its
//!   own; and no further than what is cut deepest into the slab's top leaves of it, or the table would show there.
//!
//! [`sunk`], [`Slab::off`] and [`on_the_way`] have no Bevy systems in them.

use bevy::prelude::*;

use super::TableSize;
use crate::board::BOARD_HEIGHT;
use crate::hand::{Carry, Travel, within};

/// How much of the slab stands over the table under what is cut deepest into it, in metres.
const LEFT: f32 = 0.002;
/// How far beyond the slab's edge a thing stands on the table and not on the slab, in metres.
const BEYOND: f32 = 0.004;

/// A board that is a slab on a table, on its root.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Slab {
    /// Its outline on the table (x, z); of a game on several boards, each one's.
    pub outlines: Vec<Vec<Vec2>>,
    /// How deep the deepest hollow in its top is.
    pub cut: f32,
}

impl Slab {
    /// How far it may be let down.
    pub(super) fn room(&self) -> f32 {
        (BOARD_HEIGHT - self.cut - LEFT).max(0.0)
    }

    /// Whether a thing at this place (x, z) is off it: 0 on it, 1 beside it.
    fn off(&self, at: Vec2) -> f32 {
        let beyond = (self.outlines.iter())
            .map(|outline| within(outline, at).distance(at))
            .fold(f32::INFINITY, f32::min);
        (beyond / BEYOND).clamp(0.0, 1.0)
    }
}

/// How far a slab with this much room for it is let down into the table under it, at this size of the table, in the
/// board's own metres: what stands over it is as thick to the player as at its own size.
pub fn sunk(size: f32, room: f32) -> f32 {
    (BOARD_HEIGHT * (1.0 - 1.0 / size.max(1.0))).min(room)
}

/// How far along its way from one place to another a thing at `at` is, over the table: 0 to 1.
fn on_the_way(from: Vec2, to: Vec2, at: Vec2) -> f32 {
    let whole = from.distance(to);
    if whole < 1e-5 {
        1.0
    } else {
        (at.distance(from) / whole).clamp(0.0, 1.0)
    }
}

/// Something beside the slab, and where it stands on the board's terms, while it is drawn on the table.
#[derive(Component, Debug)]
pub(super) struct OnTable {
    own: Option<Transform>,
}

type MayStandBeside = (
    &'static mut Transform,
    Option<&'static mut OnTable>,
    Option<&'static Travel>,
    Option<&'static Carry>,
);

/// Lets the slab down, and has what stands beside it on the table.
pub(super) fn let_down(
    mut commands: Commands,
    size: Res<TableSize>,
    mut roots: Query<(&Slab, &Children, &mut Transform)>,
    mut all: Query<MayStandBeside, Without<Slab>>,
) {
    for (slab, children, mut root) in &mut roots {
        let down = size.sunk;
        if root.translation.y != -down {
            root.translation.y = -down;
        }
        if down == 0.0 {
            continue;
        }
        let lifted = |at: Vec3| down * slab.off(at.xz());
        for child in children {
            let Ok((mut at, was, travel, carry)) = all.get_mut(*child) else {
                continue;
            };
            let up = match (travel, carry) {
                (Some(travel), Some(Carry::Put(to))) => {
                    let (from, to) = (travel.from.translation, to.translation);
                    let part = on_the_way(from.xz(), to.xz(), at.translation.xz());
                    lifted(from).lerp(lifted(to), part)
                }
                _ => lifted(at.translation),
            };
            if up == 0.0 {
                continue;
            }
            let own = Some(*at);
            match was {
                Some(mut was) => was.own = own,
                None => {
                    commands.entity(*child).try_insert(OnTable { own });
                }
            }
            at.translation.y += up;
        }
    }
}

/// Puts it back where it stands on the board's terms, before anything reads that.
pub(super) fn put_back(mut beside: Query<(&mut Transform, &mut OnTable)>) {
    for (mut at, mut was) in &mut beside {
        if was.own.is_some()
            && let Some(own) = was.own.take()
        {
            *at = own;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hand::Route;

    fn square(half: f32) -> Vec<Vec2> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| Vec2::new(x, z) * half)
            .to_vec()
    }

    #[test]
    fn what_stands_over_the_table_is_as_thick_to_the_player_at_any_size() {
        for size in [1.0, 1.3, 2.0, 2.5] {
            let over = (BOARD_HEIGHT - sunk(size, 1.0)) * size;
            assert!((over - BOARD_HEIGHT).abs() < 1e-6, "{size}: {over}");
        }
        // Where something is cut into it, that has its floor over the table.
        let slab = Slab {
            outlines: vec![square(0.2)],
            cut: 0.02,
        };
        assert!(BOARD_HEIGHT - sunk(2.5, slab.room()) > slab.cut);
    }

    #[test]
    fn a_thing_is_beside_the_slab_beyond_its_edge_and_a_piece_on_its_way_is_between_the_two() {
        let slab = Slab {
            outlines: vec![square(0.2)],
            cut: 0.0,
        };
        assert_eq!(slab.off(Vec2::new(0.19, 0.0)), 0.0);
        assert_eq!(slab.off(Vec2::new(0.21, 0.0)), 1.0);
        let (from, to) = (Vec2::ZERO, Vec2::new(0.4, 0.0));
        assert_eq!(on_the_way(from, to, from), 0.0);
        assert!((on_the_way(from, to, Vec2::new(0.1, 0.0)) - 0.25).abs() < 1e-6);
        assert_eq!(on_the_way(from, to, to), 1.0);
        assert_eq!(on_the_way(to, to, to), 1.0, "it goes nowhere");
    }

    #[test]
    fn the_board_goes_down_and_what_is_beside_it_stands_on_the_table_only_as_it_is_drawn() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<TableSize>()
            .add_systems(First, put_back)
            .add_systems(PostUpdate, let_down);
        let slab = Slab {
            outlines: vec![square(0.2)],
            cut: 0.0,
        };
        let root = app.world_mut().spawn((slab, Transform::default())).id();
        let mut put = |x: f32| {
            let at = Transform::from_xyz(x, 0.01, 0.0);
            app.world_mut().spawn((at, ChildOf(root))).id()
        };
        let (on, beside) = (put(0.1), put(0.3));
        let way = put(0.1);
        let to = Transform::from_xyz(0.3, 0.01, 0.0);
        app.world_mut().entity_mut(way).insert((
            Carry::Put(to),
            Travel {
                from: Transform::from_xyz(-0.1, 0.01, 0.0),
                secs: 0.1,
                route: Route::default(),
            },
        ));
        let high = |app: &App, of: Entity| app.world().get::<Transform>(of).unwrap().translation.y;
        app.update();
        assert_eq!([root, on, beside].map(|e| high(&app, e)), [0.0, 0.01, 0.01]);

        app.world_mut().resource_mut::<TableSize>().sunk = 0.012;
        for _ in 0..3 {
            app.update();
            assert_eq!(high(&app, root), -0.012);
            assert_eq!(high(&app, on), 0.01, "on the board");
            assert!((high(&app, beside) - 0.022).abs() < 1e-6, "on the table");
            assert!((high(&app, way) - 0.016).abs() < 1e-6, "half its way there");
            app.world_mut().run_schedule(First);
            assert_eq!([on, beside, way].map(|e| high(&app, e)), [0.01; 3]);
        }
        app.world_mut().resource_mut::<TableSize>().sunk = 0.0;
        app.update();
        assert_eq!([root, on, beside].map(|e| high(&app, e)), [0.0, 0.01, 0.01]);
    }
}
