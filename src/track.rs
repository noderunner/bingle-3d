//! A track cut into the board's margin, for a game whose look has `[track]`: a row of round
//! spaces sunk into the slab's top, one for each number of a list the view keeps (what each
//! step costs), the number engraved on the space's floor, and one more past the last with a
//! piece lying in it (the end). A marker stands in the space the view says: a shadow of a
//! seat's light in the look's paint (`highlight::Beacon`, dark), round the space and rising from
//! it. Nothing of it takes a click.
//!
//! Where the row lies (`row`) is plain arithmetic with no game in it: along a side of the
//! margin, in the longest stretch the seats' emblems and what lies beside them leave free
//! (`[emblems] reach`), the far side first where two are as long; the board cuts the spaces
//! and lays the numbers (`board.rs`), and `mark` here puts the marker where the view says.

use bevy::prelude::*;

use crate::highlight::Beacon;
use crate::net::WatchStatus;

pub struct TrackPlugin;

impl Plugin for TrackPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>().add_systems(Update, mark);
    }
}

/// A track on the board: where the view says which space its marker stands in, and how the
/// marker is drawn (the paint of its shadow, the radius of a space and the height of the top
/// round it, in a space's own space).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Track {
    pub view: String,
    pub at: String,
    pub marker: Color,
    pub radius: f32,
    pub top: f32,
}

/// One of a track's spaces, by its place in the row from the first: a child of its [`Track`],
/// its middle on the table.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space(pub usize);

/// Where a track's spaces lie: each one's middle on the table, in order, and how wide each is.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub centres: Vec<Vec2>,
    pub size: f32,
}

/// The most of the margin's width a space may take.
const ACROSS_MARGIN: f32 = 0.8;
/// How far apart two stretches' lengths may be and still count as as long as each other.
const AS_LONG: f32 = 0.002;

/// Where a row of `count` spaces `size` across and `gap` apart lies in the margin round
/// `playing` (a convex outline about the table's middle, counter-clockwise, `margin` wide all
/// round): along the middle of the margin by one of the outline's sides, centred in the longest
/// stretch of it that what lies there (`taken`, each from one end to the other on the table,
/// of which those across the margin by a side keep it clear) leaves free; of stretches as
/// long, the one farthest from the player's side (-z). The first space is at the left as the
/// player's side (+z) sees it, or at the far end of a side running towards it. Smaller where
/// the stretch is shorter than the row, or the margin narrower than a space. None with no
/// space, or no room at all.
pub fn row(
    playing: &[Vec2],
    margin: f32,
    taken: &[(Vec2, Vec2)],
    count: usize,
    size: f32,
    gap: f32,
) -> Option<Row> {
    let positive = |x: f32| x.is_finite() && x > 0.0;
    if count == 0 || playing.len() < 3 || !positive(size) || !positive(margin) {
        return None;
    }
    let length = |size: f32, gap: f32| count as f32 * size + (count - 1) as f32 * gap;
    // The margin's width bounds a space, and so the row, the gaps shrinking with it.
    let narrow = (margin * ACROSS_MARGIN / size).min(1.0);
    let (size, gap) = (size * narrow, gap * narrow);
    let mut best: Option<(f32, f32, Vec2, Vec2)> = None;
    for i in 0..playing.len() {
        let (a, b) = (playing[i], playing[(i + 1) % playing.len()]);
        let along = (b - a).normalize_or_zero();
        let side = (b - a).length();
        if side <= 0.0 {
            continue;
        }
        let out = Vec2::new(along.y, -along.x);
        let start = a + out * margin / 2.0;
        // What lies across this side's margin, as stretches along it.
        let mut blocked: Vec<(f32, f32)> = taken
            .iter()
            .filter(|(p, q)| {
                [p, q]
                    .iter()
                    .all(|x| ((**x - start).dot(out)).abs() <= margin / 2.0)
            })
            .map(|(p, q)| {
                let (s, t) = ((*p - start).dot(along), (*q - start).dot(along));
                (s.min(t) - gap, s.max(t) + gap)
            })
            .collect();
        blocked.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = 0.0f32;
        let mut free: Vec<(f32, f32)> = Vec::new();
        for (s, t) in blocked {
            if s > from {
                free.push((from, s.min(side)));
            }
            from = from.max(t);
        }
        if from < side {
            free.push((from, side));
        }
        for (s, t) in free {
            let long = t - s;
            let middle = start + along * (s + t) / 2.0;
            let better = match best {
                None => true,
                Some((l, _, m, _)) => long > l + AS_LONG || (long > l - AS_LONG && middle.y < m.y),
            };
            if better && long > 0.0 {
                best = Some((long, s, middle, along));
            }
        }
    }
    let (long, _, middle, mut along) = best?;
    // The first space at the left as the player's side sees it, or the far end of a side that
    // runs towards them.
    if along.x < -1e-4 || (along.x.abs() <= 1e-4 && along.y < 0.0) {
        along = -along;
    }
    // The row as long as the stretch at most.
    let fit = (long / length(size, gap)).min(1.0);
    let (size, gap) = (size * fit, gap * fit);
    let first = middle - along * (length(size, gap) - size) / 2.0;
    Some(Row {
        centres: (0..count)
            .map(|k| first + along * k as f32 * (size + gap))
            .collect(),
        size,
    })
}

