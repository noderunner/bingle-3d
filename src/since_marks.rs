//! The moves the other seats played since the player's last turn, marked on the board
//! (Bingle's `docs/ui.md`, which this follows): each square one of them touched carries a ring
//! in the seat's paint and a plate with the move's number, in the order played; a square more
//! than one touched carries a plate for each (three at most). The table decides which moves
//! and which squares (`Table::since_marks`: from what the moves say, not from comparing
//! positions); this draws them.
//!
//! A plate floats over its square, above what stands there, and turns to whoever looks at it
//! (a headset's eye before a flat camera), as the numbers of `counts.rs` do, so it reads from
//! any side. It is never picked. While *Show again* runs, the plates appear with their moves.
//! Where there are no such moves the last move's own ring is drawn, as it always was
//! (`Table::marks_last_move`).

use std::collections::HashMap;

use bevy::camera::visibility::RenderLayers;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::board::{Footing, Layout};
use crate::coordinates;
use crate::counts::{self, EDGE, PAPER, PLATE, Viewer};
use crate::look;
use crate::net::WatchStatus;
use crate::table::Table;
use crate::textures;

pub struct SinceMarksPlugin;

impl Plugin for SinceMarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .init_resource::<Made>()
            .add_systems(Update, show)
            .add_systems(
                PostUpdate,
                face.before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

/// The most plates one square carries.
const MOST: usize = 3;
/// A figure's cell, as a share of the board's pitch: a plate is a little under a pitch across.
const SIZE: f32 = 0.7;
/// How far over what stands on a square its plate floats, in figures' cells.
const OVER: f32 = 0.25;
/// The space between two plates side by side, in figures' cells.
const BETWEEN: f32 = 0.12;
/// The share of the plate's half height its paper has: the rest is the seat's paint, which is
/// the plate's second cue after its number.
const PAPER_SHARE: f32 = 0.76;
/// The dark outline round the rim, so a seat of a light paint still shows against the paper.
const OUTLINE: f32 = 1.1;

/// One plate: its square's place in the board's space, its number and how far to the right of
/// that place (as the viewer sees it) it stands, in figures' cells.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Plate {
    at: Vec3,
    aside: f32,
    size: f32,
}

/// A ring on a square a move since touched.
#[derive(Component)]
struct Ring;

/// What is drawn, so that it is made again only when it changes.
#[derive(Resource, Default)]
struct Drawn {
    root: Option<Entity>,
    key: Vec<(String, Vec<(usize, u32)>)>,
    things: Vec<Entity>,
}

/// What every plate is drawn with, made when the first is wanted.
#[derive(Resource, Default)]
struct Made {
    paper: Option<Handle<StandardMaterial>>,
    ink: Option<Handle<StandardMaterial>>,
    paints: HashMap<[u32; 3], Handle<StandardMaterial>>,
    figures: HashMap<usize, Handle<Mesh>>,
    plates: HashMap<(usize, u8), Handle<Mesh>>,
    edge: Option<Handle<StandardMaterial>>,
}

