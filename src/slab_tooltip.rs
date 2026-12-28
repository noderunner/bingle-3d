//! What an action button on the board does (`slab_buttons.rs`), told on a slate of stone in the air over
//! the row while the button is pointed at (`stone_slate.rs`): what the action panel's card says in the
//! window (`action_panel.rs`, `words_card.rs`), in a place where a player in a headset looks anyway.
//!
//! - **Where** is the player's to choose ([`ActionTips`]: the headset's menu, and *Settings*). Over the middle of
//!   the row, whichever button is pointed at, so that it stays put as the beam goes along them: its foot over the
//!   row's far edge, so it covers no button and is in no beam's way, leaning back to face the player's eyes and
//!   following them softly ([`hovers`]). Or **across the board**, past its far edge, where it hides nothing of
//!   that ([`hovers_across`]): as much larger as it is further off. It makes way for a banner there. Or nowhere.
//! - **What**: the button's picture, its words, the order it brings, what it does and what it costs. One
//!   that cannot be pressed now is told of too, and of one a hand's grip takes a piece out of, that it does. The words are as large as the room allows ([`fit`]).
//! - Not while a choice is made on a slate in the same place (`wheel_slate.rs`), nor while the tokens of a pile
//!   are looked at there (`tokens_aloft.rs`).
//! - It comes and goes at once but softly, and stays a moment as the beam crosses from one button to the
//!   next ([`Showing`]). It is never picked.
//!
//! [`hovers`], [`hovers_across`], [`fit`], [`ActionTips`], [`Said::of`] and [`Showing`] have no Bevy systems in
//! them.

use bevy::prelude::*;

use crate::action_panel::{Now, Pictures, Slot};
use crate::appearance::Face;
use crate::banners::BannerShowing;
use crate::board::BoardOutline;
use crate::fonts::UiFonts;
use crate::grasp::Brings;
use crate::panel_art::{BONE, GOLD, made_light_color};
use crate::ray_pointer::Panel;
use crate::slab_buttons::{Ground, Pointed, SlabButton, Under};
use crate::stone_slate::{
    self, Coming, Eyes, Made, Making, Places, Shape, Trim, on_foot, stands_so,
};
use crate::tallies::Aloft;
use crate::wheels::OnSlate;

/// The slate: a face 264 by 132 mm, its words about 8 mm large, so that they are read at arm's length in
/// a headset.
const SHAPE: Shape = Shape {
    pixels: UVec2::new(800, 400),
    metres: 0.00033,
    scale: 1.5,
    grain: 2.1,
};

/// How far over the slab its foot is, and how far behind the row's far edge, in metres.
const OVER: f32 = 0.05;
const BEHIND: f32 = 0.012;

/// How much larger it is across the board, where the player sits a metre and more from it.
pub const ACROSS: f32 = 2.5;

/// How long it stays after the beam has left a button, in seconds.
const LINGERS: f32 = 0.22;

/// How a slate's face is set, in its own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// How large the face is, and the room round what is on it.
    pub face: UVec2,
    pub pad: f32,
    /// The picture's side, and the room between it and the words.
    pub picture: f32,
    pub between: f32,
    /// How large the heading is, a mark under it, and the words at the most and at the least.
    pub head: f32,
    pub mark: f32,
    pub largest: f32,
    pub smallest: f32,
}

const SETTING: Setting = Setting {
    face: SHAPE.pixels,
    pad: 20.0,
    picture: 140.0,
    between: 20.0,
    head: 44.0,
    mark: 44.0,
    largest: 32.0,
    smallest: 19.0,
};
/// A line's height, and a character's width, against the size of the words.
pub const LINE: f32 = 1.25;

/// What is told of a button that brings a piece (`grasp::Brings`).
const TO_THE_HAND: &str = "Grip it to take one in your hand.";
pub const CHARACTER: f32 = 0.5;
const QUIET: Color = Color::srgb(0.66, 0.64, 0.6);

/// Where what a button does is told.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ActionTips {
    /// Over the buttons.
    #[default]
    Near,
    /// Past the board's far edge.
    Across,
    /// Nowhere.
    Off,
}

impl ActionTips {
    pub const ALL: [ActionTips; 3] = [ActionTips::Near, ActionTips::Across, ActionTips::Off];

