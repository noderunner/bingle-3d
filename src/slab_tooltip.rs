//! What an action button on the board does (`slab_buttons.rs`), told on a slate of stone in the air over
//! the row while the button is pointed at (`stone_slate.rs`): what the action panel's card says in the
//! window (`action_panel.rs`, `words_card.rs`), in a place where a player in a headset looks anyway.
//!
//! - **Where**: over the middle of the row, whichever button is pointed at, so that it stays put as the
//!   beam goes along them: its foot over the row's far edge, so it covers no button and is in no beam's
//!   way, leaning back to face the player's eyes and following them softly ([`hovers`]).
//! - **What**: the button's picture, its words, the order it brings, what it does and what it costs. One
//!   that cannot be pressed now is told of too. The words are as large as the room allows ([`fit`]).
//! - It comes and goes at once but softly, and stays a moment as the beam crosses from one button to the
//!   next ([`Showing`]). It is never picked.
//!
//! [`hovers`], [`fit`], [`Said::of`] and [`Showing`] have no Bevy systems in them.

use bevy::prelude::*;

use crate::action_panel::{Now, Pictures, Slot};
use crate::appearance::Face;
use crate::fonts::UiFonts;
use crate::panel_art::{BONE, GOLD, made_light_color};
use crate::ray_pointer::Panel;
use crate::slab_buttons::{Pointed, Row, SlabButton};
use crate::stone_slate::{self, Eyes, Made, Making, Shape, Trim, facing};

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

/// How fast it turns after the eyes (a share of the way a second), how long it stays after the beam has
/// left a button, how long it takes to come or go, and how much smaller it is as it does.
const FOLLOWS: f32 = 7.0;
const LINGERS: f32 = 0.22;
const COMES: f32 = 0.14;
const SMALLER: f32 = 0.12;
/// How many frames its face is drawn before it is seen.
const DRAWN: u8 = 2;

/// Its face's sizes, in its own pixels.
const PAD: f32 = 20.0;
const PICTURE: f32 = 140.0;
const BETWEEN: f32 = 20.0;
const HEAD: f32 = 44.0;
const MARK: f32 = 44.0;
const LARGEST: f32 = 32.0;
const SMALLEST: f32 = 19.0;
/// A line's height, and a character's width, against the size of the words.
const LINE: f32 = 1.25;
const CHARACTER: f32 = 0.5;
const QUIET: Color = Color::srgb(0.66, 0.64, 0.6);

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

/// How far the slate has come, 0 to 1; how much longer it stays with nothing pointed at; and how many
/// frames of its face are still to be drawn before it is seen.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Showing {
    come: f32,
    stays: f32,
    draws: u8,
}

impl Showing {
    /// It `passed` seconds on, with a button pointed at or not.
    fn step(self, pointed: bool, passed: f32) -> Self {
        let stays = if pointed {
            LINGERS
        } else {
            (self.stays - passed).max(0.0)
        };
        if stays > 0.0 && self.come == 0.0 && self.draws == 0 {
            return Showing {
                stays,
                draws: DRAWN,
                come: 0.0,
            };
        }
        if self.draws > 1 {
            return Showing {
                stays,
                draws: self.draws - 1,
                ..self
            };
        }
        let by = passed / COMES;
        let come = if stays > 0.0 {
            self.come + by
        } else {
            self.come - by
        };
        Showing {
            come: come.clamp(0.0, 1.0),
            stays,
            draws: 0,
        }
    }

    /// Whether its face is drawn: some frames before it is seen.
    fn drawn(&self) -> bool {
        self.come > 0.0 || self.draws > 0
    }

    /// How large it is, against its size.
    fn size(&self) -> f32 {
        1.0 - SMALLER * (1.0 - crate::panel_art::ease_out(self.come))
    }
}

