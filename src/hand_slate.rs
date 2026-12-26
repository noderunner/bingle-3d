//! The status board on a slate of stone in a headset player's left hand (`stone_slate.rs`): how the game
//! stands, the seats, the chat, the history, and the book of reference, all of what stands at the window's
//! right (`side.rs`, `status_board.rs`), pointed at and clicked with the other hand's beam.
//!
//! - **It is that very column**, given to the slate's face (`side::OnFace`) while a game whose look has a
//!   status board is watched in a headset: nothing of the board is made twice, and nothing of it is known
//!   here. A seat's card and the pages of the book lie over the board there, one at a time, each with its
//!   way back and its cross (`card::stands_on`); what a small button under the board does, which the card
//!   of words says in the window, is said at the slate's foot ([`say`]).
//! - **It is held by its lower left corner**, over the hand and leaning back to the eyes ([`HELD`]), and
//!   goes with the hand (`LeftHand`, which `vr.rs` tells it): clear of that hand's own beam, and with its
//!   face to the other. The stone hides what is behind it from a beam.
//! - **What the game asks of the player now is on a section of its own over it** (`hand_slate/prompt.rs`), as
//!   wide as the slate and in the same stone: a headset has no plaque over an action panel.
//! - **A grip on its upper right corner sizes it** (`hand_slate/grip.rs`): the other hand's beam takes hold of
//!   it, and the slate, the section with it, grows out of the hand that holds it and shrinks back into it.
//! - **An anchor on its upper left corner lets go of it** (`hand_slate/anchor.rs`): it floats where it is then,
//!   until another press has it in the hand again.
//! - **What a beam may click on it is lit and felt** as the beam comes onto it (`hand_slate/touch.rs`), as the
//!   buttons on the board are.
//! - **What is written on it stands out of it** (`hand_slate/relief.rs`): its frame, its tabs, the seats, and the
//!   plates, tiles and covers of a seat's card.
//! - **The button that goes back is the slate's while the player looks at it** (`hand_slate/back.rs`).
//! - The left hand's button brings it up and puts it away ([`HandSlate`]), as the headset's menu does, and
//!   while it is up that hand's directional pad turns its tabs ([`TurnTab`]).
//!
//! `--vr-slate` holds it before the window's camera, for the mouse, to look at it there.

mod anchor;
mod back;
mod grip;
mod prompt;
mod relief;
mod touch;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub use self::anchor::Floats;
use self::anchor::{Anchor, Way};
#[cfg_attr(not(feature = "vr"), allow(unused_imports))]
pub use self::back::{AtSlate, StepBack};
pub use self::grip::Kept;
use self::grip::{Handle, HandleTrim, SizeGrip, SlateSize};
use crate::action_panel::Now;
use crate::camera::OrbitCamera;
use crate::fonts::UiFonts;
use crate::game_panel::SeatCards;
use crate::panel_art::{BONE, GOLD};
use crate::ray_pointer::{Grip, Panel, Pulse, RayPointer, RayPointerPlugin, panel_hit};
use crate::side::{OnFace, SideColumn};
use crate::sounds::Cue;
use crate::status_board::card::CardSpot;
use crate::status_board::{FACE_FOOT, OnBoard, Tabs, Turner};
use crate::stone_slate::{self, BRONZE, Coming, Made, Making, Shape, StoneSlatePlugin, Trim};
use crate::table_size::{TableSize, measured};
use crate::vr_panels::{InHeadset, OnScreen, place_in_front};
use crate::words_card::{Say, Saying};

/// The slate: a face 205 by 307 mm, a little larger than a sheet of paper with the stone round it.
const SHAPE: Shape = Shape {
    pixels: UVec2::new(640, 960),
    metres: 0.00032,
    scale: 1.5,
    grain: 2.4,
};

/// Where the slate is held, from the hand that holds it, which points along its −z, and how it is turned:
/// its lower left corner over the hand, its face up and a little towards the player's other side.
fn held() -> Transform {
    let turned = Quat::from_rotation_y(LOOKS_ASIDE) * Quat::from_rotation_x(-LEANS);
    Transform::from_translation(OVER_HAND).with_rotation(turned)
}