/// Where each plate of a row stands to the right of the row's middle, given each one's
/// number of figures: side by side with a little between, the row centred. In figures' cells.
pub fn row(figures: &[usize]) -> Vec<f32> {
    let width = |n: usize| 2.0 * PLATE + n.saturating_sub(1) as f32 * coordinates::UPRIGHT_ADVANCE;
    let total: f32 = figures.iter().map(|n| width(*n)).sum::<f32>()
        + BETWEEN * figures.len().saturating_sub(1) as f32;
    let mut at = -total / 2.0;
    figures
        .iter()
        .map(|n| {
            let middle = at + width(*n) / 2.0;
            at += width(*n) + BETWEEN;
            middle
        })
        .collect()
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
    mut drawn: ResMut<Drawn>,
    mut made: ResMut<Made>,
    server: Res<AssetServer>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let board = roots.single().ok();
    let marks = watch
        .table
        .as_ref()
        .filter(|_| board.is_some())
        .map(Table::since_marks)
        .unwrap_or_default();
    let key: Vec<(String, Vec<(usize, u32)>)> = marks
        .iter()
        .map(|m| (m.square.clone(), m.moves.clone()))
        .collect();
    let root = board.map(|(e, _)| e);
    if drawn.root == root && drawn.key == key {
        return;
    }
    for thing in drawn.things.drain(..) {
        commands.entity(thing).despawn();
    }
    drawn.root = root;
    drawn.key = key;
    let (Some((root, footing)), Some(table), Some(appearances)) =
        (board, watch.table.as_ref(), appearances)
    else {
        return;
    };
    if marks.is_empty() {
        return;
    }
    let look = appearances.for_game(&table.info.id);
    let layout = Layout::of(&table.info.board, look);
    let size = footing.pitch * SIZE;
    let ink = made
        .ink
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color_texture: Some(textures::load(
                    &server,
                    "textures/engraving/glyphs_albedo.png",
                )),
                alpha_mode: AlphaMode::Blend,
                ..counts::flat(Color::WHITE)
            })
        })
        .clone();
    let paper = made
        .paper
        .get_or_insert_with(|| materials.add(counts::flat(PAPER)))
        .clone();
    let edge = made
        .edge
        .get_or_insert_with(|| materials.add(counts::flat(EDGE)))
        .clone();
    let ring = meshes.add(Torus::new(footing.pitch * 0.40, footing.pitch * 0.47));
    for mark in &marks {
        let Some(centre) = layout.centres.get(&mark.square) else {
            continue;
        };
        let stack = table
            .state
            .state
            .cells
            .get(&mark.square)
            .map_or(1, |s| s.len().max(1));
        let top = footing.surface + footing.tallest * stack.min(6) as f32;
        // The ring is in the paint of the last of them to touch the square.
        let last = mark.moves.last().map_or(0, |m| m.1);
        let material_of =
            |paint: Color, made: &mut Made, materials: &mut Assets<StandardMaterial>| {
                let c = paint.to_srgba();
                made.paints
                    .entry([c.red.to_bits(), c.green.to_bits(), c.blue.to_bits()])
                    .or_insert_with(|| materials.add(counts::flat(paint)))
                    .clone()
            };
        let paint = paint_of(table, &appearances, last);
        let ring_material = material_of(paint, &mut made, &mut materials);
        drawn.things.push(
            commands
                .spawn((
                    Name::new(format!("Since mark {}", mark.square)),
                    Ring,
                    Mesh3d(ring.clone()),
                    MeshMaterial3d(ring_material),
                    Transform::from_translation(*centre + Vec3::Y * (footing.surface + 0.0007)),
                    NotShadowCaster,
                    NotShadowReceiver,
                    Pickable::IGNORE,
                    ChildOf(root),
                ))
                .id(),
        );
        let shown: Vec<&(usize, u32)> = mark.moves.iter().take(MOST).collect();
        let figures: Vec<usize> = shown.iter().map(|(n, _)| n.to_string().len()).collect();
        for (&&(n, seat), aside) in shown.iter().zip(row(&figures)) {
            let text = n.to_string();
            let figure = made
                .figures
                .entry(n)
                .or_insert_with(|| meshes.add(coordinates::upright(&text)))
                .clone();
            let mut plate_mesh = |kind: u8| {
                made.plates
                    .entry((text.len(), kind))
                    .or_insert_with(|| {
                        let half = [PLATE * OUTLINE, PLATE, PLATE * PAPER_SHARE][kind as usize];
                        meshes.add(counts::plate(text.len(), half))
                    })
                    .clone()
            };
            let (outline, outer, inner) = (plate_mesh(0), plate_mesh(1), plate_mesh(2));
            let rim = material_of(
                paint_of(table, &appearances, seat),
                &mut made,
                &mut materials,
            );
            let plate = commands
                .spawn((
                    Name::new(format!("Move {n} since yours")),
                    Plate {
                        at: *centre + Vec3::Y * (top + size * (PLATE + OVER)),
                        aside,
                        size,
                    },
                    Transform::from_scale(Vec3::ZERO),
                    Visibility::default(),
                    ChildOf(root),
                ))
                .id();
            for (name, mesh, material, layer) in [
                ("Plate's outline", outline, edge.clone(), 0.0),
                ("Plate's rim", outer, rim, 1.0),
                ("Plate", inner, paper.clone(), 2.0),
                ("Plate's figures", figure, ink.clone(), 3.0),
            ] {
                commands.spawn((
                    Name::new(name),
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    Transform::from_translation(Vec3::Z * counts::LAYER * layer),
                    NotShadowCaster,
                    NotShadowReceiver,
                    Pickable::IGNORE,
                    ChildOf(plate),
                ));
            }
            drawn.things.push(plate);
        }
    }
}

