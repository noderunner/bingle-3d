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

use crate::appearance::{Appearances, AreasLook};
use crate::board::{CELL_SCALE, CellShape, Footing, Layout, PICTURE_LIFT, Surface};
use crate::counts;
use crate::highlight::{self, Outline, Trace};
use crate::loading::{Rehearse, Stage};
use crate::look;
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::table::{LastMarks, Table};

pub struct LastMovePlugin;

impl Plugin for LastMovePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .init_resource::<Made>()
            .add_systems(Update, show)
            .add_systems(Rehearse, rehearse);
    }
}

/// How far a started square's ring goes towards black, and every other towards white. A line on
/// a picture's areas as thin as its ink (`bands`) goes half as far towards black: as dark as a
/// band is, so thin a line would read as the ink itself, not as the seat's paint.
const DARKER: f32 = 0.4;
const LINE_DARKER: f32 = 0.2;
const LIGHTER: f32 = 0.35;

/// How much of a square's own wood shows through its tint.
const SEEN: f32 = 0.72;

/// How wide the band round an area of the last move is, in metres, where the look does not say
/// how wide its picture's lines between areas are (`AreasLook::line`), and how far over the
/// area's light's ring it lies (`highlight.rs`).
const AREA_BAND: f32 = 0.012;
const AREA_LIFT: f32 = 0.0004;

/// Where the look says how wide the picture's line between two areas is, the band is as wide
/// and lies on that line, the line taking the seat's paint: in two halves, its outer one beyond
/// the area's outline, its inner one within it. It lies `LINE_LIFT` over what the area shows
/// (the picture, or a plate of its own), under the area's top: raised as far as a band of its
/// own width is, it would be seen beside the line from any angle but straight down. An inner
/// half lies `AREA_STEP` over an outer one, and an end's over a start's: where two areas of the
/// move share a side, each one's inner half covers the other's outer half, so the line is split
/// down its middle between their shades; and no two halves in different shades ever lie at one
/// height, where they would flicker as they fought.
const LINE_LIFT: f32 = 0.00005;
const AREA_STEP: f32 = 0.00002;

/// The bands round an area of the last move whose `top` is that high over its entity, and what
/// it shows (the picture, or a plate of its own) `shown` high: each from how far in from its
/// outline to how far (out, where less than nothing), and how high over its entity. One of its
/// own width drawn in from its edge, over its top and its light's ring; or, where the picture's
/// line is `line` wide, two halves of one as wide lying on the line (`LINE_LIFT`, `AREA_STEP`).
fn bands(line: Option<f32>, started: bool, top: f32, shown: f32) -> Vec<(f32, f32, f32)> {
    let on = |inner: bool| {
        shown + LINE_LIFT + AREA_STEP * f32::from(2 * u8::from(inner) + u8::from(!started))
    };
    match line {
        None => vec![(0.0, AREA_BAND, top + highlight::RING_LIFT + AREA_LIFT)],
        Some(width) => vec![(-width / 2.0, 0.0, on(false)), (0.0, width / 2.0, on(true))],
    }
}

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

/// What marks a square or an area of the last move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A band round an area.
    Band,
    /// A square or a hexagon tinted whole.
    Tint,
    /// A ring round a point, or in a cell of another shape.
    Ring,
}

impl Kind {
    fn of(surface: Surface) -> Self {
        match surface {
            Surface::Areas => Kind::Band,
            Surface::Cells(CellShape::Square | CellShape::Hexagon)
            | Surface::Table(CellShape::Square | CellShape::Hexagon) => Kind::Tint,
            _ => Kind::Ring,
        }
    }

    /// Its material, in a shade of a paint.
    fn material(self, shade: Srgba) -> StandardMaterial {
        match self {
            // Seen from either side: the band's winding is the light's.
            Kind::Band => StandardMaterial {
                cull_mode: None,
                double_sided: true,
                ..counts::flat(Color::Srgba(shade))
            },
            Kind::Tint => StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                ..counts::flat(Color::Srgba(shade.with_alpha(SEEN)))
            },
            Kind::Ring => counts::flat(Color::Srgba(shade)),
        }
    }
}

/// The mesh of a tint or a ring, on squares that far apart.
fn mark(surface: Surface, pitch: f32) -> Mesh {
    match surface {
        Surface::Cells(shape @ (CellShape::Square | CellShape::Hexagon))
        | Surface::Table(shape @ (CellShape::Square | CellShape::Hexagon)) => {
            shape.flat(pitch * CELL_SCALE)
        }
        _ => Torus::new(pitch * 0.40, pitch * 0.47).into(),
    }
}

/// A seat's paint in the shade of a square: darker where a piece started, lighter elsewhere.
pub fn shade(paint: Color, started: bool) -> Color {
    shade_by(paint, started, DARKER)
}