/// Where on the slate it is held, from its middle: near its lower left corner.
fn held_corner() -> Vec3 {
    let whole = SHAPE.whole();
    Vec3::new(-whole.x / 2.0 + CORNER, -whole.y / 2.0, 0.0)
}

/// Where the middle of a slate `size` times as large is, that is held at `held` and turned as that is.
fn stands(held: Transform, size: f32) -> Transform {
    let corner = held.scale * held_corner() * size;
    Transform::from_translation(held.translation - held.rotation * corner)
        .with_rotation(held.rotation)
        .with_scale(held.scale)
}

/// How far the slate leans back against the hand (which points down a little as it is held, and so leans
/// it further) and is turned to the player's right, in radians; how far in from its corner the hand has
/// it; and where that is from the hand, in metres.
const LEANS: f32 = 0.3;
const LOOKS_ASIDE: f32 = 0.2;
const CORNER: f32 = 0.05;
const OVER_HAND: Vec3 = Vec3::new(0.0, 0.035, -0.02);

/// Before the window's camera (`--vr-slate`): where its middle is as the camera sees it.
const BEFORE_CAMERA: Vec3 = Vec3::new(-0.29, -0.035, -0.66);

/// The type of the words at its foot.
const WORDS: f32 = 16.0;

pub struct HandSlatePlugin {
    /// `--vr-slate`: before the window's camera, for the mouse.
    pub preview: bool,
}

/// Whether the slate is up.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HandSlate {
    pub open: bool,
}

/// Where the left hand is in the world, pointing along its −z, while a headset says.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct LeftHand(pub Option<Transform>);

/// The slate's tab so many places further along the row is asked for; nothing while it is not up.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnTab(pub i32);

/// Held before the window's camera.
#[derive(Resource)]
struct Preview;

/// The systems that put the slate in the hand, for who says where that is to be before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Carried;

/// How far it has come.
#[derive(Resource, Debug, Default, Clone, Copy)]
struct Up(Coming);

#[derive(Resource, Debug, Clone, Copy)]
struct TheSlate {
    made: Made,
    /// The words at its foot.
    foot: Entity,
    /// The section over it, and the node of what is asked there.
    over: Made,
    asks: Entity,
}

/// The mouse as a beam, where the slate is held before the window.
#[derive(Component)]
struct MouseBeam;

impl Plugin for HandSlatePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<StoneSlatePlugin>() {
            app.add_plugins(StoneSlatePlugin);
        }
        add_systems(app);
        touch::add(app);
        relief::add(app);
        back::add(app);
        if self.preview {
            app.add_plugins(RayPointerPlugin)
                .insert_resource(Preview)
                .insert_resource(HandSlate { open: true })
                .add_systems(Startup, |mut commands: Commands| {
                    commands.spawn((MouseBeam, RayPointer::bundle(9)));
                })
                .add_systems(
                    PostUpdate,
                    (
                        hold_before_camera.before(Carried),
                        point_with_mouse.after(Carried),
                    )
                        .before(TransformSystems::Propagate),
                );
        }
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<HandSlate>()
        .init_resource::<LeftHand>()
        .init_resource::<InHeadset>()
        .init_resource::<OnFace>()
        .init_resource::<OnBoard>()
        .init_resource::<Up>()
        .init_resource::<Now>()
        .init_resource::<Saying>()
        .init_resource::<SlateSize>()
        .init_resource::<Floats>()
        .add_message::<TurnTab>()
        .add_message::<Pulse>()
        .add_message::<Cue>()
        .add_systems(
            Startup,
            (grip::take_kept, (make, (grip::make, anchor::make)).chain()),
        )
        .add_systems(
            Update,
            (
                lay,
                turn_tabs,
                (grip::pull, anchor::press, grip::light, paint).chain(),
                anchor::show_sign.after(anchor::press),
                say.after(Say),
                prompt::tell,
            ),
        )
        .add_systems(
            PostUpdate,
            carry.in_set(Carried).before(TransformSystems::Propagate),
        );
}

