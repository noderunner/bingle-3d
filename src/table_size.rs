//! How large the table is in a headset, for a board that stands on a pedestal (`environment::Pedestal`): from
//! as large as it is made to as large as the place has room for with its seats round it, by a grip on the
//! slab's corner at the player's right hand. A beam on it, the trigger pulled and held, and the hand moved.
//!
//! - **The board does not change size, the player does.** All that lies on a board is measured in the board's
//!   own metres, which stay as they are: the room the player is tracked in is drawn so much smaller about the
//!   middle of the table's top ([`measured`]), and the place with its seats with it (`environment::Stand::room`).
//!   To the player the table has grown, the place and those who sit there are as large as they were, and the
//!   seats have moved out with its edge.
//! - **So what is the player's own, and not the table's, is to be measured by their room**: `vr_hud::HudHead`
//!   and `hand_slate::LeftHand` are scaled as that is, and so is whatever stands before the player.
//! - **How large it may be** is the place's to say (`environment::Stand::largest`), for the board and its seats.
//! - **The corner goes with the beam** along the line from the table's middle ([`reach`]); taking hold of it
//!   changes nothing by itself, wherever on it the beam is.
//! - The size asked for is kept in `config.toml` as the grip is let go (`vr_table_size`). A board with less room
//!   for it is as large as it may be, and the next has what was asked for again.
//!
//! In the window with `--vr-ui` the grip is there to be looked at, and `--table-size` says how large the table
//! is. [`reach`], [`corner`], [`measured`] and [`TableSize`] have no Bevy systems in them.

use bevy::light::NotShadowReceiver;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;

use crate::board::{BOARD_HEIGHT, BoardOutline};
use crate::environment::{BoardStand, Chosen, Environments, MOST_SIZE};
use crate::net::{Net, Request};
use crate::ray_pointer::{Grip, Pulse, RayPointer};
use crate::slab_buttons::Preview;
use crate::sounds::Cue;
use crate::stone_slate::{self, StoneSlatePlugin, Trim};
use crate::vr_panels::InHeadset;

/// The grip, its parts `body` and `trim`.
pub const MODEL: &str = "models/table_grip.glb";

/// How large a rectangle a beam takes it by, in metres, a little larger than it is drawn; and how far over the
/// slab's top that lies, a little over its own.
const TAKEN: Vec2 = Vec2::splat(0.062);
const FACE: f32 = 0.009;
/// How far out from the slab's edge its middle is.
const OUT: f32 = 0.004;
/// How much larger it is under a beam, and its paint while lit.
const LARGER: f32 = 1.12;
const LIT: Color = Color::srgb(1.0, 0.85, 0.4);
/// How strongly and how long it is felt as a beam comes onto it, as it is taken, and as the table is as large or
/// as small as it may be.
const FELT: (f32, f32) = (0.22, 0.012);
const FELT_TAKEN: (f32, f32) = (0.45, 0.022);
const FELT_END: (f32, f32) = (0.5, 0.03);
/// A beam that goes along the table's top nearer than this (the sine of the angle) says nothing: it would meet
/// it anywhere.
const TOO_FLAT: f32 = 0.06;
/// A table with no more room than this to grow has no grip.
const LEAST_ROOM: f32 = 1.05;

pub struct TableSizePlugin;

impl Plugin for TableSizePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<StoneSlatePlugin>() {
            app.add_plugins(StoneSlatePlugin);
        }
        add_systems(app);
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<TableSize>()
        .init_resource::<InHeadset>()
        .init_resource::<BoardOutline>()
        .add_message::<Pulse>()
        .add_message::<Cue>()
        .add_systems(Startup, (take_kept, make))
        .add_systems(Update, (pull, fit, place, light).chain().in_set(Fitted));
}

/// The systems that say how large the table is, before whoever draws what stands round it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fitted;

/// How large the table is, against its own size.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct TableSize {
    /// How large the player would have it.
    asked: f32,
    /// How large it may be, the board on it and the place being what they are.
    largest: f32,
    /// How large it is.
    pub now: f32,
}

impl Default for TableSize {
    fn default() -> Self {
        TableSize {
            asked: 1.0,
            largest: 1.0,
            now: 1.0,
        }
    }
}

impl TableSize {
    /// Asks for this size, if it is one.
    pub fn ask(&mut self, size: f32) {
        self.asked = if size.is_finite() {
            size.clamp(1.0, MOST_SIZE)
        } else {
            1.0
        };
        self.now = self.asked.min(self.largest);
    }