    /// How `config.toml` has it (`vr_action_tips`).
    pub fn word(self) -> &'static str {
        match self {
            ActionTips::Near => "near",
            ActionTips::Across => "across",
            ActionTips::Off => "off",
        }
    }

    /// What `config.toml` names, or the default for none or a word it does not know.
    pub fn from_word(word: Option<&str>) -> Self {
        (Self::ALL.into_iter())
            .find(|t| Some(t.word()) == word)
            .unwrap_or_default()
    }

    /// What the menus call it.
    pub fn label(self) -> &'static str {
        match self {
            ActionTips::Near => "Near me",
            ActionTips::Across => "Across the board",
            ActionTips::Off => "Off",
        }
    }

    /// The next one, as *Settings* goes round them.
    pub fn next(self) -> Self {
        match self {
            ActionTips::Near => ActionTips::Across,
            ActionTips::Across => ActionTips::Off,
            ActionTips::Off => ActionTips::Near,
        }
    }
}

pub struct SlabTooltipPlugin;

impl Plugin for SlabTooltipPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<stone_slate::StoneSlatePlugin>() {
            app.add_plugins(stone_slate::StoneSlatePlugin);
        }
        add_systems(app);
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<Pointed>()
        .init_resource::<Now>()
        .init_resource::<Pictures>()
        .init_resource::<Told>()
        .init_resource::<Showing>()
        .init_resource::<ActionTips>()
        .init_resource::<BoardOutline>()
        .init_resource::<BannerShowing>()
        .add_systems(Startup, make)
        .add_systems(
            Update,
            (listen, write, hover)
                .chain()
                .after(crate::slab_buttons::Lies),
        );
}

/// What the slate says of a button.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub picture: Option<String>,
    pub label: String,
    pub hint: String,
    pub note: String,
    /// The seats in the order it brings: a picture's file, or a dot of a paint.
    pub order: Vec<(Option<String>, Color)>,
    /// The paint of whoever plays.
    pub paint: Color,
    pub face: Face,
}

impl Said {
    pub fn of(slot: &Slot, paint: Color, face: Face) -> Self {
        Said {
            picture: slot.picture.clone(),
            label: slot.label.clone(),
            hint: slot.hint.clone(),
            note: slot.note.clone(),
            order: slot
                .order
                .iter()
                .map(|e| (e.picture.clone(), e.paint))
                .collect(),
            paint,
            face,
        }
    }
}

/// What the slate says now, or said last.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Told(Option<Said>);

/// How far the slate has come, and how much longer it stays with nothing pointed at.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Showing {
    coming: Coming,
    stays: f32,
}

impl Showing {
    /// It `passed` seconds on, with a button pointed at or not.
    fn step(self, pointed: bool, passed: f32) -> Self {
        let stays = if pointed {
            LINGERS
        } else {
            (self.stays - passed).max(0.0)
        };
        Showing {
            coming: self.coming.step(stays > 0.0, passed),
            stays,
        }
    }
}

/// Where the slate hovers over a row, for `eyes`: its foot over the row's far edge, leaning back until its
/// face is towards them; and how large it is drawn, which to the player is as large as ever, whatever the size
/// of the table.
pub fn hovers(row: Ground, eyes: Vec3) -> Transform {
    hovers_so(SHAPE, row, eyes)
}

/// The same for a slate of another shape.
pub fn hovers_so(shape: Shape, row: Ground, eyes: Vec3) -> Transform {
    on_foot(foot_over(row), shape, eyes, 1.0 / row.size)
}

/// Where the foot of what hovers over a row is.
pub fn foot_over(row: Ground) -> Vec3 {
    let Ground { middle, deep, size } = row;
    middle + Vec3::new(0.0, OVER / size, -deep / 2.0 - BEHIND / size)
}

/// Where the slate is across a board of this outline (x, z), for `eyes`; nowhere with no board.
pub fn hovers_across(outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    stands_so(SHAPE, ACROSS, outline, eyes)
}

/// How large words are written that are to fit in `room`: as large as they may, never too small to read.
pub fn fit(paragraphs: &[&str], room: Vec2, setting: &Setting) -> f32 {
    fit_between(paragraphs, room, setting.smallest, setting.largest)
}