/// Puts the marker in the space the view says, of each track: a dark beacon in its paint on
/// that space, and on no other. None where the view says none, or a space past the row.
fn mark(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    tracks: Query<(&Track, &Children)>,
    spaces: Query<(Entity, &Space, Has<Beacon>)>,
) {
    let Some(table) = watch.table.as_ref() else {
        return;
    };
    for (track, children) in &tracks {
        let at = table
            .state
            .state
            .view_number(&track.view, &track.at)
            .and_then(|n| usize::try_from(n).ok());
        for (entity, space, has) in children.iter().filter_map(|c| spaces.get(c).ok()) {
            match (at == Some(space.0), has) {
                (true, false) => {
                    commands.entity(entity).insert(Beacon {
                        paint: track.marker,
                        radius: track.radius,
                        top: track.top,
                        dark: true,
                    });
                }
                (false, true) => {
                    commands.entity(entity).remove::<Beacon>();
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slab;

    /// A map 0.9 m wide and half as deep, as an outline about the table's middle.
    fn wide() -> Vec<Vec2> {
        slab::hull(
            &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, z)| Vec2::new(x * 0.45, z * 0.225)),
        )
    }

    /// What lies round a seat's emblem in the middle of each side's margin, 0.12 wide: from
    /// 0.1 to its seat's left to 0.06 to its right.
    fn seats() -> Vec<(Vec2, Vec2)> {
        // Each seat's middle, and its right as it sits.
        [
            (Vec2::new(0.0, 0.285), Vec2::X),
            (Vec2::new(0.51, 0.0), Vec2::NEG_Y),
            (Vec2::new(0.0, -0.285), Vec2::NEG_X),
            (Vec2::new(-0.51, 0.0), Vec2::Y),
        ]
        .map(|(at, right)| (at - right * 0.1, at + right * 0.06))
        .to_vec()
    }

    #[test]
    fn a_row_lies_in_the_longest_free_stretch_of_the_far_side_in_the_margins_middle() {
        let row = row(&wide(), 0.12, &seats(), 9, 0.03, 0.006).unwrap();
        assert_eq!(row.centres.len(), 9);
        assert_eq!(row.size, 0.03);
        // Along the far side, half way across its margin.
        assert!(
            row.centres.iter().all(|c| (c.y + 0.285).abs() < 1e-5),
            "{row:?}"
        );
        // Its seat's left there is towards +x: the longer stretch is towards -x, from the
        // side's end to 0.06 short of the seat's middle, less a gap.
        let (lo, hi) = (-0.45, -0.06 - 0.006);
        let middle = row.centres.iter().map(|c| c.x).sum::<f32>() / 9.0;
        assert!((middle - (lo + hi) / 2.0).abs() < 1e-5, "{middle}");
        // Left to right as the player's side sees it, each a space and a gap from the last.
        for pair in row.centres.windows(2) {
            assert!((pair[0].distance(pair[1]) - 0.036).abs() < 1e-5);
            assert!(pair[0].x < pair[1].x);
        }
    }

    #[test]
    fn a_row_shrinks_to_its_stretch_and_to_the_margin_and_needs_a_space() {
        // Eleven spaces do not fit in 0.384: all of it, each space smaller.
        let long = row(&wide(), 0.12, &seats(), 11, 0.03, 0.006).unwrap();
        let length = 11.0 * long.size + 10.0 * long.size * 0.2;
        assert!((length - 0.384).abs() < 1e-4, "{length}");
        assert!(long.size < 0.03);
        // A narrow margin: no wider than most of it.
        let narrow = row(&wide(), 0.03, &[], 3, 0.03, 0.006).unwrap();
        assert!((narrow.size - 0.024).abs() < 1e-6);
        // Nothing round the board: the far side's whole length, centred.
        let free = row(&wide(), 0.12, &[], 3, 0.03, 0.006).unwrap();
        assert!(free.centres[1].distance(Vec2::new(0.0, -0.285)) < 1e-5);
        assert_eq!(row(&wide(), 0.12, &[], 0, 0.03, 0.006), None);
        assert_eq!(row(&[], 0.12, &[], 3, 0.03, 0.006), None);
    }

    #[test]
    fn the_marker_stands_in_the_space_the_view_says_and_moves_with_it() {
        let table_with_view = |view: serde_json::Value| {
            let mut opened = crate::net::tests::opened();
            opened.state.state =
                serde_json::from_value(serde_json::json!({"cells": {}, "ext": {"view": view}}))
                    .unwrap();
            crate::table::Table::new(opened)
        };
        let mut app = App::new();
        app.add_plugins(TrackPlugin);
        let track = app
            .world_mut()
            .spawn(Track {
                view: "steps".into(),
                at: "marker".into(),
                marker: Color::BLACK,
                radius: 0.015,
                top: 0.03,
            })
            .id();
        let spaces: Vec<Entity> = (0..4)
            .map(|k| app.world_mut().spawn((Space(k), ChildOf(track))).id())
            .collect();
        let at = |app: &mut App, n: i64| {
            app.world_mut().resource_mut::<WatchStatus>().table = Some(table_with_view(
                serde_json::json!({"steps": {"track": [5, 6, 7], "marker": n}}),
            ));
            app.update();
            spaces
                .iter()
                .map(|s| app.world().get::<Beacon>(*s).copied())
                .collect::<Vec<_>>()
        };
        let shown = at(&mut app, 1);
        assert!(shown[0].is_none() && shown[2].is_none() && shown[3].is_none());
        let beacon = shown[1].unwrap();
        assert!(beacon.dark && beacon.paint == Color::BLACK && beacon.radius == 0.015);
        // On to the space past the numbers.
        let shown = at(&mut app, 3);
        assert!(shown[..3].iter().all(Option::is_none) && shown[3].is_some());
        // Past the row: none.
        assert!(at(&mut app, 7).iter().all(Option::is_none));
    }
}
