//! The game's menu on a slate of stone in a headset player's left hand (`stone_slate.rs`). For a game whose look
//! has a status board, that: how the game stands, the seats, the chat, the history, and the book of reference, all of what stands at the window's
//! right (`side.rs`, `status_board.rs`), pointed at and clicked with the other hand's beam.
//!
//! - **It is that very column**, given to the slate's face (`side::OnFace`) while a game whose look has a
//!   status board is watched in a headset: nothing of the board is made twice, and nothing of it is known
//!   here. A seat's card and the pages of the book lie over the board there, one at a time, each with its
//!   way back and its cross (`card::stands_on`); what a small button under the board does, which the card
//!   of words says in the window, is said at the slate's foot ([`say`]).
//! - **For any other game it is the game's own panel** (`game_panel::PanelOnSlate`), written larger, and the
//!   column's chat and moves cover it while one is open ([`lay`]). It comes up by itself as such a game is first
//!   played ([`bring_up`]). Before and after, put away, the panel stands beside the table (`vr_panels.rs`).
//! - **It is held by its lower left corner**, over the hand and leaning back to the eyes ([`held`]), and
//!   goes with the hand (`HandsAt`, which `vr.rs` tells it): clear of that hand's own beam, and with its
//!   face to the other. The stone hides what is behind it from a beam.
//! - **That hand's grip lets go of it**, to float where it is, and either hand's closed on an edge takes it again,
//!   by that place (`hand_slate/held.rs`).
//! - **A hand on any of its corners sizes it** (`hand_slate/size.rs`), its grip closed: the slate, the section with
//!   it, grows out of the hand that has it, or out of the corner across, and shrinks back into it.
//! - **What the game asks of the player now is on a section of its own over it** (`hand_slate/prompt.rs`), as
//!   wide as the slate and in the same stone: a headset has no plaque over an action panel.
//! - **What a beam may click on it is lit and felt** as the beam comes onto it (`hand_slate/touch.rs`), as the
//!   buttons on the board are.
//! - **What is written on it stands out of it** (`hand_slate/relief.rs`): its frame, its tabs, the seats, and the
//!   plates, tiles and covers of a seat's card.
//! - **The button that goes back is the slate's while the player looks at it** (`hand_slate/back.rs`).
//! - The left hand's button brings it up and puts it away ([`HandSlate`]), as the headset's menu does, and
//!   while it is up that hand's directional pad turns its tabs ([`TurnTab`]).
//!
//! `--vr-slate` holds it before the window's camera, for the mouse, to look at it there.

mod back;
mod held;
mod prompt;
mod relief;
mod size;
mod touch;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[cfg_attr(not(feature = "vr"), allow(unused_imports))]
pub use self::back::{AtSlate, StepBack};
pub use self::held::Held;
#[cfg(feature = "vr")]
pub use self::held::in_hand;
pub use self::size::Kept;
use self::size::SlateSize;
use crate::action_panel::Now;
use crate::appearance::Appearances;
use crate::camera::{OrbitCamera, nearer};
use crate::fonts::UiFonts;
use crate::game_panel::{self, GamePanel, PanelOnSlate, SeatCards};
use crate::grasp::{self, Side};
use crate::net::WatchStatus;
use crate::panel_art::{BONE, GOLD};
use crate::ray_pointer::{Panel, Pulse, RayPointer, RayPointerPlugin, panel_hit};
use crate::side::{OnFace, SideColumn};
use crate::sounds::Cue;
use crate::status_board::card::CardSpot;
use crate::status_board::{FACE_FOOT, OnBoard, Tab, Tabs, Turner};
use crate::stone_slate::{self, Coming, Made, Making, Shape, StoneSlatePlugin, Trim};
use crate::table_size::TableSize;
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

/// Where on the slate it is held as it is brought up, from its middle: near its lower left corner.
fn held_corner() -> Vec3 {
    let whole = SHAPE.whole();
    Vec3::new(-whole.x / 2.0 + CORNER, -whole.y / 2.0, 0.0)
}

/// Where the middle of a slate `size` times as large is, whose place `on` it is at `held`, and turned as that is.
fn stands(held: Transform, on: Vec2, size: f32) -> Transform {
    let on = held.scale * on.extend(0.0) * size;
    Transform::from_translation(held.translation - held.rotation * on)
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

/// Where the hands are in the world, each pointing along its −z, while a headset says.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct HandsAt {
    pub left: Option<Transform>,
    pub right: Option<Transform>,
}

