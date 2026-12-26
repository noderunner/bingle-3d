//! What each seat has captured, shown as lights round its emblem, for a game whose look has
//! `[captives]` (look format 28, its lights format 94) and `[emblems]`. Nothing here names a
//! game or says what the pieces are: the look names one of a seat's details of kind `pieces`
//! (`CaptivesLook::detail`) and says where round the emblem's base the lights are; the server
//! says which pieces the detail holds, in which colors.
//!
//! - **On the table**: a light for each piece the detail holds, in the paint of the color it
//!   was taken from, on the places the look says stand round the base (the studs of a dais),
//!   and past those on the ways between them. One that comes kindles, one that goes dies down,
//!   and the others stay where they are ([`settled`]). They only show.
//! - **On a seat's card** (`status_board/card_sheet.rs`): who holds how many of each of the
//!   seat's own pieces ([`captors`]).
//!
//! Before format 94 a pen lay beside each emblem with the pieces standing in it; what a look
//! says of one is read and set aside.
//!
//! [`held`], [`captors`], [`settled`], [`place`] and [`kindled`] have no Bevy systems in them.

use std::collections::HashMap;
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::appearance::{Appearances, CaptivesLook, LightsLook};
use crate::highlight::Beacon;
use crate::net::WatchStatus;
use crate::net::api::Position;

pub struct CaptivesPlugin;

impl Plugin for CaptivesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>()
            .init_resource::<Kept>()
            .add_systems(Update, (show, kindle).chain());
    }
}

/// The most pieces that are read of a detail: a game that holds more is not one this was made for.
pub const MOST: usize = 48;

/// How long a light takes to kindle, and to die down, in seconds.
const KINDLES: f32 = 0.55;
const DIES: f32 = 0.35;

/// How high a light's stone stands, and how far its glow spills, against its radius.
const STANDS: f32 = 0.55;
const SPILLS: f32 = 3.4;

/// The node over an emblem's base that its seat's lights hang from, in the base's model's own
/// metres: whose they are.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lamps {
    pub seat: u32,
}

/// A light on one of the places round an emblem: which, in which color, and how long it has
/// been kindled, or dying down where it is `out`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Lamp {
    pub nth: usize,
    pub color: String,
    since: f32,
    out: bool,
}

/// One piece a detail holds: its kind, and its color.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Held {
    pub piece: String,
    pub color: String,
}

/// What seat `seat` holds, as the view's detail says: each of its kinds as many times as it
/// counts, in the view's order, at most [`MOST`].
pub fn held(look: &CaptivesLook, position: &Position, seat: u32) -> Vec<Held> {
    position
        .view_detail_pieces(seat, &look.detail)
        .into_iter()
        .flat_map(|kind| {
            let one = Held {
                piece: kind.piece,
                color: kind.color,
            };
            std::iter::repeat_n(one, kind.count as usize)
        })
        .take(MOST)
        .collect()
}

/// Which of `seats` hold pieces of kind `piece` and color `color`, and how many each: in the
/// order given.
pub fn captors(
    look: &CaptivesLook,
    position: &Position,
    seats: impl Iterator<Item = u32>,
    (piece, color): (&str, &str),
) -> Vec<(u32, u32)> {
    seats
        .filter_map(|seat| {
            let many = position
                .view_detail_pieces(seat, &look.detail)
                .into_iter()
                .filter(|kind| kind.piece == piece && kind.color == color)
                .map(|kind| kind.count)
                .fold(0, u32::saturating_add);
            (many > 0).then_some((seat, many.min(MOST as u32)))
        })
        .collect()
}

/// Which place each light is on, of `most`: those `there` stay on theirs while their color is
/// still wanted as often, and each new one takes the first place that is free. What there is no
/// place for is left out.
pub fn settled(there: &[(usize, String)], wanted: &[String], most: usize) -> Vec<(usize, String)> {
    let mut left: Vec<&String> = wanted.iter().collect();
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut sorted: Vec<&(usize, String)> = there.iter().filter(|(nth, _)| *nth < most).collect();
    sorted.sort_by_key(|(nth, _)| *nth);
    for (nth, color) in sorted {
        if let Some(at) = left.iter().position(|c| *c == color) {
            left.remove(at);
            out.push((*nth, color.clone()));
        }
    }
    for color in left {
        let Some(free) = (0..most).find(|n| out.iter().all(|(nth, _)| nth != n)) else {
            break;
        };
        out.push((free, color.clone()));
    }
    out.sort_by_key(|(nth, _)| *nth);
    out
}

