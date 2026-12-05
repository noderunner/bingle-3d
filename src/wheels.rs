//! A choice among orders the seats may play in, shown as wheels, for a game whose look has
//! `[wheels]` (look format 22). Nothing here names a game or says what an order is: the look
//! says which of the game's choices are shown so, where the view lists the seats in the order
//! each gives, and what a wheel and each seat's piece on it are (`WheelsLook`); the server, as
//! ever, what may be chosen and what each choice is called.
//!
//! - **While the choices are all the seat on impulse has to say** (every choice the turn
//!   offers is one of the look's, and no click on the board is), the window is darkened and a
//!   wheel for each stands side by side over it: a piece of the look, each seat's own piece
//!   lying on it in the order the choice gives, the first at the top and the rest the way
//!   round the look says for that choice. Whatever shows the way (an arrow carved in the
//!   wheel) is the model's.
//! - **A click on a wheel** makes its choice, and sends the move where that is the whole of
//!   it (`Turn::end_with`: where the impulse goes on, the turn does, and *Back* brings the
//!   wheels back); the window is as it was at once. The pointer over a wheel lifts it a little, lights the
//!   ground under it in the paint of the seat being played, and the card of words says the
//!   choice's label and what it does.
//! - **The table may be looked at first**: a button under the wheels takes them away for this
//!   turn, and the choices are where they always were, on the panel.
//!
//! The wheels are pieces of the game's look, drawn as the table's are: `board.rs` lays them
//! (`board::show_wheels`, a [`Stage`] under the board with a [`Model`] for each wheel, on a
//! render layer of their own), a camera of this module's draws them into a picture, and the
//! interface shows that picture over the darkened window. [`read`], [`places`] and [`fit`],
//! which decide what is shown and where, have no Bevy systems in them.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::appearance::{Appearances, MOST_WHEELS, Way, WheelsLook};
use crate::browser::colors;
use crate::environment::{Chosen, Environments};
use crate::fonts::UiFonts;
use crate::net::api::{GameInfo, Gesture, Position};
use crate::net::{Net, WatchStatus};
use crate::play::{self, Outcome, Turn};
use crate::sounds::Cue;
use crate::words_card::{Say, Saying, Words};

pub struct WheelsPlugin;

impl Plugin for WheelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shown>()
            .init_resource::<Dismissed>()
            .init_resource::<WatchStatus>()
            .add_systems(Startup, spawn_overlay)
            .add_systems(
                Update,
                (follow, rebuild, (film, place, point, lean)).chain(),
            )
            .add_systems(Update, explain.in_set(Say));
    }
}

/// The render layer the wheels are drawn on, which only this module's camera sees.
pub const LAYER: usize = 8;

/// A wheel's share of the picture, against its own width: the room round it.
const SPREAD: f32 = 1.24;

/// How far from straight above the wheels are looked at, towards the player.
const TILT: f32 = 0.38;

/// The side of a wheel's share of the picture, in pixels.
const TILE: u32 = 768;

/// How much larger the wheel pointed at is drawn, and how fast it gets there (a second).
const LIFTED: f32 = 1.06;
const LIFT_RATE: f32 = 12.0;

/// The most of the window's width the wheels take together, and of its height each.
const WIDE: f32 = 0.9;
const HIGH: f32 = 0.52;

/// The window darkened behind the wheels.
const SCRIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.86);

/// One wheel: the choice it makes, what the game calls that and says it does, the piece it
/// is, and the seats in the order the choice gives, the way round it they lie.
#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    pub choice: Gesture,
    pub label: String,
    pub hint: String,
    pub base: String,
    pub way: Way,
    pub seats: Vec<Seated>,
}

/// A seat on a wheel: its color word, and its piece where the look gives it one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seated {
    pub seat: u32,
    pub color: String,
    pub piece: Option<String>,
}