/// Turns each plate to whoever looks at it, and sets it beside the others of its square.
fn face(
    mut plates: Query<(
        &Plate,
        &mut Transform,
        Option<&ChildOf>,
        Option<&RenderLayers>,
    )>,
    places: Query<&GlobalTransform>,
    viewers: Query<Viewer, With<Camera3d>>,
) {
    let ours = RenderLayers::default();
    for (plate, mut transform, parent, layers) in &mut plates {
        let turn =
            counts::turned_to(layers.unwrap_or(&ours), viewers.iter()).unwrap_or(Quat::IDENTITY);
        let frame = parent
            .and_then(|p| places.get(p.parent()).ok())
            .map_or(Quat::IDENTITY, |p| p.rotation());
        let rotation = frame.inverse() * turn;
        let wanted = Transform {
            translation: plate.at + rotation * Vec3::X * (plate.aside * plate.size),
            rotation,
            scale: Vec3::splat(plate.size),
        };
        if *transform != wanted {
            *transform = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plates_of_a_row_stand_side_by_side_about_the_middle() {
        assert_eq!(row(&[1]), [0.0]);
        let two = row(&[1, 1]);
        assert!((two[0] + two[1]).abs() < 1e-6, "centred: {two:?}");
        assert!(
            two[1] - two[0] > 2.0 * PLATE,
            "clear of each other: {two:?}"
        );
        // A wider plate (two figures) takes more room, and nothing overlaps.
        let mixed = row(&[1, 2, 1]);
        let wide = 2.0 * PLATE + coordinates::UPRIGHT_ADVANCE;
        assert!(mixed[1] - mixed[0] >= PLATE + wide / 2.0);
        assert!(mixed[2] - mixed[1] >= PLATE + wide / 2.0);
        assert!((mixed[0] + mixed[2]).abs() < 1e-6);
    }

    use crate::moves::{MoveRecord, Part};
    use crate::net::api::{BoardPosition, GameSeat, SeatDef};

    /// A table of three seats, the first this client's, on a row of four squares, with these
    /// moves (seat, from, to) played.
    fn table(list: &[(u32, &str, &str)]) -> Table {
        let mut o = crate::net::tests::opened();
        o.info.seats = (1..=3)
            .map(|seat| SeatDef {
                seat,
                color: format!("c{seat}"),
                label: format!("Seat {seat}"),
                colors: vec![],
            })
            .collect();
        o.info.board.positions = ["a", "b", "c", "d"]
            .iter()
            .enumerate()
            .map(|(i, id)| BoardPosition {
                id: (*id).into(),
                x: i as f32,
                y: 0.0,
            })
            .collect();
        o.game.seats = vec![GameSeat {
            seat: 1,
            color: "c1".into(),
            name: "Ana".into(),
            bot: String::new(),
            yours: true,
        }];
        o.state.move_seq = list.len() as u64;
        let mut table = Table::new(o);
        table.set_moves(
            list.iter()
                .enumerate()
                .map(|(i, (seat, from, to))| MoveRecord {
                    ply: i as u64 + 1,
                    seat: Some(*seat),
                    parts: vec![Part {
                        from: (*from).into(),
                        to: (*to).into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
        );
        table
    }

    fn app(table: Table) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), SinceMarksPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .insert_resource(Appearances::all())
            .init_resource::<WatchStatus>();
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        app.world_mut().spawn((
            Footing {
                surface: 0.0,
                tallest: 0.01,
                pitch: 0.03,
            },
            Transform::default(),
        ));
        app
    }

    fn names(app: &mut App) -> Vec<String> {
        let mut q = app.world_mut().query::<(&Name, Option<&Plate>)>();
        let mut out: Vec<String> = q
            .iter(app.world())
            .filter(|(n, _)| n.starts_with("Move ") || n.starts_with("Since mark"))
            .map(|(n, _)| n.to_string())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn each_square_a_move_since_touched_has_a_ring_and_a_plate_for_each_move() {
        // Ana moved a to b; seat 2 then went b to c, and seat 3 c to d.
        let mut app = app(table(&[(1, "a", "b"), (2, "b", "c"), (3, "c", "d")]));
        app.update();
        assert_eq!(
            names(&mut app),
            [
                "Move 1 since yours",
                "Move 1 since yours",
                "Move 2 since yours",
                "Move 2 since yours",
                "Since mark b",
                "Since mark c",
                "Since mark d",
            ],
            "b one plate, c two (moves 1 and 2), d one"
        );
        // Nothing is drawn twice when nothing changes.
        app.update();
        assert_eq!(names(&mut app).len(), 7);
    }

    #[test]
    fn marks_follow_what_show_again_has_shown_and_go_with_it() {
        let mut t = table(&[(1, "a", "b"), (2, "b", "c"), (3, "c", "d")]);
        t.begin_again();
        let mut app = app(t);
        app.update();
        // The run has begun, no frame yet: all of them stay.
        assert_eq!(names(&mut app).len(), 7);
        let shown = |app: &mut App, k: usize| {
            let mut w = app.world_mut().resource_mut::<WatchStatus>();
            w.table
                .as_mut()
                .unwrap()
                .show_frame(k, crate::net::api::GameState::default());
        };
        shown(&mut app, 0);
        app.update();
        assert!(names(&mut app).is_empty(), "none played yet");
        shown(&mut app, 1);
        app.update();
        assert_eq!(
            names(&mut app),
            [
                "Move 1 since yours",
                "Move 1 since yours",
                "Since mark b",
                "Since mark c"
            ]
        );
        // The game's own moves are marked again when it ends, and none where there are none.
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .end_again();
        app.update();
        assert_eq!(names(&mut app).len(), 7);
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table(&[(2, "b", "c")]));
        app.world_mut()
            .resource_mut::<WatchStatus>()
            .table
            .as_mut()
            .unwrap()
            .info
            .seats
            .truncate(2);
        app.update();
        assert!(
            names(&mut app).is_empty(),
            "two seats: the last move's own mark"
        );
    }

    #[test]
    fn a_plate_stands_over_its_square_and_faces_the_camera() {
        let mut app = app(table(&[(1, "a", "b"), (2, "b", "c")]));
        let look = Transform::from_xyz(0.0, 1.0, 1.0).looking_at(Vec3::ZERO, Vec3::Y);
        app.world_mut().spawn((
            Camera3d::default(),
            Camera::default(),
            look,
            GlobalTransform::from(look),
        ));
        app.update();
        app.update();
        let mut q = app.world_mut().query::<(&Plate, &Transform)>();
        let found: Vec<(Plate, Transform)> = q.iter(app.world()).map(|(p, t)| (*p, *t)).collect();
        assert_eq!(found.len(), 2);
        for (plate, t) in found {
            assert!(plate.at.y > 0.01, "over the tallest piece: {}", plate.at.y);
            assert!(
                t.rotation.angle_between(look.rotation) < 1e-4,
                "as the camera is turned"
            );
            assert_eq!(t.scale, Vec3::splat(plate.size));
        }
    }
}