/// The same, `darker` of the way towards black where a piece started.
fn shade_by(paint: Color, started: bool, darker: f32) -> Color {
    let c = paint.to_srgba();
    let towards = |v: f32| {
        if started {
            v * (1.0 - darker)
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
    let surface = Surface::of(&table.info.board, look);
    let kind = Kind::of(surface);
    let tinted = kind == Kind::Tint;
    if kind == Kind::Band {
        let pictured = look.and_then(|l| l.board.areas());
        let line = pictured.and_then(AreasLook::line_width);
        for (area, spot, outline) in &areas {
            let Some((_, started)) = marks.squares.iter().find(|(s, _)| *s == spot.0) else {
                continue;
            };
            if outline.trace != Trace::Area {
                continue;
            }
            let darker = if line.is_some() { LINE_DARKER } else { DARKER };
            let c = shade_by(paint, *started, darker).to_srgba();
            let material = made
                .paints
                .entry((
                    [c.red.to_bits(), c.green.to_bits(), c.blue.to_bits()],
                    false,
                ))
                .or_insert_with(|| materials.add(kind.material(c)))
                .clone();
            // What the area shows: the picture, a little over its entity, or a plate of
            // its own at its top (`board.rs`).
            let plate = pictured
                .and_then(|p| p.at.get(&spot.0))
                .is_some_and(|a| a.plate.is_some());
            let shown = if plate { outline.top } else { PICTURE_LIFT };
            for (from, to, y) in bands(line, *started, outline.top, shown) {
                drawn.things.push(
                    commands
                        .spawn((
                            Name::new(format!("Last move {}", spot.0)),
                            Ring,
                            Mesh3d(meshes.add(highlight::area_band(outline, from, to, y))),
                            MeshMaterial3d(material.clone()),
                            Transform::default(),
                            NotShadowCaster,
                            NotShadowReceiver,
                            Pickable::IGNORE,
                            ChildOf(area),
                        ))
                        .id(),
                );
            }
        }
        return;
    }
    let mark = meshes.add(mark(surface, footing.pitch));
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
            .or_insert_with(|| materials.add(kind.material(c)))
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

/// One mark as this game's are, before anything has moved (`loading.rs`).
fn rehearse(
    mut commands: Commands,
    stage: Stage,
    watch: Res<WatchStatus>,
    boards: Query<&Footing>,
    areas: Query<&Outline, With<Spot>>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let painted = watch.table.as_ref().filter(|t| t.info.seats.len() >= 3);
    let (Some(table), Ok(footing)) = (painted, boards.single()) else {
        return;
    };
    let surface = Surface::of(&table.info.board, stage.look());
    let kind = Kind::of(surface);
    let mesh = if kind == Kind::Band {
        let Some(outline) = areas.iter().find(|o| o.trace == Trace::Area) else {
            return;
        };
        highlight::area_band(outline, 0.0, AREA_BAND, 0.0)
    } else {
        mark(surface, footing.pitch)
    };
    let on = crate::loading::speck(&mut commands);
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(kind.material(Srgba::WHITE))),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        Pickable::IGNORE,
        ChildOf(on),
    ));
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
        // A line as thin as a picture's ink is darker where a piece started, but less dark.
        let line = shade_by(purple, true, LINE_DARKER).to_srgba();
        assert!(dark.blue < line.blue && line.blue < p.blue);
        assert_eq!(shade_by(purple, false, LINE_DARKER), shade(purple, false));
    }

    #[test]
    fn an_areas_band_lies_on_the_pictures_line_as_wide_as_the_look_says_it_is() {
        use crate::appearance::Appearance;
        let line_of = |text: &str| {
            Appearance::parse(text)
                .unwrap()
                .board
                .areas()
                .and_then(AreasLook::line_width)
        };
        // An area's top, and the picture under it.
        let (top, shown) = (0.0003, 0.0001);
        // Without the line's width, one band of its own, drawn in from the area's edge over its
        // top and its light's ring, as it always was.
        let unsaid = line_of(crate::areas::MADE_UP);
        for started in [true, false] {
            assert_eq!(
                bands(unsaid, started, top, shown),
                [(0.0, AREA_BAND, top + highlight::RING_LIFT + AREA_LIFT)]
            );
        }
        // With it (0.015 of the made-up canvas's units, 1.5 mm on the table), as wide as the
        // line and centred on the outline, where the picture draws it.
        let line = line_of(
            &crate::areas::MADE_UP.replace("canvas = [8, 8]", "canvas = [8, 8]\nline = 0.015"),
        );
        let width = line.unwrap();
        assert!((width - 0.0015).abs() < 1e-7);
        let (start, end) = (
            bands(line, true, top, shown),
            bands(line, false, top, shown),
        );
        for halves in [&start, &end] {
            let [outer, inner] = halves[..] else {
                panic!("two halves: {halves:?}");
            };
            assert_eq!(
                (outer.0, outer.1, inner.0, inner.1),
                (-width / 2.0, 0.0, 0.0, width / 2.0)
            );
        }
        // On the picture, under the area's top: seen from the camera's usual height (41 degrees
        // off straight down), beside the line by less than a tenth of its width.
        let heights: Vec<f32> = start.iter().chain(&end).map(|b| b.2).collect();
        for (i, a) in heights.iter().enumerate() {
            assert!(*a > shown && *a < top, "{heights:?}");
            assert!((a - shown) * 41f32.to_radians().tan() < width / 10.0);
            // No two halves at one height.
            for b in &heights[i + 1..] {
                assert!((a - b).abs() >= AREA_STEP * 0.99, "{heights:?}");
            }
        }
        // Where a start and an end share a side, each one's inner half lies over the other's
        // outer half.
        assert!(start[1].2 > end[0].2 && end[1].2 > start[0].2);
        // An area drawn as a plate of its own has its band on the plate.
        assert!(
            bands(line, true, top, top)
                .iter()
                .all(|b| b.2 > top && b.2 < top + highlight::RING_LIFT)
        );
    }
}