    /// It may be as large as this, with what is there now.
    fn allow(&mut self, largest: f32) {
        self.largest = largest.max(1.0);
        self.now = self.asked.min(self.largest);
    }

    /// A table so large, and no larger.
    #[cfg(test)]
    pub fn for_test(size: f32) -> Self {
        TableSize {
            asked: size,
            largest: size,
            now: size,
        }
    }

    /// Whether there is room to make it larger.
    fn may_grow(&self) -> bool {
        self.largest >= LEAST_ROOM
    }

    /// Whether it is as large or as small as it may be.
    fn is_at_end(&self) -> bool {
        self.now <= 1.0 || self.now >= self.largest
    }
}

/// What `config.toml` keeps (`vr_table_size`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Kept(pub Option<f32>);

/// The size `--table-size` asks for, for the run.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct AskedAtStart(pub f32);

/// How far from the table's middle its edge on the player's side is.
#[cfg(any(feature = "vr", test))]
pub fn edge(outline: &[Vec2]) -> f32 {
    outline.iter().map(|p| p.y).fold(0.0, f32::max)
}

/// The room the player is tracked in, or something that stands in it, as the table goes from one size to another:
/// drawn about the middle of the table's top, so that everything in the player's own metres is where it was.
pub fn measured(at: Transform, from: f32, to: f32) -> Transform {
    let by = from / to;
    Transform {
        translation: at.translation * by,
        scale: at.scale * by,
        ..at
    }
}

/// A panel that stands before the player at the table's edge: as large to them whatever the table's size, and
/// moved out with the edge.
#[derive(Component)]
pub struct AtTheEdge;

/// Where such a panel at `at` goes as the table goes from one size to another, its `edge` on the player's side
/// so far from its middle.
#[cfg(any(feature = "vr", test))]
pub fn with_the_edge(at: Transform, (from, to): (f32, f32), edge: f32) -> Transform {
    let mut own = measured(at, from, to);
    own.translation.z += (to - from) * edge / to;
    own
}

/// Where the grip's middle is on the table (x, z): just off the slab's corner at the player's right hand, the
/// place of its outline that is furthest that way.
pub fn corner(outline: &[Vec2]) -> Option<Vec2> {
    let furthest = |a: &&Vec2, b: &&Vec2| (a.x + a.y).total_cmp(&(b.x + b.y));
    // A corner cut straight has two such places, and the middle of a rounded one lies between its points.
    let first = outline.iter().max_by(furthest)?;
    let as_far: Vec<Vec2> = outline
        .iter()
        .filter(|p| p.x + p.y > first.x + first.y - 1e-4)
        .copied()
        .collect();
    let middle = as_far.iter().sum::<Vec2>() / as_far.len() as f32;
    Some(middle + Vec2::splat(OUT * std::f32::consts::FRAC_1_SQRT_2))
}

/// How far a beam reaches along the line from the table's middle to its `corner`, where it meets the height the
/// grip is at, and how far along the beam that is. Nothing for a beam that meets it from below, or nearly along
/// it, or on the far side of the middle.
pub fn reach(corner: Vec2, ray: Ray3d) -> Option<(f32, f32)> {
    let down = -ray.direction.y;
    let distance = (ray.origin.y - BOARD_HEIGHT) / down;
    if down < TOO_FLAT || distance <= 0.0 {
        return None;
    }
    let along = ray.get_point(distance).xz().dot(corner.normalize_or_zero());
    (along > 0.0).then_some((along, distance))
}

/// The grip.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct TableGrip {
    lit: bool,
}

/// Its part that is painted.
#[derive(Component)]
struct GripTrim;

/// The grip taken hold of: the pointer that has it, and how far along the table, in the table's own metres, its
/// beam reached as it took it.
struct Hold {
    pointer: Entity,
    along: f32,
    /// Whether the table was as large or as small as it may be.
    at_end: bool,
}

fn take_kept(
    kept: Option<Res<Kept>>,
    asked: Option<Res<AskedAtStart>>,
    mut size: ResMut<TableSize>,
) {
    let asked = asked.map(|a| a.0).or_else(|| kept.and_then(|k| k.0));
    if let Some(asked) = asked {
        size.ask(asked);
    }
}

