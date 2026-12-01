//! A board of words lying in front of each seat, for a game whose look has `[seat_boards]`: the
//! board a player keeps in front of them, which says whose place it is. A thin board turned to
//! read from its seat, with a band in the seat's paint along its far side, the seat's label
//! (the server's) in large letters, and under it the look's own lines, the same on every
//! seat's board. The words are engraved with the client's own glyphs, set as type is
//! (`coordinates::words`). It only shows: it takes no click, and a game whose look does not
//! ask has none.
//!
//! Where the boards lie (`places`), how far they reach (`reach`) and what one says where
//! (`sheet`) are plain arithmetic with no game in it; `spawn` draws them for the board
//! (`board.rs`), which knows what else lies beside it.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::coordinates;
use crate::look;
use crate::net::api::SeatDef;
use crate::slab::{self, Rim};

/// How wide a seat's board is and how deep (from its far side to its seat's), in metres, when
/// its look does not say: a little under a sheet of A5 on its side.
pub const SIZE: Vec2 = Vec2::new(0.20, 0.13);
/// The least and the most a look may say it measures either way, in metres.
pub const SIZES: std::ops::RangeInclusive<f32> = 0.05..=0.5;
/// The most lines of its own words a look may put under the label, and the most characters
/// one may have.
pub const LINES: usize = 3;
pub const LINE_MOST: usize = 48;
/// How thick it is: a board, not a card.
pub const HEIGHT: f32 = 0.003;
/// Between a seat's board and what lies between it and the table's middle (the game's board,
/// a tray, a supply), and the least between two seats' boards.
pub const GAP: f32 = 0.015;
/// Its corners' radius.
const CORNER: f32 = 0.006;
/// How far over its top what is printed on it lies, so it is not lost in it.
const PRINT: f32 = 0.0002;
/// The dark line round the band, which a pale seat's paint would be lost without.
const RULE: f32 = 0.0007;

// What it says where, in shares of its depth from its middle (towards its seat is more).
/// Round the band and the words: the board's own material to its edge.
const EDGE: f32 = 0.06;
/// The band's depth, along the far side.
const BAND: f32 = 0.14;
/// The label: a glyph's cell (its small letters a third of that high), and its cells' middle.
const LABEL: f32 = 0.30;
const LABEL_AT: f32 = -0.17;
/// The look's lines: a glyph's cell, the first line's middle, and from one line to the next.
const LINE: f32 = 0.19;
const LINE_AT: f32 = 0.06;
const LINE_STEP: f32 = 0.115;

// The band, the label and the most lines lie on the board one under another, clear of its edge.
const _: () = assert!(EDGE + BAND - 0.5 < LABEL_AT - LABEL * coordinates::WORDS_OVER);
const _: () =
    assert!(LABEL_AT + LABEL * coordinates::WORDS_UNDER < LINE_AT - LINE * coordinates::WORDS_OVER);
const _: () = assert!(
    LINE_AT + (LINES - 1) as f32 * LINE_STEP + LINE * coordinates::WORDS_UNDER < 0.5 - EDGE
);

/// Where each of `seats` seats' board lies on the table (x, z), and how it is turned to read
/// from its seat: on the line from the table's middle to the seat (the seats sit round the
/// table as `bowls::places` has them, the first on the player's side), its far side `GAP`
/// beyond the game's board (`outline`) and beyond whatever of `taken`, the boxes of what lies
/// beside that, is between it and the table's middle. No two seats' boards meet, however
/// small the game's board and however many the seats: each keeps to its own seat's share of
/// the table round the middle.
pub fn places(seats: usize, outline: &[Vec2], taken: &[Rect], size: Vec2) -> Vec<(Vec2, f32)> {
    let half = size / 2.0;
    // As far out as a board is wholly within its seat's share: its far corners on the lines
    // that part it from its neighbours' shares, half the gap short of them.
    let apart = match seats {
        0..=2 => 0.0,
        n => (half.x + GAP / 2.0) / (PI / n as f32).tan(),
    };
    (0..seats)
        .map(|i| {
            let turn = TAU * i as f32 / seats as f32;
            let back = Vec2::new(turn.sin(), turn.cos());
            let right = Vec2::new(turn.cos(), -turn.sin());
            let mut near = outline.iter().fold(0.0f32, |z, p| z.max(p.dot(back)));
            for rect in taken {
                let corners = [
                    rect.min,
                    Vec2::new(rect.max.x, rect.min.y),
                    rect.max,
                    Vec2::new(rect.min.x, rect.max.y),
                ];
                // Only what its own width would cover, were it pushed in to the middle.
                let across = corners.map(|c| c.dot(right));
                let (lo, hi) = across
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| {
                        (lo.min(*x), hi.max(*x))
                    });
                if lo < half.x + GAP && hi > -half.x - GAP {
                    near = corners.iter().fold(near, |z, c| z.max(c.dot(back)));
                }
            }
            (back * ((near + GAP).max(apart) + half.y), turn)
        })
        .collect()
}