/// The wheels this turn is shown as: one for each choice it offers, in the server's order,
/// when every choice it offers is one of the look's, no click on the board is offered beside
/// them, and the view lists the seats for each. None otherwise: a turn that offers anything
/// else is the panel's and the board's.
pub fn read(look: &WheelsLook, info: &GameInfo, position: &Position, turn: &Turn) -> Vec<Wheel> {
    let choices = turn.choices();
    if choices.is_empty() || choices.len() > MOST_WHEELS || !turn.targets().is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for choice in choices {
        let Some(wheel) = (choice.kind == "action")
            .then(|| look.choices.get(&choice.value))
            .flatten()
        else {
            return Vec::new();
        };
        let seats: Vec<Seated> = position
            .view_seats(&look.order, &choice.value)
            .into_iter()
            .filter_map(|n| {
                let seat = info.seats.iter().find(|s| s.seat == n)?;
                Some(Seated {
                    seat: n,
                    color: seat.color.clone(),
                    piece: look.seats.get(&seat.color).cloned(),
                })
            })
            .collect();
        if seats.len() < 2 {
            return Vec::new();
        }
        let action = info.actions.iter().find(|a| a.id == choice.value);
        out.push(Wheel {
            label: crate::game_panel::choice_label(info, &choice),
            hint: action.map(|a| a.hint.clone()).unwrap_or_default(),
            base: wheel.base.clone(),
            way: wheel.way,
            seats,
            choice,
        });
    }
    out
}

/// Where `seats` pieces lie round a wheel's middle, `radius` out, as (x, z) on the table,
/// which the wheels are looked at across from +z: the first at the top (the far side), the
/// rest at equal turns `way` round, seen from above.
pub fn places(seats: usize, way: Way, radius: f32) -> Vec<Vec2> {
    (0..seats)
        .map(|k| {
            let turn = TAU * k as f32 / seats as f32;
            let side = match way {
                Way::Clockwise => turn.sin(),
                Way::CounterClockwise => -turn.sin(),
            };
            Vec2::new(side, -turn.cos()) * radius
        })
        .collect()
}

/// How much smaller than the look says `seats` pieces `width` across are drawn so that
/// neighbours `radius` out from the middle keep a little apart: 1 while they do.
pub fn fit(seats: usize, radius: f32, width: f32) -> f32 {
    if seats < 2 || width <= 0.0 {
        return 1.0;
    }
    let apart = 2.0 * radius * (PI / seats as f32).sin();
    (apart / (width * 1.06)).min(1.0)
}

/// Where wheel `i` of `count` stands on the stage, along x: side by side about its middle,
/// each with its share of room.
pub fn centre(i: usize, count: usize, radius: f32) -> f32 {
    (i as f32 - (count as f32 - 1.0) / 2.0) * 2.0 * radius * SPREAD
}

/// The wheels shown now: none, or those of the turn being played.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Shown(pub Vec<Wheel>);

/// The player has taken this turn's wheels away, to look at the table.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Dismissed(bool);

/// Where the wheels are laid to be drawn, which `board.rs` spawns under the board with what
/// is shown: how many, and how far out the largest reaches.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    pub count: usize,
    pub radius: f32,
}

/// A wheel on the stage, by its place among those shown: the node its pieces are under.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model(pub usize);

/// The whole overlay: the darkened window and what stands on it.
#[derive(Component)]
struct Overlay;

/// A wheel's button, by its place among those shown, and the paint it is lit in.
#[derive(Component)]
struct WheelButton(usize);

/// The square a wheel is shown in, sized to the window.
#[derive(Component)]
struct Tile;

/// The ground under a wheel, lit while it is pointed at.
#[derive(Component)]
struct Ground {
    wheel: usize,
    paint: Color,
}

/// The picture of the wheels, over their buttons.
#[derive(Component)]
struct Picture;

/// The button that takes the wheels away.
#[derive(Component)]
struct LookFirst;

/// The wheel the pointer is over.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Pointed(Option<usize>);

fn spawn_overlay(mut commands: Commands) {
    commands.init_resource::<Pointed>();
    commands.spawn((
        Name::new("Wheels"),
        Overlay,
        crate::login::MainOnly,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(18),
            ..default()
        },
        BackgroundColor(SCRIM),
        // Over the panels, under the card of words, the escape menu and the pointer.
        GlobalZIndex(30),
    ));
}