fn make(
    mut commands: Commands,
    server: Option<Res<AssetServer>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // A beam takes it by a rectangle whose face is its +z: here up.
    let lies = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let grip = commands
        .spawn((
            Name::new("The table's grip"),
            TableGrip::default(),
            Grip { size: TAKEN },
            Transform::from_rotation(lies),
            Visibility::Hidden,
        ))
        .id();
    let mut spawn = |part: &str| {
        let mesh = (server.as_deref())
            .map(|server| crate::assets::load_part(server, MODEL, part))
            .unwrap_or_default();
        commands
            .spawn((
                Name::new(format!("The table's grip: {part}")),
                Mesh3d(mesh),
                Transform::from_xyz(0.0, 0.0, -FACE).with_rotation(lies.inverse()),
                Visibility::default(),
                Pickable::IGNORE,
                ChildOf(grip),
            ))
            .id()
    };
    let (body, trim) = (spawn("body"), spawn("trim"));
    commands.entity(body).insert(MeshMaterial3d(
        materials.add(stone_slate::dark(stone_slate::GROUND)),
    ));
    commands
        .entity(trim)
        .insert((GripTrim, Trim(stone_slate::BRONZE), NotShadowReceiver));
}

/// Makes the table as large as the pointer that holds its grip has it, and keeps that once it is let go.
fn pull(
    mut hold: Local<Option<Hold>>,
    outline: Res<BoardOutline>,
    grips: Query<(), With<TableGrip>>,
    mut pointers: Query<(Entity, &PointerId, &GlobalTransform, &mut RayPointer)>,
    mut size: ResMut<TableSize>,
    net: Option<Res<Net>>,
    mut pulses: MessageWriter<Pulse>,
) {
    let holder = pointers
        .iter_mut()
        .find(|(.., p)| p.holding().is_some_and(|g| grips.contains(g)));
    let (Some((pointer, id, place, mut ray)), Some(corner)) = (holder, corner(&outline.0)) else {
        if hold.take().is_some()
            && let Some(net) = net
        {
            net.send(Request::RememberTableSize(size.asked));
        }
        return;
    };
    let beam = Ray3d::new(place.translation(), place.forward());
    let Some((along, distance)) = reach(corner, beam) else {
        return;
    };
    ray.hit = Some(distance);
    let mut feel = |(strength, seconds): (f32, f32)| {
        let pointer = *id;
        pulses.write(Pulse {
            pointer,
            strength,
            seconds,
        });
    };
    if hold.as_ref().is_none_or(|h| h.pointer != pointer) {
        *hold = Some(Hold {
            pointer,
            along,
            at_end: size.is_at_end(),
        });
        feel(FELT_TAKEN);
    }
    let Some(hold) = hold.as_mut() else {
        return;
    };
    // The beam is in the table's metres, which are so much smaller to the player the larger it is: what the hand
    // has moved is as far as it is in the player's own.
    let mut wanted = *size;
    wanted.ask(along * size.now / hold.along);
    wanted.asked = wanted.now;
    size.set_if_neq(wanted);
    let at_end = size.is_at_end();
    if at_end && !hold.at_end {
        feel(FELT_END);
    }
    hold.at_end = at_end;
}

/// Says how large the table may be: more than it is made only in a headset (or to look at it), and with a board
/// on a pedestal on it.
fn fit(
    all: Option<Res<Environments>>,
    chosen: Option<Res<Chosen>>,
    stand: Option<Res<BoardStand>>,
    headset: Res<InHeadset>,
    preview: Option<Res<Preview>>,
    mut size: ResMut<TableSize>,
) {
    let there = headset.0 || preview.is_some_and(|p| p.0);
    let place = all.as_deref().zip(chosen.as_deref());
    let said = place.and_then(|(all, chosen)| all.chosen(chosen)?.pedestal.as_ref());
    let largest = said
        .zip(stand.as_ref().and_then(|s| s.0.as_ref()))
        .filter(|_| there)
        .map_or(1.0, |(said, stand)| stand.largest(said));
    let mut fitted = *size;
    fitted.allow(largest);
    size.set_if_neq(fitted);
}