/// The corners of a board of `size` lying at `at` turned `turn`, on the table (x, z).
pub fn corners((at, turn): (Vec2, f32), size: Vec2) -> [Vec2; 4] {
    let back = Vec2::new(turn.sin(), turn.cos());
    let right = Vec2::new(turn.cos(), -turn.sin());
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, z)| at + right * x * size.x / 2.0 + back * z * size.y / 2.0)
}

/// How far the boards at `places` reach from the table's middle, for the camera to frame them
/// with the game's board: towards the player (+z), to either side, and away (-z).
pub fn reach(places: &[(Vec2, f32)], size: Vec2) -> (f32, f32, f32) {
    places
        .iter()
        .flat_map(|place| corners(*place, size))
        .fold((0.0f32, 0.0f32, 0.0f32), |(front, beside, far), c| {
            (front.max(c.y), beside.max(c.x.abs()), far.max(-c.y))
        })
}

/// One line of a board's words.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Its glyphs of the atlas, each with its middle's offset from the line's, in cells
    /// (`coordinates::words`).
    pub glyphs: Vec<(usize, f32)>,
    /// How wide it is, in cells.
    pub width: f32,
    /// A glyph's cell, in metres.
    pub cell: f32,
    /// Its cells' middle on the board: how far from the board's towards its seat, in metres.
    pub at: f32,
}

/// What a seat's board of `size` says, and where on it: the seat's `label`, large, then the
/// look's `lines` under it, each as large as its kind is unless it would not fit across the
/// board, when it is as large as fits. A line the atlas has no glyph of is left out, and so
/// are lines after the most a board holds (`LINES`).
pub fn sheet(label: &str, lines: &[String], size: Vec2) -> Vec<Line> {
    let room = size.x - 2.0 * EDGE * size.y;
    let line = |text: &str, cell: f32, at: f32| {
        let (glyphs, width) = coordinates::words(text);
        (!glyphs.is_empty()).then(|| Line {
            glyphs,
            width,
            cell: (cell * size.y).min(room / width),
            at: at * size.y,
        })
    };
    std::iter::once(line(label, LABEL, LABEL_AT))
        .chain(
            lines
                .iter()
                .take(LINES)
                .enumerate()
                .map(|(i, text)| line(text, LINE, LINE_AT + i as f32 * LINE_STEP)),
        )
        .flatten()
        .collect()
}

/// The band along a board's far side: its middle (x, z) on the board, and its half size.
pub fn band(size: Vec2) -> (Vec2, Vec2) {
    (
        Vec2::new(0.0, (EDGE + BAND / 2.0 - 0.5) * size.y),
        Vec2::new(size.x / 2.0 - EDGE * size.y, BAND / 2.0 * size.y),
    )
}

/// A band's paint: the seat's, as a lacquer that is no mirror.
pub fn band_paint(paint: Color) -> look::MaterialSpec {
    let c = paint.to_srgba();
    look::MaterialSpec {
        tint: Some([c.red, c.green, c.blue]),
        roughness: Some(0.55),
        clearcoat: Some(0.15),
        clearcoat_roughness: Some(0.4),
        ..default()
    }
}

/// The line round a band: a dark ink, matt.
pub fn rule() -> look::MaterialSpec {
    look::MaterialSpec {
        tint: Some([0.13, 0.10, 0.08]),
        roughness: Some(0.8),
        ..default()
    }
}

