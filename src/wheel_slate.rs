//! A choice shown as wheels (`wheels.rs`: the way round the seats play, or which of them is first) made on
//! a slate of stone in the air, for a player in a headset: a button of stone for each, its wheel lying in it.
//!
//! - **Where**: over the row of the action buttons, in the place of the slate that says what one of those
//!   does (`slab_tooltip.rs`), which keeps away meanwhile. It is the same slab, a little larger. While it is
//!   there nothing is spread over the window (`wheels::OnSlate`), and the panel does not offer the choice.
//! - **What**: over the wheels what the turn asks; under each what the game calls it; and at the foot what
//!   the one pointed at does ([`lay`] says where all of it goes).
//! - **A button** is a round boss (`models/wheel_button.glb`, its shape Sculta's) with a dish in it, where
//!   the board lays the wheel's own pieces ([`Dish`], `board::fill_dishes`), its band in the paint of the
//!   seat being played, or of the seat it chooses. It moves, is lit and is felt as an action button is
//!   (`slab_buttons.rs`): up out of the stone as the slate comes, a little further under a beam, down as it
//!   is pressed. A press is the click on a wheel that `wheels.rs` hears (`spread::Picked`).
//!
//! `--vr-ui` has it in the window too, for the mouse. [`lay`] has no Bevy systems in it.

use std::collections::HashSet;

use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;

use crate::action_panel::Pictures;
use crate::fonts::UiFonts;
use crate::highlight::{Lit, Outline};
use crate::panel_art::{BONE, GOLD, made_light_color};
use crate::ray_pointer::{Panel, Pulse};
use crate::slab_buttons::{self, AFTER, DOWN, FELT, FELT_PRESSED, Motion, UNDER, Under, moved};
use crate::slab_tooltip::{CHARACTER, LINE, Writing, fit_between, hovers_so, page};
use crate::sounds::Cue;
use crate::spread::{self, Picked, Spread};
use crate::stone_slate::{self, Coming, Eyes, Made, Making, Places, Shape, stood};
use crate::vr_panels::InHeadset;
use crate::wheels::{OnSlate, Shown, WHO, Wheel};

/// The button, its parts `body` and `trim`.
pub const BUTTON: &str = "models/wheel_button.glb";

/// The model's sizes, in metres (`assets-src/sculta/wheel_button.sculta`): how far out it goes, how high
/// its boss stands, and its dish: how far out a wheel may go in it, and how high its floor is.
const OUT: f32 = 0.028;
const TOP: f32 = 0.0064;
const DISH: f32 = 0.0203;
const FLOOR: f32 = 0.0026;

/// The slate: a face 290 by 178 mm.
const SHAPE: Shape = Shape {
    pixels: UVec2::new(880, 540),
    metres: 0.00033,
    scale: 1.5,
    grain: 2.1,
};

/// How its face is laid out, in its own pixels: the room at its sides, how tall what is asked is at its top
/// and what the wheel pointed at does at its foot, and how tall the name under a wheel is.
const PAD: f32 = 22.0;
const HEAD: f32 = 76.0;
const FOOT: f32 = 82.0;
const NAME: f32 = 40.0;
/// How large those are written at the most and at the least.
const ASKED: (f32, f32) = (24.0, 40.0);
const NAMED: (f32, f32) = (15.0, 32.0);
const TOLD: (f32, f32) = (18.0, 29.0);
/// How much of its share of the face a button takes, and how large it is drawn at the most.
const FILLS: f32 = 0.92;
const LARGEST: f32 = 1.9;

pub struct WheelSlatePlugin;