fn make(mut commands: Commands, mut making: Making) {
    let made = stone_slate::make(&mut commands, &mut making, "Slate in the hand", SHAPE);
    // What is behind the stone is not clicked through it.
    commands.entity(made.stone).insert(Pickable::default());
    let foot = commands
        .spawn((
            Name::new("Words at the slate's foot"),
            UiTargetCamera(made.hung.camera),
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(0),
                height: px(FACE_FOOT),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(7),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let (over, asks) = prompt::make(&mut commands, &mut making, made);
    commands.insert_resource(TheSlate {
        made,
        foot,
        over,
        asks,
    });
}

/// What stands in the window by itself, and is the slate's in a headset.
type OnSlate = Or<(With<SideColumn>, With<CardSpot>)>;

/// Lays the column and the card on the slate, up or not, while a status board is there and the player is
/// in a headset, and gives them back to the window otherwise.
fn lay(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    (on_board, in_headset): (Res<OnBoard>, Res<InHeadset>),
    preview: Option<Res<Preview>>,
    mut face: ResMut<OnFace>,
    roots: Query<(Entity, Option<&UiTargetCamera>), OnSlate>,
) {
    let Some(slate) = slate else {
        return;
    };
    let here = on_board.0 && (in_headset.0 || preview.is_some());
    let camera = slate.made.hung.camera;
    for (root, target) in &roots {
        let is = target.is_some_and(|t| t.0 == camera);
        if here && !is {
            // It may have been on the screen (`vr_panels.rs`).
            commands
                .entity(root)
                .remove::<OnScreen>()
                .insert(UiTargetCamera(camera));
        } else if !here && is {
            commands.entity(root).remove::<UiTargetCamera>();
        }
    }
    face.set_if_neq(OnFace(here.then_some(SHAPE.pixels.as_vec2())));
}

/// Turns the tabs as asked, while the slate is up.
fn turn_tabs(
    mut asked: MessageReader<TurnTab>,
    (slate, face): (Res<HandSlate>, Res<OnFace>),
    tabs: Option<Res<Tabs>>,
    cards: Option<ResMut<SeatCards>>,
    mut turner: Turner,
) {
    let by: i32 = asked.read().map(|t| t.0).sum();
    let Some(tabs) = tabs.filter(|_| by != 0 && slate.open && face.0.is_some()) else {
        return;
    };
    turner.turn_to(tabs.chosen.along(by));
    // A page of the book read alone lies over whichever tab is chosen: it would hide the one turned to.
    if let Some(mut cards) = cards.filter(|c| c.alone()) {
        cards.close();
    }
}

/// The bands round the slate's face and the section's are in the paint of the player's seat, and so are the
/// handles on its corners, but while they are lit.
fn paint(
    slate: Option<Res<TheSlate>>,
    now: Res<Now>,
    handles: Query<&Handle>,
    mut trims: Query<&mut Trim, Without<HandleTrim>>,
    mut on_handles: Query<(&mut Trim, &HandleTrim)>,
) {
    let Some(slate) = slate else {
        return;
    };
    if let Some(now) = now.0.as_ref() {
        for band in [slate.made.trim, slate.over.trim] {
            if let Ok(mut trim) = trims.get_mut(band) {
                trim.set_if_neq(Trim(now.paint));
            }
        }
    }
    let rest = trims.get(slate.made.trim).map_or(BRONZE, |t| t.0);
    for (mut trim, of) in &mut on_handles {
        trim.set_if_neq(Trim(grip::paint(rest, of, &handles)));
    }
}

/// Says at the slate's foot what the card of words would beside the mouse, while a beam is on a panel, and
/// what the anchor does, while one is on that.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn say(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    (saying, face): (Res<Saying>, Res<OnFace>),
    beams: Query<&RayPointer>,
    floats: Res<Floats>,
    anchors: Query<&Handle, (With<Anchor>, Without<SizeGrip>)>,
    fonts: Option<Res<UiFonts>>,
    mut said: Local<Option<crate::words_card::Words>>,
) {
    let (Some(slate), Some(fonts)) = (slate, fonts) else {
        return;
    };
    let on_panel = face.0.is_some() && beams.iter().any(RayPointer::on_panel);
    let anchor = anchor::words(floats.0, &anchors).filter(|_| face.0.is_some());
    let words = anchor.as_ref().or(saying.0.as_ref().filter(|_| on_panel));
    if said.as_ref() == words {
        return;
    }
    *said = words.cloned();
    let mut foot = commands.entity(slate.foot);
    foot.despawn_related::<Children>();
    let Some(words) = words else {
        return;
    };
    foot.with_children(|foot| {
        for run in &words.heading {
            if let Some(paint) = run.dot {
                foot.spawn((
                    Node {
                        width: px(WORDS * 0.7),
                        height: px(WORDS * 0.7),
                        border_radius: BorderRadius::MAX,
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(paint),
                ));
            }
            foot.spawn((
                Text::new(run.words.clone()),
                fonts.semibold(WORDS),
                TextColor(GOLD),
                TextLayout::no_wrap(),
            ));
        }
        if !words.meaning.is_empty() {
            foot.spawn((
                Text::new(words.meaning.clone()),
                fonts.regular(WORDS - 1.0),
                TextColor(BONE),
            ));
        }
    });
}

/// Where the slate was held, or where it floats.
#[derive(Default)]
struct Was {
    place: Option<Transform>,
    floated: bool,
    /// On its way to the hand that has taken it again.
    way: Option<Way>,
    /// How large the table was made then (`table_size.rs`).
    table: Option<f32>,
}

/// Puts the slate in the hand, or leaves it where it floats, and shows it or hides it.
#[allow(clippy::too_many_arguments)]
fn carry(
    slate: Option<Res<TheSlate>>,
    (open, face, hand): (Res<HandSlate>, Res<OnFace>, Res<LeftHand>),
    (size, mut floats): (Res<SlateSize>, ResMut<Floats>),
    (eyes, table): (stone_slate::Eyes, Option<Res<TableSize>>),
    time: Res<Time>,
    mut up: ResMut<Up>,
    mut places: Query<&mut Transform, Without<OrbitCamera>>,
    mut cameras: Query<&mut Camera>,
    mut seen: Query<&mut Visibility>,
    mut was: Local<Was>,
) {
    let Some(slate) = slate else {
        return;
    };
    // It floats in the player's own room, which is drawn as small as the table is made large.
    let table = table.map_or(1.0, |t| t.now);
    let before = was.table.replace(table).unwrap_or(table);
    if before != table {
        was.place = was.place.map(|place| measured(place, before, table));
    }
    let wanted = open.open && face.0.is_some();
    if wanted && !up.0.drawn() && floats.0 {
        // Brought up again: where it was left, if the player would find it there.
        let near = |place: Transform| {
            eyes.at()
                .is_none_or(|e| anchor::is_near(e, place.translation))
        };
        if !was.place.is_some_and(near) {
            (floats.0, *was) = (false, Was::default());
        }
    }
    up.0 = up.0.step(wanted, time.delta_secs());
    let drawn = up.0.drawn();
    if !drawn && !floats.0 {
        *was = Was::default();
    }
    if was.floated && !floats.0 {
        was.way = was.place.map(Way::begun);
    }
    was.floated = floats.0;
    // Let go of, it stays where it was, and a hand lost sight of leaves it there too; with neither hand nor
    // such a place it stands before the player.
    let place = match hand.0.filter(|_| !floats.0 || was.place.is_none()) {
        Some(hand) => {
            let place = hand * held();
            match was.way {
                Some(way) => {
                    let (at, left) = way.step(place, time.delta_secs());
                    was.way = left;
                    Some(at)
                }
                None => Some(place),
            }
        }
        None => was.place.or_else(|| {
            let middle = eyes.at().map(place_in_front)?;
            Some(middle * Transform::from_translation(held_corner() * size.0))
        }),
    };
    if let (true, Some(place), Ok(mut at)) = (drawn, place, places.get_mut(slate.made.node)) {
        was.place = Some(place);
        let stands = stands(place, size.0);
        *at = stands.with_scale(stands.scale * up.0.size() * size.0);
    }
    for made in [slate.made, slate.over] {
        stone_slate::show(made, drawn, &mut cameras, &mut seen);
    }
}

/// The hand that has the slate before the window's camera, squarely.
fn hold_before_camera(cameras: Query<&Transform, With<OrbitCamera>>, mut hand: ResMut<LeftHand>) {
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    // As it is at its own size: made larger, it grows out of the hand.
    let (held, own) = (held(), stands(held(), 1.0));
    let rotation = camera.rotation * held.rotation.inverse();
    let middle = camera.transform_point(BEFORE_CAMERA);
    hand.0 = Some(Transform {
        translation: middle - rotation * own.translation,
        rotation,
        scale: Vec3::ONE,
    });
}

/// The mouse over the slate held before the window is a beam that points at it.
fn point_with_mouse(
    slate: Option<Res<TheSlate>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    panels: Query<(&Panel, &GlobalTransform)>,
    handles: Query<(&Grip, &GlobalTransform), With<Handle>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut beams: Query<(&mut Transform, &mut RayPointer), With<MouseBeam>>,
) {
    let (Some(slate), Ok((mut at, mut beam))) = (slate, beams.single_mut()) else {
        return;
    };
    let ray = windows
        .single()
        .ok()
        .and_then(Window::cursor_position)
        .zip(cameras.iter().next())
        .and_then(|(cursor, (camera, place))| camera.viewport_to_world(place, cursor).ok());
    // One that holds a handle goes on past the slate.
    let holds = beam.holding().is_some();
    let on = ray.filter(|ray| {
        let on_face = panels
            .get(slate.made.hung.quad)
            .is_ok_and(|(panel, place)| panel_hit(*ray, place, panel.size, panel.pixels).is_some());
        let on_handle = handles
            .iter()
            .any(|(grip, place)| panel_hit(*ray, place, grip.size, UVec2::ONE).is_some());
        holds || on_face || on_handle
    });
    if beam.tracked != on.is_some() {
        beam.tracked = on.is_some();
    }
    if let Some(ray) = on {
        *at = Transform::from_translation(ray.origin).looking_to(ray.direction, Vec3::Y);
    }
    // One let go of in the frame it was pressed in is a click too.
    let down = buttons.pressed(MouseButton::Left) || buttons.just_pressed(MouseButton::Left);
    let down = down && on.is_some();
    beam.squeeze(if down { 1.0 } else { 0.0 });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::GameChat;
    use crate::history::Page;
    use crate::net::{LookBack, Net, WatchStatus};
    use crate::status_board::Tab;
    use crate::vr_hud::HudHead;

    /// A hand of a player sat at the table, pointing ahead and a little down.
    fn hand() -> Transform {
        Transform::from_xyz(-0.2, 0.1, 0.45).with_rotation(Quat::from_rotation_x(-0.25))
    }

    #[test]
    fn it_stands_over_the_hand_and_faces_the_player() {
        let eyes = Vec3::new(0.0, 0.45, 0.75);
        let at = stands(hand() * held(), 1.0);
        let to = (eyes - at.translation).normalize();
        assert!((at.rotation * Vec3::Z).dot(to) > 0.95, "read as it is held");
        assert!((at.rotation * Vec3::Y).y > 0.7, "its top is up");
        // All of it is over the hand, which has it near its lower left corner.
        let own = || stands(held(), 1.0);
        let half = SHAPE.whole() / 2.0;
        let corner = |x: f32, y: f32| own().transform_point(Vec3::new(x * half.x, y * half.y, 0.0));
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            assert!(corner(x, y).y > 0.02);
        }
        assert!(corner(-1.0, -1.0).length() < 0.08);
        // So that hand's own beam goes by under it.
        let place = GlobalTransform::from(own());
        let ray = Ray3d::new(Vec3::ZERO, Dir3::NEG_Z);
        assert_eq!(panel_hit(ray, &place, SHAPE.whole(), UVec2::ONE), None);
    }

    fn app() -> App {
        let (net, _) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<GameChat>()
            .init_resource::<LookBack>()
            .init_resource::<Page>()
            .init_resource::<Tabs>()
            .init_resource::<SeatCards>()
            .insert_resource(HudHead(Some(Transform::from_xyz(0.0, 0.45, 0.75))))
            .insert_resource(InHeadset(true))
            .insert_resource(OnBoard(true));
        add_systems(&mut app);
        app.world_mut().spawn((SideColumn, Node::default()));
        app
    }

    #[test]
    fn it_has_the_status_board_in_a_headset_and_gives_it_back() {
        let mut app = app();
        app.world_mut().resource_mut::<InHeadset>().0 = false;
        app.update();
        app.update();
        let on = |app: &mut App| {
            let camera = app.world().resource::<TheSlate>().made.hung.camera;
            let mut columns = app
                .world_mut()
                .query_filtered::<Option<&UiTargetCamera>, With<SideColumn>>();
            let target = columns.single(app.world()).unwrap().map(|t| t.0);
            (target == Some(camera), app.world().resource::<OnFace>().0)
        };
        assert_eq!(on(&mut app), (false, None), "the window's");
        app.world_mut().resource_mut::<InHeadset>().0 = true;
        app.update();
        app.update();
        assert_eq!(on(&mut app), (true, Some(Vec2::new(640.0, 960.0))));
        // A game with no such board leaves the column where it was.
        app.world_mut().resource_mut::<OnBoard>().0 = false;
        app.update();
        app.update();
        assert_eq!(on(&mut app), (false, None));
    }

    #[test]
    fn it_comes_up_in_the_hand_and_goes_with_it() {
        let mut app = app();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(20),
        ));
        for _ in 0..5 {
            app.update();
        }
        let made = app.world().resource::<TheSlate>().made;
        let seen = |app: &App| *app.world().get::<Visibility>(made.node).unwrap();
        let at = |app: &App| *app.world().get::<Transform>(made.node).unwrap();
        assert_eq!(seen(&app), Visibility::Hidden, "not until it is asked for");
        app.insert_resource(HandSlate { open: true })
            .insert_resource(LeftHand(Some(hand())));
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(seen(&app), Visibility::Visible);
        let over = app.world().resource::<TheSlate>().over;
        assert_eq!(
            app.world().get::<Visibility>(over.node),
            Some(&Visibility::Visible),
            "what is asked, over it"
        );
        assert!(
            app.world()
                .get::<Camera>(over.hung.camera)
                .unwrap()
                .is_active
        );
        let is_held = |app: &App, hand: Transform, size: f32| {
            let (at, held) = (at(app), hand * held());
            let corner = at.transform_point(held_corner());
            corner.distance(held.translation) < 1e-5
                && at.rotation.angle_between(held.rotation) < 1e-3
                && (at.scale - Vec3::splat(size)).length() < 1e-5
        };
        assert!(is_held(&app, hand(), 1.0));
        let moved = hand().with_translation(Vec3::new(0.1, 0.2, 0.4));
        app.insert_resource(LeftHand(Some(moved)));
        app.update();
        assert!(is_held(&app, moved, 1.0));
        // Made larger, it grows out of the hand: the corner that is held stays.
        app.insert_resource(SlateSize(1.5));
        app.update();
        assert!(is_held(&app, moved, 1.5));
        // Lost sight of, it stays there.
        app.insert_resource(LeftHand(None));
        app.update();
        assert!(is_held(&app, moved, 1.5));
        app.insert_resource(HandSlate { open: false });
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(seen(&app), Visibility::Hidden);
    }

    /// The other hand, its beam on this place on the slate (from its middle, at its own size).
    fn point(app: &mut App, by: Entity, on: Vec2) {
        let slate = stands(hand() * held(), 1.0);
        let from = Vec3::new(0.25, 0.1, 0.45);
        let to = slate.transform_point(on.extend(0.0));
        *app.world_mut().get_mut::<Transform>(by).unwrap() =
            Transform::from_translation(from).looking_at(to, Vec3::Y);
    }

    #[test]
    fn the_grip_pulled_by_the_other_hand_sizes_the_slate_and_the_size_is_kept() {
        let mut app = app();
        let (net, asked) = Net::for_test();
        app.insert_resource(net)
            .insert_resource(grip::Kept(Some(1.2)))
            .init_resource::<bevy::picking::pointer::PointerMap>()
            .add_plugins((
                bevy::transform::TransformPlugin,
                crate::panel_grip::PanelGripPlugin,
            ))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(20),
            ))
            .insert_resource(HandSlate { open: true })
            .insert_resource(LeftHand(Some(hand())));
        let right = app.world_mut().spawn(RayPointer::bundle(1)).id();
        for _ in 0..20 {
            app.update();
        }
        let size = |app: &App| app.world().resource::<SlateSize>().0;
        assert_eq!(size(&app), 1.2, "as it was kept");
        let grip = app
            .world_mut()
            .query_filtered::<Entity, With<SizeGrip>>()
            .single(app.world())
            .unwrap();
        let trim = |app: &mut App| {
            app.world_mut()
                .query::<(&Trim, &HandleTrim)>()
                .iter(app.world())
                .find(|(_, of)| of.0 == grip)
                .unwrap()
                .0
                .0
        };
        let rest = trim(&mut app);
        // Where the grip is, from the slate's held corner, at its own size.
        let way = grip::at() - held_corner().xy();
        let on = |times: f32| held_corner().xy() + way * times;
        point(&mut app, right, on(1.2));
        app.update();
        (app.world_mut().get_mut::<RayPointer>(right).unwrap()).hold_for_test(grip, 0.5);
        app.update();
        app.update();
        assert!((size(&app) - 1.2).abs() < 1e-4, "taking it changes nothing");
        assert_ne!(trim(&mut app), rest, "lit");
        // The hand moved: the grip goes with its beam.
        for times in [1.6, 0.8] {
            point(&mut app, right, on(times));
            for _ in 0..3 {
                app.update();
            }
            assert!((size(&app) - times).abs() < 1e-3, "{} {times}", size(&app));
            let at = app
                .world()
                .get::<GlobalTransform>(grip)
                .unwrap()
                .translation();
            let beam = app.world().get::<GlobalTransform>(right).unwrap();
            let off = (at - beam.translation()).cross(*beam.forward()).length();
            assert!(off < 0.02, "under the beam: {off}");
        }
        assert!(asked.try_recv().is_err(), "nothing kept while it is held");
        // Let go of, it stays as large, and that is kept.
        *app.world_mut().get_mut::<RayPointer>(right).unwrap() = RayPointer::default();
        app.update();
        app.update();
        assert!((size(&app) - 0.8).abs() < 1e-3);
        assert!(matches!(
            asked.try_recv(),
            Ok(crate::net::Request::RememberSlateSize(kept)) if (kept - 0.8).abs() < 1e-3
        ));
        assert_eq!(trim(&mut app), rest);
    }

    /// An app with the slate up in the hand, and the other hand's pointer, on the anchor.
    fn with_anchor() -> (App, Entity, Entity) {
        let mut app = app();
        app.init_resource::<bevy::picking::pointer::PointerMap>()
            .add_plugins(bevy::transform::TransformPlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(20),
            ))
            .insert_resource(HandSlate { open: true })
            .insert_resource(LeftHand(Some(hand())));
        let right = app.world_mut().spawn(RayPointer::bundle(1)).id();
        steps(&mut app, 20);
        let anchor = app
            .world_mut()
            .query_filtered::<Entity, With<Anchor>>()
            .single(app.world())
            .unwrap();
        (app, right, anchor)
    }

    fn steps(app: &mut App, count: usize) {
        for _ in 0..count {
            app.update();
        }
    }

    fn slate_at(app: &App) -> Vec3 {
        let made = app.world().resource::<TheSlate>().made;
        app.world().get::<Transform>(made.node).unwrap().translation
    }

    /// A pull of that pointer's trigger on the anchor, let go of again.
    fn press_anchor(app: &mut App, by: Entity, anchor: Entity) {
        app.world_mut()
            .get_mut::<RayPointer>(by)
            .unwrap()
            .hold_for_test(anchor, 0.5);
        steps(app, 3);
        *app.world_mut().get_mut::<RayPointer>(by).unwrap() = RayPointer::default();
        app.update();
    }

    #[test]
    fn let_go_of_by_its_anchor_it_floats_where_it_is_until_it_is_taken_again() {
        let (mut app, right, anchor) = with_anchor();
        let signs = |app: &mut App| -> Vec<Visibility> {
            let mut signs = app
                .world_mut()
                .query::<(&anchor::Sign, &Visibility)>()
                .iter(app.world())
                .map(|(sign, seen)| (*sign == anchor::Sign::FREE, *seen))
                .collect::<Vec<_>>();
            signs.sort_by_key(|(free, _)| *free);
            signs.into_iter().map(|(_, seen)| seen).collect()
        };
        assert_eq!(signs(&mut app), [Visibility::Inherited, Visibility::Hidden]);
        let before = slate_at(&app);
        press_anchor(&mut app, right, anchor);
        assert!(app.world().resource::<Floats>().0, "once for one pull");
        assert_eq!(signs(&mut app), [Visibility::Hidden, Visibility::Inherited]);
        // The hand goes elsewhere: it does not.
        let moved = hand().with_translation(Vec3::new(0.1, 0.2, 0.4));
        app.insert_resource(LeftHand(Some(moved)));
        steps(&mut app, 5);
        assert!(slate_at(&app).distance(before) < 1e-5);
        // Put away and brought up again, it is there still.
        app.insert_resource(HandSlate { open: false });
        steps(&mut app, 20);
        app.insert_resource(HandSlate { open: true });
        steps(&mut app, 20);
        assert!(slate_at(&app).distance(before) < 1e-5);
        // Taken again it comes to the hand, in a moment.
        press_anchor(&mut app, right, anchor);
        assert!(!app.world().resource::<Floats>().0);
        let there = stands(moved * held(), 1.0).translation;
        let off = slate_at(&app).distance(there);
        assert!(off > 0.01 && off < before.distance(there), "{off}");
        steps(&mut app, 20);
        assert!(slate_at(&app).distance(there) < 1e-5);
    }

    #[test]
    fn it_is_as_large_to_the_player_and_floats_where_it_did_as_the_table_grows() {
        let (mut app, right, anchor) = with_anchor();
        let made = app.world().resource::<TheSlate>().made;
        let scale = |app: &App| app.world().get::<Transform>(made.node).unwrap().scale.x;
        app.insert_resource(TableSize::default());
        press_anchor(&mut app, right, anchor);
        let (before, own) = (slate_at(&app), scale(&app));
        let mut size = TableSize::for_test(2.0);
        app.insert_resource(size);
        app.update();
        assert!(slate_at(&app).distance(before / 2.0) < 1e-5);
        assert!((scale(&app) - own / 2.0).abs() < 1e-5);
        size.ask(1.0);
        app.insert_resource(size);
        app.update();
        assert!(slate_at(&app).distance(before) < 1e-5);
        assert!((scale(&app) - own).abs() < 1e-5);
    }

    #[test]
    fn left_out_of_sight_it_is_in_the_hand_when_it_is_brought_up_again() {
        let (mut app, right, anchor) = with_anchor();
        press_anchor(&mut app, right, anchor);
        app.insert_resource(HandSlate { open: false });
        steps(&mut app, 20);
        // The player has turned round.
        let away = Transform::from_xyz(0.0, 0.45, 0.75).looking_to(Vec3::Z, Vec3::Y);
        let moved = hand().with_translation(Vec3::new(0.0, 0.2, 1.2));
        app.insert_resource(HudHead(Some(away)))
            .insert_resource(LeftHand(Some(moved)))
            .insert_resource(HandSlate { open: true });
        steps(&mut app, 20);
        assert!(!app.world().resource::<Floats>().0);
        let there = stands(moved * held(), 1.0).translation;
        assert!(slate_at(&app).distance(there) < 1e-5);
    }

    #[test]
    fn the_tabs_turn_while_it_is_up_and_only_then() {
        let mut app = app();
        app.add_systems(
            PreUpdate,
            |chat: Res<GameChat>, back: Res<LookBack>, mut tabs: ResMut<Tabs>| {
                tabs.chosen = Tab::of(chat.open, back.open);
            },
        );
        app.update();
        app.update();
        let turn = |app: &mut App, by: i32| {
            app.world_mut().write_message(TurnTab(by));
            app.update();
            app.update();
            app.world().resource::<Tabs>().chosen
        };
        assert_eq!(turn(&mut app, 1), Tab::Seats, "it is not up");
        app.insert_resource(HandSlate { open: true });
        app.world_mut()
            .resource_mut::<SeatCards>()
            .open_alone("room", 1);
        assert_eq!(turn(&mut app, 1), Tab::Chat);
        assert!(
            !app.world().resource::<SeatCards>().alone(),
            "nothing lies over it"
        );
        assert_eq!(turn(&mut app, -1), Tab::Seats);
        assert_eq!(turn(&mut app, -1), Tab::History, "and round");
    }
}