/// The same, no smaller and no larger than this.
pub fn fit_between(paragraphs: &[&str], room: Vec2, smallest: f32, largest: f32) -> f32 {
    let tall = |size: f32| -> f32 {
        let across = (room.x / (size * CHARACTER)).max(1.0);
        paragraphs
            .iter()
            .flat_map(|p| p.lines())
            // A word that does not fit goes on the next line: a line is not quite filled.
            .map(|l| (l.chars().count() as f32 / (across * 0.94)).ceil().max(1.0))
            .sum::<f32>()
            * size
            * LINE
            // The room between two of them.
            + (paragraphs.len().max(1) - 1) as f32 * size * 0.4
    };
    let mut size = largest;
    while size > smallest && tall(size) > room.y {
        size -= 1.0;
    }
    size
}

/// The slate, and the node its words are in.
#[derive(Resource, Debug, Clone, Copy)]
struct TheSlate {
    made: Made,
    page: Entity,
}

fn make(mut commands: Commands, mut making: Making) {
    let made = stone_slate::make(&mut commands, &mut making, "Slate over the buttons", SHAPE);
    // Read, never pointed at: a beam goes on through it.
    commands
        .entity(made.hung.quad)
        .remove::<Panel>()
        .insert(Pickable::IGNORE);
    let page = page(
        &mut commands,
        made,
        "What a button does",
        (SETTING.pad, SETTING.between),
    );
    commands.insert_resource(TheSlate { made, page });
}

/// The node a slate's words are in ([`Writing::draw`]), `pad` in from its edges, its parts `between` apart.
pub fn page(commands: &mut Commands, made: Made, name: &str, (pad, between): (f32, f32)) -> Entity {
    commands
        .spawn((
            Name::new(name.to_string()),
            UiTargetCamera(made.hung.camera),
            Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(pad)),
                column_gap: px(between),
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id()
}

/// What the button pointed at says; the last one's while the slate is still seen.
fn listen(
    pointed: Res<Pointed>,
    buttons: Query<(&SlabButton, Has<Brings>)>,
    (now, wheels, aloft): (Res<Now>, Option<Res<OnSlate>>, Option<Res<Aloft>>),
    (tips, banner): (Res<ActionTips>, Res<BannerShowing>),
    time: Res<Time>,
    mut told: ResMut<Told>,
    mut showing: ResMut<Showing>,
) {
    let brought = aloft.is_some_and(|a| a.asked.is_some());
    let place = match *tips {
        ActionTips::Near => !wheels.is_some_and(|w| w.asked.is_some()),
        // A banner hangs over the far side.
        ActionTips::Across => !banner.0,
        ActionTips::Off => false,
    };
    let free = place && !brought;
    let said = pointed
        .0
        .filter(|_| free)
        .and_then(|e| buttons.get(e).ok())
        .zip(now.0.as_ref())
        .map(|((button, brings), now)| {
            let face = now.bar.as_ref().map(|b| b.face).unwrap_or_default();
            let mut said = Said::of(&button.slot, now.paint, face);
            if brings {
                let after = if said.note.is_empty() { "" } else { "\n" };
                said.note = format!("{}{after}{TO_THE_HAND}", said.note);
            }
            said
        });
    let next = showing.step(said.is_some(), time.delta_secs());
    if *showing != next {
        *showing = next;
    }
    if said.is_some() && told.0 != said {
        told.0 = said;
    }
}

/// Writes it on the slate's face, again only as it changes.
fn write(slate: Option<Res<TheSlate>>, told: Res<Told>, mut writing: Writing) {
    if !told.is_changed() {
        return;
    }
    if let (Some(slate), Some(said)) = (slate, told.0.as_ref()) {
        writing.write(slate.made, slate.page, said, &SETTING);
    }
}

/// What gives a picture of the game's look by its file.
pub type Load<'a> = dyn FnMut(&str) -> Handle<Image> + 'a;

/// What a slate's face is written with.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Writing<'w, 's> {
    commands: Commands<'w, 's>,
    fonts: Option<Res<'w, UiFonts>>,
    server: Option<Res<'w, AssetServer>>,
    pictures: ResMut<'w, Pictures>,
    trims: Query<'w, 's, &'static mut Trim>,
}

impl Writing<'_, '_> {
    /// Writes this on a slate's face, in the place of what was there.
    pub fn write(&mut self, made: Made, page: Entity, said: &Said, setting: &Setting) {
        self.draw(made, page, said.paint, |page, fonts, picture| {
            write_page(page, (fonts, picture), said, setting);
        });
    }