impl Plugin for WheelSlatePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<stone_slate::StoneSlatePlugin>() {
            app.add_plugins(stone_slate::StoneSlatePlugin);
        }
        add_systems(app);
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<OnSlate>()
        .init_resource::<Shown>()
        .init_resource::<slab_buttons::Preview>()
        .init_resource::<InHeadset>()
        .init_resource::<Pictures>()
        .init_resource::<Told>()
        .init_resource::<PointedAt>()
        .add_message::<Picked>()
        .add_message::<Pulse>()
        .add_message::<Cue>()
        .add_systems(Startup, make)
        .add_systems(
            Update,
            (
                choose.before(spread::Waited),
                (listen, spawn_buttons, point, write, hover, step)
                    .chain()
                    .after(spread::Waited)
                    .after(slab_buttons::Lies),
            ),
        );
}

/// Where the wheels lie on a slate's face, about its middle, in metres; how much larger than its model each
/// button is; and how wide the room of one is, in the face's pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    pub at: Vec<Vec2>,
    pub scale: f32,
    pub wide: f32,
}

/// How `count` wheels lie on the face: in a row, or in two where that many are spread so over the window
/// (`spread::rows`), the shorter one in the middle under the other, each with room for its name under it.
pub fn lay(count: usize) -> Laid {
    let count = count.clamp(1, spread::MOST);
    let rows = spread::rows(count, false);
    let columns = count.div_ceil(rows);
    let face = SHAPE.pixels.as_vec2();
    let wide = (face.x - 2.0 * PAD) / columns as f32;
    let tall = (face.y - HEAD - FOOT) / rows as f32;
    let across = (wide * FILLS).min(tall * 0.97 - NAME) * SHAPE.metres;
    let scale = (across / (2.0 * OUT)).min(LARGEST);
    let at = (0..count)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            let in_row = columns.min(count - row * columns);
            let x = (column as f32 - (in_row as f32 - 1.0) / 2.0) * wide;
            // Down the face from its top; the name takes the foot of each one's room.
            let y = HEAD + (row as f32 + 0.5) * tall - NAME / 2.0;
            Vec2::new(x, face.y / 2.0 - y) * SHAPE.metres
        })
        .collect();
    Laid { at, scale, wide }
}

/// A dish the board lays a wheel in: the wheel, how far out it may go, and where on its button the dish's
/// floor is.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Dish {
    pub wheel: Wheel,
    pub radius: f32,
    pub at: Vec3,
}

/// What the slate shows now, or showed last: what is asked, and the wheels.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    spread: Spread,
    wheels: Vec<Wheel>,
}

/// The same, and how far the slate has come.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Told {
    asked: Option<Asked>,
    coming: Coming,
}

/// Which wheel is pointed at.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct PointedAt(Option<usize>);

/// A button on the slate: which wheel's, and which pointers are on it.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct WheelButton {
    item: usize,
    over: HashSet<PointerId>,
}

/// The slate, the node its words are in, and what its buttons are made of.
#[derive(Resource, Debug, Clone)]
struct TheSlate {
    made: Made,
    page: Entity,
    body: Handle<Mesh>,
    trim: Handle<Mesh>,
    hit: Handle<Mesh>,
    stone: Handle<StandardMaterial>,
}

fn make(mut commands: Commands, mut making: Making) {
    let made = stone_slate::make(&mut commands, &mut making, "Slate of the wheels", SHAPE);
    // Its face is only read; its stone keeps a beam from what is behind it.
    commands
        .entity(made.hung.quad)
        .remove::<Panel>()
        .insert(Pickable::IGNORE);
    commands.entity(made.stone).insert(Pickable::default());
    let page = page(
        &mut commands,
        made,
        "What is asked of the wheels",
        (0.0, 0.0),
    );
    // As an action button's, what a beam meets goes on into the stone, so that one that comes up does not
    // leave it.
    let deep = 0.012;
    let hit = Cylinder::new(OUT, TOP + deep)
        .mesh()
        .build()
        .translated_by(Vec3::Y * (TOP - deep) / 2.0);
    commands.insert_resource(TheSlate {
        made,
        page,
        body: making.part(BUTTON, "body"),
        trim: making.part(BUTTON, "trim"),
        hit: making.mesh(hit),
        stone: making.material(stone_slate::dark(Color::srgb(0.2, 0.205, 0.25))),
    });
}