impl HandsAt {
    fn of(&self, side: Side) -> Option<Transform> {
        match side {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }
}

/// The slate's tab so many places further along the row is asked for; nothing while it is not up.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnTab(pub i32);

/// Held before the window's camera.
#[derive(Resource)]
struct Preview;

/// The systems that put the slate in the hand, for who says where that is to be before.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Carried;

/// Where what is on the slate is given to it, for who gives the game's panel to anything else after.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Laid;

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
        .init_resource::<HandsAt>()
        .init_resource::<InHeadset>()
        .init_resource::<OnFace>()
        .init_resource::<OnBoard>()
        .init_resource::<PanelOnSlate>()
        .init_resource::<Up>()
        .init_resource::<Now>()
        .init_resource::<Saying>()
        .init_resource::<SlateSize>()
        .init_resource::<Held>()
        .add_message::<TurnTab>()
        .add_message::<Pulse>()
        .add_message::<Cue>()
        .add_systems(
            Startup,
            (size::take_kept, (make, (size::make, held::make)).chain()),
        )
        .add_systems(
            Update,
            (
                (bring_up, lay).chain().in_set(Laid),
                turn_tabs,
                (held::take, size::pull, held::offer)
                    .chain()
                    .after(grasp::Gripped),
                paint,
                say.after(Say),
                prompt::tell,
            ),
        )
        .add_systems(
            PostUpdate,
            carry
                .in_set(Carried)
                .before(grasp::Felt)
                .before(TransformSystems::Propagate),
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

/// Whether the game watched has its panel on the slate: it has no status board, whose slate it is otherwise. A test
/// room has a panel of its own.
fn has_menu(on_board: &OnBoard, watching: Option<&WatchStatus>) -> bool {
    let table = watching.and_then(|w| w.table.as_ref());
    !on_board.0 && table.is_some_and(|t| !t.test_room())
}

/// Brings the slate up by itself, for a game whose panel is on it, once as the game is first played: what may be
/// chosen and the button that plays a move are there alone. And as the chat or the moves are opened on that panel
/// beside the table.
fn bring_up(
    (on_board, in_headset): (Res<OnBoard>, Res<InHeadset>),
    (watching, tabs): (Option<Res<WatchStatus>>, Option<Res<Tabs>>),
    mut slate: ResMut<HandSlate>,
    mut brought: Local<Option<String>>,
    mut page: Local<Tab>,
) {
    let before = std::mem::replace(&mut *page, tabs.map_or(Tab::Seats, |t| t.chosen));
    let Some(watching) = watching.filter(|w| in_headset.0 && has_menu(&on_board, Some(w))) else {
        return;
    };
    let room = watching.table.as_ref().map(|t| t.room_code.clone());
    let begins = game_panel::is_played(&watching) && *brought != room;
    if begins {
        *brought = room;
    }
    let opened = before == Tab::Seats && *page != Tab::Seats;
    if (begins || opened) && !slate.open {
        slate.open = true;
    }
}

/// What stands in the window by itself, and is the slate's in a headset.
type OnTheFace = Or<(With<SideColumn>, With<CardSpot>, With<GamePanel>)>;

/// Lays the column and the card on the slate, up or not, while a status board is there and the player is
/// in a headset, and gives them back to the window otherwise. For a game with no status board, the column and the
/// game's panel; but that stands beside the table (`vr_panels.rs`) while the slate is put away and the game is not
/// being played, so that the way on is never out of sight.
fn lay(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    (on_board, in_headset): (Res<OnBoard>, Res<InHeadset>),
    (preview, open): (Option<Res<Preview>>, Res<HandSlate>),
    watching: Option<Res<WatchStatus>>,
    (mut face, mut panel): (ResMut<OnFace>, ResMut<PanelOnSlate>),
    roots: Query<(Entity, Option<&UiTargetCamera>, Has<GamePanel>), OnTheFace>,
) {
    let Some(slate) = slate else {
        return;
    };
    let watching = watching.as_deref();
    let menu = has_menu(&on_board, watching);
    let here = (on_board.0 || menu) && (in_headset.0 || preview.is_some());
    let menu = here && menu && (open.open || watching.is_some_and(game_panel::is_played));
    let camera = slate.made.hung.camera;
    for (root, target, is_panel) in &roots {
        let is = target.is_some_and(|t| t.0 == camera);
        let wanted = if is_panel { menu } else { here };
        if wanted && !is {
            // It may have been on the screen (`vr_panels.rs`).
            commands
                .entity(root)
                .remove::<OnScreen>()
                .insert(UiTargetCamera(camera));
        } else if !wanted && is {
            commands.entity(root).remove::<UiTargetCamera>();
        }
    }
    face.set_if_neq(OnFace(here.then_some(SHAPE.pixels.as_vec2())));
    panel.set_if_neq(PanelOnSlate(menu));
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

/// The bands round the slate's face and the section's are in the paint of the player's seat.
fn paint(
    slate: Option<Res<TheSlate>>,
    now: Res<Now>,
    (watching, appearances): (Option<Res<WatchStatus>>, Option<Res<Appearances>>),
    mut trims: Query<&mut Trim>,
) {
    // Where there is no action panel to say it, as the seat is shown anywhere.
    let seat = || {
        let table = watching.as_ref()?.table.as_ref()?;
        let yours = table.yours()?.seat;
        let seat = table.info.seats.iter().find(|s| s.seat == yours)?;
        let paints = appearances.as_ref()?.seat_paints(&table.info.id, seat);
        paints.first().copied()
    };
    let paint = now.0.as_ref().map(|now| now.paint).or_else(seat);
    let (Some(slate), Some(paint)) = (slate, paint) else {
        return;
    };
    for band in [slate.made.trim, slate.over.trim] {
        if let Ok(mut trim) = trims.get_mut(band) {
            trim.set_if_neq(Trim(paint));
        }
    }
}

/// Says at the slate's foot what the card of words would beside the mouse, while a beam is on a panel.
fn say(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    (saying, face): (Res<Saying>, Res<OnFace>),
    beams: Query<&RayPointer>,
    fonts: Option<Res<UiFonts>>,
    mut said: Local<Option<crate::words_card::Words>>,
) {
    let (Some(slate), Some(fonts)) = (slate, fonts) else {
        return;
    };
    let on_panel = face.0.is_some() && beams.iter().any(RayPointer::on_panel);
    let words = saying.0.as_ref().filter(|_| on_panel);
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
                Text::new(crate::words_card::parts(&words.meaning).join("\n")),
                fonts.regular(WORDS - 1.0),
                TextColor(BONE),
            ));
        }
    });
}

