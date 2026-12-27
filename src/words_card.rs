//! The card of words beside the pointer: a heading, what it means, and a quieter line under
//! that. One card, said by whoever knows what the pointer is over: a system in [`Say`] puts its
//! words in [`Saying`] each frame they are to be shown (`choice_grid.rs`, `piece_words.rs`). It
//! is words only: it is never picked, so clicks and the wheel go through it to the table.
//! `card_at` is where it goes, and `card_over` where it stands over something it must not cover
//! ([`Words::over`]), with no Bevy systems in them. While a game is watched whose look has a
//! plate for it (`WordsPlate`, which the status board fills), it is drawn on that, lettered as
//! the board is.

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::browser::{colors, seat_dot};
use crate::cursor::Sense;
use crate::fonts::UiFonts;
use crate::panel_art::{BONE, GOLD, sliced};

pub struct WordsCardPlugin;

impl Plugin for WordsCardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Saying>()
            .init_resource::<WordsPlate>()
            .configure_sets(Update, Say.after(Sense))
            .add_systems(Startup, spawn_card)
            .add_systems(Update, (hush.before(Say), (dress, show).chain().after(Say)));
    }
}

/// The systems that say what the card shows this frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Say;

/// A few words of the heading, after the dot of the color they name, if they name one.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub dot: Option<Color>,
    pub words: String,
}

/// One of a row of marks: a picture, or a dot of a paint.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Picture(Handle<Image>),
    Dot(Color),
}

/// A line of a meaning that is only this is a rule across the card, between what is over it and
/// what is under it.
const RULE: &str = "---";

/// The parts of a meaning, between its rules ([`RULE`]).
pub fn parts(meaning: &str) -> Vec<String> {
    let lines: Vec<&str> = meaning.lines().collect();
    lines
        .split(|line| line.trim() == RULE)
        .map(|part| part.join("\n"))
        .filter(|part| !part.trim().is_empty())
        .collect()
}

/// What the card shows. A meaning or a note that is empty is not shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Words {
    pub heading: Vec<Run>,
    pub meaning: String,
    pub note: String,
    /// Marks side by side under the heading, left to right: the order it brings.
    pub order: Vec<Mark>,
    /// The point the card stands centred over, in the window's logical pixels, in place of
    /// beside the pointer: over the middle of what it is about, and clear of all that stands
    /// there. With a controller the pointer is on the middle of that, so a card beside the
    /// pointer lies across it.
    pub over: Option<Vec2>,
}

impl Words {
    /// A heading that names no color, and its meaning.
    pub fn plain(heading: String, meaning: String) -> Self {
        Words {
            heading: vec![Run {
                dot: None,
                words: heading,
            }],
            meaning,
            ..default()
        }
    }
}

/// What is said this frame: nothing, unless a system in [`Say`] says it.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Saying(pub Option<Words>);

/// The look's plate the card is drawn on: a picture of the look's, and where it is cut in nine.
/// Without one the card is plain.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct WordsPlate(pub Option<Plate>);

#[derive(Debug, Clone, PartialEq)]
pub struct Plate {
    pub image: Handle<Image>,
    pub cut: [f32; 4],
}

fn hush(mut saying: ResMut<Saying>) {
    saying.bypass_change_detection().0 = None;
}

/// How wide the card of words is, how far from the pointer, and how near the window's edge
/// it may come, in logical pixels.
const CARD_WIDTH: f32 = 300.0;
const CARD_OFF: Vec2 = Vec2::new(22.0, 18.0);
const CARD_EDGE: f32 = 8.0;
/// How far over what it stands over it is (`card_over`).
const CARD_GAP: f32 = 8.0;
/// About how tall the card is, for keeping it inside the window when its words are not yet
/// laid out.
const CARD_TALL: f32 = 120.0;
/// How wide the dot of a color named in the heading is.
const DOT: f32 = 10.0;
/// How large a mark of its row is, and how far apart two are: eight of them in a line.
const MARK: f32 = 28.0;
const MARK_GAP: f32 = 5.0;

/// The card, and its parts.
#[derive(Component)]
pub struct WordsCard;

#[derive(Component)]
struct Heading;