/// The wheels are on the slate in a headset, and in the window where what a headset has is looked at there.
fn choose(
    preview: Res<slab_buttons::Preview>,
    headset: Res<InHeadset>,
    mut slate: ResMut<OnSlate>,
) {
    let on = preview.0 || headset.0;
    if slate.on != on {
        slate.on = on;
    }
}

/// What there is to show; the last while the slate is still seen.
fn listen(slate: Res<OnSlate>, shown: Res<Shown>, time: Res<Time>, mut told: ResMut<Told>) {
    let asked = slate.asked.as_ref().map(|spread| Asked {
        spread: spread.clone(),
        wheels: shown.0.clone(),
    });
    let coming = told.coming.step(asked.is_some(), time.delta_secs());
    let asked = match asked {
        None if coming.drawn() => told.asked.clone(),
        asked => asked,
    };
    let next = Told { asked, coming };
    if *told != next {
        *told = next;
    }
}

/// Puts a button on the slate for each wheel, anew when they are others.
fn spawn_buttons(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    told: Res<Told>,
    mut laid: Local<Option<Asked>>,
    old: Query<Entity, With<WheelButton>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(slate) = slate.filter(|_| *laid != told.asked) else {
        return;
    };
    for button in &old {
        commands.entity(button).despawn();
    }
    laid.clone_from(&told.asked);
    let Some(asked) = &told.asked else {
        return;
    };
    let Laid { at, scale, .. } = lay(asked.wheels.len());
    for (i, ((wheel, item), at)) in (asked.wheels.iter())
        .zip(&asked.spread.items)
        .zip(at)
        .enumerate()
    {
        let button = commands
            .spawn((
                Name::new(format!("Wheel button {}", wheel.label)),
                WheelButton {
                    item: i,
                    over: HashSet::new(),
                },
                Motion {
                    height: UNDER,
                    waits: i as f32 * AFTER,
                    down: 0.0,
                },
                Transform::from_translation(at.extend(SHAPE.front() + UNDER * scale))
                    .with_rotation(stood())
                    .with_scale(Vec3::splat(scale)),
                Visibility::default(),
                Mesh3d(slate.body.clone()),
                MeshMaterial3d(slate.stone.clone()),
                SimplifiedMesh(slate.hit.clone()),
                Outline::area(round(OUT), TOP),
                Pickable::default(),
                ChildOf(slate.made.node),
            ))
            .observe(on_over)
            .observe(on_out)
            .observe(on_click)
            .id();
        let paint = item.paint.unwrap_or(asked.spread.paint);
        commands.spawn((
            Name::new("Its band"),
            Mesh3d(slate.trim.clone()),
            MeshMaterial3d(materials.add(slab_buttons::metal(paint))),
            Transform::default(),
            Pickable::IGNORE,
            ChildOf(button),
        ));
        let floor = Vec3::Y * FLOOR;
        commands.spawn((
            Name::new("Its dish"),
            Dish {
                wheel: wheel.clone(),
                radius: DISH,
                at: floor,
            },
            Transform::from_translation(floor),
            Visibility::default(),
            ChildOf(button),
        ));
    }
}

/// A round outline, as a light traces it.
fn round(radius: f32) -> Vec<Vec2> {
    let sides = 48;
    (0..sides)
        .map(|i| Vec2::from_angle(-(i as f32) * std::f32::consts::TAU / sides as f32) * radius)
        .collect()
}

/// Which wheel is pointed at, and lights it.
fn point(
    mut commands: Commands,
    buttons: Query<(Entity, &WheelButton, Has<Lit>)>,
    mut pointed: ResMut<PointedAt>,
) {
    let mut now = None;
    for (entity, button, lit) in &buttons {
        let on = !button.over.is_empty();
        if on {
            now = Some(button.item);
        }
        if on && !lit {
            commands.entity(entity).insert(Lit);
        } else if lit && !on {
            commands.entity(entity).remove::<Lit>();
        }
    }
    pointed.set_if_neq(PointedAt(now));
}