    /// Has `draw` put something on a slate's face, with the interface's type and the look's pictures by file,
    /// its trim in `paint`.
    pub fn draw(
        &mut self,
        made: Made,
        page: Entity,
        paint: Color,
        draw: impl FnOnce(&mut EntityCommands, &UiFonts, &mut Load),
    ) {
        let Some(fonts) = self.fonts.as_ref() else {
            return;
        };
        if let Ok(mut trim) = self.trims.get_mut(made.trim) {
            trim.set_if_neq(Trim(paint));
        }
        let (pictures, server) = (&mut self.pictures, self.server.as_deref());
        let mut load = |file: &str| pictures.get(server, file);
        draw(&mut self.commands.entity(page), fonts, &mut load);
    }
}

fn write_page(
    page: &mut EntityCommands,
    (fonts, picture): (&UiFonts, &mut Load),
    said: &Said,
    setting: &Setting,
) {
    let lettering = |px: f32| match said.face {
        Face::Serif => fonts.serif(px),
        Face::Sans => fonts.semibold(px),
    };
    let mut wide = setting.face.x as f32 - 2.0 * setting.pad;
    if said.picture.is_some() {
        wide -= setting.picture + setting.between;
    }
    // The heading's own line, or two.
    let across = wide / (setting.head * CHARACTER);
    let lines = (said.label.chars().count() as f32 / across)
        .ceil()
        .clamp(1.0, 2.0);
    let mut tall = setting.face.y as f32 - 2.0 * setting.pad - lines * setting.head * LINE - 24.0;
    if !said.order.is_empty() {
        tall -= setting.mark + 10.0;
    }
    let paragraphs: Vec<&str> = [said.hint.as_str(), said.note.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    let size = fit(&paragraphs, Vec2::new(wide, tall), setting);
    page.despawn_related::<Children>().with_children(|page| {
        if let Some(file) = &said.picture {
            page.spawn((
                ImageNode::new(picture(file)),
                Node {
                    width: px(setting.picture),
                    height: px(setting.picture),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
        }
        page.spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            flex_basis: px(0),
            row_gap: px(size * 0.4),
            ..default()
        })
        .with_children(|words| {
            words.spawn((
                Text::new(said.label.clone()),
                lettering(setting.head),
                TextColor(GOLD),
            ));
            words.spawn((
                Node {
                    width: percent(100),
                    height: px(3),
                    margin: UiRect::vertical(px(2)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(made_light_color(said.paint).with_alpha(0.75)),
            ));
            if !said.order.is_empty() {
                words
                    .spawn(Node {
                        column_gap: px(8),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        for (file, paint) in &said.order {
                            let node = Node {
                                width: px(setting.mark),
                                height: px(setting.mark),
                                border_radius: BorderRadius::MAX,
                                ..default()
                            };
                            match file {
                                Some(file) => row.spawn((ImageNode::new(picture(file)), node)),
                                None => row.spawn((BackgroundColor(*paint), node)),
                            };
                        }
                    });
            }
            for (i, words_of) in paragraphs.iter().enumerate() {
                let quiet = i > 0 || said.hint.is_empty();
                words.spawn((
                    Text::new(words_of.to_string()),
                    fonts.regular(size),
                    TextColor(if quiet { QUIET } else { BONE }),
                ));
            }
        });
    });
}

/// Puts the slate over the row or across the board, facing the eyes, and shows it or hides it.
fn hover(
    slate: Option<Res<TheSlate>>,
    (tips, outline): (Res<ActionTips>, Res<BoardOutline>),
    row: Under,
    eyes: Eyes,
    showing: Res<Showing>,
    time: Res<Time>,
    mut places: Places,
) {
    let Some(slate) = slate else {
        return;
    };
    let eyes = eyes.at().map(|e| e.translation);
    let wanted = match *tips {
        ActionTips::Across => eyes.and_then(|eyes| hovers_across(&outline.0, eyes)),
        // One that is turned off goes from where it was.
        _ => row.row().zip(eyes).map(|(row, eyes)| hovers(row, eyes)),
    };
    places.put(slate.made, wanted, showing.coming, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_panel::{Emblem, Key, Press, Showing as Panel, Shown};
    use crate::slab_buttons::Row;
    use crate::vr_hud::HudHead;
    use crate::vr_panels::InHeadset;
    use std::time::Duration;

    #[test]
    fn it_hovers_over_the_row_behind_the_buttons_and_leans_back_to_the_eyes() {
        let middle = Vec3::new(0.05, 0.03, 0.33);
        for eyes in [
            Vec3::new(0.0, 0.45, 0.76),
            Vec3::new(0.3, 0.7, 0.6),
            Vec3::new(-0.2, 0.3, 0.9),
        ] {
            let row = Ground {
                middle,
                deep: 0.05,
                size: 1.0,
            };
            let at = hovers(row, eyes);
            let face = at.rotation * Vec3::Z;
            let to = (eyes - at.translation).normalize();
            assert!(face.dot(to) > 0.9995, "{eyes}");
            // Its foot stays over the row's far edge however it leans.
            let foot = at.translation - at.rotation * Vec3::Y * SHAPE.whole().y / 2.0;
            assert!((foot - Vec3::new(0.05, 0.03 + OVER, 0.33 - 0.025 - BEHIND)).length() < 1e-3);
            // Nothing of it is between the eyes and a button.
            assert!(at.translation.z < middle.z - 0.025);
            // On a larger table all of it is as it was to the player, who is measured by their room.
            let size = 1.8;
            let larger = Ground {
                middle: middle / size,
                deep: 0.05 / size,
                size,
            };
            let same = hovers(larger, eyes / size);
            assert!((same.translation * size - at.translation).length() < 1e-5);
            assert!((same.scale * size - at.scale).length() < 1e-5);
            assert!(same.rotation.angle_between(at.rotation) < 1e-3);
        }
    }

    #[test]
    fn across_the_board_it_is_past_the_far_edge_and_as_easily_read() {
        assert_eq!(hovers_across(&[], Vec3::Y), None);
        let board = [
            Vec2::new(-0.5, -0.3),
            Vec2::new(0.5, -0.3),
            Vec2::new(0.5, 0.3),
            Vec2::new(-0.5, 0.3),
        ];
        let eyes = Vec3::new(0.1, 0.45, 0.76);
        let at = hovers_across(&board, eyes).unwrap();
        let half = SHAPE.whole() / 2.0;
        for corner in [-half, half, half * Vec2::new(-1.0, 1.0)] {
            assert!(at.transform_point(corner.extend(0.0)).z < -0.3);
        }
        // To the eyes it is about as large as it is over the buttons.
        let row = Ground {
            middle: Vec3::new(0.0, 0.03, 0.33),
            deep: 0.05,
            size: 1.0,
        };
        let near = hovers(row, eyes);
        let seen = |at: Transform| at.scale.x / at.translation.distance(eyes);
        let share = seen(at) / seen(near);
        assert!((0.8..1.6).contains(&share), "{share}");
    }

    #[test]
    fn where_it_is_told_is_kept_as_a_word_and_gone_round_by_a_click() {
        for tips in ActionTips::ALL {
            assert_eq!(ActionTips::from_word(Some(tips.word())), tips);
            assert_ne!(tips.next(), tips);
            assert_eq!(tips.next().next().next(), tips);
        }
        for word in [None, Some("sideways")] {
            assert_eq!(ActionTips::from_word(word), ActionTips::Near);
        }
    }

    #[test]
    fn words_are_as_large_as_fit() {
        let room = Vec2::new(600.0, 260.0);
        assert_eq!(fit(&["A few words."], room, &SETTING), SETTING.largest);
        assert_eq!(fit(&[], room, &SETTING), SETTING.largest);
        let long = "word ".repeat(60);
        let some = fit(&[&long, "Cost: 1"], room, &SETTING);
        assert!(some < SETTING.largest && some > SETTING.smallest, "{some}");
        assert!(fit(&[&long, &long], room, &SETTING) < some);
        assert_eq!(
            fit(&[&"word ".repeat(2000)], room, &SETTING),
            SETTING.smallest
        );
    }

    #[test]
    fn it_stays_a_moment_between_two_buttons() {
        let mut now = Showing::default();
        let mut on = |pointed: bool, frames: usize| {
            for _ in 0..frames {
                now = now.step(pointed, 0.01);
            }
            now
        };
        assert_eq!(on(true, 30).coming.size(), 1.0);
        // Off a button for a moment, it does not move.
        assert_eq!(on(false, 10).coming.size(), 1.0);
        assert_eq!(on(false, 40), Showing::default());
    }

    fn slot(label: &str) -> Slot {
        Slot {
            key: Key::Icon(0),
            picture: None,
            portrait: false,
            label: label.into(),
            hint: "What it does.".into(),
            press: Press::Nothing,
            on: false,
            aims: Default::default(),
            piece: None,
            cost: None,
            note: "Cost: 2".into(),
            paint: None,
            pips: None,
            order: vec![Emblem {
                picture: None,
                paint: Color::WHITE,
            }],
        }
    }

    #[test]
    fn the_slate_says_what_the_button_pointed_at_does() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(20),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(UiFonts::for_test())
            .insert_resource(InHeadset(true))
            .insert_resource(HudHead(Some(Transform::from_xyz(0.0, 0.45, 0.76))));
        add_systems(&mut app);
        app.world_mut().resource_mut::<Now>().0 = Some(Panel {
            shown: Shown::default(),
            paint: Color::srgb(0.1, 0.6, 0.2),
            bar: None,
            marks: Default::default(),
            playing: true,
            seal: Default::default(),
            end: None,
        });
        let row = Row {
            long: 0.2,
            deep: 0.05,
        };
        let place = GlobalTransform::from_xyz(0.0, 0.03, 0.33);
        app.world_mut().spawn((row, place));
        app.update();
        let made = app.world().resource::<TheSlate>().made;
        let seen = |app: &App| *app.world().get::<Visibility>(made.node).unwrap();
        assert_eq!(seen(&app), Visibility::Hidden);
        assert!(
            app.world()
                .get::<crate::ray_pointer::Panel>(made.hung.quad)
                .is_none()
        );

        // One that cannot be pressed is told of too.
        let button = app
            .world_mut()
            .spawn(SlabButton::for_test(slot("Build")))
            .id();
        app.world_mut().resource_mut::<Pointed>().0 = Some(button);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(seen(&app), Visibility::Visible);
        assert!(
            app.world()
                .get::<Camera>(made.hung.camera)
                .unwrap()
                .is_active
        );
        let said = |app: &mut App| -> Vec<String> {
            let mut all: Vec<String> = app
                .world_mut()
                .query::<&Text>()
                .iter(app.world())
                .map(|t| t.0.clone())
                .collect();
            all.sort();
            all
        };
        assert_eq!(said(&mut app), ["Build", "Cost: 2", "What it does."]);
        let at = *app.world().get::<Transform>(made.node).unwrap();
        assert_eq!(at.scale, Vec3::ONE);
        assert!((at.rotation * Vec3::Z).z > 0.3 && at.translation.y > 0.08);
        // On a table made twice as large it is drawn half as large, which to the player is as large as ever.
        app.insert_resource(crate::table_size::TableSize::for_test(2.0));
        app.update();
        let at = *app.world().get::<Transform>(made.node).unwrap();
        assert_eq!(at.scale, Vec3::splat(0.5));
        // Nothing pointed at: it goes.
        let run = |app: &mut App| (0..40).for_each(|_| app.update());
        app.world_mut().resource_mut::<Pointed>().0 = None;
        run(&mut app);
        assert_eq!(seen(&app), Visibility::Hidden);

        // Across the board, once there is one, and not while a banner has the place.
        app.insert_resource(ActionTips::Across);
        app.world_mut().resource_mut::<Pointed>().0 = Some(button);
        run(&mut app);
        assert_eq!(seen(&app), Visibility::Visible);
        let far = vec![Vec2::new(-0.5, -0.3), Vec2::new(0.5, 0.3)];
        app.world_mut().resource_mut::<BoardOutline>().0 = far;
        run(&mut app);
        let at = *app.world().get::<Transform>(made.node).unwrap();
        assert!(at.translation.z < -0.3, "{at:?}");
        app.insert_resource(BannerShowing(true));
        run(&mut app);
        assert_eq!(seen(&app), Visibility::Hidden);
        app.insert_resource(BannerShowing(false));
        run(&mut app);
        assert_eq!(seen(&app), Visibility::Visible);
        // And turned off, nowhere.
        app.insert_resource(ActionTips::Off);
        run(&mut app);
        assert_eq!(seen(&app), Visibility::Hidden);
        assert!(
            !app.world()
                .get::<Camera>(made.hung.camera)
                .unwrap()
                .is_active
        );
    }
}
