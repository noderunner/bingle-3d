//! How large the table is in a headset, for a board that stands on a pedestal (`environment::Pedestal`): from
//! as large as it is made to as large as the place has room for with its seats round it, by any corner of its slab.
//! A hand on the corner, either one, its grip closed, and the hand moved.
//!
//! - **The board does not change size, the player does.** All that lies on a board is measured in the board's
//!   own metres, which stay as they are: the room the player is tracked in is drawn so much smaller about the
//!   middle of the table's top ([`measured`]), and the place with its seats with it (`environment::Stand::room`).
//!   To the player the table has grown, the place and those who sit there are as large as they were, and the
//!   seats have moved out with its edge.
//! - **So what is the player's own, and not the table's, is to be measured by their room**: `vr_hud::HudHead`
//!   and `hand_slate::HandsAt` are scaled as that is, and so is whatever stands before the player.
//! - **How large it may be** is the place's to say (`environment::Stand::largest`), for the board and its seats.
//! - **Nothing is drawn on the corners**: a hand that comes very near one is drawn onto it (`grasp::Handhold`).
//! - **The corner goes with the hand** along the line from the table's middle ([`along`], [`drawn`]); taking hold of
//!   it changes nothing by itself, wherever beside it the hand is.
//! - The size asked for is kept in `config.toml` as the corner is let go (`vr_table_size`). A board with less room
//!   for it is as large as it may be, and the next has what was asked for again.
//!
//! In the window with `--vr-ui` and `--vr-hand` the mouse's hand does it, and `--table-size` says how large the table
//! is. [`along`], [`drawn`], [`corner`], [`measured`] and [`TableSize`] have no Bevy systems in them.

use bevy::picking::pointer::PointerId;
use bevy::prelude::*;

use crate::board::{BOARD_HEIGHT, BoardOutline};
use crate::environment::{BoardStand, Chosen, Environments, MOST_SIZE};
use crate::grasp::{self, GraspHand, Handhold, Kind};
use crate::net::{Net, Request};
use crate::ray_pointer::Pulse;
use crate::slab_buttons::Preview;
use crate::vr_panels::InHeadset;

/// How strongly and how long it is felt as the table is as large or as small as it may be.
const FELT_END: (f32, f32) = (0.5, 0.03);
/// A table with no more room than this to grow has no corners to draw it by.
const LEAST_ROOM: f32 = 1.05;
/// The table's corners, by which way from its middle they are (x, z).
const CORNERS: [Vec2; 4] = [
    Vec2::new(1.0, 1.0),
    Vec2::new(-1.0, 1.0),
    Vec2::new(-1.0, -1.0),
    Vec2::new(1.0, -1.0),
];

pub struct TableSizePlugin;