/// Puts the grip on the slab's corner, while there is room for a larger table.
fn place(
    size: Res<TableSize>,
    outline: Res<BoardOutline>,
    mut grips: Query<(&mut Transform, &mut Visibility), With<TableGrip>>,
) {
    let at = corner(&outline.0).filter(|_| size.may_grow());
    for (mut place, mut seen) in &mut grips {
        if let Some(at) = at {
            let to = Vec3::new(at.x, BOARD_HEIGHT + FACE, at.y);
            if place.translation != to {
                place.translation = to;
            }
        }
        seen.set_if_neq(match at {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
    }
}

/// Lights the grip while a beam is on it or has it, which that hand feels.
fn light(
    pointers: Query<(&PointerId, &RayPointer)>,
    mut grips: Query<(Entity, &mut TableGrip, &mut Transform)>,
    mut trims: Query<&mut Trim, With<GripTrim>>,
    mut pulses: MessageWriter<Pulse>,
    mut cues: MessageWriter<Cue>,
) {
    for (entity, mut grip, mut at) in &mut grips {
        let by = pointers.iter().find(|(_, p)| {
            p.holding() == Some(entity) || (p.holding().is_none() && p.on_grip() == Some(entity))
        });
        let lit = by.is_some();
        if grip.lit == lit {
            continue;
        }
        grip.lit = lit;
        if let Some((pointer, _)) = by {
            pulses.write(Pulse {
                pointer: *pointer,
                strength: FELT.0,
                seconds: FELT.1,
            });
            cues.write(Cue::Point);
        }
        at.scale = Vec3::splat(if lit { LARGER } else { 1.0 });
        for mut trim in &mut trims {
            trim.set_if_neq(Trim(if lit { LIT } else { stone_slate::BRONZE }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::{Side, Stand};
    use bevy::picking::pointer::PointerMap;
    use std::f32::consts::FRAC_PI_4;

    /// A slab a metre by 0.6, its corners rounded by 0.06.
    fn outline() -> Vec<Vec2> {
        let (half, round) = (Vec2::new(0.5, 0.3), 0.06);
        let mut out = Vec::new();
        for (sign, from) in [
            (Vec2::new(1.0, 1.0), 0.0),
            (Vec2::new(-1.0, 1.0), 2.0),
            (Vec2::new(-1.0, -1.0), 4.0),
            (Vec2::new(1.0, -1.0), 6.0),
        ] {
            for i in 0..=8 {
                let a = (from + i as f32 / 4.0) * FRAC_PI_4;
                out.push(sign * (half - round) + Vec2::from_angle(a) * round);
            }
        }
        out
    }

    #[test]
    fn the_grip_is_just_off_the_slabs_corner_at_the_players_right_hand() {
        let at = corner(&outline()).unwrap();
        let round = Vec2::new(0.44, 0.24) + Vec2::splat(0.06 * FRAC_PI_4.cos());
        assert!(at.distance(round) < OUT + 1e-4, "{at}");
        assert!(at.x > round.x && at.y > round.y);
        // A square one's is its corner, and one cut straight has it in the middle of the cut.
        let square = [(-0.5, -0.3), (0.5, -0.3), (0.5, 0.3), (-0.5, 0.3)].map(Vec2::from);
        assert!(corner(&square).unwrap().distance(Vec2::new(0.5, 0.3)) < OUT + 1e-4);
        let cut = [
            (-0.5, -0.3),
            (0.5, -0.3),
            (0.5, 0.2),
            (0.4, 0.3),
            (-0.5, 0.3),
        ]
        .map(Vec2::from);
        let at = corner(&cut).unwrap();
        assert!(at.distance(Vec2::new(0.45, 0.25)) < OUT + 1e-4, "{at}");
        assert_eq!(corner(&[]), None);
        assert!((edge(&outline()) - 0.3).abs() < 1e-6 && edge(&[]) == 0.0);
    }

    /// A beam from over the player's right side to a place on the slab's top.
    fn beam(to: Vec2) -> Ray3d {
        let from = Vec3::new(0.3, 0.4, 0.8);
        let to = Vec3::new(to.x, BOARD_HEIGHT, to.y);
        Ray3d::new(from, Dir3::new(to - from).unwrap())
    }

    #[test]
    fn a_beam_reaches_as_far_along_the_corners_line_as_it_is_drawn_out() {
        let corner = Vec2::new(0.48, 0.28);
        let along = |ray| reach(corner, ray).map(|(along, _)| along);
        let on = along(beam(corner)).unwrap();
        assert!((on - corner.length()).abs() < 1e-5);
        assert!((along(beam(corner * 1.5)).unwrap() - on * 1.5).abs() < 1e-5);
        // Across that line it says nothing more.
        let beside = corner + corner.perp().normalize() * 0.1;
        assert!((along(beam(beside)).unwrap() - on).abs() < 1e-5);
        let (_, far) = reach(corner, beam(corner)).unwrap();
        assert!((beam(corner).get_point(far).y - BOARD_HEIGHT).abs() < 1e-5);
        // Up, nearly level, or beyond the middle, it means no size.
        let from = Vec3::new(0.3, 0.4, 0.8);
        assert_eq!(along(Ray3d::new(from, Dir3::Y)), None);
        let level = Dir3::new(Vec3::new(0.0, -0.02, -1.0)).unwrap();
        assert_eq!(along(Ray3d::new(from, level)), None);
        assert_eq!(along(beam(-corner)), None);
    }

    #[test]
    fn what_is_the_players_own_is_where_it_was_to_them_as_the_table_grows() {
        let room = Transform::from_xyz(0.2, -0.7, 0.9).with_rotation(Quat::from_rotation_y(0.4));
        let (head, hand) = (Vec3::new(0.1, 1.2, 0.1), Vec3::new(0.3, 1.0, -0.2));
        let large = measured(room, 1.0, 2.0);
        // The board, which stays as it is, is twice as large against them and twice as near its middle.
        let far = |room: Transform, at: Vec3| room.transform_point(at).length();
        assert!((far(large, head) * 2.0 - far(room, head)).abs() < 1e-6);
        let apart = |room: Transform| {
            (room.transform_point(head)).distance(room.transform_point(hand)) / room.scale.x
        };
        assert!((apart(large) - apart(room)).abs() < 1e-6);
        // By steps it comes to the same, and back again to where it was.
        let steps = measured(measured(room, 1.0, 1.3), 1.3, 2.0);
        assert!(steps.translation.distance(large.translation) < 1e-6);
        assert!((steps.scale - large.scale).length() < 1e-6);
        let back = measured(large, 2.0, 1.0);
        assert!(back.translation.distance(room.translation) < 1e-6);
    }

    #[test]
    fn a_panel_at_the_edge_is_as_far_from_it_to_the_player() {
        let at = Transform::from_xyz(0.1, 0.16, 0.36);
        let large = with_the_edge(at, (1.0, 2.0), 0.3);
        assert_eq!(large.scale, Vec3::splat(0.5));
        let own = large.translation * 2.0;
        assert!(
            own.distance(Vec3::new(0.1, 0.16, 0.6 + 0.06)) < 1e-6,
            "{own}"
        );
        let back = with_the_edge(large, (2.0, 1.0), 0.3);
        assert!(back.translation.distance(at.translation) < 1e-6);
        assert!((back.scale - Vec3::ONE).length() < 1e-6);
    }

    #[test]
    fn a_table_is_no_larger_than_it_may_be_and_remembers_what_was_asked() {
        let mut size = TableSize::default();
        assert_eq!((size.now, size.may_grow()), (1.0, false));
        size.ask(1.8);
        assert_eq!(size.now, 1.0, "no room yet");
        size.allow(1.5);
        assert_eq!(
            (size.now, size.may_grow(), size.is_at_end()),
            (1.5, true, true)
        );
        size.allow(2.2);
        assert_eq!(
            (size.now, size.is_at_end()),
            (1.8, false),
            "room for it here"
        );
        for (asked, is) in [(0.2, 1.0), (f32::NAN, 1.0), (90.0, 2.2)] {
            size.ask(asked);
            assert_eq!(size.now, is);
        }
    }

    /// In a headset, at a table on a pedestal for two in the sanctum, with one hand's pointer.
    fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<PointerMap>()
            .init_resource::<Environments>()
            .insert_resource(Chosen("sanctum".into()))
            .insert_resource(BoardOutline(outline()));
        add_systems(&mut app);
        app.insert_resource(InHeadset(true))
            .insert_resource(BoardStand(Some(Stand {
                slab: Rect::from_center_size(Vec2::ZERO, Vec2::new(1.0, 0.6)),
                sides: vec![
                    Side {
                        at: Vec2::new(0.0, 0.3),
                        ..default()
                    },
                    Side {
                        at: Vec2::new(0.0, -0.3),
                        turn: std::f32::consts::PI,
                        ..default()
                    },
                ],
                ..default()
            })));
        let hand = app.world_mut().spawn(RayPointer::bundle(1)).id();
        app.update();
        (app, hand)
    }

    fn grip(app: &mut App) -> (Entity, Visibility) {
        let mut grips = app
            .world_mut()
            .query_filtered::<(Entity, &Visibility), With<TableGrip>>();
        let (entity, seen) = grips.single(app.world()).unwrap();
        (entity, *seen)
    }

    /// Where the hand is and points, in the player's own metres, which `vr.rs` draws as small as the table is
    /// made large, after its size is said.
    #[derive(Resource)]
    struct Hand(Ray3d);

    fn draw_hand(
        hand: Res<Hand>,
        size: Res<TableSize>,
        mut at: Query<&mut Transform, With<RayPointer>>,
    ) {
        for mut at in &mut at {
            let own =
                Transform::from_translation(hand.0.origin).looking_to(hand.0.direction, Vec3::Y);
            *at = measured(own, 1.0, size.now);
        }
    }

    /// Points the hand at the place of the player's own room where `to` of the table is at the size `at`, and
    /// has some frames pass.
    fn aim(app: &mut App, to: Vec2, at: f32) {
        let from = Vec3::new(0.3, 0.4, 0.8);
        let to = Vec3::new(to.x, BOARD_HEIGHT, to.y) * at;
        app.insert_resource(Hand(Ray3d::new(from, Dir3::new(to - from).unwrap())));
        for _ in 0..12 {
            app.update();
        }
    }

    #[test]
    fn the_grip_is_there_only_where_the_table_may_be_made_larger() {
        let (mut app, _) = app();
        assert_eq!(grip(&mut app).1, Visibility::Inherited);
        app.insert_resource(InHeadset(false));
        app.update();
        assert_eq!(grip(&mut app).1, Visibility::Hidden, "in the window");
        app.insert_resource(Preview(true));
        app.update();
        assert_eq!(grip(&mut app).1, Visibility::Inherited, "to look at it");
        app.insert_resource(BoardStand(None));
        app.update();
        assert_eq!(grip(&mut app).1, Visibility::Hidden, "a wooden table");
    }

    #[test]
    fn the_table_goes_with_the_hand_that_has_its_grip_and_that_is_kept() {
        let (mut app, hand) = app();
        let (net, asked) = Net::for_test();
        app.insert_resource(net);
        let (handle, _) = grip(&mut app);
        let corner = corner(&outline()).unwrap();
        app.add_systems(
            PostUpdate,
            draw_hand.before(bevy::transform::TransformSystems::Propagate),
        );
        let taken = corner * 1.02;
        aim(&mut app, taken, 1.0);
        let now = |app: &App| app.world().resource::<TableSize>().now;
        let hold = |app: &mut App| {
            let mut pointer = app.world_mut().get_mut::<RayPointer>(hand).unwrap();
            pointer.hold_for_test(handle, 0.5);
            app.update();
        };
        hold(&mut app);
        assert_eq!(now(&app), 1.0, "taken hold of, it is as it was");
        for size in [1.5, 1.2, 1.7] {
            aim(&mut app, taken, size);
            assert!((now(&app) - size).abs() < 1e-3, "{} at {size}", now(&app));
        }
        assert!(asked.try_recv().is_err(), "nothing kept while it is held");
        aim(&mut app, taken, 9.0);
        let most = now(&app);
        assert!(
            (1.7..=MOST_SIZE).contains(&most),
            "{most}: as there is room for"
        );
        *app.world_mut().get_mut::<RayPointer>(hand).unwrap() = RayPointer::default();
        app.update();
        assert!(matches!(
            asked.try_recv(),
            Ok(Request::RememberTableSize(kept)) if kept == most
        ));
        assert_eq!(now(&app), most, "it stays so");
        // Taken again where it is now, and drawn in: no smaller than it is made.
        aim(&mut app, taken, most);
        hold(&mut app);
        assert!((now(&app) - most).abs() < 1e-3);
        aim(&mut app, taken, 1.3);
        assert!((now(&app) - 1.3).abs() < 1e-3, "{}", now(&app));
        aim(&mut app, taken, 0.4);
        assert_eq!(now(&app), 1.0);
    }

    #[test]
    fn what_was_kept_is_how_large_it_starts_and_an_option_says_otherwise() {
        for (option, is) in [(None, 1.4), (Some(1.2), 1.2)] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Mesh>()
                .init_asset::<StandardMaterial>()
                .init_resource::<PointerMap>()
                .insert_resource(Kept(Some(1.4)));
            if let Some(option) = option {
                app.insert_resource(AskedAtStart(option));
            }
            add_systems(&mut app);
            app.update();
            let mut size = *app.world().resource::<TableSize>();
            assert_eq!(size.now, 1.0, "no table that may be larger");
            size.allow(2.0);
            assert_eq!(size.now, is);
        }
    }
}