/// Where the `nth` light is on the base's model, from its middle, to the seat's right and
/// towards the seat: the look's places one after another the way a clock goes, seen from above,
/// then the ways between them.
pub fn place(look: &LightsLook, nth: usize) -> Vec2 {
    let places = look.places.max(1) as usize;
    let between = if nth < places { 0.0 } else { 0.5 };
    let step = TAU / places as f32;
    let turn = look.first.to_radians() + step * ((nth % places) as f32 + between);
    Vec2::new(turn.sin(), -turn.cos()) * look.ring
}

/// How large a light is `since` seconds after it was kindled, against its size: it flares a
/// little past it and settles.
pub fn kindled(since: f32) -> f32 {
    let t = (since / KINDLES).clamp(0.0, 1.0);
    let back = 1.9;
    1.0 + (back + 1.0) * (t - 1.0).powi(3) + back * (t - 1.0).powi(2)
}

/// The meshes of a light of each paint, by its value, and the material each is drawn in.
#[derive(Resource, Default)]
struct Kept {
    meshes: HashMap<[u8; 3], [Handle<Mesh>; 2]>,
    drawn: Option<[Handle<StandardMaterial>; 2]>,
}

/// Lights and puts out each seat's lights as the view's detail says.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    lamps: Query<(Entity, &Lamps, Option<&Children>)>,
    added: Query<(), Added<Lamps>>,
    mut lit: Query<&mut Lamp>,
    mut kept: ResMut<Kept>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    if lamps.is_empty() || (!watch.is_changed() && added.is_empty()) {
        return;
    }
    let (Some(table), Some(all)) = (&watch.table, &appearances) else {
        return;
    };
    let game = &table.info.id;
    let Some(said) = all.for_game(game).and_then(|l| l.captives.as_ref()) else {
        return;
    };
    let Some(look) = &said.lights else {
        return;
    };
    for (node, whose, children) in &lamps {
        let wanted: Vec<String> = held(said, &table.state.state, whose.seat)
            .into_iter()
            .map(|h| h.color)
            .collect();
        let there: Vec<(Entity, Lamp)> = children
            .into_iter()
            .flatten()
            .filter_map(|e| Some((*e, lit.get(*e).ok()?.clone())))
            .filter(|(_, lamp)| !lamp.out)
            .collect();
        let now: Vec<(usize, String)> = there
            .iter()
            .map(|(_, l)| (l.nth, l.color.clone()))
            .collect();
        let to = settled(&now, &wanted, look.most());
        for (entity, lamp) in &there {
            if !to.iter().any(|(n, c)| (*n, c) == (lamp.nth, &lamp.color))
                && let Ok(mut lamp) = lit.get_mut(*entity)
            {
                (lamp.out, lamp.since) = (true, 0.0);
            }
        }
        // On a board just laid they are lit already.
        let since = if added.contains(node) { KINDLES } else { 0.0 };
        for (nth, color) in to.into_iter().filter(|l| !now.contains(l)) {
            let seat = table.info.seats.iter().find(|s| s.color == color);
            let paint = all.seat_paint(game, &color, seat.map_or(0, |s| s.seat));
            let [stone, glow] = kept.of(paint, &mut meshes);
            let [solid, light] = kept.drawn(&mut materials);
            let at = place(look, nth);
            commands
                .spawn((
                    Name::new(format!("Captive's light {nth} {color}")),
                    Lamp {
                        nth,
                        color,
                        since,
                        out: false,
                    },
                    Transform::from_xyz(at.x, look.high, at.y)
                        .with_scale(Vec3::splat(look.radius * kindled(since))),
                    Mesh3d(stone),
                    MeshMaterial3d(solid),
                    (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
                    ChildOf(node),
                ))
                .with_child((
                    Name::new("Its glow"),
                    Mesh3d(glow),
                    MeshMaterial3d(light),
                    Transform::from_xyz(0.0, 0.08, 0.0),
                    (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
                ));
        }
    }
}

/// Kindles each light, and lets those put out die down.
fn kindle(
    mut commands: Commands,
    time: Res<Time>,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut lit: Query<(Entity, &mut Lamp, &mut Transform)>,
) {
    let radius = || {
        let game = &watch.table.as_ref()?.info.id;
        let look = appearances.as_ref()?.for_game(game)?;
        Some(look.captives.as_ref()?.lights.as_ref()?.radius)
    };
    let mut known = None;
    for (entity, mut lamp, mut at) in &mut lit {
        if !lamp.out && lamp.since >= KINDLES {
            continue;
        }
        lamp.since += time.delta_secs();
        if lamp.out && lamp.since >= DIES {
            commands.entity(entity).despawn();
            continue;
        }
        let Some(radius) = *known.get_or_insert_with(radius) else {
            continue;
        };
        let large = if lamp.out {
            1.0 - lamp.since / DIES
        } else {
            kindled(lamp.since)
        };
        at.scale = Vec3::splat(radius * large.max(1e-3));
    }
}

impl Kept {
    /// A light's stone and the glow round it, in a paint made light.
    fn of(&mut self, paint: Color, meshes: &mut Assets<Mesh>) -> [Handle<Mesh>; 2] {
        let c = paint.to_srgba();
        let key = [c.red, c.green, c.blue].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        self.meshes
            .entry(key)
            .or_insert_with(|| {
                let light = light_of(paint);
                [meshes.add(stone(light)), meshes.add(glow(light))]
            })
            .clone()
    }

    /// What every light's stone, and every glow, is drawn in: the paint is the mesh's. The stone
    /// is drawn with what is seen through too: a solid thing drawn for the first time is black
    /// until its pipeline is made.
    fn drawn(&mut self, materials: &mut Assets<StandardMaterial>) -> [Handle<StandardMaterial>; 2] {
        self.drawn
            .get_or_insert_with(|| {
                [AlphaMode::Blend, AlphaMode::Add].map(|alpha_mode| {
                    materials.add(StandardMaterial {
                        base_color: Color::WHITE,
                        unlit: true,
                        alpha_mode,
                        fog_enabled: false,
                        // The glow over the stone, and both over what is painted on the base.
                        depth_bias: if alpha_mode == AlphaMode::Add {
                            2.0
                        } else {
                            1.0
                        },
                        ..default()
                    })
                })
            })
            .clone()
    }
}

/// A paint as light, linear: its strongest part all there is, the others in proportion
/// (`Beacon::light`), so a dark one is as bright as a pale one.
fn light_of(paint: Color) -> Vec3 {
    let light = Beacon {
        paint,
        radius: 1.0,
        top: 0.0,
        dark: false,
    }
    .light()
    .truncate();
    light / light.max_element().max(1e-3)
}

/// How many corners a ring of a light's meshes has.
const CORNERS: usize = 24;

/// A mesh of rings about the vertical, each a radius, a height and its paint, from the middle out.
fn rings(middle: (f32, Vec4), rows: &[(f32, f32, Vec4)]) -> Mesh {
    let mut places = vec![[0.0, middle.0, 0.0]];
    let mut paints = vec![middle.1.to_array()];
    let mut indices: Vec<u32> = Vec::new();
    for (row, (radius, high, paint)) in rows.iter().enumerate() {
        for i in 0..CORNERS {
            let turn = TAU * i as f32 / CORNERS as f32;
            places.push([radius * turn.cos(), *high, -radius * turn.sin()]);
            paints.push(paint.to_array());
            let at = |row: usize, i: usize| (1 + row * CORNERS + i % CORNERS) as u32;
            if row == 0 {
                indices.extend([0, at(0, i), at(0, i + 1)]);
            } else {
                let (a, b) = (at(row - 1, i), at(row - 1, i + 1));
                let (c, d) = (at(row, i), at(row, i + 1));
                indices.extend([a, c, d, a, d, b]);
            }
        }
    }
    let count = places.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, paints)
    .with_inserted_indices(Indices::U32(indices))
}

