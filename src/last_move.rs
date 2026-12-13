//! The last move at a table of three or more seats, marked on the board in the paint of the seat
//! that played it (Bingle's `docs/ui.md`, *The last move in a seat's paint*, which this follows):
//! each square it touched tinted, a darker shade where a piece started and a lighter one where it
//! passed, went or was placed, so it shows round what stands there. A board of points has a ring
//! there instead, in the same shades, and a picture's areas a band drawn in from each one's
//! outline (`highlight::area_band`): where a seat's units left and where they went, seen at a
//! glance across a crowded map. Nothing numbers it. The table decides which move and which
//! squares (`Table::last_marks`: the last played on the board, from what the moves say, not from
//! comparing positions); this draws them.
//!
//! Where the table does not paint it (a table of two, or moves not read), the board's own ring
//! marks the last move, as it always did (`Table::marks_last_move`), but on a picture's areas.
//! It is never picked.

use std::collections::HashMap;

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::board::{CELL_SCALE, CellShape, Footing, Layout, Surface};
use crate::counts;
use crate::highlight::{self, Outline, Trace};
use crate::look;
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::table::{LastMarks, Table};

pub struct LastMovePlugin;

impl Plugin for LastMovePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .init_resource::<Made>()
            .add_systems(Update, show);
    }
}

/// How far a started square's ring goes towards black, and every other towards white.
const DARKER: f32 = 0.4;
const LIGHTER: f32 = 0.35;

/// How much of a square's own wood shows through its tint.
const SEEN: f32 = 0.72;

/// How wide the band round an area of the last move is, in metres, and how far over the area's
/// top it lies (over its light's ring, `highlight.rs`).
const AREA_BAND: f32 = 0.012;
const AREA_LIFT: f32 = 0.0004;

/// A tint or ring on a square of the last move.
#[derive(Component)]
pub struct Ring;

/// What is drawn, so that it is made again only when it changes.
#[derive(Resource, Default)]
struct Drawn {
    root: Option<Entity>,
    key: Option<LastMarks>,
    things: Vec<Entity>,
}

/// The marks' materials, one for each shade of a paint, solid (a ring) or see-through (a tint).
#[derive(Resource, Default)]
struct Made {
    paints: HashMap<([u32; 3], bool), Handle<StandardMaterial>>,
}

/// A seat's paint in the shade of a square: darker where a piece started, lighter elsewhere.
pub fn shade(paint: Color, started: bool) -> Color {
    let c = paint.to_srgba();
    let towards = |v: f32| {
        if started {
            v * (1.0 - DARKER)
        } else {
            v + (1.0 - v) * LIGHTER
        }
    };
    Color::srgb(towards(c.red), towards(c.green), towards(c.blue))
}

/// The paint of a seat: its color's in the game's look, else the standard look's.
fn paint_of(table: &Table, appearances: &Appearances, seat: u32) -> Color {
    table
        .info
        .seats
        .iter()
        .find(|s| s.seat == seat)
        .and_then(|s| {
            appearances
                .seat_paints(&table.info.id, s)
                .into_iter()
                .next()
        })
        .unwrap_or_else(|| look::seat_paint("", seat))
}

#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    roots: Query<(Entity, &Footing)>,
    areas: Query<(Entity, &Spot, &Outline)>,
    mut drawn: ResMut<Drawn>,
    mut made: ResMut<Made>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let board = roots.single().ok();
    let marks = watch
        .table
        .as_ref()
        .filter(|_| board.is_some())
        .and_then(Table::last_marks);
    let root = board.map(|(e, _)| e);
    if drawn.root == root && drawn.key == marks {
        return;
    }
    for thing in drawn.things.drain(..) {
        commands.entity(thing).despawn();
    }
    drawn.root = root;
    drawn.key = marks.clone();
    let (Some((root, footing)), Some(table), Some(appearances), Some(marks)) =
        (board, watch.table.as_ref(), appearances, marks)
    else {
        return;
    };
    let look = appearances.for_game(&table.info.id);
    let layout = Layout::of(&table.info.board, look);
    let paint = paint_of(table, &appearances, marks.seat);
    // A square or a hexagon is tinted whole; a point or a cell of another shape has a ring; an
    // area a band round its edge, each of its parts (an island) its own.
    let (mark, tinted) = match Surface::of(&table.info.board, look) {
        Surface::Areas => {
            for (area, spot, outline) in &areas {
                let Some((_, started)) = marks.squares.iter().find(|(s, _)| *s == spot.0) else {
                    continue;
                };
                if outline.trace != Trace::Area {
                    continue;
                }
                let c = shade(paint, *started).to_srgba();
                let material = made
                    .paints
                    .entry((
                        [c.red.to_bits(), c.green.to_bits(), c.blue.to_bits()],
                        false,
                    ))
                    .or_insert_with(|| {
                        // Seen from either side: the band's winding is the light's.
                        materials.add(StandardMaterial {
                            cull_mode: None,
                            double_sided: true,
                            ..counts::flat(Color::Srgba(c))
                        })
                    })
                    .clone();
                drawn.things.push(
                    commands
                        .spawn((
                            Name::new(format!("Last move {}", spot.0)),
                            Ring,
                            Mesh3d(meshes.add(highlight::area_band(outline, AREA_BAND))),
                            MeshMaterial3d(material),
                            Transform::from_xyz(0.0, AREA_LIFT, 0.0),
                            NotShadowCaster,
                            NotShadowReceiver,
                            Pickable::IGNORE,
                            ChildOf(area),
                        ))
                        .id(),
                );
            }
            return;
        }
        Surface::Cells(shape @ (CellShape::Square | CellShape::Hexagon))
        | Surface::Table(shape @ (CellShape::Square | CellShape::Hexagon)) => {
            (meshes.add(shape.flat(footing.pitch * CELL_SCALE)), true)
        }
        _ => (
            meshes.add(Torus::new(footing.pitch * 0.40, footing.pitch * 0.47)),
            false,
        ),
    };
    for (square, started) in &marks.squares {
        let Some(centre) = layout.centres.get(square) else {
            continue;
        };
        let c = shade(paint, *started).to_srgba();
        let material = made
            .paints
            .entry((
                [c.red.to_bits(), c.green.to_bits(), c.blue.to_bits()],
                tinted,
            ))
            .or_insert_with(|| {
                materials.add(if tinted {
                    StandardMaterial {
                        alpha_mode: AlphaMode::Blend,
                        ..counts::flat(Color::Srgba(c.with_alpha(SEEN)))
                    }
                } else {
                    counts::flat(Color::Srgba(c))
                })
            })
            .clone();
        drawn.things.push(
            commands
                .spawn((
                    Name::new(format!("Last move {square}")),
                    Ring,
                    Mesh3d(mark.clone()),
                    MeshMaterial3d(material),
                    Transform::from_translation(*centre + Vec3::Y * (footing.surface + 0.0007)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    Pickable::IGNORE,
                    ChildOf(root),
                ))
                .id(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_started_square_is_a_darker_shade_of_the_seats_paint_and_the_others_a_lighter_one() {
        let purple = Color::srgb(0.6, 0.4, 0.84);
        let dark = shade(purple, true).to_srgba();
        let light = shade(purple, false).to_srgba();
        let p = purple.to_srgba();
        for (d, l, v) in [
            (dark.red, light.red, p.red),
            (dark.green, light.green, p.green),
            (dark.blue, light.blue, p.blue),
        ] {
            assert!(d < v && v < l, "{d} < {v} < {l}");
        }
        // The same hue: blue stays the largest part of either.
        assert!(dark.blue > dark.red && light.blue > light.red);
    }
}