/// A seat's board on the table: whose it is, and the label it says.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct SeatBoard {
    pub seat: u32,
    pub label: String,
}

/// What the boards of one game are drawn with: what they are made of, the cut their words
/// are engraved with (`coordinates::engraving`), and the line round their bands (`rule`).
pub struct Made {
    pub board: Handle<StandardMaterial>,
    pub ink: Handle<StandardMaterial>,
    pub rule: Handle<StandardMaterial>,
}

/// Lays a board of `size` for each of `seats` at its place of `places` (`places`), as
/// children of `root`: each with its seat's band (`bands`, by the seat's color), its label and
/// the look's `lines`.
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    root: Entity,
    made: &Made,
    bands: &HashMap<String, Handle<StandardMaterial>>,
    seats: &[SeatDef],
    places: &[(Vec2, f32)],
    (size, lines): (Vec2, &[String]),
) {
    let half = size / 2.0 - Vec2::splat(CORNER);
    let box_corners =
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| half * Vec2::new(x, z));
    let outline = slab::grown(&slab::hull(&box_corners), CORNER, 4);
    let rim = Rim {
        height: HEIGHT,
        radius: 0.001,
        steps: 3,
    };
    let edges: Vec<usize> = (0..outline.len()).collect();
    let (band_at, band_half) = band(size);
    // The band lies on its rule, which shows as a line round it.
    let mut flat = |grown: f32, over: f32| {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| (band_half + Vec2::splat(grown)) * Vec2::new(x, z));
        meshes.add(slab::flat_cells(&[band_at], &corners, HEIGHT + over))
    };
    let (rule_mesh, band_mesh) = (flat(RULE, PRINT), flat(0.0, 2.0 * PRINT));
    // The look's lines are the same on every board, and so one mesh each.
    let mut words: HashMap<Vec<(usize, u32)>, Handle<Mesh>> = HashMap::new();
    for (seat, place) in seats.iter().zip(places) {
        let at = Transform::from_xyz(place.0.x, 0.0, place.0.y)
            .with_rotation(Quat::from_rotation_y(place.1));
        let uv = |mesh: Mesh| look::world_uvs(mesh, at.translation);
        let board = commands
            .spawn((
                Name::new(format!("Seat board of seat {}", seat.seat)),
                SeatBoard {
                    seat: seat.seat,
                    label: seat.label.clone(),
                },
                Mesh3d(meshes.add(uv(slab::top(&outline, &rim)))),
                MeshMaterial3d(made.board.clone()),
                at,
                Visibility::default(),
                ChildOf(root),
            ))
            .id();
        commands.spawn((
            Name::new("Seat board's edge"),
            Mesh3d(meshes.add(uv(slab::side(&outline, &rim, &edges)))),
            MeshMaterial3d(made.board.clone()),
            ChildOf(board),
        ));
        if let Some(paint) = bands.get(&seat.color) {
            commands.spawn((
                Name::new("Seat board's rule"),
                Mesh3d(rule_mesh.clone()),
                MeshMaterial3d(made.rule.clone()),
                ChildOf(board),
            ));
            commands.spawn((
                Name::new("Seat board's band"),
                Mesh3d(band_mesh.clone()),
                MeshMaterial3d(paint.clone()),
                ChildOf(board),
            ));
        }
        for line in sheet(&seat.label, lines, size) {
            let key = line
                .glyphs
                .iter()
                .map(|(glyph, at)| (*glyph, at.to_bits()))
                .collect();
            let mesh = words
                .entry(key)
                .or_insert_with(|| meshes.add(coordinates::lying(&line.glyphs)))
                .clone();
            commands.spawn((
                Name::new("Seat board's words"),
                Mesh3d(mesh),
                MeshMaterial3d(made.ink.clone()),
                Transform::from_xyz(0.0, HEIGHT + PRINT, line.at)
                    .with_scale(Vec3::splat(line.cell)),
                ChildOf(board),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A board of cells 0.3 m square, with its margin, as an outline.
    fn square(half: f32) -> Vec<Vec2> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| Vec2::new(x, z) * half)
            .to_vec()
    }

    /// A map 0.9 m wide and half as deep.
    fn wide() -> Vec<Vec2> {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| Vec2::new(x * 0.45, z * 0.2245))
            .to_vec()
    }

    /// Whether two convex outlines on the table meet: no line along a side of either has
    /// them on its two sides.
    fn meet(a: &[Vec2], b: &[Vec2]) -> bool {
        let parted = |a: &[Vec2], b: &[Vec2]| {
            (0..a.len()).any(|i| {
                let across = (a[(i + 1) % a.len()] - a[i]).perp();
                let span = |shape: &[Vec2]| {
                    shape
                        .iter()
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                            (lo.min(p.dot(across)), hi.max(p.dot(across)))
                        })
                };
                let ((a_lo, a_hi), (b_lo, b_hi)) = (span(a), span(b));
                a_hi <= b_lo || b_hi <= a_lo
            })
        };
        !parted(a, b) && !parted(b, a)
    }

    fn rect_corners(rect: &Rect) -> [Vec2; 4] {
        [
            rect.min,
            Vec2::new(rect.max.x, rect.min.y),
            rect.max,
            Vec2::new(rect.min.x, rect.max.y),
        ]
    }

    #[test]
    fn each_seats_board_lies_before_its_seat_and_reads_from_it() {
        let outline = square(0.15);
        let at = places(2, &outline, &[], SIZE);
        // The first seat's on the player's side, its far side a gap beyond the game's board,
        // as it lies; the second's across the table, turned half way round.
        assert!(at[0].0.distance(Vec2::new(0.0, 0.15 + GAP + SIZE.y / 2.0)) < 1e-6);
        assert_eq!(at[0].1, 0.0);
        assert!(at[1].0.distance(-at[0].0) < 1e-6);
        assert!((at[1].1 - PI).abs() < 1e-6);
        // Four have a side each: the second at the first's left as the table turns, on +x.
        let four = places(4, &outline, &[], SIZE);
        assert!(four[1].0.x > 0.15 && four[1].0.y.abs() < 1e-6);
        assert!(four[3].0.distance(Vec2::new(-four[1].0.x, 0.0)) < 1e-6);
        // Turned, its width runs along its side of the table.
        let side = corners(four[1], SIZE);
        let (lo, hi) = side.iter().fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(lo, hi), c| (lo.min(*c), hi.max(*c)),
        );
        assert!((hi.y - lo.y - SIZE.x).abs() < 1e-6 && (hi.x - lo.x - SIZE.y).abs() < 1e-6);
        assert!(places(0, &outline, &[], SIZE).is_empty());
        // One seat alone has its board before it too.
        assert!(places(1, &outline, &[], SIZE)[0].0.distance(at[0].0) < 1e-6);
    }

    #[test]
    fn no_seats_board_meets_anothers_or_the_games_board() {
        // A small board, a usual one, and a map wider than deep; the usual size, a large one
        // and a narrow one.
        for outline in [square(0.04), square(0.15), wide()] {
            for size in [SIZE, Vec2::new(0.5, 0.3), Vec2::new(0.05, 0.2)] {
                for seats in 2..=6 {
                    let at = places(seats, &outline, &[], size);
                    assert_eq!(at.len(), seats);
                    let boards: Vec<[Vec2; 4]> = at.iter().map(|p| corners(*p, size)).collect();
                    for (i, board) in boards.iter().enumerate() {
                        assert!(
                            !meet(board, &outline),
                            "{seats} seats, {size}: seat {i}'s on the game's board"
                        );
                        for (k, other) in boards.iter().enumerate().skip(i + 1) {
                            assert!(
                                !meet(board, other),
                                "{seats} seats, {size}: seats {i} and {k} meet"
                            );
                        }
                    }
                }
            }
        }
        // Round a map 0.9 m wide, five boards of the usual size lie just beyond it: the game's
        // board decides how far out they are, not their neighbours.
        let five = places(5, &wide(), &[], SIZE);
        assert!((five[0].0.y - (0.2245 + GAP + SIZE.y / 2.0)).abs() < 1e-6);
        // Round a small board, their neighbours do.
        let six = places(6, &square(0.04), &[], SIZE);
        assert!(six[0].0.y > 0.04 + GAP + SIZE.y / 2.0 + 0.05);
    }

    #[test]
    fn a_seats_board_lies_beyond_what_is_between_it_and_the_games_board() {
        let outline = square(0.15);
        let plain = places(4, &outline, &[], SIZE);
        // A tray before the first seat, a supply along the board's right side (before the
        // second seat), and a bowl at the far left corner, before nobody's board.
        let tray = Rect::new(-0.08, 0.16, 0.08, 0.20);
        let supply = Rect::new(0.16, -0.12, 0.19, 0.15);
        let bowl = Rect::new(-0.30, -0.30, -0.22, -0.22);
        let taken = [tray, supply, bowl];
        let at = places(4, &outline, &taken, SIZE);
        assert!((at[0].0.y - (0.20 + GAP + SIZE.y / 2.0)).abs() < 1e-6);
        assert!((at[1].0.x - (0.19 + GAP + SIZE.y / 2.0)).abs() < 1e-6);
        assert_eq!(at[2], plain[2]);
        assert_eq!(at[3], plain[3]);
        for (i, place) in at.iter().enumerate() {
            let board = corners(*place, SIZE);
            for rect in &taken {
                assert!(!meet(&board, &rect_corners(rect)), "seat {i}'s on {rect:?}");
            }
        }
        // What lies there reaches the camera's frame: towards the player, either side, away.
        let (front, beside, far) = reach(&at, SIZE);
        assert!((front - (0.20 + GAP + SIZE.y)).abs() < 1e-6);
        assert!((beside - (0.19 + GAP + SIZE.y)).abs() < 1e-6);
        assert!((far - (0.15 + GAP + SIZE.y)).abs() < 1e-6);
        assert_eq!(reach(&[], SIZE), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_board_says_its_seats_label_large_and_the_looks_lines_under_it() {
        let lines = ["Player board".to_string(), "Round 1".to_string()];
        let says = sheet("Moss Wardens", &lines, SIZE);
        assert_eq!(says.len(), 3);
        let (label, first, second) = (&says[0], &says[1], &says[2]);
        // The label over the lines, larger than they are, each one under the last.
        assert!(label.at < first.at && first.at < second.at);
        assert!(label.cell > first.cell * 1.4);
        assert_eq!(first.cell, second.cell);
        assert_eq!(label.glyphs.len(), 11, "its letters: a space is no glyph");
        // Every line within the board's width, and one under another without touching.
        let (band_at, band_half) = band(SIZE);
        assert!(band_half.x < SIZE.x / 2.0 && band_at.y - band_half.y > -SIZE.y / 2.0);
        let mut floor = band_at.y + band_half.y;
        for line in &says {
            assert!(line.width * line.cell <= SIZE.x - 0.01, "{line:?}");
            let top = line.at - coordinates::WORDS_OVER * line.cell;
            assert!(top > floor, "{line:?} under what is over it");
            floor = line.at + coordinates::WORDS_UNDER * line.cell;
        }
        assert!(floor < SIZE.y / 2.0, "on the board");
        // A long label is as large as fits, and no larger; a short one is not made larger.
        let long = &sheet("The Most Serene Republic of the Marsh", &[], SIZE)[0];
        assert!(long.cell < label.cell);
        assert!((long.width * long.cell - (SIZE.x - 2.0 * EDGE * SIZE.y)).abs() < 1e-5);
        assert_eq!(sheet("Red", &[], SIZE)[0].cell, LABEL * SIZE.y);
        // A label the client has no glyphs for leaves the lines where they are; lines past
        // the most a board holds are left out.
        let many: Vec<String> = (1..=5).map(|i| format!("line {i}")).collect();
        let unnamed = sheet("???", &many, SIZE);
        assert_eq!(unnamed.len(), LINES);
        assert_eq!(unnamed[0].at, first.at);
        // On a board of another size everything is in proportion to its depth.
        let small = sheet("Moss Wardens", &lines, SIZE / 2.0);
        assert!((small[0].cell - label.cell / 2.0).abs() < 1e-6);
        assert!((small[1].at - first.at / 2.0).abs() < 1e-6);
    }
}