/// Writes what is asked, the wheels' names, and what the one pointed at does, as any of that changes.
fn write(
    slate: Option<Res<TheSlate>>,
    told: Res<Told>,
    pointed: Res<PointedAt>,
    mut written: Local<Option<(Asked, PointedAt)>>,
    fonts: Option<Res<UiFonts>>,
    mut writing: Writing,
) {
    let (Some(slate), Some(asked), Some(_)) = (slate, told.asked.as_ref(), fonts) else {
        return;
    };
    if (written.as_ref()).is_some_and(|(was, at)| was == asked && at == &*pointed) {
        return;
    }
    *written = Some((asked.clone(), *pointed));
    let spread = &asked.spread;
    writing.draw(slate.made, slate.page, spread.paint, |page, fonts, _| {
        page.despawn_related::<Children>().with_children(|page| {
            write_face(page, fonts, spread, pointed.0);
        });
    });
}

fn write_face(
    page: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    asked: &Spread,
    pointed: Option<usize>,
) {
    let face = SHAPE.pixels.as_vec2();
    let wide = face.x - 2.0 * PAD;
    let mut line = |words: &str, at: Rect, (font, ink): (TextFont, Color)| {
        page.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(at.min.x),
                top: px(at.min.y),
                width: px(at.width()),
                height: px(at.height()),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            children![(
                Text::new(words),
                font,
                TextColor(ink),
                TextLayout::justify(Justify::Center),
            )],
        ));
    };
    let band = |top: f32, tall: f32| Rect::new(PAD, top, PAD + wide, top + tall);
    let head = Vec2::new(wide, HEAD - 14.0);
    let size = fit_between(&[&asked.title], head, ASKED.0, ASKED.1);
    line(&asked.title, band(10.0, head.y), (fonts.serif(size), GOLD));
    let laid = lay(asked.items.len());
    // One size for all the names: the longest one's.
    let longest = (asked.items.iter())
        .map(|i| i.label.chars().count())
        .max()
        .unwrap_or(1);
    let size = (laid.wide * 0.97 / (longest.max(1) as f32 * CHARACTER)).clamp(NAMED.0, NAMED.1);
    for (i, (item, at)) in asked.items.iter().zip(&laid.at).enumerate() {
        let middle = Vec2::new(face.x / 2.0, face.y / 2.0) + Vec2::new(at.x, -at.y) / SHAPE.metres;
        let foot = middle.y + laid.scale * OUT / SHAPE.metres;
        let at = Rect::new(
            middle.x - laid.wide / 2.0,
            foot + 2.0,
            middle.x + laid.wide / 2.0,
            foot + 2.0 + size * LINE,
        );
        let ink = match item.paint {
            _ if pointed == Some(i) => GOLD,
            Some(paint) => made_light_color(paint),
            None => BONE,
        };
        line(&item.label, at, (fonts.semibold(size), ink));
    }
    if let Some(item) = pointed.and_then(|i| asked.items.get(i)) {
        let foot = Vec2::new(wide, FOOT - 14.0);
        let size = fit_between(&[&item.hint], foot, TOLD.0, TOLD.1);
        let at = band(face.y - FOOT, foot.y);
        line(&item.hint, at, (fonts.regular(size), BONE));
    }
}

/// Puts the slate over the action buttons, facing the eyes, and shows it or hides it.
fn hover(
    slate: Option<Res<TheSlate>>,
    under: Under,
    eyes: Eyes,
    told: Res<Told>,
    time: Res<Time>,
    mut places: Places,
) {
    let Some(slate) = slate else {
        return;
    };
    let wanted = (under.row_or_margin().zip(eyes.at()))
        .map(|(row, eyes)| hovers_so(SHAPE, row, eyes.translation));
    places.put(slate.made, wanted, told.coming, time.delta_secs());
}