impl Plugin for TableSizePlugin {
    fn build(&self, app: &mut App) {
        add_systems(app);
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<TableSize>()
        .init_resource::<InHeadset>()
        .init_resource::<BoardOutline>()
        .add_message::<Pulse>()
        .add_systems(Startup, (take_kept, make))
        .add_systems(
            Update,
            (pull, fit, place)
                .chain()
                .in_set(Fitted)
                .after(grasp::Gripped),
        );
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

/// Where the slab's corner this way from its middle is (x, z): the place of its outline that is furthest that way.
pub fn corner(outline: &[Vec2], way: Vec2) -> Option<Vec2> {
    let far = |p: &Vec2| p.dot(way);
    // A corner cut straight has two such places, and the middle of a rounded one lies between its points.
    let most = outline.iter().map(far).max_by(f32::total_cmp)?;
    let as_far: Vec<Vec2> = (outline.iter())
        .filter(|p| far(p) > most - 1e-4)
        .copied()
        .collect();
    Some(as_far.iter().sum::<Vec2>() / as_far.len() as f32)
}

/// How far a hand at `at` is along the line from the table's middle to its `corner`.
pub fn along(corner: Vec2, at: Vec3) -> f32 {
    at.xz().dot(corner.normalize_or_zero())
}

/// How large a table is that was `size` as its `corner` was taken hold of, the hand having `moved` so far along that
/// line since, in the player's own metres.
pub fn drawn(size: f32, moved: f32, corner: Vec2) -> f32 {
    size + moved / corner.length()
}

/// A corner of the table, to be drawn by: which way from its middle it is.
#[derive(Component)]
struct Corner(Vec2);

/// A corner taken hold of: the hand that has it, how large the table was then, and how far along the way to the
/// corner the hand was, in the player's own metres.
struct Hold {
    hand: Entity,
    size: f32,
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

fn make(mut commands: Commands) {
    for way in CORNERS {
        commands.spawn((
            Name::new("A corner of the table"),
            Corner(way),
            Handhold::new(Kind::Corner),
            Transform::default(),
        ));
    }
}

/// Makes the table as large as the hand that has one of its corners draws it, and keeps that once it is let go.
fn pull(
    mut hold: Local<Option<Hold>>,
    outline: Res<BoardOutline>,
    corners: Query<&Corner>,
    hands: Query<(Entity, &PointerId, &GraspHand)>,
    mut size: ResMut<TableSize>,
    net: Option<Res<Net>>,
    mut pulses: MessageWriter<Pulse>,
) {
    let has = |hand: &GraspHand| corner(&outline.0, corners.get(hand.takes()?).ok()?.0);
    // The one that has it already goes on having it.
    let before = hold.as_ref().map(|h| h.hand);
    let holder = (hands.iter())
        .filter_map(|(entity, id, hand)| Some((entity, id, hand.own_place(), has(hand)?)))
        .max_by_key(|(entity, ..)| Some(*entity) == before);
    let Some((entity, id, at, corner)) = holder else {
        if hold.take().is_some()
            && let Some(net) = net
        {
            net.send(Request::RememberTableSize(size.asked));
        }
        return;
    };
    // The hand is in the table's metres, which are so much smaller to the player the larger it is.
    let along = along(corner, at) * size.now;
    if hold.as_ref().is_none_or(|h| h.hand != entity) {
        *hold = Some(Hold {
            hand: entity,
            size: size.now,
            along,
            at_end: size.is_at_end(),
        });
    }
    let Some(hold) = hold.as_mut() else {
        return;
    };
    let mut wanted = *size;
    wanted.ask(drawn(hold.size, along - hold.along, corner));
    wanted.asked = wanted.now;
    size.set_if_neq(wanted);
    let at_end = size.is_at_end();
    if at_end && !hold.at_end {
        pulses.write(Pulse {
            pointer: *id,
            strength: FELT_END.0,
            seconds: FELT_END.1,
        });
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

/// Has the corners where the slab's are, to be taken hold of while there is room for a larger table.
fn place(
    size: Res<TableSize>,
    outline: Res<BoardOutline>,
    mut corners: Query<(&Corner, &mut Transform, &mut Handhold)>,
) {
    for (of, mut place, mut handhold) in &mut corners {
        let at = corner(&outline.0, of.0).filter(|_| size.may_grow());
        if let Some(at) = at {
            let to = Vec3::new(at.x, BOARD_HEIGHT, at.y);
            if place.translation != to {
                place.translation = to;
            }
        }
        if handhold.there != at.is_some() {
            handhold.there = at.is_some();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::{Side, Stand};
    use crate::grasp::both_hands;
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
    fn the_corners_are_where_the_slabs_are() {
        let round = Vec2::new(0.44, 0.24) + Vec2::splat(0.06 * FRAC_PI_4.cos());
        for way in CORNERS {
            let at = corner(&outline(), way).unwrap();
            assert!(at.distance(round * way) < 1e-4, "{at}");
        }
        // A square one's is its corner, and one cut straight has it in the middle of the cut.
        let first = CORNERS[0];
        let square = [(-0.5, -0.3), (0.5, -0.3), (0.5, 0.3), (-0.5, 0.3)].map(Vec2::from);
        assert!(
            corner(&square, first)
                .unwrap()
                .distance(Vec2::new(0.5, 0.3))
                < 1e-4
        );
        let cut = [
            (-0.5, -0.3),
            (0.5, -0.3),
            (0.5, 0.2),
            (0.4, 0.3),
            (-0.5, 0.3),
        ]
        .map(Vec2::from);
        let at = corner(&cut, first).unwrap();
        assert!(at.distance(Vec2::new(0.45, 0.25)) < 1e-4, "{at}");
        assert_eq!(corner(&[], first), None);
        assert!((edge(&outline()) - 0.3).abs() < 1e-6 && edge(&[]) == 0.0);
    }

    #[test]
    fn the_corner_goes_as_far_as_the_hand_along_its_line_and_minds_nothing_across_it() {
        let corner = Vec2::new(0.48, -0.28);
        let at = |on: Vec2, high: f32| along(corner, Vec3::new(on.x, high, on.y));
        assert!((at(corner, 0.0) - corner.length()).abs() < 1e-6);
        let beside = corner + corner.perp().normalize() * 0.1;
        assert!((at(beside, 0.3) - corner.length()).abs() < 1e-6);
        // Half as far again from the middle, it is half as large again, from wherever the hand began.
        let moved = at(corner * 1.6, 0.0) - at(corner * 1.1, 0.0);
        assert!((drawn(1.0, moved, corner) - 1.5).abs() < 1e-5);
        assert_eq!(drawn(1.4, 0.0, corner), 1.4);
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

    /// In a headset, at a table on a pedestal for two in the sanctum, with both hands there.
    fn app() -> (App, [Entity; 2]) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .init_resource::<Environments>()
            .insert_resource(Chosen("sanctum".into()))
            .insert_resource(BoardOutline(outline()))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(20),
            ));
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
        let hands = both_hands::add(&mut app);
        app.add_systems(
            PostUpdate,
            draw_hands
                .before(grasp::Felt)
                .before(bevy::transform::TransformSystems::Propagate),
        );
        app.update();
        (app, hands)
    }

    /// Where a hand is in the player's own metres, which `vr.rs` draws as small as the table is made large, after
    /// its size is said.
    #[derive(Component)]
    struct Own(Vec3);

    fn draw_hands(size: Res<TableSize>, mut hands: Query<(&Own, &GraspHand, &mut Transform)>) {
        for (own, hand, mut at) in &mut hands {
            let own = Transform::from_translation(own.0 - hand.off_controller());
            *at = measured(own, 1.0, size.now);
        }
    }

    /// Brings the hand to where, in the player's own metres, `to` of the table is at the size `at`.
    fn bring(app: &mut App, hand: Entity, to: Vec2, at: f32) {
        let to = Vec3::new(to.x, BOARD_HEIGHT + 0.01, to.y) * at;
        app.world_mut().entity_mut(hand).insert(Own(to));
        (0..30).for_each(|_| app.update());
    }

    fn there(app: &mut App) -> usize {
        let mut corners = app.world_mut().query::<(&Corner, &Handhold)>();
        corners.iter(app.world()).filter(|(_, h)| h.there).count()
    }

    #[test]
    fn it_has_corners_to_be_drawn_by_only_where_it_may_be_made_larger() {
        let (mut app, _) = app();
        assert_eq!(there(&mut app), 4);
        app.insert_resource(InHeadset(false));
        app.update();
        assert_eq!(there(&mut app), 0, "in the window");
        app.insert_resource(Preview(true));
        app.update();
        assert_eq!(there(&mut app), 4, "to look at it");
        app.insert_resource(BoardStand(None));
        app.update();
        assert_eq!(there(&mut app), 0, "a wooden table");
    }

    #[test]
    fn the_table_goes_with_either_hand_on_any_corner_and_that_is_kept() {
        let now = |app: &App| app.world().resource::<TableSize>().now;
        for (n, way) in CORNERS.into_iter().enumerate() {
            let (mut app, hands) = app();
            let hand = hands[n % 2];
            let (net, asked) = Net::for_test();
            app.insert_resource(net);
            let corner = corner(&outline(), way).unwrap();
            // Brought near it, the hand is drawn onto it.
            let taken = corner * 1.03;
            bring(&mut app, hand, taken, 1.0);
            let on = Vec3::new(corner.x, BOARD_HEIGHT, corner.y);
            assert!(both_hands::drawn(&mut app, hand).distance(on) < 1e-3);
            // A grip away from it is none of its.
            both_hands::squeeze(&mut app, hands[(n + 1) % 2], true);
            bring(&mut app, hand, taken, 1.3);
            assert_eq!(now(&app), 1.0);
            both_hands::squeeze(&mut app, hands[(n + 1) % 2], false);
            bring(&mut app, hand, taken, 1.0);
            both_hands::squeeze(&mut app, hand, true);
            assert!(
                (now(&app) - 1.0).abs() < 1e-4,
                "taken hold of, it is as it was"
            );
            for size in [1.5, 1.2, 1.7] {
                // As far as the hand goes, so far does the corner.
                bring(&mut app, hand, taken + corner * (size - 1.0), 1.0);
                assert!((now(&app) - size).abs() < 2e-3, "{} at {size}", now(&app));
                let at = both_hands::drawn(&mut app, hand);
                assert!(at.distance(on) < 1e-3, "still on it: {at}");
            }
            assert!(asked.try_recv().is_err(), "nothing kept while it is held");
            bring(&mut app, hand, taken, 9.0);
            let most = now(&app);
            assert!(
                (1.7..=MOST_SIZE).contains(&most),
                "{most}: as there is room for"
            );
            both_hands::squeeze(&mut app, hand, false);
            assert!(matches!(
                asked.try_recv(),
                Ok(Request::RememberTableSize(kept)) if kept == most
            ));
            assert_eq!(now(&app), most, "it stays so");
            // Taken again where it is now, and pushed in: no smaller than it is made.
            bring(&mut app, hand, corner, most);
            both_hands::squeeze(&mut app, hand, true);
            assert!((now(&app) - most).abs() < 1e-3);
            bring(&mut app, hand, corner, 1.3);
            assert!((now(&app) - 1.3).abs() < 2e-3, "{}", now(&app));
            bring(&mut app, hand, corner, 0.4);
            assert_eq!(now(&app), 1.0);
        }
    }

    #[test]
    fn what_was_kept_is_how_large_it_starts_and_an_option_says_otherwise() {
        for (option, is) in [(None, 1.4), (Some(1.2), 1.2)] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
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