/// Where the slate hovers over a row whose middle is `middle` on the slab and that is `deep` deep, for
/// `eyes`: its foot over the row's far edge, leaning back until its face is towards them.
pub fn hovers(middle: Vec3, deep: f32, eyes: Vec3) -> Transform {
    let foot = middle + Vec3::new(0.0, OVER, -deep / 2.0 - BEHIND);
    let tall = SHAPE.whole().y;
    let mut at = Transform::from_translation(foot);
    // Its middle is where its lean puts it, and its lean is from there: a few times is near enough.
    for _ in 0..4 {
        at.rotation = facing(eyes - at.translation);
        at.translation = foot + at.rotation * Vec3::Y * tall / 2.0;
    }
    at
}

/// How large words are written that are to fit in `room`: as large as they may, never too small to read.
pub fn fit(paragraphs: &[&str], room: Vec2) -> f32 {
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
    let mut size = LARGEST;
    while size > SMALLEST && tall(size) > room.y {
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
    let page = commands
        .spawn((
            Name::new("What a button does"),
            UiTargetCamera(made.hung.camera),
            Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(PAD)),
                column_gap: px(BETWEEN),
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    commands.insert_resource(TheSlate { made, page });
}

/// What the button pointed at says; the last one's while the slate is still seen.
fn listen(
    pointed: Res<Pointed>,
    buttons: Query<&SlabButton>,
    now: Res<Now>,
    time: Res<Time>,
    mut told: ResMut<Told>,
    mut showing: ResMut<Showing>,
) {
    let said = pointed
        .0
        .and_then(|e| buttons.get(e).ok())
        .zip(now.0.as_ref())
        .map(|(button, now)| {
            let face = now.bar.as_ref().map(|b| b.face).unwrap_or_default();
            Said::of(&button.slot, now.paint, face)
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
#[allow(clippy::too_many_arguments)]
fn write(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    told: Res<Told>,
    fonts: Option<Res<UiFonts>>,
    server: Option<Res<AssetServer>>,
    mut pictures: ResMut<Pictures>,
    mut trims: Query<(&mut Trim, &ChildOf)>,
    parents: Query<&ChildOf>,
) {
    if !told.is_changed() {
        return;
    }
    let (Some(slate), Some(fonts), Some(said)) = (slate, fonts, told.0.as_ref()) else {
        return;
    };
    for (mut trim, of) in &mut trims {
        if parents
            .get(of.parent())
            .is_ok_and(|p| p.parent() == slate.made.node)
        {
            trim.set_if_neq(Trim(said.paint));
        }
    }
    let lettering = |px: f32| match said.face {
        Face::Serif => fonts.serif(px),
        Face::Sans => fonts.semibold(px),
    };
    let mut wide = SHAPE.pixels.x as f32 - 2.0 * PAD;
    if said.picture.is_some() {
        wide -= PICTURE + BETWEEN;
    }
    // The heading's own line, or two.
    let across = wide / (HEAD * CHARACTER);
    let lines = (said.label.chars().count() as f32 / across)
        .ceil()
        .clamp(1.0, 2.0);
    let mut tall = SHAPE.pixels.y as f32 - 2.0 * PAD - lines * HEAD * LINE - 24.0;
    if !said.order.is_empty() {
        tall -= MARK + 10.0;
    }
    let paragraphs: Vec<&str> = [said.hint.as_str(), said.note.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    let size = fit(&paragraphs, Vec2::new(wide, tall));
    let picture = |pictures: &mut Pictures, file: &str| pictures.get(server.as_deref(), file);
    commands
        .entity(slate.page)
        .despawn_related::<Children>()
        .with_children(|page| {
            if let Some(file) = &said.picture {
                page.spawn((
                    ImageNode::new(picture(&mut pictures, file)),
                    Node {
                        width: px(PICTURE),
                        height: px(PICTURE),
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
                    lettering(HEAD),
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
                                    width: px(MARK),
                                    height: px(MARK),
                                    border_radius: BorderRadius::MAX,
                                    ..default()
                                };
                                match file {
                                    Some(file) => row.spawn((
                                        ImageNode::new(picture(&mut pictures, file)),
                                        node,
                                    )),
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

/// Puts the slate over the row, facing the eyes, and shows it or hides it.
#[allow(clippy::too_many_arguments)]
fn hover(
    slate: Option<Res<TheSlate>>,
    rows: Query<(&Row, &GlobalTransform)>,
    eyes: Eyes,
    showing: Res<Showing>,
    time: Res<Time>,
    mut places: Query<&mut Transform, Without<crate::camera::OrbitCamera>>,
    mut cameras: Query<&mut Camera>,
    mut seen: Query<&mut Visibility>,
) {
    let Some(slate) = slate else {
        return;
    };
    let wanted = rows.iter().next().zip(eyes.at()).map(|((row, at), eyes)| {
        let middle = at.transform_point(Vec3::new(row.middle, 0.0, 0.0));
        hovers(middle, row.deep, eyes.translation)
    });
    let drawn = showing.drawn();
    let already = cameras
        .get(slate.made.hung.camera)
        .is_ok_and(|c| c.is_active);
    if let (Some(wanted), Ok(mut at)) = (wanted, places.get_mut(slate.made.node))
        && drawn
    {
        // Where it is wanted as it comes; after that it follows.
        let share = if already {
            1.0 - (-FOLLOWS * time.delta_secs()).exp()
        } else {
            1.0
        };
        at.translation = at.translation.lerp(wanted.translation, share);
        at.rotation = at.rotation.slerp(wanted.rotation, share);
        at.scale = Vec3::splat(if showing.come > 0.0 {
            showing.size()
        } else {
            // Too small to see while its face is first drawn.
            0.001
        });
    }
    stone_slate::show(slate.made, drawn, &mut cameras, &mut seen);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_panel::{Emblem, Key, Press, Showing as Panel, Shown};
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
            let at = hovers(middle, 0.05, eyes);
            let face = at.rotation * Vec3::Z;
            let to = (eyes - at.translation).normalize();
            assert!(face.dot(to) > 0.9995, "{eyes}");
            // Its foot stays over the row's far edge however it leans.
            let foot = at.translation - at.rotation * Vec3::Y * SHAPE.whole().y / 2.0;
            assert!((foot - Vec3::new(0.05, 0.03 + OVER, 0.33 - 0.025 - BEHIND)).length() < 1e-3);
            // Nothing of it is between the eyes and a button.
            assert!(at.translation.z < middle.z - 0.025);
        }
    }

    #[test]
    fn words_are_as_large_as_fit() {
        let room = Vec2::new(600.0, 260.0);
        assert_eq!(fit(&["A few words."], room), LARGEST);
        assert_eq!(fit(&[], room), LARGEST);
        let long = "word ".repeat(60);
        let some = fit(&[&long, "Cost: 1"], room);
        assert!(some < LARGEST && some > SMALLEST, "{some}");
        assert!(fit(&[&long, &long], room) < some);
        assert_eq!(fit(&[&"word ".repeat(2000)], room), SMALLEST);
    }

    #[test]
    fn it_is_drawn_before_it_is_seen_and_stays_a_moment_between_two_buttons() {
        let mut now = Showing::default();
        assert!(!now.step(false, 0.01).drawn());
        now = now.step(true, 0.01);
        assert!(now.drawn() && now.come == 0.0, "its face first");
        for _ in 0..30 {
            now = now.step(true, 0.01);
        }
        assert_eq!((now.come, now.size()), (1.0, 1.0));
        // Off a button for a moment, it does not move.
        for _ in 0..10 {
            now = now.step(false, 0.01);
        }
        assert_eq!(now.come, 1.0);
        for _ in 0..40 {
            now = now.step(false, 0.01);
        }
        assert!(!now.drawn());
        assert_eq!(now, Showing::default());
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
            middle: 0.0,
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
        // Nothing pointed at: it goes.
        app.world_mut().resource_mut::<Pointed>().0 = None;
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(seen(&app), Visibility::Hidden);
        assert!(
            !app.world()
                .get::<Camera>(made.hung.camera)
                .unwrap()
                .is_active
        );
    }
}