#[derive(Component)]
struct Order;

/// The column of the meaning's parts, with a rule between two ([`parts`]).
#[derive(Component)]
struct Meaning;

/// A rule between two parts of the meaning.
#[derive(Component)]
struct MeaningRule;

#[derive(Component)]
struct Note;

/// The card of words, hidden until something is said.
fn spawn_card(mut commands: Commands, fonts: Option<Res<UiFonts>>) {
    let Some(fonts) = fonts else {
        return;
    };
    commands.spawn((
        Name::new("Words card"),
        WordsCard,
        crate::login::MainOnly,
        // Only words: clicks and the wheel go through to the table.
        Pickable::IGNORE,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: px(CARD_WIDTH),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            padding: UiRect::axes(px(12), px(10)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BackgroundColor(colors::PANEL),
        BorderColor::all(colors::BORDER),
        GlobalZIndex(40),
        children![
            (
                Heading,
                Node {
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(4),
                    ..default()
                },
                Pickable::IGNORE,
            ),
            (
                Order,
                Node {
                    display: Display::None,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(MARK_GAP),
                    row_gap: px(MARK_GAP),
                    margin: UiRect::vertical(px(3)),
                    ..default()
                },
                Pickable::IGNORE,
            ),
            (
                Meaning,
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                },
                Pickable::IGNORE,
            ),
            (
                Note,
                Text::new(""),
                fonts.regular(13.0),
                TextColor(colors::MUTED),
                Pickable::IGNORE,
            ),
        ],
    ));
}

/// Draws the card on the look's plate as there is one, and plain again without.
fn dress(
    mut commands: Commands,
    plate: Res<WordsPlate>,
    fonts: Option<Res<UiFonts>>,
    card: Query<Entity, With<WordsCard>>,
) {
    let (true, Ok(card), Some(_)) = (plate.is_changed(), card.single(), fonts) else {
        return;
    };
    let mut card = commands.entity(card);
    match &plate.0 {
        Some(plate) => {
            card.insert((
                sliced(plate.image.clone(), plate.cut, 1.0, Color::WHITE),
                BackgroundColor(Color::NONE),
                BorderColor::all(Color::NONE),
            ));
        }
        None => {
            card.remove::<ImageNode>().insert((
                BackgroundColor(colors::PANEL),
                BorderColor::all(colors::BORDER),
            ));
        }
    }
}

/// Where the card's top left corner goes for a pointer at `pointer` in a window of `window`
/// logical pixels: below and to the right of the pointer, or on its other side where that
/// would leave the window.
pub fn card_at(pointer: Vec2, window: Vec2, tall: f32) -> Vec2 {
    let fits = |at: f32, size: f32, room: f32| at + size + CARD_EDGE <= room;
    let x = if fits(pointer.x + CARD_OFF.x, CARD_WIDTH, window.x) {
        pointer.x + CARD_OFF.x
    } else {
        pointer.x - CARD_OFF.x - CARD_WIDTH
    };
    let y = if fits(pointer.y + CARD_OFF.y, tall, window.y) {
        pointer.y + CARD_OFF.y
    } else {
        pointer.y - CARD_OFF.y - tall
    };
    Vec2::new(x.max(CARD_EDGE), y.max(CARD_EDGE))
}

/// Where the card's top left corner goes to stand centred over the point `over`, within a window
/// of `window` logical pixels.
pub fn card_over(over: Vec2, window: Vec2, tall: f32) -> Vec2 {
    let most = (window.x - CARD_WIDTH - CARD_EDGE).max(CARD_EDGE);
    Vec2::new(
        (over.x - CARD_WIDTH / 2.0).clamp(CARD_EDGE, most),
        (over.y - CARD_GAP - tall).max(CARD_EDGE),
    )
}

type TheCard = (
    With<WordsCard>,
    Without<Meaning>,
    Without<Note>,
    Without<Order>,
);

/// The row of marks.
type TheOrder = (With<Order>, Without<Meaning>, Without<Note>);

/// The column of the meaning's parts.
type TheMeaning = (With<Meaning>, Without<Note>);