/// Puts the slate in the hand, or leaves it where it floats, and shows it or hides it.
#[allow(clippy::too_many_arguments)]
fn carry(
    slate: Option<Res<TheSlate>>,
    (open, face, hands): (Res<HandSlate>, Res<OnFace>, Res<HandsAt>),
    (size, mut held): (Res<SlateSize>, ResMut<Held>),
    (eyes, table): (stone_slate::Eyes, Option<Res<TableSize>>),
    time: Res<Time>,
    mut up: ResMut<Up>,
    mut places: Query<&mut Transform, Without<OrbitCamera>>,
    mut cameras: Query<&mut Camera>,
    mut seen: Query<&mut Visibility>,
    // How large the table was made then (`table_size.rs`).
    mut was: Local<Option<f32>>,
) {
    let Some(slate) = slate else {
        return;
    };
    // It floats in the player's own room, which is drawn as small as the table is made large.
    let table = table.map_or(1.0, |t| t.now);
    let before = was.replace(table).unwrap_or(table);
    if before != table {
        held.measure(before, table);
    }
    let wanted = open.open && face.0.is_some();
    if wanted && !up.0.drawn() && held.by.is_none() {
        // Brought up again: where it was left, if the player would find it there.
        let near = |place: Transform| {
            eyes.at()
                .is_none_or(|e| held::is_near(e, place.translation))
        };
        if !held.place.is_some_and(near) {
            *held = Held::default();
        }
    }
    up.0 = up.0.step(wanted, time.delta_secs());
    let drawn = up.0.drawn();
    if !drawn && held.by.is_some() {
        held.set_if_neq(Held::default());
    }
    if drawn {
        // Let go of, it stays where it was, and a hand lost sight of leaves it there too; with neither hand nor
        // such a place it stands before the player.
        if let Some(hand) = held.by.and_then(|side| hands.of(side)) {
            held.step(hand, time.delta_secs());
        } else if held.place.is_none() {
            let middle = eyes.at().map(place_in_front);
            let on = Transform::from_translation(held.on.extend(0.0) * size.0);
            held.place = middle.map(|middle| middle * on);
        }
    }
    let place = held.place.filter(|_| drawn);
    if let (Some(place), Ok(mut at)) = (place, places.get_mut(slate.made.node)) {
        let stands = stands(place, held.on, size.0);
        *at = stands.with_scale(stands.scale * up.0.size() * size.0);
    }
    for made in [slate.made, slate.over] {
        stone_slate::show(made, drawn, &mut cameras, &mut seen);
    }
}