/// A light's stone, of radius 1: a low dome, pale in the middle and in its paint at the edge.
fn stone(light: Vec3) -> Mesh {
    let paint = |pale: f32| (light.lerp(Vec3::ONE, pale)).extend(1.0);
    let dome = |r: f32| STANDS * (1.0 - r * r).max(0.0).sqrt();
    let rows: Vec<(f32, f32, Vec4)> = [(0.3, 0.62), (0.55, 0.3), (0.8, 0.06), (0.95, 0.0)]
        .map(|(r, pale)| (r, dome(r), paint(pale)))
        .into_iter()
        .chain([(1.0, 0.0, (light * 0.55).extend(1.0))])
        .collect();
    rings((dome(0.0), paint(0.75)), &rows)
}

/// The glow round it, lying flat: strongest at the stone's edge and gone at its own.
fn glow(light: Vec3) -> Mesh {
    let rows: Vec<(f32, f32, Vec4)> = (1..=8)
        .map(|i| {
            let r = 1.0 + (SPILLS - 1.0) * (i - 1) as f32 / 7.0;
            let far = (r - 1.0) / (SPILLS - 1.0);
            (r, 0.0, light.extend(0.6 * (1.0 - far).powi(2)))
        })
        .collect();
    rings((0.0, light.extend(0.6)), &rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position() -> Position {
        serde_json::from_value(serde_json::json!({
            "cells": {},
            "ext": {"view": {"seats": {
                "2": {"details": [
                    {"id": "captured", "label": "Captured", "kind": "pieces",
                     "pieces": [{"piece": "pawn", "color": "green", "count": 1}]}]},
                "3": {"details": [
                    {"id": "pool", "label": "Pool", "kind": "pieces",
                     "pieces": [{"piece": "pawn", "color": "red", "count": 4}]},
                    {"id": "captured", "label": "Captured", "kind": "pieces",
                     "pieces": [{"piece": "pawn", "color": "green", "count": 2},
                                {"piece": "priest", "color": "blue", "count": 1}]}
            ]}}}}
        }))
        .unwrap()
    }

    fn look() -> CaptivesLook {
        CaptivesLook {
            detail: "captured".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_seat_holds_each_kind_of_its_detail_as_many_times_as_it_counts() {
        let got: Vec<(String, String)> = held(&look(), &position(), 3)
            .into_iter()
            .map(|h| (h.piece, h.color))
            .collect();
        let want = [("pawn", "green"), ("pawn", "green"), ("priest", "blue")];
        assert_eq!(got.len(), 3);
        for (g, w) in got.iter().zip(want) {
            assert_eq!((g.0.as_str(), g.1.as_str()), w);
        }
        assert!(held(&look(), &position(), 1).is_empty());
    }

    #[test]
    fn who_holds_a_piece_and_how_many_is_read_from_every_seat_s_detail() {
        let of = |piece, color| captors(&look(), &position(), 1..=3, (piece, color));
        assert_eq!(of("pawn", "green"), [(2, 1), (3, 2)]);
        assert_eq!(of("priest", "blue"), [(3, 1)]);
        // What the detail does not hold: another color's, and what is only in the pool.
        assert!(of("priest", "green").is_empty());
        assert!(of("pawn", "red").is_empty());
    }

    #[test]
    fn a_light_stays_where_it_is_while_others_come_and_go() {
        let c = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let l = |all: &[(usize, &str)]| {
            all.iter()
                .map(|(n, s)| (*n, s.to_string()))
                .collect::<Vec<_>>()
        };
        let first = settled(&[], &c(&["red", "red", "blue"]), 8);
        assert_eq!(first, l(&[(0, "red"), (1, "red"), (2, "blue")]));
        // One of a color the view lists earlier comes: none of the others moves.
        let more = settled(&first, &c(&["green", "red", "red", "blue"]), 8);
        assert_eq!(
            more,
            l(&[(0, "red"), (1, "red"), (2, "blue"), (3, "green")])
        );
        // One goes home, and the next to come takes its place.
        let fewer = settled(&more, &c(&["green", "red", "blue"]), 8);
        assert_eq!(fewer, l(&[(0, "red"), (2, "blue"), (3, "green")]));
        let again = settled(&fewer, &c(&["green", "red", "blue", "blue"]), 8);
        assert_eq!(again[1], (1, "blue".to_string()));
        // No more than there are places.
        assert_eq!(settled(&[], &c(&["red"; 9]), 4).len(), 4);
    }

    #[test]
    fn the_lights_go_round_the_emblem_from_its_far_side_and_then_between_the_first() {
        let look = LightsLook {
            ring: 0.02,
            places: 4,
            first: 0.0,
            radius: 0.001,
            high: 0.0,
        };
        assert_eq!(look.most(), 8);
        let near = |nth: usize, x: f32, z: f32| {
            let at = place(&look, nth);
            assert!(
                at.distance(Vec2::new(x, z) * 0.02) < 1e-6,
                "{nth} is at {at:?}"
            );
        };
        // Away from the seat, then to its right, towards it, to its left.
        near(0, 0.0, -1.0);
        near(1, 1.0, 0.0);
        near(2, 0.0, 1.0);
        near(3, -1.0, 0.0);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        near(4, half, -half);
        near(7, -half, -half);
    }

    #[test]
    fn a_light_kindles_from_nothing_past_its_size_and_settles_at_it() {
        assert!(kindled(0.0).abs() < 1e-5);
        assert!((0..100).any(|i| kindled(KINDLES * i as f32 / 100.0) > 1.05));
        assert!((kindled(KINDLES) - 1.0).abs() < 1e-5);
        assert!((kindled(9.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_dark_paint_is_as_bright_a_light_as_a_pale_one() {
        for paint in [Color::srgb(0.1, 0.02, 0.02), Color::srgb(0.9, 0.9, 0.2)] {
            assert!((light_of(paint).max_element() - 1.0).abs() < 1e-5);
        }
    }

    /// The lights of a board, as its systems leave them after `seconds`.
    #[test]
    fn a_seat_s_lights_follow_what_it_holds() {
        let look = crate::appearance::Appearance::parse(&format!(
            r#"
            format = {}
            games = ["t-lights"]
            [captives]
            detail = "captured"
            lights = {{ ring = 0.02, places = 8, first = 0.0, radius = 0.001, high = 0.004 }}
            "#,
            crate::appearance::FORMAT
        ))
        .unwrap();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Appearances(vec![look]))
            .add_plugins(CaptivesPlugin);
        let seats = ["red", "blue", "green"];
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "ROOM".into(),
            info: crate::net::api::GameInfo {
                id: "t-lights".into(),
                seats: serde_json::from_value(serde_json::json!(
                    seats
                        .iter()
                        .enumerate()
                        .map(|(i, color)| serde_json::json!({
                            "seat": i + 1, "label": color, "color": color
                        }))
                        .collect::<Vec<_>>()
                ))
                .unwrap(),
                ..Default::default()
            },
            game: serde_json::from_str(
                r#"{"room_code": "ROOM", "game_def_id": "t-lights", "status": "active", "seats": []}"#,
            )
            .unwrap(),
            state: crate::net::api::GameState {
                state: position(),
                status: "active".into(),
                ..Default::default()
            },
            bots: Vec::new(),
            factions: Default::default(),
        });
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        for seat in 1..=3 {
            app.world_mut()
                .spawn((Lamps { seat }, Transform::default()));
        }
        let lit = |app: &mut App| {
            let mut q = app.world_mut().query::<(&Lamp, &ChildOf)>();
            let all: Vec<(Entity, usize, String, bool)> = q
                .iter(app.world())
                .map(|(l, of)| (of.parent(), l.nth, l.color.clone(), l.out))
                .collect();
            let mut out: Vec<(u32, usize, String, bool)> = all
                .into_iter()
                .map(|(e, n, c, o)| (app.world().get::<Lamps>(e).unwrap().seat, n, c, o))
                .collect();
            out.sort();
            out
        };
        app.update();
        let one = |seat, nth, color: &str, out| (seat, nth, color.to_string(), out);
        assert_eq!(
            lit(&mut app),
            [
                one(2, 0, "green", false),
                one(3, 0, "green", false),
                one(3, 1, "green", false),
                one(3, 2, "blue", false)
            ]
        );
        // The third seat's all go home: they die down, and are gone.
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let ext = &mut watch.table.as_mut().unwrap().state.state.ext;
            ext["view"]["seats"]["3"] = serde_json::json!({});
        }
        app.update();
        assert_eq!(lit(&mut app).iter().filter(|l| l.3).count(), 3);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(200),
        ));
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(lit(&mut app), [one(2, 0, "green", false)]);
    }
}