/// Shows what is said beside the pointer, or over what it is about, or hides the card.
#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    (saying, plate): (Res<Saying>, Res<WordsPlate>),
    fonts: Option<Res<UiFonts>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut card: Query<(&mut Node, &ComputedNode), TheCard>,
    headings: Query<Entity, With<Heading>>,
    mut meanings: Query<(Entity, &mut Node), TheMeaning>,
    mut notes: Query<(&mut Text, &mut Node), With<Note>>,
    mut orders: Query<(Entity, &mut Node), TheOrder>,
    (mut headed, mut marked, mut meant): (Local<Vec<Run>>, Local<Vec<Mark>>, Local<String>),
) {
    let Ok((mut node, laid)) = card.single_mut() else {
        return;
    };
    // On another plate even the same heading is lettered again.
    if plate.is_changed() {
        headed.clear();
        meant.clear();
    }
    let pointer = windows
        .single()
        .ok()
        .and_then(|w| Some((w.cursor_position()?, w.size())));
    let (Some(said), Some((pointer, window)), Some(fonts)) = (&saying.0, pointer, fonts) else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    if *headed != said.heading
        && let Ok(heading) = headings.single()
    {
        let (face, color) = match plate.0 {
            Some(_) => (fonts.serif(15.0), GOLD),
            None => (fonts.semibold(15.0), colors::TEXT),
        };
        headed.clone_from(&said.heading);
        commands.entity(heading).despawn_children();
        for run in said.heading.iter().filter(|r| !r.words.is_empty()) {
            let piece = commands
                .spawn((
                    Node {
                        column_gap: px(3),
                        align_items: AlignItems::Center,
                        max_width: percent(100),
                        ..default()
                    },
                    Pickable::IGNORE,
                    ChildOf(heading),
                ))
                .id();
            if let Some(paint) = run.dot {
                commands.spawn((seat_dot(paint, DOT), Pickable::IGNORE, ChildOf(piece)));
            }
            commands.spawn((
                Text::new(run.words.clone()),
                face.clone(),
                TextColor(color),
                Pickable::IGNORE,
                ChildOf(piece),
            ));
        }
    }
    if *marked != said.order
        && let Ok((order, mut row)) = orders.single_mut()
    {
        marked.clone_from(&said.order);
        row.display = if marked.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        commands
            .entity(order)
            .despawn_children()
            .with_children(|row| {
                let place = |size: f32| Node {
                    width: px(size),
                    height: px(size),
                    margin: UiRect::all(px((MARK - size) / 2.0)),
                    flex_shrink: 0.0,
                    ..default()
                };
                for mark in marked.iter() {
                    match mark {
                        Mark::Picture(image) => {
                            let image = ImageNode::new(image.clone());
                            row.spawn((place(MARK), image, Pickable::IGNORE));
                        }
                        Mark::Dot(paint) => {
                            let paint = BackgroundColor(*paint);
                            let round = Node {
                                border_radius: BorderRadius::MAX,
                                ..place(MARK * 0.6)
                            };
                            row.spawn((round, paint, Pickable::IGNORE));
                        }
                    }
                }
            });
    }
    let display = |words: &str| {
        if words.is_empty() {
            Display::None
        } else {
            Display::Flex
        }
    };
    for (meaning, mut column) in &mut meanings {
        if *meant != said.meaning {
            meant.clone_from(&said.meaning);
            let (ink, rule) = match plate.0 {
                Some(_) => (BONE, GOLD.with_alpha(0.45)),
                None => (colors::TEXT, colors::BORDER),
            };
            let mut column = commands.entity(meaning);
            column.despawn_children().with_children(|column| {
                for (i, part) in parts(&meant).into_iter().enumerate() {
                    if i > 0 {
                        let across = Node {
                            height: px(1),
                            flex_shrink: 0.0,
                            ..default()
                        };
                        column.spawn((
                            MeaningRule,
                            across,
                            BackgroundColor(rule),
                            Pickable::IGNORE,
                        ));
                    }
                    column.spawn((
                        Text::new(part),
                        fonts.regular(13.0),
                        TextColor(ink),
                        Pickable::IGNORE,
                    ));
                }
            });
        }
        let display = display(&said.meaning);
        if column.display != display {
            column.display = display;
        }
    }
    for (mut text, mut line) in &mut notes {
        if text.0 != said.note {
            text.0.clone_from(&said.note);
        }
        let display = display(&said.note);
        if line.display != display {
            line.display = display;
        }
    }
    let tall = match laid.size().y * laid.inverse_scale_factor() {
        t if t > 1.0 => t,
        _ => CARD_TALL,
    };
    let at = match said.over {
        Some(over) => card_over(over, window, tall),
        None => card_at(pointer, window, tall),
    };
    let (left, top) = (px(at.x), px(at.y));
    if node.display != Display::Flex || node.left != left || node.top != top {
        node.display = Display::Flex;
        node.left = left;
        node.top = top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_of_words_is_beside_the_pointer_and_stays_in_the_window() {
        let window = Vec2::new(1280.0, 720.0);
        assert_eq!(
            card_at(Vec2::new(400.0, 300.0), window, 90.0),
            Vec2::new(400.0, 300.0) + CARD_OFF
        );
        // Near the right edge it goes to the pointer's left; near the bottom, above it.
        let right = card_at(Vec2::new(1200.0, 300.0), window, 90.0);
        assert!((right.x + CARD_WIDTH + CARD_OFF.x - 1200.0).abs() < 1e-3);
        let low = card_at(Vec2::new(400.0, 700.0), window, 90.0);
        assert!((low.y + 90.0 + CARD_OFF.y - 700.0).abs() < 1e-3);
        // And never off the window's top or left.
        let corner = card_at(Vec2::new(5.0, 5.0), Vec2::new(200.0, 60.0), 90.0);
        assert_eq!(corner, Vec2::splat(CARD_EDGE));
    }

    #[test]
    fn the_card_over_a_panel_clears_its_top_and_stays_in_the_window() {
        let window = Vec2::new(1280.0, 720.0);
        let at = card_over(Vec2::new(640.0, 580.0), window, 90.0);
        assert_eq!(at.x + CARD_WIDTH / 2.0, 640.0, "centred over it");
        assert_eq!(at.y + 90.0 + CARD_GAP, 580.0, "its foot over the top");
        // Over the first or the last of a row as wide as the window, still in it.
        assert_eq!(card_over(Vec2::new(20.0, 580.0), window, 90.0).x, CARD_EDGE);
        let last = card_over(Vec2::new(1270.0, 580.0), window, 90.0);
        assert_eq!(last.x + CARD_WIDTH + CARD_EDGE, window.x);
        assert_eq!(card_over(Vec2::new(640.0, 50.0), window, 90.0).y, CARD_EDGE);
    }

    #[test]
    fn the_card_shows_what_is_said_this_frame_and_is_never_picked() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, WordsCardPlugin))
            .insert_resource(UiFonts::for_test())
            .add_systems(
                Update,
                (|said: Res<Said>, mut saying: ResMut<Saying>| saying.0 = said.0.clone())
                    .in_set(Say),
            )
            .init_resource::<Said>();
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(200.0, 100.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        let shown = |app: &mut App| {
            let mut q = app.world_mut().query_filtered::<&Node, With<WordsCard>>();
            q.single(app.world()).unwrap().clone()
        };
        assert_eq!(shown(&mut app).display, Display::None);
        app.world_mut().resource_mut::<Said>().0 = Some(Words {
            heading: vec![
                Run {
                    dot: None,
                    words: "Ember ·".into(),
                },
                Run {
                    dot: Some(Color::WHITE),
                    words: "blue drop".into(),
                },
            ],
            meaning: "Leaps.".into(),
            note: String::new(),
            ..default()
        });
        app.update();
        app.update();
        let node = shown(&mut app);
        assert_eq!(node.display, Display::Flex);
        assert_eq!((node.left, node.top), (px(222), px(118)));
        let mut texts = app.world_mut().query::<(&Text, &Node)>();
        let mut words: Vec<String> = texts
            .iter(app.world())
            .filter(|(_, n)| n.display != Display::None)
            .map(|(t, _)| t.0.clone())
            .collect();
        words.sort();
        assert_eq!(words, ["Ember ·", "Leaps.", "blue drop"], "no empty line");
        // The marks of an order side by side, and their row gone with them.
        let marks = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query_filtered::<(&Node, Option<&Children>), With<Order>>();
            let (node, marks) = q.single(app.world()).unwrap();
            (node.display, marks.map_or(0, |c| c.len()))
        };
        assert_eq!(marks(&mut app), (Display::None, 0));
        let said = |app: &mut App, order: Vec<Mark>| {
            let mut said = app.world_mut().resource_mut::<Said>();
            said.0.as_mut().unwrap().order = order;
            app.update();
        };
        let order = vec![Mark::Picture(Handle::default()), Mark::Dot(Color::WHITE)];
        said(&mut app, order);
        assert_eq!(marks(&mut app), (Display::Flex, 2));
        said(&mut app, Vec::new());
        assert_eq!(marks(&mut app), (Display::None, 0));
        // Every node of it, the heading's pieces and dots too, leaves the pointer alone.
        let mut nodes = app.world_mut().query::<(&Node, Option<&Pickable>)>();
        assert!(
            nodes
                .iter(app.world())
                .all(|(_, p)| p == Some(&Pickable::IGNORE))
        );
        // A line of three dashes is a rule across the card, and is not lettered.
        let meaning = |app: &mut App, words: &str| {
            let mut said = app.world_mut().resource_mut::<Said>();
            said.0.as_mut().unwrap().meaning = words.into();
            app.update();
            let mut rules = app.world_mut().query::<&MeaningRule>();
            let rules = rules.iter(app.world()).count();
            let mut texts = app.world_mut().query::<&Text>();
            let dashes = texts.iter(app.world()).any(|t| t.0.contains(RULE));
            (rules, dashes)
        };
        let two = "Gives:\n---\nEmber\nLeaps.\n---\nMoss\nCreeps.";
        assert_eq!(meaning(&mut app, two), (2, false));
        assert_eq!(meaning(&mut app, "Leaps."), (0, false));
        app.world_mut().resource_mut::<Said>().0 = None;
        app.update();
        assert_eq!(shown(&mut app).display, Display::None);
    }

    #[test]
    fn a_meaning_is_parted_at_its_rules() {
        assert_eq!(
            parts("One line -- and another.\nMore."),
            ["One line -- and another.\nMore."]
        );
        assert_eq!(parts("A\n---\nB\nC\n---\n"), ["A", "B\nC"]);
        assert!(parts("").is_empty());
    }

    /// While a look has a plate for it the card is drawn on that, its heading lettered as the
    /// board is, the same heading again; and plain once the game is left.
    #[test]
    fn the_card_is_drawn_on_the_looks_plate() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, WordsCardPlugin))
            .insert_resource(UiFonts::for_test())
            .add_systems(
                Update,
                (|mut saying: ResMut<Saying>| {
                    saying.0 = Some(Words::plain("Ember".into(), "Leaps.".into()));
                })
                .in_set(Say),
            );
        let mut window = Window::default();
        window.set_cursor_position(Some(Vec2::new(200.0, 100.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.update();
        app.update();
        let drawn = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let mut cards =
                world.query_filtered::<(Option<&ImageNode>, &BackgroundColor), With<WordsCard>>();
            let (plate, ground) = cards.single(world).unwrap();
            let on = (plate.is_some(), ground.0);
            let mut texts = world.query::<(&Text, &TextColor)>();
            let heading: Vec<Color> = texts
                .iter(world)
                .filter(|(t, _)| t.0 == "Ember")
                .map(|(_, c)| c.0)
                .collect();
            (on, heading)
        };
        assert_eq!(
            drawn(&mut app),
            ((false, colors::PANEL), vec![colors::TEXT])
        );
        app.world_mut().resource_mut::<WordsPlate>().0 = Some(Plate {
            image: Handle::default(),
            cut: [4.0; 4],
        });
        assert_eq!(drawn(&mut app), ((true, Color::NONE), vec![GOLD]));
        app.world_mut().resource_mut::<WordsPlate>().0 = None;
        assert_eq!(
            drawn(&mut app),
            ((false, colors::PANEL), vec![colors::TEXT])
        );
    }

    #[derive(Resource, Default)]
    struct Said(Option<Words>);
}