/// The hand that has the slate before the window's camera, squarely.
fn hold_before_camera(cameras: Query<&Transform, With<OrbitCamera>>, mut hands: ResMut<HandsAt>) {
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    // As it is at its own size: made larger, it grows out of the hand.
    let (held, own) = (held(), stands(held(), held_corner().xy(), 1.0));
    let rotation = camera.rotation * held.rotation.inverse();
    let low = -SHAPE.whole() / 2.0;
    let corners = [low.x, -low.x].map(|x| BEFORE_CAMERA + Vec3::new(x, low.y, 0.0));
    let by = nearer(camera, corners);
    let middle = camera.transform_point(BEFORE_CAMERA * by);
    hands.left = Some(Transform {
        translation: middle - rotation * own.translation * by,
        rotation,
        scale: Vec3::splat(by),
    });
}

/// The mouse over the slate held before the window is a beam that points at it.
fn point_with_mouse(
    slate: Option<Res<TheSlate>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    panels: Query<(&Panel, &GlobalTransform)>,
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
    let on = ray.filter(|ray| {
        panels
            .get(slate.made.hung.quad)
            .is_ok_and(|(panel, place)| panel_hit(*ray, place, panel.size, panel.pixels).is_some())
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
    use crate::grasp::both_hands;
    use crate::history::Page;
    use crate::net::{LookBack, Net, WatchStatus};
    use crate::status_board::Tab;
    use crate::table_size::measured;
    use crate::vr_hud::HudHead;

    /// A hand of a player sat at the table, pointing ahead and a little down.
    fn hand() -> Transform {
        Transform::from_xyz(-0.2, 0.1, 0.45).with_rotation(Quat::from_rotation_x(-0.25))
    }

    #[test]
    fn it_stands_over_the_hand_and_faces_the_player() {
        let eyes = Vec3::new(0.0, 0.45, 0.75);
        let at = stands(hand() * held(), held_corner().xy(), 1.0);
        let to = (eyes - at.translation).normalize();
        assert!((at.rotation * Vec3::Z).dot(to) > 0.95, "read as it is held");
        assert!((at.rotation * Vec3::Y).y > 0.7, "its top is up");
        // All of it is over the hand, which has it near its lower left corner.
        let own = || stands(held(), held_corner().xy(), 1.0);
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

    fn left(at: Option<Transform>) -> HandsAt {
        HandsAt {
            left: at,
            right: None,
        }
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
        // With no game there is nothing to lay on it.
        app.world_mut().resource_mut::<OnBoard>().0 = false;
        app.update();
        app.update();
        assert_eq!(on(&mut app), (false, None));
    }

    /// A game with no status board has its panel on the slate, which comes up by itself as the game begins; put
    /// away, that is gone while the game is played, and beside the table before and after.
    #[test]
    fn it_has_the_panel_of_a_game_with_no_status_board() {
        let mut app = app();
        app.world_mut().resource_mut::<OnBoard>().0 = false;
        let panel = app.world_mut().spawn((GamePanel, Node::default())).id();
        let mut table = crate::table::tests::table(3);
        table.state.status = "waiting".into();
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);
        let step = |app: &mut App| {
            (0..3).for_each(|_| app.update());
            let camera = app.world().resource::<TheSlate>().made.hung.camera;
            let target = app.world().get::<UiTargetCamera>(panel).map(|t| t.0);
            let on = app.world().resource::<PanelOnSlate>().0;
            assert_eq!(on, target == Some(camera));
            (app.world().resource::<HandSlate>().open, on)
        };
        let status = |app: &mut App, status: &str| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table.as_mut().unwrap().state.status = status.into();
        };
        assert_eq!(step(&mut app), (false, false), "in its lobby");
        status(&mut app, "active");
        assert_eq!(step(&mut app), (true, true), "as it begins");
        assert!(app.world().resource::<OnFace>().0.is_some());
        app.world_mut().resource_mut::<HandSlate>().open = false;
        assert_eq!(step(&mut app), (false, true), "put away, it stays so");
        status(&mut app, "finished");
        assert_eq!(
            step(&mut app),
            (false, false),
            "over, it is beside the table"
        );
        app.world_mut().resource_mut::<HandSlate>().open = true;
        assert_eq!(step(&mut app), (true, true), "or in the hand");
        app.world_mut().resource_mut::<InHeadset>().0 = false;
        assert!(!step(&mut app).1, "the window's again");
        assert_eq!(app.world().resource::<OnFace>().0, None);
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
            .insert_resource(left(Some(hand())));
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
        app.insert_resource(left(Some(moved)));
        app.update();
        assert!(is_held(&app, moved, 1.0));
        // Made larger, it grows out of the hand: the corner that is held stays.
        app.insert_resource(SlateSize(1.5));
        app.update();
        assert!(is_held(&app, moved, 1.5));
        // Lost sight of, it stays there.
        app.insert_resource(left(None));
        app.update();
        assert!(is_held(&app, moved, 1.5));
        app.insert_resource(HandSlate { open: false });
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(seen(&app), Visibility::Hidden);
    }

    /// The slate up in the left hand, and both hands there, as `vr.rs` tells of them.
    struct Player {
        app: App,
        left: Entity,
        right: Entity,
    }

    impl Player {
        fn new() -> Self {
            let mut app = app();
            app.add_plugins(bevy::transform::TransformPlugin)
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    std::time::Duration::from_millis(20),
                ))
                .insert_resource(HandSlate { open: true })
                .add_systems(PreUpdate, tell_full)
                .add_systems(PostUpdate, tell_hands.before(Carried));
            let [left, right] = both_hands::add(&mut app);
            *both_hands::get::<Transform>(&mut app, left) = hand();
            let mut player = Player { app, left, right };
            player.steps(20);
            player
        }

        fn steps(&mut self, count: usize) {
            (0..count).for_each(|_| self.app.update());
        }

        /// The player's own hand brought there.
        fn put(&mut self, hand: Entity, at: Vec3) {
            both_hands::put(&mut self.app, hand, at);
            self.steps(30);
        }

        fn squeeze(&mut self, hand: Entity, closed: bool) {
            both_hands::squeeze(&mut self.app, hand, closed);
        }

        /// The grip closed and opened again.
        fn press(&mut self, hand: Entity) {
            self.squeeze(hand, true);
            self.squeeze(hand, false);
        }

        fn drawn(&mut self, hand: Entity) -> Vec3 {
            both_hands::drawn(&mut self.app, hand)
        }

        /// Where a place on the slate is in the world, from its middle at its own size.
        fn at(&self, on: Vec2) -> Vec3 {
            let node = self.app.world().resource::<TheSlate>().made.node;
            let at = self.app.world().get::<Transform>(node).unwrap();
            at.transform_point(on.extend(0.0))
        }

        /// How far beyond the controller the hand is.
        fn further(&mut self, hand: Entity) -> f32 {
            let of = both_hands::get::<grasp::GraspHand>(&mut self.app, hand);
            let (own, from) = (of.own_place(), of.off_controller());
            let at = *both_hands::get::<Transform>(&mut self.app, hand);
            at.transform_point(from).distance(own)
        }

        fn turned(&self) -> Quat {
            let node = self.app.world().resource::<TheSlate>().made.node;
            self.app.world().get::<Transform>(node).unwrap().rotation
        }

        fn corners(&self) -> [Vec3; 4] {
            size::corners().map(|corner| self.at(corner))
        }

        fn by(&self) -> Option<Side> {
            self.app.world().resource::<Held>().by
        }

        fn size(&self) -> f32 {
            self.app.world().resource::<SlateSize>().0
        }

        fn up(&mut self, open: bool) {
            self.app.insert_resource(HandSlate { open });
            self.steps(20);
        }
    }

    fn tell_hands(
        hands: Query<(&grasp::GraspHand, &Transform)>,
        table: Option<Res<TableSize>>,
        mut told: ResMut<HandsAt>,
    ) {
        for (hand, at) in &hands {
            let at = Some(measured(*at, 1.0, table.as_ref().map_or(1.0, |t| t.now)));
            match hand.side() {
                Side::Left => told.left = at,
                Side::Right => told.right = at,
            }
        }
    }

    fn tell_full(
        (slate, face, held): (Res<HandSlate>, Res<OnFace>, Res<Held>),
        mut hands: Query<&mut grasp::GraspHand>,
    ) {
        for mut hand in &mut hands {
            hand.full = held::in_hand(&slate, &face, &held, hand.side());
        }
    }

    /// How far apart the corners are from where they were, at the most.
    fn moved(now: [Vec3; 4], was: [Vec3; 4]) -> f32 {
        let far = now.into_iter().zip(was).map(|(a, b)| a.distance(b));
        far.fold(0.0, f32::max)
    }

    #[test]
    fn the_grip_of_the_hand_that_has_it_lets_go_of_it_and_takes_it_again() {
        let mut player = Player::new();
        let (left, right) = (player.left, player.right);
        assert_eq!(player.by(), Some(Side::Left));
        let before = player.corners();
        player.squeeze(left, true);
        assert_eq!(player.by(), None, "let go of as the grip closes");
        player.steps(20);
        assert_eq!(player.by(), None, "once for one press");
        player.squeeze(left, false);
        assert!(moved(player.corners(), before) < 1e-5, "just where it was");
        // Closed again there, it is taken again, and has not moved.
        player.steps(20);
        player.press(left);
        assert_eq!(player.by(), Some(Side::Left));
        assert!(moved(player.corners(), before) < 0.08);
        // It is the hand's again, and needs no closed grip for that.
        let was = player.corners();
        player.steps(20);
        let still = player.corners();
        both_hands::get::<Transform>(&mut player.app, left).translation += Vec3::X * 0.1;
        player.steps(20);
        let went = player.corners()[0] - still[0];
        assert!(went.distance(Vec3::X * 0.1) < 1e-3, "{went}");
        assert!(moved(still, was) < 0.08);
        // The other hand's grip, away from it, has nothing to do with it.
        player.press(right);
        assert_eq!(player.by(), Some(Side::Left));
    }

    #[test]
    fn either_hand_takes_one_that_floats_by_any_edge() {
        let whole = held::outline();
        let middle = whole.center();
        for on in [
            middle.with_x(whole.min.x),
            middle.with_x(whole.max.x),
            middle.with_y(whole.min.y),
            middle.with_y(whole.max.y),
        ] {
            for side in [Side::Left, Side::Right] {
                let mut player = Player::new();
                player.press(player.left);
                let hand = match side {
                    Side::Left => player.left,
                    Side::Right => player.right,
                };
                // Away from it a grip takes nothing.
                let before_it = player.turned() * Vec3::Z;
                player.put(hand, player.at(on) + before_it * 0.2);
                player.press(hand);
                assert_eq!(player.by(), None);
                // Near the edge, the hand is drawn onto it.
                player.put(hand, player.at(on) + before_it * 0.03);
                assert!(player.drawn(hand).distance(player.at(on)) < 2e-3);
                let before = player.corners();
                // Held far out the hand is beyond the controller, and with the slate in it is not.
                let further = player.further(hand);
                player.squeeze(hand, true);
                assert_eq!(player.by(), Some(side), "{on}");
                let far = moved(player.corners(), before);
                assert!(far < 0.031 + further, "it hardly moves: {far}, {further}");
                player.squeeze(hand, false);
                player.steps(20);
                // The edge has come between its fingers, and stays there.
                both_hands::get::<Transform>(&mut player.app, hand)
                    .translation
                    .y += 0.05;
                player.steps(3);
                let off = player.drawn(hand).distance(player.at(on));
                assert!(off < 2e-3, "{side:?} {on}: {off}");
                player.press(hand);
                assert_eq!(player.by(), None);
            }
        }
    }

    #[test]
    fn let_go_of_it_stays_until_it_is_brought_up_out_of_sight() {
        let mut player = Player::new();
        let left = player.left;
        player.press(left);
        let before = player.corners();
        player.put(left, Vec3::new(-0.5, 0.1, 0.6));
        assert!(moved(player.corners(), before) < 1e-5);
        // Put away and brought up again, it is there still.
        player.up(false);
        player.up(true);
        assert!(moved(player.corners(), before) < 1e-5);
        assert_eq!(player.by(), None);
        // The player has turned round meanwhile: it is in the left hand.
        player.up(false);
        let away = Transform::from_xyz(0.0, 0.45, 0.75).looking_to(Vec3::Z, Vec3::Y);
        player.app.insert_resource(HudHead(Some(away)));
        player.up(true);
        assert_eq!(player.by(), Some(Side::Left));
        let at = *both_hands::get::<Transform>(&mut player.app, left) * held();
        assert!(player.at(held_corner().xy()).distance(at.translation) < 1e-5);
    }

    #[test]
    fn put_away_in_the_right_hand_it_comes_up_in_the_left() {
        let mut player = Player::new();
        let (left, right) = (player.left, player.right);
        player.press(left);
        let edge = held::outline().center().with_x(held::outline().max.x);
        player.put(right, player.at(edge));
        player.press(right);
        assert_eq!(player.by(), Some(Side::Right));
        player.up(false);
        player.up(true);
        assert_eq!(player.by(), Some(Side::Left));
    }

    #[test]
    fn the_other_hand_sizes_one_that_is_held_by_any_corner() {
        for (n, corner) in size::corners().into_iter().enumerate() {
            let mut player = Player::new();
            let right = player.right;
            let stays = player.at(held_corner().xy());
            // Near the corner the hand is drawn onto it; so taken, nothing changes.
            let beside = Vec3::new(0.01, 0.01, 0.015);
            player.put(right, player.at(corner) + beside);
            assert!(player.drawn(right).distance(player.at(corner)) < 2e-3);
            player.squeeze(right, true);
            assert!((player.size() - 1.0).abs() < 1e-4);
            assert_eq!(player.by(), Some(Side::Left));
            // Drawn out it is larger and pushed in smaller, the hand on the corner and the slate in the other.
            let middle = player.at(held::outline().center());
            let out = (player.at(corner) - middle).normalize();
            let from = player.at(corner) + beside;
            player.put(right, from + out * 0.06);
            let large = player.size();
            assert!(large > 1.1, "{n}: {large}");
            let off = player.drawn(right).distance(player.at(corner));
            assert!(off < 2e-3, "{n}: {off}");
            player.put(right, from - out * 0.06);
            assert!(player.size() < 0.9, "{n}: {}", player.size());
            assert!(player.at(held_corner().xy()).distance(stays) < 1e-5);
            // Let go of, it stays as large.
            let small = player.size();
            player.squeeze(right, false);
            player.put(right, from + out * 0.3);
            assert_eq!(player.size(), small);
        }
    }

    #[test]
    fn either_hand_sizes_one_that_floats_from_the_corner_across_and_that_is_kept() {
        for (n, side) in [
            (0, Side::Left),
            (1, Side::Right),
            (2, Side::Left),
            (3, Side::Right),
        ] {
            let mut player = Player::new();
            let (net, asked) = Net::for_test();
            player.app.insert_resource(net);
            player.press(player.left);
            let hand = match side {
                Side::Left => player.left,
                Side::Right => player.right,
            };
            let before = player.corners();
            let (corner, across) = (before[n], before[(n + 2) % 4]);
            player.put(hand, corner);
            player.squeeze(hand, true);
            player.put(hand, across + (corner - across) * 1.3);
            assert!((player.size() - 1.3).abs() < 2e-3, "{}", player.size());
            assert!(player.corners()[(n + 2) % 4].distance(across) < 1e-5);
            assert_eq!(player.by(), None, "sized, and not taken");
            assert!(asked.try_recv().is_err(), "nothing kept while it is drawn");
            player.squeeze(hand, false);
            assert!(matches!(
                asked.try_recv(),
                Ok(crate::net::Request::RememberSlateSize(kept)) if kept == player.size()
            ));
        }
    }

    #[test]
    fn it_is_as_large_as_it_was_kept() {
        let mut app = app();
        app.insert_resource(size::Kept(Some(1.2)));
        app.update();
        assert_eq!(app.world().resource::<SlateSize>().0, 1.2);
    }

    #[test]
    fn it_is_as_large_to_the_player_and_floats_where_it_did_as_the_table_grows() {
        let mut player = Player::new();
        player.app.insert_resource(TableSize::default());
        player.press(player.left);
        let before = player.corners();
        let mut size = TableSize::for_test(2.0);
        player.app.insert_resource(size);
        player.steps(1);
        assert!(moved(player.corners(), before.map(|at| at / 2.0)) < 1e-5);
        size.ask(1.0);
        player.app.insert_resource(size);
        player.steps(1);
        assert!(moved(player.corners(), before) < 1e-5);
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