/// Moves each button towards where it is to stand, once the slate it comes out of is there.
fn step(
    time: Res<Time>,
    told: Res<Told>,
    mut buttons: Query<(&WheelButton, &mut Motion, &mut Transform)>,
) {
    if told.coming.size() < 0.5 {
        return;
    }
    for (button, mut motion, mut at) in &mut buttons {
        let next = moved(*motion, true, !button.over.is_empty(), time.delta_secs());
        if *motion != next {
            *motion = next;
            at.translation.z = SHAPE.front() + next.height * at.scale.y;
        }
    }
}

fn on_over(
    over: On<PointerOver>,
    mut buttons: Query<&mut WheelButton>,
    mut pulses: MessageWriter<Pulse>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(mut button) = buttons.get_mut(over.entity) else {
        return;
    };
    let pointer = over.pointer.id;
    if button.over.insert(pointer) {
        let (strength, seconds) = FELT;
        pulses.write(Pulse {
            pointer,
            strength,
            seconds,
        });
        cues.write(Cue::Point);
    }
}

fn on_out(out: On<PointerOut>, mut buttons: Query<&mut WheelButton>) {
    if let Ok(mut button) = buttons.get_mut(out.entity) {
        button.over.remove(&out.pointer.id);
    }
}

fn on_click(
    mut click: On<PointerClick>,
    mut buttons: Query<(&WheelButton, &mut Motion)>,
    slate: Res<OnSlate>,
    mut picked: MessageWriter<Picked>,
    mut pulses: MessageWriter<Pulse>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let Ok((button, mut motion)) = buttons.get_mut(click.entity) else {
        return;
    };
    click.propagate(false);
    // One on a slate that is going has been answered.
    if slate.asked.is_none() {
        return;
    }
    motion.down = DOWN;
    let (strength, seconds) = FELT_PRESSED;
    pulses.write(Pulse {
        pointer: click.pointer.id,
        strength,
        seconds,
    });
    picked.write(Picked {
        who: WHO,
        item: button.item,
        at: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Way;
    use crate::hand::BoardEdge;
    use crate::net::api::Gesture;
    use crate::spread::Item;
    use crate::vr_hud::HudHead;
    use crate::wheels::Seated;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::Pointer;
    use bevy::picking::pointer::Location;
    use std::time::Duration;

    #[test]
    fn the_buttons_lie_on_the_face_clear_of_each_other_and_of_the_words() {
        let face = SHAPE.pixels.as_vec2() * SHAPE.metres;
        for count in 1..=spread::MOST {
            let Laid { at, scale, wide } = lay(count);
            assert_eq!(at.len(), count);
            let out = OUT * scale;
            // Large enough to be pointed at from a seat: 30 mm across and more.
            assert!(out > 0.015, "{count}: {out}");
            assert!(2.0 * out <= wide * SHAPE.metres);
            let name = NAME * SHAPE.metres;
            for (i, a) in at.iter().enumerate() {
                assert!(a.x.abs() + out < face.x / 2.0, "{count}");
                assert!(a.y + out < face.y / 2.0 - (HEAD - 10.0) * SHAPE.metres);
                assert!(a.y - out - name > FOOT * SHAPE.metres - face.y / 2.0);
                for b in &at[..i] {
                    let apart = (*a - *b).abs();
                    let beside = apart.x > 2.0 * out;
                    assert!(beside || apart.y > 2.0 * out + name * 0.9, "{count}");
                }
            }
            // About the face's middle.
            assert!(at.iter().map(|a| a.x).sum::<f32>().abs() < 1e-5);
        }
        // The first is at the left, and at the top where there are two rows.
        let seven = lay(7).at;
        assert!(seven[0].x < seven[3].x && seven[0].y > seven[4].y);
    }

    fn wheel(value: &str) -> Wheel {
        Wheel {
            choice: Gesture {
                kind: "action".into(),
                value: value.into(),
            },
            label: value.into(),
            hint: format!("Play goes {value}."),
            base: "dial".into(),
            way: Way::Clockwise,
            seats: vec![Seated {
                seat: 1,
                color: "green".into(),
                piece: None,
            }],
            emblem: false,
        }
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(20),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(UiFonts::for_test())
            .insert_resource(BoardEdge(vec![Vec2::new(0.5, 0.3), Vec2::new(-0.5, -0.3)]))
            .insert_resource(crate::board::BoardOutline(vec![
                Vec2::new(0.56, 0.36),
                Vec2::new(-0.56, -0.36),
            ]))
            .insert_resource(HudHead(Some(Transform::from_xyz(0.0, 0.45, 0.76))));
        add_systems(&mut app);
        app
    }

    /// As `wheels.rs` says it: these are to be chosen among, or nothing is.
    fn ask(app: &mut App, wheels: &[&str]) {
        let shown: Vec<Wheel> = wheels.iter().map(|w| wheel(w)).collect();
        let asked = (!shown.is_empty()).then(|| Spread {
            who: WHO,
            title: "Which way?".into(),
            items: shown
                .iter()
                .map(|w| Item {
                    label: w.label.clone(),
                    hint: w.hint.clone(),
                    ..default()
                })
                .collect(),
            paint: Color::srgb(0.1, 0.6, 0.2),
            leave: None,
            any_click_ends: false,
            tray: false,
        });
        app.world_mut().resource_mut::<Shown>().0 = shown;
        app.world_mut().resource_mut::<OnSlate>().asked = asked;
    }

    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
        }
    }

    fn buttons(app: &mut App) -> Vec<(Entity, Transform)> {
        let mut all: Vec<_> = app
            .world_mut()
            .query::<(Entity, &WheelButton, &Transform)>()
            .iter(app.world())
            .map(|(e, b, at)| (b.item, e, *at))
            .collect();
        all.sort_by_key(|b| b.0);
        all.into_iter().map(|(_, e, at)| (e, at)).collect()
    }

    fn said(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|t| t.0.clone()).collect()
    }

    fn hand() -> Pointer {
        let target = NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        };
        let position = Vec2::ZERO;
        Pointer::new(PointerId::Mouse, Location { target, position })
    }

    fn seen(app: &App) -> bool {
        let node = app.world().resource::<TheSlate>().made.node;
        *app.world().get::<Visibility>(node).unwrap() == Visibility::Visible
    }

    #[test]
    fn the_wheels_are_on_a_slate_only_in_a_headset() {
        let mut app = app();
        app.update();
        assert!(!app.world().resource::<OnSlate>().on);
        app.world_mut().resource_mut::<InHeadset>().0 = true;
        app.update();
        assert!(app.world().resource::<OnSlate>().on);
        app.world_mut().resource_mut::<InHeadset>().0 = false;
        app.insert_resource(slab_buttons::Preview(true));
        app.update();
        assert!(app.world().resource::<OnSlate>().on, "or to look at it");
    }

    #[test]
    fn a_choice_is_a_button_for_each_wheel_on_a_slate_over_the_action_buttons() {
        let mut app = app();
        app.world_mut().resource_mut::<InHeadset>().0 = true;
        run(&mut app, 3);
        assert!(!seen(&app) && buttons(&mut app).is_empty());
        ask(&mut app, &["left", "right"]);
        run(&mut app, 40);
        assert!(seen(&app));
        let two = buttons(&mut app);
        assert_eq!(two.len(), 2);
        assert!(two[0].1.translation.x < two[1].1.translation.x);
        // Out of the stone, but for what keeps them in it; face to face with the player.
        let slate = app.world().resource::<TheSlate>().made.node;
        let at = *app.world().get::<Transform>(slate).unwrap();
        for (_, button) in &two {
            let foot = button.translation.z - SHAPE.front();
            assert!(foot <= 0.0 && foot > -0.004, "{foot}");
            assert!((button.rotation * Vec3::Y - Vec3::Z).length() < 1e-5);
        }
        // Over the slab's margin on the player's side, and leaning back to them.
        assert!(at.translation.y > 0.08 && at.translation.z < 0.33);
        assert!((at.rotation * Vec3::Z).z > 0.3);
        // As large to the player on a larger table, and there nearer its edge.
        app.insert_resource(crate::table_size::TableSize::for_test(2.0));
        run(&mut app, 60);
        let near = *app.world().get::<Transform>(slate).unwrap();
        assert_eq!((at.scale, near.scale), (Vec3::ONE, Vec3::splat(0.5)));
        assert!(near.translation.y < at.translation.y && near.translation.z > at.translation.z);
        // A dish in each for its wheel.
        let mut dishes = app.world_mut().query::<(&Dish, &ChildOf)>();
        let of: Vec<_> = dishes
            .iter(app.world())
            .map(|(d, of)| (d.wheel.label.clone(), of.parent()))
            .collect();
        assert!(
            of.contains(&("left".into(), two[0].0)) && of.contains(&("right".into(), two[1].0))
        );
        assert_eq!(said(&mut app), ["Which way?", "left", "right"]);
        // Answered: it goes, and the buttons with it.
        ask(&mut app, &[]);
        run(&mut app, 1);
        assert_eq!(buttons(&mut app).len(), 2, "while it is still seen");
        run(&mut app, 40);
        assert!(!seen(&app) && buttons(&mut app).is_empty());
    }

    #[test]
    fn a_button_pointed_at_comes_up_and_says_what_it_does_and_a_press_picks_its_wheel() {
        let mut app = app();
        app.world_mut().resource_mut::<InHeadset>().0 = true;
        ask(&mut app, &["left", "right"]);
        run(&mut app, 40);
        let [_, (right, rests)] = buttons(&mut app)[..] else {
            panic!("two buttons")
        };
        let hit = HitData::new(right, 0.0, None, None);
        app.world_mut().trigger(PointerOver {
            entity: right,
            pointer: hand(),
            hit: hit.clone(),
        });
        run(&mut app, 30);
        let up = buttons(&mut app)[1].1;
        assert!(up.translation.z > rests.translation.z + 0.001);
        assert!(app.world().get::<Lit>(right).is_some());
        assert!(said(&mut app).contains(&"Play goes right.".to_string()));
        let pulses = |app: &mut App| {
            let mut all = app.world_mut().resource_mut::<Messages<Pulse>>();
            all.drain().count()
        };
        assert!(pulses(&mut app) <= 1);

        let press = |app: &mut App| {
            app.world_mut().trigger(PointerClick {
                entity: right,
                pointer: hand(),
                button: PointerButton::Primary,
                hit: hit.clone(),
                duration: Duration::ZERO,
                count: 1,
            });
            let mut picked = app.world_mut().resource_mut::<Messages<Picked>>();
            let all: Vec<_> = picked.drain().map(|p| (p.who, p.item)).collect();
            all
        };
        assert_eq!(press(&mut app), [(WHO, 1)]);
        assert_eq!(pulses(&mut app), 1, "it is felt");
        run(&mut app, 3);
        assert!(buttons(&mut app)[1].1.translation.z < up.translation.z);
        // Once it is answered a press on what is still seen does nothing.
        ask(&mut app, &[]);
        app.update();
        assert!(press(&mut app).is_empty());
        // The pointer off it, it goes down again and is dark.
        app.world_mut().trigger(PointerOut {
            entity: right,
            pointer: hand(),
            hit,
        });
        app.update();
        assert!(app.world().get::<Lit>(right).is_none());
    }
}