/// What the turn being played is shown as.
fn follow(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    mut dismissed: ResMut<Dismissed>,
    mut shown: ResMut<Shown>,
) {
    let now = (|| {
        let table = watching.table.as_ref().filter(|t| t.to_play())?;
        let look = appearances.as_ref()?.for_game(&table.info.id)?;
        let turn = watching.turn.as_ref()?;
        Some(read(
            look.wheels.as_ref()?,
            &table.info,
            &table.state.state,
            turn,
        ))
    })()
    .unwrap_or_default();
    if now.is_empty() && dismissed.0 {
        dismissed.0 = false;
    }
    let now = if dismissed.0 { Vec::new() } else { now };
    if shown.0 != now {
        shown.0 = now;
    }
}

/// Builds the overlay again when what is shown changes.
fn rebuild(
    mut commands: Commands,
    shown: Res<Shown>,
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    fonts: Option<Res<UiFonts>>,
    overlay: Single<(Entity, &mut Node), With<Overlay>>,
    mut pointed: ResMut<Pointed>,
) {
    if !shown.is_changed() {
        return;
    }
    let (root, mut node) = overlay.into_inner();
    commands.entity(root).despawn_related::<Children>();
    pointed.set_if_neq(Pointed(None));
    let (Some(fonts), false) = (fonts, shown.0.is_empty()) else {
        node.display = Display::None;
        return;
    };
    node.display = Display::Flex;
    let table = watching.table.as_ref();
    // The paint of the seat being played, in which a wheel pointed at is lit.
    let paint = table
        .and_then(|t| {
            let seat = t.yours()?;
            let all = appearances.as_ref()?;
            Some(all.seat_paint(&t.info.id, &seat.color, seat.seat))
        })
        .unwrap_or(colors::TEXT);
    let asked = table
        .and_then(|t| t.state.state.impulse_words())
        .unwrap_or_default()
        .to_string();
    commands.entity(root).with_children(|all| {
        if !asked.is_empty() {
            all.spawn((
                Text::new(asked),
                fonts.semibold(22.0),
                TextColor(colors::TEXT),
                Pickable::IGNORE,
            ));
        }
        all.spawn((
            Name::new("Wheels' row"),
            Node {
                position_type: PositionType::Relative,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|tiles| {
                for (i, wheel) in shown.0.iter().enumerate() {
                    tiles
                        .spawn((
                            Name::new(format!("Wheel: {}", wheel.label)),
                            WheelButton(i),
                            Button,
                            Hovered::default(),
                            Node {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                row_gap: px(6),
                                ..default()
                            },
                            observe(on_press),
                        ))
                        .with_children(|tile| {
                            tile.spawn((
                                Tile,
                                Node {
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                Pickable::IGNORE,
                                children![(
                                    Ground { wheel: i, paint },
                                    Node {
                                        width: percent(100.0 / SPREAD),
                                        height: percent(100.0 / SPREAD * TILT.cos()),
                                        border_radius: BorderRadius::all(percent(50)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::NONE),
                                    BoxShadow::new(Color::NONE, px(0), px(0), px(2), px(28)),
                                    Pickable::IGNORE,
                                )],
                            ));
                            tile.spawn((
                                Text::new(wheel.label.clone()),
                                fonts.semibold(20.0),
                                TextColor(colors::TEXT),
                                Pickable::IGNORE,
                            ));
                        });
                }
            });
            row.spawn((
                Name::new("Wheels' picture"),
                Picture,
                ImageNode::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(0),
                    ..default()
                },
                Visibility::Hidden,
                Pickable::IGNORE,
            ));
        });
        all.spawn((
            Name::new("Look at the table first"),
            LookFirst,
            Button,
            Hovered::default(),
            Node {
                padding: UiRect::axes(px(14), px(6)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BorderColor::all(colors::BORDER_HOVER),
            BackgroundColor(colors::BLANK),
            observe(on_look),
            children![(
                Text::new("Look at the table first"),
                fonts.regular(14.0),
                TextColor(colors::MUTED),
                Pickable::IGNORE,
            )],
        ));
    });
}

/// Gives a stage just laid its camera and its sun, and the overlay their picture.
fn film(
    mut commands: Commands,
    stages: Query<(Entity, &Stage), Added<Stage>>,
    mut images: ResMut<Assets<Image>>,
    (environments, chosen): (Option<Res<Environments>>, Option<Res<Chosen>>),
    server: Res<AssetServer>,
    mut pictures: Query<(&mut ImageNode, &mut Visibility), With<Picture>>,
) {
    for (stage, of) in &stages {
        let count = of.count.clamp(1, MOST_WHEELS) as u32;
        let mut image =
            Image::new_target_texture(count * TILE, TILE, TextureFormat::Rgba8UnormSrgb, None);
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let image = images.add(image);
        let layer = RenderLayers::layer(LAYER);
        let side = 2.0 * of.radius * SPREAD;
        // From over the player's side of them, so the far rim is a little higher.
        let from = Vec3::new(0.0, TILT.cos(), TILT.sin()) * (of.radius * 40.0);
        let camera = commands
            .spawn((
                Name::new("Camera of the wheels"),
                Camera3d::default(),
                Camera {
                    // Drawn before the window's cameras, whose interface shows it.
                    order: -4,
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    ..default()
                },
                RenderTarget::Image(ImageRenderTarget {
                    handle: image.clone(),
                    scale_factor: 1.0,
                }),
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::Fixed {
                        width: side * count as f32,
                        height: side,
                    },
                    ..OrthographicProjection::default_3d()
                }),
                Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
                crate::scene::Apart,
                layer.clone(),
                ChildOf(stage),
            ))
            .id();
        if let (Some(environments), Some(chosen)) = (&environments, &chosen)
            && let Some(env) = environments.chosen(chosen)
        {
            let sun = crate::scene::light_overlay(&mut commands, camera, env, &server, layer);
            commands.entity(sun).insert(ChildOf(stage));
        }
        for (mut picture, mut seen) in &mut pictures {
            picture.image = image.clone();
            *seen = Visibility::Inherited;
        }
    }
}

/// Sizes the wheels to the window: side by side across most of its width, no taller than
/// leaves room for the words over and under them.
fn place(
    shown: Res<Shown>,
    overlay: Single<&ComputedNode, With<Overlay>>,
    mut tiles: Query<&mut Node, (With<Tile>, Without<Picture>)>,
    mut pictures: Query<&mut Node, With<Picture>>,
) {
    let count = shown.0.len();
    let room = overlay.size() * overlay.inverse_scale_factor();
    if count == 0 || room.x <= 0.0 {
        return;
    }
    let side = (room.x * WIDE / count as f32).min(room.y * HIGH).round();
    let (wide, high) = (px(side), px(side));
    for mut tile in &mut tiles {
        if tile.width != wide {
            tile.width = wide;
            tile.height = high;
        }
    }
    let all = px(side * count as f32);
    for mut picture in &mut pictures {
        if picture.width != all || picture.height != high {
            picture.width = all;
            picture.height = high;
        }
    }
}

/// The button that takes the wheels away, apart from a wheel's ground.
type LookButton = (With<LookFirst>, Without<Ground>);

/// Which wheel the pointer is over: its ground lit, a soft sound as the pointer comes onto it.
fn point(
    buttons: Query<(&WheelButton, &Hovered)>,
    mut grounds: Query<(&Ground, &mut BackgroundColor, &mut BoxShadow)>,
    mut looks: Query<(&Hovered, &mut BackgroundColor), LookButton>,
    mut pointed: ResMut<Pointed>,
    mut cues: MessageWriter<Cue>,
) {
    let now = buttons.iter().find(|(_, h)| h.get()).map(|(b, _)| b.0);
    for (hovered, mut ground) in &mut looks {
        let wanted = if hovered.get() {
            colors::BORDER
        } else {
            colors::BLANK
        };
        if ground.0 != wanted {
            ground.0 = wanted;
        }
    }
    if pointed.0 == now {
        return;
    }
    pointed.0 = now;
    if now.is_some() {
        cues.write(Cue::Point);
    }
    for (ground, mut background, mut shadow) in &mut grounds {
        let lit = now == Some(ground.wheel);
        background.0 = if lit {
            ground.paint.with_alpha(0.16)
        } else {
            Color::NONE
        };
        let glow = if lit {
            ground.paint.with_alpha(0.75)
        } else {
            Color::NONE
        };
        *shadow = BoxShadow::new(glow, px(0), px(0), px(2), px(28));
    }
}

/// Lifts the wheel pointed at towards the eye, and lets the others down.
fn lean(time: Res<Time>, pointed: Res<Pointed>, mut models: Query<(&Model, &mut Transform)>) {
    let step = (time.delta_secs() * LIFT_RATE).min(1.0);
    for (model, mut at) in &mut models {
        let wanted = if pointed.0 == Some(model.0) {
            LIFTED
        } else {
            1.0
        };
        let now = at.scale.x;
        if (now - wanted).abs() > 1e-4 {
            at.scale = Vec3::splat(now + (wanted - now) * step);
        }
    }
}

/// The card of words for the wheel under the pointer: the choice's label and what it does.
fn explain(pointed: Option<Res<Pointed>>, shown: Res<Shown>, mut saying: ResMut<Saying>) {
    let wheel = pointed.and_then(|p| shown.0.get(p.0?));
    if let Some(wheel) = wheel.filter(|w| !w.hint.is_empty()) {
        saying.0 = Some(Words::plain(wheel.label.clone(), wheel.hint.clone()));
    }
}

/// A click on a wheel: its choice made, and the move sent with it.
fn on_press(
    activate: On<Activate>,
    buttons: Query<&WheelButton>,
    shown: Res<Shown>,
    net: Res<Net>,
    mut watching: ResMut<WatchStatus>,
    mut cues: MessageWriter<Cue>,
) {
    let Some(wheel) = buttons
        .get(activate.entity)
        .ok()
        .and_then(|b| shown.0.get(b.0))
    else {
        return;
    };
    if play::end_with(&net, &mut watching, &wheel.choice) != Outcome::Ignored {
        cues.write(Cue::Choose);
    }
}

/// The wheels taken away for this turn.
fn on_look(_: On<Activate>, mut dismissed: ResMut<Dismissed>) {
    dismissed.0 = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{Appearance, WheelLook};
    use crate::net::api::{ActionDef, LegalSelection, Selections};

    fn look() -> WheelsLook {
        WheelsLook {
            order: "ways".into(),
            choices: [
                (
                    "left".to_string(),
                    WheelLook {
                        base: "dial".into(),
                        way: Way::Clockwise,
                    },
                ),
                (
                    "right".to_string(),
                    WheelLook {
                        base: "back".into(),
                        way: Way::CounterClockwise,
                    },
                ),
            ]
            .into(),
            seats: [("green".to_string(), "sign".to_string())].into(),
            radius: 0.012,
            size: None,
        }
    }

    /// A made-up game of three seats, one of whose two orders the game calls by a name.
    fn info() -> GameInfo {
        use crate::net::api::{Board, SeatDef};
        GameInfo {
            id: "t-wheels".into(),
            name: "A game".into(),
            seats: ["green", "blue", "red"]
                .iter()
                .zip(1..)
                .map(|(color, seat)| SeatDef {
                    seat,
                    color: color.to_string(),
                    label: String::new(),
                    colors: vec![],
                })
                .collect(),
            board: Board {
                kind: "grid".into(),
                positions: vec![],
                boards: vec![],
                regions: Default::default(),
            },
            actions: vec![ActionDef {
                id: "left".into(),
                label: "Leftwards".into(),
                kind: String::new(),
                hint: "Play passes to the left.".into(),
            }],
            ..Default::default()
        }
    }

    fn position() -> Position {
        serde_json::from_str(
            r#"{"cells":{},"ext":{"view":{"ways":{"left":[2,3,1],"right":[2,1,3]}}}}"#,
        )
        .unwrap()
    }

    fn sel(action: &str, gestures: &[(&str, &str)]) -> LegalSelection {
        LegalSelection {
            action: action.into(),
            gestures: gestures
                .iter()
                .map(|(kind, value)| Gesture {
                    kind: kind.to_string(),
                    value: value.to_string(),
                })
                .collect(),
            notation: action.into(),
            ..Default::default()
        }
    }

    fn turn(options: Vec<LegalSelection>) -> Turn {
        let mut turn = Turn::new(2);
        turn.answered(Selections {
            seat: 2,
            ply: 1,
            made: vec![],
            options,
            complete: false,
            may_end: false,
            state: None,
        });
        turn
    }

    fn both() -> Vec<LegalSelection> {
        vec![
            sel("left", &[("action", "left")]),
            sel("right", &[("action", "right")]),
        ]
    }

    #[test]
    fn a_turn_that_is_only_the_looks_choices_is_a_wheel_for_each_in_the_views_order() {
        let (info, position) = (info(), position());
        let wheels = read(&look(), &info, &position, &turn(both()));
        assert_eq!(wheels.len(), 2);
        let (left, right) = (&wheels[0], &wheels[1]);
        assert_eq!(
            (left.label.as_str(), left.base.as_str()),
            ("Leftwards", "dial")
        );
        assert_eq!(left.hint, "Play passes to the left.");
        assert_eq!(left.way, Way::Clockwise);
        let seats = |w: &Wheel| w.seats.iter().map(|s| s.seat).collect::<Vec<_>>();
        assert_eq!(seats(left), [2, 3, 1]);
        // A choice the game's definition does not label is called by its value; the seats
        // lie the other way round its wheel.
        assert_eq!(
            (right.label.as_str(), right.base.as_str()),
            ("Right", "back")
        );
        assert_eq!(
            (right.hint.as_str(), right.way),
            ("", Way::CounterClockwise)
        );
        assert_eq!(seats(right), [2, 1, 3]);
        // Each seat by its color word, with the piece the look gives that color.
        let colors: Vec<&str> = info.seats.iter().map(|s| s.color.as_str()).collect();
        for seated in &left.seats {
            assert_eq!(seated.color, colors[seated.seat as usize - 1]);
            let piece = (seated.color == "green").then(|| "sign".to_string());
            assert_eq!(seated.piece, piece);
        }
    }

    #[test]
    fn a_turn_that_offers_anything_else_is_not_shown_as_wheels() {
        let (info, position) = (info(), position());
        let read = |options| read(&look(), &info, &position, &turn(options));
        // A choice the look does not name beside them.
        let mut more = both();
        more.push(sel("pass", &[("action", "pass")]));
        assert!(read(more).is_empty());
        // A click on the board beside them.
        let mut more = both();
        more.push(sel("a1", &[("pos", "a1")]));
        assert!(read(more).is_empty());
        // One of them alone is taken by itself, as any choice with no other is.
        assert!(read(vec![sel("left", &[("action", "left")])]).is_empty());
        // No choice at all.
        assert!(read(vec![sel("a1", &[("pos", "a1")])]).is_empty());
        // A view that lists no order for a choice.
        let bare: Position = serde_json::from_str(r#"{"cells":{}}"#).unwrap();
        assert!(super::read(&look(), &info, &bare, &turn(both())).is_empty());
        // A turn waiting for the server offers nothing.
        let mut asking = turn(both());
        asking.end_with(&Gesture {
            kind: "action".into(),
            value: "left".into(),
        });
        assert!(super::read(&look(), &info, &position, &asking).is_empty());
    }

    #[test]
    fn the_first_seat_lies_at_the_top_and_the_rest_the_way_round_the_look_says() {
        let near = |a: Vec2, b: Vec2| (a - b).length() < 1e-6;
        // Seen from above, across from +z: the top is -z, the right +x.
        let round = places(4, Way::Clockwise, 2.0);
        let [top, right, bottom, left] = [
            Vec2::new(0.0, -2.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(-2.0, 0.0),
        ];
        for (at, wanted) in round.iter().zip([top, right, bottom, left]) {
            assert!(near(*at, wanted), "{round:?}");
        }
        let back = places(4, Way::CounterClockwise, 2.0);
        for (at, wanted) in back.iter().zip([top, left, bottom, right]) {
            assert!(near(*at, wanted), "{back:?}");
        }
        // An order and its reverse from the same seat put every seat where it was: the
        // wheels differ only in the way round.
        let cw = places(5, Way::Clockwise, 1.0);
        let ccw = places(5, Way::CounterClockwise, 1.0);
        for k in 1..5 {
            assert!(near(cw[k], ccw[5 - k]));
        }
        assert!(places(0, Way::Clockwise, 1.0).is_empty());
    }

    #[test]
    fn pieces_too_wide_to_lie_side_by_side_are_all_drawn_smaller() {
        // Three pieces 10 mm across, 12 mm out: 20.8 mm apart, room enough.
        assert_eq!(fit(3, 0.012, 0.010), 1.0);
        // Eight of them are 9.2 mm apart: smaller, with a little between them.
        let by = fit(8, 0.012, 0.010);
        assert!(by < 1.0 && by > 0.8, "{by}");
        let apart = 2.0 * 0.012 * (PI / 8.0).sin();
        assert!(0.010 * by < apart);
        assert_eq!(fit(1, 0.012, 0.010), 1.0);
        assert_eq!(fit(4, 0.012, 0.0), 1.0);
    }

    #[test]
    fn wheels_stand_side_by_side_about_the_stages_middle() {
        assert_eq!(centre(0, 1, 0.02), 0.0);
        let (a, b) = (centre(0, 2, 0.02), centre(1, 2, 0.02));
        assert!(
            (a + b).abs() < 1e-6 && b > 0.02,
            "apart, neither touching: {a} {b}"
        );
        assert!((b - a - 2.0 * 0.02 * SPREAD).abs() < 1e-6);
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_message::<Cue>()
            .init_resource::<Saying>()
            .insert_resource(UiFonts::for_test())
            .insert_resource(Appearances(vec![
                Appearance::parse(
                    r#"
                    games = ["t-wheels"]
                    [pieces.dial]
                    model = "models/ring.glb"
                    [pieces.back]
                    model = "models/ring.glb"
                    [wheels]
                    order = "ways"
                    radius = 0.012
                    [wheels.choices.left]
                    base = "dial"
                    [wheels.choices.right]
                    base = "back"
                    way = "counter-clockwise"
                    "#,
                )
                .unwrap(),
            ]))
            .add_plugins(WheelsPlugin);
        app
    }

    /// The game being played, this client in its second seat, which is on impulse.
    fn watching(options: Vec<LegalSelection>) -> WatchStatus {
        use crate::net::api::{Game, GameSeat, GameState};
        let table = crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: info(),
            game: Game {
                game_def_id: "t-wheels".into(),
                status: "active".into(),
                invite_url: String::new(),
                clock: None,
                impulse_deadline: String::new(),
                server_time: String::new(),
                move_time_seconds: None,
                lobby: false,
                host_seat: None,
                reservations: vec![],
                seats: ["green", "blue", "red"]
                    .iter()
                    .zip(1..)
                    .map(|(color, seat)| GameSeat {
                        seat,
                        color: color.to_string(),
                        name: format!("p{seat}"),
                        bot: String::new(),
                        yours: seat == 2,
                    })
                    .collect(),
            },
            state: GameState {
                status: "active".into(),
                impulse_seat: Some(2),
                state: position(),
                ..Default::default()
            },
            bots: vec![],
        });
        let mut watch = WatchStatus::default();
        watch.table = Some(table);
        watch.turn = Some(turn(options));
        watch
    }

    fn shown(app: &mut App) -> (Display, usize) {
        let world = app.world_mut();
        let display = world
            .query_filtered::<&Node, With<Overlay>>()
            .single(world)
            .unwrap()
            .display;
        let buttons = world.query::<&WheelButton>().iter(world).count();
        (display, buttons)
    }

    #[test]
    fn the_window_is_darkened_with_a_wheel_for_each_choice_until_one_is_made() {
        let mut app = app();
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        assert_eq!(app.world().resource::<Shown>().0.len(), 2);
        // The choice made: the turn waits for the server, and the window is as it was.
        let choice = app.world().resource::<Shown>().0[1].choice.clone();
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        assert_eq!(watch.turn.as_mut().unwrap().end_with(&choice), Outcome::Ask);
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        assert!(app.world().resource::<Shown>().0.is_empty());
    }

    #[test]
    fn the_wheels_may_be_taken_away_to_look_at_the_table_for_this_turn() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
        app.world_mut().resource_mut::<Dismissed>().0 = true;
        app.update();
        assert_eq!(shown(&mut app), (Display::None, 0));
        // They stay away while the turn is the same, and are back for the next such turn.
        app.update();
        assert_eq!(shown(&mut app).0, Display::None);
        app.world_mut().resource_mut::<WatchStatus>().turn = None;
        app.update();
        assert!(!app.world().resource::<Dismissed>().0);
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        assert_eq!(shown(&mut app), (Display::Flex, 2));
    }

    #[test]
    fn a_stage_laid_gets_a_camera_on_the_wheels_layer_and_the_overlay_its_picture() {
        let mut app = app();
        *app.world_mut().resource_mut::<WatchStatus>() = watching(both());
        app.update();
        let stage = app
            .world_mut()
            .spawn((
                Stage {
                    count: 2,
                    radius: 0.02,
                },
                Transform::default(),
            ))
            .id();
        app.update();
        let world = app.world_mut();
        let (camera, layers, of, projection) = world
            .query::<(&Camera, &RenderLayers, &ChildOf, &Projection)>()
            .single(world)
            .unwrap();
        assert_eq!(of.parent(), stage);
        assert_eq!(*layers, RenderLayers::layer(LAYER));
        assert!(matches!(camera.clear_color, ClearColorConfig::Custom(c) if c == Color::NONE));
        let Projection::Orthographic(ortho) = projection else {
            panic!("the wheels are drawn without perspective");
        };
        let ScalingMode::Fixed { width, height } = ortho.scaling_mode else {
            panic!("a fixed view");
        };
        assert!(
            (width - 2.0 * height).abs() < 1e-6,
            "two wheels side by side"
        );
        assert!(height > 2.0 * 0.02, "room round a wheel");
        let (picture, seen) = world
            .query_filtered::<(&ImageNode, &Visibility), With<Picture>>()
            .single(world)
            .unwrap();
        assert_eq!(*seen, Visibility::Inherited);
        let image = world
            .resource::<Assets<Image>>()
            .get(&picture.image)
            .unwrap();
        assert_eq!((image.width(), image.height()), (2 * TILE, TILE));
    }

    #[test]
    fn the_wheel_pointed_at_is_lifted_and_the_others_let_down() {
        let mut app = app();
        app.update();
        let a = app.world_mut().spawn((Model(0), Transform::default())).id();
        let b = app
            .world_mut()
            .spawn((Model(1), Transform::from_scale(Vec3::splat(LIFTED))))
            .id();
        // The pointer over the first one's button.
        app.world_mut().spawn((WheelButton(0), Hovered(true)));
        app.world_mut().spawn((WheelButton(1), Hovered(false)));
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            app.update();
        }
        let scale = |app: &App, e| app.world().get::<Transform>(e).unwrap().scale.x;
        assert!((scale(&app, a) - LIFTED).abs() < 0.01, "{}", scale(&app, a));
        assert!((scale(&app, b) - 1.0).abs() < 0.01, "{}", scale(&app, b));
        assert_eq!(app.world().resource::<Pointed>().0, Some(0));
    }
}
